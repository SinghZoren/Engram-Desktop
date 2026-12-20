use super::*;
use chrono::{Days, Local, TimeZone};

pub(super) async fn backlog(db: &mut Db, a: &Value) -> Result<Value> {
    let state = a["state"].as_str();
    let before = a["before"].as_i64().unwrap_or(i64::MAX);
    let project = a["project"].as_str();
    let rows = rows!(
        db,
        "SELECT b.*,coalesce(s.name,'Owner') AS name,coalesce(e.name,'Owner') AS editor_name,
        (SELECT c.proposal FROM backlog_sessions l JOIN coding_requests c ON c.proposal=l.proposal
            WHERE l.item=b.id ORDER BY c.created DESC LIMIT 1) AS session
        FROM backlog b LEFT JOIN agents s ON s.id=b.author LEFT JOIN agents e ON e.id=b.editor
        WHERE b.seq<? AND (? IS NULL OR b.state=?) AND (? IS NULL OR b.project=?)
        ORDER BY b.seq DESC LIMIT 50",
        before,
        state,
        state,
        project,
        project
    );
    let next = if rows.len() == 50 {
        rows[49]["seq"].as_i64()
    } else {
        None
    };
    Ok(json!({"items":rows,"next_before":next}))
}

pub(super) async fn write(db: &mut Db, actor: &str, a: &Value) -> Result<Value> {
    let kind = field(a, "kind", 12)?;
    let priority = field(a, "priority", 12)?;
    let state = field(a, "state", 12)?;
    let title = field(a, "title", 120)?;
    let body = field(a, "body", 4096)?;
    ensure!(
        matches!(kind, "feature" | "bug")
            && matches!(priority, "high" | "normal" | "low")
            && matches!(state, "open" | "doing" | "done"),
        "Invalid kind, priority or status"
    );
    ensure!(
        a["id"].is_null() == a["version"].is_null(),
        "Provide both id and version to edit"
    );
    let existing = if let Some(id) = a["id"].as_str() {
        let prev = rows!(
            db,
            "SELECT * FROM backlog WHERE id=? AND version=?",
            id,
            a["version"].as_i64()
        )
        .pop()
        .context("This item changed. Read the current version first.")?;
        Some(prev)
    } else {
        ensure!(a["id"].is_null(), "Invalid backlog id");
        None
    };
    let mut meta = a.clone();
    let mut version = 1;
    let mut id = uid();
    if let Some(prev) = &existing {
        version = prev["version"].as_i64().unwrap() + 1;
        id = field(prev, "id", 64)?.into();
        if prev["origin"] == "outside" {
            meta["origin"] = json!("outside");
        }
        if meta["project"].is_null() {
            meta["project"] = prev["project"].clone();
        }
    }
    let seq = entry(
        db,
        actor,
        "backlog",
        &id,
        &format!("{kind} · {state} · {priority} · v{version}\n{title}\n{body}"),
        &meta,
    )
    .await?;
    let time = now();
    if existing.is_some() {
        changed(exec!(
            db,
            "UPDATE backlog SET project=?,kind=?,title=?,body=?,priority=?,state=?,origin=?,editor=?,updated=?,version=?,seq=? WHERE id=? AND version=?",
            project(&meta)?,
            kind,
            title,
            body,
            priority,
            state,
            origin(&meta)?,
            actor,
            time,
            version,
            seq,
            &id,
            version - 1
        ))?;
    } else {
        exec!(
            db,
            "INSERT INTO backlog VALUES(?,?,?,?,?,?,?,?,?,?,?,?,?,?)",
            &id,
            project(&meta)?,
            kind,
            title,
            body,
            priority,
            state,
            origin(&meta)?,
            actor,
            actor,
            time,
            time,
            version,
            seq
        );
    }
    if state == "done" && !existing.as_ref().is_some_and(|old| old["state"] == "done") {
        exec!(
            db,
            "INSERT INTO backlog_completions VALUES(?,?,?,?,?,?)",
            seq,
            &id,
            title,
            kind,
            project(&meta)?,
            time
        );
    }
    Ok(json!({"id":id,"version":version,"seq":seq,"state":state}))
}
pub(super) async fn digest(db: &mut Db, a: &Value, owner: bool) -> Result<Value> {
    let days = if a["days_ago"].is_null() {
        0
    } else {
        a["days_ago"]
            .as_u64()
            .context("Choose a nonnegative day offset")?
    };
    ensure!(days <= 365, "Choose a day within the last year");
    let date = Local::now()
        .date_naive()
        .checked_sub_days(Days::new(days))
        .context("Invalid date")?;
    let midnight = |d: chrono::NaiveDate| -> Result<i64> {
        // Some time zones skip midnight during a clock change.
        let start = d.and_hms_opt(0, 0, 0).unwrap();
        (0..=1440)
            .find_map(|minute| {
                Local
                    .from_local_datetime(&(start + chrono::Duration::minutes(minute)))
                    .earliest()
            })
            .map(|v| v.timestamp_millis())
            .context("Invalid local date")
    };
    let start = midnight(date)?;
    let end = midnight(date.succ_opt().unwrap())?;
    // No private task titles, summaries, local paths or owner approvals in MCP.
    let results=rows!(db,"SELECT *,count(*) OVER() AS total FROM (
      SELECT a.time,s.proposal,s.title,s.tool AS name,
        CASE WHEN a.state='closed' AND s.verdict IS NOT NULL THEN s.verdict ELSE a.state END AS state,
        CASE WHEN a.state='closed' THEN s.result ELSE '' END AS summary
        FROM session_activity a JOIN shared_sessions s ON a.proposal=s.proposal
      UNION ALL SELECT j.finished_at,p.id,p.title,'Report',j.state,'' FROM job_runs j
        JOIN room_bindings b ON b.task=j.task JOIN plans l ON l.hash=b.plan_hash JOIN proposals p ON p.id=l.proposal
      UNION ALL SELECT e.time,NULL,t.title,coalesce(a.name,'Worker'),e.kind,'' FROM events e JOIN tasks t ON t.id=e.task LEFT JOIN agents a ON a.id=t.agent
        WHERE ? AND t.workspace='local' AND e.kind IN ('completed','failed','cancelled') AND NOT EXISTS(SELECT 1 FROM room_bindings WHERE task=t.id)
      ) WHERE time>=? AND time<? ORDER BY time DESC LIMIT 100",owner,start,end);
    let waiting=rows!(db,"SELECT *,count(*) OVER() AS total FROM (
        SELECT p.created,p.id AS proposal,p.title,coalesce(c.tool,'Peer vote') AS name,r.deadline FROM room_current p
        JOIN room_reviews r ON r.proposal=p.id AND r.revision=p.revision
        LEFT JOIN coding_requests c ON c.proposal=p.id
        WHERE c.outcome IN ('requested','prepared') OR (c.proposal IS NULL AND r.status='open')
        UNION ALL SELECT created,NULL,summary,'Owner review',NULL FROM approvals WHERE ? AND workspace='local' AND status='pending'
        ) ORDER BY created DESC LIMIT 100",owner);
    let counts = rows!(
        db,
        "SELECT kind,count(*) AS n FROM group_entries WHERE time>=? AND time<? GROUP BY kind",
        start,
        end
    );
    let completed = rows!(
        db,
        "SELECT title,kind,project,updated,count(*) OVER() AS total FROM backlog_completions WHERE updated>=? AND updated<? ORDER BY updated DESC LIMIT 50",
        start,
        end
    );
    Ok(
        json!({"date":date.to_string(),"days_ago":days,"activity":counts,"results":results,"pending_now":waiting,"done":completed}),
    )
}
pub(super) async fn link(db: &mut Db, a: &Value, id: &str, tool: &str) -> Result<()> {
    if let Some(parent) = a["review_of"].as_str() {
        ensure!(a["backlog"].is_null(), "Choose one kind of request");
        let r = rows!(
            db,
            "SELECT tool,state,review_of FROM shared_sessions WHERE proposal=? AND NOT EXISTS (SELECT 1 FROM t3_turns WHERE proposal=shared_sessions.proposal AND follow_up IS NOT NULL)",
            parent
        )
        .pop()
        .context("Unknown coding session")?;
        ensure!(
            r["review_of"].is_null() && matches!(r["state"].as_str(), Some("opened" | "closed")),
            "Review an existing implementation"
        );
        ensure!(
            r["tool"] != tool,
            "Select a different coding tool for independent review"
        );
        exec!(
            db,
            "INSERT INTO coding_reviews(request,parent) VALUES(?,?)",
            id,
            parent
        );
    }
    if let Some(item) = a["backlog"].as_str() {
        changed(exec!(
            db,
            "INSERT INTO backlog_sessions(proposal,item) SELECT ?,id FROM backlog WHERE id=? AND state!='done'",
            id,
            item
        ))?;
    }
    Ok(())
}

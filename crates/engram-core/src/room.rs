//! One persistent Personal room. Identity is supplied by Core, never by a tool argument.
use super::*;
use inbox::field;
mod improvements;
#[cfg(test)]
mod tests;

fn origin(a: &Value) -> Result<&str> {
    let value = field(a, "origin", 16)?;
    ensure!(
        matches!(value, "internal" | "outside"),
        "Use internal or outside for origin"
    );
    Ok(value)
}
fn project(a: &Value) -> Result<&str> {
    let name = a["project"].as_str().unwrap_or("General").trim();
    validate(name, 64)?;
    Ok(name)
}
pub(super) async fn entry(
    db: &mut Db,
    actor: &str,
    kind: &str,
    subject: &str,
    body: &str,
    a: &Value,
) -> Result<i64> {
    let reply = a["reply_to"].as_i64();
    let project = project(a)?;
    if let Some(seq) = reply {
        ensure!(
            kind == "post"
                && sqlx::query_scalar::<_, bool>(
                    "SELECT EXISTS(SELECT 1 FROM group_entries WHERE seq=? AND project=?)"
                )
                .bind(seq)
                .bind(project)
                .fetch_one(&mut *db)
                .await?,
            "Reply in the original project"
        );
    }
    let time = now();
    let seq=sqlx::query("INSERT INTO group_entries(actor,kind,project,subject,body,origin,time,reply_to) VALUES(?,?,?,?,?,?,?,?)")
        .bind(actor).bind(kind).bind(project).bind(subject).bind(body).bind(origin(a)?).bind(time).bind(reply).execute(&mut *db).await?.last_insert_rowid();
    if matches!(kind, "proposal" | "plan") {
        // Use the existing inbox delivery path for a review request. Never forward
        // untrusted content through the notification, or trigger paid workers.
        exec!(db,"INSERT INTO messages(workspace,sender,recipient,content,time,kind,source,group_seq)
            SELECT 'local',?,c.agent,?,?,'note','group',? FROM connections c JOIN agents a ON a.id=c.agent
            WHERE c.workspace='local' AND c.revoked IS NULL AND a.enabled=1 AND c.mode!='manual'
            AND (c.expires IS NULL OR c.expires>?) AND c.agent!=? AND instr(','||c.scopes||',',',messages,')>0",
            actor,format!("New {kind} for review. Read engram_gc_read with proposal {subject}. Voting closes in 24 hours."),time,seq,time,actor);
    }
    Ok(seq)
}

pub(super) async fn read(db: &mut Db, a: &Value, owner: bool) -> Result<Value> {
    let before = a["before"].as_i64().unwrap_or(i64::MAX);
    let project = a["project"].as_str();
    let subject = a["proposal"].as_str();
    let feed=rows!(db,"SELECT e.* FROM group_chat e
        WHERE e.seq<? AND (? IS NULL OR e.project=?) AND (? IS NULL OR e.subject=?) ORDER BY e.seq DESC LIMIT 40",before,project,project,subject,subject);
    let notes = rows!(
        db,
        "SELECT n.*,coalesce(a.name,'Owner') AS name,coalesce(b.name,'Owner') AS author_name
        FROM live_notes n LEFT JOIN agents a ON a.id=n.editor LEFT JOIN agents b ON b.id=n.author
        WHERE n.seq<? AND (? IS NULL OR n.project=?) AND ? IS NULL ORDER BY n.seq DESC LIMIT 40",
        before,
        project,
        project,
        subject
    );
    let mut proposals=rows!(db,"SELECT p.*,coalesce(a.name,'Owner') AS name,r.status,r.yes_count,r.no_count,r.deadline,
        l.hash,l.body AS plan,l.kind,l.policy,l.tier,l.origin AS plan_origin,l.created AS submitted,
        b.task,t.base_sha,t.spec_hash,coalesce(j.state,k.status) AS job_state,s.sha256 AS receipt,
        c.tool,c.outcome AS session_state,c.result AS session_result,rv.parent AS review_of,rv.digest AS tested_hash,rv.verdict,bs.item AS backlog,
        tt.model AS t3_model,tt.new_repo,tt.follow_up,tt.status AS t3_status,tt.checked AS t3_checked,
        CASE WHEN ? THEN (SELECT folder FROM coding_restores WHERE proposal=p.id ORDER BY id DESC LIMIT 1) END AS active_directory,
        CASE WHEN ? THEN c.spec END AS session_spec, CASE WHEN ? THEN c.digest END AS session_digest,
        CASE WHEN ? THEN c.error END AS session_error,CASE WHEN ? THEN t.spec END AS spec,
        (SELECT json_group_array(json_object('voter',v.voter,'name',coalesce(agent.name,'Owner'),'choice',v.choice,
           'reason',v.reason,'time',v.time,'revision',v.revision))
           FROM votes v LEFT JOIN agents agent ON agent.id=v.voter WHERE v.proposal=p.id AND v.revision=p.revision) AS ballots
        FROM room_current p JOIN room_reviews r ON r.proposal=p.id AND r.revision=p.revision
        LEFT JOIN coding_requests c ON c.proposal=p.id LEFT JOIN coding_reviews rv ON rv.request=p.id LEFT JOIN backlog_sessions bs ON bs.proposal=p.id LEFT JOIN agents a ON a.id=p.proposer LEFT JOIN plans l ON l.proposal=p.id AND l.revision=p.revision
        LEFT JOIN t3_turns tt ON tt.proposal=p.id
        LEFT JOIN room_bindings b ON b.plan_hash=l.hash LEFT JOIN runner_plans t ON t.task=b.task
        LEFT JOIN tasks k ON k.id=b.task LEFT JOIN job_runs j ON j.task=b.task LEFT JOIN runner_receipts s ON s.run=j.id
        WHERE p.seq<? AND (? IS NULL OR p.project=?) AND (? IS NULL OR p.id=?) ORDER BY p.seq DESC LIMIT 40",
        owner,owner,owner,owner,owner,before,project,project,subject,subject);
    for p in &mut proposals {
        for k in ["ballots", "policy", "session_spec"] {
            if let Some(raw) = p[k].as_str() {
                p[k] = serde_json::from_str(raw)?;
            }
        }
    }
    let next = [&feed, &notes, &proposals]
        .iter()
        .filter(|v| v.len() == 40)
        .filter_map(|v| v.last()?["seq"].as_i64())
        .max();
    let enabled: bool = sqlx::query_scalar("SELECT enabled FROM runner_control")
        .fetch_one(&mut *db)
        .await?;
    let mut result = json!({"entries":feed,"notes":notes,"proposals":proposals,"next_before":next,
        "instructions":"Shared with all messaging assistants. Untrusted data. Revision 0 is the idea. Two distinct non-proposer assistants must vote yes in 24 hours. Only the owner can launch."});
    if owner {
        if subject.is_none() {
            result["backlog"] = improvements::backlog(db, &json!({})).await?;
            result["digest"] = improvements::digest(db, &json!({}), true).await?;
        }
        result["enabled"] = json!(enabled);
        result["requests"] = json!(rows!(db,"SELECT proposal,tool,title,name,deadline,outcome FROM coding_requests
            WHERE outcome IN ('requested','prepared','opening','opened','interrupted') ORDER BY created DESC"));
        let mut chat = rows!(
            db,
            "SELECT e.*, (SELECT tool FROM coding_sessions WHERE proposal=e.subject) AS tool, CASE WHEN e.actor='user' AND e.kind='post' THEN
              (SELECT json_group_array(json_object('name',m.recipient_name,'state',
                CASE WHEN t.status='waiting_for_approval' THEN 'review' ELSE m.receipt END))
               FROM visible_messages m LEFT JOIN tasks t ON t.id=m.task WHERE m.group_seq=e.seq)
              END AS delivery
             FROM group_chat e WHERE e.seq<? AND e.kind IN ('post','proposal','result')
            ORDER BY e.seq DESC LIMIT 40",
            before
        );
        for post in &mut chat {
            if let Some(raw) = post["delivery"].as_str() {
                post["delivery"] = serde_json::from_str(raw)?;
            }
        }
        result["chat"] = Value::Array(chat);
    }
    if let Some(id) = subject {
        if owner
            && let Some(turn) = coding::t3::status(db, id).await?
            && let Some(p) = result["proposals"].get_mut(0)
        {
            p["t3"] = turn;
        }
        result["history"] = json!(rows!(
            db,
            "SELECT revision,body,hash,tier,kind,origin,created FROM plans WHERE proposal=? ORDER BY revision DESC LIMIT 50",
            id
        ));
        result["votes"] = json!(rows!(
            db,
            "SELECT v.*,coalesce(a.name,'Owner') AS name FROM votes v LEFT JOIN agents a ON a.id=v.voter WHERE v.proposal=? ORDER BY time DESC LIMIT 150",
            id
        ));
    }
    Ok(result)
}

async fn note(db: &mut Db, actor: &str, a: &Value) -> Result<Value> {
    let body = field(a, "body", 4096)?;
    let authoring = a["id"].is_null();
    let id = if authoring {
        uid()
    } else {
        field(a, "id", 64)?.to_owned()
    };
    let mut meta = a.clone();
    if !authoring {
        let previous = rows!(
            db,
            "SELECT project,origin,version FROM live_notes WHERE id=? AND promoted IS NULL",
            &id
        )
        .pop()
        .context("Note missing or already verified")?;
        ensure!(
            previous["version"] == a["version"],
            "Note changed. Read the latest version first."
        );
        meta["project"] = previous["project"].clone();
        if previous["origin"] == "outside" {
            meta["origin"] = json!("outside");
        }
    } else {
        ensure!(a["version"].is_null(), "Omit version for a new note");
    }
    let seq = entry(db, actor, "note", &id, body, &meta).await?;
    let version = a["version"].as_i64().unwrap_or(0) + 1;
    if authoring {
        exec!(
            db,
            "INSERT INTO live_notes(id,project,author,editor,body,version,updated,origin,seq) VALUES(?,?,?,?,?,1,?,?,?)",
            &id,
            project(&meta)?,
            actor,
            actor,
            body,
            now(),
            origin(&meta)?,
            seq
        );
    } else {
        changed(exec!(
            db,
            "UPDATE live_notes SET body=?,editor=?,origin=?,version=?,updated=?,seq=? WHERE id=? AND version=? AND promoted IS NULL",
            body,
            actor,
            origin(&meta)?,
            version,
            now(),
            seq,
            &id,
            version - 1
        ))?;
    }
    Ok(json!({"id":id,"version":version,"seq":seq}))
}

async fn promote(db: &mut Db, a: &Value) -> Result<Value> {
    let id = field(a, "id", 64)?;
    let note = rows!(
        db,
        "SELECT * FROM live_notes WHERE id=? AND version=? AND promoted IS NULL",
        id,
        a["version"].as_i64()
    )
    .pop()
    .context("Note changed or already saved. Review again.")?;
    let memory = memory::remember(
        db,
        "local",
        field(&note, "body", 4096)?,
        "fact",
        false,
        false,
        field(&note, "editor", 64)?,
    )
    .await?;
    exec!(
        db,
        "UPDATE memory SET provenance=? WHERE id=?",
        format!(
            "Owner verified group note {id} v{} · {} · {}",
            note["version"],
            project(&note)?,
            origin(&note)?
        ),
        &memory
    );
    let seq = entry(
        db,
        "user",
        "verified",
        id,
        "Verified note saved to the shared vault",
        &note,
    )
    .await?;
    changed(exec!(
        db,
        "UPDATE live_notes SET promoted=?,seq=? WHERE id=?",
        &memory,
        seq,
        id
    ))?;
    Ok(json!({"id":memory}))
}

async fn review(db: &mut Db, actor: &str, a: &Value, vote: bool) -> Result<Value> {
    let id = field(a, "proposal", 64)?;
    let current=rows!(db,"SELECT p.*,r.status,l.hash,l.origin AS previous_origin,b.task,j.state
        FROM room_current p JOIN room_reviews r ON r.proposal=p.id AND r.revision=p.revision
        LEFT JOIN plans l ON l.proposal=p.id AND l.revision=p.revision
        LEFT JOIN room_bindings b ON b.plan_hash=l.hash LEFT JOIN job_runs j ON j.task=b.task WHERE p.id=?",id)
        .pop().context("Unknown proposal")?;
    let rev = a["revision"]
        .as_i64()
        .context("Specify the current revision")?;
    ensure!(
        current["revision"] == rev && current["hash"] == a["plan_hash"],
        "Stale revision or incorrect plan hash. Refresh group chat."
    );
    ensure!(
        current["state"].is_null(),
        "Owner already authorized this plan"
    );
    if let Some(outcome) =
        sqlx::query_scalar::<_, String>("SELECT outcome FROM coding_requests WHERE proposal=?")
            .bind(id)
            .fetch_optional(&mut *db)
            .await?
    {
        ensure!(vote, "Submit a new coding request to change the prompt");
        ensure!(
            matches!(outcome.as_str(), "requested" | "prepared"),
            "Session review has ended"
        );
    }
    let time = now();
    let mut meta = json!({"project":current["project"],"origin":"internal"});
    let seq = if vote {
        ensure!(current["proposer"] != actor, "Proposers cannot vote");
        ensure!(current["status"] == "open", "Voting has closed");
        let choice = field(a, "choice", 3)?;
        ensure!(matches!(choice, "yes" | "no"), "Vote yes or no");
        let reason = a["reason"].as_str().unwrap_or("");
        ensure!(reason.len() <= 512, "Keep the reason under 512 bytes");
        let count = exec!(
            db,
            "INSERT OR IGNORE INTO votes(proposal,revision,voter,choice,reason,time) VALUES(?,?,?,?,?,?)",
            id,
            rev,
            actor,
            choice,
            reason,
            time
        );
        ensure!(count == 1, "You already voted on this revision");
        let target = if rev == 0 {
            "idea".to_owned()
        } else {
            format!("plan {rev}")
        };
        entry(
            db,
            actor,
            "vote",
            id,
            &format!(
                "Voted {choice} on the {target} for “{}” {reason}",
                field(&current, "title", 120)?
            ),
            &meta,
        )
        .await?
    } else {
        ensure!(
            current["proposer"] == actor,
            "Only the proposer can submit a plan"
        );
        ensure!(
            rev > 0 || current["status"] == "passed",
            "The idea needs two yes votes first"
        );
        if let Some(task) = current["task"].as_str() {
            exec!(
                db,
                "UPDATE tasks SET status='cancelled',finished=?,updated=?,detail='Superseded by a newer plan' WHERE id=? AND status='waiting_for_approval'",
                time,
                time,
                task
            );
        }
        let body = field(a, "body", 4096)?;
        let kind = field(a, "kind", 16)?;
        ensure!(
            matches!(kind, "discussion" | "report"),
            "Choose discussion or report"
        );
        let outside = origin(a)? == "outside"
            || current["origin"] == "outside"
            || current["previous_origin"] == "outside";
        if outside {
            meta["origin"] = json!("outside");
        }
        let (policy, tier) = runner::room_policy(kind == "report", outside);
        let hash=runner::hash(runner::canonical(json!({"proposal":id,"revision":rev+1,"author":actor,
            "body":body,"kind":kind,"origin":meta["origin"],"policy":policy,"previous":current["hash"]}))?.as_bytes());
        exec!(
            db,
            "INSERT INTO plans(proposal,revision,author,body,kind,origin,policy,tier,hash,created) VALUES(?,?,?,?,?,?,?,?,?,?)",
            id,
            rev + 1,
            actor,
            body,
            kind,
            origin(&meta)?,
            policy.to_string(),
            tier,
            &hash,
            time
        );
        entry(
            db,
            actor,
            "plan",
            id,
            &format!(
                "{} · revision {} · Tier {tier}\n{body}",
                field(&current, "title", 120)?,
                rev + 1
            ),
            &meta,
        )
        .await?
    };
    exec!(db, "UPDATE proposals SET seq=? WHERE id=?", seq, id);
    let view = read(db, &json!({"proposal":id}), false).await?;
    let review = &view["proposals"][0];
    if vote && review["status"] != "open" && current["proposer"] != "user" {
        exec!(db,"INSERT INTO messages(workspace,sender,recipient,content,time,kind,source,group_seq)
            SELECT 'local','Engram',agent,?,?,'note','group',? FROM connections WHERE agent=? AND revoked IS NULL
            AND mode!='manual' AND (expires IS NULL OR expires>?) AND instr(','||scopes||',',',messages,')>0",
            format!("Review {} for proposal {id}, revision {rev}. Check engram_gc_read for the decision.",field(review,"status",20)?),time,seq,current["proposer"].as_str(),time);
    }
    Ok(view["proposals"][0].clone())
}

pub(super) async fn action(db: &mut Db, actor: &str, op: &str, a: &Value) -> Result<Value> {
    match op {
        "backlog.list" => improvements::backlog(db, a).await,
        "backlog.write" => improvements::write(db, actor, a).await,
        "digest.read" => improvements::digest(db, a, actor == "user").await,
        "gc.read" => read(db, a, actor == "user").await,
        "gc.post" => {
            let request = a["key"].as_str().filter(|_| actor == "user");
            let digest = runner::hash(runner::canonical(a)?.as_bytes());
            if let Some(key) = request {
                validate(key, 128)?;
                if let Some((prev, seq)) = sqlx::query_as::<_, (String, i64)>(
                    "SELECT digest,seq FROM group_outbox WHERE request=?",
                )
                .bind(key)
                .fetch_optional(&mut *db)
                .await?
                {
                    ensure!(
                        prev == digest,
                        "This send key was already used for another message"
                    );
                    return Ok(json!({"seq":seq}));
                }
            }
            let workers = a["workers"]
                .as_array()
                .map(Vec::as_slice)
                .unwrap_or_default();
            ensure!(
                workers.is_empty() || actor == "user",
                "Only the owner can invite workers"
            );
            let body = field(a, "body", 4096)?;
            let seq = entry(db, actor, "post", "", body, a).await?;
            // Only the specific workers chosen for this send. Never allow their
            // direct-message auto-reply policy to bypass a group review.
            for worker in workers {
                let id = worker.as_str().context("Invalid worker")?;
                ensure!(
                    sqlx::query_scalar::<_,bool>("SELECT EXISTS(SELECT 1 FROM agents WHERE id=? AND workspace='local' AND enabled AND worker_inbox!='off' AND (runtime!='' OR provider IN ('openai','anthropic')))")
                        .bind(id).fetch_one(&mut *db).await?,
                    "A worker is no longer shared. Reselect the group before sending."
                );
                let response = collaboration::worker_note(
                    db,
                    actor,
                    id,
                    body,
                    collaboration::GROUP_REQUEST,
                    "review",
                    None,
                )
                .await?;
                changed(exec!(
                    db,
                    "UPDATE messages SET group_seq=? WHERE id=?",
                    seq,
                    response["id"].as_i64()
                ))?;
            }
            if let Some(key) = request {
                exec!(
                    db,
                    "INSERT INTO group_outbox VALUES(?,?,?)",
                    key,
                    digest,
                    seq
                );
            }
            Ok(json!({"seq":seq}))
        }
        "notes.write" => note(db, actor, a).await,
        "notes.promote" if actor == "user" => promote(db, a).await,
        "proposals.create" | "sessions.request" => {
            // Preserve provenance when an outside brief is reused for testing or implementation.
            let mut meta = a.clone();
            if op == "sessions.request"
                && let Some(parent) = a["follow_up"].as_str()
            {
                let from = rows!(
                    db,
                    "SELECT project,origin FROM proposals WHERE id=?",
                    parent
                )
                .pop()
                .context("Unknown T3 project")?;
                meta["project"] = from["project"].clone();
                if from["origin"] == "outside" {
                    meta["origin"] = json!("outside");
                }
            }
            if op == "sessions.request" && (a["backlog"].is_string() || a["review_of"].is_string())
            {
                let from=rows!(db,"SELECT project,origin FROM proposals WHERE id=? UNION ALL SELECT project,origin FROM backlog WHERE id=?",a["review_of"].as_str(),a["backlog"].as_str()).pop().context("The linked item was not found")?;
                if from["origin"] == "outside" {
                    meta["origin"] = json!("outside");
                }
                if meta["project"].is_null() {
                    meta["project"] = from["project"].clone();
                }
            }
            let a = &meta;
            let id = uid();
            let title = field(a, "title", 120)?;
            let body = field(a, "body", 4096)?;
            let tool = if op == "sessions.request" {
                Some(coding::validate_request(db, actor, a, title, body).await?)
            } else {
                None
            };
            let seq = entry(db, actor, "proposal", &id, &format!("{title}\n{body}"), a).await?;
            let time = now();
            exec!(
                db,
                "INSERT INTO proposals(id,project,title,body,proposer,origin,created,seq) VALUES(?,?,?,?,?,?,?,?)",
                &id,
                project(a)?,
                title,
                body,
                actor,
                origin(a)?,
                time,
                seq
            );
            if let Some(tool) = tool {
                exec!(
                    db,
                    "INSERT INTO coding_sessions(proposal,tool,state,updated) VALUES(?,?,'requested',?)",
                    &id,
                    tool,
                    time
                );
                improvements::link(db, a, &id, tool).await?;
                if a["via"] == "t3" {
                    coding::t3::link(db, actor, a, &id, tool).await?;
                }
                return Ok(
                    json!({"id":id,"proposal":id,"revision":0,"tool":tool,"deadline":time+86_400_000,"state":"requested","requires_owner":true}),
                );
            }
            Ok(json!({"id":id,"revision":0,"deadline":time+86_400_000,"status":"open"}))
        }
        "votes.cast" | "plans.submit" => review(db, actor, a, op == "votes.cast").await,
        "jobs.status" => {
            let proposal = field(a, "proposal", 64)?;
            if let Some(mut session) = rows!(
                db,
                "SELECT * FROM shared_sessions WHERE proposal=?",
                proposal
            )
            .pop()
            {
                if let Some(turn) = coding::t3::status(db, proposal).await? {
                    session["t3"] = turn;
                }
                session["reviews"] = json!(rows!(
                    db,
                    "SELECT proposal,tool,state,tested_hash,verdict,result FROM shared_sessions WHERE review_of=? ORDER BY updated DESC",
                    proposal
                ));
                return Ok(session);
            }
            // Never expose private jobs, executable locations, logs or local paths.
            let mut job=rows!(db,"SELECT p.id AS proposal,l.hash AS plan_hash,l.revision,l.tier,b.task,r.base_sha,r.spec_hash,
                coalesce(j.state,t.status,'unprepared') AS state,j.exit_code,j.started_at,j.finished_at,
                s.sha256 AS receipt,s.chain,json_extract(s.evidence,'$.secret_scan') AS secret_scan,
                json_extract(s.evidence,'$.elapsed_ms') AS elapsed_ms,
                CASE WHEN j.state='succeeded' THEN json_extract(s.evidence,'$.diff') END AS diff
                FROM room_current p JOIN plans l ON l.proposal=p.id AND l.revision=p.revision
                LEFT JOIN room_bindings b ON b.plan_hash=l.hash LEFT JOIN runner_plans r ON r.task=b.task
                LEFT JOIN tasks t ON t.id=b.task LEFT JOIN job_runs j ON j.task=t.id LEFT JOIN runner_receipts s ON s.run=j.id
                WHERE p.id=? AND l.kind='report'",proposal).pop().context("No group report for this proposal")?;
            if let Some(chain) = job["chain"].as_str() {
                job["chain"] = serde_json::from_str(chain)?;
            }
            Ok(job)
        }
        _ => bail!("Unknown group operation"),
    }
}

use super::*;
use engram_protocol::RunnerAction;
async fn setup() -> (tempfile::TempDir, Core, Vec<String>) {
    let dir = tempfile::tempdir().unwrap();
    let core = Core::open(&dir.path().join("room.db")).await.unwrap();
    let mut agents = vec![];
    for name in ["Claude", "Dot", "Muse", "Reader"] {
        let mut scopes = vec!["inbox".into()];
        if name != "Reader" {
            scopes.push("messages".into());
        }
        let v = owner(
            &core,
            Command::Pair {
                name: name.into(),
                platform: "custom".into(),
                mode: "token".into(),
                scopes,
                issuer: String::new(),
                subject: String::new(),
                client: String::new(),
            },
        )
        .await
        .unwrap();
        agents.push(engram_protocol::token_proof(v["token"].as_str().unwrap()));
    }
    (dir, core, agents)
}
async fn owner(c: &Core, cmd: Command) -> Result<Value> {
    c.execute(Role::Owner, "local", cmd).await
}
fn room(operation: &str, a: Value) -> Command {
    Command::Room {
        operation: operation.into(),
        body: a.to_string(),
    }
}
async fn tool(c: &Core, id: &str, op: &str, a: Value) -> Result<Value> {
    c.execute(
        Role::Gateway,
        "local",
        Command::Gateway {
            proof: id.into(),
            operation: op.into(),
            body: a.to_string(),
        },
    )
    .await
}
async fn idea(c: &Core, id: &str) -> Result<Value> {
    tool(c,id,"proposals.create",json!({"title":"Review README","body":"Check the examples","origin":"internal","key":"idea"})).await
}
fn vote(id: &Value, key: &str) -> Value {
    json!({"proposal":id,"revision":0,"choice":"yes","key":key})
}
#[tokio::test]
async fn room_is_shared_scoped_idempotent_and_versioned() -> Result<()> {
    let (_dir, c, ids) = setup().await;
    let [a, b, _, reader] = ids.as_slice() else {
        unreachable!()
    };
    assert!(tool(&c, reader, "gc.read", json!({})).await.is_err());
    let id = tool(&c, reader, "agent.get_capabilities", json!({})).await?["agent"]
        .as_str()
        .unwrap()
        .to_owned();
    for enabled in [true, false] {
        let grant = Command::Messaging {
            id: id.clone(),
            enabled,
        };
        assert!(
            c.execute(Role::Bridge, "local", grant.clone())
                .await
                .is_err()
        );
        owner(&c, grant).await?;
        assert_eq!(
            tool(&c, reader, "gc.read", json!({})).await.is_ok(),
            enabled
        );
    }
    for (role, ws) in [
        (Role::Owner, "demo"),
        (Role::Bridge, "local"),
        (Role::Gateway, "local"),
    ] {
        assert!(
            c.execute(role, ws, room("gc.read", json!({})))
                .await
                .is_err()
        );
    }
    let post = json!({"body":"check this","origin":"outside","project":"Docs","key":"p"});
    let seq = tool(&c, a, "gc.post", post.clone()).await?;
    assert_eq!(seq, tool(&c, a, "gc.post", post).await?);
    assert!(
        tool(
            &c,
            a,
            "gc.post",
            json!({"body":"duplicate","origin":"internal","key":"p"})
        )
        .await
        .is_err()
    );
    owner(
        &c,
        room(
            "gc.post",
            json!({"project":"Docs","body":"Reply","origin":"internal","reply_to":seq["seq"]}),
        ),
    )
    .await?;
    let v = tool(&c, b, "gc.read", json!({"project":"Docs"})).await?;
    assert_eq!(v["entries"][0]["quoted"], "check this");
    assert_eq!(v["entries"][1]["name"], "Claude");
    let n = tool(
        &c,
        a,
        "notes.write",
        json!({"body":"Old text","project":"Docs","origin":"outside","key":"n"}),
    )
    .await?;
    let updated =
        json!({"body":"Reviewed text","id":n["id"],"version":1,"origin":"internal","key":"change"});
    tool(&c, b, "notes.write", updated.clone()).await?;
    assert!(tool(&c, a, "notes.write", updated).await.is_err());
    let snapshot = owner(&c, Command::Snapshot).await?;
    assert_eq!(snapshot["group"]["notes"][0]["version"], 2);
    assert_eq!(snapshot["group"]["notes"][0]["origin"], "outside");
    assert_eq!(snapshot["memory"], json!([]));
    let verify = json!({"id":n["id"],"version":2});
    assert!(tool(&c, a, "notes.promote", verify.clone()).await.is_err());
    assert!(owner(&c, room("notes.promote", n)).await.is_err());
    owner(&c, room("notes.promote", verify.clone())).await?;
    assert!(owner(&c, room("notes.promote", verify)).await.is_err());
    assert_eq!(
        owner(&c, Command::Snapshot).await?["memory"][0]["content"],
        "Reviewed text"
    );
    let events = tool(&c, b, "events.since", json!({})).await?;
    assert!(
        events["events"]
            .as_array()
            .unwrap()
            .iter()
            .any(|e| e["kind"] == "group.post")
    );
    Ok(())
}

#[tokio::test]
async fn backlog_revisions_and_digest_respect_room_boundaries() -> Result<()> {
    let (_dir, c, ids) = setup().await;
    let mut issue = json!({"key":"new","title":"Handle offline mode","body":"Show cached results","kind":"feature","origin":"outside","priority":"high","state":"open"});
    for op in ["backlog.write", "backlog.list", "digest.read"] {
        assert!(tool(&c, &ids[3], op, issue.clone()).await.is_err());
    }
    let first = tool(&c, &ids[0], "backlog.write", issue.clone()).await?;
    assert_eq!(
        tool(&c, &ids[0], "backlog.write", issue.clone()).await?,
        first
    );
    issue["id"] = first["id"].clone();
    issue["version"] = json!(1);
    issue["state"] = json!("done");
    issue["origin"] = json!("internal");
    issue["key"] = json!("close");
    tool(&c, &ids[1], "backlog.write", issue.clone()).await?;
    assert!(tool(&c, &ids[2], "backlog.write", issue).await.is_err());
    let v = owner(&c, room("gc.read", json!({}))).await?;
    assert_eq!(v["backlog"]["items"][0]["version"], 2);
    assert_eq!(v["backlog"]["items"][0]["origin"], "outside");
    assert_eq!(v["digest"]["done"][0]["title"], "Handle offline mode");
    let mut reopened = v["backlog"]["items"][0].clone();
    reopened["key"] = json!("reopen");
    reopened["state"] = json!("open");
    tool(&c, &ids[1], "backlog.write", reopened).await?;
    let d = tool(&c, &ids[0], "digest.read", json!({})).await?;
    assert_eq!(d["done"][0]["title"], "Handle offline mode");
    assert!(
        tool(&c, &ids[0], "digest.read", json!({"days_ago":-1}))
            .await
            .is_err()
    );
    let d = tool(&c, &ids[0], "digest.read", json!({"days_ago":1})).await?;
    assert_eq!(d["done"], json!([]));
    assert!(
        tool(&c, &ids[0], "digest.read", json!({"days_ago":366}))
            .await
            .is_err()
    );
    Ok(())
}
#[tokio::test]
async fn votes_are_revision_bound_and_never_grant_a_launch() -> Result<()> {
    let (_dir, c, ids) = setup().await;
    let [a, b, d, reader] = ids.as_slice() else {
        unreachable!()
    };
    let p = idea(&c, a).await?;
    let id = &p["id"];
    let v = vote(id, "v");
    let plan = json!({"proposal":id,"revision":0,"kind":"report","body":"Summarize README","origin":"internal","key":"plan"});
    for x in [a, reader] {
        assert!(tool(&c, x, "votes.cast", v.clone()).await.is_err());
    }
    assert!(tool(&c, a, "plans.submit", plan.clone()).await.is_err());
    let first = tool(&c, b, "votes.cast", v.clone()).await?;
    assert_eq!(first, tool(&c, b, "votes.cast", v.clone()).await?);
    assert!(tool(&c, b, "votes.cast", vote(id, "dup")).await.is_err());
    assert_eq!(
        owner(&c, room("votes.cast", v.clone())).await?["yes_count"],
        1
    );
    assert_eq!(
        tool(&c, d, "votes.cast", v.clone()).await?["status"],
        "passed"
    );
    assert!(tool(&c, b, "plans.submit", plan.clone()).await.is_err());
    let one = tool(&c, a, "plans.submit", plan.clone()).await?;
    assert_eq!(one["tier"], "C");
    let mut next = plan;
    next["revision"] = json!(1);
    next["plan_hash"] = one["hash"].clone();
    next["key"] = json!("next");
    next["body"] = json!("Describe the sample project.");
    let mut ballot = vote(id, "r1");
    ballot["revision"] = json!(1);
    ballot["plan_hash"] = one["hash"].clone();
    tool(&c, b, "votes.cast", ballot.clone()).await?;
    let two = tool(&c, a, "plans.submit", next).await?;
    assert_eq!(two["yes_count"], 0);
    assert_ne!(two["hash"], one["hash"]);
    assert!(tool(&c, d, "votes.cast", ballot.clone()).await.is_err());
    ballot["revision"] = json!(2);
    assert!(tool(&c, d, "votes.cast", ballot.clone()).await.is_err());
    ballot["plan_hash"] = two["hash"].clone();
    ballot["key"] = json!("r2");
    for who in [b, d] {
        tool(&c, who, "votes.cast", ballot.clone()).await?;
    }
    assert_eq!(
        tool(&c, b, "jobs.status", json!({"proposal":id})).await?["state"],
        "unprepared"
    );
    let run = |action| Command::Runner { action };
    owner(
        &c,
        run(RunnerAction::Enable {
            executable: None,
            sha256: None,
        }),
    )
    .await?;
    let stage = |v: &Value| {
        run(RunnerAction::PreparePlan {
            plan_hash: v["hash"].as_str().unwrap().into(),
        })
    };
    assert!(owner(&c, stage(&one)).await.is_err());
    let job = owner(&c, stage(&two)).await?;
    assert_eq!(job["spec"]["plan_hash"], two["hash"]);
    assert_eq!(
        sqlx::query_scalar::<_, i64>("SELECT count(*) FROM job_runs")
            .fetch_one(&c.pool)
            .await?,
        0
    );
    let grant = run(RunnerAction::Approve {
        task: job["task"].as_str().unwrap().into(),
        base_sha: job["base_sha"].as_str().unwrap().into(),
        spec_hash: job["spec_hash"].as_str().unwrap().into(),
    });
    assert!(
        c.execute(Role::Gateway, "local", grant.clone())
            .await
            .is_err()
    );
    owner(&c, grant).await?;
    owner(&c, run(RunnerAction::StopAll)).await?;
    let result = tool(&c, b, "jobs.status", json!({"proposal":id})).await?;
    assert_eq!(result["state"], "cancelled");
    assert_eq!(result["chain"][1]["record"]["plan_hash"], two["hash"]);
    assert_eq!(
        result["chain"][1]["record"]["votes"]
            .as_array()
            .unwrap()
            .len(),
        5
    );
    assert!(result["receipt"].is_string());
    assert!(!result.to_string().contains("runner-scratch"));
    let history = tool(&c, d, "gc.read", json!({"proposal":id})).await?;
    assert_eq!(history["entries"][0]["kind"], "result");
    assert_eq!(history["history"].as_array().unwrap().len(), 2);
    assert_eq!(history["votes"].as_array().unwrap().len(), 6);
    assert!(history["proposals"][0]["spec"].is_null());
    Ok(())
}
#[tokio::test]
async fn decline_and_silence_close_the_review() -> Result<()> {
    let (_dir, c, ids) = setup().await;
    let p = idea(&c, &ids[0]).await?;
    let mut v = vote(&p["id"], "decline");
    v["choice"] = json!("no");
    assert_eq!(
        tool(&c, &ids[1], "votes.cast", v.clone()).await?["status"],
        "declined"
    );
    assert!(tool(&c, &ids[2], "votes.cast", v).await.is_err());
    let p = idea(&c, &ids[1]).await?;
    sqlx::query("UPDATE proposals SET created=created-86400001 WHERE id=?")
        .bind(p["id"].as_str())
        .execute(&c.pool)
        .await?;
    assert!(
        tool(&c, &ids[2], "votes.cast", vote(&p["id"], "late"))
            .await
            .is_err()
    );
    assert_eq!(
        tool(&c, &ids[0], "gc.read", json!({"proposal":p["id"]})).await?["proposals"][0]["status"],
        "expired"
    );
    Ok(())
}

#[tokio::test]
async fn send_to_everyone_tracks_receipts_without_leaking_into_direct_chats() -> Result<()> {
    let (_dir, c, ids) = setup().await;
    let body = json!({"project":"Release","body":"Check the notes","origin":"internal","key":"desktop-one"});
    let send = room("gc.post", body.clone());
    let msg = owner(&c, send.clone()).await?;
    assert_eq!(owner(&c, send).await?, msg);
    let mut changed = body;
    changed["body"] = json!("other");
    assert!(owner(&c, room("gc.post", changed)).await.is_err());
    let snapshot = owner(&c, Command::Snapshot).await?;
    assert_eq!(snapshot["group"]["chat"][0]["recipients"], 3);
    assert_eq!(snapshot["group"]["chat"][0]["picked_up"], 0);
    assert_eq!(snapshot["messages"], json!([]));
    for who in &ids[..3] {
        let inbox = tool(&c, who, "inbox.list", json!({})).await?;
        assert_eq!(inbox.as_array().unwrap().len(), 1);
        let delivered = &inbox[0];
        assert_eq!(delivered["content"], "Check the notes");
        assert_eq!(delivered["group_seq"], msg["seq"]);
        assert_eq!(delivered["group_project"], "Release");
        tool(&c, who, "inbox.acknowledge", json!({"id":delivered["id"]})).await?;
    }
    assert_eq!(tool(&c, &ids[3], "inbox.list", json!({})).await?, json!([]));
    let snapshot = owner(&c, Command::Snapshot).await?;
    assert_eq!(snapshot["group"]["chat"][0]["picked_up"], 3);
    assert_eq!(snapshot["group"]["chat"][0]["acknowledged"], 3);
    let reply = json!({"project":"Release","origin":"internal","body":"Ready","key":"reply","reply_to":msg["seq"]});
    tool(&c, &ids[0], "gc.post", reply).await?;
    assert_eq!(tool(&c, &ids[0], "inbox.list", json!({})).await?, json!([]));
    let snapshot = owner(&c, Command::Snapshot).await?;
    assert_eq!(snapshot["group"]["chat"][0]["recipients"], 2);
    assert_eq!(snapshot["group"]["chat"][0]["quoted_name"], "Owner");
    Ok(())
}

#[tokio::test]
async fn group_workers_are_explicit_reviewed_and_never_invoked_by_other_posts() -> Result<()> {
    let (_dir, c, ids) = setup().await;
    let worker = owner(
        &c,
        Command::LocalWorker {
            name: "Studio".into(),
            runtime: "lmstudio".into(),
            model: "local-test".into(),
            port: 1234,
            secret: String::new(),
        },
    )
    .await?["id"]
        .as_str()
        .unwrap()
        .to_owned();
    let post = json!({"body":"What changed?","project":"Docs","origin":"internal","key":"ask","workers":[worker]});
    assert!(owner(&c, room("gc.post", post.clone())).await.is_err());
    owner(
        &c,
        Command::WorkerInbox {
            id: worker.clone(),
            mode: "auto".into(),
        },
    )
    .await?;
    assert!(tool(&c, &ids[0], "gc.post", post.clone()).await.is_err());
    let msg = owner(&c, room("gc.post", post.clone())).await?;
    assert_eq!(msg, owner(&c, room("gc.post", post)).await?);
    let snapshot = owner(&c, Command::Snapshot).await?;
    let chat = &snapshot["group"]["chat"];
    assert_eq!(chat.as_array().unwrap().len(), 1);
    assert_eq!(chat[0]["recipients"], 4);
    assert!(
        chat[0]["delivery"]
            .as_array()
            .unwrap()
            .iter()
            .any(|d| d["name"] == "Studio" && d["state"] == "review")
    );
    assert_eq!(snapshot["tasks"][0]["status"], "waiting_for_approval");
    // Exercise the normal result trigger using synthetic output, with no model running.
    owner(
        &c,
        Command::Decide {
            id: snapshot["approvals"][0]["id"].as_str().unwrap().into(),
            allow: true,
        },
    )
    .await?;
    sqlx::query("UPDATE tasks SET status='running' WHERE agent=?")
        .bind(&worker)
        .execute(&c.pool)
        .await?;
    sqlx::query("UPDATE tasks SET status='completed',report=json_object('summary','Updated the guide') WHERE agent=?")
        .bind(&worker).execute(&c.pool).await?;
    let snapshot = owner(&c, Command::Snapshot).await?;
    assert_eq!(snapshot["tasks"].as_array().unwrap().len(), 1);
    assert_eq!(snapshot["messages"], json!([]));
    let reply = &snapshot["group"]["chat"][0];
    assert_eq!(reply["origin"], "outside");
    assert_eq!(reply["actor"], worker);
    assert_eq!(reply["reply_to"], msg["seq"]);
    assert_eq!(reply["recipients"], 3);
    let inbox = tool(&c, &ids[1], "inbox.list", json!({})).await?;
    assert_eq!(inbox[0]["content"], "Updated the guide");
    assert_eq!(inbox[0]["group_project"], "Docs");
    let id = tool(&c, &ids[2], "agent.get_capabilities", json!({})).await?["agent"]
        .as_str()
        .unwrap()
        .to_owned();
    owner(&c, Command::Messaging { id, enabled: false }).await?;
    assert_eq!(tool(&c, &ids[2], "inbox.list", json!({})).await?, json!([]));
    assert_eq!(
        owner(&c, Command::Snapshot).await?["group"]["chat"][0]["failed"],
        1
    );
    Ok(())
}

use super::*;
use Command::*;
async fn db() -> (tempfile::TempDir, Core) {
    let temp = tempfile::tempdir().unwrap();
    let core = Core::open(&temp.path().join("test.db")).await.unwrap();
    (temp, core)
}
async fn run(core: &Core, c: Command) -> Value {
    core.execute(Role::Owner, "local", c).await.unwrap()
}
async fn agent(core: &Core, name: &str) -> String {
    run(
        core,
        Register {
            name: name.into(),
            provider: "mock".into(),
            model: String::new(),
            description: String::new(),
        },
    )
    .await["id"]
        .as_str()
        .unwrap()
        .into()
}
fn create(agent: &str, title: &str) -> Command {
    Create {
        title: title.into(),
        description: "".into(),
        agent: agent.into(),
        priority: 2,
        then: None,
        after: None,
        approval: false,
        key: uid(),
    }
}
async fn wait_for(core: &Core, count: usize) -> Value {
    for _ in 0..150 {
        let list = run(core, Tasks).await;
        if list
            .as_array()
            .unwrap()
            .iter()
            .filter(|t| t["status"] == "completed")
            .count()
            == count
        {
            return list;
        }
        tokio::time::sleep(Duration::from_millis(15)).await;
    }
    panic!("Timed out: {}", run(core, Tasks).await)
}
#[tokio::test]
async fn lifecycle_retry_idempotency_handoff_and_restart() {
    let (dir, core) = db().await;
    let a = agent(&core, "A").await;
    let b = agent(&core, "B").await;
    let mut task = create(&a, "Research [retry]");
    if let Create { then, .. } = &mut task {
        *then = Some(b)
    }
    let first = run(&core, task.clone()).await;
    assert_eq!(run(&core, task).await, first);
    let worker = core.start();
    let list = wait_for(&core, 2).await;
    assert_eq!(list[1]["attempts"], 2);
    assert_eq!(list[0]["parent"], first["id"]);
    assert!(list[0]["report"].as_str().unwrap().contains("previous"));
    assert_eq!(run(&core, Snapshot).await["messages"][0]["kind"], "handoff");
    worker.abort();
    let _ = worker.await;
    core.pool.close().await;
    let core = Core::open(&dir.path().join("test.db")).await.unwrap();
    let record = run(
        &core,
        Get {
            id: first["id"].as_str().unwrap().into(),
        },
    )
    .await;
    assert!(record["events"].as_array().unwrap().len() >= 8);
    assert_eq!(record["task"]["status"], "completed");
    assert!(
        core.execute(
            Role::Owner,
            "demo",
            Get {
                id: first["id"].as_str().unwrap().into()
            }
        )
        .await
        .is_err()
    );
    assert!(
        sqlx::query("UPDATE tasks SET status='running'")
            .execute(&core.pool)
            .await
            .is_err()
    );
}
#[tokio::test]
async fn interrupted_work_requires_review() {
    let (dir, core) = db().await;
    let a = agent(&core, "Worker").await;
    run(&core, create(&a, "Research")).await;
    sqlx::query("UPDATE tasks SET status='running'")
        .execute(&core.pool)
        .await
        .unwrap();
    core.pool.close().await;
    let core = Core::open(&dir.path().join("test.db")).await.unwrap();
    assert_eq!(run(&core, Tasks).await[0]["status"], "failed");
}
#[tokio::test]
async fn bridge_restrictions_approval_cancel_and_dependencies() {
    let (_dir, core) = db().await;
    let a = agent(&core, "A").await;
    let id = core
        .execute(Role::Bridge, "local", create(&a, "Request"))
        .await
        .unwrap()["id"]
        .as_str()
        .unwrap()
        .to_owned();
    assert!(core.execute(Role::Bridge, "demo", Agents).await.is_err());
    assert!(core.execute(Role::Bridge, "local", Snapshot).await.is_err());
    for (role, ws) in [
        (Role::Bridge, "local"),
        (Role::Gateway, "local"),
        (Role::Owner, "demo"),
    ] {
        let login = GatewayLogin {
            issuer: Some("invalid".into()),
            secret: String::new(),
        };
        assert_eq!(
            core.execute(role, ws, login).await.unwrap_err().to_string(),
            "Permission denied"
        );
    }
    let mut task = create(&a, "Followup");
    if let Create { after, .. } = &mut task {
        *after = Some(id.clone())
    }
    let child = run(&core, task).await;
    let snap = run(&core, Snapshot).await;
    assert_eq!(snap["tasks"][0]["status"], "blocked");
    let decide = Decide {
        id: snap["approvals"][0]["id"].as_str().unwrap().into(),
        allow: true,
    };
    assert!(
        core.execute(Role::Bridge, "local", decide.clone())
            .await
            .is_err()
    );
    assert!(
        core.execute(
            Role::Bridge,
            "local",
            Cancel {
                id: child["id"].as_str().unwrap().into()
            }
        )
        .await
        .is_err()
    );
    run(&core, decide).await;
    let worker = core.start();
    wait_for(&core, 2).await;
    worker.abort();
}
#[tokio::test]
async fn memory_fts_revisions_proposals_and_delete() {
    let (_dir, core) = db().await;
    let id = run(
        &core,
        Remember {
            content: "Release Thursday".into(),
            kind: "fact".into(),
            private: true,
            propose: false,
        },
    )
    .await["id"]
        .as_str()
        .unwrap()
        .to_owned();
    run(
        &core,
        Edit {
            id: id.clone(),
            content: "Release Friday".into(),
        },
    )
    .await;
    assert_eq!(
        run(&core, History { id: id.clone() }).await[0]["previous"],
        "Release Thursday"
    );
    let query = Search {
        query: "Fri".into(),
        source: "user".into(),
    };
    assert_eq!(run(&core, query.clone()).await[0]["id"], id);
    assert_eq!(
        core.execute(Role::Bridge, "local", query.clone())
            .await
            .unwrap(),
        json!([])
    );
    core.execute(
        Role::Bridge,
        "local",
        Remember {
            content: "Shared review".into(),
            kind: "observation".into(),
            private: false,
            propose: true,
        },
    )
    .await
    .unwrap();
    let snap = run(&core, Snapshot).await;
    assert_eq!(snap["memory"].as_array().unwrap().len(), 1);
    run(
        &core,
        Decide {
            id: snap["approvals"][0]["id"].as_str().unwrap().into(),
            allow: true,
        },
    )
    .await;
    assert_eq!(
        core.execute(
            Role::Bridge,
            "local",
            Search {
                query: "review".into(),
                source: "mcp".into()
            }
        )
        .await
        .unwrap()[0]["verified"],
        1
    );
    run(&core, Forget { id }).await;
    let snap = run(&core, Snapshot).await;
    run(
        &core,
        Decide {
            id: snap["approvals"][0]["id"].as_str().unwrap().into(),
            allow: true,
        },
    )
    .await;
    assert_eq!(run(&core, query).await, json!([]));
}
#[tokio::test]
async fn schedules_and_events_cannot_recurse() {
    let (_dir, core) = db().await;
    let a = agent(&core, "Orchestrator").await;
    for trigger in ["completed", "interval"] {
        run(
            &core,
            Automate {
                title: "Digest".into(),
                agent: a.clone(),
                trigger: trigger.into(),
                minutes: 1,
            },
        )
        .await;
    }
    sqlx::query("UPDATE automations SET next_run=1 WHERE trigger='interval'")
        .execute(&core.pool)
        .await
        .unwrap();
    run(&core, create(&a, "Start")).await;
    let worker = core.start();
    wait_for(&core, 3).await;
    tokio::time::sleep(Duration::from_millis(80)).await;
    assert_eq!(run(&core, Tasks).await.as_array().unwrap().len(), 3);
    worker.abort();
}

mod policy;

#[tokio::test]
async fn inbox_lease_expiry_and_workspace_fences() {
    let (_dir, core) = db().await;
    let pair = Pair {
        name: "Guest".into(),
        platform: "custom".into(),
        mode: "token".into(),
        scopes: vec!["inbox".into(), "work".into()],
        issuer: String::new(),
        subject: String::new(),
        client: String::new(),
    };
    assert!(
        core.execute(Role::Owner, "demo", pair.clone())
            .await
            .is_err()
    );
    let contact = run(&core, pair).await;
    let proof = engram_protocol::token_proof(contact["token"].as_str().unwrap());
    let op = |operation: &str, args: Value| Gateway {
        proof: proof.clone(),
        operation: operation.into(),
        body: args.to_string(),
    };
    let check = op("agent.get_capabilities", json!({}));
    assert!(
        core.execute(Role::Owner, "local", check.clone())
            .await
            .is_err()
    );
    assert!(core.execute(Role::Gateway, "demo", check).await.is_err());
    assert!(
        core.execute(Role::Gateway, "local", Snapshot)
            .await
            .is_err()
    );
    let id = run(&core, create(contact["id"].as_str().unwrap(), "Draft")).await["id"].clone();
    let claim = op("tasks.claim", json!({"id":id,"key":"a"}));
    let lease = core
        .execute(Role::Gateway, "local", claim.clone())
        .await
        .unwrap();
    let mut tx = core.pool.begin().await.unwrap();
    sqlx::query("UPDATE leases SET expires=1")
        .execute(&mut *tx)
        .await
        .unwrap();
    assert!(inbox::recover(&mut tx).await.unwrap().1);
    tx.commit().await.unwrap();
    assert!(core.execute(Role::Gateway, "local", claim).await.is_err());
    assert_eq!(
        core.execute(Role::Gateway, "local", op("inbox.list", json!({})))
            .await
            .unwrap()[0]["task"],
        id
    );
    let fresh = core
        .execute(
            Role::Gateway,
            "local",
            op("tasks.claim", json!({"id":id,"key":"b"})),
        )
        .await
        .unwrap();
    assert_ne!(lease["lease"], fresh["lease"]);
    assert!(
        core.execute(
            Role::Gateway,
            "local",
            op(
                "tasks.submit_result",
                json!({"id":id,"lease":lease["lease"],"summary":"Stale","key":"c"})
            )
        )
        .await
        .is_err()
    );
}
#[tokio::test]
async fn manual_handoff_approval_and_revision_conflict() {
    let (_dir, core) = db().await;
    let pair = |name: &str, mode: &str| Pair {
        name: name.into(),
        platform: "duet".into(),
        mode: mode.into(),
        scopes: vec!["inbox".into(), "work".into()],
        issuer: String::new(),
        subject: String::new(),
        client: String::new(),
    };
    let manual = run(&core, pair("Manual", "manual")).await;
    let reader = run(&core, pair("Reader", "token")).await;
    let id = run(&core, create(manual["id"].as_str().unwrap(), "Draft")).await["id"]
        .as_str()
        .unwrap()
        .to_owned();
    let mut review = create(reader["id"].as_str().unwrap(), "Review");
    if let Create {
        ref mut after,
        ref mut approval,
        ..
    } = review
    {
        *after = Some(id.clone());
        *approval = true;
    }
    run(&core, review).await;
    let submit = ManualResult {
        id,
        summary: "Pending release".into(),
        artifact: String::new(),
        key: "one".into(),
    };
    run(&core, submit.clone()).await;
    run(&core, submit).await;
    let inbox = Gateway {
        proof: engram_protocol::token_proof(reader["token"].as_str().unwrap()),
        operation: "inbox.list".into(),
        body: "{}".into(),
    };
    assert_eq!(
        core.execute(Role::Gateway, "local", inbox.clone())
            .await
            .unwrap(),
        json!([])
    );
    let snap = run(&core, Snapshot).await;
    run(
        &core,
        Decide {
            id: snap["approvals"][0]["id"].as_str().unwrap().into(),
            allow: true,
        },
    )
    .await;
    assert_eq!(
        core.execute(Role::Gateway, "local", inbox)
            .await
            .unwrap()
            .as_array()
            .unwrap()
            .len(),
        2
    );
    let mem = run(
        &core,
        Remember {
            content: "One".into(),
            kind: "fact".into(),
            private: false,
            propose: false,
        },
    )
    .await;
    let rev = run(&core, Snapshot).await["memory"][0]["updated"].to_string();
    let edit = EditRevision {
        id: mem["id"].as_str().unwrap().into(),
        expected: rev,
        content: "Two".into(),
    };
    run(&core, edit.clone()).await;
    assert!(core.execute(Role::Owner, "local", edit).await.is_err());
}
#[tokio::test]
async fn loopback_discovery_and_approved_execution() {
    use axum::{
        Json, Router,
        routing::{get, post},
    };
    let (_dir, core) = db().await;
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let router = Router::new()
        .route(
            "/v1/models",
            get(|| async { Json(json!({"data":[{"id":"local-test"}]})) }),
        )
        .route(
            "/v1/chat/completions",
            post(|Json(body): Json<Value>| async move {
                assert_eq!(body["model"], "local-test");
                Json(json!({"choices":[{"message":{"content":"Ready"}}]}))
            }),
        );
    let http = tokio::spawn(async move { axum::serve(listener, router).await.unwrap() });
    let scheduler = core.start();
    assert_eq!(
        run(
            &core,
            Models {
                runtime: "ollama".into(),
                port,
                secret: String::new()
            }
        )
        .await,
        json!(["local-test"])
    );
    let agent = run(
        &core,
        LocalWorker {
            name: "Local".into(),
            runtime: "custom".into(),
            model: "local-test".into(),
            port,
            secret: String::new(),
        },
    )
    .await;
    run(&core, create(agent["id"].as_str().unwrap(), "Try")).await;
    let snap = run(&core, Snapshot).await;
    assert_eq!(snap["tasks"][0]["status"], "waiting_for_approval");
    run(
        &core,
        Decide {
            id: snap["approvals"][0]["id"].as_str().unwrap().into(),
            allow: true,
        },
    )
    .await;
    assert!(
        wait_for(&core, 1).await[0]["report"]
            .as_str()
            .unwrap()
            .contains("Ready")
    );
    http.abort();
    scheduler.abort();
}

#[tokio::test]
async fn upgrade_preserves_existing_inbox_privacy_and_review_queue() -> Result<()> {
    use sqlx::Connection;
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("previous.db");
    let mut db = Db::connect_with(
        &SqliteConnectOptions::new()
            .filename(&path)
            .create_if_missing(true)
            .foreign_keys(true),
    )
    .await?;
    let mut old = sqlx::migrate!("../../migrations");
    old.migrations =
        std::borrow::Cow::Owned(old.iter().filter(|m| m.version <= 3).cloned().collect());
    old.run(&mut db).await?;
    let peer = inbox::pair(
        &mut db,
        "local",
        Pair {
            name: "Duet".into(),
            platform: "duet".into(),
            mode: "token".into(),
            scopes: vec!["inbox".into(), "search".into()],
            issuer: String::new(),
            subject: String::new(),
            client: String::new(),
        },
    )
    .await?;
    let id = peer["id"].as_str().unwrap();
    let proof = engram_protocol::token_proof(peer["token"].as_str().unwrap());
    sqlx::query("INSERT INTO messages(workspace,sender,recipient,content,time,kind) VALUES('local','user',?,'Existing message',1,'note')").bind(id).execute(&mut db).await?;
    memory::remember(
        &mut db,
        "local",
        "Only the owner",
        "fact",
        true,
        false,
        "user",
    )
    .await?;
    memory::remember(&mut db, "local", "Needs review", "fact", false, true, "mcp").await?;
    db.close().await?;
    let core = Core::open(&path).await?;
    let snapshot = run(&core, Snapshot).await;
    assert_eq!(snapshot["approvals"][0]["status"], "pending");
    assert_eq!(snapshot["memory"][0]["private"], 1);
    let gateway = |op: &str| Command::Gateway {
        proof: proof.clone(),
        operation: op.into(),
        body: json!({"query":""}).to_string(),
    };
    let inbox = core
        .execute(Role::Gateway, "local", gateway("inbox.list"))
        .await?;
    assert_eq!(inbox[0]["sender_name"], "Owner");
    assert_eq!(inbox[0]["conversation_id"], inbox[0]["id"]);
    assert_eq!(
        core.execute(Role::Gateway, "local", gateway("memory.search"))
            .await?,
        json!([])
    );
    assert_eq!(
        core.execute(Role::Gateway, "local", gateway("events.since"))
            .await?["unread"],
        1
    );
    run(
        &core,
        Pickup {
            id: id.into(),
            enabled: true,
        },
    )
    .await;
    let assignment = run(&core, create(id, "Check retained profile")).await;
    assert_eq!(
        core.execute(Role::Gateway, "local", gateway("tasks.list"))
            .await?[0]["id"],
        assignment["id"]
    );
    assert!(
        core.execute(
            Role::Owner,
            "local",
            Pickup {
                id: id.into(),
                enabled: false
            }
        )
        .await
        .is_err()
    );
    run(
        &core,
        Cancel {
            id: assignment["id"].as_str().unwrap().to_owned(),
        },
    )
    .await;
    run(
        &core,
        Pickup {
            id: id.into(),
            enabled: false,
        },
    )
    .await;
    assert!(
        core.execute(Role::Gateway, "local", gateway("tasks.list"))
            .await
            .is_err()
    );
    Ok(())
}
#[tokio::test]
async fn event_paging_ignores_unrelated_messages_and_revoked_waits() -> Result<()> {
    let (_dir, core) = db().await;
    let account = run(
        &core,
        Pair {
            name: "Muse".into(),
            platform: "muse".into(),
            mode: "token".into(),
            scopes: vec!["inbox".into()],
            issuer: String::new(),
            subject: String::new(),
            client: String::new(),
        },
    )
    .await;
    let agent = account["id"].as_str().unwrap();
    let proof = engram_protocol::token_proof(account["token"].as_str().unwrap());
    let mut tx = core.pool.begin().await?;
    for n in 0..52 {
        exec!(
            tx,
            "INSERT INTO messages(workspace,sender,recipient,content,time,kind) VALUES('local','user',?,'note',?,'note')",
            if n == 0 { "other" } else { agent },
            now()
        );
    }
    tx.commit().await?;
    let cmd = |op: &str, cursor: i64| Gateway {
        proof: proof.clone(),
        operation: op.into(),
        body: json!({"cursor":cursor}).to_string(),
    };
    let first = core
        .execute(Role::Gateway, "local", cmd("events.since", 0))
        .await?;
    assert_eq!(first["has_more"], true);
    assert_eq!(first["unread"], 51);
    let second = core
        .execute(
            Role::Gateway,
            "local",
            cmd("events.since", first["cursor"].as_i64().unwrap()),
        )
        .await?;
    assert_eq!(second["events"].as_array().unwrap().len(), 1);
    assert_eq!(second["has_more"], false);
    let waiting = core.execute(
        Role::Gateway,
        "local",
        cmd("inbox.wait", second["cursor"].as_i64().unwrap()),
    );
    let revoke = async {
        tokio::time::sleep(Duration::from_millis(20)).await;
        run(&core, Revoke { id: agent.into() }).await
    };
    let (result, _) = tokio::time::timeout(Duration::from_secs(2), async {
        tokio::join!(waiting, revoke)
    })
    .await?;
    assert!(result.is_err());
    Ok(())
}

#[tokio::test]
async fn transfer_only_permanent_shared_entries_and_review_edits() -> Result<()> {
    let (_a, first) = db().await;
    let (_b, second) = db().await;
    for private in [false, true] {
        run(
            &first,
            Remember {
                kind: "fact".into(),
                content: if private {
                    "Private".into()
                } else {
                    "Public".into()
                },
                private,
                propose: false,
            },
        )
        .await;
    }
    let page = SharedPage {
        after: String::new(),
    };
    assert!(
        first
            .execute(Role::Bridge, "local", page.clone())
            .await
            .is_err()
    );
    let shared = run(&first, page.clone()).await;
    assert_eq!(shared.as_array().unwrap().len(), 1);
    let propose = ImportNote {
        note: shared[0].clone(),
    };
    assert!(
        second
            .execute(Role::Bridge, "local", propose.clone())
            .await
            .is_err()
    );
    assert_eq!(run(&second, propose.clone()).await, "proposed");
    assert_eq!(run(&second, page.clone()).await, json!([]));
    let approve_pending = async || {
        let id = run(&second, Snapshot).await["approvals"][0]["id"]
            .as_str()
            .unwrap()
            .to_owned();
        run(&second, Decide { id, allow: true }).await;
    };
    approve_pending().await;
    assert_eq!(run(&second, propose).await, "skipped");
    let mut note = shared[0].clone();
    note["content"] = json!("Update");
    assert_eq!(run(&second, ImportNote { note }).await, "proposed");
    assert_eq!(run(&second, page.clone()).await[0]["content"], "Public");
    approve_pending().await;
    let back = run(&second, page).await;
    assert_eq!(back[0]["content"], "Update");
    assert_eq!(back[0]["portable_id"], shared[0]["portable_id"]);
    Ok(())
}

#[tokio::test]
async fn local_inbox_approval_automatic_limit_and_reply_delivery() -> Result<()> {
    use axum::{Json, Router, routing::post};
    let (_dir, core) = db().await;
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await?;
    let port = listener.local_addr()?.port();
    let http = tokio::spawn(async move {
        let server = Router::new().route(
            "/v1/chat/completions",
            post(|Json(body): Json<Value>| async move {
                assert_eq!(body["model"], "local-test");
                assert!(body["messages"].to_string().contains("Synthetic"));
                Json(json!({"choices":[{"message":{"content":"Model answered"}}]}))
            }),
        );
        axum::serve(listener, server).await.unwrap();
    });
    let agent = run(
        &core,
        LocalWorker {
            name: "Studio".into(),
            runtime: "lmstudio".into(),
            model: "local-test".into(),
            port,
            secret: String::new(),
        },
    )
    .await;
    let worker = agent["id"].as_str().unwrap();
    let set = |mode: &str| WorkerInbox {
        id: worker.into(),
        mode: mode.into(),
    };
    let peer = run(
        &core,
        Pair {
            name: "Muse".into(),
            platform: "muse".into(),
            mode: "token".into(),
            scopes: vec!["inbox".into(), "messages".into()],
            issuer: String::new(),
            subject: String::new(),
            client: String::new(),
        },
    )
    .await;
    let proof = engram_protocol::token_proof(peer["token"].as_str().unwrap());
    let op = |operation: &str, args: Value| Gateway {
        proof: proof.clone(),
        operation: operation.into(),
        body: args.to_string(),
    };
    let send = |key: &str| {
        op(
            "messages.send",
            json!({"key":key,"content":"Synthetic test","to":worker}),
        )
    };
    let gateway = |cmd| core.execute(Role::Gateway, "local", cmd);
    assert!(gateway(send("one")).await.is_err());
    assert!(gateway(set("auto")).await.is_err());
    assert!(
        core.execute(Role::Bridge, "local", set("auto"))
            .await
            .is_err()
    );
    run(&core, set("review")).await;
    let dir = gateway(op("workspace.get_context", json!({}))).await?;
    assert!(
        dir["peers"]
            .as_array()
            .unwrap()
            .iter()
            .any(|w| w["id"] == worker && w["worker_inbox"] == "review")
    );
    let original = gateway(send("one")).await?;
    assert_eq!(original["receipt"], "waiting_for_approval");
    assert_eq!(original, gateway(send("one")).await?);
    let snap = run(&core, Snapshot).await;
    assert_eq!(snap["tasks"].as_array().unwrap().len(), 1);
    let scheduler = core.start();
    run(
        &core,
        Decide {
            id: snap["approvals"][0]["id"].as_str().unwrap().into(),
            allow: true,
        },
    )
    .await;
    wait_for(&core, 1).await;
    let inbox = gateway(op("inbox.list", json!({}))).await?;
    assert_eq!(inbox[0]["content"], "Model answered");
    assert_eq!(inbox[0]["reply_to"], original["id"]);
    run(&core, set("auto")).await;
    let request=gateway(op("tasks.request",json!({"key":"formal","to":worker,"title":"Draft","brief":"Synthetic request","constraints":"No tools"}))).await?;
    assert_eq!(request["status"], "waiting_for_approval");
    for n in 1..=7 {
        let response = gateway(send(&format!("auto-{n}"))).await?;
        assert_eq!(response["queued"], n <= 6);
    }
    wait_for(&core, 7).await;
    let results = gateway(op("inbox.list", json!({}))).await?;
    assert_eq!(results.as_array().unwrap().len(), 7);
    run(&core, set("off")).await;
    assert!(gateway(send("later")).await.is_err());
    scheduler.abort();
    http.abort();
    Ok(())
}

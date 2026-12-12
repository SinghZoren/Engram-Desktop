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

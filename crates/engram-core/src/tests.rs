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

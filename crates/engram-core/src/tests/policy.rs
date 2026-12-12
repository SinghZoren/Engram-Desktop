use super::*;
#[tokio::test]
async fn paid_worker_is_gated_even_after_a_dependency() {
    let (_dir, core) = db().await;
    let first = agent(&core, "First").await;
    let cloud = run(
        &core,
        Register {
            name: "Cloud".into(),
            provider: "openai".into(),
            model: "example".into(),
            description: "".into(),
        },
    )
    .await["id"]
        .as_str()
        .unwrap()
        .to_owned();
    let id = run(&core, create(&first, "Prepare")).await["id"]
        .as_str()
        .unwrap()
        .to_owned();
    let mut task = create(&cloud, "Review");
    if let Create { after, .. } = &mut task {
        *after = Some(id)
    }
    run(&core, task).await;
    let worker = core.start();
    let list = wait_for(&core, 1).await;
    worker.abort();
    let _ = worker.await;
    let paid = list
        .as_array()
        .unwrap()
        .iter()
        .find(|t| t["agent"] == cloud)
        .unwrap();
    assert_eq!(paid["status"], "waiting_for_approval");
    assert_eq!(paid["attempts"], 0);
    let request = run(&core, Snapshot).await["approvals"][0]["id"]
        .as_str()
        .unwrap()
        .to_owned();
    run(
        &core,
        Decide {
            id: request,
            allow: true,
        },
    )
    .await;
    // Simulate claim and interruption in SQL. Never contact the real provider.
    sqlx::query("UPDATE tasks SET status='running',attempts=1 WHERE agent=?")
        .bind(&cloud)
        .execute(&core.pool)
        .await
        .unwrap();
    sqlx::query("UPDATE tasks SET status='failed' WHERE agent=?")
        .bind(&cloud)
        .execute(&core.pool)
        .await
        .unwrap();
    run(
        &core,
        Retry {
            id: paid["id"].as_str().unwrap().into(),
        },
    )
    .await;
    sqlx::query("UPDATE tasks SET status='queued' WHERE agent=?")
        .bind(&cloud)
        .execute(&core.pool)
        .await
        .unwrap();
    assert!(
        sqlx::query("UPDATE tasks SET status='running' WHERE agent=?")
            .bind(&cloud)
            .execute(&core.pool)
            .await
            .is_err()
    );
}
#[tokio::test]
async fn rejected_permissions_inactive_agents_and_cancelled_tasks() {
    let (_dir, core) = db().await;
    let a = agent(&core, "Worker").await;
    let external = run(
        &core,
        Register {
            name: "External".into(),
            provider: "external".into(),
            model: String::new(),
            description: String::new(),
        },
    )
    .await;
    assert!(
        core.execute(
            Role::Owner,
            "local",
            create(external["id"].as_str().unwrap(), "test")
        )
        .await
        .is_err()
    );
    let id = run(&core, create(&a, "Cancel")).await["id"]
        .as_str()
        .unwrap()
        .into();
    run(&core, Cancel { id }).await;
    run(
        &core,
        SetAgent {
            id: a.clone(),
            enabled: false,
        },
    )
    .await;
    assert!(
        core.execute(Role::Owner, "local", create(&a, "test"))
            .await
            .is_err()
    );
    assert!(
        core.execute(Role::Bridge, "local", Startup { enabled: None })
            .await
            .is_err()
    );
    assert!(core.execute(Role::Bridge, "local", Shutdown).await.is_err());
    assert_eq!(run(&core, Tasks).await[0]["status"], "cancelled");
}
#[tokio::test]
async fn persistent_mock_failure_stops_after_two_attempts() {
    let (_dir, core) = db().await;
    let a = agent(&core, "Worker").await;
    run(&core, create(&a, "Test [fail]")).await;
    let worker = core.start();
    for _ in 0..100 {
        let list = run(&core, Tasks).await;
        if list[0]["status"] == "failed" {
            assert_eq!(list[0]["attempts"], 2);
            worker.abort();
            return;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    panic!("Worker did not stop");
}

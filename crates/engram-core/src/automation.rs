use super::*;
pub async fn add(
    db: &mut Db,
    ws: &str,
    title: &str,
    agent: &str,
    trigger: &str,
    minutes: i32,
) -> Result<String> {
    validate(title, 180)?;
    agents::available(db, ws, agent).await?;
    ensure!((1..=525600).contains(&minutes), "Choose a valid interval");
    let id = uid();
    let n: i64 = sqlx::query_scalar("SELECT count(*) FROM automations WHERE workspace=?")
        .bind(ws)
        .fetch_one(&mut *db)
        .await?;
    ensure!(n < 32, "Automation limit reached");
    exec!(
        db,
        "INSERT INTO automations(id,workspace,title,agent,trigger,minutes,next_run) VALUES(?,?,?,?,?,?,?)",
        &id,
        ws,
        title,
        agent,
        trigger,
        minutes,
        (trigger == "interval").then(|| now() + i64::from(minutes) * 60000)
    );
    Ok(id)
}
pub async fn fire(db: &mut Db, ws: &str, id: &str) -> Result<()> {
    let (title, agent): (String, String) = sqlx::query_as(
        "SELECT title,agent FROM automations WHERE workspace=? AND id=? AND enabled",
    )
    .bind(ws)
    .bind(id)
    .fetch_optional(&mut *db)
    .await?
    .context("Automation disabled")?;
    exec!(
        db,
        "UPDATE automations SET next_run=CASE WHEN trigger='interval' THEN ?+minutes*60000 END WHERE id=?",
        now(),
        id
    );
    let active: i64 =
        sqlx::query_scalar("SELECT count(*) FROM tasks WHERE automation=? AND finished IS NULL")
            .bind(id)
            .fetch_one(&mut *db)
            .await?;
    if active != 0 || agents::available(db, ws, &agent).await.is_err() {
        return Ok(());
    }
    let count: i64 =
        sqlx::query_scalar("SELECT count(*) FROM tasks WHERE workspace=? AND finished IS NULL")
            .bind(ws)
            .fetch_one(&mut *db)
            .await?;
    if count >= 100 {
        return Ok(());
    }
    engine::NewTask {
        title,
        description: "".into(),
        agent,
        priority: 2,
        then: None,
        after: None,
        approval: false,
        key: uid(),
        automation: Some(id.into()),
    }
    .insert(db, ws, "automation")
    .await?;
    exec!(
        db,
        "UPDATE automations SET last_run=? WHERE id=?",
        now(),
        id
    );
    Ok(())
}
pub async fn completed(db: &mut Db, ws: &str) -> Result<()> {
    let ids = sqlx::query_scalar::<_, String>(
        "SELECT id FROM automations WHERE workspace=? AND enabled AND trigger='completed'",
    )
    .bind(ws)
    .fetch_all(&mut *db)
    .await?;
    for id in ids {
        fire(db, ws, &id).await?;
    }
    Ok(())
}
pub async fn due(db: &mut Db) -> Result<(Duration, bool)> {
    let list = sqlx::query_as::<_, (String, String)>(
        "SELECT workspace,id FROM automations WHERE enabled AND next_run<=?",
    )
    .bind(now())
    .fetch_all(&mut *db)
    .await?;
    let fired = !list.is_empty();
    for (ws, id) in list {
        fire(db, &ws, &id).await?;
    }
    let next: Option<i64> =
        sqlx::query_scalar("SELECT min(next_run) FROM automations WHERE enabled")
            .fetch_one(db)
            .await?;
    let ms = next
        .map(|n| (n - now()).clamp(1, 3600000))
        .unwrap_or(86400000);
    Ok((Duration::from_millis(ms as u64), fired))
}

use super::*;
pub async fn load(db: &mut Db) -> Result<()> {
    let ws = "demo";
    if sqlx::query_scalar::<_, i64>("SELECT count(*) FROM agents WHERE workspace='demo'")
        .fetch_one(&mut *db)
        .await?
        > 0
    {
        return Ok(());
    }
    let mut agents = vec![];
    for (name, desc) in [
        ("Research", "Research & synthesis"),
        ("Editor", "Writing & editing"),
        ("Design", "Design review"),
        ("Planning", "Workflow coordination"),
    ] {
        agents.push(agents::register(db, ws, name, "mock", "", desc).await?);
    }
    for (i, title) in [
        "Map release dependencies",
        "Summarize user interviews",
        "Audit onboarding screens",
        "Draft the product brief",
        "Prepare weekly digest",
        "Review release notes",
        "Organize research findings",
    ]
    .iter()
    .enumerate()
    {
        let id = engine::NewTask {
            title: title.to_string(),
            description: "Example workflow for the demo studio.".into(),
            agent: agents[i % 4].clone(),
            priority: 2,
            then: (i == 6).then(|| agents[1].clone()),
            after: None,
            approval: i == 4,
            key: uid(),
            automation: None,
        }
        .insert(db, ws, "user")
        .await?;
        if i < 4 {
            let time = now() - [17, 12, 7, 3][i] * 3600000;
            exec!(
                db,
                "UPDATE tasks SET created=?,started=?,updated=?,status='running',attempts=1 WHERE id=?",
                time,
                time,
                time,
                &id
            );
            exec!(
                db,
                "UPDATE tasks SET status='completed',progress=100,detail='Simulated result saved',finished=?,updated=?,report=? WHERE id=?",
                time + 3000,
                time + 3000,
                json!({"summary":"Example result from the simulated workspace.","simulated":true})
                    .to_string(),
                &id
            );
            exec!(
                db,
                "UPDATE events SET time=? WHERE task=? AND kind='queued'",
                time,
                &id
            );
        }
    }
    memory::remember(
        db,
        ws,
        "Publish the studio digest on Fridays.",
        "preference",
        false,
        false,
        "user",
    )
    .await?;
    memory::remember(
        db,
        ws,
        "The next design review covers keyboard navigation.",
        "observation",
        false,
        true,
        "Design",
    )
    .await?;
    for (from, to, text) in [
        (
            0,
            1,
            "The interviews are in. Three people couldn’t find the keyboard shortcuts.",
        ),
        (
            1,
            2,
            "Can we link the shortcuts directly from the empty screen?",
        ),
        (
            2,
            1,
            "Yes. I’ll put the shortcut guide beside the search field.",
        ),
    ] {
        exec!(
            db,
            "INSERT INTO messages(workspace,sender,recipient,kind,content,time) VALUES(?,?,?,?,?,?)",
            ws,
            &agents[from],
            &agents[to],
            "note",
            text,
            now()
        );
    }
    automation::add(db, ws, "Build a weekly summary", &agents[3], "manual", 60).await?;
    Ok(())
}

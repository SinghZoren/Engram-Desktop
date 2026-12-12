use super::*;
trait SearchQuery {
    fn expression(&self) -> String;
}
struct FullText<'a>(&'a str);
impl SearchQuery for FullText<'_> {
    fn expression(&self) -> String {
        self.0
            .split_whitespace()
            .take(20)
            .map(|term| format!("\"{}\"*", term.replace('"', "\"\"")))
            .collect::<Vec<_>>()
            .join(" AND ")
    }
}
pub async fn search(
    db: &mut Db,
    ws: &str,
    owner: bool,
    q: &str,
    source: &str,
) -> Result<Vec<Value>> {
    ensure!(q.len() <= 512, "Query too long");
    let expr = FullText(q).expression();
    Ok(rows!(
        db,
        "SELECT m.* FROM memory m WHERE workspace=? AND verified=1 AND (? OR private=0) AND (?='' OR source=?) AND (?='' OR m.rowid IN (SELECT rowid FROM memory_fts WHERE memory_fts MATCH ?)) ORDER BY updated DESC LIMIT 200",
        ws,
        owner,
        source,
        source,
        &expr,
        &expr
    ))
}
pub async fn remember(
    db: &mut Db,
    ws: &str,
    content: &str,
    kind: &str,
    private: bool,
    propose: bool,
    source: &str,
) -> Result<String> {
    validate(content, 4096)?;
    let id = uid();
    exec!(
        db,
        "INSERT INTO memory VALUES(?,?,?,?,?,?,?,?,?,?)",
        &id,
        ws,
        content,
        kind,
        source,
        if propose { "proposal" } else { "owner entry" },
        !propose,
        private,
        now(),
        now()
    );
    if propose {
        approve(db, ws, "verify", &id, source, "Memory proposal", content).await?;
    }
    Ok(id)
}
pub async fn edit(db: &mut Db, ws: &str, id: &str, content: &str) -> Result<()> {
    validate(content, 4096)?;
    changed(exec!(
        db,
        "INSERT INTO revisions(memory,previous,content,editor,time) SELECT id,content,?,'user',? FROM memory WHERE id=? AND workspace=? AND verified AND NOT EXISTS(SELECT 1 FROM approvals WHERE resource=? AND status='pending')",
        content,
        now(),
        id,
        ws,
        id
    ))?;
    exec!(
        db,
        "UPDATE memory SET content=?,updated=max(updated+1,?) WHERE id=? AND workspace=?",
        content,
        now(),
        id,
        ws
    );
    Ok(())
}
pub async fn forget(db: &mut Db, ws: &str, id: &str) -> Result<()> {
    let text: String =
        sqlx::query_scalar("SELECT content FROM memory WHERE workspace=? AND id=? AND verified=1")
            .bind(ws)
            .bind(id)
            .fetch_one(&mut *db)
            .await?;
    approve(
        db,
        ws,
        "delete",
        id,
        "user",
        "Delete record and revisions",
        &text,
    )
    .await
}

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
    reader: &str,
    q: &str,
    source: &str,
) -> Result<Vec<Value>> {
    ensure!(q.len() <= 512, "Query too long");
    let expr = FullText(q).expression();
    let mut rows = rows!(
        db,
        "SELECT m.*, coalesce((SELECT name FROM agents WHERE id=m.source),m.source) AS source_name FROM memory m WHERE workspace=? AND verified=1 AND (?='user' OR ((private=0 OR reader=?) AND coalesce(json_extract(metadata,'$.expires'),9223372036854775807)>?)) AND (?='' OR source=?) AND (?='' OR m.rowid IN (SELECT rowid FROM memory_fts WHERE memory_fts MATCH ?)) ORDER BY updated DESC LIMIT 200",
        ws,
        reader,
        reader,
        now(),
        source,
        source,
        &expr,
        &expr
    );
    for m in &mut rows {
        m["metadata"] = serde_json::from_str(m["metadata"].as_str().unwrap())?;
    }
    Ok(rows)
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
        "INSERT INTO memory(id,workspace,content,kind,source,provenance,verified,private,created,updated) VALUES(?,?,?,?,?,?,?,?,?,?)",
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

pub async fn readable(db: &mut Db, id: &str, target: &str) -> Result<Option<Value>> {
    Ok(rows!(db,"SELECT * FROM memory WHERE id=? AND workspace='local' AND verified AND (private=0 OR reader=?) AND coalesce(json_extract(metadata,'$.expires'),9223372036854775807)>?",target,id,now()).pop())
}
pub async fn accessible(db: &mut Db, id: &str, target: &str) -> Result<Value> {
    readable(db, id, target)
        .await?
        .context("That memory is unavailable")
}
pub async fn audience(db: &mut Db, ws: &str, id: &str, who: &str) -> Result<()> {
    let reader = match who {
        "private" | "shared" => None,
        agent => {
            ensure!(ws == "local", "Select a local assistant");
            collaboration::peer(db, "user", agent, "search").await?;
            Some(agent)
        }
    };
    changed(exec!(
        db,
        "UPDATE memory SET private=?,reader=? WHERE id=? AND workspace=?",
        who != "shared",
        reader,
        id,
        ws
    ))
}
pub async fn propose(db: &mut Db, id: &str, scopes: &str, a: &Value) -> Result<Value> {
    use collaboration::{has, optional, strings};
    let source = optional(a, "source", 512)?.unwrap_or("unspecified");
    let op = a["action"].as_str().unwrap_or("add");
    let proposal = match op {
        "add" => {
            let text = inbox::field(a, "content", 4096)?;
            let kind = a["kind"].as_str().unwrap_or("observation");
            ensure!(
                matches!(kind, "fact" | "observation" | "hypothesis" | "preference"),
                "Invalid memory type"
            );
            let expires = a["expires"].as_i64();
            ensure!(
                expires.is_none_or(|d| d > now()),
                "Expiry must be a future Unix timestamp in milliseconds"
            );
            let confidence = a["confidence"].as_u64();
            ensure!(
                confidence.is_none_or(|c| c <= 100),
                "Use a confidence percentage from 0 to 100"
            );
            let related = strings(a, "related", 10, 64)?;
            for link in &related {
                ensure!(
                    has(scopes, "search") && accessible(db, id, link).await?["private"] == 0,
                    "Link only shared entries"
                );
            }
            let metadata = json!({"project":optional(a,"project",100)?,"tags":strings(a,"tags",12,64)?,"confidence":confidence,"expires":expires,"related":related});
            let p = remember(db, "local", text, kind, false, true, id).await?;
            exec!(
                db,
                "UPDATE memory SET provenance=?,metadata=? WHERE id=?",
                source,
                metadata.to_string(),
                &p
            );
            p
        }
        "edit" | "delete" => {
            ensure!(has(scopes, "search"), "Search permission required");
            let target = inbox::field(a, "target", 64)?;
            let current = accessible(db, id, target).await?;
            let expected = a["expected"]
                .as_i64()
                .context("Provide the updated timestamp of the version you read")?;
            ensure!(
                current["updated"] == expected,
                "Version conflict. Search for the current entry first."
            );
            if op == "delete" {
                approve(
                    db,
                    "local",
                    "delete",
                    target,
                    id,
                    "Delete record and revisions",
                    current["content"].as_str().unwrap(),
                )
                .await?;
                target.to_owned()
            } else {
                let proposed = inbox::field(a, "content", 4096)?;
                let p = uid();
                exec!(
                    db,
                    "INSERT INTO amendments VALUES(?,?,?,?,?,?)",
                    &p,
                    target,
                    expected,
                    id,
                    proposed,
                    source
                );
                approve(
                    db,
                    "local",
                    "verify",
                    &p,
                    id,
                    "Edit a vault entry",
                    proposed,
                )
                .await?;
                p
            }
        }
        _ => bail!("Choose add, edit or delete"),
    };
    Ok(json!({"proposal":proposal,"status":"pending"}))
}
pub async fn apply_amendment(db: &mut Db, id: &str, allow: bool) -> Result<bool> {
    let Some((target, expected, editor, body, source)) =
        sqlx::query_as::<_, (String, i64, String, String, String)>(
            "SELECT target,expected,source,content,provenance FROM amendments WHERE id=?",
        )
        .bind(id)
        .fetch_optional(&mut *db)
        .await?
    else {
        return Ok(false);
    };
    if allow {
        let current = accessible(db, &editor, &target).await?;
        ensure!(
            current["updated"] == expected,
            "Version conflict. Reject this proposal and request an updated edit."
        );
        edit(db, "local", &target, &body).await?;
        exec!(
            db,
            "UPDATE revisions SET editor=? WHERE id=last_insert_rowid() AND memory=?",
            &editor,
            &target
        );
        exec!(
            db,
            "UPDATE memory SET source=?,provenance=? WHERE id=?",
            editor,
            source,
            target
        );
    }
    Ok(true)
}

pub async fn import(db: &mut Db, note: &Value) -> Result<Value> {
    use inbox::field;
    let portable = Uuid::parse_str(field(note, "portable_id", 36)?)?.to_string();
    let text = field(note, "content", 4096)?;
    let kind = field(note, "kind", 32)?;
    ensure!(
        matches!(kind, "preference" | "observation" | "fact" | "hypothesis"),
        "Invalid note type"
    );
    let digest = engram_protocol::digest(&json!([portable, text]).to_string());
    let current = rows!(
        db,
        "SELECT id,verified,private,content,updated FROM memory WHERE id=? OR sync_id=?",
        &portable,
        &portable
    )
    .pop();
    if let Some(m) = &current {
        if m["private"] == 1 || m["content"] == text {
            return Ok(json!("skipped"));
        }
        if m["verified"] != 1 {
            return Ok(json!("pending"));
        }
    }
    if exec!(db, "INSERT OR IGNORE INTO imports VALUES(?)", digest) == 0 {
        return Ok(json!("skipped"));
    }
    let source = note["provenance"].as_str().unwrap_or("unspecified");
    validate(source, 512)?;
    let provenance = if source.starts_with("Device transfer · ") {
        source.to_owned()
    } else {
        format!(
            "Device transfer · {}",
            &source[..source.floor_char_boundary(480)]
        )
    };
    if let Some(m) = current {
        let proposal = uid();
        exec!(
            db,
            "INSERT INTO amendments VALUES(?,?,?,'transfer',?,?)",
            &proposal,
            m["id"].as_str(),
            m["updated"].as_i64(),
            text,
            provenance
        );
        approve(
            db,
            "local",
            "verify",
            &proposal,
            "transfer",
            "Imported change",
            text,
        )
        .await?;
    } else {
        let id = remember(db, "local", text, kind, false, true, "transfer").await?;
        exec!(
            db,
            "UPDATE memory SET sync_id=?,provenance=? WHERE id=?",
            portable,
            provenance,
            id
        );
    }
    Ok(json!("proposed"))
}

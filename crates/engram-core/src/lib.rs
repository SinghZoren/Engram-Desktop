use anyhow::{Context, Result, bail, ensure};
use engram_protocol::{Command, Role};
use serde_json::{Value, json};
use sqlx::{
    Column, Row, SqliteConnection as Db, SqlitePool, TypeInfo, ValueRef,
    sqlite::{SqliteConnectOptions, SqliteJournalMode, SqlitePoolOptions, SqliteRow},
};
use std::{
    path::Path,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};
use tokio::sync::watch;
use uuid::Uuid;
fn uid() -> String {
    Uuid::new_v4().to_string()
}
fn now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as i64
}
fn validate(text: &str, max: usize) -> Result<()> {
    ensure!(
        !text.trim().is_empty() && text.len() <= max && !text.contains('\0'),
        "Enter between 1 and {max} bytes of text"
    );
    Ok(())
}
fn changed(n: u64) -> Result<()> {
    ensure!(n == 1, "Resource unavailable or state changed");
    Ok(())
}
fn row_json(row: SqliteRow) -> Result<Value> {
    let mut out = json!({});
    for col in row.columns() {
        let index = col.ordinal();
        let raw = row.try_get_raw(index)?;
        out[col.name()] = if raw.is_null() {
            Value::Null
        } else if raw.type_info().name() == "INTEGER" {
            json!(row.try_get::<i64, _>(index)?)
        } else {
            json!(row.try_get::<String, _>(index)?)
        };
    }
    Ok(out)
}
macro_rules! rows {
 ($db:expr,$sql:expr $(,$x:expr)* $(,)?)=>{{
 let list=sqlx::query($sql)$(.bind($x))*.fetch_all(&mut *$db).await?;
 list.into_iter().map(row_json).collect::<Result<Vec<_>>>()?
 }}
}
macro_rules! exec {
 ($db:expr,$sql:expr $(,$x:expr)* $(,)?)=>{{
 sqlx::query($sql)$(.bind($x))*.execute(&mut *$db).await?.rows_affected()
 }}
}
mod agents;
mod automation;
mod demo;
mod engine;
mod memory;
mod startup;

#[derive(Clone)]
pub struct Core {
    pool: SqlitePool,
    revision: watch::Sender<String>,
    started: Instant,
}
fn authorized(role: Role, ws: &str, c: &Command) -> bool {
    use Command::*;
    match role {
        Role::Owner => {
            matches!(ws, "local" | "demo")
                && (ws == "local" || !matches!(c, Credential { .. } | Startup { .. }))
        }
        Role::Bridge => {
            ws == "local"
                && matches!(
                    c,
                    Context
                        | Agents
                        | Tasks
                        | Get { .. }
                        | Search { .. }
                        | Remember {
                            private: false,
                            propose: true,
                            ..
                        }
                        | Post { .. }
                        | Cancel { .. }
                        | Create {
                            then: None,
                            after: None,
                            ..
                        }
                )
        }
    }
}
impl Core {
    pub async fn open(path: &Path) -> Result<Self> {
        let options = SqliteConnectOptions::new()
            .filename(path)
            .create_if_missing(true)
            .journal_mode(SqliteJournalMode::Wal)
            .foreign_keys(true)
            .busy_timeout(Duration::from_secs(5));
        let pool = SqlitePoolOptions::new()
            .max_connections(1)
            .idle_timeout(None)
            .max_lifetime(None)
            .connect_with(options)
            .await?;
        sqlx::migrate!("../../migrations").run(&pool).await?;
        let core = Self {
            pool,
            revision: watch::channel(uid()).0,
            started: Instant::now(),
        };
        let mut tx = core.pool.begin().await?;
        exec!(
            tx,
            "UPDATE tasks SET status='failed',updated=?,finished=?,detail='Interrupted by restart. Review before retrying.' WHERE status='running'",
            now(),
            now()
        );
        tx.commit().await?;
        Ok(core)
    }
    pub fn start(&self) -> tokio::task::JoinHandle<()> {
        let core = self.clone();
        tokio::spawn(async move { core.scheduler().await })
    }
    fn notify(&self) {
        self.revision.send_replace(uid());
    }
    pub async fn execute(&self, role: Role, workspace: &str, command: Command) -> Result<Value> {
        use Command::*;
        let origin = if role == Role::Owner { "user" } else { "mcp" };
        let operation = serde_json::to_value(&command)?["op"]
            .as_str()
            .unwrap_or("unknown")
            .to_owned();
        let allowed = authorized(role, workspace, &command);
        if allowed {
            if let Watch { revision } = command {
                let mut rx = self.revision.subscribe();
                if *rx.borrow_and_update() == revision {
                    let _ = tokio::time::timeout(Duration::from_secs(25), rx.changed()).await;
                }
                return Ok(json!(rx.borrow().clone()));
            }
            if matches!(command, Status) {
                return Ok(
                    json!({"service":"ENGRAM Core","version":env!("CARGO_PKG_VERSION"),"uptime":self.started.elapsed().as_secs(),"workspace":workspace,"protocol":engram_protocol::VERSION}),
                );
            }
        }
        let mut tx = self.pool.begin().await?;
        let read = matches!(
            command,
            Startup { enabled: None }
                | Snapshot
                | Agents
                | Tasks
                | Get { .. }
                | Context
                | Search { .. }
                | History { .. }
        );
        let result = if allowed {
            self.handle(&mut tx, workspace, origin, command).await
        } else {
            Err(anyhow::anyhow!("Permission denied"))
        };
        if result.is_err() {
            tx.rollback().await?;
            tx = self.pool.begin().await?;
        }
        if !read || role == Role::Bridge || !allowed {
            exec!(
                tx,
                "INSERT INTO audit(time,origin,action,resource,outcome,metadata) VALUES(?,?,?,?,?,?)",
                now(),
                origin,
                operation,
                workspace,
                if result.is_ok() { "allowed" } else { "denied" },
                result
                    .as_ref()
                    .ok()
                    .and_then(|v| v["id"].as_str())
                    .unwrap_or("")
            );
        }
        tx.commit().await?;
        if result.is_ok() && !read {
            self.notify()
        }
        result
    }
    async fn handle(&self, db: &mut Db, ws: &str, origin: &str, c: Command) -> Result<Value> {
        use Command::*;
        let owner = origin == "user";
        let result = match c {
            Snapshot => {
                let revision = self.revision.borrow().clone();
                let agents = rows!(
                    db,
                    "SELECT * FROM agents WHERE workspace=? ORDER BY created,rowid",
                    ws
                );
                let tasks = rows!(
                    db,
                    "SELECT * FROM tasks WHERE workspace=? ORDER BY finished IS NULL DESC, created DESC,rowid DESC LIMIT 120",
                    ws
                );
                let events = rows!(
                    db,
                    "SELECT e.*,t.title,t.agent FROM events e JOIN tasks t ON e.task=t.id WHERE t.workspace=? ORDER BY e.id DESC LIMIT 160",
                    ws
                );
                let messages = rows!(
                    db,
                    "SELECT * FROM messages WHERE workspace=? ORDER BY id DESC LIMIT 120",
                    ws
                );
                let memory = memory::search(db, ws, true, "", "").await?;
                let approvals = rows!(
                    db,
                    "SELECT * FROM approvals WHERE workspace=? ORDER BY status='pending' DESC,created DESC LIMIT 200",
                    ws
                );
                let automations = rows!(
                    db,
                    "SELECT * FROM automations WHERE workspace=? ORDER BY rowid DESC",
                    ws
                );
                let audit = rows!(
                    db,
                    "SELECT * FROM audit WHERE resource=? ORDER BY id DESC LIMIT 50",
                    ws
                );
                let activity = rows!(
                    db,
                    "SELECT (finished/3600000)*3600000 AS hour,count(*) AS total FROM tasks WHERE workspace=? AND status='completed' AND finished>=? GROUP BY hour",
                    ws,
                    now() - 86400000
                );
                json!({"revision":revision,"agents":agents,"tasks":tasks,"events":events,"messages":messages,"memory":memory,"approvals":approvals,"automations":automations,"audit":audit,"activity":activity,"uptime":self.started.elapsed().as_secs(),"version":env!("CARGO_PKG_VERSION")})
            }
            Demo => {
                ensure!(ws == "demo", "Select demo workspace first");
                demo::load(db).await?;
                json!(true)
            }
            Agents => json!(rows!(
                db,
                "SELECT * FROM agents WHERE workspace=? ORDER BY created",
                ws
            )),
            Register {
                name,
                provider,
                model,
                description,
            } => json!({"id":agents::register(db,ws,&name,&provider,&model,&description).await?}),
            Startup { enabled } => json!(startup::configure(enabled)?),
            Credential { provider, secret } => {
                agents::store(provider, secret).await?;
                json!(true)
            }
            SetAgent { id, enabled } => {
                changed(exec!(
                    db,
                    "UPDATE agents SET enabled=? WHERE id=? AND workspace=?",
                    enabled,
                    id,
                    ws
                ))?;
                json!(true)
            }
            Tasks => json!(rows!(
                db,
                "SELECT * FROM tasks WHERE workspace=? AND (? OR origin='mcp') ORDER BY created DESC LIMIT 200",
                ws,
                owner
            )),
            Get { id } => {
                let task = rows!(
                    db,
                    "SELECT * FROM tasks WHERE workspace=? AND id=? AND (? OR origin='mcp')",
                    ws,
                    &id,
                    owner
                )
                .pop()
                .context("Task unavailable")?;
                let events = rows!(db, "SELECT * FROM events WHERE task=? ORDER BY id", &id);
                json!({"task":task,"events":events})
            }
            Create {
                title,
                description,
                agent,
                priority,
                then,
                after,
                approval,
                key,
            } => {
                let job = engine::NewTask {
                    title,
                    description,
                    agent,
                    priority,
                    then,
                    after,
                    approval: approval || !owner,
                    key,
                    automation: None,
                };
                json!({"id":job.insert(db,ws,origin).await?})
            }
            Cancel { id } => {
                engine::cancel(db, ws, &id, owner).await?;
                json!(true)
            }
            Retry { id } => {
                engine::retry(db, ws, &id).await?;
                json!(true)
            }
            Post { to, task, content } => {
                validate(&content, 4096)?;
                agents::available(db, ws, &to).await?;
                if let Some(ref id) = task {
                    ensure!(sqlx::query_scalar::<_,i64>("SELECT count(*) FROM tasks WHERE workspace=? AND id=? AND (? OR origin='mcp')").bind(ws).bind(id).bind(owner).fetch_one(&mut *db).await?==1,"Unknown task");
                }
                exec!(
                    db,
                    "INSERT INTO messages(workspace,sender,recipient,task,content,time,kind) VALUES(?,?,?,?,?,?,'note')",
                    ws,
                    origin,
                    to,
                    task,
                    content,
                    now()
                );
                json!(true)
            }
            Search { query, source } => {
                json!(memory::search(db, ws, owner, &query, &source).await?)
            }
            Remember {
                content,
                kind,
                private,
                propose,
            } => json!({"id":memory::remember(db,ws,&content,&kind,private,propose,origin).await?}),
            History { id } => json!(rows!(
                db,
                "SELECT r.* FROM revisions r JOIN memory m ON m.id=r.memory WHERE m.workspace=? AND m.id=? ORDER BY r.id DESC",
                ws,
                id
            )),
            Edit { id, content } => {
                memory::edit(db, ws, &id, &content).await?;
                json!(true)
            }
            Forget { id } => {
                memory::forget(db, ws, &id).await?;
                json!(true)
            }
            Decide { id, allow } => {
                decide(db, ws, &id, allow).await?;
                json!(true)
            }
            Automate {
                title,
                agent,
                trigger,
                minutes,
            } => json!({"id":automation::add(db,ws,&title,&agent,&trigger,minutes).await?}),
            Toggle { id, enabled } => {
                changed(exec!(
                    db,
                    "UPDATE automations SET enabled=?,next_run=CASE WHEN ? AND trigger='interval' THEN ?+minutes*60000 END WHERE workspace=? AND id=?",
                    enabled,
                    enabled,
                    now(),
                    ws,
                    id
                ))?;
                json!(true)
            }
            Run { id } => {
                automation::fire(db, ws, &id).await?;
                json!(true)
            }
            Context => {
                json!({"workspace":ws,"scope":"Shared verified memory, registered agents and own tasks. New tasks and proposals require owner approval."})
            }
            Shutdown => json!(true),
            Watch { .. } | Status => unreachable!(),
        };
        Ok(result)
    }
}
async fn approve(
    db: &mut Db,
    ws: &str,
    action: &str,
    id: &str,
    origin: &str,
    risk: &str,
    summary: &str,
) -> Result<()> {
    exec!(
        db,
        "INSERT INTO approvals(id,workspace,action,resource,requester,risk,summary,created) VALUES(?,?,?,?,?,?,?,?)",
        uid(),
        ws,
        action,
        id,
        origin,
        risk,
        summary,
        now()
    );
    Ok(())
}
async fn decide(db: &mut Db, ws: &str, id: &str, allow: bool) -> Result<()> {
    let (action, resource): (String, String) = sqlx::query_as(
        "SELECT action,resource FROM approvals WHERE workspace=? AND id=? AND status='pending'",
    )
    .bind(ws)
    .bind(id)
    .fetch_optional(&mut *db)
    .await?
    .context("No pending request")?;
    changed(exec!(
        db,
        "UPDATE approvals SET status=?,decided=? WHERE id=?",
        if allow { "approved" } else { "rejected" },
        now(),
        id
    ))?;
    match action.as_str() {
        "run" if allow => changed(exec!(
            db,
            "UPDATE tasks SET status='queued',detail='Approved by owner',updated=? WHERE id=? AND workspace=? AND status='waiting_for_approval'",
            now(),
            resource,
            ws
        ))?,
        "run" => engine::cancel(db, ws, &resource, true).await?,
        "verify" if allow => changed(exec!(
            db,
            "UPDATE memory SET verified=1,updated=? WHERE id=? AND workspace=?",
            now(),
            resource,
            ws
        ))?,
        action if (action == "delete" && allow) || (action == "verify" && !allow) => {
            changed(exec!(
                db,
                "DELETE FROM memory WHERE id=? AND workspace=?",
                resource,
                ws
            ))?
        }
        _ => {}
    }
    Ok(())
}

#[cfg(test)]
mod tests;

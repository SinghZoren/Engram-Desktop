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
mod bridge;
mod coding;
mod collaboration;
mod demo;
mod engine;
mod inbox;
mod integrations;
mod local;
mod memory;
mod room;
mod runner;
mod semantic;
mod startup;
pub mod vault;
mod webhooks;

#[derive(Clone)]
pub struct Core {
    pool: SqlitePool,
    revision: watch::Sender<String>,
    started: Instant,
    gateway: bridge::Gateway,
    runner: runner::State,
}
fn authorized(role: Role, ws: &str, c: &Command) -> bool {
    use Command::*;
    match role {
        Role::Owner => {
            !matches!(c, Gateway { .. })
                && matches!(ws, "local" | "demo")
                && (ws == "local"
                    || !matches!(
                        c,
                        Credential { .. } | Startup { .. } | GatewayLogin { .. } | InboxHook { .. }
                    ))
        }
        Role::Gateway => ws == "local" && matches!(c, Gateway { .. }),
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
        Self::open_database(path, true).await
    }
    pub async fn open_database(path: &Path, create: bool) -> Result<Self> {
        let options = SqliteConnectOptions::new()
            .filename(path)
            .create_if_missing(create)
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
            gateway: Default::default(),
            runner: runner::State::new(path)?,
        };
        let mut tx = core.pool.begin().await?;
        runner::recover(&mut tx).await?;
        exec!(
            tx,
            "UPDATE coding_sessions SET state='interrupted' WHERE state='opening'"
        );
        exec!(
            tx,
            "UPDATE tasks SET status='failed',updated=?,finished=?,detail='Interrupted by restart. Review before retrying.' WHERE status='running' AND id NOT IN (SELECT task FROM leases)",
            now(),
            now()
        );
        tx.commit().await?;
        Ok(core)
    }
    pub fn start(&self) -> tokio::task::JoinHandle<()> {
        let core = self.clone();
        tokio::spawn(async move {
            tokio::join!(core.scheduler(), core.webhooks(), core.watch_t3());
        })
    }
    fn notify(&self) {
        self.revision.send_replace(uid());
    }
    pub async fn execute(&self, role: Role, workspace: &str, command: Command) -> Result<Value> {
        use Command::*;
        if let Coding { action } = command {
            ensure!(role == Role::Owner && workspace == "local", "Owner only");
            return self.coding(action, coding::Installed).await;
        }
        if let Runner { action } = command {
            ensure!(role == Role::Owner && workspace == "local", "Owner only");
            return self.runner_command(action).await;
        }
        if let Gateway {
            proof,
            operation,
            body,
        } = command
        {
            ensure!(
                role == Role::Gateway && workspace == "local",
                "Permission denied"
            );
            let args: Value = serde_json::from_str(&body)?;
            if operation == "inbox.wait" {
                self.wait_for_changes(&proof, &args).await?;
            }
            let ranking = if operation == "memory.search" && args["semantic"] == true {
                Some(self.rank_memory(&proof, &args).await)
            } else {
                None
            };
            // DNS, TLS and callback verification must run outside the database transaction.
            let verified = if operation == "events/subscribe" {
                Some(self.prepare_callback(&proof, &args).await)
            } else {
                None
            };
            let mut tx = self.pool.begin().await?;
            let principal = inbox::authenticated(&mut tx, &proof).await;
            let mut origin = String::from("unknown");
            let result = match principal {
                Ok((agent, scopes)) => {
                    origin = agent;
                    match operation.as_str() {
                        "memory.search" if let Some(ranking) = ranking => match ranking {
                            Ok(ranked) if collaboration::has(&scopes, "search") => {
                                semantic::results(&mut tx, &origin, ranked).await
                            }
                            Err(e) => Err(e),
                            _ => Err(anyhow::anyhow!("Permission denied")),
                        },
                        "events/list" => webhooks::catalog(&args),
                        "events/subscribe" => match verified.unwrap() {
                            Ok(sub) => sub.save(&mut tx, &origin).await,
                            Err(err) => Err(err),
                        },
                        "events/unsubscribe" => {
                            webhooks::unsubscribe(&mut tx, &origin, &args).await
                        }
                        _ => inbox::tool(&mut tx, &origin, &scopes, &operation, &args).await,
                    }
                }
                Err(e) => Err(e),
            };
            if result.is_err() {
                tx.rollback().await?;
                tx = self.pool.begin().await?;
            }
            exec!(
                tx,
                "INSERT INTO audit(time,origin,action,resource,outcome,metadata) VALUES(?,?,?,'local',?,'gateway')",
                now(),
                origin,
                &operation,
                if result.is_ok() { "allowed" } else { "denied" }
            );
            tx.commit().await?;
            if result.is_ok()
                && !matches!(
                    operation.as_str(),
                    "inbox.wait" | "events.since" | "authenticate"
                )
            {
                self.notify()
            }
            return result;
        }
        if let Backup { nonce } = command {
            ensure!(
                role == Role::Owner && workspace == "local",
                "Permission denied"
            );
            let profile = engram_protocol::data_dir()?;
            let target = profile
                .join(format!("backup-{}", Uuid::parse_str(&nonce)?))
                .join("engram.sqlite");
            ensure!(
                target
                    .parent()
                    .is_some_and(|p| p.is_dir() && !p.is_symlink()),
                "Invalid backup directory"
            );
            sqlx::query("VACUUM INTO ?")
                .bind(target.to_str().context("Invalid backup path")?)
                .execute(&self.pool)
                .await?;
            return Ok(json!(true));
        }
        if let GatewayLogin { issuer, secret } = command {
            ensure!(
                role == Role::Owner && workspace == "local",
                "Permission denied"
            );
            let result = self.gateway.login(issuer, secret).await;
            sqlx::query("INSERT INTO audit(time,origin,action,resource,outcome,metadata) VALUES(?,'user','gateway.login','local',?,'gateway')")
                .bind(now()).bind(if result.is_ok() {"allowed"} else {"denied"}).execute(&self.pool).await?;
            self.notify();
            return result;
        }
        if let BridgeConfig {
            action,
            port,
            public_url,
        } = command
        {
            ensure!(
                role == Role::Owner && workspace == "local",
                "Permission denied"
            );
            let result = self.gateway.control(&action, port, &public_url).await;
            if matches!(action.as_str(), "start" | "stop" | "save" | "resume") {
                sqlx::query("INSERT INTO audit(time,origin,action,resource,outcome,metadata) VALUES(?,'user',?,'local',?,'gateway')")
                    .bind(now()).bind(format!("gateway.{action}")).bind(if result.is_ok() {"allowed"} else {"denied"}).execute(&self.pool).await?;
                self.notify();
            }
            return result;
        }
        if let Models {
            runtime,
            port,
            secret,
        } = command
        {
            ensure!(
                role == Role::Owner && workspace == "local",
                "Permission denied"
            );
            return local::models(&runtime, port, &secret).await;
        }
        let origin = if role == Role::Owner { "user" } else { "mcp" };
        let operation = if let Integration { operation, .. } = &command {
            operation.clone()
        } else {
            serde_json::to_value(&command)?["op"]
                .as_str()
                .unwrap_or("unknown")
                .to_owned()
        };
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
                | SharedPage { .. }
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
            Integration { operation, body } => {
                ensure!(owner && ws == "local", "Personal workspace owner only");
                integrations::owner(db, &operation, serde_json::from_str(&body)?).await?
            }
            Backup { .. } | Runner { .. } | Coding { .. } => unreachable!(),
            Room { operation, body } => {
                ensure!(ws == "local" && owner, "Personal workspace owner only");
                room::action(db, "user", &operation, &serde_json::from_str(&body)?).await?
            }
            SharedPage { after } => {
                ensure!(ws == "local", "Only the personal workspace can sync");
                json!(rows!(
                    db,
                    "SELECT coalesce(sync_id,id) AS portable_id,content,kind,provenance FROM memory WHERE workspace='local' AND verified AND private=0 AND reader IS NULL AND json_extract(metadata,'$.expires') IS NULL AND coalesce(sync_id,id)>? ORDER BY coalesce(sync_id,id) LIMIT 200",
                    after
                ))
            }
            ImportNote { note } => {
                ensure!(ws == "local", "Only the personal workspace can sync");
                memory::import(db, &note).await?
            }
            Snapshot => {
                let revision = self.revision.borrow().clone();
                let group = if ws == "local" {
                    room::read(db, &json!({}), true).await?
                } else {
                    Value::Null
                };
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
                    "SELECT m.*,coalesce(m.thread,m.id) AS conversation_id,p.content AS parent_content FROM messages m LEFT JOIN messages p ON p.id=m.reply_to WHERE m.workspace=? AND m.group_seq IS NULL AND (m.kind!='result' OR p.group_seq IS NULL) ORDER BY m.id DESC LIMIT 120",
                    ws
                );
                let memory = memory::search(db, ws, "user", "", "").await?;
                let approvals = rows!(
                    db,
                    "SELECT * FROM (SELECT a.*,m.provenance,m.metadata,x.target,x.provenance AS edit_source,old.content AS previous,old.updated<>x.expected AS conflict,NULL AS options,NULL AS answer
                      FROM approvals a LEFT JOIN memory m ON m.id=a.resource LEFT JOIN amendments x ON x.id=a.resource LEFT JOIN memory old ON old.id=x.target WHERE a.workspace=?
                     UNION ALL SELECT id,'local','question',id,requester,'Choose an answer',prompt,CASE WHEN decided IS NULL THEN 'pending' WHEN answer IS NULL THEN 'rejected' ELSE 'approved' END,created,decided,NULL,NULL,NULL,NULL,NULL,NULL,options,answer FROM questions WHERE ?='local'
                     ) ORDER BY status='pending' DESC,created DESC LIMIT 200",
                    ws,ws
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
                let connections = rows!(
                    db,
                    "SELECT c.agent,c.platform,c.mode,c.scopes,c.declared,c.expires,c.profile,(SELECT count(*) FROM subscriptions s WHERE s.agent=c.agent AND s.expires>unixepoch('subsec')*1000) AS subscriptions, EXISTS(SELECT 1 FROM subscriptions s WHERE s.agent=c.agent AND s.id GLOB 'hook_*') AS routine_hook,(SELECT max(last_success) FROM subscriptions s WHERE s.agent=c.agent) AS last_push,(SELECT max(last_failure) FROM subscriptions s WHERE s.agent=c.agent) AS push_failed,c.authenticated,c.active,c.revoked,c.created,(SELECT max(time) FROM audit WHERE origin=c.agent AND action='agent.get_capabilities' AND outcome='allowed') AS checked,(SELECT max(time) FROM audit WHERE origin=c.agent AND action='inbox.list' AND outcome='allowed') AS inspected, (SELECT max(time) FROM audit WHERE origin=c.agent AND action='tools.list' AND outcome='allowed') AS last_scan, (SELECT group_concat(DISTINCT action) FROM audit WHERE origin=c.agent AND outcome='allowed' AND metadata='gateway') AS observed FROM connections c WHERE c.workspace=?",
                    ws
                );
                let activity = rows!(
                    db,
                    "SELECT (finished/3600000)*3600000 AS hour,count(*) AS total FROM tasks WHERE workspace=? AND status='completed' AND finished>=? GROUP BY hour",
                    ws,
                    now() - 86400000
                );
                let integrations = if ws == "local" {
                    integrations::info(db).await?
                } else {
                    Value::Null
                };
                json!({"integrations":integrations,"group":group,"connections":connections,"revision":revision,"agents":agents,"tasks":tasks,"events":events,"messages":messages,"memory":memory,"approvals":approvals,"automations":automations,"audit":audit,"activity":activity,"uptime":self.started.elapsed().as_secs(),"version":env!("CARGO_PKG_VERSION")})
            }
            Pair { .. } => inbox::pair(db, ws, c).await?,
            Messaging { id, enabled } => {
                ensure!(owner && ws == "local", "Personal workspace owner only");
                let scopes:String=sqlx::query_scalar("SELECT scopes FROM connections WHERE agent=? AND workspace='local' AND mode!='manual' AND revoked IS NULL").bind(&id).fetch_one(&mut *db).await?;
                let mut next: Vec<_> = scopes.split(',').filter(|s| *s != "messages").collect();
                if enabled {
                    next.push("messages");
                }
                changed(exec!(
                    db,
                    "UPDATE connections SET scopes=? WHERE agent=?",
                    next.join(","),
                    &id
                ))?;
                json!({"id":id,"messages":enabled})
            }
            Pickup { id, enabled } => {
                let scopes:String=sqlx::query_scalar("SELECT scopes FROM connections WHERE agent=? AND workspace=? AND mode!='manual' AND revoked IS NULL").bind(&id).bind(ws).fetch_one(&mut *db).await?;
                let mut next: Vec<_> = scopes.split(',').filter(|s| *s != "work").collect();
                if enabled {
                    next.push("work")
                } else {
                    let active: bool = sqlx::query_scalar(
                        "SELECT EXISTS(SELECT 1 FROM tasks WHERE agent=? AND finished IS NULL)",
                    )
                    .bind(&id)
                    .fetch_one(&mut *db)
                    .await?;
                    ensure!(
                        !active,
                        "Finish or cancel open assignments before disabling pickup."
                    );
                }
                changed(exec!(
                    db,
                    "UPDATE connections SET scopes=? WHERE agent=?",
                    next.join(","),
                    &id
                ))?;
                changed(exec!(
                    db,
                    "UPDATE agents SET capabilities=? WHERE id=?",
                    if enabled { "pickup" } else { "inbox" },
                    &id
                ))?;
                json!({"id":id})
            }
            WorkerInbox { id, mode } => {
                ensure!(
                    ws == "local" && matches!(mode.as_str(), "off" | "review" | "auto"),
                    "Choose a worker inbox mode"
                );
                changed(exec!(
                    db,
                    "UPDATE agents SET worker_inbox=? WHERE workspace='local' AND id=? AND (runtime!='' OR provider IN ('openai','anthropic')) AND (? != 'auto' OR (runtime IN ('ollama','lmstudio') AND uses_key=0 AND lower(model) NOT LIKE '%cloud%'))",
                    &mode,
                    &id,
                    &mode
                ))?;
                json!({"id":id})
            }
            InboxHook { id, url, secret } => {
                webhooks::configure_routine(db, &engram_protocol::data_dir()?, &id, &url, &secret)
                    .await?;
                json!({"id":id})
            }
            StopEvents { id } => {
                exec!(
                    db,
                    "DELETE FROM subscriptions WHERE agent IN (SELECT agent FROM connections WHERE workspace=? AND agent=?)",
                    ws,
                    &id
                );
                json!({"id":id})
            }
            Rotate { id, days } => inbox::rotate(db, ws, &id, days).await?,
            Answer { id, choice } => {
                collaboration::answer(db, ws, &id, choice).await?;
                json!(true)
            }
            SaveNote {
                id,
                expected,
                content,
                kind,
                audience,
            } => {
                let note = if let Some(id) = id {
                    let current: i64 = sqlx::query_scalar(
                        "SELECT updated FROM memory WHERE workspace=? AND id=? AND verified",
                    )
                    .bind(ws)
                    .bind(&id)
                    .fetch_one(&mut *db)
                    .await?;
                    ensure!(
                        expected == Some(current),
                        "This entry changed. Reopen it before saving."
                    );
                    memory::edit(db, ws, &id, &content).await?;
                    id
                } else {
                    memory::remember(db, ws, &content, &kind, true, false, "user").await?
                };
                memory::audience(db, ws, &note, &audience).await?;
                json!({"id":note})
            }
            ReviewNote { id, audience } => {
                let note:String=sqlx::query_scalar("SELECT a.resource FROM approvals a JOIN memory m ON a.resource=m.id WHERE a.workspace=? AND a.id=? AND a.status='pending' AND a.action='verify' AND NOT m.verified").bind(ws).bind(&id).fetch_optional(&mut *db).await?.context("New entry unavailable")?;
                memory::audience(db, ws, &note, &audience).await?;
                decide(db, ws, &id, true).await?;
                json!(true)
            }
            Revoke { id } => {
                inbox::revoke(db, ws, &id).await?;
                json!(true)
            }
            ManualResult {
                id,
                summary,
                artifact,
                key,
            } => inbox::manual(db, ws, &id, &summary, &artifact, &key).await?,
            LocalWorker {
                name,
                runtime,
                port,
                model,
                secret,
            } => {
                ensure!(ws == "local", "Local workers require Personal");
                local::register(db, &name, &runtime, port, &model, secret).await?
            }
            EditRevision {
                id,
                content,
                expected,
            } => {
                let current: i64 =
                    sqlx::query_scalar("SELECT updated FROM memory WHERE id=? AND workspace=?")
                        .bind(&id)
                        .bind(ws)
                        .fetch_one(&mut *db)
                        .await?;
                ensure!(
                    expected == current.to_string(),
                    "This memory changed. Reopen it to review the newer revision."
                );
                memory::edit(db, ws, &id, &content).await?;
                json!(true)
            }
            Gateway { .. } | Models { .. } | BridgeConfig { .. } | GatewayLogin { .. } => {
                bail!("Unsupported operation")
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
                    "UPDATE agents SET enabled=? WHERE id=? AND workspace=? AND id NOT IN(SELECT agent FROM connections WHERE revoked IS NOT NULL)",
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
            ReplyTo { message, content } => {
                validate(&content, 4096)?;
                if ws=="local" && let Some(sender)=sqlx::query_scalar::<_,String>("SELECT sender FROM visible_messages WHERE id=? AND recipient='user' AND workspace='local'").bind(message).fetch_optional(&mut *db).await?
                    && let Some(mode)=collaboration::worker_mode(db,&sender).await? {
                    return collaboration::worker_note(db,"user",&sender,&content,"owner",&mode,Some(message)).await;
                }
                changed(exec!(db,"INSERT INTO messages(workspace,sender,recipient,task,content,time,kind,reply_to,thread,source)
                  SELECT m.workspace,'user',m.sender,m.task,?,?,'note',m.id,m.conversation_id,'owner'
                  FROM visible_messages m JOIN connections c ON c.agent=m.sender JOIN agents a ON c.agent=a.id WHERE m.id=? AND m.workspace=? AND m.recipient='user' AND c.revoked IS NULL AND a.enabled",content,now(),message,ws))?;
                json!(true)
            }
            Post { to, task, content } => {
                validate(&content, 4096)?;
                if ws == "local"
                    && let Some(mode) = collaboration::worker_mode(db, &to).await?
                {
                    ensure!(
                        owner && task.is_none(),
                        "Send a standalone worker note from the desktop"
                    );
                    return collaboration::worker_note(
                        db, "user", &to, &content, "owner", &mode, None,
                    )
                    .await;
                }
                let connection:bool=sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM connections WHERE workspace=? AND agent=? AND revoked IS NULL)").bind(ws).bind(&to).fetch_one(&mut *db).await?;
                if connection {
                    ensure!(owner, "Legacy bridge cannot message personal connections");
                } else {
                    agents::available(db, ws, &to).await?;
                }
                if let Some(ref id) = task {
                    ensure!(sqlx::query_scalar::<_,i64>("SELECT count(*) FROM tasks WHERE workspace=? AND id=? AND (? OR origin='mcp')").bind(ws).bind(id).bind(owner).fetch_one(&mut *db).await?==1,"Unknown task");
                }
                exec!(
                    db,
                    "INSERT INTO messages(workspace,sender,recipient,task,content,time,kind,source) VALUES(?,?,?,?,?,?,'note',?)",
                    ws,
                    origin,
                    to,
                    task,
                    content,
                    now(),
                    origin
                );
                json!(true)
            }
            Search { query, source } => {
                json!(memory::search(db, ws, origin, &query, &source).await?)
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
    if action == "verify" && memory::apply_amendment(db, &resource, allow).await? {
        return Ok(());
    }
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

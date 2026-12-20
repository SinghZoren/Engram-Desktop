use super::*;
use agents::Job;
use tokio::time::{sleep, timeout};

pub struct NewTask {
    pub title: String,
    pub description: String,
    pub agent: String,
    pub priority: i32,
    pub then: Option<String>,
    pub after: Option<String>,
    pub approval: bool,
    pub key: String,
    pub automation: Option<String>,
}
impl NewTask {
    pub async fn insert(self, db: &mut Db, ws: &str, origin: &str) -> Result<String> {
        validate(&self.title, 180)?;
        validate(&self.key, 128)?;
        ensure!(
            self.description.len() <= 8192 && (1..=3).contains(&self.priority),
            "Invalid task parameters"
        );
        if let Some(id) = sqlx::query_scalar(
            "SELECT id FROM tasks WHERE workspace=? AND origin=? AND request_key=?",
        )
        .bind(ws)
        .bind(origin)
        .bind(&self.key)
        .fetch_optional(&mut *db)
        .await?
        {
            return Ok(id);
        }
        let count: i64 =
            sqlx::query_scalar("SELECT count(*) FROM tasks WHERE workspace=? AND finished IS NULL")
                .bind(ws)
                .fetch_one(&mut *db)
                .await?;
        ensure!(count < 100, "Too many outstanding tasks");
        let provider = agents::available(db, ws, &self.agent).await?;
        if let Some(agent) = &self.then {
            ensure!(agent != &self.agent, "Choose a different reviewer");
            agents::available(db, ws, agent).await?;
        }
        let mut blocked = false;
        if let Some(parent) = &self.after {
            let state: String =
                sqlx::query_scalar("SELECT status FROM tasks WHERE workspace=? AND id=?")
                    .bind(ws)
                    .bind(parent)
                    .fetch_optional(&mut *db)
                    .await?
                    .context("Unknown dependency")?;
            ensure!(state != "cancelled", "Dependency was cancelled");
            blocked = state != "completed";
        }
        let id = uid();
        let gate = self.approval
            || !matches!(provider.as_str(), "mock" | "personal")
            || (origin == "automation" && provider == "personal");
        let (status, detail) = if blocked {
            (
                "blocked",
                if gate {
                    "Waiting for dependency and approval"
                } else {
                    "Waiting for dependency"
                },
            )
        } else if gate {
            ("waiting_for_approval", "Review required")
        } else {
            (
                "queued",
                if provider == "personal" {
                    "Waiting for pickup"
                } else {
                    "Ready for dispatch"
                },
            )
        };
        exec!(
            db,
            "INSERT INTO tasks(id,workspace,title,description,agent,priority,status,created,updated,parent,followup,automation,origin,request_key,detail,gated) VALUES(?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?)",
            &id,
            ws,
            self.title.trim(),
            &self.description,
            &self.agent,
            self.priority,
            status,
            now(),
            now(),
            &self.after,
            self.then,
            self.automation,
            origin,
            self.key,
            detail,
            gate
        );
        if gate && !blocked {
            request_run(db, ws, &id).await?;
        }
        if let Some(parent) = &self.after
            && !blocked
        {
            handoff(db, ws, parent, &id).await?;
        }
        Ok(id)
    }
}
async fn request_run(db: &mut Db, ws: &str, id: &str) -> Result<()> {
    let (title,name,provider,model,origin):(String,String,String,String,String)=sqlx::query_as("SELECT t.title,a.name,a.provider,a.model,t.origin FROM tasks t JOIN agents a ON t.agent=a.id WHERE t.id=? AND t.workspace=?").bind(id).bind(ws).fetch_one(&mut *db).await?;
    let risk = if provider == "external" {
        let (runtime, port): (String, Option<i64>) = sqlx::query_as(
            "SELECT runtime,port FROM agents WHERE id=(SELECT agent FROM tasks WHERE id=?)",
        )
        .bind(id)
        .fetch_one(&mut *db)
        .await?;
        if runtime.is_empty() {
            "Release personal assignment".into()
        } else {
            format!(
                "Send to {runtime} · 127.0.0.1:{} · {model}",
                port.unwrap_or_default()
            )
        }
    } else if provider == "mock" {
        "Run simulated task".to_string()
    } else {
        format!("Paid {provider} API · {model} · up to 1,024 output tokens")
    };
    approve(
        db,
        ws,
        "run",
        id,
        &origin,
        &risk,
        &format!("{name} · {title}"),
    )
    .await
}
pub async fn cancel(db: &mut Db, ws: &str, id: &str, owner: bool) -> Result<()> {
    if owner && ws == "local" && runner::cancel_queued(db, id).await? {
        return Ok(());
    }
    changed(exec!(
        db,
        "UPDATE tasks SET status='cancelled',updated=?,finished=?,detail='Cancelled' WHERE id=? AND workspace=? AND (? OR origin='mcp') AND (status IN ('queued','blocked','waiting_for_approval') OR (status='running' AND (agent IN (SELECT id FROM agents WHERE provider='mock') OR agent IN (SELECT agent FROM connections))))",
        now(),
        now(),
        id,
        ws,
        owner
    ))?;
    exec!(
        db,
        "UPDATE approvals SET status='rejected',decided=? WHERE resource=? AND status='pending'",
        now(),
        id
    );
    Ok(())
}
pub async fn retry(db: &mut Db, ws: &str, id: &str) -> Result<()> {
    let gate:bool=sqlx::query_scalar("SELECT t.gated FROM tasks t JOIN agents a ON a.id=t.agent WHERE t.id=? AND t.workspace=? AND t.status='failed' AND a.enabled=1").bind(id).bind(ws).fetch_optional(&mut *db).await?.context("Task unavailable for retry")?;

    changed(exec!(
        db,
        "UPDATE tasks SET status=?,progress=0,finished=NULL,updated=?,detail='Manual retry' WHERE id=? AND workspace=?",
        if gate {
            "waiting_for_approval"
        } else {
            "queued"
        },
        now(),
        id,
        ws
    ))?;
    if gate {
        request_run(db, ws, id).await?;
    }
    Ok(())
}
async fn handoff(db: &mut Db, ws: &str, parent: &str, child: &str) -> Result<()> {
    exec!(
        db,
        "INSERT INTO messages(workspace,sender,recipient,task,content,time,kind) SELECT ?,p.agent,c.agent,c.id,p.report,?,'handoff' FROM tasks p JOIN tasks c ON c.parent=p.id WHERE p.id=? AND c.id=? AND p.workspace=?",
        ws,
        now(),
        parent,
        child,
        ws
    );
    Ok(())
}
impl Core {
    pub(super) async fn scheduler(&self) {
        let mut changes = self.revision.subscribe();
        let mut jobs = tokio::task::JoinSet::new();
        loop {
            changes.borrow_and_update();
            let delay = match self.dispatch(&mut jobs).await {
                Ok(t) => t,
                Err(error) => {
                    tracing::error!(%error,"Dispatch deferred");
                    Duration::from_secs(5)
                }
            };
            tokio::select! {
            _=sleep(delay)=>{},
            _=changes.changed()=>{},
            Some(result)=jobs.join_next(),if !jobs.is_empty()=>{if !matches!(result,Ok(Ok(()))){tracing::error!("Worker stopped unexpectedly");}}
            }
        }
    }
    async fn dispatch(&self, jobs: &mut tokio::task::JoinSet<Result<()>>) -> Result<Duration> {
        let mut tx = self.pool.begin().await?;
        let (mut delay, fired) = automation::due(&mut tx).await?;
        let (lease, expired) = inbox::recover(&mut tx).await?;
        if let Some(time) = lease {
            delay = delay.min(Duration::from_millis((time - now()).max(1) as u64));
        }
        let mut batch = vec![];
        while jobs.len() + batch.len() < 3 {
            let next=sqlx::query_as::<_,Job>(
                "SELECT t.*, CASE WHEN a.capabilities='runner' THEN 'runner' ELSE a.provider END AS provider,
                    a.runtime,a.port,a.uses_key,a.model,p.report AS previous
                 FROM tasks t JOIN agents a ON a.id=t.agent LEFT JOIN tasks p ON p.id=t.parent
                 WHERE t.status='queued' AND a.enabled=1 AND a.id NOT IN (SELECT agent FROM connections)
                   AND NOT EXISTS(SELECT 1 FROM tasks r WHERE r.agent=t.agent AND r.status='running')
                 ORDER BY t.priority DESC,t.created,t.rowid LIMIT 1").fetch_optional(&mut *tx).await?;
            let Some(mut job) = next else { break };
            if job.provider == "runner" {
                let Some(binding) = self
                    .runner
                    .claim(&mut tx, &job.id, self.pool.clone())
                    .await?
                else {
                    self.notify();
                    continue;
                };
                job.execution = Some(binding);
            }
            changed(exec!(
                tx,
                "UPDATE tasks SET status='running',progress=10,started=?,updated=?,attempts=attempts+1,detail='Worker started' WHERE id=? AND status='queued'",
                now(),
                now(),
                &job.id
            ))?;
            job.attempts += 1;
            batch.push(job);
        }
        tx.commit().await?;
        if !batch.is_empty() || fired || expired {
            self.notify()
        }
        for job in batch {
            let core = self.clone();
            jobs.spawn(async move { core.run_job(job).await });
        }
        Ok(delay)
    }
    async fn run_job(&self, job: Job) -> Result<()> {
        if job.provider == "runner" {
            return self.run_approved(job).await;
        }
        let delay = if cfg!(test) { 10 } else { 900 };
        if job.provider == "mock" {
            for (p, detail) in [(35, "Reading task context"), (70, "Preparing result")] {
                sleep(Duration::from_millis(delay)).await;
                let n=sqlx::query("UPDATE tasks SET progress=?,detail=?,updated=? WHERE id=? AND status='running'").bind(p).bind(detail).bind(now()).bind(&job.id).execute(&self.pool).await?.rows_affected();
                if n == 0 {
                    return Ok(());
                }
                self.notify()
            }
            sleep(Duration::from_millis(delay)).await;
        }
        let adapter = agents::adapter(if job.runtime.is_empty() {
            &job.provider
        } else {
            "local"
        })?;
        let result = timeout(
            Duration::from_secs(if job.runtime.is_empty() { 50 } else { 180 }),
            adapter.invoke(&job),
        )
        .await
        .unwrap_or_else(|_| Err(anyhow::anyhow!("Worker timed out")));
        let mut tx = self.pool.begin().await?;
        match result {
            Ok(mut report) => {
                if let Some(previous) = &job.previous {
                    let value: Value = serde_json::from_str(previous)?;
                    report["previous"] = value["summary"].clone();
                }
                let n = exec!(
                    tx,
                    "UPDATE tasks SET status='completed',progress=100,detail='Result saved',report=?,updated=?,finished=? WHERE id=? AND status='running'",
                    report.to_string(),
                    now(),
                    now(),
                    &job.id
                );
                if n == 1 {
                    complete(&mut tx, &job.workspace, &job.id).await?;
                }
            }
            Err(error) => {
                if job.provider == "mock" && job.attempts == 1 {
                    exec!(
                        tx,
                        "UPDATE tasks SET status='queued',progress=0,detail='Simulated failure. Retrying once.',updated=? WHERE id=? AND status='running'",
                        now(),
                        &job.id
                    );
                } else {
                    exec!(
                        tx,
                        "UPDATE tasks SET status='failed',detail=?,updated=?,finished=? WHERE id=? AND status='running'",
                        error.to_string(),
                        now(),
                        now(),
                        &job.id
                    );
                }
            }
        }
        tx.commit().await?;
        self.notify();
        Ok(())
    }
}
pub(super) async fn complete(db: &mut Db, ws: &str, task: &str) -> Result<()> {
    let automation: Option<String> = sqlx::query_scalar("SELECT automation FROM tasks WHERE id=?")
        .bind(task)
        .fetch_one(&mut *db)
        .await?;
    let children = sqlx::query_as::<_, (String, bool)>(
        "SELECT id,gated FROM tasks WHERE parent=? AND status='blocked'",
    )
    .bind(task)
    .fetch_all(&mut *db)
    .await?;
    for (child, gate) in children {
        exec!(
            db,
            "UPDATE tasks SET status=?,detail='Dependency completed',updated=? WHERE id=?",
            if gate {
                "waiting_for_approval"
            } else {
                "queued"
            },
            now(),
            &child
        );
        handoff(db, ws, task, &child).await?;
        if gate {
            request_run(db, ws, &child).await?;
        }
    }
    let next: Option<String> = sqlx::query_scalar("SELECT followup FROM tasks WHERE id=?")
        .bind(task)
        .fetch_one(&mut *db)
        .await?;
    if let Some(agent) = next
        && !sqlx::query_scalar::<_, bool>(
            "SELECT EXISTS(SELECT 1 FROM connections WHERE agent=? AND revoked IS NOT NULL)",
        )
        .bind(&agent)
        .fetch_one(&mut *db)
        .await?
    {
        let id = uid();
        let cloud: bool = sqlx::query_scalar("SELECT provider<>'mock' AND id NOT IN(SELECT agent FROM connections) FROM agents WHERE id=?")
            .bind(&agent)
            .fetch_one(&mut *db)
            .await?;
        exec!(
            db,
            "INSERT INTO tasks(id,workspace,title,description,agent,priority,status,created,updated,parent,origin,request_key,detail,gated) SELECT ?,workspace,'Review · '||title,'Evaluate the previous result and report your findings.',?,priority,?,?,?,id,'handoff',id,'Handoff received',? FROM tasks WHERE id=?",
            &id,
            agent,
            if cloud {
                "waiting_for_approval"
            } else {
                "queued"
            },
            now(),
            now(),
            cloud,
            task
        );
        handoff(db, ws, task, &id).await?;
        if cloud {
            request_run(db, ws, &id).await?;
        }
    }
    if automation.is_none() {
        automation::completed(db, ws).await?;
    }
    Ok(())
}

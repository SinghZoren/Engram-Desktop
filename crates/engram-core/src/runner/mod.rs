//! One explicit owner decision, one disposable checkout, one attempt.
use super::*;
use engram_protocol::RunnerAction;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::path::PathBuf;
mod execution;
#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
mod linux;
mod repo;
#[cfg(test)]
mod tests;
mod tier;
const DAY: i64 = 86_400_000;
pub(super) fn hash(data: &[u8]) -> String {
    format!("{:x}", Sha256::digest(data))
}
pub(super) fn canonical(value: impl Serialize) -> Result<String> {
    let mut v = serde_json::to_value(value)?;
    v.sort_all_objects();
    Ok(serde_json::to_string(&v)?)
}
fn plan(repo: &str, sandboxed: bool) -> Value {
    json!({"repo":repo,"paths":[repo::REPORT],"commands":[["claude","-p"]],"execution":true,
        "network":false,"env":false,"install":false,"dependency_change":false,"secrets":false,
        "outside_message":false,"delete":false,"merge":false,"push":false,"changes_policy":false,
        "retry":false,"origin":"owner","new_branch":true,"sandboxed":sandboxed,
        "budget":{"seconds":30,"cpu_seconds":10,"memory_mib":512,"jobs_today":0,"cents":0}})
}
pub(super) fn room_policy(report: bool, outside: bool) -> (Value, &'static str) {
    let mut p = plan("disposable", false);
    if outside {
        p["origin"] = json!("outside");
    }
    if !report {
        p["execution"] = json!(false);
        p["commands"] = json!([]);
        p["paths"] = json!([]);
        p["new_branch"] = json!(false);
    }
    let tier = tier::classify(
        p.clone(),
        &tier::Policy {
            repo: "disposable",
            paths: &[repo::REPORT],
            engram: env!("CARGO_MANIFEST_DIR"),
        },
    );
    (p, tier)
}
#[derive(Serialize, Deserialize, Clone)]
#[serde(deny_unknown_fields)]
struct Spec {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    plan_hash: Option<String>,
    repo: String,
    prompt: String,
    commands: Vec<Vec<String>>,
    limits: Value,
    executable: String,
    binary_hash: String,
    config_hash: String,
    report: String,
}
impl Spec {
    fn new(
        repo: String,
        prompt: String,
        executable: String,
        binary_hash: String,
        config_hash: String,
    ) -> Self {
        let limits = plan(&repo, false)["budget"].clone();
        Self {
            plan_hash: None,
            repo,
            commands: vec![vec!["claude".into(), "-p".into(), prompt.clone()]],
            prompt,
            limits,
            executable,
            binary_hash,
            config_hash,
            report: repo::REPORT.into(),
        }
    }
    fn digest(&self) -> Result<String> {
        Ok(hash(canonical(self)?.as_bytes()))
    }
}
#[derive(Clone)]
pub(super) struct State {
    root: PathBuf,
    stop: watch::Sender<u64>,
    #[cfg(test)]
    fake: Option<tests::Fake>,
}
#[derive(Clone)]
pub(super) struct Execution {
    spec: Spec,
    base_sha: String,
    expires_at: i64,
    branch: String,
    worktree: PathBuf,
    stop: watch::Receiver<u64>,
    pool: SqlitePool,
    run: String,
    #[cfg(test)]
    fake: Option<tests::Fake>,
}
impl Execution {
    fn verify_base(&self) -> Result<()> {
        repo::verify(
            Path::new(&self.spec.repo),
            &self.base_sha,
            &self.spec.config_hash,
        )
    }
}
pub(super) struct Runner;
impl State {
    pub fn new(path: &Path) -> Result<Self> {
        let parent = std::path::absolute(path)?
            .parent()
            .context("Missing vault directory")?
            .to_path_buf();
        Ok(Self {
            root: parent.join("runner-scratch"),
            stop: watch::channel(0).0,
            #[cfg(test)]
            fake: None,
        })
    }
    async fn config(db: &mut Db) -> Result<(String, String)> {
        sqlx::query_as("SELECT executable,binary_hash FROM runner_control WHERE enabled=1")
            .fetch_optional(db)
            .await?
            .context("Runner disabled. Use engram runner enable first.")
    }
    async fn prepare(
        &self,
        core: &Core,
        prompt: String,
        plan_hash: Option<String>,
    ) -> Result<Value> {
        // Git setup must not occupy Core's only connection while an owner
        // might be stopping an earlier job or a child is streaming output.
        {
            let mut db = core.pool.acquire().await?;
            Self::config(&mut db).await?;
        }
        validate(&prompt, 4096)?;
        ensure!(
            !prompt.starts_with('-') && !repo::scan(&prompt),
            "Use a plain prompt without options or sensitive material"
        );
        let task = uid();
        let root = self.root.clone();
        let id = task.clone();
        let (repo, base_sha, config) =
            tokio::task::spawn_blocking(move || repo::prepare(&root, &id)).await??;
        let mut tx = core.pool.begin().await?;
        let db = &mut *tx;
        let (exe, pin) = Self::config(db).await?;
        // Isolation is unproven at planning time. A platform name is never evidence.
        let assessment = plan(&repo, false);
        let tier = tier::classify(
            assessment,
            &tier::Policy {
                repo: &repo,
                paths: &[repo::REPORT],
                engram: env!("CARGO_MANIFEST_DIR"),
            },
        );
        let mut spec = Spec::new(repo, prompt, exe, pin, config);
        spec.plan_hash = plan_hash;
        let digest = spec.digest()?;
        let text = canonical(&spec)?;
        let time = now();
        let existing: Option<String> = sqlx::query_scalar(
            "SELECT id FROM agents WHERE workspace='local' AND capabilities='runner'",
        )
        .fetch_optional(&mut *db)
        .await?;
        let agent = if let Some(id) = existing {
            id
        } else {
            let id = uid();
            exec!(
                db,
                "INSERT INTO agents(id,workspace,name,description,provider,model,capabilities,created) VALUES(?,'local',?,'Owner-only read-only job','external','claude','runner',?)",
                &id,
                format!("Disposable runner · {}", &id[..8]),
                time
            );
            id
        };
        exec!(
            db,
            "INSERT INTO tasks(id,workspace,title,description,agent,priority,status,created,updated,origin,request_key,detail,gated) VALUES(?,'local','Read-only fixture report',?,?,2,'waiting_for_approval',?,?,'user',?,'Awaiting pinned runner approval',1)",
            &task,
            &spec.prompt,
            agent,
            time,
            time,
            uid()
        );
        exec!(
            db,
            "INSERT INTO runner_plans(task,repo,base_sha,spec,spec_hash,tier,created) VALUES(?,?,?,?,?,?,?)",
            &task,
            &spec.repo,
            &base_sha,
            text,
            &digest,
            tier,
            time
        );
        if let Some(hash) = &spec.plan_hash {
            changed(exec!(
                db,
                "INSERT INTO room_bindings(plan_hash,task) SELECT hash,? FROM room_ready WHERE hash=? AND body=? AND task IS NULL",
                &task,
                hash,
                &spec.prompt
            ))?;
        }
        exec!(
            db,
            "INSERT INTO audit(time,origin,action,resource,outcome,metadata) VALUES(?,'user','runner.prepare','local','allowed',?)",
            time,
            &task
        );
        tx.commit().await?;
        core.notify();
        Ok(
            json!({"task":task,"base_sha":base_sha,"spec_hash":digest,"spec":spec,"tier":tier,"dry_run":true}),
        )
    }
    fn validate(&self, row: &Value, task: &str) -> Result<Spec> {
        let spec: Spec = serde_json::from_str(row["spec"].as_str().context("Missing spec")?)?;
        let expected = repo::dir(&self.root, task)?.join("repo");
        let mut rebuilt = Spec::new(
            spec.repo.clone(),
            spec.prompt.clone(),
            spec.executable.clone(),
            spec.binary_hash.clone(),
            spec.config_hash.clone(),
        );
        rebuilt.plan_hash = spec.plan_hash.clone();
        ensure!(
            Path::new(&spec.repo) == expected
                && row["repo"] == spec.repo
                && row["spec_hash"] == spec.digest()?
                && row["spec"] == canonical(rebuilt)?,
            "Invalid runner specification"
        );
        Ok(spec)
    }
    async fn approve(
        &self,
        db: &mut Db,
        task: &str,
        base_sha: &str,
        digest: &str,
    ) -> Result<Value> {
        let (exe, pin) = Self::config(db).await?;
        let p=rows!(db,"SELECT p.* FROM runner_plans p JOIN tasks t ON t.id=p.task WHERE p.task=? AND t.status='waiting_for_approval'",task).pop().context("Task missing or already approved")?;
        let spec = self.validate(&p, task)?;
        ensure!(
            p["base_sha"] == base_sha
                && p["spec_hash"] == digest
                && exe == spec.executable
                && pin == spec.binary_hash,
            "Review the current commit and job specification"
        );
        repo::verify(Path::new(&spec.repo), base_sha, &spec.config_hash)?;
        let approval = uid();
        let run = uid();
        let branch = format!("engram/job-{run}");
        let path = repo::dir(&self.root, task)?.join("worktree");
        let time = now();
        exec!(
            db,
            "INSERT INTO runner_approvals(id,task,repo,base_sha,spec_hash,approved_by,approved_at,expires_at) VALUES(?,?,?,?,?,'owner',?,?)",
            &approval,
            task,
            spec.repo,
            base_sha,
            digest,
            time,
            time + DAY
        );
        exec!(
            db,
            "INSERT INTO job_runs(id,task,approval,state,worktree,branch,queued_at) VALUES(?,?,?,'queued',?,?,?)",
            &run,
            task,
            &approval,
            repo::path(&path)?,
            &branch,
            time
        );
        changed(exec!(
            db,
            "UPDATE tasks SET status='queued',updated=?,detail='Approved by owner' WHERE id=? AND status='waiting_for_approval'",
            time,
            task
        ))?;
        Ok(
            json!({"task":task,"approval":approval,"run":run,"branch":branch,"expires_at":time+DAY,"state":"queued"}),
        )
    }
    pub(crate) async fn claim(
        &self,
        db: &mut Db,
        task: &str,
        pool: SqlitePool,
    ) -> Result<Option<Execution>> {
        let p=rows!(db,"SELECT p.*,g.base_sha AS approved_base,g.spec_hash AS approved_hash,g.repo AS approved_repo,g.expires_at,g.used_at,g.void_reason,r.id AS run,r.worktree,r.branch FROM runner_plans p JOIN runner_approvals g ON g.task=p.task JOIN job_runs r ON r.approval=g.id WHERE p.task=? AND r.state='queued'",task).pop().context("No approved run")?;
        let expires_at = p["expires_at"].as_i64().unwrap_or_default();
        let expired = expires_at <= now();
        let check = async {
            let (exe, pin) = Self::config(db).await?;
            let spec = self.validate(&p, task)?;
            ensure!(!expired, "Approval expired");
            ensure!(
                p["approved_base"] == p["base_sha"]
                    && p["approved_hash"] == p["spec_hash"]
                    && p["approved_repo"] == p["repo"]
                    && p["used_at"].is_null()
                    && p["void_reason"].is_null()
                    && exe == spec.executable
                    && pin == spec.binary_hash,
                "Approval no longer matches"
            );
            let worktree = repo::dir(&self.root, task)?.join("worktree");
            let run = p["run"].as_str().context("Missing run")?.to_owned();
            let branch = format!("engram/job-{}", Uuid::parse_str(&run)?);
            ensure!(
                p["worktree"] == repo::path(&worktree)? && p["branch"] == branch,
                "Worktree binding changed"
            );
            let x = Execution {
                spec,
                run,
                expires_at,
                base_sha: p["base_sha"].as_str().context("Missing base")?.into(),
                worktree,
                branch,
                pool,
                stop: self.stop.subscribe(),
                #[cfg(test)]
                fake: self.fake,
            };
            x.verify_base()?;
            Ok::<_, anyhow::Error>(x)
        }
        .await;
        match check {
            Ok(x) => Ok(Some(x)),
            Err(e) => {
                let status = if expired { "expired" } else { "failed" };
                finish(db, task, Outcome::refused(status, &e.to_string())).await?;
                Ok(None)
            }
        }
    }
}

#[derive(Serialize, Deserialize)]
struct Outcome {
    state: String,
    reason: String,
    code: Option<i32>,
    diff: String,
    scan: String,
    elapsed_ms: u64,
    output: String,
}
impl Outcome {
    fn refused(state: &str, reason: &str) -> Self {
        Self {
            state: state.into(),
            reason: reason.into(),
            code: None,
            diff: String::new(),
            scan: "not run".into(),
            elapsed_ms: 0,
            output: String::new(),
        }
    }
}
fn link(previous: &str, record: Value) -> Result<Value> {
    let sha = hash(canonical(json!([previous, record]))?.as_bytes());
    Ok(json!({"previous":previous,"record":record,"sha256":sha}))
}
async fn finish(db: &mut Db, task: &str, mut result: Outcome) -> Result<()> {
    let p=rows!(db,"SELECT r.*,p.created,p.spec_hash,p.base_sha,p.tier,g.approved_at,g.approved_by,g.expires_at,g.used_at FROM job_runs r JOIN runner_approvals g ON r.approval=g.id JOIN runner_plans p ON p.task=r.task WHERE r.task=? AND r.state IN ('queued','running')",task).pop().context("Run already closed")?;
    let end = now();
    if p["stop_requested"] == 1 && result.state != "quarantined" {
        result.state = "cancelled".into();
        result.reason = "Stopped by owner".into();
    }
    let tstate = match result.state.as_str() {
        "succeeded" => "completed",
        "cancelled" | "expired" => "cancelled",
        _ if p["state"] == "queued" => "cancelled",
        _ => "failed",
    };
    if p["used_at"].is_null() {
        exec!(
            db,
            "UPDATE runner_approvals SET void_reason=? WHERE task=? AND void_reason IS NULL",
            &result.reason,
            task
        );
    }
    let expires =
        chrono::DateTime::from_timestamp_millis(p["expires_at"].as_i64().unwrap_or_default())
            .context("Invalid expiry")?;
    let expiry = if end >= expires.timestamp_millis() {
        "expired"
    } else {
        "expires"
    };
    let group=rows!(db,"SELECT l.proposal,l.revision,l.hash,l.created,p.proposer,p.created AS proposed,
        (SELECT count(*) FROM votes WHERE proposal=p.id AND revision=l.revision AND choice='yes' AND voter!='user') AS yes_count
        FROM room_bindings b JOIN plans l ON l.hash=b.plan_hash JOIN proposals p ON p.id=l.proposal WHERE b.task=?",task).pop();
    let review = if group.as_ref().is_some_and(|g| g["yes_count"] == 2) {
        "peer review passed"
    } else {
        "peer review skipped"
    };
    let header = format!(
        "Approved by the owner ({review})\nApproval {expiry} {expires}\nResult — {} · {}",
        result.state, result.reason
    );
    let mut chain = vec![];
    if let Some(g) = group {
        let id = g["proposal"].as_str();
        let votes = rows!(
            db,
            "SELECT revision,voter,choice,time,reason FROM votes WHERE proposal=? AND (revision=0 OR revision=?) ORDER BY time,voter",
            id,
            g["revision"].as_i64()
        );
        let proposal = link(
            "",
            json!({"proposal":id,"author":g["proposer"],"created":g["proposed"]}),
        )?;
        let plan = link(
            proposal["sha256"].as_str().unwrap(),
            json!({"plan_hash":g["hash"],"revision":g["revision"],"created":g["created"],"votes":votes}),
        )?;
        chain.extend([proposal, plan]);
    }
    let task_link = link(
        chain
            .last()
            .and_then(|item| item["sha256"].as_str())
            .unwrap_or(""),
        json!({"task":task,"created":p["created"],"commit":p["base_sha"],"spec_hash":p["spec_hash"],"tier":p["tier"]}),
    )?;
    let approval = link(
        task_link["sha256"].as_str().unwrap(),
        json!({"approval":p["approval"],"owner":p["approved_by"],"approved_at":p["approved_at"],"expires_at":p["expires_at"],"used_at":p["used_at"]}),
    )?;
    let run = link(
        approval["sha256"].as_str().unwrap(),
        json!({"run":p["id"],"branch":p["branch"],"started":p["started_at"],"ended":end,"attempts":p["attempts"],"state":result.state,"exit_code":result.code}),
    )?;
    let diff = link(
        run["sha256"].as_str().unwrap(),
        json!({"sha256":hash(result.diff.as_bytes()),"captured_at":end}),
    )?;
    chain.extend([task_link, approval, run, diff]);
    let evidence = json!({"diff":result.diff,"secret_scan":result.scan,"test_output":result.output,
        "tests":"No repository commands permitted in the read-only slice","log":p["log"],
        "elapsed_ms":result.elapsed_ms,"spend_cents":0,"worktree":p["worktree"]});
    let digest = hash(canonical(json!([header, evidence, chain]))?.as_bytes());
    changed(exec!(
        db,
        "UPDATE job_runs SET state=?,finished_at=?,exit_code=? WHERE task=?",
        &result.state,
        end,
        result.code,
        task
    ))?;
    changed(exec!(
        db,
        "UPDATE tasks SET status=?,detail=?,report=?,updated=?,finished=?,progress=CASE WHEN ?='completed' THEN 100 ELSE progress END WHERE id=? AND status IN ('queued','running')",
        tstate,
        &result.reason,
        json!({"summary":header,"receipt":digest}).to_string(),
        end,
        end,
        tstate,
        task
    ))?;
    exec!(
        db,
        "INSERT INTO runner_receipts(run,created,header,evidence,chain,sha256) VALUES(?,?,?,?,?,?)",
        p["id"].as_str(),
        end,
        header,
        canonical(evidence)?,
        canonical(chain)?,
        digest
    );
    Ok(())
}
pub(super) async fn recover(db: &mut Db) -> Result<()> {
    let jobs: Vec<String> =
        sqlx::query_scalar("SELECT task FROM job_runs WHERE state IN ('running','queued')")
            .fetch_all(&mut *db)
            .await?;
    for task in jobs {
        finish(
            db,
            &task,
            Outcome::refused("failed", "Interrupted by restart. Prepare a fresh job."),
        )
        .await?;
    }
    Ok(())
}
pub(super) async fn cancel_queued(db: &mut Db, id: &str) -> Result<bool> {
    if sqlx::query_scalar::<_, bool>(
        "SELECT EXISTS(SELECT 1 FROM job_runs WHERE task=? AND state='queued')",
    )
    .bind(id)
    .fetch_one(&mut *db)
    .await?
    {
        finish(
            db,
            id,
            Outcome::refused("cancelled", "Cancelled before launch"),
        )
        .await?;
        return Ok(true);
    }
    Ok(false)
}
impl Core {
    pub(super) async fn runner_command(&self, op: RunnerAction) -> Result<Value> {
        use RunnerAction::*;
        if let Prepare { prompt } = op {
            return self.runner.prepare(self, prompt, None).await;
        }
        if let PreparePlan { plan_hash } = op {
            let prompt =
                sqlx::query_scalar("SELECT body FROM room_ready WHERE hash=? AND task IS NULL")
                    .bind(&plan_hash)
                    .fetch_optional(&self.pool)
                    .await?
                    .context("Plan expired, changed or already prepared")?;
            return self.runner.prepare(self, prompt, Some(plan_hash)).await;
        }
        let mut tx = self.pool.begin().await?;
        let db = &mut *tx;
        let stopping = matches!(op, StopAll);
        let mut action = "runner.read";
        let value = match op {
            Enable { executable, sha256 } => {
                ensure!(
                    executable.is_some() == sha256.is_some(),
                    "Specify both the Claude executable and its SHA-256"
                );
                if let (Some(bin), Some(pin)) = (&executable, &sha256) {
                    ensure!(
                        Path::new(bin).is_absolute()
                            && pin.len() == 64
                            && pin.bytes().all(|b| b.is_ascii_hexdigit()),
                        "Use an absolute executable path and 64 hexadecimal digits"
                    );
                }
                ensure!(
                    !sqlx::query_scalar::<_, bool>(
                        "SELECT EXISTS(SELECT 1 FROM job_runs WHERE state IN ('running','queued'))"
                    )
                    .fetch_one(&mut *db)
                    .await?,
                    "Wait for active jobs to stop"
                );
                action = "runner.enable";
                exec!(
                    db,
                    "UPDATE runner_control SET enabled=1,executable=?,binary_hash=?",
                    executable.unwrap_or_default(),
                    sha256.unwrap_or_default().to_lowercase()
                );
                json!({"enabled":true,"scope":"synthetic fixtures only","isolation":execution::platform()})
            }
            Prepare { .. } | PreparePlan { .. } => unreachable!(),
            Approve {
                task,
                base_sha,
                spec_hash,
            } => {
                action = "runner.approve";
                self.runner
                    .approve(db, &task, &base_sha, &spec_hash)
                    .await?
            }
            Status { task } => {
                let enabled: bool = sqlx::query_scalar("SELECT enabled FROM runner_control")
                    .fetch_one(&mut *db)
                    .await?;
                let jobs = rows!(
                    db,
                    "SELECT p.task,p.base_sha,p.spec_hash,p.tier,p.repo,p.spec,t.detail,coalesce(r.state,t.status) AS state,g.approved_at,g.expires_at,g.used_at,g.void_reason,r.id AS run,r.branch,r.worktree,r.attempts,r.started_at,r.finished_at,r.exit_code,s.sha256 AS receipt,CASE WHEN ? IS NOT NULL THEN r.log END AS log FROM runner_plans p JOIN tasks t ON t.id=p.task LEFT JOIN runner_approvals g ON g.task=p.task LEFT JOIN job_runs r ON r.task=p.task LEFT JOIN runner_receipts s ON s.run=r.id WHERE (? IS NULL OR p.task=?) ORDER BY p.created DESC LIMIT 25",
                    &task,
                    &task,
                    &task
                );
                json!({"enabled":enabled,"isolation":execution::platform(),"jobs":jobs})
            }
            Receipt { task } => {
                let mut receipt=rows!(db,"SELECT s.* FROM runner_receipts s JOIN job_runs r ON s.run=r.id WHERE r.task=?",task).pop().context("No completed run for this task")?;
                for field in ["evidence", "chain"] {
                    receipt[field] =
                        serde_json::from_str(receipt[field].as_str().context("Missing evidence")?)?;
                }
                receipt
            }
            StopAll => {
                action = "runner.stop";
                exec!(db, "UPDATE runner_control SET enabled=0");
                exec!(
                    db,
                    "UPDATE job_runs SET stop_requested=1 WHERE state='running'"
                );
                let pending: Vec<String> =
                    sqlx::query_scalar("SELECT task FROM job_runs WHERE state='queued'")
                        .fetch_all(&mut *db)
                        .await?;
                for id in pending {
                    cancel_queued(db, &id).await?;
                }
                json!({"enabled":false,"running":0})
            }
        };
        if action != "runner.read" {
            exec!(
                db,
                "INSERT INTO audit(time,origin,action,resource,outcome,metadata) VALUES(?,'user',?,'local','allowed',?)",
                now(),
                action,
                value["task"].as_str().unwrap_or("")
            );
        }
        if stopping {
            self.runner.stop.send_modify(|n| *n = n.wrapping_add(1));
        }
        tx.commit().await?;
        if action != "runner.read" {
            self.notify();
        }
        if stopping {
            tokio::time::timeout(Duration::from_secs(8),async{
                while sqlx::query_scalar::<_,bool>("SELECT EXISTS(SELECT 1 FROM job_runs WHERE state='running' AND stop_requested=1)").fetch_one(&self.pool).await? {
                    tokio::time::sleep(Duration::from_millis(20)).await;
                }
                Ok::<_,anyhow::Error>(())
            }).await.context("Dispatch disabled. Could not confirm termination.")??;
        }
        Ok(value)
    }
    pub(super) async fn run_approved(&self, job: agents::Job) -> Result<()> {
        let result = agents::adapter("runner")?
            .invoke(&job)
            .await
            .and_then(|v| Ok(serde_json::from_value(v)?))
            .unwrap_or_else(|e| Outcome::refused("failed", &e.to_string()));
        let mut tx = self.pool.begin().await?;
        finish(&mut tx, &job.id, result).await?;
        tx.commit().await?;
        self.notify();
        Ok(())
    }
}

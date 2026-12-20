use super::*;
use RunnerAction::*;
use std::fs;

#[derive(Clone, Copy)]
pub(super) enum Fake {
    Report,
    Slow,
    Escape,
    Secret,
}
impl Fake {
    pub fn command(self) -> Result<tokio::process::Command> {
        let mut cmd = tokio::process::Command::new(std::env::current_exe()?);
        let fixture = match self {
            Self::Report => "report",
            Self::Slow => "slow",
            Self::Escape => "escape",
            Self::Secret => "secret",
        };
        cmd.args([
            "--exact",
            &format!("runner::tests::child_{fixture}"),
            "--nocapture",
            "--ignored",
            "--test-threads=1",
        ]);
        Ok(cmd)
    }
}

fn check_fixture() {
    let path = std::env::current_dir().unwrap();
    assert!(path.ends_with("worktree"));
    assert!(!path.join(".git").exists());
    assert_eq!(fs::read_to_string("README.md").unwrap(), repo::README);
    assert!(std::env::var_os("HOME").is_none());
    assert!(std::env::var_os("ENGRAM_HOME").is_none());
}
#[test]
#[ignore = "only invoked in disposable worktree"]
fn child_report() {
    check_fixture();
    println!("One README, zero dependencies.");
    eprintln!("Checked the fixture.");
}
#[test]
#[ignore = "only invoked in disposable worktree"]
fn child_slow() {
    check_fixture();
    eprintln!("waiting for stop");
    std::thread::sleep(Duration::from_secs(60));
}
#[test]
#[ignore = "only invoked in disposable worktree"]
fn child_escape() {
    check_fixture();
    fs::write("unexpected.txt", "unexpected").unwrap();
}
#[test]
#[ignore = "only invoked in disposable worktree"]
fn child_secret() {
    check_fixture();
    println!("password=synthetic-placeholder");
}
async fn setup(fake: Option<Fake>) -> (tempfile::TempDir, Core) {
    let temp = tempfile::tempdir().unwrap();
    let mut core = Core::open(&temp.path().join("test.db")).await.unwrap();
    core.runner.fake = fake;
    (temp, core)
}
async fn request(core: &Core, action: RunnerAction) -> Result<Value> {
    core.execute(Role::Owner, "local", Command::Runner { action })
        .await
}
fn enable() -> RunnerAction {
    Enable {
        executable: None,
        sha256: None,
    }
}
fn prepare() -> RunnerAction {
    Prepare {
        prompt: "Summarize the sample project.".into(),
    }
}
fn task(p: &Value) -> String {
    p["task"].as_str().unwrap().into()
}
fn approval(p: &Value) -> RunnerAction {
    Approve {
        task: task(p),
        base_sha: p["base_sha"].as_str().unwrap().into(),
        spec_hash: p["spec_hash"].as_str().unwrap().into(),
    }
}
async fn plan_job(core: &Core) -> Value {
    request(core, enable()).await.unwrap();
    request(core, prepare()).await.unwrap()
}
async fn status(core: &Core, p: &Value) -> Value {
    request(
        core,
        Status {
            task: Some(task(p)),
        },
    )
    .await
    .unwrap()["jobs"][0]
        .clone()
}
async fn done(core: &Core, p: &Value) -> Value {
    for _ in 0..300 {
        let job = status(core, p).await;
        if !job["receipt"].is_null() {
            return job;
        }
        tokio::time::sleep(Duration::from_millis(30)).await;
    }
    panic!("Timeout: {}", status(core, p).await);
}
#[test]
fn canonical_hash_binds_every_spec_field() {
    let spec = Spec::new(
        "fixture".into(),
        "question".into(),
        "bin".into(),
        "pin".into(),
        "config".into(),
    );
    assert_eq!(
        canonical(json!({"z":{"y":1,"x":2},"a":"v"})).unwrap(),
        r#"{"a":"v","z":{"x":2,"y":1}}"#
    );
    let value = serde_json::to_value(&spec).unwrap();
    let pin = spec.digest().unwrap();
    assert_eq!(pin, hash(canonical(&value).unwrap().as_bytes()));
    for field in value.as_object().unwrap().keys() {
        let mut changed = value.clone();
        changed[field] = Value::Null;
        assert_ne!(pin, hash(canonical(changed).unwrap().as_bytes()));
    }
}
#[tokio::test]
async fn owner_pins_one_attempt_and_gets_chained_receipt() {
    let (_dir, core) = setup(Some(Fake::Report)).await;
    assert_eq!(
        request(&core, Status { task: None }).await.unwrap()["enabled"],
        false
    );
    assert!(request(&core, prepare()).await.is_err());
    for (role, ws) in [
        (Role::Bridge, "local"),
        (Role::Gateway, "local"),
        (Role::Owner, "demo"),
    ] {
        assert!(
            core.execute(role, ws, Command::Runner { action: enable() })
                .await
                .is_err()
        );
    }
    let p = plan_job(&core).await;
    assert_eq!(p["tier"], "C");
    for field in ["spec_hash", "base_sha"] {
        let mut bad = p.clone();
        bad[field] = json!("incorrect");
        assert!(request(&core, approval(&bad)).await.is_err());
    }
    let direct = "UPDATE tasks SET status='running',attempts=1,started=? WHERE id=?";
    assert!(
        sqlx::query(direct)
            .bind(now())
            .bind(task(&p))
            .execute(&core.pool)
            .await
            .is_err()
    );
    let decision = request(&core, approval(&p)).await.unwrap();
    assert!(request(&core, approval(&p)).await.is_err());
    let scheduler = core.start();
    let job = done(&core, &p).await;
    scheduler.abort();
    assert_eq!(job["state"], "succeeded", "{job}");
    assert!(job["used_at"].is_number());
    assert_eq!(job["attempts"], 1);
    assert_eq!(
        job["branch"],
        format!("engram/job-{}", decision["run"].as_str().unwrap())
    );
    let worktree = Path::new(job["worktree"].as_str().unwrap());
    assert!(worktree.join(".git").is_file());
    assert!(
        fs::read_to_string(worktree.join("report.md"))
            .unwrap()
            .contains("One README")
    );
    assert!(request(&core, approval(&p)).await.is_err());
    assert!(
        sqlx::query(direct)
            .bind(now())
            .bind(task(&p))
            .execute(&core.pool)
            .await
            .is_err()
    );
    let receipt = request(&core, Receipt { task: task(&p) }).await.unwrap();
    assert!(
        receipt["header"]
            .as_str()
            .unwrap()
            .contains("peer review skipped")
    );
    let e = &receipt["evidence"];
    assert!(e["diff"].as_str().unwrap().contains("+++ b/report.md"));
    assert!(
        e["test_output"]
            .as_str()
            .unwrap()
            .contains("Checked the fixture")
    );
    assert!(e["log"].as_str().unwrap().contains("[stdout]"));
    assert!(e["log"].as_str().unwrap().contains("[stderr]"));
    let mut previous = "";
    let chain = receipt["chain"].as_array().unwrap();
    assert_eq!(chain.len(), 4);
    for item in chain {
        assert_eq!(item, &link(previous, item["record"].clone()).unwrap());
        previous = item["sha256"].as_str().unwrap();
    }
    assert_eq!(
        chain[3]["record"]["sha256"],
        hash(e["diff"].as_str().unwrap().as_bytes())
    );
    assert_eq!(
        receipt["sha256"],
        hash(
            canonical(json!([receipt["header"], e, chain]))
                .unwrap()
                .as_bytes()
        )
    );
}

#[tokio::test]
async fn expired_and_mismatched_approvals_cannot_dispatch() {
    for reason in ["expired", "hash", "base"] {
        let (_dir, core) = setup(Some(Fake::Report)).await;
        let p = plan_job(&core).await;
        // Seed stale or mismatched records without weakening the production triggers.
        let time = if reason == "expired" {
            now() - DAY - 3000
        } else {
            now()
        };
        let id = uid();
        let run = uid();
        let base = if reason == "base" {
            "bad"
        } else {
            p["base_sha"].as_str().unwrap()
        };
        let digest = if reason == "hash" {
            "bad"
        } else {
            p["spec_hash"].as_str().unwrap()
        };
        sqlx::query("INSERT INTO runner_approvals(id,task,repo,base_sha,spec_hash,approved_by,approved_at,expires_at) VALUES(?,?,?,?,?,'owner',?,?)")
            .bind(&id).bind(task(&p)).bind(p["spec"]["repo"].as_str()).bind(base).bind(digest).bind(time).bind(time+DAY).execute(&core.pool).await.unwrap();
        sqlx::query("INSERT INTO job_runs(id,task,approval,state,worktree,branch,queued_at) VALUES(?,?,?,'queued','unused','unused',?)").bind(&run).bind(task(&p)).bind(&id).bind(time).execute(&core.pool).await.unwrap();
        sqlx::query("UPDATE tasks SET status='queued' WHERE id=?")
            .bind(task(&p))
            .execute(&core.pool)
            .await
            .unwrap();
        let e = sqlx::query("UPDATE tasks SET status='running',attempts=1,started=? WHERE id=?")
            .bind(now())
            .bind(task(&p))
            .execute(&core.pool)
            .await
            .unwrap_err();
        assert!(
            e.to_string().contains("fresh matching owner approval"),
            "{e}"
        );
        let scheduler = core.start();
        let job = done(&core, &p).await;
        scheduler.abort();
        assert_eq!(job["attempts"], 0);
        assert_eq!(
            job["state"],
            if reason == "expired" {
                "expired"
            } else {
                "failed"
            },
            "{job}"
        );
        assert!(job["void_reason"].is_string());
        assert!(job["used_at"].is_null());
        assert!(request(&core, approval(&p)).await.is_err());
    }
}
#[tokio::test]
async fn base_change_voids_grant_before_checkout() {
    let (_dir, core) = setup(Some(Fake::Report)).await;
    let p = plan_job(&core).await;
    request(&core, approval(&p)).await.unwrap();
    let repo = Path::new(p["spec"]["repo"].as_str().unwrap());
    fs::write(repo.join(".git/refs/heads/main"), "0".repeat(40)).unwrap();
    let scheduler = core.start();
    let job = done(&core, &p).await;
    scheduler.abort();
    assert_eq!(job["attempts"], 0);
    assert_eq!(job["void_reason"], "Base branch moved");
    assert!(!Path::new(job["worktree"].as_str().unwrap()).exists());
}
#[tokio::test]
async fn no_unisolated_fallback_and_unexpected_changes_quarantined() {
    for fake in [None, Some(Fake::Escape), Some(Fake::Secret)] {
        let (_dir, core) = setup(fake).await;
        let p = plan_job(&core).await;
        request(&core, approval(&p)).await.unwrap();
        let scheduler = core.start();
        let job = done(&core, &p).await;
        scheduler.abort();
        let receipt = request(&core, Receipt { task: task(&p) }).await.unwrap();
        assert!(!receipt.to_string().contains("synthetic-placeholder"));
        if fake.is_none() {
            assert_eq!(job["state"], "failed", "{job}");
            assert!(job["exit_code"].is_null());
            assert!(job["log"].as_str().unwrap().is_empty());
            assert!(receipt["header"].as_str().unwrap().contains("refused"));
        } else {
            assert_eq!(job["state"], "quarantined", "{job}");
            assert!(
                !Path::new(job["worktree"].as_str().unwrap())
                    .join("report.md")
                    .exists()
            );
        }
    }
}
#[tokio::test]
async fn stop_kills_child_cancels_queue_and_stays_off_after_restart() {
    let (dir, core) = setup(Some(Fake::Slow)).await;
    let p = plan_job(&core).await;
    let q = request(&core, prepare()).await.unwrap();
    request(&core, approval(&p)).await.unwrap();
    let scheduler = core.start();
    tokio::time::timeout(Duration::from_secs(10), async {
        loop {
            let job = status(&core, &p).await;
            if job["log"]
                .as_str()
                .unwrap_or("")
                .contains("waiting for stop")
            {
                break;
            }
            assert!(job["receipt"].is_null(), "{job}");
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    })
    .await
    .unwrap();
    request(&core, approval(&q)).await.unwrap();
    tokio::time::timeout(Duration::from_secs(6), request(&core, StopAll))
        .await
        .unwrap()
        .unwrap();
    scheduler.abort();
    for (plan, attempts) in [(&p, 1), (&q, 0)] {
        let job = done(&core, plan).await;
        assert_eq!(job["state"], "cancelled", "{job}");
        assert_eq!(job["attempts"], attempts);
    }
    core.pool.close().await;
    let core = Core::open(&dir.path().join("test.db")).await.unwrap();
    assert_eq!(
        request(&core, Status { task: None }).await.unwrap()["enabled"],
        false
    );
    assert!(request(&core, prepare()).await.is_err());
    request(&core, enable()).await.unwrap();
    assert_eq!(
        request(&core, Status { task: None }).await.unwrap()["enabled"],
        true
    );
}

#[tokio::test]
async fn restart_closes_interrupted_attempt_once() {
    let (dir, core) = setup(Some(Fake::Report)).await;
    let p = plan_job(&core).await;
    request(&core, approval(&p)).await.unwrap();
    sqlx::query("UPDATE tasks SET status='running',attempts=1,started=? WHERE id=?")
        .bind(now())
        .bind(task(&p))
        .execute(&core.pool)
        .await
        .unwrap();
    assert!(
        sqlx::query("UPDATE runner_approvals SET used_at=NULL WHERE task=?")
            .bind(task(&p))
            .execute(&core.pool)
            .await
            .is_err()
    );
    core.pool.close().await;
    let file = dir.path().join("test.db");
    let core = Core::open(&file).await.unwrap();
    let job = done(&core, &p).await;
    assert_eq!(job["state"], "failed");
    assert_eq!(job["attempts"], 1);
    assert!(job["detail"].as_str().unwrap().contains("restart"));
    assert!(request(&core, approval(&p)).await.is_err());
    core.pool.close().await;
    let core = Core::open(&file).await.unwrap();
    assert_eq!(status(&core, &p).await["receipt"], job["receipt"]);
}
#[test]
fn audit_detects_changed_or_missing_tracked_file_and_preserves_report_newlines() {
    let temp = tempfile::tempdir().unwrap();
    let readme = temp.path().join("README.md");
    assert!(repo::inspect(temp.path(), b"blocked").unwrap().1);
    fs::write(&readme, "modification").unwrap();
    assert!(repo::inspect(temp.path(), b"blocked").unwrap().1);
    fs::write(&readme, repo::README).unwrap();
    let (diff, unexpected) = repo::inspect(temp.path(), b"one\r\ntwo").unwrap();
    assert!(!unexpected);
    assert!(diff.contains("+one\r\n+two\n\\ No newline at end of file"));
}

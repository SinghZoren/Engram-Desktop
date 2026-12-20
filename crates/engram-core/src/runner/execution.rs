use super::*;
use std::process::{ExitStatus, Stdio};
use tokio::{
    io::{AsyncBufReadExt, AsyncRead, AsyncReadExt, BufReader},
    process::Command as ChildCommand,
};

const MAX_OUTPUT: usize = 64 * 1024;

pub(super) fn platform() -> &'static str {
    if cfg!(all(target_os = "linux", target_arch = "x86_64")) {
        "Requires a pinned static Claude executable, Linux namespaces, read-only mount, rlimits and seccomp"
    } else if cfg!(windows) {
        "Windows isolation unavailable. Cannot enforce worktree-only access and no network. Launch refused."
    } else if cfg!(target_os = "macos") {
        "macOS isolation unavailable. Cannot enforce worktree-only access and no network. Launch refused."
    } else {
        "No verified isolation backend for this platform. Launch refused."
    }
}

fn command(x: &Execution) -> Result<ChildCommand> {
    #[cfg(test)]
    if let Some(fake) = x.fake {
        return fake.command();
    }
    #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
    {
        linux::command(x)
    }
    #[cfg(not(all(target_os = "linux", target_arch = "x86_64")))]
    {
        let _ = x;
        bail!("{}", platform())
    }
}

async fn pipe(x: &Execution, stream: impl AsyncRead + Unpin, name: &str) -> Result<Vec<u8>> {
    let mut stream = BufReader::new(stream.take(MAX_OUTPUT as u64 + 1));
    let mut data = Vec::new();
    let mut offset = 0;
    while stream.read_until(b'\n', &mut data).await? > 0 {
        ensure!(data.len() <= MAX_OUTPUT, "Output limit exceeded");
        let line = String::from_utf8_lossy(&data[offset..]);
        let safe = if repo::scan(&line) {
            "[redacted]\n"
        } else {
            &line
        };
        changed(
            sqlx::query("UPDATE job_runs SET log=log||? WHERE id=? AND state='running'")
                .bind(format!("[{name}] {safe}"))
                .bind(&x.run)
                .execute(&x.pool)
                .await?
                .rows_affected(),
        )?;
        offset = data.len();
    }
    Ok(data)
}

enum Capture {
    Expired,
    Exited(ExitStatus, Vec<u8>, Vec<u8>),
}
async fn capture(x: &Execution) -> Result<Capture> {
    let mut stop = x.stop.clone();
    let setup = x.clone();
    let mut cmd = tokio::task::spawn_blocking(move || command(&setup)).await??;
    cmd.env_clear()
        .current_dir(&x.worktree)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true);
    #[cfg(windows)]
    cmd.creation_flags(0x08000000);
    x.verify_base()?;
    ensure!(!stop.has_changed()?, "Stopped by owner");
    if now() >= x.expires_at {
        return Ok(Capture::Expired);
    }
    let mut child = cmd
        .spawn()
        .context("Isolated launch refused. Check executable format and OS isolation support.")?;
    drop(child.stdin.take());
    let stdout = child.stdout.take().context("Missing stdout")?;
    let stderr = child.stderr.take().context("Missing stderr")?;
    let wall = Duration::from_secs(
        x.spec.limits["seconds"]
            .as_u64()
            .context("Missing time limit")?,
    );
    let result = tokio::select! {
        biased;
        _=stop.changed()=>Err(anyhow::anyhow!("Stopped by owner")),
        _=tokio::time::sleep(wall)=>Err(anyhow::anyhow!("Wall time exceeded")),
        result=async{tokio::try_join!(async{Ok::<_,anyhow::Error>(child.wait().await?)},pipe(x,stdout,"stdout"),pipe(x,stderr,"stderr"))}=>result,
    };
    if result.is_err() {
        // Production containment denies fork/clone. The direct child is the whole job.
        let _ = child.start_kill();
        child
            .wait()
            .await
            .context("Could not reap runner process")?;
    }
    result.map(|(status, out, err)| Capture::Exited(status, out, err))
}

async fn execute(x: &Execution) -> Result<Outcome> {
    let setup = x.clone();
    let marker = tokio::task::spawn_blocking(move || repo::checkout(&setup)).await??;
    let mut result = Outcome::refused("failed", "Process failed");
    let mut report = Vec::new();
    let mut sensitive = false;
    match capture(x).await {
        Ok(Capture::Expired) => {
            result = Outcome::refused("expired", "Approval expired before launch")
        }
        Ok(Capture::Exited(status, out, err)) => {
            result.code = status.code();
            sensitive = repo::scan(&String::from_utf8_lossy(&out))
                || repo::scan(&String::from_utf8_lossy(&err));
            if sensitive {
                result.output = "[redacted]".into();
            } else {
                result.output = String::from_utf8_lossy(&err).into_owned();
                if !status.success() {
                    result.reason = format!("Claude exited with {status}");
                } else if std::str::from_utf8(&out).is_err() || out.is_empty() {
                    result.reason = "Expected a UTF-8 report".into();
                } else {
                    result.state = "succeeded".into();
                    result.reason = "Report saved".into();
                    report = out;
                }
            }
        }
        Err(error) => result.reason = format!("{error:#}"),
    }
    // The child can only produce bytes on stdout. Core owns the sole file write.
    let inspection = repo::inspect(&x.worktree, &report);
    let restore = vault::durable_file(&x.worktree.join(".git"), &marker);
    match inspection {
        Ok((diff, outside)) => {
            sensitive |= repo::scan(&diff);
            if sensitive {
                result.diff = "[redacted]".into();
                result.scan = "Potential secret detected. Evidence withheld.".into();
                result.state = "quarantined".into();
                result.reason = "Potential secret in output or diff".into();
            } else {
                result.diff = diff;
                result.scan = "No known secret patterns found in diff".into();
                if outside {
                    result.state = "quarantined".into();
                    result.reason = "Changes outside report.md".into();
                }
            }
        }
        Err(_) => {
            result.state = "quarantined".into();
            result.reason = "Could not verify worktree contents".into();
        }
    }
    if restore.is_err() {
        result.state = "quarantined".into();
        result.reason = "Worktree metadata could not be restored".into();
    }
    Ok(result)
}

#[async_trait::async_trait]
impl agents::Adapter for Runner {
    async fn invoke(&self, job: &agents::Job) -> Result<Value> {
        let x = job.execution.as_ref().context("Missing runner approval")?;
        let start = Instant::now();
        let mut result = execute(x)
            .await
            .unwrap_or_else(|e| Outcome::refused("failed", &format!("{e:#}")));
        result.elapsed_ms = start.elapsed().as_millis() as u64;
        Ok(serde_json::to_value(result)?)
    }
}

use anyhow::{Context, Result};
use engram_protocol::{self as ipc, Command, Role, RunnerAction as Op};
use std::path::Path;

#[derive(clap::Subcommand)]
pub enum Action {
    /// Enable disposable jobs. Without a pinned executable, launch will be refused.
    Enable {
        #[arg(long, requires = "sha256")]
        claude: Option<String>,
        #[arg(long, requires = "claude")]
        sha256: Option<String>,
    },
    /// Create a fresh, synthetic, one-file Git repository and show the job to review.
    Prepare {
        #[arg(long)]
        prompt: String,
    },
    /// Approve the displayed immutable spec once for 24 hours and queue it.
    Approve { task: String },
    /// List recent jobs or inspect a task, its launch binding and live log.
    Status { task: Option<String> },
    /// Show the owner decision and evidence for a finished job.
    Receipt { task: String },
    /// Cancel every runner job and disable dispatch until explicitly enabled.
    Stop {
        #[arg(long, required = true)]
        all: bool,
    },
}
pub async fn run(dir: &Path, action: Action) -> Result<()> {
    let call = |action| ipc::call(dir, Role::Owner, "local", Command::Runner { action });
    let cmd = match action {
        Action::Enable { claude, sha256 } => Op::Enable {
            executable: claude,
            sha256,
        },
        Action::Prepare { prompt } => Op::Prepare { prompt },
        Action::Status { task } => Op::Status { task },
        Action::Stop { .. } => Op::StopAll,
        Action::Approve { task } => {
            let preview = call(Op::Status {
                task: Some(task.clone()),
            })
            .await?;
            let job = &preview["jobs"][0];
            let field = |name: &str| job[name].as_str().context("Missing runner task");
            let base_sha = field("base_sha")?.to_owned();
            let spec_hash = field("spec_hash")?.to_owned();
            println!(
                "Approving {task}\nCommit  {base_sha}\nSHA-256 {spec_hash}\nSpec    {}",
                field("spec")?
            );
            Op::Approve {
                task,
                base_sha,
                spec_hash,
            }
        }
        Action::Receipt { task } => {
            let receipt = call(Op::Receipt { task }).await?;
            println!(
                "{}\n\n{}",
                receipt["header"].as_str().context("Missing receipt")?,
                serde_json::to_string_pretty(&receipt)?
            );
            return Ok(());
        }
    };
    println!("{}", serde_json::to_string_pretty(&call(cmd).await?)?);
    Ok(())
}

#[cfg(test)]
mod tests {
    use crate::Args;
    use clap::Parser;
    #[test]
    fn explicit_scope_and_complete_pins_are_required() {
        let parse = |s: &str| Args::try_parse_from(s.split_whitespace());
        for line in [
            "engram runner stop",
            "engram runner approve",
            "engram runner enable --claude bin",
            "engram runner enable --sha256 a",
            "engram runner prepare --repo foreign --prompt read",
        ] {
            assert!(parse(line).is_err(), "{line}");
        }
        for line in [
            "engram runner stop --all",
            "engram runner status",
            "engram runner approve task",
            "engram runner receipt task",
            "engram runner prepare --prompt inspect",
            "engram runner enable --claude bin --sha256 a",
        ] {
            assert!(parse(line).is_ok(), "{line}");
        }
    }
}

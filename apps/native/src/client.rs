//! Core owns credentials, policy, and persistence. GPUI never opens SQLite.
use anyhow::{Result, bail};
use async_channel::Sender;
use engram_protocol::{self as ipc, Command, Role};
use serde_json::Value;
use std::{
    process::{Command as Process, Stdio},
    time::Duration,
};

pub async fn call(ws: &str, cmd: Command) -> Result<Value> {
    ipc::call(&ipc::data_dir()?, Role::Owner, ws, cmd).await
}

async fn ensure_core() -> Result<()> {
    if call("local", Command::Status).await.is_ok() {
        return Ok(());
    }
    ipc::vault_dir(&ipc::data_dir()?)?;
    let mut process = Process::new(ipc::daemon_path()?);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        process.creation_flags(0x08000000);
    }
    let mut child = process
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()?;
    std::thread::spawn(move || {
        let _ = child.wait();
    });
    for _ in 0..80 {
        tokio::time::sleep(Duration::from_millis(100)).await;
        if call("local", Command::Status).await.is_ok() {
            return Ok(());
        }
    }
    bail!("Core could not start. Check that engram-daemon is beside the desktop app.")
}

pub async fn observe(ws: &'static str, tx: Sender<Value>) -> Result<()> {
    ensure_core().await?;
    if ws == "demo" {
        call(ws, Command::Demo).await?;
    }
    loop {
        let data = call(ws, Command::Snapshot).await?;
        let revision = data["revision"].as_str().unwrap_or_default().to_owned();
        if tx.send(data).await.is_err() {
            break;
        }
        while call(
            ws,
            Command::Watch {
                revision: revision.clone(),
            },
        )
        .await?
            == revision
        {}
    }
    Ok(())
}
pub async fn inspect(ws: &str, id: String) -> Result<Value> {
    let mut data = call(ws, Command::Get { id }).await?;
    if let Some(parent) = data["task"]["parent"].as_str() {
        data["previous"] = call(
            ws,
            Command::Get {
                id: parent.to_owned(),
            },
        )
        .await?["task"]
            .take();
    }
    Ok(data)
}

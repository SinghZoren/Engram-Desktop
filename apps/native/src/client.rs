//! Core owns credentials, policy, and persistence. GPUI never opens SQLite.
use anyhow::Result;
use async_channel::Sender;
use engram_protocol::{self as ipc, Command, Role};
use serde_json::Value;

pub async fn call(ws: &str, cmd: Command) -> Result<Value> {
    ipc::call(&ipc::data_dir()?, Role::Owner, ws, cmd).await
}

pub async fn observe(ws: &'static str, tx: Sender<Value>) -> Result<()> {
    ipc::ensure_core(&ipc::data_dir()?).await?;
    if ws == "demo" {
        call(ws, Command::Demo).await?;
    }
    loop {
        let date = chrono::Local::now().date_naive();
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
            && chrono::Local::now().date_naive() == date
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

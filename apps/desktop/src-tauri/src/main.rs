#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
use engram_protocol::{self as ipc, Command, Role};
use serde_json::Value;
use std::{process::Stdio, time::Duration};
#[tauri::command]
async fn rpc(workspace: String, request: Command) -> Result<Value, String> {
    let dir = ipc::data_dir().map_err(|e| e.to_string())?;
    ipc::call(&dir, Role::Owner, &workspace, request)
        .await
        .map_err(|e| e.to_string())
}
#[tauri::command]
async fn start_core() -> Result<(), String> {
    let online = || rpc("local".to_string(), Command::Status);
    if online().await.is_ok() {
        return Ok(());
    }
    let mut process = std::process::Command::new(ipc::daemon_path().map_err(|e| e.to_string())?);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        process.creation_flags(0x08000000);
    }
    let mut child = process
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|_| "Build engram-daemon next to the desktop executable.".to_string())?;
    std::thread::spawn(move || {
        let _ = child.wait();
    });
    for _ in 0..60 {
        tokio::time::sleep(Duration::from_millis(100)).await;
        if online().await.is_ok() {
            return Ok(());
        }
    }
    Err("Core could not start. Run engram-daemon in a terminal for diagnostics.".into())
}
fn main() {
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![rpc, start_core])
        .run(tauri::generate_context!())
        .expect("Failed to run ENGRAM");
}

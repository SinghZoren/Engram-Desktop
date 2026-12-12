use anyhow::{Context, Result};
use engram_core::Core;
use engram_protocol::{self as ipc, Command, Reply, Role, Session};
use std::{fs, sync::Arc, time::Duration};
use tokio::{
    io::{AsyncRead, AsyncWrite},
    sync::{Notify, Semaphore},
    time::timeout,
};
use tracing::{info, warn};

#[derive(Clone)]
struct Service {
    core: Core,
    owner: Session,
    gateway: Session,
    bridge: Option<Session>,
    stop: Arc<Notify>,
}
impl Service {
    async fn handle(&self, mut io: impl AsyncRead + AsyncWrite + Unpin) -> Result<()> {
        let (role, request, nonce) = timeout(
            Duration::from_secs(3),
            ipc::serve(&mut io, &self.owner, self.bridge.as_ref(), &self.gateway),
        )
        .await??;
        let stop = matches!(request.command, Command::Shutdown) && role == Role::Owner;
        let reply = match self
            .core
            .execute(role, &request.workspace, request.command)
            .await
        {
            Ok(value) => Reply { value, error: None },
            Err(error) => Reply {
                value: serde_json::Value::Null,
                error: Some(error.to_string()),
            },
        };
        let key = if role == Role::Owner {
            &self.owner
        } else if role == Role::Gateway {
            &self.gateway
        } else {
            self.bridge.as_ref().context("MCP disabled")?
        };
        let success = reply.error.is_none();
        timeout(
            Duration::from_secs(5),
            ipc::respond(&mut io, key, &nonce, reply),
        )
        .await??;
        if stop && success {
            self.stop.notify_one();
        }
        Ok(())
    }
}
#[tokio::main(worker_threads = 2)]
async fn main() -> Result<()> {
    #[cfg(windows)]
    if std::env::args().any(|a| a == "--login") {
        use std::os::windows::process::CommandExt;
        use std::process::{Command as Child, Stdio};
        // Existing Windows startup entries call the old Core launcher.
        let exe = std::env::current_exe()?;
        let desktop = exe.with_file_name("engram-desktop.exe");
        let mut process = if desktop.is_file() {
            let mut app = Child::new(desktop);
            app.arg("--background");
            app
        } else {
            Child::new(exe)
        };
        process
            .creation_flags(0x08000000)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        drop(process.spawn()?);
        return Ok(());
    }
    tracing_subscriber::fmt()
        .with_writer(std::io::stderr)
        .with_max_level(tracing::Level::INFO)
        .init();
    let dir = ipc::data_dir()?;
    fs::create_dir_all(&dir)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let metadata = fs::symlink_metadata(&dir)?;
        anyhow::ensure!(metadata.is_dir(), "Expected a private data directory");
        if metadata.permissions().mode() & 0o077 != 0 {
            anyhow::ensure!(
                fs::read_dir(&dir)?.next().is_none(),
                "Use a dedicated directory with mode 0700"
            );
            fs::set_permissions(&dir, fs::Permissions::from_mode(0o700))?;
        }
    }
    let lock = fs::File::options()
        .create(true)
        .truncate(false)
        .write(true)
        .open(dir.join("core.lock"))?;
    let mut args = std::env::args_os().skip(1);
    let moving = args.next().is_some_and(|a| a == "--move-vault");
    if moving {
        // A stop request returns just before the old process releases its lock.
        let parent = args.next().context("Choose a destination folder")?;
        for _ in 0..60 {
            match lock.try_lock() {
                Ok(()) => {
                    return engram_core::vault::relocate(&dir, std::path::Path::new(&parent)).await;
                }
                Err(fs::TryLockError::WouldBlock) => {
                    tokio::time::sleep(Duration::from_millis(50)).await
                }
                Err(e) => return Err(e.into()),
            }
        }
        anyhow::bail!("Stop Core before moving the vault");
    }
    lock.try_lock()
        .context("A daemon already owns this data directory")?;
    let vault = ipc::vault_dir(&dir)?;
    let core = Core::open_database(&vault.join("engram.sqlite"), vault == dir).await?;
    let endpoint = uuid::Uuid::new_v4().simple().to_string();
    let path = ipc::address(&dir, &endpoint);
    #[cfg(windows)]
    let mut listener = tokio::net::windows::named_pipe::ServerOptions::new()
        .first_pipe_instance(true)
        .reject_remote_clients(true)
        .create(&path)?;
    #[cfg(unix)]
    let listener = tokio::net::UnixListener::bind(&path)?;
    let service = Service {
        core: core.clone(),
        owner: Session::new(endpoint.clone()),
        gateway: Session::new(endpoint.clone()),
        bridge: std::env::args()
            .any(|a| a == "--mcp")
            .then(|| Session::new(endpoint)),
        stop: Arc::new(Notify::new()),
    };
    let gateway = dir.join(Role::Gateway.file());
    fs::write(&gateway, serde_json::to_vec(&service.gateway)?)?;
    let owner = dir.join(Role::Owner.file());
    let bridge = dir.join(Role::Bridge.file());
    if let Some(session) = &service.bridge {
        fs::write(&bridge, serde_json::to_vec(session)?)?;
    } else if bridge.exists() {
        fs::remove_file(&bridge)?;
    }
    fs::write(&owner, serde_json::to_vec(&service.owner)?)?;
    let worker = core.start();
    let slots = Arc::new(Semaphore::new(48));
    info!(mcp = service.bridge.is_some(), "ENGRAM Core ready");
    loop {
        let permit = tokio::select! {
        _=tokio::signal::ctrl_c()=>break,
        _=service.stop.notified()=>break,
        permit=slots.clone().acquire_owned()=>permit?
        };
        #[cfg(windows)]
        let stream = tokio::select! {
        _=tokio::signal::ctrl_c()=>break,
        _=service.stop.notified()=>break,
        result=listener.connect()=>{
        result?;
        let next=tokio::net::windows::named_pipe::ServerOptions::new().reject_remote_clients(true).create(&path)?;
        std::mem::replace(&mut listener,next)
        }
        };
        #[cfg(unix)]
        let stream = tokio::select! {
        _=tokio::signal::ctrl_c()=>break,
        _=service.stop.notified()=>break,
        result=listener.accept()=>result?.0
        };
        let server = service.clone();
        tokio::spawn(async move {
            let _permit = permit;
            if server.handle(stream).await.is_err() {
                warn!("IPC request rejected or client disconnected");
            }
        });
    }
    worker.abort();
    let _ = fs::remove_file(owner);
    let _ = fs::remove_file(gateway);
    if service.bridge.is_some() {
        let _ = fs::remove_file(bridge);
    }
    #[cfg(unix)]
    let _ = fs::remove_file(path);
    Ok(())
}

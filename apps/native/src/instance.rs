//! A second launch can only raise the window. It cannot send commands to Core.
use super::tray::Action;
use anyhow::Result;
use async_channel::Sender;
use std::path::Path;
use tokio::runtime::Handle;

#[cfg(windows)]
pub fn primary(dir: &Path, background: bool, tx: Sender<Action>, runtime: &Handle) -> Result<bool> {
    use tokio::net::windows::named_pipe::{ClientOptions, ServerOptions};
    let id = engram_protocol::digest(&dir.to_string_lossy().to_lowercase());
    let name = format!(r"\\.\pipe\engram-desktop-{id}");
    let _context = runtime.enter();
    let server = match ServerOptions::new()
        .first_pipe_instance(true)
        .reject_remote_clients(true)
        .create(&name)
    {
        Ok(server) => server,
        Err(e) if e.kind() == std::io::ErrorKind::PermissionDenied => {
            if !background {
                // Connecting is itself the signal. A busy pipe means a request is pending.
                if let Err(e) = ClientOptions::new().open(&name)
                    && e.raw_os_error() != Some(231)
                {
                    return Err(e.into());
                }
            }
            return Ok(false);
        }
        Err(e) => return Err(e.into()),
    };
    runtime.spawn(async move {
        while server.connect().await.is_ok() {
            let _ = server.disconnect();
            if tx.send(Action::Open).await.is_err() {
                break;
            }
        }
    });
    Ok(true)
}

#[cfg(unix)]
pub fn primary(dir: &Path, background: bool, tx: Sender<Action>, runtime: &Handle) -> Result<bool> {
    use std::{
        fs,
        os::unix::fs::{DirBuilderExt, PermissionsExt},
    };
    use tokio::net::UnixDatagram;
    fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(dir)?;
    let meta = fs::symlink_metadata(dir)?;
    anyhow::ensure!(
        meta.is_dir() && meta.permissions().mode() & 0o077 == 0,
        "Expected a private profile"
    );
    let lock = fs::File::options()
        .create(true)
        .truncate(false)
        .write(true)
        .open(dir.join("desktop.lock"))?;
    let path = dir.join("desktop.sock");
    let _context = runtime.enter();
    match lock.try_lock() {
        Ok(()) => (),
        Err(fs::TryLockError::WouldBlock) => {
            if !background {
                let socket = UnixDatagram::unbound()?;
                runtime.block_on(async {
                    for _ in 0..20 {
                        if socket.send_to(b"open", &path).await.is_ok() {
                            return Ok(());
                        }
                        tokio::time::sleep(std::time::Duration::from_millis(25)).await;
                    }
                    anyhow::bail!("Desktop did not respond")
                })?;
            }
            return Ok(false);
        }
        Err(fs::TryLockError::Error(e)) => return Err(e.into()),
    }
    if path.exists() {
        use std::os::unix::fs::FileTypeExt;
        anyhow::ensure!(
            fs::symlink_metadata(&path)?.file_type().is_socket(),
            "Unexpected desktop socket"
        );
        fs::remove_file(&path)?;
    }
    let socket = UnixDatagram::bind(path)?;
    runtime.spawn(async move {
        let _lock = lock;
        let mut buf = [0; 5];
        while let Ok(n) = socket.recv(&mut buf).await {
            if &buf[..n] == b"open" && tx.send(Action::Open).await.is_err() {
                break;
            }
        }
    });
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn relaunch_raises_only_the_matching_profile() {
        let runtime = tokio::runtime::Runtime::new().unwrap();
        let dir =
            std::env::temp_dir().join(format!("eg-{}", &uuid::Uuid::new_v4().to_string()[..12]));
        let (tx, rx) = async_channel::bounded(2);
        assert!(primary(&dir, true, tx.clone(), runtime.handle()).unwrap());
        assert!(!primary(&dir, true, tx.clone(), runtime.handle()).unwrap());
        assert!(rx.is_empty());
        for _ in 0..2 {
            assert!(!primary(&dir, false, tx.clone(), runtime.handle()).unwrap());
            let action = runtime.block_on(async {
                tokio::time::timeout(std::time::Duration::from_secs(3), rx.recv())
                    .await
                    .unwrap()
                    .unwrap()
            });
            assert_eq!(action, Action::Open);
        }
        drop(runtime);
        #[cfg(unix)]
        std::fs::remove_dir_all(dir).unwrap();
    }
}

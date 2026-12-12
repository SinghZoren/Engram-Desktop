//! Run only in a short-lived daemon holding the profile's exclusive core.lock.
use super::*;
use sqlx::{ConnectOptions, Connection};
use std::{
    fs,
    io::{self, Write},
};

pub(super) fn durable_file(path: &Path, bytes: &[u8]) -> Result<()> {
    let mut file = fs::File::create_new(path)?;
    file.write_all(bytes)?;
    file.sync_all()?;
    Ok(())
}

pub async fn relocate(profile: &Path, parent: &Path) -> Result<()> {
    ensure!(
        parent.is_absolute() && parent.is_dir(),
        "Choose an existing local folder"
    );
    #[cfg(windows)]
    ensure!(
        matches!(parent.components().next(), Some(std::path::Component::Prefix(prefix)) if matches!(prefix.kind(), std::path::Prefix::Disk(_))),
        "Choose a local drive"
    );
    let source = engram_protocol::vault_dir(profile)?;
    let original = source.join("engram.sqlite");
    let target = parent.join("Engram Vault");
    ensure!(
        !target.try_exists()?,
        "Engram Vault already exists here. Choose a different folder."
    );
    let mut db = SqliteConnectOptions::new()
        .filename(&original)
        .connect()
        .await?;
    let busy: i64 = sqlx::query_scalar("PRAGMA wal_checkpoint(TRUNCATE)")
        .fetch_one(&mut db)
        .await?;
    ensure!(
        busy == 0,
        "The vault is in use. Close other clients and try again."
    );
    db.close().await?;

    #[cfg(unix)]
    let mut builder = fs::DirBuilder::new();
    #[cfg(windows)]
    let builder = fs::DirBuilder::new();
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;
        builder.mode(0o700);
    }
    builder
        .create(&target)
        .context("Cannot create a private Engram Vault folder here")?;
    let file = target.join("engram.sqlite");
    let id = Uuid::new_v4();
    let temp = profile.join(format!("vault-{id}.tmp"));
    let result = async {
        let mut input = fs::File::open(&original)?;
        let mut output = fs::File::create_new(&file)?;
        let copied = io::copy(&mut input, &mut output)?;
        ensure!(
            copied > 0 && copied == input.metadata()?.len(),
            "Incomplete vault copy"
        );
        output.sync_all()?;
        drop(output);
        let mut check = SqliteConnectOptions::new()
            .filename(&file)
            .read_only(true)
            .connect()
            .await?;
        let verified: String = sqlx::query_scalar("PRAGMA quick_check")
            .fetch_one(&mut check)
            .await?;
        ensure!(verified == "ok", "The new vault failed SQLite verification");
        check.close().await?;
        durable_file(&target.join(".engram"), id.to_string().as_bytes())?;
        durable_file(&temp, &serde_json::to_vec(&(&target, id.to_string()))?)?;
        // Commit last. Until this rename the previous database is authoritative.
        fs::rename(&temp, profile.join("vault.json"))?;
        Ok::<_, anyhow::Error>(())
    }
    .await;
    if result.is_err() {
        // Only remove our new files. Preserve the source as an offline backup.
        for path in [
            temp,
            target.join(".engram"),
            file,
            target.join("engram.sqlite-wal"),
            target.join("engram.sqlite-shm"),
        ] {
            let _ = fs::remove_file(path);
        }
        let _ = fs::remove_dir(target);
    }
    result
}

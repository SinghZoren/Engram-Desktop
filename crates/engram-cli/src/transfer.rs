//! Owner-only vault backups and reviewable, file-based shared note exchange.
use age::{Decryptor, Encryptor, secrecy::SecretString};
use anyhow::{Context, Result, ensure};
use engram_protocol::{self as ipc, Command, Role};
use serde_json::Value;
use std::{
    fs::File,
    io::{self, Read, Write},
    path::{Path, PathBuf},
};
use tempfile::NamedTempFile;

#[derive(clap::Subcommand)]
pub enum Action {
    /// Encrypt a consistent database snapshot, including private data. Core must be running.
    Backup { file: PathBuf },
    /// Decrypt a trusted backup into a new directory. Never overwrites a running profile.
    Restore { file: PathBuf, directory: PathBuf },
    /// Write an encrypted copy of permanent, shared vault notes for another device.
    Export { file: PathBuf },
    /// Offer transferred notes and changes for owner review. No automatic deletions.
    Import { file: PathBuf },
}
fn parent(path: &Path) -> &Path {
    path.parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."))
}
fn encrypt(file: &Path, pass: SecretString, mut source: impl Read) -> Result<()> {
    ensure!(!file.try_exists()?, "Choose a new filename");
    let mut out = NamedTempFile::new_in(parent(file))?;
    let mut writer = Encryptor::with_user_passphrase(pass).wrap_output(out.as_file_mut())?;
    io::copy(&mut source, &mut writer)?;
    writer.finish()?.sync_all()?;
    out.persist_noclobber(file)?;
    Ok(())
}
fn decrypt(file: &Path, pass: SecretString) -> Result<impl Read> {
    let archive = Decryptor::new(File::open(file)?)?;
    let identity = age::scrypt::Identity::new(pass);
    Ok(archive.decrypt(std::iter::once(&identity as _))?)
}
const MAX_SYNC: u64 = 32 * 1024 * 1024;
fn restore(mut input: impl Read, dir: &Path) -> Result<()> {
    ensure!(!dir.try_exists()?, "Choose a new directory");
    let mut header = [0; 16];
    input.read_exact(&mut header)?;
    ensure!(
        &header == b"SQLite format 3\0",
        "Expected a database backup"
    );
    let mut temp = NamedTempFile::new_in(parent(dir))?;
    temp.write_all(&header)?;
    io::copy(&mut input, temp.as_file_mut())?;
    temp.as_file().sync_all()?;
    #[cfg(windows)]
    let builder = std::fs::DirBuilder::new();
    #[cfg(unix)]
    let mut builder = std::fs::DirBuilder::new();
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;
        builder.mode(0o700);
    }
    builder.create(dir)?;
    temp.persist_noclobber(dir.join("engram.sqlite"))?;
    Ok(())
}
pub async fn run(profile: &Path, action: Action) -> Result<()> {
    let prompt = rpassword::prompt_password("Archive passphrase (hidden) > ")?;
    if matches!(action, Action::Backup { .. } | Action::Export { .. }) {
        ensure!(
            prompt.trim().chars().count() >= 12,
            "Use at least 12 characters"
        );
        ensure!(
            prompt == rpassword::prompt_password("Confirm passphrase > ")?,
            "Passphrases differ"
        );
    }
    let pass = SecretString::from(prompt);
    let call = |cmd| ipc::call(profile, Role::Owner, "local", cmd);
    match action {
        Action::Backup { file } => {
            let nonce = uuid::Uuid::new_v4().to_string();
            let folder = tempfile::Builder::new()
                .prefix(&format!("backup-{nonce}"))
                .rand_bytes(0)
                .tempdir_in(profile)?;
            call(Command::Backup { nonce }).await?;
            encrypt(
                &file,
                pass,
                File::open(folder.path().join("engram.sqlite"))?,
            )?;
            println!("Encrypted database backup saved. Keep the passphrase separately.");
        }
        Action::Restore { file, directory } => {
            restore(decrypt(&file, pass)?, &directory)?;
            println!(
                "Restored the database to {}. The active vault has not changed.",
                directory.display()
            );
        }
        Action::Export { file } => {
            let mut notes = Vec::new();
            let mut after = String::new();
            loop {
                let page = call(Command::SharedPage { after }).await?;
                let items = page.as_array().context("Invalid note page")?;
                if items.is_empty() {
                    break;
                }
                notes.extend_from_slice(items);
                ensure!(notes.len() <= 6000, "Sync file exceeds 6,000 notes");
                after = items.last().unwrap()["portable_id"]
                    .as_str()
                    .context("Invalid ID")?
                    .into();
            }
            let data = serde_json::to_vec(&serde_json::json!({"engram_shared":1,"notes":notes}))?;
            ensure!((data.len() as u64) <= MAX_SYNC, "Sync file exceeds 32 MiB");
            encrypt(&file, pass, &data[..])?;
            println!(
                "Exported {} shared notes. Private, restricted and expiring notes stayed here.",
                notes.len()
            );
        }
        Action::Import { file } => {
            let mut bytes = Vec::new();
            decrypt(&file, pass)?
                .take(MAX_SYNC + 1)
                .read_to_end(&mut bytes)?;
            ensure!((bytes.len() as u64) <= MAX_SYNC, "Sync file exceeds 32 MiB");
            let archive: Value = serde_json::from_slice(&bytes)?;
            ensure!(archive["engram_shared"] == 1, "Unknown transfer format");
            let notes = archive["notes"].as_array().context("Missing notes")?;
            ensure!(notes.len() <= 6000, "Too many notes");
            let mut proposed = 0;
            let mut pending = 0;
            for note in notes {
                let outcome = call(Command::ImportNote { note: note.clone() }).await?;
                proposed += usize::from(outcome == "proposed");
                pending += usize::from(outcome == "pending");
            }
            println!(
                "{proposed} changes sent to Vault → For review. Resolve {pending} earlier proposals before importing those notes again."
            );
        }
    }
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn archive_round_trip_and_no_overwrite() -> Result<()> {
        let temp = tempfile::tempdir()?;
        let path = temp.path().join("vault.age");
        let pass = || SecretString::from("synthetic test archive passphrase".to_owned());
        let bytes = b"SQLite format 3\0fake data";
        encrypt(&path, pass(), &bytes[..])?;
        assert!(encrypt(&path, pass(), &bytes[..]).is_err());
        let dir = temp.path().join("restored");
        restore(decrypt(&path, pass())?, &dir)?;
        assert_eq!(std::fs::read(dir.join("engram.sqlite"))?, bytes);
        assert!(restore(&bytes[..], &dir).is_err());
        assert!(decrypt(&path, SecretString::from("incorrect".to_owned())).is_err());
        Ok(())
    }
}

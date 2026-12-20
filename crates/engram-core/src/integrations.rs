//! Local owner controls. The gateway can only operate on an already selected directory.
use super::*;
use std::{fs, io::Write, path::PathBuf};
mod obsidian;
mod t3;

pub(super) fn project_path(root: &Path, name: &str, create: bool) -> Result<PathBuf> {
    obsidian::verify(root)?;
    obsidian::validate_name(name)?;
    let projects = root.join("Projects");
    if create && !projects.try_exists()? {
        fs::create_dir(&projects)?;
    }
    if projects.try_exists()? {
        ensure!(
            regular(&projects)?.is_dir() && projects.canonicalize()? == projects,
            "Unsafe Projects folder"
        );
    }
    let dest = projects.join(name);
    ensure!(
        !dest.try_exists()?,
        "That project already exists. Choose a new name."
    );
    Ok(dest)
}

fn regular(path: &Path) -> Result<fs::Metadata> {
    let m = fs::symlink_metadata(path)?;
    ensure!(
        !m.is_symlink() && (m.is_file() || m.is_dir()),
        "Links and special files are unavailable"
    );
    #[cfg(windows)]
    {
        use std::os::windows::{fs::MetadataExt, io::AsRawHandle};
        use windows_sys::Win32::Storage::FileSystem::{
            BY_HANDLE_FILE_INFORMATION, GetFileInformationByHandle,
        };
        ensure!(
            m.file_attributes() & 0x400 == 0,
            "Junctions and reparse points are unavailable"
        );
        if m.is_file() {
            let file = fs::File::open(path)?;
            let mut info = BY_HANDLE_FILE_INFORMATION::default();
            // SAFETY: the opened file and output buffer outlive the call.
            ensure!(
                unsafe { GetFileInformationByHandle(file.as_raw_handle(), &mut info) } != 0
                    && info.nNumberOfLinks == 1,
                "Cannot verify a single local file"
            );
        }
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        ensure!(!m.is_file() || m.nlink() == 1, "Hard links are unavailable");
    }
    Ok(m)
}
fn save(path: &Path, before: Option<&[u8]>, bytes: &[u8]) -> Result<()> {
    let mut tmp = tempfile::NamedTempFile::new_in(path.parent().context("Missing parent")?)?;
    tmp.write_all(bytes)?;
    tmp.as_file().sync_all()?;
    if let Some(previous) = before {
        ensure!(
            regular(path)?.is_file() && fs::read(path)? == previous,
            "File changed. Read it again."
        );
        tmp.persist(path)?;
    } else {
        tmp.persist_noclobber(path)?;
    }
    Ok(())
}
pub(super) async fn info(db: &mut Db) -> Result<Value> {
    let root = sqlx::query_scalar::<_, String>("SELECT path FROM obsidian_root")
        .fetch_optional(&mut *db)
        .await?;
    let agent = sqlx::query_scalar::<_, String>(
        "SELECT agent FROM t3_connection JOIN connections USING(agent) WHERE revoked IS NULL",
    )
    .fetch_optional(&mut *db)
    .await?;
    let grants = rows!(db, "SELECT agent,level FROM obsidian_access");
    Ok(
        json!({"path":root.map(|s|s.trim_start_matches(r"\\?\").to_string()),"t3":agent,"access":grants}),
    )
}
pub(super) async fn owner(db: &mut Db, op: &str, a: Value) -> Result<Value> {
    match op {
        "status" => info(db).await,
        "t3.connect" | "t3.disconnect" => t3::configure(db, op == "t3.connect").await,
        "obsidian.connect" | "obsidian.disconnect" => {
            let next = if op == "obsidian.connect" {
                let p = PathBuf::from(inbox::field(&a, "path", 2048)?);
                ensure!(p.is_absolute(), "Choose an absolute vault folder");
                #[cfg(windows)]
                ensure!(
                    matches!(p.components().next(),Some(std::path::Component::Prefix(v)) if matches!(v.kind(),std::path::Prefix::Disk(_))),
                    "Select a local drive"
                );
                ensure!(regular(&p)?.is_dir(), "Select a directory");
                let root = p.canonicalize()?;
                obsidian::verify(&root)?;
                Some(root.to_str().context("Use a UTF-8 folder name")?.to_owned())
            } else {
                None
            };
            let old = sqlx::query_scalar::<_, String>("SELECT path FROM obsidian_root")
                .fetch_optional(&mut *db)
                .await?;
            if old != next {
                exec!(
                    db,
                    "DELETE FROM receipts WHERE action IN ('obsidian.write','obsidian.manage')"
                );
                exec!(db, "DELETE FROM obsidian_access");
                exec!(db, "DELETE FROM obsidian_root");
                if let Some(path) = next {
                    exec!(db, "INSERT INTO obsidian_root VALUES(1,?)", path);
                }
            }
            info(db).await
        }
        "obsidian.access" => {
            let id = inbox::field(&a, "agent", 64)?;
            let level = inbox::field(&a, "level", 12)?;
            ensure!(
                matches!(level, "read" | "write" | "off"),
                "Choose read, write or off"
            );
            exec!(db, "DELETE FROM obsidian_access WHERE agent=?", id);
            if level != "off" {
                changed(exec!(
                    db,
                    "INSERT INTO obsidian_access SELECT agent,? FROM connections WHERE agent=? AND mode!='manual' AND workspace='local' AND revoked IS NULL AND EXISTS(SELECT 1 FROM obsidian_root)",
                    level,
                    id
                ))?;
            }
            info(db).await
        }
        _ => operate(db, op, &a).await,
    }
}
pub(super) async fn authorize(db: &mut Db, id: &str, op: &str) -> Result<()> {
    let read = matches!(op, "obsidian.list" | "obsidian.read" | "obsidian.search");
    let allowed: bool = sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM obsidian_access WHERE agent=? AND (level='write' OR ?))",
    )
    .bind(id)
    .bind(read)
    .fetch_one(db)
    .await?;
    ensure!(
        allowed,
        "Obsidian access is off for this assistant. Ask the owner to review access in Engram."
    );
    Ok(())
}
pub(super) async fn operate(db: &mut Db, op: &str, a: &Value) -> Result<Value> {
    let root = sqlx::query_scalar::<_, String>("SELECT path FROM obsidian_root")
        .fetch_optional(&mut *db)
        .await?
        .context("Connect an Obsidian vault first")?;
    let args = a.clone();
    let action = op.to_owned();
    tokio::task::spawn_blocking(move || obsidian::perform(Path::new(&root), &action, &args)).await?
}

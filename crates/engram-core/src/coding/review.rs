//! Review plain files against an owner-controlled snapshot. Never ask Git to
//! interpret configuration, attributes or hooks in a tool-modified checkout.
use super::*;
use std::{
    collections::{BTreeMap, BTreeSet},
    io::{Read, Write},
};

const MAX: u64 = 128 * 1024 * 1024;
#[derive(PartialEq)]
struct File {
    bytes: Vec<u8>,
    executable: bool,
}
type Files = BTreeMap<String, File>;

fn check(path: &Path) -> Result<fs::Metadata> {
    let m = path.symlink_metadata()?;
    #[cfg(windows)]
    {
        use std::os::windows::{fs::MetadataExt, io::AsRawHandle};
        use windows_sys::Win32::Storage::FileSystem::{
            BY_HANDLE_FILE_INFORMATION, GetFileInformationByHandle,
        };
        ensure!(
            m.file_attributes() & 0x400 == 0,
            "Remove junctions and reparse points before review"
        );
        if m.is_file() {
            let file = fs::File::open(path)?;
            let mut info = BY_HANDLE_FILE_INFORMATION::default();
            // SAFETY: file remains live during the call and info is writable.
            if unsafe { GetFileInformationByHandle(file.as_raw_handle(), &mut info) } == 0 {
                return Err(std::io::Error::last_os_error().into());
            }
            ensure!(info.nNumberOfLinks == 1, "Hard links are unsupported");
        }
    }
    ensure!(
        !m.is_symlink() && (m.is_file() || m.is_dir()),
        "Remove links or special files before review"
    );
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        ensure!(!m.is_file() || m.nlink() == 1, "Hard links are unsupported");
    }
    Ok(m)
}

fn scan(root: &Path) -> Result<Files> {
    ensure!(
        root.canonicalize()? == root && check(root)?.is_dir(),
        "Session folder changed"
    );
    let mut todo = vec![root.to_owned()];
    let mut files = Files::new();
    let mut remaining = MAX;
    let mut entries = 0;
    while let Some(dir) = todo.pop() {
        for entry in fs::read_dir(dir)? {
            entries += 1;
            ensure!(entries <= 40000, "Too many entries in the coding copy");
            let path = entry?.path();
            let key = path
                .strip_prefix(root)?
                .to_str()
                .context("Use UTF-8 filenames")?
                .replace(std::path::MAIN_SEPARATOR, "/");
            if project::omit(&key)
                || matches!(
                    key.rsplit('/').next(),
                    Some(
                        "target"
                            | "node_modules"
                            | ".venv"
                            | "__pycache__"
                            | ".next"
                            | ".cache"
                            | "Open Engram.command"
                    )
                )
            {
                continue;
            }
            ensure!(
                !key.contains(['\\', ':']) && !key.chars().any(char::is_control),
                "Unsupported filename"
            );
            let m = check(&path)?;
            if m.is_dir() {
                todo.push(path);
                continue;
            }
            ensure!(
                m.len() <= remaining && files.len() < 20000,
                "Review limit is 20,000 files and 128 MiB"
            );
            let mut bytes = vec![];
            fs::File::open(path)?
                .take(remaining + 1)
                .read_to_end(&mut bytes)?;
            remaining = remaining
                .checked_sub(bytes.len() as u64)
                .context("Review too large")?;
            #[cfg(unix)]
            let executable = {
                use std::os::unix::fs::PermissionsExt;
                m.permissions().mode() & 0o111 != 0
            };
            #[cfg(not(unix))]
            let executable = false;
            files.insert(key, File { bytes, executable });
        }
    }
    Ok(files)
}
fn hash(files: &Files) -> String {
    use sha2::{Digest, Sha256};
    let mut h = Sha256::new();
    for (path, f) in files {
        h.update((path.len() as u64).to_be_bytes());
        h.update(path.as_bytes());
        h.update([f.executable as u8]);
        h.update((f.bytes.len() as u64).to_be_bytes());
        h.update(&f.bytes);
    }
    format!("{:x}", h.finalize())
}
fn folder(root: &Path) -> Result<()> {
    fs::create_dir(root)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(root, fs::Permissions::from_mode(0o700))?;
    }
    Ok(())
}
fn write(root: &Path, path: &str, file: &File) -> Result<()> {
    let dest = root.join(path);
    fs::create_dir_all(dest.parent().unwrap())?;
    let mut out = fs::File::create_new(dest)?;
    out.write_all(&file.bytes)?;
    #[cfg(unix)]
    if file.executable {
        use std::os::unix::fs::PermissionsExt;
        out.set_permissions(fs::Permissions::from_mode(0o755))?;
    }
    Ok(())
}
fn materialize(root: &Path, files: &Files) -> Result<()> {
    folder(root)?;
    for (name, file) in files {
        write(root, name, file)?;
    }
    Ok(())
}
fn changes<'a>(base: &'a Files, current: &'a Files) -> Vec<(&'a str, &'static str)> {
    base.keys()
        .chain(current.keys())
        .collect::<BTreeSet<_>>()
        .into_iter()
        .filter_map(|key| {
            let kind = match (base.get(key), current.get(key)) {
                (None, Some(_)) => "Added",
                (Some(_), None) => "Deleted",
                (Some(a), Some(b)) if a != b => {
                    if a.bytes == b.bytes {
                        "Mode"
                    } else {
                        "Modified"
                    }
                }
                _ => return None,
            };
            Some((key.as_str(), kind))
        })
        .collect()
}

fn diff(a: Option<&File>, b: Option<&File>) -> Value {
    let (old, new) = (
        a.map_or(&[][..], |v| &v.bytes),
        b.map_or(&[][..], |v| &v.bytes),
    );
    let mut out = json!({"before":old.len(),"after":new.len(),"old_exec":a.is_some_and(|f|f.executable),"new_exec":b.is_some_and(|f|f.executable)});
    let lines = |buf: &[u8]| !buf.contains(&0) && std::str::from_utf8(buf).is_ok();
    if !lines(old) || !lines(new) {
        out["notice"] = json!("Binary file · preview unavailable");
        return out;
    }
    if old.len() + new.len() > 1024 * 1024 {
        out["notice"] = json!("Over 1 MiB · open in your editor to inspect");
        return out;
    }
    let left: Vec<_> = std::str::from_utf8(old)
        .unwrap()
        .split_inclusive('\n')
        .collect();
    let right: Vec<_> = std::str::from_utf8(new)
        .unwrap()
        .split_inclusive('\n')
        .collect();
    let first = left.iter().zip(&right).take_while(|(a, b)| a == b).count();
    let suffix = left[first..]
        .iter()
        .rev()
        .zip(right[first..].iter().rev())
        .take_while(|(a, b)| a == b)
        .count();
    let (x, y) = (
        &left[first..left.len() - suffix],
        &right[first..right.len() - suffix],
    );
    let cols = y.len() + 1;
    // Bound quadratic work on large rewrites. Preserve exact additions/deletions.
    let small = (x.len() + 1) * cols <= 1_000_000;
    let mut score = vec![0u32; if small { (x.len() + 1) * cols } else { 0 }];
    if small {
        for i in (0..x.len()).rev() {
            for j in (0..y.len()).rev() {
                let k = i * cols + j;
                score[k] = if x[i] == y[j] {
                    score[k + cols + 1] + 1
                } else {
                    score[k + cols].max(score[k + 1])
                };
            }
        }
    }
    let mut rows = vec![];
    let mut truncated = false;
    let mut add = |side: &str, n: usize, line: &str| {
        if rows.len() >= 500 {
            truncated = true;
            return;
        }
        let mut value = line.trim_end_matches('\n').replace('\r', "␍");
        if !line.ends_with('\n') {
            value.push_str("  ⟨no newline⟩");
        }
        if value.len() > 1200 {
            value = value.chars().take(400).collect::<String>() + "…";
            truncated = true;
        }
        rows.push(json!([side, n + 1, value]));
    };
    for (i, s) in left
        .iter()
        .enumerate()
        .take(first)
        .skip(first.saturating_sub(3))
    {
        add(" ", i, s)
    }
    let (mut i, mut j) = (0, 0);
    while i < x.len() || j < y.len() {
        let k = i * cols + j;
        if i < x.len() && j < y.len() && x[i] == y[j] {
            add(" ", first + j, y[j]);
            i += 1;
            j += 1;
        } else if i < x.len() && (j == y.len() || !small || score[k + cols] >= score[k + 1]) {
            add("-", first + i, x[i]);
            i += 1;
        } else {
            add("+", first + j, y[j]);
            j += 1;
        }
    }
    for (i, s) in right.iter().enumerate().skip(right.len() - suffix).take(3) {
        add(" ", i, s)
    }
    out["lines"] = Value::Array(rows);
    if truncated {
        out["notice"] = json!("Partial preview · inspect the complete file before approving");
    }
    out
}
struct CopyState {
    id: String,
    spec: Value,
    path: PathBuf,
    base: Files,
    current: Files,
    digest: String,
}
fn beside(root: &Path, tag: &str) -> Result<PathBuf> {
    Ok(root
        .parent()
        .context("Missing parent directory")?
        .join(format!("Engram-{tag}-{}", uid())))
}
async fn baseline(
    pool: &SqlitePool,
    id: &str,
    spec: &Value,
    pristine: bool,
) -> Result<(PathBuf, String)> {
    if let Some((dir, hash)) = sqlx::query_as::<_, (String, String)>(
        "SELECT folder,digest FROM coding_points WHERE proposal=? AND initial=1",
    )
    .bind(id)
    .fetch_optional(pool)
    .await?
    {
        return Ok((dir.into(), hash));
    }
    let root = PathBuf::from(text(spec, "directory")?);
    let dir = beside(&root, "baseline")?;
    if pristine {
        materialize(&dir, &scan(&root)?)?
    } else {
        project::export(spec, &dir).await?;
    }
    let sha = hash(&scan(&dir)?);
    sqlx::query("INSERT INTO coding_points VALUES(?,?,'Starting version',?,?,?,1)")
        .bind(uid())
        .bind(id)
        .bind(dir.to_str())
        .bind(&sha)
        .bind(now())
        .execute(pool)
        .await?;
    Ok((dir, sha))
}
pub(super) async fn seed(pool: &SqlitePool, spec: &Value) -> Result<()> {
    baseline(pool, text(spec, "proposal")?, spec, true).await?;
    Ok(())
}
async fn load(pool: &SqlitePool, id: &str) -> Result<CopyState> {
    let raw:String=sqlx::query_scalar("SELECT spec FROM coding_sessions WHERE proposal=? AND state IN ('opened','closed','interrupted')
        AND NOT EXISTS(SELECT 1 FROM coding_reviews WHERE request=coding_sessions.proposal)").bind(id).fetch_optional(pool).await?.context("Choose an opened coding session")?;
    let spec: Value = serde_json::from_str(&raw)?;
    ensure!(
        spec["follow_up"].is_null(),
        "Inspect changes on the original T3 project"
    );
    let path = sqlx::query_scalar::<_, String>(
        "SELECT folder FROM coding_restores WHERE proposal=? ORDER BY id DESC LIMIT 1",
    )
    .bind(id)
    .fetch_optional(pool)
    .await?
    .map(PathBuf::from)
    .unwrap_or(PathBuf::from(text(&spec, "directory")?));
    let (dir, sha) = baseline(pool, id, &spec, false).await?;
    let id = id.to_owned();
    tokio::task::spawn_blocking(move || {
        let base = scan(&dir)?;
        ensure!(
            hash(&base) == sha,
            "Starting files changed on disk. Review stopped."
        );
        let current = scan(&path)?;
        let digest = hash(&current);
        Ok(CopyState {
            id,
            spec,
            path,
            base,
            current,
            digest,
        })
    })
    .await?
}

pub(super) async fn manage(core: &Core, action: CodingAction) -> Result<Value> {
    use CodingAction::*;
    let id = match &action {
        Inspect { proposal, .. } | Checkpoint { proposal, .. } | Restore { proposal, .. } => {
            proposal
        }
        _ => bail!("Invalid review action"),
    };
    let mut copy = load(&core.pool, id).await?;
    let mut selected = None;
    let mut notice = "";
    match &action {
        Inspect { file, .. } => selected = file.as_deref(),
        Checkpoint {
            expected, label, ..
        } => {
            ensure!(
                expected == &copy.digest,
                "Files changed. Refresh before saving."
            );
            validate(label, 80)?;
            let dest = beside(&copy.path, "checkpoint")?;
            materialize(&dest, &copy.current)?;
            sqlx::query("INSERT INTO coding_points VALUES(?,?,?,?,?,?,0)")
                .bind(uid())
                .bind(id)
                .bind(label)
                .bind(dest.to_str())
                .bind(&copy.digest)
                .bind(now())
                .execute(&core.pool)
                .await?;
            notice = "Checkpoint saved locally.";
        }
        Restore {
            expected, point, ..
        } => {
            ensure!(
                expected == &copy.digest,
                "Files changed. Refresh before restoring."
            );
            let (dir, sha) = sqlx::query_as::<_, (String, String)>(
                "SELECT folder,digest FROM coding_points WHERE proposal=? AND id=?",
            )
            .bind(id)
            .bind(point)
            .fetch_optional(&core.pool)
            .await?
            .context("Checkpoint not found")?;
            let files = scan(Path::new(&dir))?;
            ensure!(
                hash(&files) == sha,
                "Checkpoint changed on disk. Restore cancelled."
            );
            let dest = beside(&copy.path, "restored")?;
            materialize(&dest, &files)?;
            project::initialize(&copy.spec, &dest).await?;
            ensure!(
                hash(&scan(&dest)?) == sha,
                "Could not verify restored files"
            );
            let mut tx = core.pool.begin().await?;
            changed(exec!(tx,"INSERT INTO coding_restores(proposal,point,folder,created)
              SELECT ?,?,?,? WHERE coalesce((SELECT folder FROM coding_restores WHERE proposal=? ORDER BY id DESC LIMIT 1),?)=?",
              id,point,dest.to_str(),now(),id,copy.spec["directory"].as_str(),copy.path.to_str()))?;
            exec!(
                tx,
                "INSERT INTO audit(time,origin,action,resource,outcome,metadata) VALUES(?,'user','coding.restore',?,'allowed',?)",
                now(),
                id,
                point
            );
            tx.commit().await?;
            copy.path = dest;
            copy.current = files;
            copy.digest = sha;
            notice = "Restored into a new active copy. Your previous folder and editor were left untouched.";
        }
        _ => unreachable!(),
    }
    let delta = changes(&copy.base, &copy.current);
    let file = selected
        .filter(|s| delta.iter().any(|(path, _)| path == s))
        .or_else(|| delta.first().map(|v| v.0));
    let preview = file.map(|s| diff(copy.base.get(s), copy.current.get(s)));
    let mut db = core.pool.acquire().await?;
    let points = rows!(
        db,
        "SELECT id,label,digest,created,initial FROM coding_points WHERE proposal=? ORDER BY created DESC",
        id
    );
    let reviews = rows!(
        db,
        "SELECT proposal,tool,state,verdict,result,tested_hash,updated FROM shared_sessions WHERE review_of=? ORDER BY updated DESC",
        id
    );
    let prior = rows!(
        db,
        "SELECT folder,created FROM coding_restores WHERE proposal=? ORDER BY id DESC",
        id
    );
    if !notice.is_empty() {
        core.notify();
    }
    Ok(
        json!({"id":copy.id,"directory":copy.path,"original":copy.spec["directory"],"digest":copy.digest,
        "tool":copy.spec["tool"],"title":copy.spec["prompt"].as_str().unwrap_or_default().lines().next(),
        "changes":delta,"file":file,"preview":preview,"points":points,"reviews":reviews,"restores":prior,"notice":notice}),
    )
}
pub(super) async fn prepare(pool: &SqlitePool, parent: &str, id: &str) -> Result<Value> {
    let copy = load(pool, parent).await?;
    let delta = changes(&copy.base, &copy.current);
    ensure!(!delta.is_empty(), "No code changes to test yet");
    let dest = beside(&copy.path, "tester")?;
    Ok(
        json!({"proposal":id,"review_of":parent,"implementation":copy.spec["prompt"],"repository":copy.path,"directory":dest,
        "commit":copy.digest,"files":copy.current.len(),"changes":delta.len(),"omitted":0}),
    )
}
pub(super) async fn checkout(pool: &SqlitePool, spec: &Value) -> Result<()> {
    let copy = load(pool, text(spec, "review_of")?).await?;
    ensure!(
        spec["commit"] == copy.digest && json!(copy.path) == spec["repository"],
        "Files changed after review. Request a new test."
    );
    let dest = Path::new(text(spec, "directory")?);
    materialize(dest, &copy.current)?;
    project::initialize(spec, dest).await?;
    let review = dest.join(".engram-review");
    folder(&review)?;
    let delta = changes(&copy.base, &copy.current);
    for (name, _) in &delta {
        if let Some(before) = copy.base.get(*name) {
            write(&review.join("before"), name, before)?;
        }
    }
    fs::write(
        review.join("changes.json"),
        serde_json::to_vec_pretty(&delta)?,
    )?;
    ensure!(
        hash(&scan(dest)?) == copy.digest,
        "Reviewer copy verification failed"
    );
    Ok(())
}
pub(super) fn report(spec: &Value) -> Result<String> {
    let root = Path::new(text(spec, "directory")?);
    ensure!(
        root.canonicalize()? == root && check(root)?.is_dir(),
        "Invalid review directory"
    );
    let path = root.join("ENGRAM_REVIEW.md");
    ensure!(
        check(&path)
            .context("Ask the reviewer to write ENGRAM_REVIEW.md first")?
            .is_file(),
        "Invalid report"
    );
    let mut body = String::new();
    fs::File::open(path)?.take(8193).read_to_string(&mut body)?;
    validate(&body, 8192)?;
    Ok(body)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn text_binary_and_large_diffs_are_bounded() {
        let file = |b: &[u8]| File {
            bytes: b.to_vec(),
            executable: false,
        };
        let a = file(b"one\ntwo\nthree\n");
        let b = file(b"one\nchanged\nthree\n");
        let v = diff(Some(&a), Some(&b));
        assert_eq!(v["lines"][1], json!(["-", 2, "two"]));
        assert_eq!(v["lines"][2], json!(["+", 2, "changed"]));
        assert!(diff(None, Some(&file(&[0, 1])))["notice"].is_string());
        assert!(diff(None, Some(&file(&b"hi\n".repeat(1000))))["notice"].is_string());
    }
}

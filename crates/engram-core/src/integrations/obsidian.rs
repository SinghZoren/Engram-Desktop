use super::*;
use engram_protocol::digest;
use std::io::Read;
const LIMIT: usize = 512 * 1024;

pub(super) fn verify(root: &Path) -> Result<()> {
    ensure!(
        root.parent().is_some() && regular(root)?.is_dir() && root.canonicalize()? == root,
        "Vault unavailable or moved"
    );
    ensure!(
        regular(&root.join(".obsidian"))
            .context("Choose the vault containing .obsidian")?
            .is_dir(),
        "Missing Obsidian settings directory"
    );
    Ok(())
}

pub(crate) fn validate_name(name: &str) -> Result<()> {
    #[cfg(windows)]
    ensure!(
        !name.contains('~'),
        "Use full filenames instead of Windows short names"
    );
    let stem = name
        .split('.')
        .next()
        .unwrap_or_default()
        .trim()
        .to_ascii_uppercase();
    ensure!(
        !name.is_empty()
            && name.trim() == name
            && !name.starts_with('.')
            && !name.ends_with('.')
            && !name.contains(['\\', ':', '*', '?', '"', '<', '>', '|', '/'])
            && !name.chars().any(char::is_control)
            && !matches!(
                stem.as_str(),
                "CON" | "PRN" | "AUX" | "NUL" | "CONIN$" | "CONOUT$"
            )
            && !stem
                .strip_prefix("COM")
                .or_else(|| stem.strip_prefix("LPT"))
                .is_some_and(|s| s.len() == 1 && s.as_bytes()[0].is_ascii_digit()),
        "Use a normal vault-relative path with / between folders"
    );
    Ok(())
}
fn note(path: &Path) -> bool {
    path.extension()
        .and_then(|v| v.to_str())
        .is_some_and(|s| s.eq_ignore_ascii_case("md") || s.eq_ignore_ascii_case("canvas"))
}
fn resolve(root: &Path, name: &str, create_parents: bool) -> Result<PathBuf> {
    validate(name, 1536)?;
    let mut parts = name.split('/').peekable();
    for n in parts.clone() {
        validate_name(n)?;
    }
    let mut p = root.to_owned();
    while let Some(part) = parts.next() {
        p.push(part);
        if parts.peek().is_some() {
            if create_parents && !p.try_exists()? {
                fs::create_dir(&p)?;
            }
            ensure!(
                regular(&p)?.is_dir() && p.canonicalize()?.starts_with(root),
                "Invalid folder"
            );
        }
    }
    Ok(p)
}
fn read(path: &Path) -> Result<String> {
    let m = regular(path)?;
    ensure!(
        m.is_file() && note(path) && m.len() <= LIMIT as u64,
        "Choose a Markdown note or Canvas up to 512 KiB"
    );
    let mut text = String::new();
    fs::File::open(path)?
        .take(LIMIT as u64 + 1)
        .read_to_string(&mut text)?;
    ensure!(
        text.len() <= LIMIT && !text.contains('\0'),
        "Unsupported note"
    );
    Ok(text)
}
fn relative(root: &Path, path: &Path) -> Result<String> {
    Ok(path
        .strip_prefix(root)?
        .to_str()
        .context("Invalid filename")?
        .replace(std::path::MAIN_SEPARATOR, "/"))
}
fn browse(root: &Path, folder: &Path, query: Option<&str>, cursor: usize) -> Result<Value> {
    let mut todo = vec![folder.to_owned()];
    let mut rows = Vec::new();
    let mut visited = 0;
    let mut budget = 24 * 1024 * 1024;
    let mut skipped = 0;
    let term = query.unwrap_or_default().to_lowercase();
    while let Some(dir) = todo.pop() {
        ensure!(
            regular(&dir)?.is_dir() && dir.canonicalize()?.starts_with(root),
            "Folder unavailable"
        );
        for e in fs::read_dir(dir)? {
            visited += 1;
            ensure!(
                visited <= 20000,
                "Too many files. Narrow the search to a subfolder."
            );
            let p = e?.path();
            if p.file_name()
                .and_then(|n| n.to_str())
                .is_none_or(|s| validate_name(s).is_err())
            {
                continue;
            }
            if !p.is_dir() && !note(&p) {
                continue;
            }
            let Ok(m) = regular(&p) else {
                skipped += 1;
                continue;
            };
            let path = relative(root, &p)?;
            if m.is_dir() && query.is_some() {
                todo.push(p.clone());
            }
            let mut preview = String::new();
            if query.is_some() && !path.to_lowercase().contains(&term) {
                if m.is_dir() {
                    continue;
                }
                if m.len() > budget {
                    skipped += 1;
                    continue;
                }
                budget -= m.len();
                let Ok(text) = read(&p) else {
                    skipped += 1;
                    continue;
                };
                let Some(line) = text
                    .lines()
                    .find(|line| line.to_lowercase().contains(&term))
                else {
                    continue;
                };
                preview = line.chars().take(180).collect();
            }
            rows.push(
                json!({"path":path,"kind":if m.is_dir(){"folder"}else{"file"},"preview":preview}),
            );
        }
    }
    rows.sort_by(|a, b| {
        b["kind"]
            .as_str()
            .cmp(&a["kind"].as_str())
            .then_with(|| a["path"].as_str().cmp(&b["path"].as_str()))
    });
    let total = rows.len();
    let items: Vec<_> = rows.into_iter().skip(cursor).take(100).collect();
    let next = (cursor.saturating_add(items.len()) < total).then(|| cursor + items.len());
    Ok(
        json!({"items":items,"next":next,"skipped":skipped,"total":total,"path":relative(root,folder)?,"query":query}),
    )
}

fn backup(root: &Path, name: &str, old: &str) -> Result<String> {
    let trash = root.join(".trash");
    if !trash.try_exists()? {
        fs::create_dir(&trash)?;
    }
    ensure!(
        regular(&trash)?.is_dir() && trash.canonicalize()?.starts_with(root),
        "Vault trash folder changed"
    );
    let folder = trash.join(format!("Engram-{}", uid()));
    fs::create_dir(&folder)?;
    let target = resolve(&folder, name, true)?;
    save(&target, None, old.as_bytes())?;
    relative(root, &target)
}
fn expected(a: &Value, prior: &str) -> Result<()> {
    ensure!(
        a["expected"].as_str() == Some(digest(prior).as_str()),
        "File changed. Read the latest version and retry with its hash."
    );
    Ok(())
}

pub(super) fn perform(root: &Path, op: &str, a: &Value) -> Result<Value> {
    verify(root)?;
    let name = a["path"].as_str().unwrap_or("");
    if matches!(op, "obsidian.list" | "obsidian.search") {
        let dir = if name.is_empty() {
            root.to_owned()
        } else {
            resolve(root, name, false)?
        };
        let q = if op == "obsidian.search" {
            Some(inbox::field(a, "query", 256)?)
        } else {
            None
        };
        return browse(
            root,
            &dir,
            q,
            a["offset"].as_u64().unwrap_or_default() as usize,
        );
    }
    let action = a["action"].as_str().unwrap_or("");
    if op == "obsidian.manage" && action == "mkdir" {
        let p = resolve(root, name, true)?;
        fs::create_dir(&p).context("Folder already exists or cannot be created")?;
        return Ok(json!({"path":name,"kind":"folder"}));
    }
    let path = resolve(root, name, false)?;
    if op == "obsidian.manage" && action == "move_folder" {
        let to = inbox::field(a, "to", 1536)?;
        let dest = resolve(root, to, false)?;
        ensure!(
            regular(&path)?.is_dir() && !dest.try_exists()? && !dest.starts_with(&path),
            "Select a new folder location"
        );
        let mut todo = vec![path.clone()];
        let mut count = 0;
        while let Some(dir) = todo.pop() {
            for item in fs::read_dir(dir)? {
                count += 1;
                ensure!(count <= 20000, "Move a smaller folder");
                let p = item?.path();
                validate_name(
                    p.file_name()
                        .and_then(|s| s.to_str())
                        .context("Unsupported filename")?,
                )?;
                if regular(&p)?.is_dir() {
                    todo.push(p)
                } else {
                    ensure!(
                        note(&p),
                        "Folder contains other files. Move it in Obsidian."
                    )
                }
            }
        }
        fs::rename(&path, dest)?;
        return Ok(json!({"path":to,"kind":"folder"}));
    }
    if op == "obsidian.manage" && action == "remove_empty_folder" {
        ensure!(regular(&path)?.is_dir(), "Select an empty folder");
        fs::remove_dir(&path)?;
        return Ok(json!({"removed":name}));
    }
    ensure!(note(&path), "Use .md or .canvas files");
    if op == "obsidian.write" {
        let mode = a["mode"].as_str().unwrap_or("create");
        let content = a["content"].as_str().context("Missing note content")?;
        let prior = match mode {
            "create" => {
                ensure!(!path.try_exists()?, "File already exists");
                None
            }
            "append" | "replace" => {
                let old = read(&path)?;
                expected(a, &old)?;
                Some(old)
            }
            _ => bail!("Choose create, append or replace"),
        };
        let text = if mode == "append" {
            format!("{}{content}", prior.as_deref().unwrap_or_default())
        } else {
            content.into()
        };
        ensure!(
            text.len() <= LIMIT && !text.contains('\0'),
            "Note too large or invalid"
        );
        if name.to_ascii_lowercase().ends_with(".canvas") {
            let v: Value = serde_json::from_str(&text).context("Invalid Canvas JSON")?;
            ensure!(
                v["nodes"].is_array() && v["edges"].is_array(),
                "A canvas needs nodes and edges"
            );
        }
        let previous = prior
            .as_ref()
            .map(|old| backup(root, name, old))
            .transpose()?;
        save(&path, prior.as_deref().map(str::as_bytes), text.as_bytes())?;
        return Ok(json!({"path":name,"hash":digest(&text),"previous":previous}));
    }
    let text = read(&path)?;
    if op == "obsidian.read" {
        return Ok(json!({"path":name,"content":text,"hash":digest(&text)}));
    }
    ensure!(op == "obsidian.manage", "Unsupported Obsidian action");
    expected(a, &text)?;
    match action {
        "move" => {
            let to = inbox::field(a, "to", 1536)?;
            let dest = resolve(root, to, false)?;
            ensure!(
                dest.extension() == path.extension(),
                "Keep the current file extension"
            );
            save(&dest, None, text.as_bytes())?;
            ensure!(
                read(&path)? == text,
                "Source changed. Both copies preserved."
            );
            fs::remove_file(path)?;
            Ok(json!({"path":to,"hash":digest(&text)}))
        }
        "trash" => {
            let location = backup(root, name, &text)?;
            ensure!(read(&path)? == text, "File changed. Original preserved.");
            fs::remove_file(path)?;
            Ok(json!({"trashed":name,"backup":location}))
        }
        _ => bail!("Unsupported Obsidian file action"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn links_and_unmanaged_files_are_blocked() -> Result<()> {
        let temp = tempfile::tempdir()?;
        let root = temp.path().canonicalize()?.join("Vault");
        fs::create_dir_all(root.join(".obsidian"))?;
        let outside = temp.path().join("outside.md");
        fs::write(&outside, "private")?;
        fs::hard_link(&outside, root.join("Alias.md"))?;
        assert!(perform(&root, "obsidian.read", &json!({"path":"Alias.md"})).is_err());
        #[cfg(unix)]
        std::os::unix::fs::symlink(temp.path(), root.join("linked"))?;
        for path in [
            "linked/outside.md",
            "../outside.md",
            "/absolute.md",
            ".obsidian/config.md",
            "a.cmd",
            "C:/bad.md",
            "path:stream.md",
        ] {
            assert!(
                perform(
                    &root,
                    "obsidian.write",
                    &json!({"path":path,"mode":"create","content":"changed"})
                )
                .is_err()
            );
        }
        assert_eq!(fs::read_to_string(&outside)?, "private");
        assert_eq!(perform(&root, "obsidian.list", &json!({}))?["total"], 0);
        Ok(())
    }
    #[test]
    fn folders_moves_and_stale_replacements() -> Result<()> {
        let temp = tempfile::tempdir()?;
        let dir = temp.path().canonicalize()?;
        fs::create_dir(dir.join(".obsidian"))?;
        let call = |op: &str, a: Value| perform(&dir, op, &a);
        call(
            "obsidian.manage",
            json!({"action":"mkdir","path":"Work/01"}),
        )?;
        call(
            "obsidian.write",
            json!({"mode":"create","path":"Work/01/Hello.md","content":"A"}),
        )?;
        call(
            "obsidian.manage",
            json!({"action":"move_folder","path":"Work/01","to":"Work/02"}),
        )?;
        let path = "Work/02/Hello.md";
        assert!(
            call(
                "obsidian.manage",
                json!({"action":"remove_empty_folder","path":"Work/02"})
            )
            .is_err()
        );
        let note = call("obsidian.read", json!({"path":path}))?;
        let change = json!({"mode":"replace","path":path,"content":"B","expected":note["hash"]});
        call("obsidian.write", change.clone())?;
        assert!(call("obsidian.write", change).is_err());
        assert_eq!(fs::read_to_string(dir.join(path))?, "B");
        assert!(
            call(
                "obsidian.write",
                json!({"mode":"create","path":"unsafe.canvas","content":"{}"})
            )
            .is_err()
        );
        Ok(())
    }
}

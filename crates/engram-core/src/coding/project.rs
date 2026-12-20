//! Export ordinary blobs from a pinned local commit. Never check out untrusted
//! hooks, symlinks, gitlinks, history, source configuration or untracked files.
use super::*;
use std::process::Stdio;
use tokio::io::{AsyncReadExt, AsyncWriteExt};

const MAX: u64 = 128 * 1024 * 1024;
async fn git(root: &Path, args: &[&str], input: Vec<u8>, limit: u64) -> Result<Vec<u8>> {
    let null = if cfg!(windows) { "NUL" } else { "/dev/null" };
    let mut cmd = tokio::process::Command::new(
        tools::installed("git").context("Install Git and reopen Engram")?,
    );
    #[cfg(windows)]
    cmd.creation_flags(0x08000000);
    let mut proc = cmd
        .current_dir(root)
        .env_clear()
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_CONFIG_GLOBAL", null)
        .env("GIT_NO_REPLACE_OBJECTS", "1")
        .env("GIT_ALLOW_PROTOCOL", "")
        .env("GIT_NO_LAZY_FETCH", "1")
        .env("GIT_ATTR_NOSYSTEM", "1")
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("GIT_OPTIONAL_LOCKS", "0")
        .args([
            "-c",
            &format!("core.hooksPath={null}"),
            "-c",
            "core.fsmonitor=false",
            "-c",
            "core.autocrlf=false",
            "-c",
            "user.name=Engram snapshot",
            "-c",
            "user.email=snapshot@invalid.example",
            "-c",
            "commit.gpgsign=false",
        ])
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .kill_on_drop(true)
        .spawn()?;
    let mut stdin = proc.stdin.take().unwrap();
    let mut stdout = proc.stdout.take().unwrap().take(limit + 1);
    let mut bytes = Vec::new();
    tokio::time::timeout(Duration::from_secs(30), async {
        tokio::try_join!(
            async move { stdin.write_all(&input).await },
            stdout.read_to_end(&mut bytes)
        )?;
        ensure!(
            bytes.len() as u64 <= limit,
            "Project exceeds the session copy limit"
        );
        ensure!(
            proc.wait().await?.success(),
            "Git {} failed. Choose a complete local Git repository with a commit.",
            args[0]
        );
        Ok::<_, anyhow::Error>(())
    })
    .await
    .context("Local Git timed out")??;
    Ok(bytes)
}
async fn head(root: &Path) -> Result<String> {
    ensure!(
        root.join(".git").is_dir() || root.join(".git").is_file(),
        "Choose the root of a local Git repository"
    );
    let sha = String::from_utf8(
        git(
            root,
            &["rev-parse", "--verify", "HEAD^{commit}"],
            vec![],
            128,
        )
        .await?,
    )?
    .trim()
    .to_owned();
    ensure!(
        matches!(sha.len(), 40 | 64) && sha.bytes().all(|b| b.is_ascii_hexdigit()),
        "Invalid commit"
    );
    Ok(sha)
}
struct Blob {
    file: String,
    oid: String,
    size: usize,
    executable: bool,
}
pub(super) fn omit(s: &str) -> bool {
    let lower = s.to_ascii_lowercase();
    lower.split('/').any(|s| {
        matches!(
            s,
            ".git"
                | ".claude"
                | ".codex"
                | ".vscode"
                | ".idea"
                | ".agent"
                | ".agents"
                | ".gemini"
                | ".antigravity"
                | ".ssh"
                | ".aws"
                | ".npmrc"
                | ".netrc"
                | ".mcp.json"
                | "t3.json"
                | ".t3"
                | ".gitattributes"
                | "engram_request.md"
                | "engram_review.md"
                | ".engram-review"
                | "id_rsa"
                | "id_ed25519"
                | "credentials.json"
        ) || s.starts_with(".env")
            || s.ends_with(".key")
            || s.ends_with(".pem")
            || s.ends_with(".pfx")
            || s.ends_with(".p12")
    })
}
async fn tree(root: &Path, sha: &str) -> Result<(Vec<Blob>, usize)> {
    let listing =
        String::from_utf8(git(root, &["ls-tree", "-rzl", sha], vec![], 8 * 1024 * 1024).await?)
            .context("Project filenames must be UTF-8")?;
    let mut files = vec![];
    let mut omitted = 0;
    let mut bytes = 0;
    for line in listing.split_terminator('\0') {
        let (meta, file) = line.split_once('\t').context("Bad tree entry")?;
        ensure!(
            !file.contains(['\\', ':'])
                && !file.chars().any(char::is_control)
                && file
                    .split('/')
                    .all(|c| !c.is_empty() && !c.ends_with([' ', '.']) && !c.contains('~')),
            "Unsupported project path"
        );
        let mut fields = meta.split_whitespace();
        let mode = fields.next();
        if !matches!(mode, Some("100644" | "100755")) || omit(file) {
            omitted += 1;
            continue;
        }
        ensure!(fields.next() == Some("blob"), "Invalid project entry");
        let oid = fields.next().context("Missing object")?.to_string();
        let size = fields
            .next()
            .context("Missing file size")?
            .parse::<usize>()?;
        ensure!(
            size <= MAX as usize && files.len() < 20000,
            "Session limit is 20,000 files and 128 MiB"
        );
        bytes += size;
        ensure!(bytes <= MAX as usize, "Session limit is 128 MiB");
        files.push(Blob {
            file: file.to_owned(),
            oid,
            size,
            executable: mode == Some("100755"),
        });
    }
    ensure!(!files.is_empty(), "No files available to export");
    Ok((files, omitted))
}
pub(super) async fn inspect(repository: &str, id: &str) -> Result<Value> {
    ensure!(
        Uuid::parse_str(id)?.to_string() == id && Path::new(repository).is_absolute(),
        "Choose a local project"
    );
    let root = Path::new(repository).canonicalize()?;
    #[cfg(windows)]
    ensure!(
        matches!(root.components().next(),Some(std::path::Component::Prefix(p)) if matches!(p.kind(),std::path::Prefix::VerbatimDisk(_)|std::path::Prefix::Disk(_))),
        "Select a local drive"
    );
    let dest = root
        .parent()
        .context("Choose a project folder")?
        .join(format!("Engram-session-{id}"));
    ensure!(!dest.try_exists()?, "The session folder already exists");
    let sha = head(&root).await?;
    let (files, omitted) = tree(&root, &sha).await?;
    Ok(
        json!({"repository":root,"directory":dest,"commit":sha,"files":files.len(),"omitted":omitted}),
    )
}
pub(super) async fn copy(spec: &Value) -> Result<()> {
    let root = Path::new(text(spec, "repository")?);
    let dest = Path::new(text(spec, "directory")?);
    let sha = text(spec, "commit")?;
    ensure!(
        head(root).await? == sha,
        "The project moved. Request a fresh session."
    );
    export(spec, dest).await?;
    initialize(spec, dest).await?;
    ensure!(head(root).await? == sha, "Base moved while copying");
    Ok(())
}
pub(super) async fn export(spec: &Value, dest: &Path) -> Result<()> {
    let root = Path::new(text(spec, "repository")?);
    let sha = text(spec, "commit")?;
    let (files, _) = tree(root, sha).await?;
    let input = files
        .iter()
        .map(|b| format!("{}\n", b.oid))
        .collect::<String>()
        .into_bytes();
    let data = git(root, &["cat-file", "--batch"], input, MAX + 3 * 1024 * 1024).await?;
    fs::create_dir(dest)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(dest, fs::Permissions::from_mode(0o700))?;
    }
    let mut rest = &data[..];
    for b in files {
        let header = format!("{} blob {}\n", b.oid, b.size);
        rest = rest
            .strip_prefix(header.as_bytes())
            .context("Unexpected Git object")?;
        ensure!(rest.get(b.size) == Some(&b'\n'), "Truncated Git object");
        let path = dest.join(b.file);
        fs::create_dir_all(path.parent().unwrap())?;
        let mut f = fs::File::create_new(&path)?;
        std::io::Write::write_all(&mut f, &rest[..b.size])?;
        if b.executable {
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                f.set_permissions(fs::Permissions::from_mode(0o700))?;
            }
        }
        rest = &rest[b.size + 1..];
    }
    Ok(())
}
pub(super) async fn initialize(spec: &Value, dest: &Path) -> Result<()> {
    let sha = text(spec, "commit")?;
    let branch = format!(
        "--initial-branch=engram/session-{}",
        text(spec, "proposal")?
    );
    git(
        dest,
        &["init", "--template=", &branch, "--quiet"],
        vec![],
        1024,
    )
    .await?;
    git(dest, &["add", "-f", "--", "."], vec![], 1024).await?;
    git(
        dest,
        &[
            "commit",
            "--allow-empty",
            "-q",
            "-m",
            &format!("Independent snapshot of {sha}"),
        ],
        vec![],
        1024,
    )
    .await?;
    let mut brief = fs::File::create_new(dest.join("ENGRAM_REQUEST.md"))?;
    std::io::Write::write_all(&mut brief, text(spec, "prompt")?.as_bytes())?;
    Ok(())
}

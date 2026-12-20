//! Phase one never accepts a repository path from an IPC client.
use super::*;
use std::{
    fs,
    process::{Command as Git, Stdio},
};
pub(super) const README: &str =
    "Disposable Engram runner fixture.\nThe sample project has one file and no dependencies.\n";
pub(super) const REPORT: &str = "report.md";
pub(super) fn dir(root: &Path, task: &str) -> Result<std::path::PathBuf> {
    ensure!(
        Uuid::parse_str(task)?.to_string() == task,
        "Invalid task identifier"
    );
    Ok(root.join(task))
}
pub(super) fn path(p: &Path) -> Result<&str> {
    p.to_str().context("Use a UTF-8 scratch directory")
}
fn check(p: &Path, directory: bool) -> Result<()> {
    let m = p.symlink_metadata()?;
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        ensure!(m.file_attributes() & 0x400 == 0, "Unexpected reparse point");
    }
    ensure!(
        if directory { m.is_dir() } else { m.is_file() },
        "Unexpected fixture entry"
    );
    Ok(())
}
fn git(repo: &Path, args: &[&str]) -> Result<String> {
    let null = if cfg!(windows) { "NUL" } else { "/dev/null" };
    let mut child = Git::new("git")
        .env_clear()
        .current_dir(repo)
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_CONFIG_GLOBAL", null)
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("GIT_ALLOW_PROTOCOL", "")
        .env("GIT_ATTR_NOSYSTEM", "1")
        .env("GIT_NO_REPLACE_OBJECTS", "1")
        .args([
            "-c",
            &format!("core.hooksPath={null}"),
            "-c",
            "core.autocrlf=false",
            "-c",
            "core.fsmonitor=false",
            "-c",
            "user.name=Engram fixture",
            "-c",
            "user.email=fixture@invalid.example",
            "-c",
            "commit.gpgsign=false",
        ])
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .context("Git unavailable")?;
    let start = Instant::now();
    while child.try_wait()?.is_none() {
        if start.elapsed() > Duration::from_secs(5) {
            let _ = child.kill();
            child.wait()?;
            bail!("Git timed out preparing the local fixture");
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    let result = child.wait_with_output()?;
    ensure!(
        result.status.success(),
        "Git {} refused the local fixture",
        args[0]
    );
    Ok(String::from_utf8(result.stdout)?.trim().to_owned())
}
pub(super) fn prepare(root: &Path, task: &str) -> Result<(String, String, String)> {
    let base = dir(root, task)?;
    let repo = base.join("repo");
    if !root.try_exists()? {
        fs::create_dir(root)?;
    }
    check(root, true)?;
    fs::create_dir(&base)?;
    fs::create_dir(&repo)?;
    git(
        &repo,
        &["init", "--template=", "--initial-branch=main", "--quiet"],
    )?;
    vault::durable_file(&repo.join("README.md"), README.as_bytes())?;
    git(&repo, &["add", "--", "README.md"])?;
    git(&repo, &["commit", "--quiet", "-m", "Disposable fixture"])?;
    let sha = git(&repo, &["rev-parse", "--verify", "HEAD"])?;
    let config = hash(&fs::read(repo.join(".git/config"))?);
    verify(&repo, &sha, &config)?;
    Ok((path(&repo)?.into(), sha, config))
}
pub(super) fn verify(repo: &Path, sha: &str, config: &str) -> Result<()> {
    let base = repo.parent().context("Missing fixture")?;
    let gitdir = repo.join(".git");
    for d in [
        base.parent().context("Missing scratch directory")?,
        base,
        repo,
        &gitdir,
        &gitdir.join("refs"),
        &gitdir.join("refs/heads"),
    ] {
        check(d, true)?;
    }
    for f in ["config", "HEAD", "refs/heads/main"] {
        check(&gitdir.join(f), false)?;
    }
    ensure!(
        hash(&fs::read(gitdir.join("config"))?) == config,
        "Fixture configuration changed"
    );
    ensure!(
        fs::read_to_string(gitdir.join("HEAD"))?.trim() == "ref: refs/heads/main"
            && fs::read_to_string(gitdir.join("refs/heads/main"))?.trim() == sha
            && matches!(sha.len(), 40 | 64)
            && sha.bytes().all(|b| b.is_ascii_hexdigit()),
        "Base branch moved"
    );
    Ok(())
}
pub(super) fn checkout(x: &Execution) -> Result<Vec<u8>> {
    x.verify_base()?;
    ensure!(!x.worktree.try_exists()?, "Worktree already exists");
    git(
        Path::new(&x.spec.repo),
        &[
            "worktree",
            "add",
            "--quiet",
            "-b",
            &x.branch,
            path(&x.worktree)?,
            &x.base_sha,
        ],
    )?;
    check(&x.worktree, true)?;
    check(&x.worktree.join(".git"), false)?;
    ensure!(
        fs::read_dir(&x.worktree)?.count() == 2,
        "Unexpected checkout contents"
    );
    ensure!(
        pristine_readme(&x.worktree.join("README.md"))?,
        "Unexpected fixture contents"
    );
    // Keep the administrative pointer outside the job's view during execution.
    let git_marker = fs::read(x.worktree.join(".git"))?;
    fs::remove_file(x.worktree.join(".git"))?;
    Ok(git_marker)
}
pub(super) fn scan(data: &str) -> bool {
    let lower = data.to_lowercase();
    [
        "private key-----",
        "password=",
        "password:",
        "api_key",
        "apikey",
        "api-key",
        "secret",
        "bearer ",
        "access_token",
        "authorization:",
        "sk-",
        "ghp_",
        "github_pat_",
        "akia",
        "eg_",
        "whsec_",
        "xoxb-",
    ]
    .iter()
    .any(|s| lower.contains(s))
        || data
            .split(|c: char| !c.is_ascii_alphanumeric() && !"+/_=-".contains(c))
            .any(|part| {
                part.len() >= 32
                    && part.bytes().any(|b| b.is_ascii_alphabetic())
                    && part.bytes().any(|b| b.is_ascii_digit())
            })
}
fn pristine_readme(path: &Path) -> Result<bool> {
    check(path, false)?;
    let metadata = fs::metadata(path)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        if metadata.mode() & 0o111 != 0 || metadata.nlink() != 1 {
            return Ok(false);
        }
    }
    Ok(metadata.len() == README.len() as u64 && fs::read(path)? == README.as_bytes())
}
pub(super) fn inspect(dir: &Path, report: &[u8]) -> Result<(String, bool)> {
    check(dir, true)?;
    let mut diff = String::new();
    let mut outside = false;
    let mut readme = false;
    for entry in fs::read_dir(dir)? {
        let p = entry?.path();
        if p == dir.join("README.md") && pristine_readme(&p).unwrap_or(false) {
            readme = true;
        } else {
            outside = true;
            let name = p.file_name().context("Unknown entry")?.to_string_lossy();
            if diff.len() < 4096 {
                diff.push_str(&format!("Unexpected or changed entry {name:?}\n"));
            }
        }
    }
    if !readme {
        outside = true;
        diff.push_str("README.md missing or modified\n");
    }
    if !outside && !report.is_empty() {
        let text = std::str::from_utf8(report)?;
        diff.push_str(&format!(
            "--- /dev/null\n+++ b/{REPORT}\n@@ -0,0 +1,{} @@\n",
            text.split_terminator('\n').count()
        ));
        for line in text.split_terminator('\n') {
            diff.push('+');
            diff.push_str(line);
            diff.push('\n');
        }
        if !text.ends_with('\n') {
            diff.push_str("\\ No newline at end of file\n");
        }
        if !scan(&diff) {
            vault::durable_file(&dir.join(REPORT), report)?;
        }
    }
    Ok((diff, outside))
}

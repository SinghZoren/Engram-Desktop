//! Explicit desktop action only. No startup telemetry or MCP update operation.
use super::{Command, Ui, Value, client, list, string};
use anyhow::{Context as _, Result, bail, ensure};
use gpui::Context;
use reqwest::Client;
use semver::Version;
use sha2::{Digest, Sha256};
use std::{
    env, fs,
    io::{Read, Write},
    path::{Path, PathBuf},
    process::{Command as Process, Stdio},
    thread,
    time::Duration,
};

const REPO: &str = "SinghZoren/Engram-Desktop";
const PREFIX: &str = ".engram-update-";
const MAX: u64 = 256 * 1024 * 1024;
const MAC: bool = cfg!(target_os = "macos");
const BINARIES: [&str; 5] = [
    "engram-desktop",
    "engram",
    "engram-gateway",
    "engram-mcp",
    "engram-daemon",
];
fn exe(name: &str) -> String {
    format!("{name}{}", env::consts::EXE_SUFFIX)
}
fn archive_name() -> Result<&'static str> {
    Ok(match (env::consts::OS, env::consts::ARCH) {
        ("windows", "x86_64") => "Engram-Windows-x64.zip",
        ("macos", "aarch64") => "Engram-macOS-arm64.tar.gz",
        ("macos", "x86_64") => "Engram-macOS-x64.tar.gz",
        ("linux", "x86_64") => "Engram-Linux-x64.tar.gz",
        _ => bail!("No GitHub build for this platform"),
    })
}
fn members() -> Vec<String> {
    let mut paths: Vec<_> = BINARIES
        .iter()
        .map(|b| {
            if MAC {
                format!("Engram.app/Contents/MacOS/{b}")
            } else {
                exe(b)
            }
        })
        .collect();
    if MAC {
        for path in [
            "Info.plist",
            "Resources/Engram.icns",
            "_CodeSignature/CodeResources",
        ] {
            paths.push(format!("Engram.app/Contents/{path}"));
        }
    }
    paths
}
fn targets() -> Vec<String> {
    if MAC {
        vec!["Engram.app".into()]
    } else {
        members()
    }
}
fn location() -> Result<PathBuf> {
    let path = env::current_exe()?;
    let base = path
        .ancestors()
        .nth(if MAC { 4 } else { 1 })
        .context("Unknown application directory")?;
    ensure!(
        base.join(&members()[0]).canonicalize()? == path.canonicalize()?,
        "Use the extracted Engram app"
    );
    ensure!(
        !base.join(".git").exists()
            && !(base.parent().is_some_and(|p| p.ends_with("target"))
                && (base.ends_with("debug") || base.ends_with("release"))),
        "Use the packaged app to update. Source builds are managed by Cargo."
    );
    for target in targets() {
        let metadata = base
            .join(target)
            .symlink_metadata()
            .context("Extract the complete Engram package first")?;
        ensure!(
            !metadata.is_symlink()
                && if MAC {
                    metadata.is_dir()
                } else {
                    metadata.is_file()
                },
            "Unexpected installation layout"
        );
    }
    Ok(base.into())
}

struct Release {
    version: Version,
    url: String,
    sha: String,
    bytes: u64,
}
fn select(data: &Value, current: &Version, asset: &str) -> Result<Option<Release>> {
    let releases = data.as_array().context("Invalid GitHub response")?;
    let Some((version, r)) = releases
        .iter()
        .filter_map(|r| {
            if r["draft"] != false || !r["published_at"].is_string() {
                return None;
            }
            let v = Version::parse(r["tag_name"].as_str()?.strip_prefix('v')?).ok()?;
            (v.build.is_empty() && &v > current).then_some((v, r))
        })
        .max_by(|a, b| a.0.cmp(&b.0))
    else {
        return Ok(None);
    };
    let file = list(r, "assets")
        .iter()
        .find(|x| x["name"] == asset && x["state"] == "uploaded")
        .context("The new release has no complete build for this platform")?;
    let sha = string(file, "digest")
        .strip_prefix("sha256:")
        .context("This asset has no GitHub SHA-256 digest")?;
    ensure!(
        sha.len() == 64 && sha.bytes().all(|c| c.is_ascii_hexdigit()),
        "Invalid release digest"
    );
    let bytes = file["size"].as_u64().unwrap_or_default();
    ensure!((1..=MAX).contains(&bytes), "Unexpected release size");
    let url = format!("https://github.com/{REPO}/releases/download/v{version}/{asset}");
    ensure!(
        file["browser_download_url"] == url,
        "Unexpected release location"
    );
    Ok(Some(Release {
        version,
        url,
        sha: sha.to_ascii_lowercase(),
        bytes,
    }))
}
async fn download(client: &Client, url: &str, limit: u64) -> Result<Vec<u8>> {
    let mut r = client
        .get(url)
        .send()
        .await
        .context("Could not reach GitHub")?;
    ensure!(
        r.status().is_success(),
        "GitHub returned {}. Try again later.",
        r.status()
    );
    let mut bytes = vec![];
    while let Some(chunk) = r.chunk().await.context("Download interrupted")? {
        ensure!(
            (bytes.len() + chunk.len()) as u64 <= limit,
            "Update download too large"
        );
        bytes.extend_from_slice(&chunk);
    }
    Ok(bytes)
}
fn sha(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}
fn unarchive(archive: &Path, stage: &Path) -> Result<()> {
    #[cfg(windows)]
    let tar = PathBuf::from(env::var_os("SystemRoot").context("No Windows directory")?)
        .join("System32/tar.exe");
    #[cfg(not(windows))]
    let tar = PathBuf::from("/usr/bin/tar");
    let mut remaining = MAX * 2;
    for (index, name) in members().iter().enumerate() {
        // Stream only exact known members. Never let archive paths, permissions
        // or links choose a filesystem destination.
        let mut cmd = Process::new(&tar);
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            cmd.creation_flags(0x08000000);
        }
        let mut child = cmd
            .env_remove("TAR_OPTIONS")
            .arg("-xOf")
            .arg(archive)
            .arg(format!("Engram/{name}"))
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .context("System tar unavailable")?;
        let path = stage.join(name);
        fs::create_dir_all(path.parent().unwrap())?;
        let mut out = fs::File::create_new(&path)?;
        let n = std::io::copy(
            &mut child.stdout.take().unwrap().take(remaining + 1),
            &mut out,
        )?;
        ensure!(
            child.wait()?.success() && n > 0 && n <= remaining,
            "Missing or invalid release file {name}"
        );
        remaining -= n;
        out.sync_all()?;
        if index < BINARIES.len() {
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                out.set_permissions(fs::Permissions::from_mode(0o755))?;
            }
            let mut magic = [0; 4];
            fs::File::open(&path)?.read_exact(&mut magic)?;
            ensure!(
                match env::consts::OS {
                    "windows" => magic.starts_with(b"MZ"),
                    "linux" => &magic == b"\x7fELF",
                    "macos" => matches!(magic, [207, 250, 237, 254] | [202, 254, 186, 190]),
                    _ => false,
                },
                "Invalid executable from GitHub"
            );
        }
    }
    #[cfg(target_os = "macos")]
    ensure!(
        Process::new("/usr/bin/codesign")
            .args(["--verify", "--deep", "--strict"])
            .arg(stage.join("Engram.app"))
            .status()?
            .success(),
        "macOS bundle validation failed"
    );
    Ok(())
}

fn fingerprint(dir: &Path) -> Result<String> {
    let mut h = Sha256::new();
    for name in members() {
        let path = dir.join(name);
        ensure!(
            path.symlink_metadata()?.is_file(),
            "Expected a regular executable"
        );
        h.update(Sha256::digest(fs::read(path)?));
    }
    Ok(format!("{:x}", h.finalize()))
}
struct Staged {
    dir: tempfile::TempDir,
    hash: String,
    version: Version,
}
fn stage(base: &Path, release: Release, bytes: Vec<u8>) -> Result<Staged> {
    ensure!(
        bytes.len() as u64 == release.bytes && sha(&bytes) == release.sha,
        "GitHub download verification failed. Kept the current version."
    );
    let dir = tempfile::Builder::new()
        .prefix(PREFIX)
        .tempdir_in(base)
        .context("Move Engram to a writable location before updating")?;
    let archive = dir.path().join(archive_name()?);
    fs::write(&archive, bytes)?;
    let next = dir.path().join("next");
    unarchive(&archive, &next)?;
    fs::remove_file(archive)?;
    let hash = fingerprint(&next)?;
    fs::copy(env::current_exe()?, dir.path().join(exe("engram-updater")))?;
    Ok(Staged {
        dir,
        hash,
        version: release.version,
    })
}
async fn fetch() -> Result<Option<Staged>> {
    let client = Client::builder()
        .user_agent(concat!("Engram/", env!("CARGO_PKG_VERSION")))
        .https_only(true)
        .connect_timeout(Duration::from_secs(12))
        .timeout(Duration::from_secs(180))
        .redirect(reqwest::redirect::Policy::custom(|attempt| {
            if attempt.previous().len() < 5
                && attempt.url().scheme() == "https"
                && matches!(
                    attempt.url().host_str(),
                    Some(
                        "github.com"
                            | "release-assets.githubusercontent.com"
                            | "objects.githubusercontent.com"
                            | "github-releases.githubusercontent.com"
                    )
                )
            {
                attempt.follow()
            } else {
                attempt.stop()
            }
        }))
        .build()?;
    let data = download(
        &client,
        &format!("https://api.github.com/repos/{REPO}/releases?per_page=100"),
        8 * 1024 * 1024,
    )
    .await?;
    let Some(release) = select(
        &serde_json::from_slice(&data)?,
        &Version::parse(env!("CARGO_PKG_VERSION"))?,
        archive_name()?,
    )?
    else {
        return Ok(None);
    };
    let base = location()?;
    let bytes = download(&client, &release.url, release.bytes).await?;
    tokio::task::spawn_blocking(move || stage(&base, release, bytes))
        .await?
        .map(Some)
}

// Preserve other files in the install directory. On an error, restore every
// replaced component before trying to restart the previous build.
fn rollback(base: &Path, stage: &Path, done: &[String]) -> Result<()> {
    for name in done.iter().rev() {
        let live = base.join(name);
        if live.try_exists()? {
            fs::rename(&live, stage.join("next").join(name))?;
        }
        fs::rename(stage.join("previous").join(name), live)?;
    }
    Ok(())
}
fn replace(base: &Path, stage: &Path, names: &[String]) -> Result<()> {
    let backup = stage.join("previous");
    fs::create_dir(&backup)?;
    for (i, name) in names.iter().enumerate() {
        let live = base.join(name);
        if let Err(e) = fs::rename(&live, backup.join(name)) {
            rollback(base, stage, &names[..i])?;
            return Err(e.into());
        }
        if let Err(e) = fs::rename(stage.join("next").join(name), &live) {
            rollback(base, stage, &names[..=i])?;
            return Err(e.into());
        }
    }
    Ok(())
}
pub(super) fn apply() -> Result<()> {
    let current = env::current_exe()?;
    let stage = current.parent().context("Missing staging directory")?;
    ensure!(
        stage
            .file_name()
            .and_then(|x| x.to_str())
            .is_some_and(|s| s.starts_with(PREFIX))
            && current.file_name() == Some(std::ffi::OsStr::new(&exe("engram-updater"))),
        "Run the updater from Settings"
    );
    let base = stage.parent().context("Missing application directory")?;
    let expected = env::args().nth(2).context("Missing package digest")?;
    let mut go = [0; 1];
    std::io::stdin().read_exact(&mut go)?;
    ensure!(go == [1], "Cancelled update");
    thread::sleep(Duration::from_millis(1500));
    let desktop = base.join(&members()[0]);
    let names = targets();
    let restart = || Process::new(&desktop).current_dir(base).spawn();
    let update = (|| -> Result<()> {
        ensure!(
            fingerprint(&stage.join("next"))? == expected,
            "Staged update changed"
        );
        for n in 0..30 {
            match replace(base, stage, &names) {
                Ok(()) => return Ok(()),
                Err(err) => {
                    // Only an empty backup can be retried. Preserve any
                    // recoverable files if rollback itself failed.
                    if n == 29 || fs::remove_dir(stage.join("previous")).is_err() {
                        return Err(err);
                    }
                    thread::sleep(Duration::from_millis(300));
                }
            }
        }
        unreachable!()
    })();
    if let Err(e) = update {
        let _ = fs::write(stage.join("update-error.txt"), e.to_string());
        let _ = Process::new(desktop)
            .arg("--update-failed")
            .current_dir(base)
            .spawn();
        return Err(e);
    }
    if let Err(err) = restart() {
        rollback(base, stage, &names)?;
        let _ = Process::new(&desktop)
            .arg("--update-failed")
            .current_dir(base)
            .spawn();
        return Err(err.into());
    }
    Ok(())
}
fn idle(data: &Value) -> bool {
    !list(data, "tasks").iter().any(|v| v["status"] == "running")
        && !list(&data["group"], "requests")
            .iter()
            .any(|r| r["outcome"] == "opening")
}
async fn shutdown(staged: Staged) -> Result<()> {
    ensure!(
        idle(&client::call("local", Command::Snapshot).await?),
        "Wait for active jobs to finish before updating"
    );
    let mut child = Process::new(staged.dir.path().join(exe("engram-updater")))
        .arg("--apply-update")
        .arg(staged.hash)
        .stdin(Stdio::piped())
        .current_dir(staged.dir.path())
        .spawn()
        .context("Could not start the update helper")?;
    let mut pipe = child
        .stdin
        .take()
        .context("Could not connect to update helper")?;
    client::call("local", Command::Shutdown).await?;
    let _ = staged.dir.keep();
    pipe.write_all(&[1])?;
    Ok(())
}
impl Ui {
    pub(super) fn update_app(&mut self, cx: &mut Context<Self>) {
        if self.updating {
            return;
        }
        if !idle(&self.data) {
            self.update_status = "Wait for active jobs to finish before updating.".into();
            return;
        }
        self.updating = true;
        self.update_status = "Checking GitHub and verifying any newer build…".into();
        let job = self.runtime.spawn(fetch());
        cx.spawn(async move |this, cx| {
            let result = job.await.map_err(anyhow::Error::from).and_then(|r| r);
            let Some(install) = this
                .update(cx, |app, cx| {
                    app.updating = false;
                    cx.notify();
                    match result {
                        Ok(Some(staged)) if !app.busy && idle(&app.data) => {
                            app.busy = true;
                            app.updating = true;
                            app.update_status =
                                format!("Installing {} and restarting…", staged.version);
                            return Some(app.runtime.spawn(shutdown(staged)));
                        }
                        Ok(Some(_)) => {
                            app.update_status =
                                "Engram is busy. Retry when active work finishes.".into()
                        }
                        Ok(None) => {
                            app.update_status = "No newer published release is available.".into()
                        }
                        Err(e) => app.update_status = format!("Update stopped. {e}"),
                    }
                    None
                })
                .ok()
                .flatten()
            else {
                return;
            };
            let result = install.await.map_err(anyhow::Error::from).and_then(|r| r);
            if let Err(e) = result {
                let _ = this.update(cx, |app, cx| {
                    app.updating = false;
                    app.busy = false;
                    app.update_status = format!("Could not finish the update. {e}");
                    cx.notify();
                });
            } else {
                cx.update(|cx| cx.quit());
            }
        })
        .detach();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    fn release(v: &str) -> Value {
        json!({"tag_name":format!("v{v}"),"draft":false,"published_at":"2026-12-01","prerelease":true,
        "assets":[{"name":"fixture.zip","state":"uploaded","size":1024,"digest":format!("sha256:{}","a".repeat(64)),
        "browser_download_url":format!("https://github.com/{REPO}/releases/download/v{v}/fixture.zip")}]})
    }
    #[test]
    fn published_versions_are_compared_numerically_and_pinned_to_repo() -> Result<()> {
        let mut draft = release("3.0.0");
        draft["draft"] = json!(true);
        let current = Version::parse("1.2.0")?;
        let r = select(
            &json!([release("1.3.0"), release("1.10.0"), draft]),
            &current,
            "fixture.zip",
        )?
        .unwrap();
        assert_eq!(r.version.to_string(), "1.10.0");
        assert!(select(&json!([release("1.2.0")]), &current, "fixture.zip")?.is_none());
        let mut bad = release("2.0.0");
        bad["assets"][0]["browser_download_url"] = json!("https://example.org/bad");
        assert!(select(&json!([bad]), &current, "fixture.zip").is_err());
        let tmp = tempfile::tempdir()?;
        assert!(stage(tmp.path(), r, vec![1; 1024]).is_err());
        assert_eq!(fs::read_dir(tmp.path())?.count(), 0);
        Ok(())
    }
    #[test]
    fn partial_replacement_rolls_back_and_leaves_user_files_alone() -> Result<()> {
        let tmp = tempfile::tempdir()?;
        let base = tmp.path();
        let stage = base.join("stage");
        let next = stage.join("next");
        fs::create_dir_all(&next)?;
        for name in ["one", "two", "personal.db"] {
            fs::write(base.join(name), b"original")?;
        }
        fs::write(next.join("one"), b"new")?;
        let names = ["one".to_string(), "two".to_string()];
        assert!(replace(base, &stage, &names).is_err());
        assert_eq!(fs::read(base.join("one"))?, b"original");
        assert_eq!(fs::read(base.join("two"))?, b"original");
        fs::remove_dir(stage.join("previous"))?;
        fs::write(next.join("two"), b"new")?;
        replace(base, &stage, &names)?;
        assert_eq!(fs::read(base.join("one"))?, b"new");
        assert_eq!(fs::read(base.join("personal.db"))?, b"original");
        Ok(())
    }

    #[cfg(not(target_os = "macos"))]
    #[test]
    fn archive_verification_extracts_only_bundled_programs() -> Result<()> {
        let tmp = tempfile::tempdir()?;
        let dir = tmp.path().join("Engram");
        fs::create_dir(&dir)?;
        for name in members() {
            fs::write(
                dir.join(name),
                if cfg!(windows) { b"MZ00" } else { b"\x7fELF" },
            )?;
        }
        fs::write(dir.join("unrelated"), b"ignored")?;
        let archive = tmp.path().join(archive_name()?);
        assert!(
            Process::new("tar")
                .current_dir(tmp.path())
                .args([
                    if cfg!(windows) { "-acf" } else { "-czf" },
                    archive_name()?,
                    "Engram"
                ])
                .status()?
                .success()
        );
        let bytes = fs::read(archive)?;
        let release = Release {
            version: Version::parse("9.0.0")?,
            url: String::new(),
            sha: sha(&bytes),
            bytes: bytes.len() as u64,
        };
        let update = stage(tmp.path(), release, bytes)?;
        let next = update.dir.path().join("next");
        assert_eq!(update.hash, fingerprint(&next)?);
        assert!(!next.join("unrelated").exists());
        fs::write(next.join(exe("engram")), b"tampered")?;
        assert_ne!(update.hash, fingerprint(&next)?);
        Ok(())
    }
}

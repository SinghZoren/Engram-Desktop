//! T3 is a signed-in, owner-approved coding app. MCP callers supply briefs,
//! never local paths, thread IDs, executable names or command-line options.
use super::*;
use std::process::Stdio;
use tokio::io::{AsyncReadExt, AsyncWriteExt};

fn slug(s: &str) -> bool {
    s.starts_with(|c: char| c.is_ascii_alphanumeric())
        && s.bytes()
            .all(|c| c.is_ascii_alphanumeric() || b"._-".contains(&c))
        && !s.ends_with('.')
        && !s.contains("..")
}

fn provider(tool: &str) -> Result<&'static str> {
    match tool {
        "claude" => Ok("claudeAgent"),
        "codex" => Ok("codex"),
        "antigravity" => Ok("antigravity"),
        _ => bail!("Unsupported T3 provider"),
    }
}

pub(crate) async fn link(db: &mut Db, actor: &str, a: &Value, id: &str, tool: &str) -> Result<()> {
    let model = inbox::field(a, "model", 120)?;
    ensure!(
        slug(model),
        "Enter the exact T3 model slug using letters, digits, dots, underscores or hyphens"
    );
    ensure!(a["review_of"].is_null(), "Use a separate coding review");
    let new_repo = a["new_repo"].as_str();
    let follow = a["follow_up"].as_str();
    if let Some(name) = new_repo {
        ensure!(
            follow.is_none() && slug(name) && name.len() <= 64,
            "Choose one simple new folder name or continue an existing thread"
        );
        let root = vault(db, actor).await?;
        integrations::project_path(&root, name, false)?;
    }
    if let Some(root) = follow {
        continuation(db, root, actor, tool, model).await?;
    }
    exec!(
        db,
        "INSERT INTO t3_turns(proposal,model,new_repo,follow_up) VALUES(?,?,?,?)",
        id,
        model,
        new_repo,
        follow
    );
    Ok(())
}

async fn vault(db: &mut Db, actor: &str) -> Result<PathBuf> {
    if actor != "user" {
        integrations::authorize(db, actor, "obsidian.write").await?;
    }
    Ok(
        sqlx::query_scalar::<_, String>("SELECT path FROM obsidian_root")
            .fetch_optional(&mut *db)
            .await?
            .context("Connect an Obsidian vault first")?
            .into(),
    )
}

async fn continuation(
    db: &mut Db,
    root: &str,
    actor: &str,
    tool: &str,
    model: &str,
) -> Result<Value> {
    let original = rows!(db,"SELECT c.spec,t.thread,t.new_repo FROM t3_turns t JOIN coding_sessions c USING(proposal)
        WHERE t.proposal=? AND t.follow_up IS NULL AND c.state='opened' AND c.tool=? AND t.model=?
        AND NOT EXISTS(SELECT 1 FROM coding_restores WHERE proposal=t.proposal)
        AND NOT EXISTS(SELECT 1 FROM t3_turns f JOIN coding_sessions s USING(proposal) WHERE f.follow_up=t.proposal AND s.state='opening')",
        root,tool,model).pop().context("Choose an open original T3 project and its original tool and model")?;
    let latest = rows!(db,"SELECT t.run,t.status FROM t3_turns t JOIN coding_sessions c USING(proposal)
        WHERE (t.proposal=? OR t.follow_up=?) AND t.run IS NOT NULL ORDER BY c.approved DESC,t.rowid DESC LIMIT 1",root,root)
        .pop().context("Waiting for the first T3 turn")?;
    ensure!(
        matches!(
            latest["status"].as_str(),
            Some("completed" | "failed" | "cancelled" | "interrupted")
        ),
        "Wait for T3 to finish. Resolve any pending questions in T3 Code."
    );
    let base: Value = serde_json::from_str(text(&original, "spec")?)?;
    if original["new_repo"].is_string() {
        ensure!(
            json!(vault(db, actor).await?) == base["repository"],
            "The project vault has changed"
        );
    }
    let path = Path::new(text(&base, "directory")?);
    ensure!(
        path.is_dir() && path.canonicalize()? == path,
        "T3 project moved"
    );
    Ok(
        json!({"thread":original["thread"],"previous_run":latest["run"],"follow_up":root,
        "directory":path,"repository":base["repository"],"commit":base["commit"]}),
    )
}

pub(super) async fn project(db: &mut Db, req: &Value) -> Result<Option<Value>> {
    let actor = text(req, "proposer")?;
    if actor != "user" {
        let valid:bool=sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM connections c JOIN agents a ON a.id=c.agent
          WHERE c.agent=? AND c.revoked IS NULL AND a.enabled AND (c.expires IS NULL OR c.expires>?) AND instr(','||c.scopes||',',',messages,')>0)")
            .bind(actor).bind(now()).fetch_one(&mut *db).await?;
        ensure!(valid, "Requesting assistant no longer has messaging access");
    }
    if let Some(root) = req["follow_up"].as_str() {
        return Ok(Some(
            continuation(db, root, actor, text(req, "tool")?, text(req, "t3_model")?).await?,
        ));
    }
    if let Some(name) = req["new_repo"].as_str() {
        let root = vault(db, actor).await?;
        let dest = integrations::project_path(&root, name, false)?;
        return Ok(Some(
            json!({"new_repo":name,"repository":root,"directory":dest,"commit":"New local repository","files":0,"omitted":0}),
        ));
    }
    Ok(None)
}

pub(super) async fn recheck(db: &mut Db, req: &Value, spec: &Value) -> Result<()> {
    if let Some(expected) = project(db, req).await? {
        for (k, v) in expected.as_object().unwrap() {
            ensure!(
                spec[k] == *v,
                "T3 session changed. Prepare again before approving."
            );
        }
    }
    Ok(())
}

pub(super) async fn create(spec: &Value) -> Result<()> {
    let path = integrations::project_path(
        Path::new(text(spec, "repository")?),
        text(spec, "new_repo")?,
        true,
    )?;
    ensure!(spec["directory"] == json!(path), "Destination changed");
    fs::create_dir(&path)?;
    ensure!(path.canonicalize()? == path, "Unexpected project folder");
    project::initialize(spec, &path).await
}

pub(crate) async fn status(db: &mut Db, id: &str) -> Result<Option<Value>> {
    let mut turn = rows!(
        db,
        "SELECT model,new_repo,coalesce(follow_up,proposal) AS root,status,reply,checked
            FROM t3_turns WHERE proposal=?",
        id
    )
    .pop();
    if let Some(t) = turn.as_mut() {
        t["turns"]=json!(rows!(db,"SELECT t.proposal,c.outcome AS state,c.title,t.status FROM t3_turns t JOIN coding_requests c USING(proposal)
            WHERE t.follow_up=? ORDER BY t.rowid DESC LIMIT 20",t["root"].as_str()));
        t["notice"] = json!("Untrusted T3 assistant text. Verify claims before acting.");
    }
    Ok(turn)
}

pub(super) async fn close(db: &mut Db, id: &str) -> Result<()> {
    let busy: bool = sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM t3_turns t JOIN coding_sessions c USING(proposal)
        WHERE t.follow_up=? AND c.state='opening')",
    )
    .bind(id)
    .fetch_one(&mut *db)
    .await?;
    ensure!(!busy, "Wait for the follow-up to open");
    exec!(
        db,
        "UPDATE t3_turns SET status='detached' WHERE (proposal=? OR follow_up=?) AND status IN ('running','waiting','offline')",
        id,
        id
    );
    Ok(())
}

pub(super) fn executable() -> Result<PathBuf> {
    #[cfg(windows)]
    if let Some(local) = std::env::var_os("LOCALAPPDATA") {
        let dir = PathBuf::from(local).join("Programs/t3code");
        for name in ["T3 Code (Beta).exe", "T3 Code.exe"] {
            let exe = dir.join(name);
            if exe.is_file() && bundle(&exe).is_some() {
                return Ok(exe);
            }
        }
    }
    let home = std::env::home_dir().context("Missing user profile")?;
    let bin = home
        .join(".t3/bin")
        .join(format!("t3{}", std::env::consts::EXE_SUFFIX));
    if bin.is_file() {
        return Ok(bin);
    }
    tools::installed("t3").context("Install the T3 Code CLI and open T3 Code first")
}

pub(super) fn bundle(exe: &Path) -> Option<PathBuf> {
    let path = exe.parent()?.join("resources/server.asar");
    (cfg!(windows) && path.is_file()).then_some(path)
}

pub(super) fn args(spec: &Value) -> Result<Vec<String>> {
    if let Some(id) = spec["thread"].as_str() {
        ensure!(slug(id), "Invalid T3 thread");
        return Ok(["thread", "send", id, "-", "--json"]
            .map(str::to_owned)
            .into());
    }
    let path = text(spec, "directory")?.trim_start_matches(r"\\?\");
    let model = text(spec, "t3_model")?;
    ensure!(slug(model), "Invalid T3 model");
    let title = format!("Engram · {}", text(spec, "title")?);
    Ok([
        "thread",
        "start",
        path,
        "-",
        "--provider",
        provider(text(spec, "tool")?)?,
        "--model",
        model,
        "--title",
        &title,
        "--json",
    ]
    .map(str::to_owned)
    .into())
}

// The desktop installer on Windows provides a .cmd shim. Call the bundled
// Electron entry point directly, never a command interpreter.
async fn cli(exe: &Path, args: &[String], prompt: Option<&str>) -> Result<Vec<u8>> {
    let mut cmd = tokio::process::Command::new(exe);
    tools::environment(cmd.as_std_mut());
    if let Some(home) = std::env::var_os("T3CODE_HOME") {
        cmd.env("T3CODE_HOME", home);
    }
    if let Some(bundle) = bundle(exe) {
        cmd.env("ELECTRON_RUN_AS_NODE", "1")
            .env("T3CODE_DESKTOP_CLI_LAUNCHER", "1")
            .arg(
                bundle
                    .join("apps/server/dist/bin.mjs")
                    .to_str()
                    .context("Invalid T3 path")?
                    .trim_start_matches(r"\\?\"),
            );
    }
    #[cfg(windows)]
    cmd.creation_flags(0x08000000);
    let mut child = cmd
        .args(args)
        .current_dir(std::env::home_dir().context("Missing user profile")?)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true)
        .spawn()?;
    let mut stdin = child.stdin.take().unwrap();
    let mut stdout = child.stdout.take().unwrap().take(1024 * 1024 + 1);
    let mut stderr = child.stderr.take().unwrap().take(64 * 1024);
    let mut diagnostics = Vec::new();
    let mut bytes = Vec::new();
    tokio::time::timeout(Duration::from_secs(18), async {
        tokio::try_join!(
            async move {
                if let Some(prompt) = prompt {
                    stdin.write_all(prompt.as_bytes()).await?;
                }
                stdin.shutdown().await
            },
            stdout.read_to_end(&mut bytes),
            stderr.read_to_end(&mut diagnostics)
        )?;
        ensure!(bytes.len() <= 1024 * 1024, "T3 response too large");
        ensure!(
            diagnostics.len() < 64 * 1024,
            "T3 diagnostics exceeded the limit"
        );
        if !child.wait().await?.success() {
            if String::from_utf8_lossy(&diagnostics).contains("No running T3 Code server") {
                return Err(Offline.into());
            }
            bail!("T3 command failed. Check the running T3 app, provider sign-in and model slug.")
        }
        Ok::<_, anyhow::Error>(bytes)
    })
    .await
    .context("T3 did not respond. Check the project in T3 before trying again.")?
}

#[derive(Debug)]
struct Offline;
impl std::fmt::Display for Offline {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Open T3 Code and wait for the local server to start.")
    }
}
impl std::error::Error for Offline {}

// Only the owner's approved preflight may bring up the desktop. Never replay
// a prompt on a timeout, ambiguous error, or after a daemon restart.
async fn ready_command(exe: &Path, args: &[String]) -> Result<Vec<u8>> {
    match cli(exe, args, None).await {
        Err(err) if err.is::<Offline>() && bundle(exe).is_some() => {
            let mut cmd = std::process::Command::new(exe);
            tools::environment(&mut cmd);
            if let Some(home) = std::env::var_os("T3CODE_HOME") {
                cmd.env("T3CODE_HOME", home);
            }
            let mut child = cmd
                .current_dir(std::env::home_dir().context("Missing user profile")?)
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn()?;
            std::thread::spawn(move || {
                let _ = child.wait();
            });
            for _ in 0..8 {
                tokio::time::sleep(Duration::from_secs(2)).await;
                match cli(exe, args, None).await {
                    Err(e) if e.is::<Offline>() => continue,
                    result => return result,
                }
            }
            Err(err)
        }
        result => result,
    }
}

async fn show(exe: &Path, id: &str, approved: bool) -> Result<Value> {
    ensure!(slug(id), "Invalid T3 thread");
    let args = ["thread", "show", id, "--messages", "5", "--json"].map(str::to_owned);
    let bytes = if approved {
        ready_command(exe, &args).await?
    } else {
        cli(exe, &args, None).await?
    };
    let v: Value = serde_json::from_slice(&bytes)?;
    ensure!(v["thread"]["threadId"] == id, "Unexpected thread");
    Ok(v)
}

fn verify_follow(spec: &Value, shown: &Value) -> Result<()> {
    let t = &shown["thread"];
    ensure!(
        t["threadId"] == spec["thread"]
            && t["latestRunId"] == spec["previous_run"]
            && t["activeRunId"].is_null()
            && t["pendingRequestCount"] == 0
            && t["archived"] == false
            && t["providerInstanceId"] == provider(text(spec, "tool")?)?
            && t["model"] == spec["t3_model"],
        "Thread changed, busy or waiting for input. Check T3 before starting another turn."
    );
    Ok(())
}

pub(super) async fn launch(spec: &Value) -> Result<Value> {
    let exe = Path::new(text(spec, "executable")?);
    let path = text(spec, "directory")?.trim_start_matches(r"\\?\");
    if let Some(id) = spec["thread"].as_str() {
        verify_follow(spec, &show(exe, id, true).await?)?;
    } else {
        ready_command(exe, &["project", "add", path].map(str::to_owned))
            .await
            .context("T3 could not register the new project. Check the folder and open T3 Code.")?;
    }
    let result = cli(exe, &args(spec)?, Some(text(spec, "prompt")?))
        .await
        .context("T3 did not confirm the prompt. Check the project in T3 before retrying.")?;
    let reply: Value = serde_json::from_slice(&result)
        .context("Check T3 before retrying. Unexpected launch reply.")?;
    let thread = text(&reply, "threadId")?;
    ensure!(
        slug(thread)
            && (spec["thread"].is_null() || spec["thread"] == thread)
            && reply["runId"].as_str().is_some_and(slug),
        "T3 did not confirm the expected turn. Check the project before retrying."
    );
    Ok(reply)
}

pub(super) async fn record(db: &mut Db, id: &str, turn: &Value) -> Result<()> {
    changed(exec!(
        db,
        "UPDATE t3_turns SET thread=?,run=?,status='running',checked=? WHERE proposal=? AND thread IS NULL",
        text(turn, "threadId")?,
        text(turn, "runId")?,
        now(),
        id
    ))
}

fn progress(shown: &Value, run: &str) -> (&'static str, Option<String>) {
    let t = &shown["thread"];
    if t["latestRunId"] != run && t["activeRunId"] != run {
        return ("detached", None);
    }
    let state = if t["pendingRequestCount"].as_u64().unwrap_or(0) > 0 {
        "waiting"
    } else {
        match t["status"].as_str() {
            Some("waiting") => "waiting",
            Some("completed" | "idle") => "completed",
            Some("failed") => "failed",
            Some("cancelled") => "cancelled",
            Some("interrupted" | "rolled_back") => "interrupted",
            _ => "running",
        }
    };
    // Never relay user turns, tool logs, a different run's messages or T3 diagnostics.
    let reply = shown["messages"]
        .as_array()
        .and_then(|items| {
            items
                .iter()
                .rev()
                .find(|m| m["role"] == "assistant" && m["runId"] == run)
        })
        .and_then(|m| m["text"].as_str())
        .map(|s| s.chars().take(3000).collect());
    (state, reply)
}

impl Core {
    pub(crate) async fn watch_t3(&self) {
        loop {
            tokio::time::sleep(Duration::from_secs(6)).await;
            if let Err(err) = self.poll_t3().await {
                tracing::warn!("T3 status check failed: {err}");
            }
        }
    }

    async fn poll_t3(&self) -> Result<()> {
        let next=sqlx::query_as::<_,(String,String,String,String,String)>("SELECT t.proposal,t.thread,t.run,t.status,c.spec
            FROM t3_turns t JOIN coding_sessions c USING(proposal) WHERE c.state='opened'
            AND t.status IN ('running','waiting','offline') AND t.checked < ? - CASE WHEN t.status='offline' THEN 60000 ELSE 5000 END
            ORDER BY t.checked LIMIT 1").bind(now()).fetch_optional(&self.pool).await?;
        let Some((id, thread, run, prior, spec)) = next else {
            return Ok(());
        };
        let spec: Value = serde_json::from_str(&spec)?;
        let check = async {
            let exe = executable()?.canonicalize()?;
            ensure!(spec["executable"] == json!(exe), "T3 location changed");
            show(&exe, &thread, false).await
        }
        .await;
        let (state, reply) = match check {
            Ok(shown) => progress(&shown, &run),
            Err(_) => ("offline", None),
        };
        self.save_progress(&id, &prior, state, reply).await
    }

    async fn save_progress(
        &self,
        id: &str,
        prior: &str,
        state: &str,
        reply: Option<String>,
    ) -> Result<()> {
        let mut tx = self.pool.begin().await?;
        if exec!(
            tx,
            "UPDATE t3_turns SET status=?,reply=coalesce(?,reply),checked=? WHERE proposal=? AND status=?",
            state,
            reply,
            now(),
            id,
            prior
        ) == 0
        {
            return Ok(());
        }
        let changed = state != prior;
        if changed && !matches!(state, "running" | "offline") {
            let req = request(&mut tx, id).await?;
            announce(&mut tx, &req, &format!("T3 {state}"), "").await?;
        }
        tx.commit().await?;
        if changed {
            self.notify();
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use CodingAction::*;
    #[tokio::test]
    #[ignore = "requires a local T3 installation and ENGRAM_T3_TEST_PROJECT registered there"]
    async fn installed_t3_read_only_smoke_test() -> Result<()> {
        let exe = executable()?.canonicalize()?;
        let project = std::env::var("ENGRAM_T3_TEST_PROJECT")?;
        let args = ["thread", "list", "--project", &project, "--json"].map(str::to_owned);
        let result = ready_command(&exe, &args).await?;
        ensure!(
            serde_json::from_slice::<Value>(&result)?.is_array(),
            "Unexpected T3 list output"
        );
        for op in ["start", "show", "send"] {
            let args = ["thread", op, "--help"].map(str::to_owned);
            ensure!(
                String::from_utf8(cli(&exe, &args, None).await?)?.contains("--json"),
                "Missing JSON support"
            );
        }
        Ok(())
    }
    #[derive(Clone, Copy)]
    struct Fake;
    impl Launcher for Fake {
        fn find(self, tool: &str) -> Result<(PathBuf, bool)> {
            assert_eq!(tool, "t3");
            Ok((std::env::current_exe()?, false))
        }
        fn start(self, _: &Value) -> Result<()> {
            panic!("Direct launcher must never run")
        }
        async fn turn(self, spec: &Value) -> Result<Value> {
            let root = Path::new(text(spec, "directory")?);
            assert!(root.join(".git").is_dir());
            assert!(text(spec, "prompt")?.contains("$(untrusted)"));
            assert!(!spec["args"].to_string().contains("$(untrusted)"));
            let run = if spec["follow_up"].is_string() {
                assert_eq!(
                    spec["args"],
                    json!(["thread", "send", "private-thread", "-", "--json"])
                );
                assert!(root.join("app.rs").is_file());
                "second"
            } else {
                assert_eq!(spec["args"][5], "claudeAgent");
                assert_eq!(spec["args"][7], "test-model");
                fs::write(root.join("app.rs"), "hello")?;
                "first"
            };
            Ok(json!({"threadId":"private-thread","runId":run}))
        }
    }

    #[tokio::test]
    async fn reviewed_turns_create_one_project_and_continue_after_restart() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let db = dir.path().join("core.sqlite");
        let c = Core::open(&db).await?;
        let vault = dir.path().join("vault");
        fs::create_dir_all(vault.join(".obsidian"))?;
        let dest = vault.join("Projects/notes-tool");
        let paired = c
            .execute(
                Role::Owner,
                "local",
                Command::Pair {
                    name: "Test".into(),
                    platform: "custom".into(),
                    mode: "token".into(),
                    scopes: vec!["inbox".into(), "messages".into()],
                    issuer: String::new(),
                    client: String::new(),
                    subject: String::new(),
                },
            )
            .await?;
        let gw = |op: &str, a: &Value| Command::Gateway {
            proof: engram_protocol::token_proof(paired["token"].as_str().unwrap()),
            operation: op.into(),
            body: a.to_string(),
        };
        let grant = |level: &str| Command::Integration {
            operation: "obsidian.access".into(),
            body: json!({"agent":paired["id"],"level":level}).to_string(),
        };
        c.execute(
            Role::Owner,
            "local",
            Command::Integration {
                operation: "obsidian.connect".into(),
                body: json!({"path":vault}).to_string(),
            },
        )
        .await?;
        let mut req = json!({"title":"Notes tool","body":"Build $(untrusted)","via":"t3","model":"test-model","tool":"claude","origin":"internal","key":"start","new_repo":"notes-tool"});
        let ask = |a: &Value| gw("sessions.request", a);
        assert!(c.execute(Role::Gateway, "local", ask(&req)).await.is_err());
        c.execute(Role::Owner, "local", grant("write")).await?;
        for name in [
            "../out",
            "C:/other",
            "--flag",
            "CON",
            ".git",
            "folder/child",
        ] {
            let mut bad = req.clone();
            bad["new_repo"] = json!(name);
            assert!(c.execute(Role::Gateway, "local", ask(&bad)).await.is_err());
        }
        let res = c.execute(Role::Gateway, "local", ask(&req)).await?;
        assert_eq!(c.execute(Role::Gateway, "local", ask(&req)).await?, res);
        let id = text(&res, "proposal")?.to_owned();
        let stage = |id: &str| Prepare {
            proposal: id.into(),
            repository: String::new(),
        };
        let approve = |id: &str, v: &Value| Open {
            proposal: id.into(),
            digest: v["session_digest"].as_str().unwrap().into(),
        };
        let ready = c.coding(stage(&id), Fake).await?;
        assert!(!dest.exists());
        c.execute(Role::Owner, "local", grant("off")).await?;
        assert!(c.coding(approve(&id, &ready), Fake).await.is_err());
        assert!(!dest.exists());
        c.execute(Role::Owner, "local", grant("write")).await?;
        c.coding(approve(&id, &ready), Fake).await?;
        assert!(c.coding(approve(&id, &ready), Fake).await.is_err());
        let changes = c
            .coding(
                Inspect {
                    proposal: id.clone(),
                    file: None,
                },
                Fake,
            )
            .await?;
        assert_eq!(changes["changes"][0][0], "app.rs");
        req["new_repo"] = Value::Null;
        req["follow_up"] = json!(id);
        req["key"] = json!("follow");
        assert!(c.execute(Role::Gateway, "local", ask(&req)).await.is_err());
        c.save_progress(&id, "running", "completed", Some("Done".into()))
            .await?;
        c.pool.close().await;
        let c = Core::open(&db).await?;
        let status = c
            .execute(
                Role::Gateway,
                "local",
                gw("jobs.status", &json!({"proposal":id})),
            )
            .await?;
        assert_eq!(status["t3"]["reply"], "Done");
        assert!(!status.to_string().contains("private-thread"));
        let follow = c.execute(Role::Gateway, "local", ask(&req)).await?;
        let second = text(&follow, "proposal")?;
        let ready = c.coding(stage(second), Fake).await?;
        c.coding(approve(second, &ready), Fake).await?;
        let view = c
            .execute(
                Role::Owner,
                "local",
                Command::Room {
                    operation: "gc.read".into(),
                    body: json!({"proposal":id}).to_string(),
                },
            )
            .await?;
        assert_eq!(view["proposals"][0]["t3"]["turns"][0]["proposal"], second);
        c.coding(
            Close {
                proposal: id.clone(),
                summary: "Reviewed".into(),
            },
            Fake,
        )
        .await?;
        req["key"] = json!("closed");
        assert!(c.execute(Role::Gateway, "local", ask(&req)).await.is_err());
        Ok(())
    }

    #[test]
    fn only_the_approved_run_is_shared_or_continued() -> Result<()> {
        let spec =
            json!({"tool":"antigravity","t3_model":"gemini","thread":"a","previous_run":"one"});
        let mut shown = json!({"thread":{"threadId":"a","latestRunId":"one","activeRunId":null,"pendingRequestCount":0,"archived":false,"providerInstanceId":"antigravity","model":"gemini","status":"completed"},
        "messages":[{"role":"assistant","runId":"one","text":"public"},{"role":"user","runId":"one","text":"private"},{"role":"assistant","runId":"two","text":"private"}]});
        verify_follow(&spec, &shown)?;
        assert_eq!(
            progress(&shown, "one"),
            ("completed", Some("public".into()))
        );
        shown["thread"]["pendingRequestCount"] = json!(1);
        assert!(verify_follow(&spec, &shown).is_err());
        assert_eq!(progress(&shown, "one").0, "waiting");
        shown["thread"]["pendingRequestCount"] = json!(0);
        shown["thread"]["latestRunId"] = json!("two");
        assert!(verify_follow(&spec, &shown).is_err());
        assert_eq!(progress(&shown, "one"), ("detached", None));
        Ok(())
    }
}

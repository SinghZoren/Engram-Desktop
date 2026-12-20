use anyhow::{Context, Result, ensure};
use hmac::{Hmac, Mac};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::Sha256;
use std::{
    path::{Path, PathBuf},
    time::Duration,
};
use tokio::{
    io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt},
    time::timeout,
};
use uuid::Uuid;

pub const VERSION: u8 = 1;
pub const REQUEST_LIMIT: usize = 65536;
const RESPONSE_LIMIT: usize = 16 * 1024 * 1024;

#[derive(Serialize, Deserialize, Clone)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
pub enum Command {
    Integration {
        operation: String,
        body: String,
    },
    Coding {
        action: CodingAction,
    },
    Room {
        operation: String,
        body: String,
    },
    Runner {
        action: RunnerAction,
    },
    Status,
    Pair {
        name: String,
        platform: String,
        mode: String,
        scopes: Vec<String>,
        issuer: String,
        subject: String,
        client: String,
    },
    Pickup {
        id: String,
        enabled: bool,
    },
    Messaging {
        id: String,
        enabled: bool,
    },
    StopEvents {
        id: String,
    },
    WorkerInbox {
        id: String,
        mode: String,
    },
    InboxHook {
        id: String,
        url: String,
        secret: String,
    },
    Rotate {
        id: String,
        days: Option<u32>,
    },
    SaveNote {
        id: Option<String>,
        expected: Option<i64>,
        content: String,
        kind: String,
        audience: String,
    },
    ReviewNote {
        id: String,
        audience: String,
    },
    Answer {
        id: String,
        choice: Option<u32>,
    },
    Revoke {
        id: String,
    },
    ManualResult {
        id: String,
        summary: String,
        artifact: String,
        key: String,
    },
    LocalWorker {
        name: String,
        runtime: String,
        port: u16,
        model: String,
        secret: String,
    },
    Models {
        runtime: String,
        port: u16,
        secret: String,
    },
    Gateway {
        proof: String,
        operation: String,
        body: String,
    },
    GatewayLogin {
        issuer: Option<String>,
        secret: String,
    },
    BridgeConfig {
        action: String,
        public_url: String,
        port: u16,
    },
    EditRevision {
        id: String,
        content: String,
        expected: String,
    },

    Startup {
        enabled: Option<bool>,
    },
    Credential {
        provider: String,
        secret: String,
    },
    Backup {
        nonce: String,
    },
    SharedPage {
        after: String,
    },
    ImportNote {
        note: Value,
    },
    Snapshot,
    Watch {
        revision: String,
    },
    Demo,
    Agents,
    Register {
        name: String,
        provider: String,
        model: String,
        description: String,
    },
    SetAgent {
        id: String,
        enabled: bool,
    },
    Tasks,
    Get {
        id: String,
    },
    Create {
        title: String,
        description: String,
        agent: String,
        priority: i32,
        then: Option<String>,
        after: Option<String>,
        approval: bool,
        key: String,
    },
    Cancel {
        id: String,
    },
    Retry {
        id: String,
    },
    ReplyTo {
        message: i64,
        content: String,
    },
    Post {
        to: String,
        task: Option<String>,
        content: String,
    },
    Search {
        query: String,
        source: String,
    },
    Remember {
        content: String,
        kind: String,
        private: bool,
        propose: bool,
    },
    Edit {
        id: String,
        content: String,
    },
    Forget {
        id: String,
    },
    History {
        id: String,
    },
    Decide {
        id: String,
        allow: bool,
    },
    Automate {
        title: String,
        agent: String,
        trigger: String,
        minutes: i32,
    },
    Toggle {
        id: String,
        enabled: bool,
    },
    Run {
        id: String,
    },
    Context,
    Shutdown,
}

#[derive(Serialize, Deserialize, Clone)]
#[serde(tag = "action", rename_all = "snake_case", deny_unknown_fields)]
pub enum CodingAction {
    ReadReport {
        proposal: String,
    },
    Inspect {
        proposal: String,
        file: Option<String>,
    },
    Checkpoint {
        proposal: String,
        expected: String,
        label: String,
    },
    Restore {
        proposal: String,
        expected: String,
        point: String,
    },
    Verdict {
        proposal: String,
        verdict: String,
        summary: String,
    },
    Prepare {
        proposal: String,
        repository: String,
    },
    Open {
        proposal: String,
        digest: String,
    },
    Decline {
        proposal: String,
    },
    Close {
        proposal: String,
        summary: String,
    },
}

#[derive(Serialize, Deserialize, Clone)]
#[serde(tag = "action", rename_all = "snake_case", deny_unknown_fields)]
pub enum RunnerAction {
    PreparePlan {
        plan_hash: String,
    },
    Enable {
        executable: Option<String>,
        sha256: Option<String>,
    },
    Prepare {
        prompt: String,
    },
    Approve {
        task: String,
        base_sha: String,
        spec_hash: String,
    },
    Status {
        task: Option<String>,
    },
    Receipt {
        task: String,
    },
    StopAll,
}
#[derive(Serialize, Deserialize)]
pub struct Request {
    pub version: u8,
    pub workspace: String,
    pub command: Command,
}
#[derive(Serialize, Deserialize)]
pub struct Reply {
    pub value: Value,
    pub error: Option<String>,
}

#[derive(Serialize, Deserialize, Clone)]
pub struct Session {
    pub endpoint: String,
    pub secret: String,
}

impl Session {
    pub fn new(endpoint: String) -> Self {
        Self {
            endpoint,
            secret: format!("{}{}", Uuid::new_v4().simple(), Uuid::new_v4().simple()),
        }
    }
    pub fn read(dir: &Path, role: Role) -> Result<Self> {
        let data = std::fs::read(dir.join(role.file()))
            .context("Core unavailable. Start engram-daemon first.")?;
        Ok(serde_json::from_slice(&data)?)
    }
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Role {
    Owner,
    Bridge,
    Gateway,
}
impl Role {
    pub fn file(self) -> &'static str {
        match self {
            Self::Owner => "session.json",
            Self::Bridge => "bridge.json",
            Self::Gateway => "gateway.json",
        }
    }
}
pub fn data_dir() -> Result<PathBuf> {
    if let Some(path) = std::env::var_os("ENGRAM_HOME") {
        let dir = PathBuf::from(path);
        ensure!(dir.is_absolute(), "ENGRAM_HOME must be absolute");
        return Ok(dir);
    }
    Ok(directories::ProjectDirs::from("org", "Engram", "Engram")
        .context("No user profile")?
        .data_local_dir()
        .to_owned())
}
/// IPC and desktop preferences stay in the user profile even when the vault moves.
pub fn vault_dir(profile: &Path) -> Result<PathBuf> {
    let bytes = match std::fs::read(profile.join("vault.json")) {
        Ok(bytes) => bytes,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(profile.to_owned()),
        Err(e) => return Err(e.into()),
    };
    let (path, identity): (PathBuf, String) =
        serde_json::from_slice(&bytes).context("Cannot read the saved vault location")?;
    ensure!(path.is_absolute(), "The saved vault path must be absolute");
    ensure!(
        std::fs::read_to_string(path.join(".engram"))
            .ok()
            .as_deref()
            == Some(identity.as_str())
            && path
                .join("engram.sqlite")
                .metadata()
                .is_ok_and(|m| m.is_file() && m.len() > 0),
        "Reconnect the drive containing your vault at {} and try again.",
        path.display()
    );
    Ok(path)
}
pub fn daemon_path() -> Result<PathBuf> {
    Ok(std::env::current_exe()?
        .with_file_name(format!("engram-daemon{}", std::env::consts::EXE_SUFFIX)))
}
#[cfg(windows)]
pub fn address(_dir: &Path, id: &str) -> PathBuf {
    PathBuf::from(format!(r"\\.\pipe\engram-{id}"))
}
#[cfg(unix)]
pub fn address(dir: &Path, id: &str) -> PathBuf {
    dir.join(format!("core-{}.sock", &id[..10]))
}

fn signature(key: &str, label: &[u8], nonce: &[u8], data: &[u8]) -> Hmac<Sha256> {
    let mut mac =
        Hmac::<Sha256>::new_from_slice(key.as_bytes()).expect("HMAC accepts any key length");
    mac.update(label);
    mac.update(nonce);
    mac.update(data);
    mac
}
async fn receive(io: &mut (impl AsyncRead + Unpin), limit: usize) -> Result<Vec<u8>> {
    let size = io.read_u32().await? as usize;
    ensure!(size <= limit, "Frame exceeds size limit");
    let mut bytes = vec![0; size];
    io.read_exact(&mut bytes).await?;
    Ok(bytes)
}
async fn send(io: &mut (impl AsyncWrite + Unpin), bytes: &[u8]) -> Result<()> {
    io.write_u32(bytes.len() as u32).await?;
    io.write_all(bytes).await?;
    io.flush().await?;
    Ok(())
}
// Both sides prove possession before the daemon processes a command. Each frame
// is bound to both fresh nonces and its direction to prevent replay/reflection.
pub async fn serve<S: AsyncRead + AsyncWrite + Unpin>(
    io: &mut S,
    owner: &Session,
    bridge: Option<&Session>,
    gateway: &Session,
) -> Result<(Role, Request, [u8; 32])> {
    let role = match io.read_u8().await? {
        0 => Role::Owner,
        1 => Role::Bridge,
        2 => Role::Gateway,
        _ => anyhow::bail!("unknown identity"),
    };
    let session = if role == Role::Owner {
        owner
    } else if role == Role::Gateway {
        gateway
    } else {
        bridge.context("MCP disabled")?
    };
    let mut nonce = [0u8; 32];
    io.read_exact(&mut nonce[..16]).await?;
    nonce[16..].copy_from_slice(Uuid::new_v4().as_bytes());
    io.write_all(&nonce[16..]).await?;
    io.write_all(
        &signature(&session.secret, b"server", &nonce, &[])
            .finalize()
            .into_bytes(),
    )
    .await?;
    let mut proof = [0; 32];
    io.read_exact(&mut proof).await?;
    let body = receive(io, REQUEST_LIMIT).await?;
    signature(&session.secret, b"request", &nonce, &body).verify_slice(&proof)?;
    let req: Request = serde_json::from_slice(&body)?;
    ensure!(req.version == VERSION, "Protocol version mismatch");
    Ok((role, req, nonce))
}
pub async fn respond(
    io: &mut (impl AsyncWrite + Unpin),
    session: &Session,
    nonce: &[u8],
    reply: Reply,
) -> Result<()> {
    let bytes = serde_json::to_vec(&reply)?;
    ensure!(bytes.len() <= RESPONSE_LIMIT, "Response too large");
    io.write_all(
        &signature(&session.secret, b"reply", nonce, &bytes)
            .finalize()
            .into_bytes(),
    )
    .await?;
    send(io, &bytes).await
}
pub async fn call(dir: &Path, role: Role, workspace: &str, command: Command) -> Result<Value> {
    let limit = if matches!(command, Command::Coding { .. }) {
        300
    } else if matches!(command, Command::Watch { .. } | Command::Backup { .. }) {
        40
    } else {
        12
    };
    timeout(Duration::from_secs(limit), async {
        let session = Session::read(dir, role)?;
        Uuid::parse_str(&session.endpoint)?;
        let path = address(dir, &session.endpoint);
        #[cfg(unix)]
        let mut io = tokio::net::UnixStream::connect(path).await?;
        #[cfg(windows)]
        let mut io = loop {
            match tokio::net::windows::named_pipe::ClientOptions::new().open(&path) {
                Ok(client) => break client,
                Err(e) if e.raw_os_error() == Some(231) => {
                    tokio::time::sleep(Duration::from_millis(10)).await
                }
                Err(e) => return Err(e.into()),
            }
        };
        let mut nonce = [0; 32];
        nonce[..16].copy_from_slice(Uuid::new_v4().as_bytes());
        io.write_u8(match role {
            Role::Owner => 0,
            Role::Bridge => 1,
            Role::Gateway => 2,
        })
        .await?;
        io.write_all(&nonce[..16]).await?;
        io.read_exact(&mut nonce[16..]).await?;
        let mut proof = [0; 32];
        io.read_exact(&mut proof).await?;
        signature(&session.secret, b"server", &nonce, &[]).verify_slice(&proof)?;
        let bytes = serde_json::to_vec(&Request {
            version: VERSION,
            workspace: workspace.to_owned(),
            command,
        })?;
        ensure!(bytes.len() <= REQUEST_LIMIT, "Request too large");
        io.write_all(
            &signature(&session.secret, b"request", &nonce, &bytes)
                .finalize()
                .into_bytes(),
        )
        .await?;
        send(&mut io, &bytes).await?;
        io.read_exact(&mut proof).await?;
        let body = receive(&mut io, RESPONSE_LIMIT).await?;
        signature(&session.secret, b"reply", &nonce, &body).verify_slice(&proof)?;
        let reply: Reply = serde_json::from_slice(&body)?;
        if let Some(error) = reply.error {
            anyhow::bail!(error)
        }
        Ok(reply.value)
    })
    .await
    .context("Core request timed out")?
}
#[cfg(windows)]
fn start_core() -> Result<()> {
    use std::{mem::size_of, os::windows::ffi::OsStrExt, ptr};
    use windows_sys::Win32::{
        Foundation::CloseHandle,
        System::Threading::{CREATE_NO_WINDOW, CreateProcessW, PROCESS_INFORMATION, STARTUPINFOW},
    };
    // std::process inherits extra pipe handles from PowerShell even with null
    // stdio. The shell then waits for the background daemon to exit at EOF.
    let path: Vec<u16> = daemon_path()?
        .as_os_str()
        .encode_wide()
        .chain([0])
        .collect();
    let startup = STARTUPINFOW {
        cb: size_of::<STARTUPINFOW>() as u32,
        ..Default::default()
    };
    let mut child = PROCESS_INFORMATION::default();
    // SAFETY: The absolute executable path is NUL-terminated. Both structures
    // live across the call, and only handles returned on success are closed.
    unsafe {
        if CreateProcessW(
            path.as_ptr(),
            ptr::null_mut(),
            ptr::null(),
            ptr::null(),
            0,
            CREATE_NO_WINDOW,
            ptr::null(),
            ptr::null(),
            &startup,
            &mut child,
        ) == 0
        {
            return Err(std::io::Error::last_os_error().into());
        }
        CloseHandle(child.hThread);
        CloseHandle(child.hProcess);
    }
    Ok(())
}

#[cfg(not(windows))]
fn start_core() -> Result<()> {
    use std::process::{Command as Process, Stdio};
    let mut child = Process::new(daemon_path()?)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()?;
    std::thread::spawn(move || {
        let _ = child.wait();
    });
    Ok(())
}

/// The interactive CLI and desktop share the same local startup path.
pub async fn ensure_core(dir: &Path) -> Result<()> {
    if call(dir, Role::Owner, "local", Command::Status)
        .await
        .is_ok()
    {
        return Ok(());
    }
    vault_dir(dir)?;
    start_core()?;
    for _ in 0..80 {
        tokio::time::sleep(Duration::from_millis(100)).await;
        if call(dir, Role::Owner, "local", Command::Status)
            .await
            .is_ok()
        {
            return Ok(());
        }
    }
    anyhow::bail!("Core could not start. Keep engram-daemon beside the other Engram executables.")
}

pub fn digest(value: &str) -> String {
    use sha2::Digest;
    format!("{:x}", Sha256::digest(value.as_bytes()))
}
pub fn token_proof(token: &str) -> String {
    digest(&format!("engram:v1:{token}"))
}
pub fn oauth_proof(issuer: &str, subject: &str, client: &str) -> String {
    digest(&serde_json::json!(["oauth", issuer, subject, client]).to_string())
}

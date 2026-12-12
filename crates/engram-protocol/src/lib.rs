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
use ts_rs::TS;
use uuid::Uuid;

pub const VERSION: u8 = 1;
pub const REQUEST_LIMIT: usize = 65536;
const RESPONSE_LIMIT: usize = 16 * 1024 * 1024;

#[derive(Serialize, Deserialize, Clone, TS)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
pub enum Command {
    Status,
    Startup {
        enabled: Option<bool>,
    },
    Credential {
        provider: String,
        secret: String,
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
}
impl Role {
    pub fn file(self) -> &'static str {
        match self {
            Self::Owner => "session.json",
            Self::Bridge => "bridge.json",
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
) -> Result<(Role, Request, [u8; 32])> {
    let role = match io.read_u8().await? {
        0 => Role::Owner,
        1 => Role::Bridge,
        _ => anyhow::bail!("unknown identity"),
    };
    let session = if role == Role::Owner {
        owner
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
    let limit = if matches!(command, Command::Watch { .. }) {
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
        io.write_u8(if role == Role::Owner { 0 } else { 1 }).await?;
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
pub fn contract() -> String {
    format!(
        "// Generated with cargo run -p engram-protocol --example contracts\nexport {}\n",
        Command::decl()
    )
}
#[test]
fn frontend_contract_is_current() {
    assert_eq!(
        include_str!("../../../apps/desktop/src/commands.ts").replace("\r\n", "\n"),
        contract()
    );
}

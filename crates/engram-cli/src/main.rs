use anyhow::{Result, ensure};
use clap::{Parser, Subcommand};
use engram_protocol::{self as ipc, Command, Role};
#[derive(Parser)]
#[command(version, about = "Local control of ENGRAM Core")]
struct Args {
    #[arg(long, global = true, default_value = "local")]
    workspace: String,
    #[command(subcommand)]
    command: Action,
}
#[derive(Subcommand)]
enum Action {
    Status,
    Demo,
    #[command(subcommand)]
    Daemon(Daemon),
    #[command(subcommand)]
    Agents(Agents),
    #[command(subcommand)]
    Tasks(Tasks),
    #[command(subcommand)]
    Memory(Memory),
    #[command(subcommand)]
    Personal(Personal),
    Approvals,
    Decide {
        id: String,
        #[arg(long)]
        approve: bool,
    },
}
#[derive(Subcommand)]
enum Personal {
    Gateway {
        action: String,
        #[arg(long, default_value = "")]
        public_url: String,
        #[arg(long, default_value_t = 42731)]
        port: u16,
    },
    /// Create a scoped identity and show its access token once on stdout.
    Pair {
        name: String,
        #[arg(long, default_value = "custom")]
        platform: String,
        #[arg(long, default_value = "token")]
        mode: String,
        #[arg(long, value_delimiter = ',', default_value = "inbox,work")]
        scopes: Vec<String>,
        #[arg(long, default_value = "")]
        issuer: String,
        #[arg(long, default_value = "")]
        subject: String,
        #[arg(long, default_value = "")]
        client: String,
    },
    Revoke {
        id: String,
    },
    /// Leave a note in one assistant's inbox.
    Send {
        to: String,
        content: String,
    },
    Inbox,
}
#[derive(Subcommand)]
enum Daemon {
    Start {
        #[arg(long)]
        mcp: bool,
    },
    Status,
    Stop,
}
#[derive(Subcommand)]
enum Agents {
    List,
    Add {
        name: String,
        #[arg(long, default_value = "mock")]
        provider: String,
        #[arg(long, default_value = "")]
        model: String,
    },
    Enable {
        id: String,
    },
    Disable {
        id: String,
    },
}
#[derive(Subcommand)]
enum Tasks {
    List,
    Get {
        id: String,
    },
    Cancel {
        id: String,
    },
    Retry {
        id: String,
    },
    Create {
        title: String,
        #[arg(long)]
        agent: String,
        #[arg(long)]
        then: Option<String>,
        #[arg(long)]
        after: Option<String>,
        #[arg(long, default_value_t = 2)]
        priority: i32,
        #[arg(long)]
        approval: bool,
        #[arg(long)]
        key: Option<String>,
        #[arg(long, default_value = "")]
        description: String,
    },
}
#[derive(Subcommand)]
enum Memory {
    Search {
        #[arg(default_value = "")]
        query: String,
        #[arg(long, default_value = "")]
        source: String,
    },
    Add {
        content: String,
        #[arg(long)]
        private: bool,
    },
}
#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<()> {
    let args = Args::parse();
    let dir = ipc::data_dir()?;
    let mut ws = args.workspace;
    let cmd = match args.command {
        Action::Status | Action::Daemon(Daemon::Status) => Command::Status,
        Action::Daemon(Daemon::Stop) => Command::Shutdown,
        Action::Daemon(Daemon::Start { mcp }) => {
            let mut p = std::process::Command::new(ipc::daemon_path()?);
            if mcp {
                p.arg("--mcp");
            }
            ensure!(p.status()?.success(), "Core failed to start");
            return Ok(());
        }
        Action::Personal(action) => match action {
            Personal::Send { to, content } => Command::Post {
                to,
                content,
                task: None,
            },
            Personal::Pair {
                name,
                platform,
                mode,
                scopes,
                issuer,
                subject,
                client,
            } => Command::Pair {
                name,
                platform,
                mode,
                scopes,
                issuer,
                subject,
                client,
            },
            Personal::Revoke { id } => Command::Revoke { id },
            Personal::Gateway {
                action,
                port,
                public_url,
            } => Command::BridgeConfig {
                action,
                port,
                public_url,
            },
            Personal::Inbox => {
                let s = ipc::call(&dir, Role::Owner, &ws, Command::Snapshot).await?;
                println!(
                    "{}",
                    serde_json::to_string_pretty(
                        &serde_json::json!({"connections":s["connections"],"messages":s["messages"]})
                    )?
                );
                return Ok(());
            }
        },
        Action::Demo => {
            ws = "demo".into();
            Command::Demo
        }
        Action::Agents(a) => match a {
            Agents::List => Command::Agents,
            Agents::Add {
                name,
                provider,
                model,
            } => Command::Register {
                name,
                provider,
                model,
                description: String::new(),
            },
            Agents::Enable { id } => Command::SetAgent { id, enabled: true },
            Agents::Disable { id } => Command::SetAgent { id, enabled: false },
        },
        Action::Tasks(t) => match t {
            Tasks::List => Command::Tasks,
            Tasks::Get { id } => Command::Get { id },
            Tasks::Cancel { id } => Command::Cancel { id },
            Tasks::Retry { id } => Command::Retry { id },
            Tasks::Create {
                title,
                description,
                agent,
                priority,
                then,
                after,
                approval,
                key,
            } => Command::Create {
                title,
                description,
                agent,
                priority,
                then,
                after,
                approval,
                key: key.unwrap_or_else(|| uuid::Uuid::new_v4().to_string()),
            },
        },
        Action::Memory(m) => match m {
            Memory::Search { query, source } => Command::Search { query, source },
            Memory::Add { content, private } => Command::Remember {
                content,
                private,
                kind: "fact".into(),
                propose: false,
            },
        },
        Action::Approvals => {
            println!(
                "{}",
                serde_json::to_string_pretty(
                    &ipc::call(&dir, Role::Owner, &ws, Command::Snapshot).await?["approvals"]
                )?
            );
            return Ok(());
        }
        Action::Decide { id, approve } => Command::Decide { id, allow: approve },
    };
    println!(
        "{}",
        serde_json::to_string_pretty(&ipc::call(&dir, Role::Owner, &ws, cmd).await?)?
    );
    Ok(())
}

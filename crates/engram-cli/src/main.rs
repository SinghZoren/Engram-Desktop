mod runner;
mod shell;
mod transfer;

use anyhow::{Result, ensure};
use clap::{Parser, Subcommand};
use engram_protocol::{self as ipc, Command, Role};
#[derive(Parser)]
#[command(
    name = "engram",
    bin_name = "engram",
    version,
    about = "Search your vault and work with connected assistants",
    after_help = "Run engram to open the interactive shell. Use /help inside it.\n\nExamples\n  engram\n  engram memory search captions\n  engram personal inbox\n  engram --workspace demo shell"
)]
struct Args {
    /// Select your personal vault or the separate demo workspace.
    #[arg(long, global = true, default_value = "local",value_parser=["local","demo"])]
    workspace: String,
    #[command(subcommand)]
    command: Option<Action>,
}
#[derive(Subcommand)]
enum Action {
    /// Manage local T3 Code and Obsidian connections. Use status to see connected IDs.
    Integrations {
        #[arg(default_value="status",value_parser=["status","t3.connect","t3.disconnect","obsidian.connect","obsidian.disconnect","obsidian.access","obsidian.list"])]
        operation: String,
        #[arg(long)]
        path: Option<String>,
        #[arg(long)]
        agent: Option<String>,
        #[arg(long,value_parser=["off","read","write"])]
        level: Option<String>,
    },
    /// Owner-only disposable jobs. Disabled until explicitly enabled.
    #[command(subcommand)]
    Runner(runner::Action),
    /// Open an interactive prompt with history and tab completion.
    Shell,
    /// Show the running Core version and uptime.
    Status,
    /// Initialize the offline sample workspace.
    Demo,
    /// Start, inspect or stop the local service.
    #[command(subcommand)]
    Daemon(Daemon),
    /// List and manage workers.
    #[command(subcommand)]
    Agents(Agents),
    /// Assign work and inspect results.
    #[command(subcommand)]
    Tasks(Tasks),
    /// Search or save notes in the vault.
    #[command(subcommand)]
    Memory(Memory),
    /// Pair assistants, manage MCP and send messages.
    #[command(subcommand)]
    Personal(Personal),
    /// Back up the local database or sync shared notes via an encrypted file.
    #[command(subcommand)]
    Vault(transfer::Action),
    /// List pending and resolved reviews.
    Approvals,
    /// Answer a question by ID with a 1-based option number, or omit it to decline.
    Answer { id: String, option: Option<u32> },
    /// Approve or reject a request by ID.
    Decide {
        id: String,
        #[arg(long)]
        approve: bool,
        /// For new notes only, use shared, private or one agent ID.
        #[arg(long, requires = "approve")]
        audience: Option<String>,
    },
}
#[derive(Subcommand)]
enum Personal {
    /// Save a local port and public origin, or control the MCP gateway.
    Gateway {
        #[arg(value_parser = ["start", "resume", "stop", "status", "detect", "save", "diagnose"])]
        action: String,
        #[arg(long, default_value = "")]
        public_url: String,
        #[arg(long, default_value_t = 42731)]
        port: u16,
    },
    /// Create a fresh inbox. In token mode, save the key from stdout now.
    Pair {
        name: String,
        #[arg(long, default_value = "custom", value_parser = ["dots", "duet", "grok", "muse", "custom"])]
        platform: String,
        /// Use token for a key, oauth for an external identity or manual for copy and paste.
        #[arg(long, default_value = "token", value_parser = ["token", "oauth", "manual"])]
        mode: String,
        #[arg(long, value_delimiter = ',', default_value = "inbox,work")]
        scopes: Vec<String>,
        /// OAuth provider URL (iss).
        #[arg(long, default_value = "")]
        issuer: String,
        /// OAuth user identifier (sub).
        #[arg(long, default_value = "")]
        subject: String,
        /// OAuth client_id belonging to the assistant.
        #[arg(long, default_value = "")]
        client: String,
    },
    /// Replace a bearer key in place. Only the new key works after rotation.
    Rotate {
        id: String,
        #[arg(long)]
        days: Option<u32>,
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
    let cmd = match args.command.unwrap_or(Action::Shell) {
        Action::Integrations {
            operation,
            path,
            agent,
            level,
        } => Command::Integration {
            operation,
            body: serde_json::json!({"path":path,"agent":agent,"level":level}).to_string(),
        },
        Action::Runner(action) => {
            ensure!(ws == "local", "Runner requires the personal workspace");
            return runner::run(&dir, action).await;
        }
        Action::Vault(action) => {
            ensure!(ws == "local", "Select the personal workspace");
            return transfer::run(&dir, action).await;
        }
        Action::Shell => return shell::run(&dir, &ws).await,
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
            Personal::Rotate { id, days } => Command::Rotate { id, days },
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
        Action::Answer { id, option } => Command::Answer {
            id,
            choice: option
                .map(|n| {
                    n.checked_sub(1)
                        .ok_or_else(|| anyhow::anyhow!("Options start at 1"))
                })
                .transpose()?,
        },
        Action::Decide {
            id,
            approve,
            audience,
        } => {
            if let Some(audience) = audience {
                Command::ReviewNote { id, audience }
            } else {
                Command::Decide { id, allow: approve }
            }
        }
    };
    println!(
        "{}",
        serde_json::to_string_pretty(&ipc::call(&dir, Role::Owner, &ws, cmd).await?)?
    );
    Ok(())
}

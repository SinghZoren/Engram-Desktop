//! Local terminal client. Command history lives only for this process.
use super::*;
use anyhow::{Context as _, bail};
use rustyline::{
    Context, Editor, Helper, completion::Completer, error::ReadlineError, highlight::Highlighter,
    hint::Hinter, history::DefaultHistory, validate::Validator,
};
use serde_json::Value;
use std::{
    borrow::Cow,
    io::{self, IsTerminal},
    path::Path,
};

const COMMANDS: &[(&str, &str)] = &[
    (
        "/search",
        "Search shared and private notes. Plain text also searches.",
    ),
    ("/save", "Save a shared note"),
    ("/private", "Save a note only you can read"),
    ("/connect", "Pair an MCP assistant with a new bearer key"),
    (
        "/agents",
        "List assistants and workers. Type @name to select one.",
    ),
    (
        "/vault",
        "Clear the selection and return to the vault prompt",
    ),
    ("/send", "Leave a note for the selected assistant"),
    ("/inbox", "Read recent messages and handoffs"),
    (
        "/ask",
        "Request a reply from the selected worker or task-enabled assistant",
    ),
    ("/tasks", "Show recent tasks and replies"),
    ("/review", "Show pending approvals"),
    ("/approve", "Review and approve a request by its short ID"),
    ("/reject", "Review and decline a request by its short ID"),
    ("/status", "Show workspace and vault location"),
    ("/help", "Show this guide"),
    ("/exit", "Leave the shell and keep Core running"),
];

// Never interpret terminal escape sequences from notes, agent names or model output.
fn clean(text: &str) -> String {
    text.chars()
        .map(|c| {
            if c.is_control() || matches!(c,'\u{202a}'..='\u{202e}'|'\u{2066}'..='\u{2069}') {
                ' '
            } else {
                c
            }
        })
        .collect()
}

fn field<'a>(row: &'a Value, key: &str) -> &'a str {
    row[key].as_str().unwrap_or_default()
}
fn rows(v: &Value) -> &[Value] {
    v.as_array().map(Vec::as_slice).unwrap_or_default()
}
fn short(row: &Value) -> &str {
    let id = field(row, "id");
    id.get(..8).unwrap_or(id)
}

#[derive(Default)]
struct Guide {
    color: bool,
    names: Vec<String>,
}
impl Guide {
    fn paint(&self, code: &str, s: &str) -> String {
        if self.color {
            format!("\x1b[{code}m{s}\x1b[0m")
        } else {
            s.into()
        }
    }
    fn accent(&self, s: &str) -> String {
        self.paint("1;38;5;215", s)
    }
    fn suggestions(&self, line: &str) -> Vec<String> {
        let key = line.to_lowercase();
        if key.starts_with('@') {
            self.names
                .iter()
                .filter(|s| s.to_lowercase().starts_with(&key))
                .cloned()
                .collect()
        } else if key.starts_with('/') {
            COMMANDS
                .iter()
                .filter(|(s, _)| s.starts_with(&key))
                .map(|(s, _)| format!("{s} "))
                .collect()
        } else {
            vec![]
        }
    }
}
impl Completer for Guide {
    type Candidate = String;
    fn complete(
        &self,
        line: &str,
        pos: usize,
        _: &Context<'_>,
    ) -> rustyline::Result<(usize, Vec<String>)> {
        Ok((0, self.suggestions(&line[..pos])))
    }
}
impl Hinter for Guide {
    type Hint = String;
    fn hint(&self, line: &str, pos: usize, _: &Context<'_>) -> Option<String> {
        if pos != line.len() {
            return None;
        }
        let choices = self.suggestions(line);
        if choices.len() != 1 {
            return None;
        }
        choices[0]
            .strip_prefix(line)
            .filter(|tail| !tail.is_empty())
            .map(str::to_owned)
    }
}
impl Validator for Guide {}
impl Highlighter for Guide {
    fn highlight_hint<'h>(&self, hint: &'h str) -> Cow<'h, str> {
        self.paint("2", hint).into()
    }
    fn highlight_prompt<'b, 's: 'b, 'p: 'b>(&'s self, prompt: &'p str, _: bool) -> Cow<'b, str> {
        self.accent(prompt).into()
    }
}
impl Helper for Guide {}

struct Shell<'a> {
    dir: &'a Path,
    ws: &'a str,
    selected: Option<(String, String)>,
    editor: Editor<Guide, DefaultHistory>,
}
impl Shell<'_> {
    async fn call(&self, cmd: Command) -> Result<Value> {
        ipc::call(self.dir, Role::Owner, self.ws, cmd).await
    }
    fn accent(&self, text: &str) -> String {
        self.editor.helper().unwrap().accent(text)
    }
    fn item(&self, label: &str, detail: &str) {
        println!("  {}  {}", self.accent(&clean(label)), clean(detail));
    }
    async fn agents(&mut self) -> Result<Value> {
        let values = self.call(Command::Agents).await?;
        self.editor.helper_mut().unwrap().names = rows(&values)
            .iter()
            .filter(|a| a["enabled"] == 1)
            .map(|a| format!("@{}", clean(field(a, "name"))))
            .collect();
        Ok(values)
    }
    async fn welcome(&mut self) -> Result<()> {
        let agents = self.agents().await?;
        let count = rows(&agents).iter().filter(|a| a["enabled"] == 1).count();
        let profiles = if count == 1 { "profile" } else { "profiles" };
        let space = if self.ws == "demo" {
            "Demo"
        } else {
            "Personal"
        };
        println!(
            "\n  {}   {}  v{}",
            self.accent(" ▄██▄ "),
            self.accent("Engram"),
            env!("CARGO_PKG_VERSION")
        );
        println!(
            "  {}   {space}  ·  Core online  ·  {count} enabled {profiles}",
            self.editor.helper().unwrap().paint("38;5;209", "▀▄██▄▀")
        );
        println!(
            "  {}   Type to search your vault. Press Tab to complete.\n",
            self.editor.helper().unwrap().paint("38;5;203", "▀▀  ▀▀")
        );
        if count == 0 && self.ws == "local" {
            self.item("/connect", "Pair your first assistant")
        } else {
            self.item("/agents ", "Choose an assistant with @name")
        }
        self.item("/save   ", "Add a shared note");
        self.item("/private", "Keep a note to yourself");
        self.item("/help   ", "All commands · /exit to leave");
        Ok(())
    }
    async fn select(&mut self, query: &str) -> Result<()> {
        let agents = self.agents().await?;
        let query = query.trim().to_lowercase();
        ensure!(!query.is_empty(), "Use @name or @ID from /agents");
        let mut matches = rows(&agents).iter().filter(|a| {
            a["enabled"] == 1
                && (field(a, "name").to_lowercase() == query
                    || short(a) == query
                    || field(a, "id") == query)
        });
        let agent = matches.next().context("No enabled match. Check /agents")?;
        ensure!(
            matches.next().is_none(),
            "Several profiles match. Select one with @ID."
        );
        let name = clean(field(agent, "name"));
        let hint = match field(agent, "capabilities") {
            "inbox" => "Use /send to leave a note.",
            "pickup" => "Use /send for a note or /ask for a task.",
            _ => "Use /ask to request a task.",
        };
        self.item(&name, hint);
        self.selected = Some((field(agent, "id").into(), name));
        Ok(())
    }
    fn confirm(&mut self, prompt: &str) -> Result<bool> {
        ensure!(
            io::stdin().is_terminal() && io::stdout().is_terminal(),
            "This action needs an interactive terminal"
        );
        match self.editor.readline(prompt) {
            Ok(s) => Ok(s.trim().eq_ignore_ascii_case("yes")),
            Err(ReadlineError::Interrupted | ReadlineError::Eof) => Ok(false),
            Err(e) => Err(e.into()),
        }
    }
    async fn connect(&mut self, name: &str) -> Result<()> {
        ensure!(self.ws == "local", "Switch to Personal to pair assistants.");
        ensure!(
            io::stdin().is_terminal() && io::stdout().is_terminal(),
            "Pairing requires a private terminal."
        );
        let name = if name.is_empty() {
            self.editor.readline("  Assistant name › ")?
        } else {
            name.into()
        };
        let name = name.trim();
        ensure!(!name.is_empty(), "Choose a display name.");
        let platform = match name.to_lowercase().as_str() {
            "muse" | "meta muse" => "muse",
            "claude" | "claude duet" => "duet",
            "grok" | "grok bot" => "grok",
            "chatgpt" | "chatgpt dot" => "dots",
            _ => "custom",
        };
        if platform == "dots" {
            println!(
                "  Hosted ChatGPT plugins need OAuth for Engram. Use Agents → ChatGPT Dot for Server URL or OpenAI Tunnel setup.\n  For a local MCP client, use /connect with a separate name such as Desktop."
            );
            return Ok(());
        }
        self.item(name, "New MCP bearer key. Use the desktop for OAuth.");
        println!(
            "  Grants inbox access, agent messaging, shared search and proposals.\n  Task access stays off. The key will appear once in this terminal."
        );
        if !self.confirm("  Create this key? Type yes › ")? {
            return Ok(());
        }
        let result = self
            .call(Command::Pair {
                name: name.into(),
                platform: platform.into(),
                mode: "token".into(),
                scopes: ["inbox", "messages", "search", "propose"]
                    .map(String::from)
                    .into(),
                issuer: String::new(),
                subject: String::new(),
                client: String::new(),
            })
            .await?;
        self.item("Bearer key", field(&result, "token"));
        println!(
            "  Keep this key out of chat. Save it in a password manager.\n  Use the raw key in a Bearer field or x-api-key on an updated gateway.\n  A manual Authorization header needs Bearer, a space and the key."
        );
        if platform == "duet" {
            println!(
                "  Claude reads x-api-key under No sign-in → Request headers. Use one credential only."
            );
        }
        println!(
            "  Find the /mcp URL in More → Connections. Test in Agents.\n  https://github.com/SinghZoren/Engram-Desktop/blob/main/docs/personal-agents.md"
        );
        self.agents().await?;
        self.selected = Some((field(&result, "id").into(), clean(name)));
        Ok(())
    }
    async fn review(&mut self, cmd: &str, arg: &str) -> Result<()> {
        let snapshot = self.call(Command::Snapshot).await?;
        let pending = rows(&snapshot["approvals"])
            .iter()
            .filter(|a| a["status"] == "pending");
        if cmd == "/review" {
            let mut count = 0;
            for a in pending {
                self.item(
                    short(a),
                    &format!("{} · {}", field(a, "risk"), field(a, "summary")),
                );
                count += 1;
            }
            if count == 0 {
                println!("  Nothing to review.")
            } else {
                println!("  Use /approve ID or /reject ID.")
            };
            return Ok(());
        }
        let mut matched = pending.filter(|a| short(a) == arg || field(a, "id") == arg);
        let a = matched.next().context("Use an ID from /review")?;
        ensure!(matched.next().is_none(), "Ambiguous request ID.");
        self.item(field(a, "risk"), field(a, "summary"));
        if a["action"] == "run" {
            let task = self
                .call(Command::Get {
                    id: field(a, "resource").into(),
                })
                .await?;
            self.item("Instructions", field(&task["task"], "description"));
            if !task["task"]["parent"].is_null() {
                bail!("Review the attached handoff in the desktop before authorizing this request.")
            }
        }
        let allow = cmd == "/approve";
        if self.confirm(if allow {
            "  Approve? Type yes › "
        } else {
            "  Reject? Type yes › "
        })? {
            self.call(Command::Decide {
                id: field(a, "id").into(),
                allow,
            })
            .await?;
            println!("  Decision saved.");
        }
        Ok(())
    }
    async fn execute(&mut self, line: &str) -> Result<()> {
        if let Some(name) = line.strip_prefix('@') {
            return self.select(name).await;
        }
        let (cmd, arg) = if line.starts_with('/') {
            line.split_once(char::is_whitespace)
                .map_or((line, ""), |(op, s)| (op, s.trim()))
        } else {
            ("/search", line)
        };
        match cmd {
            "/help" | "/" | "/?" => {
                for (key, desc) in COMMANDS {
                    self.item(&format!("{key:<10}"), desc)
                }
            }
            "/status" => {
                let status = self.call(Command::Status).await?;
                self.item(
                    "Core",
                    &format!(
                        "{} · {} seconds online",
                        field(&status, "version"),
                        status["uptime"]
                    ),
                );
                self.item("Vault", &ipc::vault_dir(self.dir)?.display().to_string());
            }
            "/save" | "/private" => {
                ensure!(!arg.is_empty(), "Write your note after {cmd}.");
                let private = cmd == "/private";
                self.call(Command::Remember {
                    content: arg.into(),
                    kind: "fact".into(),
                    private,
                    propose: false,
                })
                .await?;
                self.item(
                    "Saved",
                    if private {
                        "Only you can read this note."
                    } else {
                        "Shared with assistants that have vault search access."
                    },
                );
            }
            "/search" => {
                let results = self
                    .call(Command::Search {
                        query: arg.into(),
                        source: String::new(),
                    })
                    .await?;
                if rows(&results).is_empty() {
                    println!("  No matches. Use /save to add a shared note.")
                }
                for note in rows(&results).iter().take(20) {
                    self.item(
                        if note["private"] == 1 {
                            "Private"
                        } else {
                            "Shared"
                        },
                        field(note, "content"),
                    );
                }
                if rows(&results).len() > 20 {
                    println!("  Showing 20 entries. Narrow your search to see more.")
                }
            }
            "/agents" => {
                let list = self.agents().await?;
                if rows(&list).is_empty() {
                    println!("  No assistants yet. Try /connect to pair one.")
                }
                for a in rows(&list) {
                    let state = if a["enabled"] != 1 {
                        "disabled"
                    } else if !field(a, "runtime").is_empty() {
                        field(a, "runtime")
                    } else if field(a, "provider") == "external" {
                        field(a, "capabilities")
                    } else {
                        field(a, "provider")
                    };
                    self.item(
                        &format!("@{}", field(a, "name")),
                        &format!("{} · {state}", short(a)),
                    );
                }
            }
            "/connect" => self.connect(arg).await?,
            "/vault" => self.selected = None,
            "/send" | "/ask" => {
                let (id, name) = self.selected.as_ref().context(
                    "Select an assistant with @name first. Use /agents to see the list.",
                )?;
                ensure!(!arg.is_empty(), "Add a message after {cmd}.");
                if cmd == "/send" {
                    let snapshot = self.call(Command::Snapshot).await?;
                    ensure!(
                        rows(&snapshot["connections"])
                            .iter()
                            .any(|c| c["agent"] == *id
                                && c["revoked"].is_null()
                                && c["mode"] != "manual"),
                        "Choose a paired MCP assistant for /send. Use /ask for a worker."
                    );
                    self.call(Command::Post {
                        to: id.clone(),
                        task: None,
                        content: arg.into(),
                    })
                    .await?;
                    self.item(name, "Note queued for the next inbox check.");
                } else {
                    let (title, description) = if arg.len() <= 180 {
                        (arg.into(), String::new())
                    } else {
                        (arg.chars().take(40).collect(), arg.into())
                    };
                    self.call(Command::Create {
                        title,
                        description,
                        agent: id.clone(),
                        priority: 2,
                        then: None,
                        after: None,
                        approval: false,
                        key: uuid::Uuid::new_v4().to_string(),
                    })
                    .await?;
                    self.item(
                        name,
                        "Task queued. Use /review for approvals and /tasks for replies.",
                    );
                }
            }
            "/inbox" => {
                let data = self.call(Command::Snapshot).await?;
                let name = |id: &str| {
                    if id == "user" {
                        "You".to_string()
                    } else {
                        rows(&data["agents"])
                            .iter()
                            .find(|a| a["id"] == id)
                            .map_or_else(|| id.to_owned(), |a| field(a, "name").into())
                    }
                };
                if rows(&data["messages"]).is_empty() {
                    println!("  No messages yet.")
                }
                for m in rows(&data["messages"]).iter().take(12) {
                    let body = field(m, "content");
                    let parsed = serde_json::from_str::<Value>(body).ok();
                    let text = parsed
                        .as_ref()
                        .and_then(|p| p["summary"].as_str())
                        .unwrap_or(body);
                    self.item(
                        &format!(
                            "{} → {}",
                            name(field(m, "sender")),
                            name(field(m, "recipient"))
                        ),
                        text,
                    );
                }
            }
            "/tasks" => {
                let tasks = self.call(Command::Tasks).await?;
                if rows(&tasks).is_empty() {
                    println!("  No tasks yet.")
                }
                for task in rows(&tasks).iter().take(12) {
                    self.item(
                        &field(task, "status").replace('_', " "),
                        field(task, "title"),
                    );
                    if let Ok(report) = serde_json::from_str::<Value>(field(task, "report"))
                        && let Some(summary) = report["summary"].as_str()
                    {
                        println!("    {}", clean(summary));
                    }
                }
            }
            "/review" | "/approve" | "/reject" => self.review(cmd, arg).await?,
            _ => bail!("Unknown command. Try /help."),
        }
        Ok(())
    }
}

pub async fn run(dir: &Path, ws: &str) -> Result<()> {
    ipc::ensure_core(dir).await?;
    let mut editor = Editor::new()?;
    let interactive = io::stdin().is_terminal() && io::stdout().is_terminal();
    editor.set_helper(Some(Guide {
        color: interactive && std::env::var_os("NO_COLOR").is_none(),
        names: vec![],
    }));
    let mut shell = Shell {
        dir,
        ws,
        selected: None,
        editor,
    };
    if ws == "demo" {
        shell.call(Command::Demo).await?;
    }
    shell.welcome().await?;
    loop {
        let label = shell.selected.as_ref().map_or("vault", |(_, s)| s.as_str());
        if interactive {
            println!();
        }
        let prompt = if interactive {
            format!("  {label} › ")
        } else {
            String::new()
        };
        let line = match shell.editor.readline(&prompt) {
            Ok(line) => line,
            Err(ReadlineError::Eof) => break,
            Err(ReadlineError::Interrupted) => continue,
            Err(error) => return Err(error.into()),
        };
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        if matches!(line, "/exit" | "/quit") {
            break;
        }
        if interactive && !line.starts_with("/private") {
            shell.editor.add_history_entry(line)?;
        }
        if let Err(e) = shell.execute(line).await {
            shell.item("!", &e.to_string())
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{Guide, clean};
    #[test]
    fn suggestions_only_complete_commands_or_names() {
        let guide = Guide {
            names: vec!["@Research notes".into()],
            ..Default::default()
        };
        assert_eq!(guide.suggestions("@res"), ["@Research notes"]);
        assert_eq!(guide.suggestions("/pri"), ["/private "]);
        assert!(guide.suggestions("personal note").is_empty());
    }
    #[test]
    fn terminal_control_codes_in_messages_are_inert() {
        let text = clean("\x1b[2Jhello\n\r\u{202e}world");
        assert!(!text.chars().any(char::is_control));
        assert!(!text.contains('\u{202e}'));
    }
}

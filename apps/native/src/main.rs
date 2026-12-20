#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]

mod catalog;
mod chat;
mod cli;
mod client;
mod coding;
mod connections;
mod forms;
mod group;
mod improvements;
mod links;
use engram_protocol::CodingAction;
use links::LinkSheet;
mod guides;
mod hub;
mod input;
mod instance;
mod login;
mod motion;
mod onboarding;
mod pages;
mod storage;
mod style;
mod tray;
mod update;
#[cfg(feature = "visual-tests")]
mod visual;

use catalog::*;
use catalog::{list, name, state};
use chrono::Utc;
use engram_protocol::Command;
use gpui::{prelude::*, *};
use group::GroupForm;
use input::TextInput;
use serde_json::Value;
use std::{collections::HashMap, time::Duration};
use style::*;
use style::{col, icon, key, label, row};
use tokio::runtime::Handle;
use uuid::Uuid;

fn main() {
    if std::env::args_os().nth(1).as_deref() == Some(std::ffi::OsStr::new("--apply-update")) {
        if let Err(error) = update::apply() {
            eprintln!("Update failed: {error}");
            std::process::exit(1);
        }
        return;
    }
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .enable_all()
        .build()
        .expect("start local IPC runtime");
    let handle = runtime.handle().clone();
    if std::env::args_os().any(|arg| arg == "--render-test") {
        #[cfg(feature = "visual-tests")]
        gpui_platform::application().run(move |cx| {
            input::bind(cx);
            visual::render_test(handle, cx);
        });
        #[cfg(not(feature = "visual-tests"))]
        panic!("Rebuild with --features visual-tests");
    } else {
        tray::run(handle);
    }
    runtime.shutdown_timeout(Duration::from_millis(250));
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Sheet {
    Link(LinkSheet),
    Group(GroupForm),
    Menu,
    Workspace,
    Search,
    NewTask,
    Task,
    Post,
    Pair,
    Contact,
    Revoke,
    Token,
    Worker,
    Local,
    WorkerDetails,
    Key,
    Login,
    RemoveLogin,
    Note,
    Edit,
    Automation,
    Review,
    Shutdown,
    MoveVault,
    Filter,
}
#[derive(Clone)]
enum Msg {
    Browse(String, String, u64),
    PickObsidian,
    InObsidian(String),
    Access(String, String),
    Update,
    Chat(chat::Action),
    OlderGroup(i64),
    Tour(onboarding::Action),
    Go(Page),
    Open(Sheet, String),
    Close,
    Switch(&'static str),
    Theme,
    Motion,
    CloseToTray,
    RestoreGateway,
    SaveInboxHook,
    Compose,
    PickVault,
    PickProject,
    ShareOutcome,
    Checkpoint,
    MoveVault,
    Prefill(Sheet, String),
    InstallCli,
    Run(Command),
    Save,
    Filter(&'static str),
    Select(&'static str, String),
    Expand(&'static str),
    Toggle(&'static str),
    Copy(String),
    Guide(&'static str),
    KeycloakSite,
    CheckConnection(String),
    Probe,
    Models,
    Bridge(&'static str),
    Restart,
    MemorySearch,
    ClearSearch,
}
fn open(sheet: Sheet, id: &str) -> Msg {
    Msg::Open(sheet, id.into())
}
#[derive(Clone, Copy, PartialEq)]
enum Reply {
    Browse,
    ObRead,
    ObSave,
    Access,
    GroupSent,
    GroupPage,
    GroupReview,
    SessionReady,
    Save,
    Pair,
    Models,
    History,
    Details,
    Gateway(&'static str),
    Login,
    Startup,
    Stop,
    Search,
}

#[derive(Default)]
struct Form {
    fields: HashMap<&'static str, Entity<TextInput>>,
    values: HashMap<&'static str, String>,
    toggles: Vec<&'static str>,
    expanded: Option<&'static str>,
    key: String,
    id: String,
    extra: Value,
    probe: i64,
}
impl Form {
    fn val(&self, key: &str) -> &str {
        self.values.get(key).map_or("", String::as_str)
    }
    fn get(&self, key: &str, cx: &App) -> String {
        self.fields.get(key).map_or_else(
            || self.val(key).to_owned(),
            |f| f.read(cx).content.trim().to_owned(),
        )
    }
    fn has(&self, key: &str) -> bool {
        self.toggles.contains(&key)
    }
}

struct Ui {
    updating: bool,
    update_status: String,
    chat: chat::Chat,
    runtime: Handle,
    watcher: Option<tokio::task::AbortHandle>,
    epoch: u64,
    workspace: &'static str,
    page: Page,
    filter: &'static str,
    agent_filter: String,
    conversation: Option<i64>,
    group_page: Option<Value>,
    focus: FocusHandle,
    ink: Ink,
    motion: bool,
    hover: motion::Hover,
    vault: String,
    phase: std::rc::Rc<std::cell::Cell<f32>>,
    cli: Option<cli::Status>,
    prompt: Entity<TextInput>,
    data: Value,
    sheet: Option<Sheet>,
    form: Form,
    form_epoch: u64,
    offline: String,
    error: String,
    busy: bool,
    notice: String,
    browser: Value,
    gateway: Value,
    startup: Option<bool>,
    guide: onboarding::Guide,
    memory_results: Option<Vec<Value>>,
    port: String,
    origin: String,
}
impl Drop for Ui {
    fn drop(&mut self) {
        if let Some(watcher) = self.watcher.take() {
            watcher.abort();
        }
    }
}
impl Ui {
    fn initial(runtime: Handle, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let focus = cx.focus_handle();
        focus.focus(window, cx);
        Self {
            chat: chat::Chat::new(cx),
            updating: false,
            update_status: if std::env::args_os().nth(1).as_deref()
                == Some(std::ffi::OsStr::new("--update-failed"))
            {
                "The update could not be installed. Close any other running Engram processes and retry.".into()
            } else {
                String::new()
            },
            runtime,
            watcher: None,
            epoch: 0,
            workspace: "local",
            page: Page::Hub,
            filter: "All",
            agent_filter: String::new(),
            conversation: None,
            group_page: None,
            focus,
            ink: Ink::new(!theme_file().is_some_and(|p| p.exists())),
            motion: !cfg!(target_os = "macos")
                || !window
                    .gpu_specs()
                    .is_some_and(|gpu| gpu.is_software_emulated),
            hover: Default::default(),
            vault: storage::location(),
            phase: Default::default(),
            cli: None,
            prompt: cx.new(|cx| TextInput::new("", "Search your vault…", false, false, cx)),
            data: Value::Null,
            sheet: None,
            form: Form::default(),
            form_epoch: 0,
            offline: String::new(),
            error: String::new(),
            busy: false,
            notice: String::new(),
            browser: Value::Null,
            gateway: Value::Null,
            startup: None,
            guide: Default::default(),
            memory_results: None,
            port: "42731".into(),
            origin: String::new(),
        }
    }
    fn new(runtime: Handle, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let mut this = Self::initial(runtime, window, cx);
        this.guide = onboarding::Guide::load();
        this.connect("local", cx);
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_secs(30))
                    .await;
                if this.update(cx, |_, cx| cx.notify()).is_err() {
                    break;
                }
            }
        })
        .detach();
        this
    }
    fn connect(&mut self, ws: &'static str, cx: &mut Context<Self>) {
        if let Some(task) = self.watcher.take() {
            task.abort()
        }
        self.workspace = ws;
        self.hover = Default::default();
        self.vault = storage::location();
        self.epoch += 1;
        let epoch = self.epoch;
        self.data = Value::Null;
        self.browser = Value::Null;
        self.chat = chat::Chat::new(cx);
        self.group_page = None;
        self.offline.clear();
        self.notice.clear();
        self.error.clear();
        self.page = Page::Hub;
        self.prompt = cx.new(|cx| TextInput::new("", "Search your vault…", false, false, cx));
        self.filter = "All";
        self.agent_filter.clear();
        self.conversation = None;
        self.gateway = Value::Null;
        self.memory_results = None;
        self.startup = None;
        let (send, recv) = async_channel::bounded(2);
        let job = self.runtime.spawn(client::observe(ws, send));
        self.watcher = Some(job.abort_handle());
        cx.spawn(async move |this, cx| {
            while let Ok(data) = recv.recv().await {
                let _ = this.update(cx, |app, cx| {
                    if app.epoch == epoch {
                        let opening_settings = app.data.is_null() && app.page == Page::Settings;
                        let reading_chat = app.page == Page::Group
                            && app.filter == "Chat"
                            && app.group_page.is_none();
                        app.chat.observe(&data, reading_chat);
                        app.data = data;
                        if opening_settings {
                            app.read_startup(cx);
                        }
                        app.memory_results = None;
                        cx.notify();
                    }
                });
            }
            if let Ok(Err(error)) = job.await {
                let _ = this.update(cx, |app, cx| {
                    if app.epoch == epoch {
                        app.offline = error.to_string();
                        app.data = Value::Null;
                        cx.notify();
                    }
                });
            }
        })
        .detach();
    }
    fn toast(&mut self, text: &str, cx: &mut Context<Self>) {
        self.notice = text.to_owned();
        let note = self.notice.clone();
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(Duration::from_secs(3)).await;
            let _ = this.update(cx, |app, cx| {
                if app.notice == note {
                    app.notice.clear();
                    cx.notify()
                }
            });
        })
        .detach();
    }
    fn dismiss(&mut self) {
        self.hover = Default::default();
        self.sheet = None;
        self.form = Form::default();
        self.form_epoch += 1;
        self.error.clear();
    }
    fn call(&mut self, cmd: Command, reply: Reply, cx: &mut Context<Self>) {
        if self.busy {
            return;
        }
        self.busy = true;
        self.error.clear();
        let ws = self.workspace;
        let epoch = self.epoch;
        let form_epoch = self.form_epoch;
        let task = self.runtime.spawn(async move {
            if let Command::Get { id } = cmd {
                client::inspect(ws, id).await
            } else {
                client::call(ws, cmd).await
            }
        });
        cx.spawn(async move |this, cx| {
            let result = task
                .await
                .map_err(|e| e.to_string())
                .and_then(|r| r.map_err(|e| e.to_string()));
            let _ = this.update(cx, |app, cx| {
                app.busy = false;
                cx.notify();
                if app.epoch != epoch {
                    return;
                }
                if form_epoch != app.form_epoch
                    && !matches!(reply, Reply::Startup | Reply::Gateway(_) | Reply::Stop)
                {
                    return;
                }
                let value = match result {
                    Ok(v) => v,
                    Err(e) => {
                        app.error = if reply == Reply::Pair && e.contains("UNIQUE constraint failed: agents.workspace, agents.name") {
                            "That name is still reserved. Use a different name or restart Core with the updated app to reuse a revoked name.".into()
                        } else {
                            e
                        };
                        return;
                    }
                };
                match reply {
                    Reply::Browse=>{app.browser=value; app.dismiss();},
                    Reply::ObRead=>{app.field("body",string(&value,"content"),"Write a note…",cx);app.form.extra=value;},
                    Reply::Access=>{app.data["integrations"]=value;app.toast("Access saved",cx)},
                    Reply::ObSave=>{
                        app.dismiss();
                        app.toast("Saved to Obsidian",cx);
                        if app.page==Page::Memory && app.filter=="Obsidian"{app.browse(string(&app.browser,"path").to_owned(),String::new(),0,cx);}
                    },
                    Reply::GroupSent=>{
                        app.chat.sent(cx);
                        app.group_page=None;
                    }
                    Reply::GroupPage=>app.group_page=Some(value),
                    Reply::SessionReady=>{
                        if let (Some(fields),Some(next))=(app.form.extra.as_object_mut(),value.as_object()){
                            fields.extend(next.clone());
                        }
                    }
                    Reply::GroupReview=>{
                        let mut p=value["proposals"][0].clone();
                        p["history"]=value["history"].clone();
                        p["votes"]=value["votes"].clone();
                        app.form.extra=p;
                    }
                    Reply::Save => {
                        if app.page==Page::Group{app.group_page=None;}
                        if app.sheet == Some(Sheet::NewTask) {
                            app.page = Page::Tasks;
                            app.filter = "All";
                        } else if matches!(app.sheet,Some(Sheet::Note|Sheet::Edit)) {
                            app.page = Page::Memory;
                            app.filter = "All";
                            app.memory_results = None;
                        } else if app.sheet == Some(Sheet::Post) {
                            app.page = Page::Inbox;
                            app.filter = "Notes";
                            app.agent_filter.clear();
                        }
                        app.dismiss();
                        if app.page == Page::Gateway {
                            app.gateway_form(cx)
                        }
                        app.toast("Saved", cx)
                    }
                    Reply::Pair => {
                        let platform = if app.sheet==Some(Sheet::Contact){app.form.val("platform").to_owned()}else{app.form.id.clone()};
                        let mode = app.form.val("mode").to_owned();
                        let route = app.form.val("route").to_owned();
                        app.dismiss();
                        app.form.values.insert("route", route);
                        app.sheet = Some(Sheet::Token);
                        app.form.values.insert("platform", platform);
                        app.form.values.insert("mode", mode);
                        app.form.id = string(&value, "id").to_owned();
                        app.form.extra = value;
                    }
                    Reply::Models => {
                        if value.as_array().is_some_and(Vec::is_empty) {
                            app.error =
                                "The server returned no models. Enter an ID manually.".into();
                        }
                        app.form.extra = value;
                    }
                    Reply::History | Reply::Details => app.form.extra = value,
                    Reply::Login => {
                        let remove = app.sheet == Some(Sheet::RemoveLogin);
                        app.go(Page::Gateway, cx);
                        app.toast(if remove {
                            "Removed. Restart the gateway to stop OAuth."
                        } else {
                            "Saved. Restart the gateway to use Keycloak."
                        }, cx);
                    }
                    Reply::Gateway(action) => {
                        let editing = app.page == Page::Gateway && app.sheet.is_none();
                        let untouched = !editing || (app.form.get("port", cx) == app.port
                            && app.form.get("origin", cx) == app.origin);
                        if matches!(action, "detect" | "save" | "start") {
                            app.restore_gateway_fields(&value);
                            if editing && (action != "detect" || untouched) {
                                app.gateway_form(cx);
                            }
                        }
                        if action == "save" {
                            app.toast("Gateway settings saved on this computer", cx);
                        }
                        if !value["health"].is_null() && let Some(tray) = cx.try_global::<tray::Resident>() {
                            tray.gateway_ready();
                        }
                        app.gateway = value;
                        if app.sheet == Some(Sheet::Pair) {
                            app.prefill_login(cx);
                        }
                    }
                    Reply::Startup => app.startup = value.as_bool(),
                    Reply::Stop => {
                        app.dismiss();
                        if cx.has_global::<tray::Resident>() { cx.quit(); }
                        app.offline = "Core stopped".into();
                        app.data = Value::Null;
                    }
                    Reply::Search => {
                        app.dismiss();
                        app.page = Page::Memory;
                        app.filter = "All";
                        app.memory_results = value.as_array().cloned();
                    }
                }
            });
        })
        .detach();
    }
    fn go(&mut self, page: Page, cx: &mut Context<Self>) {
        self.dismiss();
        self.page = page;
        if page == Page::Group {
            self.chat.latest();
        }
        self.hover = Default::default();
        self.filter = match page {
            Page::Group => "Chat",
            Page::Inbox => "Notes",
            Page::Gateway => connections::METHODS[0],
            _ => "All",
        };
        self.agent_filter.clear();
        self.group_page = None;
        self.conversation = None;
        self.memory_results = None;
        if page == Page::Settings {
            self.cli = Some(cli::check().unwrap_or_else(|e| cli::Status {
                ready: false,
                description: e.to_string(),
            }));
        }
        if self.workspace == "local" {
            if page == Page::Gateway {
                self.gateway_form(cx);
                self.bridge("detect", cx)
            } else if page == Page::Settings {
                self.read_startup(cx)
            }
        }
    }
    fn read_startup(&mut self, cx: &mut Context<Self>) {
        if self.workspace == "local" && std::env::var_os("ENGRAM_HOME").is_none() {
            self.call(Command::Startup { enabled: None }, Reply::Startup, cx);
        }
    }
    fn dispatch(&mut self, msg: Msg, w: &mut Window, cx: &mut Context<Self>) {
        if self.busy && !matches!(msg, Msg::Copy(_) | Msg::Theme) {
            return;
        }
        match msg {
            Msg::Browse(path, query, offset) => self.browse(path, query, offset, cx),
            Msg::InObsidian(file) => {
                if let Some(root) = self.data["integrations"]["path"].as_str() {
                    let path = std::path::Path::new(root).join(file);
                    if let Some(p) = path.to_str()
                        && let Ok(url) =
                            reqwest::Url::parse_with_params("obsidian://open", [("path", p)])
                    {
                        cx.open_url(&url.as_str().replace('+', "%20"));
                    }
                }
            }
            Msg::PickObsidian => self.pick_obsidian(cx),
            Msg::Access(agent, level) => self.call(
                links::cmd(
                    "obsidian.access",
                    serde_json::json!({"agent":agent,"level":level}),
                ),
                Reply::Access,
                cx,
            ),
            Msg::Update => self.update_app(cx),
            Msg::Chat(action) => self.chat_action(action, w, cx),
            Msg::OlderGroup(0) => self.group_page = None,
            Msg::OlderGroup(before) => self.call(
                group::command("gc.read", serde_json::json!({"before":before})),
                Reply::GroupPage,
                cx,
            ),
            Msg::Tour(action) => self.handle_tour(action, w, cx),
            Msg::Go(page) => {
                self.focus.focus(w, cx);
                self.go(page, cx)
            }
            Msg::Switch(ws) => {
                self.dismiss();
                self.focus.focus(w, cx);
                self.connect(ws, cx);
            }
            Msg::Restart => self.connect(self.workspace, cx),
            Msg::Close => {
                self.dismiss();
                self.focus.focus(w, cx);
                if self.page == Page::Gateway {
                    self.gateway_form(cx)
                }
            }
            Msg::Theme => {
                self.ink = Ink::new(!self.ink.dark);
                if let Some(path) = theme_file() {
                    if !self.ink.dark {
                        let _ = std::fs::write(path, b"light");
                    } else {
                        let _ = std::fs::remove_file(path);
                    }
                }
            }
            Msg::CloseToTray | Msg::RestoreGateway => {
                self.error.clear();
                if let Err(error) = tray::toggle(matches!(msg, Msg::RestoreGateway), cx) {
                    self.error = format!("Could not save background settings. {error}");
                }
            }
            Msg::InstallCli => {
                self.busy = true;
                self.error.clear();
                let job = self.runtime.spawn_blocking(cli::install);
                cx.spawn(async move |this, cx| {
                    let result = job
                        .await
                        .map_err(|e| e.to_string())
                        .and_then(|v| v.map_err(|e| e.to_string()));
                    let _ = this.update(cx, |ui, cx| {
                        ui.busy = false;
                        match result {
                            Ok(info) => {
                                ui.cli = Some(info);
                                ui.toast("CLI installed. Open a new terminal.", cx)
                            }
                            Err(e) => ui.error = e,
                        }
                        cx.notify();
                    });
                })
                .detach();
            }
            Msg::PickVault => self.choose_vault(cx),
            Msg::MoveVault => self.move_vault(cx),
            Msg::Prefill(sheet, body) => {
                self.open_form(sheet, String::new(), w, cx);
                self.field("body", &body, "", cx);
                self.form.fields["body"]
                    .read(cx)
                    .focus_handle(cx)
                    .focus(w, cx);
            }
            Msg::Motion => self.motion = !self.motion,
            Msg::Compose => {
                let draft = self.prompt.read(cx).content.trim().to_owned();
                self.focus.focus(w, cx);
                self.go(Page::Memory, cx);
                if !draft.is_empty() {
                    self.call(
                        Command::Search {
                            query: draft,
                            source: String::new(),
                        },
                        Reply::Search,
                        cx,
                    )
                }
            }
            Msg::SaveInboxHook => self.call(
                Command::InboxHook {
                    id: self.form.id.clone(),
                    url: self.form.get("hook_url", cx),
                    secret: self.form.get("secret", cx),
                },
                Reply::Save,
                cx,
            ),
            Msg::PickProject => self.choose_project(cx),
            Msg::Checkpoint => self.call(
                Command::Coding {
                    action: CodingAction::Checkpoint {
                        proposal: self.form.id.clone(),
                        expected: string(&self.form.extra, "digest").into(),
                        label: self.form.get("checkpoint", cx),
                    },
                },
                Reply::Details,
                cx,
            ),
            Msg::ShareOutcome => {
                let proposal = self.form.id.clone();
                let summary = self.form.get("summary", cx);
                let action = if self.form.extra["review_of"].is_string() {
                    CodingAction::Verdict {
                        proposal,
                        summary,
                        verdict: self.form.val("verdict").into(),
                    }
                } else {
                    CodingAction::Close { proposal, summary }
                };
                self.call(Command::Coding { action }, Reply::Save, cx)
            }
            Msg::Run(cmd) => {
                let r = match cmd {
                    Command::Room { ref operation, .. }
                        if matches!(operation.as_str(), "backlog.list" | "digest.read") =>
                    {
                        Reply::GroupPage
                    }
                    Command::Coding {
                        action:
                            CodingAction::Inspect { .. }
                            | CodingAction::Checkpoint { .. }
                            | CodingAction::Restore { .. },
                    } => Reply::Details,
                    Command::Coding {
                        action: CodingAction::Prepare { .. } | CodingAction::ReadReport { .. },
                    } => Reply::SessionReady,
                    Command::Rotate { ref id, .. } => {
                        let c = find(&self.data, "connections", id);
                        self.form
                            .values
                            .insert("platform", string(c, "platform").into());
                        self.form.values.insert("mode", "token".into());
                        Reply::Pair
                    }
                    Command::Startup { .. } => Reply::Startup,
                    Command::Shutdown => Reply::Stop,
                    _ => Reply::Save,
                };
                self.call(cmd, r, cx)
            }
            Msg::Open(sheet, id) => self.open_form(sheet, id, w, cx),
            Msg::Copy(value) => {
                cx.write_to_clipboard(ClipboardItem::new_string(value));
                self.toast("Copied to clipboard", cx)
            }
            Msg::KeycloakSite => cx.open_url("https://console.cloud-iam.com/"),
            Msg::Guide(path) => cx.open_url(&format!(
                "https://github.com/SinghZoren/Engram-Desktop/blob/main/docs/{path}"
            )),
            Msg::CheckConnection(id) => {
                self.open_form(Sheet::Contact, id, w, cx);
                self.form.toggles.push("diagnostics");
            }
            Msg::Save => {
                if let Err(e) = self.submit(cx) {
                    self.error = e.to_string()
                }
            }
            Msg::Expand(key) => {
                self.form.expanded = if self.form.expanded == Some(key) {
                    None
                } else {
                    Some(key)
                }
            }
            Msg::Select(k, v) => {
                if k == "conversation" {
                    self.conversation = v.parse().ok();
                    self.filter = "All";
                } else if k == "reply" {
                    if let Some(m) = list(&self.data, "messages")
                        .iter()
                        .find(|m| m["id"].as_i64().is_some_and(|n| Some(n) == v.parse().ok()))
                    {
                        let sender = string(m, "sender").to_owned();
                        self.open_form(Sheet::Post, sender, w, cx);
                        self.form.values.insert("reply", v);
                    }
                } else if k == "thread" {
                    self.go(Page::Inbox, cx);
                    self.agent_filter = v;
                } else if k == "model" {
                    self.field("model", &v, "Model ID", cx);
                    self.form.extra = Value::Null;
                } else if k == "agent_filter" {
                    self.agent_filter = v;
                    self.conversation = None;
                    self.dismiss();
                } else {
                    if k == "agent" && self.form.val("then") == v {
                        self.form.values.remove("then");
                    }
                    self.form.values.insert(k, v);
                    self.form.expanded = None;
                }
            }
            Msg::Toggle(key) => {
                if self.form.has(key) {
                    self.form.toggles.retain(|k| *k != key);
                } else {
                    self.form.toggles.push(key)
                }
            }
            Msg::Filter(s) => {
                if self.page == Page::Group && s == "Chat" {
                    self.chat.latest();
                }
                if self.page == Page::Group {
                    self.group_page = None;
                }
                self.filter = s;
                if self.page == Page::Memory
                    && s == "Obsidian"
                    && self.data["integrations"]["path"].is_string()
                {
                    self.browser = Value::Null;
                    self.browse(String::new(), String::new(), 0, cx);
                }
                if self.sheet == Some(Sheet::Task) {
                    self.dismiss();
                    self.focus.focus(w, cx)
                }
            }
            Msg::Probe => self.form.probe = Utc::now().timestamp_millis(),
            Msg::Bridge(action) => self.bridge(action, cx),
            Msg::Models => self.discover(cx),
            Msg::MemorySearch => self.open_form(Sheet::Filter, "memory".into(), w, cx),
            Msg::ClearSearch => {
                self.memory_results = None;
                self.prompt =
                    cx.new(|cx| TextInput::new("", "Search your vault…", false, false, cx));
            }
        }
        cx.notify();
    }
    fn keyboard(&mut self, e: &KeyDownEvent, w: &mut Window, cx: &mut Context<Self>) {
        let key = e.keystroke.key.as_str();
        let m = e.keystroke.modifiers;
        if self.guide.visible() && !self.data.is_null() {
            if let Some(action) = self.guide.shortcut(key) {
                cx.stop_propagation();
                self.dispatch(Msg::Tour(action), w, cx);
            }
            return;
        }
        if self.page == Page::Group
            && self.filter == "Chat"
            && self.sheet.is_none()
            && self.chat.draft.read(cx).focus_handle(cx).is_focused(w)
        {
            if key == "enter" && !m.shift && !self.chat.draft.read(cx).composing() {
                cx.stop_propagation();
                self.dispatch(Msg::Chat(chat::Action::Send), w, cx);
                return;
            }
            if key == "escape" {
                self.dispatch(Msg::Chat(chat::Action::CancelReply), w, cx);
                return;
            }
        }
        if key == "escape" && self.sheet.is_some() {
            self.dispatch(Msg::Close, w, cx);
            return;
        }
        if key == "tab" {
            if m.shift {
                w.focus_prev(cx)
            } else {
                w.focus_next(cx)
            }
            return;
        }
        if key == "enter"
            && self.sheet.is_none()
            && self.page == Page::Hub
            && self.prompt.read(cx).focus_handle(cx).is_focused(w)
        {
            cx.stop_propagation();
            self.dispatch(Msg::Compose, w, cx);
            return;
        }
        if !m.control && !m.platform {
            return;
        }
        if self.sheet.is_some() {
            if key == "enter" {
                self.dispatch(Msg::Save, w, cx)
            }
            return;
        }
        let msg = match key {
            "k" => open(Sheet::Search, ""),
            "n" => open(Sheet::NewTask, ""),
            "b" => Msg::Go(Page::Hub),
            "," => Msg::Go(Page::Settings),
            _ => {
                if let Some(i) = key.parse::<usize>().ok().filter(|i| (1..=9).contains(i)) {
                    Msg::Go(PAGES[i - 1].0)
                } else {
                    return;
                }
            }
        };
        self.dispatch(msg, w, cx)
    }
}
fn theme_file() -> Option<std::path::PathBuf> {
    Some(engram_protocol::data_dir().ok()?.join("desktop-light"))
}

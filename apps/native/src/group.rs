//! Shared room in Personal. A sheet keeps the version the owner actually reviewed.
use super::*;
use GroupForm::*;
use anyhow::{Result, ensure};
use engram_protocol::RunnerAction;
use serde_json::json;

pub(super) const TABS: &[&str] = &[
    "Chat",
    "Shared notes",
    "Proposals",
    "Backlog",
    "Digest",
    "Activity",
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum GroupForm {
    Note,
    Edit,
    Verify,
    Idea,
    Code,
    Issue,
    Changes,
    Review,
    Plan,
    Launch,
    Receipt,
}
impl GroupForm {
    pub(super) fn title(self) -> &'static str {
        match self {
            Note => "New shared note",
            Edit => "Edit shared note",
            Verify => "Verify for the vault",
            Idea => "New proposal",
            Code => "Request a coding session",
            Issue => "Backlog item",
            Changes => "Review changes",
            Review => "Review proposal",
            Plan => "Submit a plan",
            Launch => "Approve one report",
            Receipt => "Run receipt",
        }
    }
    pub(super) fn submit(self) -> Option<&'static str> {
        Some(match self {
            Note => "Save note",
            Edit => "Save revision",
            Verify => "Verify and share",
            Idea => "Open voting",
            Code => "Share request",
            Issue => "Save item",
            Plan => "Submit revision",
            Launch => "Approve once",
            Changes | Review | Receipt => return None,
        })
    }
}
pub(super) fn command(operation: &str, body: Value) -> Command {
    Command::Room {
        operation: operation.into(),
        body: body.to_string(),
    }
}
fn show(mode: GroupForm, id: &str) -> Msg {
    open(Sheet::Group(mode), id)
}
fn runner(action: RunnerAction) -> Command {
    Command::Runner { action }
}
fn review_state(p: &Value) -> &str {
    if p["status"] == "open"
        && p["deadline"].as_i64().unwrap_or_default() <= Utc::now().timestamp_millis()
    {
        "expired"
    } else {
        string(p, "status")
    }
}
fn round(p: &Value) -> String {
    if let Some(model) = p["t3_model"].as_str() {
        return format!("T3 Code · {model}");
    }
    if let Some(tool) = p["tool"].as_str() {
        return coding::name(tool).to_owned();
    }
    if p["revision"] == 0 {
        "Idea".into()
    } else {
        format!("Plan {}  ·  Tier {}", p["revision"], string(p, "tier"))
    }
}
fn record(p: &Value) -> Value {
    json!({"proposal":p["id"],"revision":p["revision"],"plan_hash":p["hash"]})
}
pub(super) fn ballot(p: &Value, choice: &str) -> Command {
    let mut a = record(p);
    a["choice"] = json!(choice);
    command("votes.cast", a)
}
impl Ui {
    fn group_data(&self) -> &Value {
        self.group_page.as_ref().unwrap_or(&self.data["group"])
    }
    pub(super) fn open_group(
        &mut self,
        mode: GroupForm,
        id: &str,
        cx: &mut Context<Self>,
    ) -> &'static str {
        if mode == Changes {
            self.field("checkpoint", "", "Name this version", cx);
            self.call(
                Command::Coding {
                    action: CodingAction::Inspect {
                        proposal: id.into(),
                        file: None,
                    },
                },
                Reply::Details,
                cx,
            );
            return "";
        }
        let data = self.group_data();
        let source = match mode {
            Code if id.starts_with("follow:") => {
                let mut parts = id.split(':').skip(1);
                json!({"id":parts.next(),"tool":parts.next(),"t3_model":parts.next(),"project":parts.collect::<Vec<_>>().join(":")})
            }
            Issue | Code if id.starts_with("backlog:") || mode == Issue => find(
                self.backlog_data(),
                "items",
                id.trim_start_matches("backlog:"),
            )
            .clone(),
            Code if id.starts_with("review:") => {
                let mut parts = id.split(':').skip(1);
                let parent = parts.next().unwrap_or_default();
                let prior = find(&self.data["group"], "proposals", parent);
                let mut title = format!("Review · {}", string(prior, "title"));
                if title.len() > 120 || prior.is_null() {
                    title = "Independent review and tests".to_owned();
                }
                json!({"id":parent,"tool":parts.next(),"project":prior["project"],"origin":prior["origin"],"title":title,"body":"Check the proposed changes for regressions. Test the affected behavior and report any failures with reproduction steps."})
            }
            Verify | Edit => find(data, "notes", id).clone(),
            _ => find(data, "proposals", id).clone(),
        };
        self.form.extra = source.clone();
        if mode == Code {
            self.field(
                "model",
                string(&source, "t3_model"),
                "Exact model ID from T3 Code",
                cx,
            );
            self.field("new_repo", "", "my-project", cx);
            let tool = if id.starts_with("follow:") {
                string(&source, "tool")
            } else if source["tool"] == "claude" {
                "codex"
            } else {
                "claude"
            };
            self.form.values.insert("tool", tool.into());
        }
        if mode == Issue {
            for (key, default) in [("kind", "bug"), ("priority", "normal"), ("state", "open")] {
                self.form
                    .values
                    .insert(key, source[key].as_str().unwrap_or(default).into());
            }
        }
        if mode == Review {
            self.field("summary", "", "Share a short outcome with everyone…", cx);
            self.call(
                command("gc.read", json!({"proposal":id})),
                Reply::GroupReview,
                cx,
            );
        }
        if matches!(mode, Note | Idea | Code | Issue) {
            self.field(
                "project",
                source["project"].as_str().unwrap_or("General"),
                "Project",
                cx,
            );
        }
        if matches!(mode, Idea | Code | Issue) {
            self.field(
                "title",
                string(&source, "title"),
                if mode == Code {
                    "What should the tool improve?"
                } else {
                    "What should the team decide?"
                },
                cx,
            );
        }
        if mode == Receipt {
            self.call(
                runner(RunnerAction::Receipt {
                    task: string(&source, "task").into(),
                }),
                Reply::Details,
                cx,
            );
        }
        if matches!(mode, Verify | Review | Launch | Receipt) {
            return "";
        }
        if source["origin"] == "outside" || source["plan_origin"] == "outside" {
            self.form.toggles.push("outside");
        }
        if mode == Plan && source["kind"] == "report" {
            self.form.toggles.push("report");
        }
        let body = match mode {
            Edit | Issue | Code => string(&source, "body"),
            Plan => string(&source, "plan"),
            _ => "",
        };
        self.field(
            "body",
            body,
            match mode {
                Plan => "Describe the steps or give the complete report prompt…",
                Idea => "Explain the idea and the decision you need…",
                Code => "Describe the change, scope and checks…",
                _ => "What should everyone know?",
            },
            cx,
        );
        if matches!(mode, Idea | Code | Issue) {
            "title"
        } else {
            "body"
        }
    }
    pub(super) fn submit_group(&self, mode: GroupForm, cx: &App) -> Result<Command> {
        let f = &self.form;
        let p = &f.extra;
        let mut a = if mode == Plan { record(p) } else { json!({}) };
        a["key"] = json!(f.key);
        a["origin"] = json!(if f.has("outside") {
            "outside"
        } else {
            "internal"
        });
        if !matches!(mode, Verify | Launch) {
            a["body"] = json!(f.get("body", cx));
            ensure!(a["body"] != "", "Add some text first.");
        }
        if matches!(mode, Note | Idea | Code | Issue) {
            a["project"] = json!(f.get("project", cx));
        }
        let operation = match mode {
            Note => "notes.write",
            Edit | Verify => {
                a["id"] = p["id"].clone();
                a["version"] = p["version"].clone();
                if mode == Edit {
                    "notes.write"
                } else {
                    "notes.promote"
                }
            }
            Issue => {
                a["title"] = json!(f.get("title", cx));
                for key in ["kind", "priority", "state"] {
                    a[key] = json!(f.val(key));
                }
                a["id"] = p["id"].clone();
                a["version"] = p["version"].clone();
                "backlog.write"
            }
            Code => {
                if f.id.starts_with("review:") {
                    a["review_of"] = p["id"].clone();
                }
                if f.id.starts_with("backlog:") {
                    a["backlog"] = p["id"].clone();
                }
                a["title"] = json!(f.get("title", cx));
                a["tool"] = json!(f.val("tool"));
                if f.has("t3") || f.id.starts_with("follow:") {
                    a["via"] = json!("t3");
                    a["model"] = json!(f.get("model", cx));
                    ensure!(a["model"] != "", "Enter the model ID from T3 Code");
                    if f.id.starts_with("follow:") {
                        a["follow_up"] = p["id"].clone();
                    } else if f.has("create_repo") {
                        a["new_repo"] = json!(f.get("new_repo", cx));
                        ensure!(a["new_repo"] != "", "Give the new project a folder name");
                    }
                }
                "sessions.request"
            }
            Idea => {
                a["title"] = json!(f.get("title", cx));
                "proposals.create"
            }
            Plan => {
                a["kind"] = json!(if f.has("report") {
                    "report"
                } else {
                    "discussion"
                });
                "plans.submit"
            }
            Launch => {
                return Ok(runner(RunnerAction::Approve {
                    task: string(p, "task").into(),
                    base_sha: string(p, "base_sha").into(),
                    spec_hash: string(p, "spec_hash").into(),
                }));
            }
            Changes | Review | Receipt => anyhow::bail!("Choose an action"),
        };
        Ok(command(operation, a))
    }
    pub(super) fn group_link(
        &self,
        text: &'static str,
        key: &str,
        msg: Msg,
        cx: &Context<Self>,
    ) -> Stateful<Div> {
        self.hit(format!("{text}-{key}"), msg, cx)
            .py(px(5.))
            .px(px(9.))
            .child(strong(text, self.ink.accent, 13.))
    }
    pub(super) fn group_view(&self, wide: bool, w: &Window, cx: &Context<Self>) -> Div {
        let k = self.ink;
        if self.workspace != "local" {
            return blank(
                "Group chat is in Personal",
                "Switch workspaces to talk to your assistants.",
                k,
            );
        }
        let g = self.group_data();
        let mut people = row().flex_wrap().gap(px(7.)).pb(px(19.));
        let mut count = 0;
        for c in list(&self.data, "connections") {
            if c["mode"] == "manual"
                || !c["revoked"].is_null()
                || grant_status(c, "messages") == "Restricted"
                || c["expires"]
                    .as_i64()
                    .is_some_and(|t| t <= Utc::now().timestamp_millis())
            {
                continue;
            }
            let id = string(c, "agent");
            if find(&self.data, "agents", id)["enabled"] != 1 {
                continue;
            }
            count += 1;
            people = people.child(
                self.hit(format!("room-member-{id}"), open(Sheet::Contact, id), cx)
                    .rounded_full()
                    .border_1()
                    .border_color(rgb(k.rule))
                    .gap(px(7.))
                    .px(px(12.))
                    .py(px(7.))
                    .child(logo(string(c, "platform"), k, 17.))
                    .child(
                        strong(name(&self.data, id), k.text, 13.)
                            .max_w(px(170.))
                            .truncate(),
                    ),
            );
        }
        people = people.child(self.group_link(
            if count == 0 {
                "Add assistants"
            } else {
                "Manage access"
            },
            "members",
            Msg::Go(Page::Agents),
            cx,
        ));
        if matches!(self.filter, "Backlog" | "Digest") {
            return self.improvements_view(people, cx);
        }
        let (key, button, action, empty, detail) = match self.filter {
            "Activity" => (
                "entries",
                "Write a message",
                Msg::Chat(chat::Action::Write),
                "No activity yet",
                "Posts, note revisions and individual votes appear here.",
            ),
            "Shared notes" => (
                "notes",
                "New note",
                show(Note, ""),
                "Start a shared notebook",
                "Everyone in the room can edit. You decide which revisions enter the vault.",
            ),
            "Proposals" => (
                "proposals",
                "New proposal",
                show(Idea, ""),
                "No proposals yet",
                "Ask for a decision. Two other assistants must agree within 24 hours.",
            ),
            _ => return self.chat_view(people, count, wide, w, cx),
        };
        let mut view = col()
            .child(self.heading(
                "Group chat",
                "Shared with all assistants that have Messages access.",
                Some(("Direct messages", Msg::Go(Page::Inbox))),
                cx,
            ))
            .child(people)
            .child(
                row()
                    .justify_between()
                    .flex_wrap()
                    .gap(px(8.))
                    .pb(px(14.))
                    .child(self.tabs(TABS, cx))
                    .child(self.btn(button, action, true, cx)),
            );
        if self.group_page.is_some() {
            view = view.child(
                row()
                    .justify_between()
                    .child(label("Earlier activity", k.muted, 14.))
                    .child(self.btn("Back to latest", Msg::OlderGroup(0), false, cx)),
            );
        }
        let items = list(g, key);
        if items.is_empty() {
            view = view.child(blank(empty, detail, k));
        }
        for item in items {
            let author = string(item, "name");
            let id = string(item, "id");
            let kind = string(item, "kind");
            let seq = item["seq"].to_string();
            let mut meta = row()
                .gap(px(10.))
                .flex_wrap()
                .child(strong(
                    if item["actor"] == "user"
                        || item["editor"] == "user"
                        || item["proposer"] == "user"
                    {
                        "You"
                    } else {
                        author
                    }
                    .to_owned(),
                    k.text,
                    14.,
                ))
                .child(
                    label(string(item, "project").to_owned(), k.soft, 12.)
                        .bg(rgb(k.active))
                        .rounded(px(6.))
                        .px(px(7.))
                        .py(px(2.)),
                )
                .child(label(
                    when(
                        &item[if key == "entries" {
                            "time"
                        } else if key == "notes" {
                            "updated"
                        } else {
                            "created"
                        }],
                    ),
                    k.muted,
                    13.,
                ));
            if item["origin"] == "outside" || item["plan_origin"] == "outside" {
                meta = meta.child(strong("Outside source", k.accent, 12.));
            }
            let mut line = col().flex_1().gap(px(6.)).child(meta);
            match key {
                "entries" => {
                    if let Some(quote) = item["quoted"].as_str() {
                        line = line.child(
                            label(quote.to_owned(), k.muted, 14.)
                                .border_l_2()
                                .border_color(rgb(k.rule))
                                .pl(px(10.))
                                .truncate(),
                        );
                    }
                    if kind != "post" {
                        line = line.child(strong(
                            match kind {
                                "backlog" => "Backlog",
                                "vote" => "Vote",
                                "proposal" => "New proposal",
                                "plan" => "New plan",
                                "note" => "Shared note",
                                "verified" => "Vault",
                                "result" => "Run result",
                                _ => "Update",
                            },
                            k.accent,
                            13.,
                        ));
                    }
                    line = line.child(label(string(item, "body").to_owned(), k.text, 15.));
                    let mut actions = row().child(self.group_link(
                        "Reply",
                        &seq,
                        Msg::Chat(chat::Action::Reply(item.clone())),
                        cx,
                    ));
                    let subject = string(item, "subject");
                    if matches!(kind, "proposal" | "plan" | "vote" | "result") {
                        actions = actions.child(self.group_link(
                            "View proposal",
                            &seq,
                            show(Review, subject),
                            cx,
                        ));
                    }
                    line = line.child(actions);
                }
                "notes" => {
                    line = line.child(label(string(item, "body").to_owned(), k.text, 16.));
                    let mut actions = row().flex_wrap().gap(px(8.)).child(label(
                        format!(
                            "Version {}  ·  Started by {}",
                            item["version"],
                            string(item, "author_name")
                        ),
                        k.muted,
                        13.,
                    ));
                    if item["promoted"].is_null() {
                        actions = actions
                            .child(self.group_link("Edit", id, show(Edit, id), cx))
                            .child(self.group_link("Verify for vault", id, show(Verify, id), cx));
                    } else {
                        actions = actions.child(strong("Verified", k.green, 13.));
                    }
                    line = line.child(actions);
                }
                _ => {
                    let status = if item["tool"].is_string() {
                        string(item, "session_state")
                    } else {
                        review_state(item)
                    };
                    line = line
                        .child(strong(string(item, "title").to_owned(), k.text, 18.))
                        .child(label(string(item, "body").to_owned(), k.soft, 15.).truncate())
                        .child(
                            row()
                                .gap(px(10.))
                                .flex_wrap()
                                .child(strong(
                                    format!("{}  ·  {}", round(item), status),
                                    if status == "passed" {
                                        k.green
                                    } else {
                                        k.accent
                                    },
                                    14.,
                                ))
                                .child(label(
                                    format!("{} of 2 yes", item["yes_count"]),
                                    k.soft,
                                    14.,
                                ))
                                .when(status == "open", |d| {
                                    d.child(label(
                                        format!("Closes {}", when(&item["deadline"])),
                                        k.muted,
                                        13.,
                                    ))
                                })
                                .when_some(item["job_state"].as_str(), |d, s| {
                                    d.child(label(s.replace('_', " "), k.soft, 14.))
                                })
                                .child(self.group_link("Review", id, show(Review, id), cx)),
                        );
                }
            }
            let actor = string(
                item,
                match key {
                    "notes" => "editor",
                    "proposals" => "proposer",
                    _ => "actor",
                },
            );
            let platform = string(find(&self.data, "connections", actor), "platform");
            view = view.child(
                row()
                    .items_start()
                    .gap(px(14.))
                    .py(px(18.))
                    .border_t_1()
                    .border_color(rgb(k.rule))
                    .when(wide, |d| {
                        d.child(if platform.is_empty() {
                            initials(author, k)
                        } else {
                            logo(platform, k, 29.)
                        })
                    })
                    .child(line),
            );
        }
        if items.len() == 40
            && let Some(before) = items.last().and_then(|x| x["seq"].as_i64())
        {
            view = view.child(row().justify_center().child(self.btn(
                "Earlier activity",
                Msg::OlderGroup(before),
                false,
                cx,
            )));
        }
        view
    }

    pub(super) fn group_body(&self, mode: GroupForm, cx: &Context<Self>) -> Div {
        let k = self.ink;
        let f = &self.form;
        let p = &f.extra;
        let mut v = col().gap(px(15.));
        match mode{
            Receipt=>return v.child(strong(string(p,"header").to_owned(),k.text,16.))
                .child(label(string(&p["evidence"],"secret_scan").to_owned(),k.soft,14.))
                .child(label(string(&p["evidence"],"diff").to_owned(),k.text,14.))
                .child(label(format!("{} ms  ·  {} cents",p["evidence"]["elapsed_ms"],p["evidence"]["spend_cents"]),k.soft,14.))
                .child(self.btn("Copy full receipt",Msg::Copy(p.to_string()),false,cx)),
            Review=>return self.review_group(p,cx),
            Changes=>return self.changes_view(p,cx),
            Issue=>v=v.child(self.issue_fields(cx)),
            Launch=>{
                let spec:Value=serde_json::from_str(string(p,"spec")).unwrap_or_default();
                v=v.child(strong("This queues one attempt immediately.",k.accent,16.))
                    .child(label("Only the disposable README is available. No network or credentials. Unsupported platforms refuse execution. Approval lasts 24 hours.",k.soft,14.))
                    .child(strong(string(p,"title").to_owned(),k.text,16.))
                    .child(label(string(p,"plan").to_owned(),k.text,15.));
                for (key,val) in [("Commit",string(p,"base_sha")),("Plan hash",string(p,"hash")),("Job hash",string(p,"spec_hash")),("Repository",string(&spec,"repo")),("Executable",string(&spec,"executable")),("Executable hash",string(&spec,"binary_hash"))]{
                    v=v.child(col().gap(px(4.)).child(strong(key,k.soft,13.)).child(label(if val.is_empty(){"Missing pin · launch will be refused".into()}else{val.to_owned()},k.text,14.)));
                }
                return v.child(label("claude -p  ·  30 seconds  ·  10 CPU seconds  ·  512 MiB  ·  report.md",k.soft,14.));
            }
            Verify=>return v.child(label(format!("{}  ·  Version {}  ·  {}",string(p,"project"),p["version"],string(p,"name")),k.soft,14.))
                .child(label(string(p,"body").to_owned(),k.text,16.))
                .child(strong("Save this exact text as a verified fact for everyone with shared vault access? This locks the note.",k.accent,14.)),

            Code if f.id.starts_with("follow:")=>{
                v=v.child(strong(format!("Continue in T3 Code  ·  {}",string(p,"t3_model")),k.text,16.))
                .child(label("Send the next prompt to the original project and thread after review.",k.soft,14.));
            }
            Code=>{
                if !f.id.starts_with("review:"){
                    v=v.child(self.check("t3","Run through T3 Code",cx));
                }
                let mut options=row().flex_wrap().gap(px(6.));
                for tool in ["claude","codex","antigravity"]{
                    if f.id.starts_with("review:") && p["tool"]==tool{continue;}
                    let title=if f.has("t3") && tool=="antigravity"{"Gemini via Antigravity"}else{coding::name(tool)};
                    options=options.child(self.btn(title,Msg::Select("tool",tool.into()),f.val("tool")==tool,cx));
                }
                v=v.child(options);
                if f.has("t3"){
                    v=v.child(self.input("model","T3 model ID",cx))
                        .child(self.check("create_repo","Create a Git repository in the Obsidian vault",cx));
                    if f.has("create_repo"){
                        v=v.child(self.input("new_repo","Folder inside Projects",cx));
                    }else{
                        v=v.child(label("Choose a Git project at review. T3 will work in a separate copy of its last commit.",k.soft,14.));
                    }
                } else {
                    v=v.child(label(if f.id.starts_with("review:"){"The second tool gets its own copy of the changes after you approve the files and prompt."}else{"The owner reviews the prompt, picks a Git project and opens a separate copy. Everyone can see the project label."},k.soft,14.));
                }
            }
            Plan=>v=v.child(strong(string(p,"title").to_owned(),k.text,16.)).child(label("A new revision starts a fresh vote. Only the owner can authorize a report.",k.soft,14.)),
            _=>{}
        }
        v = v
            .when(!f.id.starts_with("follow:"), |d| {
                d.child(self.input("project", "Project", cx))
            })
            .child(self.input(
                "title",
                if mode == Issue {
                    "Summary"
                } else {
                    "Proposal title"
                },
                cx,
            ))
            .child(self.input(
                "body",
                match mode {
                    Issue => "Details and how to verify",
                    Idea => "What should change?",
                    Code => "Prompt for the coding tool",
                    Plan => "Plan or full report prompt",

                    _ => "Note",
                },
                cx,
            ))
            .child(self.check("outside", "Includes material from an outside source", cx));
        if mode == Plan {
            v = v.child(self.check(
                "report",
                "Request a read-only report on the disposable fixture",
                cx,
            ));
        }
        v.child(label("Everyone with Messages access can read this. Keep secrets and private client details out.",k.muted,14.))
    }

    fn review_group(&self, p: &Value, cx: &Context<Self>) -> Div {
        let k = self.ink;
        let id = string(p, "id");
        let state = review_state(p);
        let mut v = col()
            .gap(px(13.))
            .child(label(
                format!(
                    "{}  ·  Proposed by {}",
                    string(p, "project"),
                    string(p, "name")
                ),
                k.muted,
                14.,
            ))
            .child(strong(string(p, "title").to_owned(), k.text, 20.))
            .child(label(string(p, "body").to_owned(), k.soft, 15.));
        if p["origin"] == "outside" || p["plan_origin"] == "outside" {
            v = v.child(strong(
                "Includes outside content. Verify before using.",
                k.accent,
                14.,
            ));
        }
        if p["revision"] != 0 {
            v = v
                .child(section(round(p), k))
                .child(label(string(p, "plan").to_owned(), k.text, 15.))
                .child(label(
                    if p["kind"] == "report" {
                        "Read-only fixture report · Owner approval required"
                    } else {
                        "Discussion only · No execution"
                    },
                    k.soft,
                    14.,
                ))
                .child(self.group_link(
                    "Copy plan hash",
                    id,
                    Msg::Copy(string(p, "hash").into()),
                    cx,
                ));
        }
        v = v.child(section(
            format!(
                "{}  ·  {} of 2 peer approvals  ·  {state}",
                round(p),
                p["yes_count"]
            ),
            k,
        ));
        for b in list(p, "ballots") {
            v = v.child(
                row()
                    .gap(px(12.))
                    .child(strong(string(b, "name").to_owned(), k.text, 14.))
                    .child(strong(
                        string(b, "choice").to_owned(),
                        if b["choice"] == "yes" { k.green } else { k.red },
                        14.,
                    ))
                    .child(label(string(b, "reason").to_owned(), k.soft, 14.).flex_1())
                    .child(label(when(&b["time"]), k.muted, 12.)),
            );
        }
        let pending = (p["job_state"].is_null() || p["job_state"] == "waiting_for_approval")
            && (p["tool"].is_null()
                || matches!(string(p, "session_state"), "requested" | "prepared"));
        if p["revision"].as_i64().unwrap_or_default() > 0 && !list(p, "votes").is_empty() {
            v = v.child(self.btn(
                if self.form.expanded == Some("history") {
                    "Hide earlier reviews"
                } else {
                    "Earlier reviews"
                },
                Msg::Expand("history"),
                false,
                cx,
            ));
            if self.form.expanded == Some("history") {
                for plan in list(p, "history")
                    .iter()
                    .filter(|l| l["revision"] != p["revision"])
                {
                    v = v.child(strong(round(plan), k.text, 14.)).child(label(
                        string(plan, "body").to_owned(),
                        k.soft,
                        14.,
                    ));
                }
                for b in list(p, "votes")
                    .iter()
                    .filter(|b| b["revision"] != p["revision"])
                {
                    let target = if b["revision"] == 0 {
                        "Idea".to_owned()
                    } else {
                        format!("Plan {}", b["revision"])
                    };
                    v = v.child(label(
                        format!(
                            "{target}  ·  {} voted {}  ·  {}  {}",
                            string(b, "name"),
                            string(b, "choice"),
                            when(&b["time"]),
                            string(b, "reason")
                        ),
                        k.soft,
                        14.,
                    ));
                }
            }
        }
        if state == "open" && pending {
            v=v.child(label(format!("Voting closes {}. Only two other assistants can pass this review. Your vote is advisory.",when(&p["deadline"])),k.soft,14.));
            if p["proposer"] != "user" && !list(p, "ballots").iter().any(|b| b["voter"] == "user") {
                let vote = |choice: &str| Msg::Run(ballot(p, choice));
                v = v.child(
                    row()
                        .gap(px(9.))
                        .child(self.btn("Vote yes", vote("yes"), false, cx))
                        .child(self.btn("Vote no", vote("no"), false, cx)),
                );
            }
        }
        if p["tool"].is_string() {
            return v.child(self.session_controls(p, cx));
        }
        if p["proposer"] == "user" && (state == "passed" || p["revision"] != 0) && pending {
            v = v.child(row().child(self.btn(
                if p["revision"] == 0 {
                    "Write plan"
                } else {
                    "Revise plan"
                },
                show(Plan, id),
                true,
                cx,
            )));
        } else if p["revision"] == 0 && state == "passed" {
            v = v.child(label(
                format!("{} can now submit a plan.", string(p, "name")),
                k.green,
                14.,
            ));
        }
        if p["kind"] == "report" {
            v = v.child(section("Owner controls", k));
            if !p["receipt"].is_null() {
                v = v.child(self.btn("View receipt", show(Receipt, id), false, cx));
            } else if !pending {
                v = v.child(strong(string(p, "job_state").to_owned(), k.soft, 15.));
            } else if matches!(state, "open" | "passed") {
                if self.data["group"]["enabled"] != true {
                    v=v.child(label("Runner off. Use engram runner enable for a refusal test, or pin a supported offline executable in the CLI.",k.soft,14.))
                        .child(self.btn("Enable without a pin",Msg::Run(runner(RunnerAction::Enable{executable:None,sha256:None})),false,cx));
                } else if p["task"].is_null() {
                    v=v.child(label("Prepare a disposable checkout to inspect the commit and job hash. This does not start a process in the sandbox.",k.soft,14.))
                        .child(self.btn("Prepare report",Msg::Run(runner(RunnerAction::PreparePlan{plan_hash:string(p,"hash").into()})),false,cx));
                } else {
                    v = v.child(self.btn("Review launch", show(Launch, id), false, cx));
                }
            }
            if self.data["group"]["enabled"] == true {
                v = v.child(self.btn(
                    "Stop all runner jobs and disable",
                    Msg::Run(runner(RunnerAction::StopAll)),
                    false,
                    cx,
                ));
            }
        }
        v
    }
}

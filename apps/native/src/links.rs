//! Owner controls for the local T3 bridge and an external Obsidian vault.
use super::*;
use LinkSheet::*;
use anyhow::{Result, ensure};
use serde_json::json;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum LinkSheet {
    T3,
    Access,
    New,
    Canvas,
    Edit,
    Export,
    Folder,
    Move,
    MoveFolder,
    Trash,
    EmptyFolder,
    Search,
}
impl LinkSheet {
    pub(super) fn title(self) -> &'static str {
        match self {
            T3 => "T3 Code",
            Access => "Obsidian access",
            New => "New note",
            Canvas => "New Obsidian canvas",
            Edit => "Edit file",
            Export => "Save to Obsidian",
            Folder => "New folder",
            Move | MoveFolder => "Rename or move",
            Trash => "Move to trash",
            EmptyFolder => "Remove empty folder",
            Search => "Search Obsidian",
        }
    }
    pub(super) fn submit(self) -> Option<&'static str> {
        Some(match self {
            T3 | Access => return None,
            New | Export | Canvas => "Create file",
            Edit => "Save changes",
            Folder => "Create folder",
            Move | MoveFolder => "Move",
            Trash => "Move to trash",
            EmptyFolder => "Remove folder",
            Search => "Search",
        })
    }
}
pub(super) fn cmd(operation: &str, body: Value) -> Command {
    Command::Integration {
        operation: operation.into(),
        body: body.to_string(),
    }
}
fn show(mode: LinkSheet, path: &str) -> Msg {
    open(Sheet::Link(mode), path)
}
fn visit(path: &str) -> Msg {
    Msg::Browse(path.into(), String::new(), 0)
}

impl Ui {
    pub(super) fn browse(
        &mut self,
        path: String,
        query: String,
        offset: u64,
        cx: &mut Context<Self>,
    ) {
        let op = if query.is_empty() {
            "obsidian.list"
        } else {
            "obsidian.search"
        };
        self.call(
            cmd(op, json!({"path":path,"query":query,"offset":offset})),
            Reply::Browse,
            cx,
        );
    }
    pub(super) fn pick_obsidian(&mut self, cx: &mut Context<Self>) {
        let req = cx.prompt_for_paths(PathPromptOptions {
            files: false,
            directories: true,
            multiple: false,
            prompt: Some("Choose Obsidian vault".into()),
        });
        let epoch = self.form_epoch;
        cx.spawn(async move |this, cx| {
            let choice = req.await;
            let _ = this.update(cx, |ui, cx| {
                if ui.form_epoch != epoch || ui.workspace != "local" || ui.busy {
                    return;
                }
                match choice {
                    Ok(Ok(Some(files))) => {
                        if let Some(path) = files.first() {
                            ui.browser = Value::Null;
                            ui.call(
                                cmd("obsidian.connect", json!({"path":path})),
                                Reply::Access,
                                cx,
                            );
                        }
                    }
                    Ok(Ok(None)) => {}
                    _ => ui.error = "Could not select a folder".into(),
                }
                cx.notify();
            });
        })
        .detach();
    }
    pub(super) fn open_link(
        &mut self,
        mode: LinkSheet,
        id: &str,
        cx: &mut Context<Self>,
    ) -> &'static str {
        match mode {
            T3 | Access | EmptyFolder => "",
            Search => {
                self.field("query", "", "Title or note text", cx);
                "query"
            }
            Edit | Move | Trash | MoveFolder => {
                if matches!(mode, Move | MoveFolder) {
                    self.field("path", id, "New path", cx);
                }
                if mode != MoveFolder {
                    self.call(cmd("obsidian.read", json!({"path":id})), Reply::ObRead, cx);
                }
                if matches!(mode, Move | MoveFolder) {
                    "path"
                } else {
                    ""
                }
            }
            Canvas => {
                let prefix = if id.is_empty() {
                    String::new()
                } else {
                    format!("{id}/")
                };
                self.field("path", &format!("{prefix}Map.canvas"), "Map.canvas", cx);
                self.form.extra = canvas(&self.browser);
                "path"
            }
            New | Folder | Export => {
                let prefix = if mode == Export || id.is_empty() {
                    String::new()
                } else {
                    format!("{id}/")
                };
                self.field(
                    "path",
                    &prefix,
                    if mode == Folder {
                        "Projects"
                    } else {
                        "My note.md"
                    },
                    cx,
                );
                if mode != Folder {
                    let text = if mode == Export {
                        string(find(&self.data, "memory", id), "content").to_owned()
                    } else {
                        String::new()
                    };
                    self.field("body", &text, "Write Markdown here…", cx);
                }
                "path"
            }
        }
    }
    pub(super) fn submit_link(&self, mode: LinkSheet, cx: &App) -> Result<(Command, Reply)> {
        let f = &self.form;
        let id = &f.id;
        let path = f.get("path", cx);
        let hash = &f.extra["hash"];
        let mut args = json!({"path":id,"expected":hash});
        let op = match mode {
            T3 | Access => anyhow::bail!("Choose an action"),
            Search => {
                return Ok((
                    cmd(
                        "obsidian.search",
                        json!({"path":id,"query":f.get("query",cx)}),
                    ),
                    Reply::Browse,
                ));
            }
            Canvas => {
                ensure!(
                    path.to_lowercase().ends_with(".canvas"),
                    "Choose a .canvas file"
                );
                args = json!({"path":path,"mode":"create","content":f.extra.to_string()});
                "obsidian.write"
            }
            New | Export | Edit => {
                let file = if mode == Edit {
                    id.clone()
                } else if !path.to_lowercase().ends_with(".md")
                    && !path.to_lowercase().ends_with(".canvas")
                {
                    format!("{path}.md")
                } else {
                    path
                };
                let body = f
                    .fields
                    .get("body")
                    .ok_or_else(|| anyhow::anyhow!("Read the file first"))?
                    .read(cx)
                    .content
                    .to_string();
                args["path"] = json!(file);
                args["mode"] = json!(if mode == Edit { "replace" } else { "create" });
                args["content"] = json!(body);
                "obsidian.write"
            }
            Folder => {
                args = json!({"action":"mkdir","path":path});
                "obsidian.manage"
            }
            Move | MoveFolder | Trash | EmptyFolder => {
                args["action"] = json!(match mode {
                    Move => "move",
                    MoveFolder => "move_folder",
                    Trash => "trash",
                    _ => "remove_empty_folder",
                });
                args["to"] = json!(path);
                "obsidian.manage"
            }
        };
        let command = cmd(op, args);
        ensure!(
            serde_json::to_vec(&command)?.len() < 60000,
            "This file is too large for the editor. Edit it in Obsidian."
        );
        Ok((command, Reply::ObSave))
    }
    pub(super) fn link_body(&self, mode: LinkSheet, cx: &Context<Self>) -> Div {
        let k = self.ink;
        let settings = &self.data["integrations"];
        let mut v = col().gap(px(14.));
        let call = |op| Msg::Run(cmd(op, json!({})));
        match mode{
            T3=>{
                let on=settings["t3"].is_string();
                return v.child(strong(if on{"T3 Code is connected"}else{"Connect your local T3 sessions"},k.text,19.))
                  .child(label("In Group chat → Coding session, choose Run through T3 Code. Review the model and prompt before starting each turn. Assistants can request the same flow with engram_t3_request. Keep T3 open to track progress.",k.text,15.))
                  .child(label("T3 sessions share one assistant in Engram, with access to messages, group chat, proposals and the backlog. Obsidian access is separate.",k.soft,15.))
                  .child(label("Engram adds a local MCP command in T3 Settings → Tools. The key stays in your operating system credential store. Start a new T3 session after connecting or repairing.",k.soft,14.))
                  .child(row().flex_wrap().gap(px(10.)).child(self.btn(if on{"Repair connection"}else{"Connect T3 Code"},call("t3.connect"),true,cx))
                    .when(on,|d|d.child(self.btn("Disconnect",call("t3.disconnect"),false,cx))));
            },
            Access=>{
                v=v.child(label("Choose an existing Obsidian vault containing .obsidian. Engram keeps its own database separate. Changing the folder clears assistant access.",k.soft,14.));
                let Some(path)=settings["path"].as_str() else{return v.child(self.btn("Choose Obsidian vault",Msg::PickObsidian,true,cx))};
                v=v.child(strong(path.to_owned(),k.text,15.)).child(row().gap(px(8.)).child(self.btn("Change folder",Msg::PickObsidian,false,cx)).child(self.btn("Disconnect vault",call("obsidian.disconnect"),false,cx)))
                  .child(section("Assistant access",k)).child(label("Read allows searches and file contents. Write also allows edits, moves and trash. Connected services can receive note contents when their agents use these tools.",k.soft,14.));
                for c in list(&self.data,"connections"){
                    if c["mode"]=="manual"||!c["revoked"].is_null(){continue}
                    let id=string(c,"agent");
                    let access=list(settings,"access").iter().find(|v|v["agent"]==id).map_or("off",|v|string(v,"level"));
                    let mut line=row().gap(px(5.)).child(strong(name(&self.data,id),k.text,14.).flex_1().truncate());
                    for (value,title) in [("off","Off"),("read","Read"),("write","Write")]{
                        let active=access==value;
                        line=line.child(self.hit(format!("obsidian-{id}-{value}"),Msg::Access(id.into(),value.into()),cx).px(px(12.)).py(px(8.)).when(active,|e|e.bg(rgb(k.active))).child(strong(title,if active{k.accent}else{k.muted},14.)));
                    }
                    v=v.child(line);
                }
                return v;
            }
            Search=>return v.child(self.input("query","Find notes in this folder and its subfolders",cx)),
            Move|MoveFolder=>return v.child(self.input("path","New path within the vault",cx)).child(label("The destination folder must already exist. Check links in Obsidian after moving.",k.soft,14.)),
            EmptyFolder|Trash=>return v.child(strong(self.form.id.clone(),k.text,16.)).child(label(if mode==Trash{"The previous file is preserved in .trash in your Obsidian vault."}else{"Only empty folders can be removed."},k.soft,14.)),
            Folder=>return v.child(self.input("path","Folder path",cx)).child(label("Use / to create nested folders.",k.soft,14.)),
            Edit=>v=v.child(strong(self.form.id.clone(),k.text,15.)),
            Canvas=>return v.child(self.input("path","Canvas filename",cx))
                .child(label(format!("Create a board from {} Markdown notes on this page. Open it in Obsidian to arrange cards and draw connections.",list(&self.form.extra,"nodes").len().saturating_sub(1)),k.soft,14.)),
            New|Export=>v=v.child(self.input("path","File path from the vault root",cx))
        }
        v.child(self.input("body","Contents",cx)).child(label("Use [[Note name]] to connect notes in Graph view. For a .canvas file, enter Canvas JSON. Assistants with vault access can read this file.",k.muted,14.))
    }
    pub(super) fn obsidian_view(&self, cx: &Context<Self>) -> Div {
        let k = self.ink;
        let data = &self.browser;
        let folder = string(data, "path");
        let mut view = col().gap(px(12.));
        let Some(root) = self.data["integrations"]["path"].as_str() else {
            return view
                .child(strong("Connect an Obsidian vault", k.text, 21.))
                .child(label(
                    "Read, write and link Markdown notes in your own folder.",
                    k.soft,
                    15.,
                ))
                .child(self.btn("Set up Obsidian", show(Access, ""), true, cx));
        };
        let mut actions = row()
            .flex_wrap()
            .gap(px(8.))
            .child(self.btn("New note", show(New, folder), true, cx))
            .child(self.btn("New folder", show(Folder, folder), false, cx))
            .child(self.btn("New canvas", show(Canvas, folder), false, cx))
            .child(self.btn("Find", show(Search, folder), false, cx))
            .child(self.btn("Vault access", show(Access, ""), false, cx));
        if data.is_null() {
            actions = actions.child(self.btn("Load files", visit(""), false, cx));
        }
        view = view.child(actions);
        let mut trail = row().flex_wrap().gap(px(6.));
        if !folder.is_empty() {
            trail = trail.child(self.group_link(
                "Up",
                "obs",
                visit(folder.rsplit_once('/').map_or("", |v| v.0)),
                cx,
            ));
        }
        view = view.child(
            trail
                .child(
                    strong(
                        if folder.is_empty() { root } else { folder }.to_owned(),
                        k.soft,
                        14.,
                    )
                    .flex_1(),
                )
                .child(self.group_link(
                    if data["query"].is_string() {
                        "Clear search"
                    } else {
                        "Refresh"
                    },
                    "obs",
                    visit(folder),
                    cx,
                )),
        );
        if let Some(query) = data["query"].as_str() {
            view = view.child(label(
                format!("{} matches for “{query}”", data["total"]),
                k.soft,
                14.,
            ));
        }
        if data["total"] == 0 {
            view = view.child(label("No notes or folders here.", k.muted, 15.));
        }
        for item in list(data, "items") {
            let file = string(item, "path");
            let dir = item["kind"] == "folder";
            let title = if data["query"].is_string() {
                file
            } else {
                file.rsplit('/').next().unwrap_or(file)
            };
            view = view.child(
                row()
                    .gap(px(10.))
                    .border_t_1()
                    .border_color(rgb(k.rule))
                    .pt(px(9.))
                    .child(
                        self.hit(
                            format!("browse-{file}"),
                            if dir { visit(file) } else { show(Edit, file) },
                            cx,
                        )
                        .flex_1()
                        .min_w_0()
                        .py(px(9.))
                        .gap(px(12.))
                        .child(icon(
                            if dir { "folder" } else { "book-open" },
                            17.,
                            if dir { k.accent } else { k.soft },
                        ))
                        .child(strong(title.to_owned(), k.text, 15.).truncate()),
                    )
                    .when(!dir, |r| {
                        r.child(self.group_link(
                            "Open in Obsidian",
                            file,
                            Msg::InObsidian(file.into()),
                            cx,
                        ))
                    })
                    .child(self.group_link(
                        "Move",
                        file,
                        show(if dir { MoveFolder } else { Move }, file),
                        cx,
                    ))
                    .child(self.group_link(
                        if dir { "Remove" } else { "Trash" },
                        file,
                        show(if dir { EmptyFolder } else { Trash }, file),
                        cx,
                    )),
            );
            if !string(item, "preview").is_empty() {
                view =
                    view.child(label(string(item, "preview").to_owned(), k.muted, 13.).truncate());
            }
        }
        if let Some(offset) = data["next"].as_u64() {
            view = view.child(self.btn(
                "Next page",
                Msg::Browse(folder.into(), string(data, "query").into(), offset),
                false,
                cx,
            ));
        }
        if data["skipped"].as_u64().unwrap_or(0) > 0 {
            view = view.child(label(
                "Some files were unreadable or too large. Try searching a smaller folder.",
                k.muted,
                13.,
            ));
        }
        view
    }
}

fn canvas(page: &Value) -> Value {
    let mut nodes = vec![
        json!({"id":"0000000000000000","type":"text","text":"# Engram\n\nConnect related notes on this board.","color":"2","x":0,"y":0,"width":320,"height":130}),
    ];
    let mut edges = vec![];
    for (i, v) in list(page, "items")
        .iter()
        .filter(|v| v["kind"] == "file" && string(v, "path").to_lowercase().ends_with(".md"))
        .enumerate()
    {
        let id = format!("{:016x}", i + 1);
        nodes.push(json!({"id":id,"type":"file","file":v["path"],"x":420+400*(i%4),"y":300*(i/4),"width":360,"height":240}));
        edges.push(json!({"id":format!("{:016x}",i+1000),"fromNode":"0000000000000000","fromSide":"right","toNode":id,"toSide":"left","toEnd":"none"}));
    }
    json!({"nodes":nodes,"edges":edges})
}

use super::*;
impl Ui {
    pub fn hit(&self, id: impl Into<SharedString>, msg: Msg, cx: &Context<Self>) -> Stateful<Div> {
        let id = id.into();
        let t = self.hover.value(&id);
        self.interactive(row(), id, msg, cx)
            .rounded(px(11.))
            .bg(rgb(self.ink.active).opacity(t * 0.83))
    }
    pub fn btn(&self, text: &str, msg: Msg, primary: bool, cx: &Context<Self>) -> Stateful<Div> {
        let k = self.ink;
        let id = format!("button-{text}");
        let t = self.hover.value(&id);
        let fill = if primary {
            rgb(k.accent).blend(rgb(if k.dark { 0xffffff } else { 0 }).opacity(0.17 * t))
        } else {
            rgb(k.side).blend(rgb(k.active).opacity(t))
        };
        self.interactive(row(), id, msg, cx)
            .flex_none()
            .h(px(38.))
            .px(px(17.))
            .rounded_full()
            .border_1()
            .border_color(if primary {
                fill
            } else {
                rgb(k.rule).blend(rgb(k.muted).opacity(0.6 * t))
            })
            .bg(fill)
            .child(strong(
                text.to_owned(),
                if primary { k.paper } else { k.text },
                14.,
            ))
    }
    pub fn small(&self, id: &'static str, msg: Msg, cx: &Context<Self>) -> Stateful<Div> {
        self.hit(id, msg, cx)
            .justify_center()
            .size(px(31.))
            .flex_none()
            .child(icon(id, 17., self.ink.soft))
    }
    fn rows(&self, key: &str) -> &[Value] {
        list(&self.data, key)
    }
    pub(super) fn heading(
        &self,
        title: &str,
        caption: &str,
        action: Option<(&str, Msg)>,
        cx: &Context<Self>,
    ) -> Div {
        let k = self.ink;
        row()
            .w_full()
            .pt(px(35.))
            .pb(px(24.))
            .justify_between()
            .gap(px(20.))
            .child(
                col()
                    .gap(px(6.))
                    .flex_1()
                    .child(display(title.to_owned(), k))
                    .child(label(caption.to_owned(), k.muted, 14.)),
            )
            .when_some(action, |d, (text, msg)| {
                d.child(self.btn(text, msg, false, cx))
            })
    }
    fn agents(&self, wide: bool, cx: &Context<Self>) -> Div {
        let k = self.ink;
        let people = self.rows("connections");
        if self.workspace == "demo" {
            return col()
                .child(blank(
                    "Demo uses simulated workers",
                    "Use your Personal workspace to connect an existing assistant.",
                    k,
                ))
                .child(row().justify_center().child(self.btn(
                    "Return to Personal",
                    Msg::Switch("local"),
                    true,
                    cx,
                )));
        }
        let mut view = col().child(self.heading(
            "Agents",
            "Connect an assistant and choose what it can share.",
            Some(("Local models", Msg::Go(Page::Workers))),
            cx,
        ));
        for (revoked, title) in [(false, "Your assistants"), (true, "Revoked access")] {
            let mut group = people
                .iter()
                .filter(|c| c["revoked"].is_null() != revoked)
                .peekable();
            if group.peek().is_none() {
                continue;
            }
            view = view.child(section(title, k));
            for c in group {
                let id = string(c, "agent");
                let status_text = health(c, Utc::now().timestamp_millis());
                view = view.child(
                    self.hit(format!("person-{id}"), open(Sheet::Contact, id), cx)
                        .h(px(66.))
                        .px(px(8.))
                        .gap(px(17.))
                        .child(logo(string(c, "platform"), k, 32.))
                        .child(
                            col()
                                .flex_1()
                                .child(strong(name(&self.data, id), k.text, 15.).truncate())
                                .child(label(
                                    match string(c, "mode") {
                                        "oauth" => "OAuth",
                                        "manual" => "Manual handoff",
                                        _ => "Bearer key",
                                    },
                                    k.muted,
                                    13.,
                                )),
                        )
                        .when(revoked, |d| d.child(strong("Reconnect", k.accent, 14.)))
                        .when(!revoked, |d| d.child(status(status_text, k)))
                        .child(icon("chevron-right", 15., k.muted)),
                );
            }
            view = view.child(div().h(px(22.)).flex_none());
        }
        view = view.child(section(
            if people.is_empty() {
                "Choose a service"
            } else {
                "Add another assistant"
            },
            k,
        ));
        for p in &PLATFORMS {
            let action = "Connect";
            view = view
                .child(
                    self.hit(p.id, open(Sheet::Pair, p.id), cx)
                        .h(px(75.))
                        .flex_none()
                        .px(px(9.))
                        .gap(px(19.))
                        .child(logo(p.id, k, 34.))
                        .child(
                            col()
                                .flex_1()
                                .gap(px(2.))
                                .child(strong(p.name, k.text, 16.))
                                .child(label(p.caption, k.muted, 13.)),
                        )
                        .when(wide, |d| d.child(label(p.method, k.muted, 13.).w(px(178.))))
                        .child(
                            row()
                                .gap(px(9.))
                                .w(px(88.))
                                .justify_end()
                                .child(strong(action, k.soft, 13.))
                                .child(icon("arrow-right", 15., k.muted)),
                        ),
                )
                .child(rule(k));
        }
        view.child(
            self.hit("local-link", Msg::Go(Page::Workers), cx)
                .mt(px(21.))
                .px(px(8.))
                .gap(px(12.))
                .h(px(38.))
                .child(icon("cpu", 16., k.muted))
                .child(label("Running your own model?", k.muted, 13.))
                .child(strong("Explore API workers", k.accent, 13.))
                .child(icon("arrow-up-right", 14., k.accent)),
        )
    }
    pub(super) fn tabs(&self, options: &[&'static str], cx: &Context<Self>) -> Div {
        let k = self.ink;
        let mut tabs = row().flex_wrap().gap(px(4.)).py(px(6.));
        for &tab in options {
            let selected = self.filter == tab;
            let t = self.hover.value(tab);
            tabs = tabs.child(
                self.hit(tab, Msg::Filter(tab), cx)
                    .h(px(36.))
                    .px(px(14.))
                    .rounded_full()
                    .when(selected, |d| {
                        d.bg(rgb(k.accent).opacity(if k.dark { 0.14 } else { 0.10 }))
                    })
                    .child(
                        strong(tab, if selected { k.accent } else { k.soft }, 14.)
                            .when(!selected, |d| {
                                d.text_color(rgb(k.soft).blend(rgb(k.text).opacity(t)))
                            }),
                    ),
            );
        }
        tabs
    }
    fn tasks(&self, wide: bool, cx: &Context<Self>) -> Div {
        let k = self.ink;
        let tasks = self.rows("tasks");
        let open_count = tasks.iter().filter(|t| t["finished"].is_null()).count();
        let mut view = col()
            .child(self.heading(
                "Tasks",
                &format!(
                    "{open_count} open   /   {} completed",
                    tasks.iter().filter(|t| t["status"] == "completed").count()
                ),
                None,
                cx,
            ))
            .child(self.tabs(
                &[
                    "All",
                    "Open",
                    "Running",
                    "Needs approval",
                    "Completed",
                    "Failed",
                ],
                cx,
            ));
        let mut shown = 0;
        for t in tasks {
            let s = state(string(t, "status"));
            if self.filter != "All"
                && self.filter != s
                && !(self.filter == "Open" && t["finished"].is_null())
            {
                continue;
            }
            shown += 1;
            let id = string(t, "id");
            let agent = name(&self.data, string(t, "agent"));
            let running = s == "Running";
            let selected = self.sheet == Some(Sheet::Task) && self.form.id == id;
            let progress = t["progress"].as_u64().unwrap_or_default().min(100);
            let summary = report(&t["report"]);
            let subtitle = if running {
                format!("{agent}   ·   {progress}%   ·   {}", string(t, "detail"))
            } else if !string(&summary, "summary").is_empty() {
                format!("{agent}   ·   {}", string(&summary, "summary"))
            } else {
                format!("{agent}   ·   {}", string(t, "detail"))
            };
            view = view
                .child(
                    self.hit(format!("task-{id}"), open(Sheet::Task, id), cx)
                        .h(px(72.))
                        .when(selected, |r| r.bg(rgb(k.active)))
                        .flex_none()
                        .px(px(9.))
                        .gap(px(15.))
                        .child(icon(
                            match s {
                                "Completed" => "circle-check",
                                "Running" => "circle-dot",
                                "Failed" => "x",
                                "Needs approval" => "shield-check",
                                "Blocked" => "lock",
                                _ => "circle",
                            },
                            18.,
                            k.status(s),
                        ))
                        .child(
                            col()
                                .flex_1()
                                .gap(px(2.))
                                .child(
                                    strong(string(t, "title").to_owned(), k.text, 15.).truncate(),
                                )
                                .child(label(subtitle, k.muted, 12.).truncate()),
                        )
                        .when(wide, |r| {
                            r.child(
                                label(
                                    match t["priority"].as_u64() {
                                        Some(1) => "Low",
                                        Some(3) => "High",
                                        _ => "Normal",
                                    },
                                    if t["priority"] == 3 {
                                        k.accent
                                    } else {
                                        k.muted
                                    },
                                    13.,
                                )
                                .w(px(60.)),
                            )
                        })
                        .when(running, |r| {
                            r.child(
                                div()
                                    .w(px(74.))
                                    .h(px(4.))
                                    .rounded_full()
                                    .bg(rgb(k.rule))
                                    .child(
                                        div()
                                            .w(relative(progress as f32 / 100.))
                                            .rounded_full()
                                            .h_full()
                                            .bg(rgb(k.green)),
                                    ),
                            )
                        })
                        .when(!selected, |r| {
                            r.child(label(s.to_owned(), k.status(s), 13.).w(px(106.)))
                        })
                        .when(wide, |d| {
                            d.child(
                                label(when(&t["updated"]), k.muted, 12.)
                                    .text_right()
                                    .w(px(110.)),
                            )
                        })
                        .child(icon(
                            "chevron-right",
                            15.,
                            if selected { k.accent } else { k.muted },
                        )),
                )
                .child(rule(k));
        }
        if shown == 0 {
            view = view.child(blank(
                "No tasks here",
                "Create a task or switch to a different view.",
                k,
            ));
        }
        view
    }

    fn inbox(&self, cx: &Context<Self>) -> Div {
        let k = self.ink;
        let filter = &self.agent_filter;
        let mut view = col()
            .child(self.heading(
                "Messages",
                "Direct notes between you and your assistants.",
                (self.workspace == "local").then_some(("Group chat", Msg::Go(Page::Group))),
                cx,
            ))
            .child(
                row()
                    .justify_between()
                    .flex_wrap()
                    .child(self.tabs(
                        &[
                            "Notes",
                            "All",
                            "Handoffs",
                            "Results",
                            "Assignments",
                            "Pending",
                        ],
                        cx,
                    ))
                    .child(
                        self.hit("filter-agent", open(Sheet::Filter, "agent"), cx)
                            .gap(px(8.))
                            .px(px(12.))
                            .py(px(8.))
                            .child(icon("users", 16., k.soft))
                            .child(
                                label(
                                    if filter.is_empty() {
                                        "All agents".to_string()
                                    } else {
                                        name(&self.data, filter)
                                    },
                                    k.soft,
                                    14.,
                                )
                                .max_w(px(143.))
                                .truncate(),
                            )
                            .child(icon("chevron-down", 14., k.muted)),
                    ),
            )
            .child(div().h(px(14.)));
        let mut shown = 0;
        if self.conversation.is_some() {
            view = view.child(row().child(self.btn(
                "All conversations",
                Msg::Select("conversation", String::new()),
                false,
                cx,
            )));
        }
        for m in self.rows("messages") {
            if self
                .conversation
                .is_some_and(|id| m["conversation_id"] != id)
            {
                continue;
            }
            if !filter.is_empty()
                && m["sender"] != filter.as_str()
                && m["recipient"] != filter.as_str()
            {
                continue;
            }
            let kind = string(m, "kind");
            let status_text = delivery(m, &self.data);
            if !match self.filter {
                "All" => true,
                "Notes" => kind == "note",
                "Handoffs" => kind == "handoff",
                "Results" => kind == "result",
                "Assignments" => kind == "assignment",
                "Pending" => matches!(status_text, "Pending" | "Manual" | "Delivered" | "Held"),
                _ => false,
            } {
                continue;
            }
            shown += 1;
            let sender = string(m, "sender");
            let to = string(m, "recipient");
            let who = name(&self.data, sender);
            let recipient = name(&self.data, to);
            let task = string(m, "task");
            let content = if kind == "handoff" {
                string(&report(&m["content"]), "summary").to_owned()
            } else {
                string(m, "content").to_owned()
            };
            let verb = match kind {
                "handoff" => "sent a handoff to",
                "assignment" => "assigned work to",
                "result" => "replied to",
                _ => "to",
            };
            let mut actions = row().gap(px(8.));
            if to == "user"
                && !find(&self.data, "connections", sender).is_null()
                && find(&self.data, "connections", sender)["revoked"].is_null()
            {
                actions = actions.child(
                    self.hit(
                        format!("reply-{}", m["id"]),
                        Msg::Select("reply", m["id"].to_string()),
                        cx,
                    )
                    .px(px(9.))
                    .py(px(6.))
                    .child(strong("Reply", k.accent, 14.)),
                );
            }
            if self.conversation.is_none()
                && (!m["reply_to"].is_null()
                    || self.rows("messages").iter().any(|r| r["thread"] == m["id"]))
            {
                actions = actions.child(
                    self.hit(
                        format!("thread-{}", m["id"]),
                        Msg::Select("conversation", m["conversation_id"].to_string()),
                        cx,
                    )
                    .px(px(9.))
                    .py(px(6.))
                    .child(strong("View thread", k.soft, 13.)),
                );
            }
            if kind != "assignment" {
                actions = actions.child(
                    self.hit(
                        format!("keep-{}", m["id"]),
                        Msg::Prefill(Sheet::Note, content.clone()),
                        cx,
                    )
                    .gap(px(7.))
                    .px(px(9.))
                    .py(px(6.))
                    .child(icon("book-open", 15., k.accent))
                    .child(strong("Save to vault", k.soft, 13.)),
                );
            }
            if !task.is_empty() {
                actions = actions.child(
                    self.hit(format!("related-{}", m["id"]), open(Sheet::Task, task), cx)
                        .gap(px(7.))
                        .px(px(9.))
                        .py(px(6.))
                        .child(icon("list-checks", 15., k.muted))
                        .child(label("View task", k.soft, 13.)),
                );
            }
            let signal = match status_text {
                "Acknowledged" => "Read",
                "Pending" => "Waiting for pickup",
                "Internal" => "Saved",
                other => other,
            };
            let platform = string(find(&self.data, "connections", sender), "platform");
            let avatar = if !platform.is_empty() && platform != "custom" {
                logo(platform, k, 34.)
            } else {
                initials(&who, k)
            };
            view = view.child(
                row()
                    .items_start()
                    .gap(px(18.))
                    .py(px(12.))
                    .child(
                        row()
                            .justify_center()
                            .flex_none()
                            .size(px(47.))
                            .rounded_full()
                            .bg(rgb(k.active))
                            .child(avatar),
                    )
                    .child(
                        col()
                            .flex_1()
                            .gap(px(12.))
                            .child(
                                row()
                                    .gap(px(9.))
                                    .child(strong(who, k.text, 16.).max_w(px(196.)).truncate())
                                    .child(label(verb, k.muted, 14.))
                                    .child(
                                        strong(recipient, k.soft, 15.).max_w(px(196.)).truncate(),
                                    )
                                    .child(div().flex_1())
                                    .child(label(when(&m["time"]), k.muted, 13.)),
                            )
                            .child(
                                col()
                                    .rounded(px(18.))
                                    .rounded_tl(px(4.))
                                    .bg(rgb(k.side))
                                    .px(px(21.))
                                    .py(px(16.))
                                    .gap(px(12.))
                                    .when_some(m["parent_content"].as_str(), |d, body| {
                                        d.child(
                                            label(format!("Reply to · {body}"), k.muted, 14.)
                                                .truncate(),
                                        )
                                    })
                                    .child(label(content, k.text, 17.).line_height(px(26.)))
                                    .when(kind == "note", |d| {
                                        d.child(
                                            label(
                                                format!(
                                                    "Source · {}",
                                                    m["source"].as_str().unwrap_or("unspecified")
                                                ),
                                                k.muted,
                                                13.,
                                            )
                                            .truncate(),
                                        )
                                    })
                                    .child(
                                        actions
                                            .child(div().flex_1())
                                            .child(label(signal, k.muted, 13.)),
                                    ),
                            ),
                    ),
            );
        }
        if shown == 0 {
            view = view
                .child(blank(
                    "No messages here",
                    "Connect an assistant with messaging access or write the first note.",
                    k,
                ))
                .child(row().justify_center().child(self.btn(
                    "Write a note",
                    open(Sheet::Post, ""),
                    true,
                    cx,
                )));
        }
        view
    }
    fn approvals(&self, vault_only: bool, cx: &Context<Self>) -> Div {
        let k = self.ink;
        let mut view = col();
        if !vault_only {
            view = view
                .child(self.heading(
                    "Approvals",
                    "Choose an answer, release a task or decide who can read a proposed note.",
                    None,
                    cx,
                ))
                .child(self.tabs(&["All", "Pending", "Approved", "Rejected"], cx))
        }
        let mut shown = 0;
        if !vault_only && matches!(self.filter, "All" | "Pending") {
            for r in list(&self.data["group"], "requests") {
                let state = string(r, "outcome");
                if self.filter == "Pending" && !matches!(state, "requested" | "prepared") {
                    continue;
                }
                shown += 1;
                view = view
                    .child(
                        self.hit(
                            format!("coding-{}", r["proposal"]),
                            open(Sheet::Group(GroupForm::Review), string(r, "proposal")),
                            cx,
                        )
                        .py(px(16.))
                        .gap(px(14.))
                        .child(icon("terminal", 20., k.accent))
                        .child(
                            col()
                                .flex_1()
                                .gap(px(4.))
                                .child(
                                    strong(string(r, "title").to_owned(), k.text, 15.).truncate(),
                                )
                                .child(label(
                                    format!(
                                        "{}  ·  {}  ·  {state}",
                                        coding::name(string(r, "tool")),
                                        string(r, "name")
                                    ),
                                    k.soft,
                                    14.,
                                )),
                        )
                        .child(icon("chevron-right", 16., k.muted)),
                    )
                    .child(rule(k));
            }
        }
        for a in self.rows("approvals") {
            let s = state(string(a, "status"));
            if vault_only {
                if s != "Pending" || !matches!(string(a, "action"), "verify" | "delete") {
                    continue;
                }
            } else if self.filter != "All" && self.filter != s {
                continue;
            }
            shown += 1;
            view = view
                .child(
                    self.hit(
                        format!("approval-{}", a["id"]),
                        open(Sheet::Review, string(a, "id")),
                        cx,
                    )
                    .py(px(18.))
                    .gap(px(18.))
                    .child(icon("shield-check", 20., k.status(s)))
                    .child(
                        col()
                            .gap(px(3.))
                            .flex_1()
                            .child(strong(string(a, "summary").to_owned(), k.text, 15.).truncate())
                            .child(
                                label(
                                    format!(
                                        "{}   ·   {}",
                                        string(a, "risk"),
                                        name(&self.data, string(a, "requester"))
                                    ),
                                    k.muted,
                                    13.,
                                )
                                .truncate(),
                            ),
                    )
                    .child(status(s, k))
                    .child(icon("chevron-right", 16., k.muted)),
                )
                .child(rule(k))
        }
        if shown == 0 {
            view = view.child(blank(
                "Nothing to review",
                "Model calls and proposed memories will appear here.",
                k,
            ))
        }
        view
    }
    fn memory(&self, cx: &Context<Self>) -> Div {
        let k = self.ink;
        let mut view=col()
            .child(self.heading("Vault","Share entries with all permitted assistants, choose one reader or keep them private.",Some(("Search vault",Msg::MemorySearch)),cx))
            .child(row().justify_between().child(self.tabs(if self.workspace=="local"{&["All","Shared","Private","For review","Obsidian"]}else{&["All","Shared","Private","For review"]},cx))
                .when(self.memory_results.is_some()&&self.filter!="Obsidian",|d|d.child(self.btn("Clear search",Msg::ClearSearch,false,cx))))
            .child(div().h(px(15.)));
        if self.filter == "Obsidian" && self.workspace == "local" {
            return view.child(self.obsidian_view(cx));
        }
        if self.filter == "For review" {
            return view.child(self.approvals(true, cx));
        }
        let mut count = 0;
        let records = self
            .memory_results
            .as_deref()
            .unwrap_or_else(|| self.rows("memory"));
        for v in records {
            let private = v["private"] == 1;
            let restricted = v["reader"].as_str();
            if (self.filter == "Private" && !private) || (self.filter == "Shared" && private) {
                continue;
            }
            count += 1;
            let body = string(v, "content");
            let id = string(v, "id");
            let meta = note_details(&v["metadata"]);
            let tint = if private { k.muted } else { k.accent };
            let source = name(&self.data, string(v, "source"));
            let mut byline = row()
                .gap(px(9.))
                .child(icon(if private { "lock" } else { "book-open" }, 17., tint))
                .child(strong(
                    if let Some(reader) = restricted {
                        format!("You and {}", name(&self.data, reader))
                    } else if private {
                        "Private".into()
                    } else {
                        "Shared".into()
                    },
                    tint,
                    14.,
                ))
                .child(
                    label(
                        format!("·   {}   ·   {}", source, when(&v["updated"])),
                        k.muted,
                        14.,
                    )
                    .flex_1()
                    .truncate(),
                );
            if self.data["integrations"]["path"].is_string()
                && !private
                && restricted.is_none()
                && v["verified"] == 1
            {
                byline = byline.child(self.group_link(
                    "To Obsidian",
                    id,
                    open(Sheet::Link(LinkSheet::Export), id),
                    cx,
                ));
            }
            if !private {
                byline = byline.child(
                    self.hit(
                        format!("send-{id}"),
                        Msg::Prefill(Sheet::Post, body.to_owned()),
                        cx,
                    )
                    .gap(px(7.))
                    .py(px(6.))
                    .px(px(10.))
                    .child(icon("messages-square", 15., k.soft))
                    .child(label("Send to agent", k.soft, 14.)),
                );
            }
            view = view.child(
                col()
                    .bg(rgb(k.side))
                    .rounded(px(19.))
                    .px(px(24.))
                    .py(px(16.))
                    .mb(px(15.))
                    .gap(px(9.))
                    .child(
                        byline.child(
                            self.hit(format!("edit-{id}"), open(Sheet::Edit, id), cx)
                                .p(px(7.))
                                .child(icon("square-pen", 16., k.soft)),
                        ),
                    )
                    .child(label(body.to_owned(), k.text, 18.).line_height(px(28.)))
                    .when(!meta.is_empty(), |d| d.child(label(meta, k.soft, 14.)))
                    .when(
                        !matches!(string(v, "provenance"), "owner entry" | "proposal" | ""),
                        |d| {
                            d.child(label(
                                format!("Reported source · {}", string(v, "provenance")),
                                k.soft,
                                14.,
                            ))
                        },
                    )
                    .child(label(
                        match string(v, "kind") {
                            "fact" => "Fact",
                            "preference" => "Preference",
                            "observation" => "Observation",
                            "hypothesis" => "Hypothesis",
                            _ => "Note",
                        },
                        k.muted,
                        14.,
                    )),
            );
        }
        if count == 0 {
            let searched = self.memory_results.is_some();
            view = view
                .child(blank(
                    if searched {
                        "No matches"
                    } else {
                        "What should your assistants remember?"
                    },
                    if searched {
                        "Try another phrase or clear this search."
                    } else {
                        "Start with a project decision, a useful link or a preference."
                    },
                    k,
                ))
                .child(row().justify_center().child(self.btn(
                    "Write an entry",
                    open(Sheet::Note, ""),
                    true,
                    cx,
                )));
        }
        view
    }
    fn rules(&self, cx: &Context<Self>) -> Div {
        let k = self.ink;
        let mut view = col()
            .child(self.heading(
                "Automations",
                "Queue work on a schedule, on demand or after a task completes.",
                Some(("New automation", open(Sheet::Automation, ""))),
                cx,
            ))
            .child(rule(k));
        let rules = self.rows("automations");
        for a in rules {
            let on = a["enabled"] == 1;
            let id = string(a, "id");
            let agent = find(&self.data, "agents", string(a, "agent"));
            let schedule = match string(a, "trigger") {
                "interval" => format!(
                    "Every {} min   ·   Next {}",
                    a["minutes"],
                    when(&a["next_run"])
                ),
                "completed" => "After completion".into(),
                _ => "On demand".into(),
            };
            view = view
                .child(
                    row()
                        .py(px(17.))
                        .gap(px(13.))
                        .child(icon("repeat-2", 18., k.muted))
                        .child(
                            col()
                                .flex_1()
                                .child(strong(string(a, "title").to_owned(), k.text, 15.))
                                .child(label(
                                    format!("{}   ·   {schedule}", string(agent, "name")),
                                    k.muted,
                                    13.,
                                )),
                        )
                        .when(on && eligible(agent), |d| {
                            d.child(
                                self.hit(
                                    format!("run-{id}"),
                                    Msg::Run(Command::Run { id: id.into() }),
                                    cx,
                                )
                                .gap(px(5.))
                                .p(px(7.))
                                .child(icon("play", 14., k.accent))
                                .child(strong("Run", k.accent, 13.)),
                            )
                        })
                        .child(
                            self.hit(
                                format!("toggle-{id}"),
                                Msg::Run(Command::Toggle {
                                    id: id.into(),
                                    enabled: !on,
                                }),
                                cx,
                            )
                            .p(px(7.))
                            .child(label(
                                if on { "Pause" } else { "Enable" },
                                k.soft,
                                13.,
                            )),
                        ),
                )
                .child(rule(k));
        }
        if rules.is_empty() {
            view = view.child(blank(
                "No automations",
                "Choose a task, an assignee and a trigger to create your first rule.",
                k,
            ))
        }
        view
    }
    fn workers(&self, cx: &Context<Self>) -> Div {
        let k = self.ink;
        let mut view = col().child(self.heading(
            "API workers",
            "Direct execution with local servers, model APIs or the built-in simulator.",
            Some(("Add worker", open(Sheet::Worker, ""))),
            cx,
        ));
        let workers: Vec<_> = self
            .rows("agents")
            .iter()
            .filter(|a| find(&self.data, "connections", string(a, "id")).is_null())
            .collect();
        if !workers.is_empty() {
            view = view.child(section("Registered workers", k));
            for a in workers {
                let id = string(a, "id");
                view = view
                    .child(
                        self.hit(format!("worker-{id}"), open(Sheet::WorkerDetails, id), cx)
                            .px(px(4.))
                            .gap(px(14.))
                            .h(px(63.))
                            .child(initials(string(a, "name"), k))
                            .child(
                                col()
                                    .flex_1()
                                    .child(strong(string(a, "name").to_owned(), k.text, 15.))
                                    .child(label(
                                        format!("{}   {}", method(a), string(a, "model")),
                                        k.muted,
                                        13.,
                                    )),
                            )
                            .child(status(
                                if a["enabled"] != 1 {
                                    "Paused"
                                } else if a["provider"] == "mock" {
                                    "Ready"
                                } else {
                                    "Configured"
                                },
                                k,
                            ))
                            .child(icon("chevron-right", 15., k.muted)),
                    )
                    .child(rule(k));
            }
        }
        if self.workspace == "local" {
            view = view.child(section("Local runtimes", k));
            for (id, title, port) in RUNTIMES {
                view = view
                    .child(
                        self.hit(id, open(Sheet::Local, id), cx)
                            .h(px(60.))
                            .gap(px(16.))
                            .px(px(5.))
                            .child(logo(id, k, 27.))
                            .child(strong(title, k.text, 15.).flex_1())
                            .child(label(format!("127.0.0.1:{port}"), k.muted, 13.))
                            .child(icon("plus", 16., k.muted)),
                    )
                    .child(rule(k));
            }
            view = view.child(section("Developer credentials", k));
            for (id, glyph, title) in [
                ("openai", "dots", "OpenAI API"),
                ("anthropic", "duet", "Anthropic API"),
            ] {
                view = view
                    .child(
                        self.hit(id, open(Sheet::Key, id), cx)
                            .h(px(60.))
                            .gap(px(16.))
                            .px(px(5.))
                            .child(logo(glyph, k, 27.))
                            .child(strong(title, k.text, 15.).flex_1())
                            .child(label("Set API key", k.soft, 13.))
                            .child(icon("key-round", 16., k.muted)),
                    )
                    .child(rule(k))
            }
            let total: u64 = self
                .rows("tasks")
                .iter()
                .map(|t| {
                    let report = report(&t["report"]);
                    report["input_tokens"].as_u64().unwrap_or(0)
                        + report["output_tokens"].as_u64().unwrap_or(0)
                })
                .sum();
            view = view.child(
                label(
                    format!("Recent reported usage   ·   {total} tokens"),
                    k.muted,
                    13.,
                )
                .mt(px(16.)),
            );
        }
        view
    }
    pub(super) fn setting(
        &self,
        title: &str,
        sub: &str,
        button: &str,
        msg: Msg,
        cx: &Context<Self>,
    ) -> Div {
        let k = self.ink;
        row()
            .gap(px(22.))
            .border_b_1()
            .border_color(rgb(k.rule))
            .py(px(17.))
            .child(
                col()
                    .gap(px(3.))
                    .flex_1()
                    .child(strong(title.to_owned(), k.text, 15.))
                    .child(label(sub.to_owned(), k.soft, 14.)),
            )
            .child(self.btn(button, msg, false, cx))
    }
    fn background_option(
        &self,
        title: &'static str,
        detail: &'static str,
        enabled: bool,
        action: Msg,
        cx: &Context<Self>,
    ) -> Stateful<Div> {
        let k = self.ink;
        self.hit(title, action, cx)
            .w_full()
            .gap(px(16.))
            .px(px(14.))
            .py(px(12.))
            .child(
                col()
                    .flex_1()
                    .gap(px(3.))
                    .child(strong(title, k.text, 15.))
                    .child(label(detail, k.soft, 14.)),
            )
            .child(label(if enabled { "On" } else { "Off" }, k.soft, 13.))
            .child(
                row()
                    .w(px(38.))
                    .h(px(22.))
                    .px(px(3.))
                    .rounded_full()
                    .bg(rgb(if enabled { k.accent } else { k.muted }))
                    .when(enabled, |d| d.justify_end())
                    .child(div().size(px(16.)).rounded_full().bg(rgb(k.paper))),
            )
    }
    fn settings(&self, cx: &Context<Self>) -> Div {
        let k = self.ink;
        let mut view = col()
            .child(self.heading(
                "Settings",
                "Your vault is stored on this computer. No Engram account is required.",
                None,
                cx,
            ))
            .child(self.setting(
                &format!("Engram {}",env!("CARGO_PKG_VERSION")),
                if self.update_status.is_empty(){"Install the newest published GitHub release, including previews. Engram will restart if an update is available."}else{&self.update_status},
                if self.updating{"Updating…"}else{"Update from GitHub"},Msg::Update,cx))
            .when(self.workspace == "local", |v| {
                v.child(self.setting("T3 Code",if self.data["integrations"]["t3"].is_string(){"Connected locally. Start a new T3 session to load the tools."}else{"Give your T3 sessions one shared Engram inbox through local MCP."},"Manage",open(Sheet::Link(LinkSheet::T3),""),cx))
                .child(self.setting("Obsidian",self.data["integrations"]["path"].as_str().unwrap_or("Connect a folder of Markdown notes and Canvas files."),"Vault access",open(Sheet::Link(LinkSheet::Access),""),cx))
                .child(self.setting(
                    "Vault location",
                    &self.vault,
                    "Change folder",
                    Msg::PickVault,
                    cx,
                ))
            })
            .child(self.setting(
                "Appearance",
                "Applies to this desktop on this device.",
                if k.dark {
                    "Use light theme"
                } else {
                    "Use dark theme"
                },
                Msg::Theme,
                cx,
            ))
            .child(self.setting(
                "Motion",
                "Animate the hub and panels while this window is active.",
                if self.motion {
                    "Reduce motion"
                } else {
                    "Enable motion"
                },
                Msg::Motion,
                cx,
            ))
            .child(self.setting(
                "Workspace",
                "Demo records are kept separate from your personal work.",
                if self.workspace == "demo" {
                    "Exit demo"
                } else {
                    "Try demo"
                },
                Msg::Switch(if self.workspace == "demo" {
                    "local"
                } else {
                    "demo"
                }),
                cx,
            ));
        if self.workspace == "local" {
            view = view.child(self.setting(
                "Backup and transfer",
                "Encrypt a full backup or send shared notes to another device for review.",
                "Open guide",
                Msg::Guide("collaboration.md#backup-and-transfer"),
                cx,
            ));
        }
        if let Some(info) = &self.cli {
            view = view.child(self.setting(
                "Command line",
                &info.description,
                if info.ready {
                    "Copy engram status"
                } else if self.busy {
                    "Checking…"
                } else {
                    "Install CLI"
                },
                if info.ready {
                    Msg::Copy("engram status".into())
                } else {
                    Msg::InstallCli
                },
                cx,
            ))
        }
        if self.workspace == "local" {
            let resident = cx.try_global::<tray::Resident>();
            let mut group = col()
                .bg(rgb(k.side))
                .rounded(px(16.))
                .p(px(4.))
                .mt(px(12.))
                .mb(px(8.));
            if let Some(state) = resident {
                group = group.child(self.background_option(
                    if cfg!(target_os = "macos") {
                        "Keep Engram in the menu bar"
                    } else {
                        "Keep Engram in the system tray"
                    },
                    "Show the icon after you close the window. Core keeps running either way.",
                    state.keep,
                    Msg::CloseToTray,
                    cx,
                ));
            }
            if let Some(enabled) = self.startup {
                group = group.child(self.background_option(
                    if cfg!(windows) {
                        "Start Engram with Windows"
                    } else {
                        "Start Engram at sign-in"
                    },
                    "Run quietly in the background without opening a window.",
                    enabled,
                    Msg::Run(Command::Startup {
                        enabled: Some(!enabled),
                    }),
                    cx,
                ));
            }
            if let Some(state) = resident {
                group = group.child(self.background_option(
                        "Start the gateway with Engram",
                        "Restore your saved port and address whenever Engram starts, including at sign-in. Keep the tunnel running separately.",
                        state.restore, Msg::RestoreGateway,cx
                    ));
            }
            if resident.is_some() || self.startup.is_some() {
                view = view.child(section("Background", k)).child(group);
            }
        }
        view = view
            .child(self.setting(
                "Getting started",
                "Walk through your vault, sharing, connections and background settings.",
                if self.guide.paused() {
                    "Resume guide"
                } else {
                    "Start guide"
                },
                Msg::Tour(onboarding::Action::Resume),
                cx,
            ))
            .child(self.setting(
                "Engram Core",
                &format!(
                    "Version {}   ·   SQLite   ·   Running independently of this window",
                    string(&self.data, "version")
                ),
                "Stop Core",
                open(Sheet::Shutdown, ""),
                cx,
            ))
            .child(section("Recent audit history", k));
        for event in self.rows("audit").iter().take(25) {
            view = view.child(
                row()
                    .gap(px(10.))
                    .h(px(39.))
                    .child(
                        label(name(&self.data, string(event, "origin")), k.soft, 13.)
                            .w(px(122.))
                            .truncate(),
                    )
                    .child(
                        label(string(event, "action").to_owned(), k.text, 13.)
                            .flex_1()
                            .truncate(),
                    )
                    .child(label(string(event, "outcome").to_owned(), k.muted, 13.))
                    .child(label(when(&event["time"]), k.muted, 12.)),
            )
        }
        view
    }
}
impl Render for Ui {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let k = self.ink;
        let width = f32::from(window.viewport_size().width);
        self.hover.tick(window);
        let animate = self.motion && !cx.reduce_motion() && window.is_window_active();
        let wide = width >= 930.;
        if window.focused(cx).is_none() {
            self.focus.focus(window, cx)
        }
        let mut outer = row()
            .relative()
            .size_full()
            .items_stretch()
            .font_family(SANS)
            .text_size(px(14.))
            .text_color(rgb(k.text))
            .bg(rgb(k.paper))
            .track_focus(&self.focus)
            .capture_key_down(cx.listener(Self::keyboard));
        if self.data.is_null() {
            let offline = !self.offline.is_empty();
            return outer.child(
                col()
                    .size_full()
                    .items_center()
                    .justify_center()
                    .gap(px(16.))
                    .child(mark(k.accent))
                    .child(display(
                        if offline {
                            "Core is offline"
                        } else {
                            "Opening Engram"
                        },
                        k,
                    ))
                    .when(offline, |d| {
                        d.child(label(self.offline.clone(), k.muted, 14.))
                            .child(self.btn("Start Core", Msg::Restart, true, cx))
                    }),
            );
        }
        if self.guide.visible() {
            return outer.child(self.tour_view(window, animate, cx));
        }
        let mut center = col().flex_1().h_full().child(self.topbar(width, cx));
        if self.guide.paused() {
            center = center.child(self.resume_bar(cx));
        }
        if !self.error.is_empty() && self.sheet.is_none() {
            center = center.child(
                label(self.error.clone(), k.red, 14.)
                    .px(px(36.))
                    .pt(px(12.)),
            );
        }
        let view = match self.page {
            Page::Hub => self.hub(window, cx),
            Page::Agents => self.agents(wide, cx),
            Page::Tasks => self.tasks(wide, cx),
            Page::Inbox => self.inbox(cx),
            Page::Group => self.group_view(wide, window, cx),
            Page::Approvals => self.approvals(false, cx),
            Page::Memory => self.memory(cx),
            Page::Rules => self.rules(cx),
            Page::Workers => self.workers(cx),
            Page::Settings => self.settings(cx),
            Page::Gateway => self.gateway_view(wide, cx),
        };
        let home = self.page == Page::Hub;
        let chatting =
            self.page == Page::Group && self.filter == "Chat" && self.workspace == "local";
        let content = col()
            .id(SharedString::from(format!(
                "body-{:?}-{}",
                self.page, self.workspace
            )))
            .flex_1()
            .min_h_0()
            .when(!chatting, |d| d.overflow_y_scroll())
            .items_center()
            .when(!home, |d| d.px(px(if wide { 44. } else { 27. })))
            .child(
                view.w_full()
                    .when(chatting, |d| d.flex_1().min_h_0().max_w(px(920.)))
                    .when(!chatting, |d| d.flex_none())
                    .when(!home && !chatting, |d| {
                        d.max_w(px(
                            if matches!(
                                self.page,
                                Page::Memory | Page::Inbox | Page::Settings | Page::Group
                            ) {
                                840.
                            } else {
                                970.
                            },
                        ))
                        .pb(px(50.))
                    }),
            );
        center = if animate && !home {
            center.child(content.with_animation(
                SharedString::from(format!("enter-{:?}", self.page)),
                Animation::new(Duration::from_millis(205)).with_easing(ease_in_out),
                |d, t| d.opacity(0.25 + 0.75 * t),
            ))
        } else {
            center.child(content)
        };
        outer = outer.child(center);
        if let Some(sheet) = self.sheet {
            let panel = self.overlay(sheet, cx);
            if !animate {
                outer = outer.child(panel)
            } else {
                outer = outer.child(panel.with_animation(
                    ("panel", self.form_epoch as usize),
                    Animation::new(Duration::from_millis(155)).with_easing(ease_in_out),
                    |d, t| d.opacity(t),
                ))
            }
        }
        if !self.notice.is_empty() {
            outer = outer.child(
                div()
                    .absolute()
                    .right(px(24.))
                    .bottom(px(20.))
                    .px(px(17.))
                    .py(px(10.))
                    .rounded(px(7.))
                    .bg(rgb(k.text))
                    .child(label(self.notice.clone(), k.paper, 13.)),
            )
        }
        outer
    }
}

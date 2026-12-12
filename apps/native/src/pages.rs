use super::*;
impl Ui {
    pub fn hit(&self, id: impl Into<SharedString>, msg: Msg, cx: &Context<Self>) -> Stateful<Div> {
        let k = self.ink;
        row()
            .id(id.into())
            .cursor_pointer()
            .rounded(px(6.))
            .hover(move |d| d.bg(rgb(k.hover)))
            .on_click(cx.listener(move |ui, _, w, cx| ui.dispatch(msg.clone(), w, cx)))
    }
    pub fn btn(&self, text: &str, msg: Msg, primary: bool, cx: &Context<Self>) -> Stateful<Div> {
        let k = self.ink;
        row()
            .id(SharedString::from(format!("button-{text}")))
            .cursor_pointer()
            .rounded(px(6.))
            .hover(move |d| d.opacity(0.82))
            .on_click(cx.listener(move |ui, _, w, cx| ui.dispatch(msg.clone(), w, cx)))
            .flex_none()
            .h(px(34.))
            .px(px(14.))
            .border_1()
            .when(primary, |b| b.bg(rgb(k.text)).border_color(rgb(k.text)))
            .when(!primary, |b| b.bg(rgb(k.paper)).border_color(rgb(k.rule)))
            .child(strong(
                text.to_owned(),
                if primary { k.paper } else { k.text },
                13.,
            ))
    }
    pub fn small(&self, id: &'static str, msg: Msg, cx: &Context<Self>) -> Stateful<Div> {
        self.hit(id, msg, cx)
            .justify_center()
            .size(px(31.))
            .flex_none()
            .child(icon(id, 17., self.ink.soft))
    }
    fn sidebar(&self, narrow: bool, cx: &Context<Self>) -> Div {
        let k = self.ink;
        let demo = self.workspace == "demo";
        let mut nav = col()
            .py(px(17.))
            .px(px(12.))
            .gap(px(3.))
            .w(px(if narrow { 64. } else { 224. }))
            .flex_none()
            .h_full()
            .bg(rgb(k.side))
            .border_r_1()
            .border_color(rgb(k.rule));
        nav = nav
            .child(
                self.hit("workspace", open(Sheet::Workspace, ""), cx)
                    .h(px(46.))
                    .px(px(8.))
                    .gap(px(11.))
                    .flex_none()
                    .child(mark(k.accent))
                    .when(!narrow, |d| {
                        d.child(
                            col()
                                .flex_1()
                                .child(strong("Engram", k.text, 18.))
                                .child(label(
                                    if demo { "Demo studio" } else { "Personal" },
                                    k.muted,
                                    12.,
                                )),
                        )
                        .child(icon("chevrons-up-down", 14., k.muted))
                    }),
            )
            .child(
                self.hit("search", open(Sheet::Search, ""), cx)
                    .mt(px(19.))
                    .mb(px(13.))
                    .px(px(11.))
                    .h(px(35.))
                    .flex_none()
                    .gap(px(10.))
                    .border_1()
                    .border_color(rgb(k.rule))
                    .bg(rgb(k.paper))
                    .child(icon("search", 16., k.muted))
                    .when(!narrow, |d| {
                        d.child(label("Search", k.muted, 13.).flex_1()).child(key(
                            if cfg!(target_os = "macos") {
                                "⌘ K"
                            } else {
                                "Ctrl K"
                            },
                            k,
                        ))
                    }),
            );
        let mut links = col()
            .id("navigation")
            .overflow_y_scroll()
            .flex_1()
            .gap(px(2.));
        for (i, (page, title, glyph)) in PAGES.iter().copied().enumerate().take(9) {
            if let Some(heading) = match i {
                0 => Some("Work"),
                4 => Some("Workspace"),
                7 => Some("Integrations"),
                _ => None,
            } {
                links = links.child(
                    div()
                        .flex_none()
                        .mt(px(if i == 0 { 6. } else { 22. }))
                        .mb(px(6.))
                        .px(px(11.))
                        .when(!narrow, |d| d.child(strong(heading, k.muted, 12.)))
                        .when(narrow, |d| d.child(rule(k))),
                );
            }
            let current = self.page == page;
            let c = if current { k.text } else { k.soft };
            let count = match page {
                Page::Approvals => self
                    .rows("approvals")
                    .iter()
                    .filter(|r| r["status"] == "pending")
                    .count(),
                Page::Inbox => self
                    .rows("messages")
                    .iter()
                    .filter(|r| matches!(delivery(r, &self.data), "Pending" | "Delivered"))
                    .count(),
                Page::Tasks => self
                    .rows("tasks")
                    .iter()
                    .filter(|r| r["status"] == "running")
                    .count(),
                _ => 0,
            };
            links = links.child(
                self.hit(title, Msg::Go(page), cx)
                    .px(px(11.))
                    .h(px(36.))
                    .flex_none()
                    .gap(px(11.))
                    .when(current, |d| d.bg(rgb(k.active)))
                    .child(icon(glyph, 17., if current { k.accent } else { k.soft }))
                    .when(!narrow, |d| {
                        d.child(
                            label(title, c, 14.)
                                .font_weight(if current {
                                    FontWeight::SEMIBOLD
                                } else {
                                    FontWeight::NORMAL
                                })
                                .flex_1(),
                        )
                        .when(count > 0, |d| {
                            d.child(strong(count.to_string(), k.accent, 12.))
                        })
                    }),
            );
        }
        nav.child(links)
            .child(
                self.hit("settings", Msg::Go(Page::Settings), cx)
                    .mt(px(8.))
                    .h(px(36.))
                    .px(px(11.))
                    .gap(px(11.))
                    .flex_none()
                    .child(icon("settings", 17., k.soft))
                    .when(!narrow, |d| d.child(label("Settings", k.soft, 14.))),
            )
            .child(
                self.hit("status", Msg::Go(Page::Gateway), cx)
                    .flex_none()
                    .mt(px(7.))
                    .px(px(15.))
                    .h(px(30.))
                    .gap(px(13.))
                    .child(dot(k.green))
                    .when(!narrow, |d| {
                        d.child(label("Core running", k.muted, 12.).flex_1())
                            .child(icon("activity", 14., k.muted))
                    }),
            )
    }
    fn rows(&self, key: &str) -> &[Value] {
        list(&self.data, key)
    }
    fn header(&self, cx: &Context<Self>) -> Div {
        let k = self.ink;
        let demo = self.workspace == "demo";
        row()
            .flex_none()
            .h(px(57.))
            .px(px(23.))
            .border_b_1()
            .border_color(rgb(k.rule))
            .gap(px(11.))
            .child(self.small("panel-left", Msg::Collapse, cx))
            .child(label(
                if demo { "Demo studio" } else { "Personal" },
                k.muted,
                13.,
            ))
            .child(icon("chevron-right", 13., k.muted))
            .child(strong(self.page.label(), k.soft, 13.))
            .child(div().flex_1())
            .when(
                demo || self.data["agents"].as_array().is_none_or(Vec::is_empty),
                |d| {
                    d.child(
                        self.hit("demo", Msg::Switch(if demo { "local" } else { "demo" }), cx)
                            .px(px(9.))
                            .h(px(32.))
                            .gap(px(7.))
                            .child(icon(if demo { "arrow-left" } else { "play" }, 14., k.muted))
                            .child(label(
                                if demo { "Exit demo" } else { "Try demo" },
                                k.soft,
                                13.,
                            )),
                    )
                },
            )
            .child(self.small(if k.dark { "sun" } else { "moon" }, Msg::Theme, cx))
            .child(
                row()
                    .id("new")
                    .cursor_pointer()
                    .rounded(px(6.))
                    .hover(|d| d.opacity(0.82))
                    .on_click(
                        cx.listener(|ui, _, w, cx| ui.dispatch(open(Sheet::NewTask, ""), w, cx)),
                    )
                    .h(px(33.))
                    .px(px(12.))
                    .gap(px(7.))
                    .bg(rgb(k.text))
                    .child(icon("plus", 15., k.paper))
                    .child(strong("New task", k.paper, 13.)),
            )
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
        let mut view=col().child(row().w_full().h(px(171.)).flex_none().justify_between().gap(px(20.))
 .child(col().flex_1().gap(px(10.)).child(display("Personal agents",k))
 .child(label("Connect an assistant to give it an inbox, share context and pass work between teammates.",k.soft,15.).max_w(px(396.)).line_height(px(23.))))
 .when(wide,|d|d.child(landscape(k))));
        if !people.is_empty() {
            view = view.child(section("Your assistants", k));
            for c in people {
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
                                .child(strong(name(&self.data, id), k.text, 15.))
                                .child(label(platform(string(c, "platform")).name, k.muted, 13.)),
                        )
                        .child(status(status_text, k))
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
            let action = if p.id == "muse" { "Set up" } else { "Connect" };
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
    fn tabs(&self, options: &[&'static str], cx: &Context<Self>) -> Div {
        let k = self.ink;
        let mut tabs = row()
            .flex_wrap()
            .gap(px(19.))
            .border_b_1()
            .border_color(rgb(k.rule));
        for &tab in options {
            let selected = self.filter == tab;
            tabs = tabs.child(
                self.hit(tab, Msg::Filter(tab), cx)
                    .h(px(37.))
                    .border_b_2()
                    .rounded_none()
                    .border_color(if selected {
                        rgb(k.accent)
                    } else {
                        rgb(k.paper)
                    })
                    .child(strong(tab, if selected { k.text } else { k.muted }, 13.)),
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

    fn inbox(&self, team: bool, cx: &Context<Self>) -> Div {
        let k = self.ink;
        let filter = &self.agent_filter;
        let mut view = col()
            .child(self.heading(
                if team { "Team activity" } else { "Agent inbox" },
                if team {
                    "Conversations, handoffs and task events."
                } else {
                    "Assignments, deliveries and replies across your team."
                },
                Some(("Send note", open(Sheet::Post, ""))),
                cx,
            ))
            .child(
                row()
                    .justify_between()
                    .flex_wrap()
                    .child(self.tabs(
                        if team {
                            &["All", "Conversations", "Handoffs", "Events", "Approvals"]
                        } else {
                            &[
                                "All",
                                "Pending",
                                "Sent",
                                "Results",
                                "Acknowledged",
                                "Failed",
                            ]
                        },
                        cx,
                    ))
                    .child(
                        self.hit("filter-agent", open(Sheet::Filter, "agent"), cx)
                            .gap(px(6.))
                            .px(px(8.))
                            .py(px(6.))
                            .child(label(
                                if filter.is_empty() {
                                    "All agents".into()
                                } else {
                                    name(&self.data, filter)
                                },
                                k.soft,
                                13.,
                            ))
                            .child(icon("chevron-down", 14., k.muted)),
                    ),
            );
        if self.filter == "Approvals" {
            return view.child(self.approvals(true, cx));
        }
        let mut shown = 0;
        if self.filter == "Events" {
            for e in self.rows("events") {
                if !filter.is_empty() && e["agent"] != filter.as_str() {
                    continue;
                }
                shown += 1;
                view = view
                    .child(
                        self.hit(
                            format!("event-{}", e["id"]),
                            open(Sheet::Task, string(e, "task")),
                            cx,
                        )
                        .py(px(15.))
                        .gap(px(12.))
                        .child(initials(&name(&self.data, string(e, "agent")), k))
                        .child(
                            col()
                                .flex_1()
                                .child(strong(string(e, "title").to_owned(), k.text, 14.))
                                .child(label(
                                    format!(
                                        "{}   ·   {}",
                                        name(&self.data, string(e, "agent")),
                                        string(&report(&e["payload"]), "detail")
                                    ),
                                    k.muted,
                                    13.,
                                )),
                        )
                        .child(label(when(&e["time"]), k.muted, 12.)),
                    )
                    .child(rule(k))
            }
        } else {
            for m in self.rows("messages") {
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
                    "Pending" => matches!(status_text, "Pending" | "Manual" | "Delivered" | "Held"),
                    "Conversations" | "Sent" => kind == "note",
                    "Results" => kind == "result",
                    "Handoffs" => kind == "handoff",
                    other => status_text == other,
                } {
                    continue;
                }
                shown += 1;
                let who = name(&self.data, string(m, "sender"));
                let to = name(&self.data, string(m, "recipient"));
                let message = if kind == "handoff" {
                    string(&report(&m["content"]), "summary").to_owned()
                } else {
                    string(m, "content").to_owned()
                };
                let task = string(m, "task");
                let mut body = col()
                    .gap(px(7.))
                    .flex_1()
                    .child(
                        row()
                            .gap(px(10.))
                            .child(strong(
                                if kind == "assignment" {
                                    format!("Assigned to {to}")
                                } else {
                                    format!("{who}  →  {to}")
                                },
                                k.text,
                                14.,
                            ))
                            .child(label(kind.to_owned(), k.muted, 12.))
                            .child(div().flex_1())
                            .child(label(status_text, k.status(status_text), 12.)),
                    )
                    .child(label(message, k.soft, 14.).line_height(px(21.)));
                if !task.is_empty() {
                    body = body.child(
                        self.hit(format!("related-{}", m["id"]), open(Sheet::Task, task), cx)
                            .gap(px(7.))
                            .child(label("Open task", k.accent, 13.))
                            .child(icon("arrow-right", 14., k.accent)),
                    )
                }
                view = view
                    .child(
                        row()
                            .items_start()
                            .py(px(18.))
                            .gap(px(15.))
                            .child(initials(if kind == "assignment" { &to } else { &who }, k))
                            .child(body)
                            .child(label(when(&m["time"]), k.muted, 12.)),
                    )
                    .child(rule(k))
            }
        }
        if shown == 0 {
            view = view.child(blank(
                "No activity here",
                "New assignments, results and notes will appear here.",
                k,
            ));
        }
        view
    }
    fn approvals(&self, team: bool, cx: &Context<Self>) -> Div {
        let k = self.ink;
        let mut view = col();
        if !team {
            view = view
                .child(self.heading(
                    "Approvals",
                    "Review requests before releasing work or changing memory.",
                    None,
                    cx,
                ))
                .child(self.tabs(&["All", "Pending", "Approved", "Rejected"], cx))
        }
        let mut shown = 0;
        for a in self.rows("approvals") {
            let s = state(string(a, "status"));
            if team {
                if s != "Pending"
                    || (!self.agent_filter.is_empty()
                        && a["requester"] != self.agent_filter
                        && find(&self.data, "tasks", string(a, "resource"))["agent"]
                            != self.agent_filter)
                {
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
        let mut view = col()
            .child(self.heading(
                "Memory",
                "Reviewed knowledge for this workspace. Private entries stay with you.",
                Some(("Add memory", open(Sheet::Note, ""))),
                cx,
            ))
            .child(
                row()
                    .gap(px(10.))
                    .pb(px(15.))
                    .child(self.btn("Search memory", Msg::MemorySearch, false, cx))
                    .when(self.memory_results.is_some(), |d| {
                        d.child(self.btn("Clear", Msg::ClearSearch, false, cx))
                    }),
            )
            .child(rule(k));
        let records = self
            .memory_results
            .as_deref()
            .unwrap_or_else(|| self.rows("memory"));
        for v in records {
            view = view
                .child(
                    self.hit(
                        format!("memory-{}", v["id"]),
                        open(Sheet::Edit, string(v, "id")),
                        cx,
                    )
                    .gap(px(16.))
                    .py(px(18.))
                    .items_start()
                    .child(icon(
                        if v["private"] == 1 {
                            "lock"
                        } else {
                            "book-open"
                        },
                        17.,
                        k.muted,
                    ))
                    .child(
                        col()
                            .gap(px(7.))
                            .flex_1()
                            .child(label(string(v, "content").to_owned(), k.text, 15.))
                            .child(label(
                                format!(
                                    "{}   ·   {}   ·   {}   ·   {}",
                                    if v["private"] == 1 {
                                        "Private"
                                    } else {
                                        "Shared"
                                    },
                                    string(v, "kind"),
                                    name(&self.data, string(v, "source")),
                                    when(&v["updated"])
                                ),
                                k.muted,
                                12.,
                            )),
                    )
                    .child(icon("square-pen", 16., k.muted)),
                )
                .child(rule(k))
        }
        if records.is_empty() {
            view = view.child(blank(
                "No entries",
                "Save a preference or approve a proposal from an assistant.",
                k,
            ))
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
                    .child(label(sub.to_owned(), k.muted, 13.)),
            )
            .child(self.btn(button, msg, false, cx))
    }
    fn settings(&self, cx: &Context<Self>) -> Div {
        let k = self.ink;
        let mut view = col()
            .child(self.heading(
                "Settings",
                "Desktop preferences and local service controls.",
                None,
                cx,
            ))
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
            if let Some(enabled) = self.startup {
                view = view.child(self.setting(
                    "Start Core at login",
                    "Run the local service in the background for this user.",
                    if enabled {
                        "Disable startup"
                    } else {
                        "Enable startup"
                    },
                    Msg::Run(Command::Startup {
                        enabled: Some(!enabled),
                    }),
                    cx,
                ))
            } else {
                view = view.child(
                    label(
                        "Login startup unavailable for this installation.",
                        k.muted,
                        13.,
                    )
                    .py(px(14.)),
                )
            }
        }
        view = view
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
        let narrow = self.mini || width < 980.;
        let docked = self.sheet == Some(Sheet::Task)
            && self.page == Page::Tasks
            && width >= if narrow { 1080. } else { 1220. };
        let wide = !docked && (width >= 1110. || narrow && width > 920.);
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
            .on_key_down(cx.listener(Self::keyboard));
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
        let view = match self.page {
            Page::Agents => self.agents(wide, cx),
            Page::Tasks => self.tasks(wide, cx),
            Page::Inbox => self.inbox(false, cx),
            Page::Team => self.inbox(true, cx),
            Page::Approvals => self.approvals(false, cx),
            Page::Memory => self.memory(cx),
            Page::Rules => self.rules(cx),
            Page::Workers => self.workers(cx),
            Page::Settings => self.settings(cx),
            Page::Gateway => self.gateway_view(cx),
        };
        let mut center = col().h_full().flex_1().child(self.header(cx));
        if !self.error.is_empty() && self.sheet.is_none() {
            center = center.child(
                label(self.error.clone(), k.red, 14.)
                    .px(px(36.))
                    .pt(px(12.)),
            )
        }
        outer = outer.child(self.sidebar(narrow, cx)).child(
            center.child(
                col()
                    .id(SharedString::from(format!(
                        "body-{:?}-{}",
                        self.page, self.workspace
                    )))
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .items_center()
                    .px(px(if wide { 56. } else { 32. }))
                    .child(view.w_full().flex_none().max_w(px(1020.)).pb(px(45.))),
            ),
        );
        if let Some(sheet) = self.sheet {
            outer = outer.child(self.overlay(sheet, docked, cx))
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

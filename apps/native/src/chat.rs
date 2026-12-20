//! Conversation state lives outside modal forms so opening a note cannot erase a draft.
use super::*;
use serde_json::json;

#[derive(Clone)]
pub(super) enum Action {
    Send,
    Reply(Value),
    CancelReply,
    Outside,
    Workers(Vec<String>),
    Delivery(i64),
    Latest,
    Write,
}
pub(super) struct Chat {
    pub draft: Entity<TextInput>,
    project: Entity<TextInput>,
    outside: bool,
    workers: Vec<String>,
    delivery: Option<i64>,
    reply: Option<Value>,
    scroll: ScrollHandle,
    newest: i64,
    pub(super) unread: bool,
    initialized: bool,
    pending: Option<(Value, String)>,
}
impl Chat {
    pub(super) fn new(cx: &mut Context<Ui>) -> Self {
        let draft = cx.new(TextInput::composer);
        cx.observe(&draft, |_, _, cx| cx.notify()).detach();
        let scroll = ScrollHandle::new();
        scroll.scroll_to_bottom();
        Self {
            draft,
            project: cx.new(|cx| TextInput::new("General", "Project", false, false, cx)),
            outside: false,
            workers: vec![],
            delivery: None,
            reply: None,
            scroll,
            newest: 0,
            unread: false,
            initialized: false,
            pending: None,
        }
    }
    pub(super) fn latest(&mut self) {
        self.scroll.scroll_to_bottom();
        self.unread = false;
    }
    pub(super) fn observe(&mut self, data: &Value, reading: bool) {
        if let Some(n) = data["group"]["chat"][0]["seq"].as_i64()
            && n > self.newest
        {
            if !self.initialized
                || (reading && self.scroll.max_offset().y + self.scroll.offset().y < px(55.))
            {
                self.latest();
            } else {
                self.unread = true;
            }
            self.newest = n;
        }
        self.initialized = true;
    }
    fn message(&self, cx: &App) -> Value {
        let text = self.draft.read(cx).content.trim();
        let project = self
            .reply
            .as_ref()
            .and_then(|m| m["project"].as_str())
            .unwrap_or_else(|| self.project.read(cx).content.trim());
        json!({"body":text,"project":if project.is_empty(){"General"}else{project},
            "reply_to":self.reply.as_ref().and_then(|m|m["seq"].as_i64()),
            "workers":self.workers, "origin":if self.outside{"outside"}else{"internal"}})
    }
    pub(super) fn prepare(&mut self, cx: &App) -> Option<Command> {
        let mut a = self.message(cx);
        if a["body"] == "" {
            return None;
        }
        let (previous, key) = self
            .pending
            .get_or_insert_with(|| (a.clone(), Uuid::new_v4().to_string()));
        if *previous != a {
            *previous = a.clone();
            *key = Uuid::new_v4().to_string();
        }
        a["key"] = json!(key);
        Some(group::command("gc.post", a))
    }
    pub(super) fn sent(&mut self, cx: &mut Context<Ui>) {
        if let Some((msg, _)) = self.pending.take()
            && self.message(cx) == msg
        {
            self.draft.update(cx, |v, cx| v.clear(cx));
            self.reply = None;
            self.outside = false;
            self.workers.clear();
        }
        self.latest();
    }
}

// GPUI truncates a line horizontally but preserves explicit newlines.
// Keep pasted multi-line posts from pushing the composer off screen.
fn excerpt(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn pickup(m: &Value) -> String {
    let total = m["recipients"].as_u64().unwrap_or_default();
    let picked = m["picked_up"].as_u64().unwrap_or_default();
    let seen = m["acknowledged"].as_u64().unwrap_or_default();
    let failed = m["failed"].as_u64().unwrap_or_default();
    let review = list(m, "delivery")
        .iter()
        .filter(|d| d["state"] == "review")
        .count();
    if total == 0 {
        return "Saved in room · No eligible assistants".into();
    }
    if failed > 0 {
        return format!("{picked}/{total} picked up · {failed} failed");
    }
    if review > 0 {
        return format!("{picked}/{total} picked up · {review} need review");
    }
    if seen == total {
        return format!("Acknowledged by {total}");
    }
    if picked > 0 {
        return format!("Picked up by {picked} of {total}");
    }
    format!("Queued for {total}")
}

impl Ui {
    pub(super) fn chat_action(&mut self, action: Action, w: &mut Window, cx: &mut Context<Self>) {
        match action {
            Action::Send => {
                if let Some(cmd) = self.chat.prepare(cx) {
                    self.call(cmd, Reply::GroupSent, cx);
                }
            }
            Action::Reply(m) => {
                self.chat.reply = Some(m);
                self.filter = "Chat";
            }
            Action::CancelReply => self.chat.reply = None,
            Action::Outside => self.chat.outside = !self.chat.outside,
            Action::Workers(ids) => self.chat.workers = ids,
            Action::Delivery(id) => {
                self.chat.delivery = (self.chat.delivery != Some(id)).then_some(id);
                if self.chat.newest == id
                    && self.chat.scroll.max_offset().y + self.chat.scroll.offset().y < px(55.)
                {
                    self.chat.latest();
                }
                return;
            }
            Action::Latest => {
                self.group_page = None;
                self.chat.latest();
            }
            Action::Write => {
                self.filter = "Chat";
                self.group_page = None;
                self.chat.latest();
            }
        }
        self.chat.draft.read(cx).focus_handle(cx).focus(w, cx);
    }

    fn bubble(&self, m: &Value, wide: bool, cx: &Context<Self>) -> Div {
        let k = self.ink;
        let mine = m["actor"] == "user";
        let id = m["seq"].as_i64().unwrap_or_default();
        let author = if mine { "You" } else { string(m, "name") };
        let platform = string(
            find(&self.data, "connections", string(m, "actor")),
            "platform",
        );
        let fill = if mine {
            rgb(k.paper).blend(rgb(k.accent).opacity(if k.dark { 0.22 } else { 0.12 }))
        } else {
            rgb(k.side)
        };
        let mut bubble = col()
            .gap(px(6.))
            .max_w(relative(if wide { 0.74 } else { 0.84 }))
            .min_w(px(175.))
            .px(px(15.))
            .py(px(11.))
            .rounded(px(18.))
            .bg(fill)
            .when(mine, |d| d.rounded_br(px(5.)))
            .when(!mine, |d| d.rounded_bl(px(5.)));
        let project = string(m, "project");
        let time = m["time"]
            .as_i64()
            .and_then(chrono::DateTime::from_timestamp_millis)
            .map(|t| t.with_timezone(&chrono::Local).format("%H:%M").to_string())
            .unwrap_or_default();
        let mut top = row()
            .flex_wrap()
            .gap(px(10.))
            .child(
                strong(author.to_owned(), if mine { k.accent } else { k.text }, 14.)
                    .max_w(px(185.))
                    .truncate(),
            )
            .when(project != "General", |d| {
                d.child(
                    label(project.to_owned(), k.soft, 12.)
                        .max_w(px(136.))
                        .truncate(),
                )
            })
            .child(label(time, k.muted, 12.));
        if m["origin"] == "outside" {
            top = top.child(strong("Outside source", k.accent, 12.));
        }
        bubble = bubble.child(top);
        if let Some(quote) = m["quoted"].as_str() {
            bubble = bubble.child(
                col()
                    .border_l_2()
                    .border_color(rgb(k.accent))
                    .pl(px(10.))
                    .gap(px(2.))
                    .child(strong(string(m, "quoted_name").to_owned(), k.soft, 12.))
                    .child(label(excerpt(quote), k.soft, 13.).truncate()),
            );
        }
        let proposal = matches!(string(m, "kind"), "proposal" | "result");
        if proposal {
            bubble = bubble.child(strong(
                if let Some(tool) = m["tool"].as_str() {
                    coding::name(tool)
                } else if m["kind"] == "proposal" {
                    "Proposal"
                } else {
                    "Run result"
                },
                k.accent,
                13.,
            ));
        }
        bubble = bubble.child(label(string(m, "body").to_owned(), k.text, 15.));
        let actions = row()
            .gap(px(6.))
            .flex_wrap()
            .when(mine && !proposal, |d| {
                if list(m, "delivery").is_empty() {
                    d.child(label(pickup(m), k.muted, 12.))
                } else {
                    d.child(
                        self.hit(
                            format!("delivery-{id}"),
                            Msg::Chat(Action::Delivery(id)),
                            cx,
                        )
                        .gap(px(5.))
                        .py(px(4.))
                        .px(px(3.))
                        .child(label(pickup(m), k.soft, 12.))
                        .child(icon("chevron-down", 12., k.muted)),
                    )
                }
            })
            .when(proposal, |d| {
                d.child(
                    self.hit(
                        format!("review-{id}"),
                        open(Sheet::Group(GroupForm::Review), string(m, "subject")),
                        cx,
                    )
                    .px(px(5.))
                    .py(px(3.))
                    .child(strong(
                        if m["tool"].is_string() {
                            "Review session"
                        } else {
                            "View proposal"
                        },
                        k.accent,
                        13.,
                    )),
                )
            })
            .child(
                self.hit(
                    format!("reply-{id}"),
                    Msg::Chat(Action::Reply(m.clone())),
                    cx,
                )
                .gap(px(5.))
                .px(px(5.))
                .py(px(3.))
                .child(icon("arrow-left", 13., k.soft))
                .child(strong("Reply", k.soft, 12.)),
            )
            .child(
                self.hit(
                    format!("copy-{id}"),
                    Msg::Copy(string(m, "body").into()),
                    cx,
                )
                .size(px(22.))
                .justify_center()
                .child(icon("copy", 13., k.muted)),
            );
        bubble = bubble.child(actions);
        if mine && self.chat.delivery == Some(id) {
            let mut details = col()
                .border_t_1()
                .border_color(rgb(k.rule))
                .pt(px(6.))
                .gap(px(4.));
            for receipt in list(m, "delivery") {
                let state = match string(receipt, "state") {
                    "failed" => "Failed",
                    "done" => "Replied",
                    "acknowledged" => "Acknowledged",
                    "delivered" | "picked_up" => "Picked up",
                    "review" => "Needs review",
                    _ => "Queued",
                };
                details = details.child(
                    row()
                        .justify_between()
                        .gap(px(14.))
                        .child(
                            strong(string(receipt, "name").to_owned(), k.text, 13.)
                                .max_w(px(180.))
                                .truncate(),
                        )
                        .child(label(
                            state,
                            if state == "Failed" { k.red } else { k.soft },
                            13.,
                        )),
                );
            }
            bubble = bubble.child(details);
        }
        row()
            .flex_none()
            .w_full()
            .items_end()
            .gap(px(9.))
            .when(mine, |d| d.justify_end())
            .when(!mine, |d| {
                d.child(if platform.is_empty() {
                    initials(author, k)
                } else {
                    logo(platform, k, 28.)
                })
            })
            .child(bubble)
    }

    fn chat_composer(&self, count: usize, w: &Window, cx: &Context<Self>) -> Div {
        let k = self.ink;
        let draft = &self.chat.draft;
        let focused = draft.read(cx).focus_handle(cx);
        let text = draft.read(cx).content.trim();
        let ready = !text.is_empty() && text.len() <= 4096 && !self.busy;
        let mut composer = col()
            .flex_none()
            .w_full()
            .gap(px(9.))
            .px(px(15.))
            .py(px(12.))
            .border_1()
            .border_color(rgb(if focused.is_focused(w) {
                k.accent
            } else {
                k.rule
            }))
            .rounded(px(20.))
            .bg(rgb(k.side));
        if let Some(reply) = &self.chat.reply {
            composer = composer.child(
                row()
                    .gap(px(10.))
                    .child(
                        col()
                            .flex_1()
                            .border_l_2()
                            .border_color(rgb(k.accent))
                            .pl(px(10.))
                            .child(strong(
                                format!(
                                    "Replying to {} in {}",
                                    string(reply, "name"),
                                    string(reply, "project")
                                ),
                                k.accent,
                                13.,
                            ))
                            .child(label(excerpt(string(reply, "body")), k.soft, 13.).truncate()),
                    )
                    .child(self.small("x", Msg::Chat(Action::CancelReply), cx)),
            );
        }
        let project = self.chat.project.clone();
        let workers: Vec<_> = list(&self.data, "agents")
            .iter()
            .filter(|a| a["enabled"] == 1 && matches!(string(a, "worker_inbox"), "review" | "auto"))
            .map(|a| string(a, "id").to_owned())
            .collect();
        let including = !self.chat.workers.is_empty();
        if including {
            let names = self
                .chat
                .workers
                .iter()
                .map(|id| string(find(&self.data, "agents", id), "name"))
                .collect::<Vec<_>>()
                .join(", ");
            composer = composer.child(label(
                format!(
                    "Also ask {names}. Approve each request in Review. Replies are shared here."
                ),
                k.soft,
                13.,
            ));
        }
        let count = count + self.chat.workers.len();
        let tools = row()
            .gap(px(10.))
            .flex_wrap()
            .when(self.chat.reply.is_none(), |d| {
                d.child(
                    row()
                        .gap(px(6.))
                        .child(label("Project", k.muted, 12.))
                        .child(
                            div()
                                .w(px(103.))
                                .rounded(px(6.))
                                .bg(rgb(k.paper))
                                .px(px(8.))
                                .py(px(4.))
                                .child(project),
                        ),
                )
            })
            .child(
                self.hit("chat-origin", Msg::Chat(Action::Outside), cx)
                    .gap(px(5.))
                    .px(px(6.))
                    .py(px(4.))
                    .child(icon(
                        if self.chat.outside {
                            "circle-check"
                        } else {
                            "circle"
                        },
                        14.,
                        if self.chat.outside { k.accent } else { k.muted },
                    ))
                    .child(label(
                        "Outside source",
                        if self.chat.outside { k.accent } else { k.muted },
                        12.,
                    )),
            )
            .when(including || !workers.is_empty(), |d| {
                let color = if including { k.accent } else { k.muted };
                let title = if including {
                    "Remove workers".to_string()
                } else {
                    format!("Include workers · {}", workers.len())
                };
                d.child(
                    self.hit(
                        "chat-workers",
                        Msg::Chat(Action::Workers(if including { vec![] } else { workers })),
                        cx,
                    )
                    .gap(px(5.))
                    .px(px(6.))
                    .py(px(4.))
                    .child(icon(
                        if including { "circle-check" } else { "circle" },
                        14.,
                        color,
                    ))
                    .child(label(title, color, 12.)),
                )
            })
            .child(div().flex_1())
            .child(label(
                if text.len() > 4096 {
                    format!("{} bytes over limit", text.len() - 4096)
                } else if count == 0 {
                    "Room only".into()
                } else {
                    format!("Everyone · {count}")
                },
                if text.len() > 4096 { k.red } else { k.muted },
                12.,
            ));
        composer
            .child(
                row()
                    .gap(px(12.))
                    .items_center()
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .cursor_text()
                            .on_mouse_down(MouseButton::Left, move |_, w, cx| focused.focus(w, cx))
                            .child(draft.clone()),
                    )
                    .child(
                        self.hit("send-group", Msg::Chat(Action::Send), cx)
                            .flex_none()
                            .h(px(36.))
                            .px(px(15.))
                            .gap(px(7.))
                            .rounded_full()
                            .bg(rgb(if ready { k.accent } else { k.active }))
                            .child(strong(
                                if self.busy { "Sending…" } else { "Send" },
                                if ready { k.paper } else { k.muted },
                                14.,
                            ))
                            .child(icon(
                                "arrow-right",
                                15.,
                                if ready { k.paper } else { k.muted },
                            )),
                    ),
            )
            .child(tools)
    }

    pub(super) fn chat_view(
        &self,
        people: Div,
        count: usize,
        wide: bool,
        w: &Window,
        cx: &Context<Self>,
    ) -> Div {
        let k = self.ink;
        let g = self.group_page.as_ref().unwrap_or(&self.data["group"]);
        let entries = list(g, "chat");
        let mut history = col()
            .id("conversation-stream")
            .flex_1()
            .min_h_0()
            .w_full()
            .overflow_y_scroll()
            .track_scroll(&self.chat.scroll)
            .py(px(15.))
            .pr(px(9.))
            .gap(px(11.));
        if entries.len() == 40
            && let Some(before) = entries.last().and_then(|v| v["seq"].as_i64())
        {
            history = history.child(row().flex_none().justify_center().child(self.btn(
                "Load earlier messages",
                Msg::OlderGroup(before),
                false,
                cx,
            )));
        }
        if entries.is_empty() {
            history = history.child(blank(
                "Say hello to the group",
                "Write below to send one message to everyone with Messages access.",
                k,
            ));
        }
        let mut previous = String::new();
        for m in entries.iter().rev() {
            let date = m["time"]
                .as_i64()
                .and_then(chrono::DateTime::from_timestamp_millis)
                .map(|t| {
                    t.with_timezone(&chrono::Local)
                        .format("%A, %B %-d")
                        .to_string()
                })
                .unwrap_or_default();
            if date != previous {
                history = history.child(row().flex_none().justify_center().child(strong(
                    date.clone(),
                    k.muted,
                    12.,
                )));
                previous = date;
            }
            history = history.child(self.bubble(m, wide, cx));
        }
        col()
            .h_full()
            .pb(px(12.))
            .child(
                row()
                    .flex_none()
                    .justify_between()
                    .gap(px(12.))
                    .pt(px(if wide { 14. } else { 4. }))
                    .pb(px(8.))
                    .child(display("Group chat", k))
                    .child(
                        row()
                            .gap(px(8.))
                            .child(self.btn(
                                "Coding session",
                                open(Sheet::Group(GroupForm::Code), ""),
                                false,
                                cx,
                            ))
                            .child(self.btn("Direct messages", Msg::Go(Page::Inbox), false, cx)),
                    ),
            )
            .child(
                people
                    .max_h(px(66.))
                    .id("room-members")
                    .overflow_y_scroll()
                    .flex_none(),
            )
            .child(
                row()
                    .flex_none()
                    .justify_between()
                    .border_b_1()
                    .border_color(rgb(k.rule))
                    .child(self.tabs(group::TABS, cx))
                    .when(wide, |d| {
                        d.child(self.btn(
                            "New note",
                            open(Sheet::Group(GroupForm::Note), ""),
                            false,
                            cx,
                        ))
                    }),
            )
            .child(history)
            .when(self.group_page.is_some() || self.chat.unread, |d| {
                d.child(row().justify_center().pb(px(6.)).child(self.btn(
                    "Jump to latest",
                    Msg::Chat(Action::Latest),
                    false,
                    cx,
                )))
            })
            .child(self.chat_composer(count, w, cx))
            .when(wide, |d| {
                d.child(row().flex_none().justify_center().pt(px(6.)).child(label(
                    "Enter to send   ·   Shift + Enter for a new line",
                    k.muted,
                    12.,
                )))
            })
    }
}

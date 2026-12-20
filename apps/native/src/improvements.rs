//! Shared improvements and day view. File previews and checkpoints are owner-only.
use super::*;
use GroupForm::{Code, Issue, Review};
use serde_json::json;

fn sheet(mode: GroupForm, id: &str) -> Msg {
    open(Sheet::Group(mode), id)
}
fn coding(action: CodingAction) -> Msg {
    Msg::Run(Command::Coding { action })
}

impl Ui {
    pub(super) fn backlog_data(&self) -> &Value {
        self.group_page
            .as_ref()
            .filter(|v| v["items"].is_array())
            .unwrap_or(&self.data["group"]["backlog"])
    }
    pub(super) fn issue_fields(&self, cx: &Context<Self>) -> Div {
        let mut fields = col().gap(px(8.));
        for (key, caption, options) in [
            (
                "kind",
                "Type",
                &[("bug", "Bug"), ("feature", "Feature")][..],
            ),
            (
                "priority",
                "Priority",
                &[("low", "Low"), ("normal", "Normal"), ("high", "High")],
            ),
            (
                "state",
                "Status",
                &[("open", "Open"), ("doing", "In progress"), ("done", "Done")],
            ),
        ] {
            let mut line = row()
                .flex_wrap()
                .gap(px(6.))
                .child(strong(caption, self.ink.soft, 14.).w(px(84.)));
            for &(value, title) in options {
                line = line.child(self.btn(
                    title,
                    Msg::Select(key, value.into()),
                    self.form.val(key) == value,
                    cx,
                ));
            }
            fields = fields.child(line);
        }
        fields
    }
    pub(super) fn improvements_view(&self, people: Div, cx: &Context<Self>) -> Div {
        let k = self.ink;
        let mut view = col()
            .child(self.heading(
                "Group chat",
                "Shared with all assistants that have Messages access.",
                Some(("Direct messages", Msg::Go(Page::Inbox))),
                cx,
            ))
            .child(people)
            .child(self.tabs(group::TABS, cx))
            .child(rule(k));
        if self.filter == "Digest" {
            return view.child(self.digest_view(cx));
        }
        let data = self.backlog_data();
        let items = list(data, "items");
        let mut actions = row().gap(px(9.));
        if self.group_page.is_some() {
            actions = actions.child(self.btn("Latest", Msg::OlderGroup(0), false, cx));
        }
        view = view.child(
            row()
                .justify_between()
                .py(px(18.))
                .child(strong(
                    if self.group_page.is_some() {
                        "Earlier improvements"
                    } else {
                        "Improvements"
                    },
                    k.text,
                    21.,
                ))
                .child(actions.child(self.btn("Add item", sheet(Issue, ""), true, cx))),
        );
        if items.is_empty() {
            return view.child(blank(
                "No improvements yet",
                "Add a bug or feature. Anyone in the room can update its progress.",
                k,
            ));
        }
        for (state, caption, color) in [
            ("doing", "In progress", k.accent),
            ("open", "Open", k.soft),
            ("done", "Done", k.green),
        ] {
            let mut rows: Vec<_> = items.iter().filter(|v| v["state"] == state).collect();
            if rows.is_empty() {
                continue;
            }
            rows.sort_by_key(|v| match string(v, "priority") {
                "high" => 0,
                "low" => 2,
                _ => 1,
            });
            view = view.child(
                row()
                    .gap(px(9.))
                    .pt(px(6.))
                    .pb(px(8.))
                    .child(dot(color))
                    .child(strong(caption, k.text, 15.))
                    .child(label(rows.len().to_string(), k.muted, 14.)),
            );
            for entry in rows {
                let id = string(entry, "id");
                let mut links = row().flex_wrap().gap(px(4.)).child(self.group_link(
                    "Edit",
                    id,
                    sheet(Issue, id),
                    cx,
                ));
                if let Some(session) = entry["session"].as_str() {
                    links = links.child(self.group_link(
                        "View session",
                        id,
                        sheet(Review, session),
                        cx,
                    ));
                }
                if state != "done" {
                    links = links.child(self.group_link(
                        "Request session",
                        id,
                        sheet(Code, &format!("backlog:{id}")),
                        cx,
                    ));
                }
                view = view.child(
                    col()
                        .gap(px(7.))
                        .py(px(16.))
                        .border_t_1()
                        .border_color(rgb(k.rule))
                        .child(
                            row()
                                .flex_wrap()
                                .gap(px(10.))
                                .child(strong(string(entry, "project").to_owned(), k.soft, 13.))
                                .child(label(
                                    if entry["kind"] == "bug" {
                                        "Bug"
                                    } else {
                                        "Feature"
                                    },
                                    k.soft,
                                    13.,
                                ))
                                .child(label(
                                    format!("{} priority", string(entry, "priority")),
                                    if entry["priority"] == "high" {
                                        k.red
                                    } else {
                                        k.muted
                                    },
                                    13.,
                                ))
                                .when(entry["origin"] == "outside", |d| {
                                    d.child(strong("Outside content", k.accent, 13.))
                                }),
                        )
                        .child(strong(string(entry, "title").to_owned(), k.text, 17.))
                        .child(label(string(entry, "body").to_owned(), k.soft, 15.))
                        .child(
                            row()
                                .flex_wrap()
                                .justify_between()
                                .child(label(
                                    format!(
                                        "Updated by {}  ·  {}",
                                        string(entry, "editor_name"),
                                        when(&entry["updated"])
                                    ),
                                    k.muted,
                                    13.,
                                ))
                                .child(links),
                        ),
                );
            }
        }
        if let Some(before) = data["next_before"].as_i64() {
            view = view.child(self.btn(
                "Earlier items",
                Msg::Run(group::command("backlog.list", json!({"before":before}))),
                false,
                cx,
            ));
        }
        view
    }

    fn digest_view(&self, cx: &Context<Self>) -> Div {
        let k = self.ink;
        let page = self
            .group_page
            .as_ref()
            .unwrap_or(&self.data["group"]["digest"]);
        let days = page["days_ago"].as_u64().unwrap_or(0);
        let go = |i: u64| {
            if i == 0 {
                Msg::OlderGroup(0)
            } else {
                Msg::Run(group::command("digest.read", json!({"days_ago":i})))
            }
        };
        let mut controls = row().gap(px(6.));
        if days < 365 {
            controls = controls.child(self.btn("Previous day", go(days + 1), false, cx));
        }
        if days > 1 {
            controls = controls.child(self.btn("Next day", go(days - 1), false, cx));
        }
        if days > 0 {
            controls = controls.child(self.btn("Today", go(0), false, cx));
        }
        let mut v = col().gap(px(12.)).pt(px(18.)).child(
            row()
                .flex_wrap()
                .justify_between()
                .child(strong(
                    format!("Daily digest  ·  {}", string(page, "date")),
                    k.text,
                    21.,
                ))
                .child(controls),
        );
        let results = list(page, "results");
        let completed = list(page, "done");
        let pending = list(page, "pending_now");
        let total = |list: &[Value]| list.first().and_then(|e| e["total"].as_u64()).unwrap_or(0);
        let events: i64 = list(page, "activity")
            .iter()
            .filter_map(|v| v["n"].as_i64())
            .sum();
        v=v.child(label(format!("Group updates  {events}    ·    Session and task events  {}    ·    Improvements completed  {}",total(results),total(completed)),k.soft,14.));
        for (title, rows, default_state) in [
            ("Waiting for a decision now", pending, "pending"),
            ("Sessions and tasks", results, ""),
            ("Completed improvements", completed, "done"),
        ] {
            if rows.is_empty() {
                continue;
            }
            let mut section_title = format!("{title}  ·  {}", total(rows));
            if total(rows) > rows.len() as u64 {
                section_title += &format!("  ·  Latest {}", rows.len());
            }
            v = v.child(section(section_title, k));
            for (i, entry) in rows.iter().enumerate() {
                let state = entry["state"].as_str().unwrap_or(default_state);
                let color = match state {
                    "passed" | "completed" | "done" => k.green,
                    "failed" | "blocked" | "interrupted" => k.red,
                    "pending" => k.accent,
                    _ => k.soft,
                };
                let mut line = col().flex_1().min_w_0().gap(px(5.)).child(strong(
                    string(entry, "title").to_owned(),
                    k.text,
                    15.,
                ));
                if let Some(summary) = entry["summary"].as_str().filter(|x| !x.is_empty()) {
                    line = line.child(label(summary.to_owned(), k.soft, 14.));
                }
                let label_name = entry["name"].as_str().unwrap_or(string(entry, "project"));
                let time = if state == "pending" {
                    &entry["created"]
                } else if entry["time"].is_number() {
                    &entry["time"]
                } else {
                    &entry["updated"]
                };
                line = line.child(label(
                    format!("{label_name}  ·  {}", when(time)),
                    k.muted,
                    13.,
                ));
                let mut r = row()
                    .items_start()
                    .gap(px(12.))
                    .pb(px(10.))
                    .child(strong(state.to_owned(), color, 14.).w(px(96.)))
                    .child(line);
                if let Some(id) = entry["proposal"].as_str() {
                    r = r.child(self.group_link(
                        "Review",
                        &format!("{title}-{i}"),
                        sheet(Review, id),
                        cx,
                    ));
                } else if state == "pending" {
                    r = r.child(self.group_link(
                        "Open",
                        &format!("approval-{i}"),
                        Msg::Go(Page::Approvals),
                        cx,
                    ));
                }
                v = v.child(r);
            }
        }
        if results.is_empty() && completed.is_empty() {
            v = v.child(label(
                "No task results or completed improvements on this day.",
                k.muted,
                15.,
            ));
        }
        v
    }
}

impl Ui {
    pub(super) fn changes_view(&self, p: &Value, cx: &Context<Self>) -> Div {
        let k = self.ink;
        if !p["digest"].is_string() {
            return col().child(label(
                if self.busy {
                    "Comparing files…"
                } else {
                    "Reopen this review after resolving the error."
                },
                k.soft,
                14.,
            ));
        }
        let id = string(p, "id");
        let changes = list(p, "changes");
        let inspect = |file| {
            coding(CodingAction::Inspect {
                proposal: id.into(),
                file,
            })
        };
        let mut v=col().gap(px(12.))
            .child(row().justify_between().gap(px(10.))
                .child(strong(string(p,"title").to_owned(),k.text,19.).flex_1().min_w_0())
                .child(self.btn("Refresh",inspect(None),false,cx)))
            .child(label("This comparison stays in Engram. It includes saved changes since the starting version and skips generated folders and excluded files.",k.soft,14.));
        let path = |s: &str| s.trim_start_matches(r"\\?\").to_owned();
        let directory = path(string(p, "directory"));
        v = v.child(
            row()
                .gap(px(9.))
                .child(label(directory.clone(), k.muted, 13.).flex_1().min_w_0())
                .child(self.btn("Copy path", Msg::Copy(directory), false, cx)),
        );
        if !string(p, "notice").is_empty() {
            v = v.child(strong(string(p, "notice").to_owned(), k.accent, 14.));
        }
        v = v.child(section(format!("Files changed  ·  {}", changes.len()), k));
        if !changes.is_empty() {
            let mut files = col()
                .id("changed-files")
                .max_h(px(154.))
                .overflow_y_scroll();
            for (i, line) in changes.iter().enumerate() {
                let file = line[0].as_str().unwrap_or_default();
                let kind = line[1].as_str().unwrap_or_default();
                let color = match kind {
                    "Added" => k.green,
                    "Deleted" => k.red,
                    _ => k.accent,
                };
                files = files.child(
                    self.hit(format!("inspect-{i}"), inspect(Some(file.into())), cx)
                        .gap(px(8.))
                        .px(px(10.))
                        .py(px(7.))
                        .flex_none()
                        .when(p["file"] == file, |d| d.bg(rgb(k.active)))
                        .child(strong(kind.to_owned(), color, 13.).w(px(75.)))
                        .child(label(file.to_owned(), k.text, 14.).flex_1().min_w_0()),
                );
            }
            let diff = &p["preview"];
            v = v.child(files).child(label(
                format!(
                    "{}    ·    {} → {} bytes",
                    string(p, "file"),
                    diff["before"],
                    diff["after"]
                ),
                k.soft,
                13.,
            ));
            if diff["old_exec"] != diff["new_exec"] {
                v = v.child(label(
                    if diff["new_exec"] == true {
                        "Now executable"
                    } else {
                        "Executable flag removed"
                    },
                    k.accent,
                    13.,
                ));
            }
            if let Some(notice) = diff["notice"].as_str() {
                v = v.child(strong(notice.to_owned(), k.accent, 14.));
            }
            let rows = list(diff, "lines");
            if !rows.is_empty() {
                let mut code = col()
                    .id(format!("preview-{}", string(p, "file")))
                    .bg(rgb(k.side))
                    .max_h(px(320.))
                    .overflow_y_scroll();
                for line in rows {
                    let sign = line[0].as_str().unwrap_or_default();
                    let color = match sign {
                        "+" => k.green,
                        "-" => k.red,
                        _ => k.soft,
                    };
                    let text = line[2].as_str().unwrap_or_default().replace('\t', "    ");
                    code = code.child(
                        row()
                            .flex_none()
                            .items_start()
                            .px(px(8.))
                            .py(px(2.))
                            .when(sign != " ", |d| d.bg(rgb(color).opacity(0.085)))
                            .child(
                                label(format!("{}  {sign}", line[1]), color, 13.)
                                    .w(px(72.))
                                    .flex_none(),
                            )
                            .child(
                                label(text, color, 14.)
                                    .font_family(if cfg!(windows) {
                                        "Consolas"
                                    } else if cfg!(target_os = "macos") {
                                        "Menlo"
                                    } else {
                                        "monospace"
                                    })
                                    .flex_1()
                                    .min_w_0(),
                            ),
                    );
                }
                v = v.child(code);
            }
        } else {
            v = v.child(label("This copy matches the starting files.", k.soft, 14.));
        }
        v = v.child(section("Independent tests", k));
        for r in list(p, "reviews") {
            let stale = r["tested_hash"].is_string() && r["tested_hash"] != p["digest"];
            let result = r["verdict"].as_str().unwrap_or(string(r, "state"));
            let color = if stale {
                k.accent
            } else if result == "passed" {
                k.green
            } else if result == "failed" {
                k.red
            } else {
                k.soft
            };
            let child = string(r, "proposal");
            v = v.child(
                row()
                    .gap(px(10.))
                    .flex_wrap()
                    .child(strong(coding::name(string(r, "tool")), k.text, 14.))
                    .child(strong(
                        format!(
                            "{}{}",
                            result,
                            if stale { " · files have changed" } else { "" }
                        ),
                        color,
                        14.,
                    ))
                    .child(self.group_link("Open review", child, sheet(Review, child), cx)),
            );
            if !string(r, "result").is_empty() {
                v = v.child(label(string(r, "result").to_owned(), k.soft, 14.));
            }
        }
        if !changes.is_empty() {
            let request = format!("review:{id}:{}", string(p, "tool"));
            v=v.child(row().gap(px(10.)).child(self.btn("Request independent tests",sheet(Code,&request),false,cx))
                .child(label("Choose a different tool. Review the request in Proposals before it opens.",k.soft,13.).flex_1().min_w_0()));
        } else {
            v = v.child(label(
                "Make a change before requesting tests.",
                k.muted,
                14.,
            ));
        }

        v=v.child(section("Checkpoints",k)).child(label("Restore creates a fresh active folder. Your original project and all earlier copies stay in place.",k.soft,14.))
            .child(row().gap(px(12.)).child(self.input("checkpoint","Checkpoint name",cx).flex_1().min_w_0()).child(self.btn("Save checkpoint",Msg::Checkpoint,false,cx)));
        for point in list(p, "points") {
            let key = string(point, "id");
            let mut line = row()
                .gap(px(10.))
                .child(strong(string(point, "label").to_owned(), k.text, 14.).flex_1())
                .child(label(when(&point["created"]), k.muted, 13.));
            if p["digest"] == point["digest"] {
                line = line.child(label("Matches copy", k.green, 13.));
            } else {
                line = line.child(self.group_link(
                    "Restore copy",
                    key,
                    coding(CodingAction::Restore {
                        proposal: id.into(),
                        expected: string(p, "digest").into(),
                        point: key.into(),
                    }),
                    cx,
                ));
            }
            v = v.child(line);
        }
        if p["original"] != p["directory"] {
            v = v.child(section("Previous folders", k));
            for (i, folder) in list(p, "restores")
                .iter()
                .skip(1)
                .map(|r| string(r, "folder"))
                .chain(std::iter::once(string(p, "original")))
                .enumerate()
            {
                v = v.child(
                    row()
                        .gap(px(9.))
                        .child(label(path(folder), k.soft, 13.).flex_1())
                        .child(self.group_link(
                            "Copy",
                            &format!("path-{i}"),
                            Msg::Copy(path(folder)),
                            cx,
                        )),
                );
            }
        }
        v
    }
}

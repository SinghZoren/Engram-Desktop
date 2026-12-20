use super::*;
use engram_protocol::CodingAction;

pub(super) fn name(tool: &str) -> &'static str {
    match tool {
        "claude" => "Claude Code",
        "codex" => "Codex",
        "antigravity" => "Google Antigravity",
        _ => "Coding session",
    }
}
impl Ui {
    pub(super) fn choose_project(&mut self, cx: &mut Context<Self>) {
        let request = cx.prompt_for_paths(PathPromptOptions {
            files: false,
            directories: true,
            multiple: false,
            prompt: Some("Choose local Git project".into()),
        });
        let epoch = self.form_epoch;
        cx.spawn(async move |this, cx| {
            let result = request.await;
            let _ = this.update(cx, |ui, cx| {
                if ui.form_epoch != epoch || ui.busy || ui.workspace != "local" {
                    return;
                }
                match result {
                    Ok(Ok(Some(paths))) => {
                        if let Some(path) = paths.first().and_then(|x| x.to_str()) {
                            ui.call(
                                Command::Coding {
                                    action: CodingAction::Prepare {
                                        proposal: ui.form.id.clone(),
                                        repository: path.into(),
                                    },
                                },
                                Reply::SessionReady,
                                cx,
                            )
                        }
                    }
                    Ok(Ok(None)) => (),
                    _ => ui.error = "Could not open the folder picker".into(),
                }
                cx.notify();
            });
        })
        .detach();
    }
    pub(super) fn session_controls(&self, p: &Value, cx: &Context<Self>) -> Div {
        let k = self.ink;
        let id = string(p, "id").to_owned();
        let spec = &p["session_spec"];
        let state = string(p, "session_state");
        let review = p["review_of"].is_string();
        let tool = name(string(p, "tool"));
        let t3 = p["t3_model"].is_string();
        let follow = p["follow_up"].as_str();
        let creating = p["new_repo"].is_string();
        let mut body = col()
            .gap(px(12.))
            .child(section(format!("{tool}  ·  {state}"), k));
        let run = |action| Msg::Run(Command::Coding { action });
        if t3 {
            body = body.child(strong(
                format!("T3 Code  ·  {}", string(p, "t3_model")),
                k.text,
                16.,
            ));
            if let Some(root) = follow {
                body = body.child(self.btn(
                    "View original project",
                    open(Sheet::Group(GroupForm::Review), root),
                    false,
                    cx,
                ));
            }
            if let Some(status) = p["t3_status"].as_str() {
                let hint = match status {
                    "waiting" => "Answer the pending question or approval in T3 Code.",
                    "offline" => "Check T3 Code. Engram will try again in a minute.",
                    "detached" => "Engram has stopped tracking this turn. Check T3 Code.",
                    _ => "Open this request again to refresh the latest reply.",
                };
                body = body
                    .child(strong(format!("T3 turn  ·  {status}"), k.accent, 15.))
                    .child(label(hint, k.soft, 14.));
                if let Some(reply) = p["t3"]["reply"].as_str() {
                    body = body
                        .child(section("Assistant reply · unverified", k))
                        .child(label(reply.to_owned(), k.text, 14.));
                }
                if follow.is_none()
                    && state == "opened"
                    && matches!(status, "completed" | "failed" | "interrupted" | "cancelled")
                {
                    let key = format!(
                        "follow:{id}:{}:{}:{}",
                        string(p, "tool"),
                        string(p, "t3_model"),
                        string(p, "project")
                    );
                    body = body.child(self.btn(
                        "Request follow-up",
                        open(Sheet::Group(GroupForm::Code), &key),
                        false,
                        cx,
                    ));
                }
            }
            if follow.is_none() {
                for turn in list(&p["t3"], "turns") {
                    body = body.child(self.btn(
                        &format!(
                            "{} · {}",
                            string(turn, "title"),
                            turn["status"].as_str().unwrap_or(string(turn, "state"))
                        ),
                        open(Sheet::Group(GroupForm::Review), string(turn, "proposal")),
                        false,
                        cx,
                    ));
                }
            }
        }
        if let Some(parent) = p["review_of"].as_str() {
            body = body.child(self.btn(
                "View original session",
                open(Sheet::Group(GroupForm::Review), parent),
                false,
                cx,
            ));
        }
        if (creating || follow.is_some()) && matches!(state, "requested" | "prepared") {
            let description = if creating {
                format!(
                    "Create Projects/{} in your Obsidian vault. The new Git repository stays local.",
                    string(p, "new_repo")
                )
            } else {
                "Send another prompt to the same T3 thread and project.".to_owned()
            };
            body = body.child(label(description, k.soft, 14.)).child(
                row()
                    .gap(px(10.))
                    .child(self.btn(
                        "Review prompt and folder",
                        run(CodingAction::Prepare {
                            proposal: id.clone(),
                            repository: String::new(),
                        }),
                        false,
                        cx,
                    ))
                    .child(self.btn(
                        "Decline",
                        run(CodingAction::Decline {
                            proposal: id.clone(),
                        }),
                        false,
                        cx,
                    )),
            );
        } else if review && matches!(state, "requested" | "prepared") {
            body=body.child(label("This tool gets its own copy of the current changes and the original versions of changed files. Refresh the copy if the implementation changes.",k.soft,14.))
              .child(row().gap(px(9.)).child(self.btn(if state=="prepared"{"Refresh test copy"}else{"Prepare test copy"},run(CodingAction::Prepare{proposal:id.clone(),repository:String::new()}),false,cx))
                .child(self.btn("Decline",run(CodingAction::Decline{proposal:id.clone()}),false,cx)));
            if state == "prepared" {
                body = body
                    .child(strong(
                        format!("{} changed files  ·  Full test prompt", spec["changes"]),
                        k.text,
                        14.,
                    ))
                    .child(label(string(spec, "prompt").to_owned(), k.soft, 14.));
            }
        } else if matches!(state, "requested" | "prepared") {
            body=body.child(label("Only you can open this session. Select a trusted Git project. Engram copies the last commit to a new folder next to the original. Uncommitted changes stay behind.",k.soft,14.))
                .child(row().gap(px(10.)).child(self.btn(if state=="prepared"{"Change project"}else{"Choose project"},Msg::PickProject,false,cx))
                    .child(self.btn("Decline",run(CodingAction::Decline{proposal:id.clone()}),false,cx)));
        }
        if spec.is_object() {
            for (field, caption) in [
                ("repository", "Project"),
                ("commit", if review { "Files hash" } else { "Commit" }),
                ("directory", "Session folder"),
                ("executable", "Application"),
            ] {
                let value = if field == "directory" {
                    p["active_directory"]
                        .as_str()
                        .unwrap_or(string(spec, field))
                } else {
                    string(spec, field)
                };
                let val = value.trim_start_matches(r"\\?\").to_string();
                body = body.child(
                    row()
                        .gap(px(10.))
                        .child(strong(caption, k.muted, 13.).w(px(103.)))
                        .child(label(val.clone(), k.text, 13.).flex_1().min_w_0())
                        .child(
                            self.hit(format!("copy-{field}"), Msg::Copy(val), cx)
                                .size(px(26.))
                                .justify_center()
                                .child(icon("copy", 14., k.soft)),
                        ),
                );
            }
        }
        if !review && follow.is_none() && matches!(state, "opened" | "closed" | "interrupted") {
            body = body.child(self.btn(
                "Inspect changes",
                open(Sheet::Group(GroupForm::Changes), &id),
                false,
                cx,
            ));
        }
        if state == "prepared" {
            let warning = if t3 {
                body = body.child(section("Full prompt", k)).child(label(
                    string(spec, "prompt").to_owned(),
                    k.text,
                    14.,
                ));
                "Approving sends this prompt through your signed-in T3 provider. All messaging assistants can read the latest response for this turn. Use T3 to handle questions and permissions."
            } else if spec["editor"] == true {
                "The Antigravity editor will open the copy and ENGRAM_REQUEST.md. Start a conversation in the editor to use the brief."
            } else {
                "The signed-in CLI will read ENGRAM_REQUEST.md. Keep the session open to review edits and tool requests."
            };
            let approve = if t3 {
                "Approve and send to T3".to_owned()
            } else {
                format!("Approve and open {tool}")
            };
            body=body.when(follow.is_none(),|d|d.child(label(format!("{} files  ·  {} excluded",spec["files"],spec["omitted"]),k.soft,14.)))
                .child(label(warning,k.text,14.))
                .child(label("This tool can access your account, network and files outside the copy. Usage may incur charges. Check the prompt and committed files for private data first.",k.accent,14.))
                .child(self.btn(&approve,run(CodingAction::Open{proposal:id,digest:string(p,"session_digest").into()}),true,cx));
        } else if review && matches!(state, "opened" | "interrupted") {
            body=body.child(label("Ask the reviewer to write ENGRAM_REVIEW.md in the test folder. Read it privately, verify the evidence, then share your own assessment.",k.soft,14.))
                .child(self.btn("Read local report",run(CodingAction::ReadReport{proposal:id.clone()}),false,cx));
            if let Some(report) = p["report"].as_str() {
                body = body.child(section("Private report", k)).child(label(
                    report.to_owned(),
                    k.text,
                    14.,
                ));
            }
            let mut verdicts = row().gap(px(8.));
            for (value, caption) in [
                ("passed", "Passed"),
                ("failed", "Failed"),
                ("blocked", "Blocked"),
            ] {
                verdicts = verdicts.child(self.btn(
                    caption,
                    Msg::Select("verdict", value.into()),
                    self.form.val("verdict") == value,
                    cx,
                ));
            }
            body = body
                .child(verdicts)
                .child(self.input("summary", "Checks and findings to share with everyone", cx))
                .child(self.btn("Share verdict and close", Msg::ShareOutcome, true, cx));
        } else if matches!(state, "opened" | "interrupted") {
            body=body.child(label(if t3{"Closing stops tracking this request. Closing the original also ends follow-ups. To stop the model, use T3 Code."}else{"Review the changes in the session folder. Share your own summary with the group when ready. This closes the request and leaves the coding app running."},k.soft,14.))
                .child(self.input("summary","Outcome for everyone",cx))
                .child(self.btn("Share outcome and close",Msg::ShareOutcome,true,cx));
        } else if state == "failed" {
            body = body.child(label(string(p, "session_error").to_owned(), k.red, 14.));
        } else if state == "closed" {
            if review {
                body = body.child(strong(
                    format!("Test verdict  ·  {}", string(p, "verdict")),
                    k.text,
                    15.,
                ));
            }
            body = body.child(label(string(p, "session_result").to_owned(), k.text, 14.));
        }
        body
    }
}

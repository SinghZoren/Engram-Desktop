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
        let mut body = col()
            .gap(px(12.))
            .child(section(format!("{tool}  ·  {state}"), k));
        let run = |action| Msg::Run(Command::Coding { action });
        if let Some(parent) = p["review_of"].as_str() {
            body = body.child(self.btn(
                "View original session",
                open(Sheet::Group(GroupForm::Review), parent),
                false,
                cx,
            ));
        }
        if review && matches!(state, "requested" | "prepared") {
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
        if !review && matches!(state, "opened" | "closed" | "interrupted") {
            body = body.child(self.btn(
                "Inspect changes",
                open(Sheet::Group(GroupForm::Changes), &id),
                false,
                cx,
            ));
        }
        if state == "prepared" {
            let warning = if spec["editor"] == true {
                "The Antigravity editor will open the copy and ENGRAM_REQUEST.md. Start a conversation in the editor to use the brief."
            } else {
                "The signed-in CLI will read ENGRAM_REQUEST.md. Keep the session open to review edits and tool requests."
            };
            body=body.child(label(format!("{} files  ·  {} excluded",spec["files"],spec["omitted"]),k.soft,14.))
                .child(label(warning,k.text,14.))
                .child(label("This tool can access your account, network and files outside the copy. Usage may incur charges. Check the prompt and committed files for private data first.",k.accent,14.))
                .child(self.btn(&format!("Approve and open {tool}"),run(CodingAction::Open{proposal:id,digest:string(p,"session_digest").into()}),true,cx));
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
            body=body.child(label("Review the changes in the session folder. Share your own summary with the group when ready. This closes the request and leaves the coding app running.",k.soft,14.))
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

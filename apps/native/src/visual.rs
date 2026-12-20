//! Render the gateway integration fixture directly from GPUI's scene.
//! These tests use a hidden window so the images don't depend on desktop state.
use super::*;
use std::path::Path;

pub fn render_test(runtime: Handle, cx: &mut App) {
    let home = std::env::var_os("ENGRAM_HOME").expect("run through scripts/check-gateway.mjs");
    assert!(
        Path::new(&home)
            .file_name()
            .unwrap()
            .to_string_lossy()
            .starts_with("engram-inbox-")
    );
    let data = runtime
        .block_on(client::call("local", Command::Snapshot))
        .unwrap();
    let job = cx.open_window(
        WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(Bounds::centered(
                None,
                size(px(1290.), px(836.)),
                cx,
            ))),
            show: false,
            focus: false,
            ..Default::default()
        },
        move |window, cx| {
            cx.new(|cx| {
                let mut ui = Ui::initial(runtime, window, cx);
                ui.data = data;
                ui.ink = Ink::new(false);
                ui.motion = false;
                ui
            })
        },
    );
    cx.spawn(async move |cx| {
        let handle = job.await.expect("create render target");
        // Hidden Win32 windows defer their placement until shown.
        handle
            .update(cx, |_, w, _| w.resize(size(px(1290.), px(836.))))
            .unwrap();
        cx.background_executor()
            .timer(Duration::from_millis(350))
            .await;
        std::fs::create_dir_all("target/visual").unwrap();
        let render = |file: &str, cx: &mut App| {
            cx.update_window(handle.into(), |_, w, cx| {
                w.refresh();
                w.draw(cx).clear(cx);
                let frame = w.render_to_image().expect("GPU readback failed");
                assert!(
                    frame.width() >= 820 && frame.height() >= 580,
                    "Invalid size for {file}"
                );
                assert!(frame.pixels().any(|p| p != frame.get_pixel(0, 0)));
                frame.save(format!("target/visual/{file}.png")).unwrap();
            })
            .unwrap();
        };
        let tasks = cx.update(|cx| {
            handle.read(cx).unwrap().data["tasks"]
                .as_array()
                .unwrap()
                .clone()
        });
        if tasks.is_empty() {
            use onboarding::Action as Lesson;
            let tour = |action, cx: &mut App| {
                handle
                    .update(cx, |ui, w, cx| ui.dispatch(Msg::Tour(action), w, cx))
                    .unwrap();
            };
            cx.update(|cx| {
                render("welcome", cx);
                handle
                    .update(cx, |ui, _, cx| {
                        ui.ink = Ink::new(true);
                        cx.notify()
                    })
                    .unwrap();
                render("welcome-dark", cx);
                handle
                    .update(cx, |ui, _, cx| {
                        ui.guide = onboarding::Guide::load();
                        assert!(ui.guide.visible());
                        cx.notify();
                    })
                    .unwrap();
                render("tour-welcome", cx);
                tour(Lesson::Jump(2), cx);
                tour(Lesson::Review(Some(true)), cx);
                render("tour-practice", cx);
                tour(Lesson::Review(Some(false)), cx);
                tour(Lesson::Jump(3), cx);
                tour(Lesson::Choose("duet"), cx);
                render("tour-choose", cx);
                tour(Lesson::Jump(5), cx);
                render("tour-claude", cx);
                tour(Lesson::Visit(Page::Agents), cx);
                assert!(handle.read(cx).unwrap().guide.paused());
                render("tour-parked", cx);
                tour(Lesson::Resume, cx);
                render("tour-resume", cx);
                tour(Lesson::Jump(7), cx);
                render("tour-finish", cx);
                tour(Lesson::Exit, cx);
                assert!(!onboarding::Guide::load().visible());
                tour(Lesson::Resume, cx);
                assert!(handle.read(cx).unwrap().guide.visible());
                handle
                    .update(cx, |ui, w, cx| {
                        ui.ink = Ink::new(false);
                        w.resize(size(px(820.), px(580.)));
                        cx.notify();
                    })
                    .unwrap();
            });
            cx.background_executor()
                .timer(Duration::from_millis(350))
                .await;
            cx.update(|cx| {
                render("tour-small", cx);
                tour(Lesson::Jump(3), cx);
                render("tour-small-choose", cx);
                handle
                    .update(cx, |ui, w, cx| {
                        ui.ink = Ink::new(true);
                        w.resize(size(px(1290.), px(836.)));
                        cx.notify();
                    })
                    .unwrap();
                tour(Lesson::Exit, cx);
                assert!(!onboarding::Guide::load().visible());
            });
            cx.background_executor()
                .timer(Duration::from_millis(350))
                .await;
        }
        cx.update(|cx| {
            let show = |page: Page, sheet: Option<(Sheet, &str)>, cx: &mut App| {
                handle
                    .update(cx, |ui, w, cx| {
                        ui.dismiss();
                        ui.page = page;
                        ui.filter = match page {Page::Inbox=>"Notes",Page::Group=>"Chat",_=>"All"};
                        if page == Page::Settings {
                            ui.cli = cli::check().ok();
                        }
                        if let Some((s, id)) = sheet {
                            ui.open_form(s, id.into(), w, cx);
                            if s == Sheet::Pair {
                                ui.busy = false;
                            }
                        }
                        cx.notify();
                    })
                    .unwrap();
            };
            if tasks.is_empty() {
                show(Page::Hub, Some((Sheet::Menu, "")), cx);
                render("menu", cx);
                show(Page::Workers, Some((Sheet::Local, "ollama")), cx);
                render("local-worker", cx);
                show(Page::Gateway, None, cx);
                handle
                    .update(cx, |ui, _, cx| {
                        ui.filter = connections::METHODS[0];
                        ui.restore_gateway_fields(&serde_json::json!({
                            "port":42731, "health":null, "saved":{"port":51001,"public_url":"https://engram.example.com"}
                        }));
                        ui.gateway_form(cx);
                        assert_eq!(ui.form.get("origin",cx),"https://engram.example.com");
                        assert_eq!(ui.form.get("port",cx),"51001");
                        ui.gateway = serde_json::json!({"saved":{"port":51001,"public_url":"https://engram.example.com"}});
                    })
                    .unwrap();
                render("gateway", cx);
                handle.update(cx, |ui,w,cx| ui.open_form(Sheet::Login,String::new(),w,cx)).unwrap();
                render("oauth-setup",cx);
                handle.update(cx, |ui,w,cx| {
                    assert!(!ui.can_save_login());
                    ui.dispatch(Msg::Save, w, cx);
                    assert!(!ui.busy);
                    ui.dispatch(Msg::Select("stage","save".into()),w,cx);
                    assert!(ui.can_save_login());
                }).unwrap();
                render("oauth-save",cx);
                handle.update(cx, |ui,w,cx| ui.dispatch(Msg::Close,w,cx)).unwrap();
                handle
                    .update(cx, |ui, w, cx| {
                        ui.dispatch(Msg::Filter("ngrok"), w, cx);
                        ui.field("origin", "https://sample.ngrok-free.app", "", cx);
                        ui.field("port", "51002", "", cx);
                        ui.ink = Ink::new(false);
                    })
                    .unwrap();
                render("gateway-ngrok", cx);
                handle
                    .update(cx, |ui, w, cx| {
                        ui.dispatch(Msg::Filter("Custom domain"), w, cx);
                        ui.gateway_form(cx);
                        ui.ink = Ink::new(true);
                    })
                    .unwrap();
                render("gateway-domain", cx);
                show(Page::Agents, Some((Sheet::Pair, "muse")), cx);
                render("muse", cx);
                let mock_gateway = |cx: &mut App| {
                    handle.update(cx, |ui, _, cx| {
                        ui.gateway = serde_json::json!({"health":{
                            "endpoint":"https://engram.example.com/mcp", "api_key_header":true, "oauth":false
                        }});
                        cx.notify();
                    }).unwrap();
                };
                show(Page::Agents, Some((Sheet::Pair, "dots")), cx);
                mock_gateway(cx);
                render("dot-url", cx);
                handle.update(cx, |ui, w, cx| {
                    ui.dispatch(Msg::Select("route", "tunnel".into()), w, cx);
                }).unwrap();
                render("dot-tunnel", cx);
                handle.update(cx, |ui, w, cx| {
                    ui.dispatch(Msg::Save, w, cx);
                    assert!(!ui.busy && ui.sheet == Some(Sheet::Pair));
                    ui.dispatch(Msg::Select("route", "url".into()), w, cx);
                    ui.gateway["health"]["oauth"] = serde_json::json!(true);
                    let issuer = "https://login.example.org/realms/engram";
                    ui.gateway["health"]["oauth_issuer"] = serde_json::json!(issuer);
                    ui.gateway["saved"] = serde_json::json!({"keycloak":issuer});
                    ui.prefill_login(cx);
                    assert_eq!(ui.form.get("issuer",cx),issuer);
                    assert_eq!(ui.form.get("client",cx),"engram-chatgpt");
                    cx.notify();
                }).unwrap();
                render("dot-oauth", cx);
                show(Page::Agents, Some((Sheet::Pair, "duet")), cx);
                mock_gateway(cx);
                render("claude-before", cx);
                handle.update(cx, |ui, w, cx| ui.dispatch(Msg::Select("mode", "oauth".into()), w, cx)).unwrap();
                render("oauth-link", cx);
                handle.update(cx, |ui, w, cx| ui.dispatch(Msg::Select("mode", "token".into()), w, cx)).unwrap();
                render("claude-switched", cx);
                show(Page::Agents, Some((Sheet::Token, "synthetic")), cx);
                handle.update(cx, |ui, _, cx| {
                    ui.form.values.insert("platform","duet".into());
                    ui.form.values.insert("mode","token".into());
                    ui.form.extra = serde_json::json!({"token":"sample-only"});
                    cx.notify();
                }).unwrap();
                mock_gateway(cx);
                render("claude-key", cx);
                handle.update(cx, |ui, w, cx| {
                    ui.data["agents"] = serde_json::json!([{"id":"old","name":"Claude Duet","enabled":0}]);
                    ui.data["connections"] = serde_json::json!([{
                        "agent":"old","platform":"duet","mode":"token","revoked":1,"scopes":"inbox,search"
                    }]);
                    ui.open_form(Sheet::Contact, "old".into(), w, cx);
                    ui.busy = false;
                    cx.notify();
                }).unwrap();
                render("reconnect", cx);
                show(Page::Agents, Some((Sheet::Pair, "old")), cx);
                handle.update(cx, |ui, _, cx| {
                    assert_eq!(ui.form.id, "duet");
                    assert_eq!(ui.form.get("name", cx), "Claude Duet");
                    assert_eq!(ui.form.toggles, ["search"]);
                    assert_eq!(ui.form.val("mode"), "token");
                    assert!(ui.form.extra.is_null());
                }).unwrap();
            } else if tasks.len() == 1 {
                show(Page::Tasks, None, cx);
                render("running-task", cx);
            } else {
                for (page, file) in [
                    (Page::Hub, "connected"),
                    (Page::Tasks, "overview"),
                    (Page::Inbox, "inbox"),
                    (Page::Group, "group-chat"),
                    (Page::Agents, "personal-agents"),
                    (Page::Settings, "settings"),
                    (Page::Memory, "memory"),
                    (Page::Approvals, "approvals"),
                    (Page::Rules, "rules"),
                ] {
                    show(page, None, cx);
                    render(file, cx);
                }
                show(Page::Memory,None,cx);
                handle.update(cx,|ui,_,_|{
                    ui.filter="Obsidian";
                    ui.browser=ui.runtime.block_on(client::call("local",links::cmd("obsidian.list",serde_json::json!({"path":"Projects"})))).unwrap();
                    assert!(list(&ui.browser,"items").iter().any(|v|v["path"]=="Projects/Readme.md"));
                }).unwrap();
                render("obsidian",cx);
                handle.update(cx,|ui,w,cx|{
                    ui.open_form(Sheet::Link(LinkSheet::Canvas),"Projects".into(),w,cx);
                    assert_eq!(list(&ui.form.extra,"nodes").len(),2);
                    ui.field("path","Projects/Board.canvas","",cx);
                    let (command,_)=ui.submit_link(LinkSheet::Canvas,cx).unwrap();
                    ui.runtime.block_on(client::call("local",command)).unwrap();
                }).unwrap();
                render("obsidian-canvas",cx);
                show(Page::Settings,Some((Sheet::Link(LinkSheet::Access),"")),cx);
                render("obsidian-access",cx);
                show(Page::Settings,Some((Sheet::Link(LinkSheet::T3),"")),cx);
                render("t3-connect",cx);
                show(Page::Group,None,cx);
                for (tab,file) in [("Shared notes","group-notes"),("Proposals","group-proposals"),("Digest","digest"),("Backlog","backlog")]{
                    handle.update(cx,|ui,w,cx|ui.dispatch(Msg::Filter(tab),w,cx)).unwrap();
                    render(file,cx);
                }
                handle.update(cx,|ui,w,cx|{
                    let first=&ui.backlog_data()["items"][0];
                    let id=string(first,"id").to_owned();
                    assert!(!id.is_empty());
                    ui.open_form(Sheet::Group(GroupForm::Issue),id,w,cx);
                    let cmd=ui.submit_group(GroupForm::Issue,cx).unwrap();
                    ui.runtime.block_on(client::call("local",cmd)).unwrap();
                }).unwrap();
                render("backlog-edit",cx);
                // Pure layout fixture. File I/O and launch policy are exercised in Core tests.
                handle.update(cx,|ui,_,cx|{
                    ui.dismiss();
                    ui.sheet=Some(Sheet::Group(GroupForm::Changes));
                    ui.form.id="fixture".into();
                    ui.field("checkpoint","","Name this version",cx);
                    ui.form.extra=serde_json::json!({"id":"fixture","tool":"claude","title":"Keep drafts when switching rooms","digest":"new","directory":"Engram-session","original":"Engram-session",
                        "changes":[["src/chat.rs","Modified"],["tests/drafts.rs","Added"]],"file":"src/chat.rs","preview":{"before":711,"after":760,"lines":[[" ",22,"fn switch_room(&mut self, room: Room) {"],["-",23,"    self.draft.clear();"],["+",23,"    self.save_draft();"],["+",24,"    self.restore_draft(&room);"],[" ",25,"}"]]},
                        "points":[{"id":"a","label":"Starting files","created":Utc::now().timestamp_millis(),"digest":"old"}],"reviews":[{"proposal":"b","tool":"codex","verdict":"passed","tested_hash":"old"}]});
                }).unwrap();
                render("changes",cx);
                handle.update(cx,|ui,w,cx|{
                    ui.open_form(Sheet::Group(GroupForm::Code),"review:fixture:claude".into(),w,cx);
                    let Command::Room{body,..}=ui.submit_group(GroupForm::Code,cx).unwrap() else{unreachable!()};
                    let payload:Value=serde_json::from_str(&body).unwrap();
                    assert_eq!(payload["tool"],"codex");
                    assert_eq!(payload["review_of"],"fixture");
                }).unwrap();
                render("request-tests",cx);
                show(Page::Group,Some((Sheet::Group(GroupForm::Idea),"")),cx);
                render("group-compose",cx);
                show(Page::Group,Some((Sheet::Group(GroupForm::Code),"")),cx);
                render("session-request",cx);
                handle.update(cx,|ui,_,cx|{
                    ui.form.toggles.extend(["t3","create_repo"]);
                    ui.field("model","test-model","",cx);
                    ui.field("new_repo","notes-tool","",cx);
                    ui.field("title","Index project notes","",cx);
                    ui.field("body","Build a local index and test it with sample notes.","",cx);
                    let Command::Room{body,..}=ui.submit_group(GroupForm::Code,cx).unwrap() else{unreachable!()};
                    let payload:Value=serde_json::from_str(&body).unwrap();
                    assert_eq!(payload["via"],"t3");
                    assert_eq!(payload["new_repo"],"notes-tool");
                }).unwrap();
                render("t3-request",cx);
                handle.update(cx, |ui,w,cx|{
                    let id=string(&ui.data["group"]["proposals"][0],"id").to_owned();
                    if !id.is_empty(){
                        ui.open_form(Sheet::Group(GroupForm::Review),id,w,cx);
                        assert_eq!(ui.form.extra["yes_count"],1);
                    }
                }).unwrap();
                render("group-review",cx);
                show(Page::Tasks, Some((Sheet::NewTask, "")), cx);
                render("new-task", cx);
                handle
                    .update(cx, |ui, w, cx| ui.dispatch(Msg::Expand("agent"), w, cx))
                    .unwrap();
                render("assignee", cx);
                show(Page::Tasks, Some((Sheet::Search, "")), cx);
                render("search", cx);
                show(Page::Tasks, None, cx);
                handle
                    .update(cx, |ui, _, cx| {
                        let id =
                            string(tasks.iter().find(|t| !t["parent"].is_null()).unwrap(), "id")
                                .to_owned();
                        ui.form.extra = ui
                            .runtime
                            .block_on(client::inspect("local", id.clone()))
                            .unwrap();
                        ui.form.id = id;
                        ui.sheet = Some(Sheet::Task);
                        cx.notify();
                    })
                    .unwrap();
                render("task-detail", cx);
                show(Page::Agents, None, cx);
                handle
                    .update(cx, |ui, w, cx| {
                        let id = string(&ui.data["connections"][0], "agent").to_owned();
                        ui.open_form(Sheet::Contact, id, w, cx);
                    })
                    .unwrap();
                handle
                    .update(cx, |ui, _, cx| {
                        ui.busy = false;
                        ui.ink = Ink::new(true);
                        cx.notify();
                    })
                    .unwrap();
                render("permissions", cx);
                show(Page::Inbox, None, cx);
                render("messages-dark", cx);
                show(Page::Memory, None, cx);
                render("vault-dark", cx);
                show(Page::Hub, None, cx);
                render("connected-dark", cx);
                show(Page::Group,None,cx);
                handle.update(cx, |ui,w,cx| {
                    ui.busy=false;
                    ui.ink=Ink::new(false);
                    ui.chat.draft.read(cx).focus_handle(cx).focus(w,cx);
                    ui.chat.draft.update(cx,|input,cx| gpui::EntityInputHandler::replace_text_in_range(input,None,"What should we include in the setup checklist?",w,cx));
                }).unwrap();
                AnyWindowHandle::from(handle).update(cx, |_,w,cx| {
                    w.refresh();
                    w.draw(cx).clear(cx);
                    w.dispatch_keystroke(Keystroke::parse("shift-enter").unwrap(),cx);
                }).unwrap();
                assert!(handle.read(cx).unwrap().chat.draft.read(cx).content.ends_with('\n'), "Shift+Enter should insert a newline");
                AnyWindowHandle::from(handle).update(cx, |_,w,cx| {
                    w.dispatch_keystroke(Keystroke::parse("enter").unwrap(),cx);
                }).unwrap();
                assert!(handle.read(cx).unwrap().busy,"Enter should send a group post");
            }
        });
        for _ in 0..60 {
            if cx.update(|cx| !handle.read(cx).unwrap().busy){break}
            cx.background_executor().timer(Duration::from_millis(100)).await;
        }
        cx.update(|cx| {
            if handle.read(cx).unwrap().page==Page::Group {
                handle.update(cx, |ui,_,cx| {
                    assert!(!ui.busy && ui.error.is_empty(),"Group send failed {}",ui.error);
                    assert!(ui.chat.draft.read(cx).content.is_empty());
                    ui.data=ui.runtime.block_on(client::call("local",Command::Snapshot)).unwrap();
                    ui.chat.latest();
                }).unwrap();
                render("group-sent",cx);
                handle.update(cx, |ui,w,cx| {
                    let seq=ui.data["group"]["chat"][0]["seq"].as_i64().unwrap();
                    ui.chat_action(chat::Action::Delivery(seq),w,cx);
                    ui.ink=Ink::new(true);
                    ui.chat.latest();
                }).unwrap();
                render("group-receipts",cx);
                handle.update(cx, |ui,w,cx| {
                    let seq=ui.data["group"]["chat"][0]["seq"].as_i64().unwrap();
                    ui.chat_action(chat::Action::Delivery(seq),w,cx);
                    w.resize(size(px(820.),px(580.)));
                    ui.chat.latest();
                    cx.notify();
                }).unwrap();
            }
        });
        cx.background_executor().timer(Duration::from_millis(350)).await;
        cx.update(|cx| {
            if handle.read(cx).unwrap().page==Page::Group {
                render("group-compact",cx);
                handle.update(cx, |ui,w,cx| {
                    let proposal=&ui.data["group"]["proposals"][0];
                    let reviewed=ui.runtime.block_on(client::call("local",group::ballot(proposal,"yes"))).unwrap();
                    assert_eq!(reviewed["yes_count"],1,"The owner cannot substitute for a peer");
                    let post=ui.data["group"]["chat"][1].clone();
                    ui.chat_action(chat::Action::Reply(post),w,cx);
                    ui.chat.draft.update(cx,|input,cx| gpui::EntityInputHandler::replace_text_in_range(input,None,"Can you include a test connection?",w,cx));
                    for mode in [GroupForm::Note, GroupForm::Idea] {
                        ui.open_form(Sheet::Group(mode),String::new(),w,cx);
                        if mode==GroupForm::Idea {
                            ui.field("title","Add a connection test","",cx);
                        }
                        ui.field("body","Check that the assistant can read its own inbox.","",cx);
                        let command=ui.submit_group(mode,cx).unwrap();
                        ui.runtime.block_on(client::call("local",command)).unwrap();
                        ui.dismiss();
                    }
                    assert_eq!(ui.chat.draft.read(cx).content.as_ref(),"Can you include a test connection?");
                    ui.chat.latest();
                }).unwrap();
                render("group-reply",cx);
            }
            cx.quit();
        });
    })
    .detach();
}

/// Exercise the real tray event loop and GPUI window disposal in a disposable profile.
pub fn test_tray(tx: async_channel::Sender<tray::Action>, cx: &mut App) {
    use tray::Action;
    let state = cx.global::<tray::Resident>();
    let restore = state.restore;
    assert!(state.keep && cx.windows().is_empty());
    cx.spawn(async move |cx| {
        for action in [Action::Settings, Action::Connections] {
            tx.send(action).await.unwrap();
            tx.send(Action::Open).await.unwrap();
            let mut ready = false;
            for _ in 0..80 {
                cx.background_executor()
                    .timer(Duration::from_millis(75))
                    .await;
                let Some(handle) = cx.update(|cx| {
                    assert!(cx.windows().len() <= 1);
                    cx.windows().first().and_then(|w| w.downcast::<Ui>())
                }) else {
                    continue;
                };
                ready = handle
                    .update(cx, |ui, w, cx| {
                        if ui.busy || ui.data.is_null() {
                            return false;
                        }
                        if action == Action::Settings {
                            assert!(ui.page == Page::Settings);
                            ui.motion = false;
                            ui.startup = Some(true);
                            ui.cli = None;
                            ui.vault = "Local drive · Engram Vault".into();
                            ui.ink = Ink::new(true);
                            w.resize(size(px(1160.), px(968.)));
                            for enabled in [!restore, restore] {
                                ui.dispatch(Msg::RestoreGateway, w, cx);
                                assert_eq!(cx.global::<tray::Resident>().restore, enabled);
                            }
                            for keep in [false, true] {
                                ui.dispatch(Msg::CloseToTray, w, cx);
                                assert_eq!(cx.global::<tray::Resident>().keep, keep);
                            }
                        } else {
                            assert!(ui.page == Page::Gateway);
                            assert_eq!(ui.gateway["managed"], restore);
                            assert_eq!(ui.gateway["health"].is_null(), !restore);
                            if restore {
                                assert_eq!(
                                    ui.gateway["health"]["endpoint"],
                                    "https://tray.example.org/mcp"
                                );
                            }
                        }
                        true
                    })
                    .unwrap();
                if ready {
                    break;
                }
            }
            assert!(ready, "Desktop did not open");
            cx.background_executor()
                .timer(Duration::from_millis(200))
                .await;
            cx.update(|cx| {
                let window = cx.windows()[0];
                window
                    .update(cx, |_, w, cx| {
                        if action == Action::Settings && restore {
                            std::fs::create_dir_all("target/visual").unwrap();
                            w.refresh();
                            w.draw(cx).clear(cx);
                            w.render_to_image()
                                .unwrap()
                                .save("target/visual/background.png")
                                .unwrap();
                        }
                        w.remove_window();
                    })
                    .unwrap();
            });
            cx.background_executor()
                .timer(Duration::from_millis(150))
                .await;
            cx.update(|cx| assert!(cx.windows().is_empty()));
        }
        println!("Tray lifecycle verified");
        tx.send(Action::Quit).await.unwrap();
    })
    .detach();
}

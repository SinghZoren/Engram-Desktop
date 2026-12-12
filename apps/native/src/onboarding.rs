//! A local walkthrough. The practice approval never calls Core. Only explicit
//! shortcuts leave the guide and open the same controls as the rest of the app.
use super::*;
use std::{fs, path::Path};

const CHAPTERS: [&str; 8] = [
    "Welcome",
    "Vault",
    "Sharing",
    "Choose",
    "Setup",
    "Access",
    "Test",
    "Daily use",
];
const FILE: &str = "getting-started.json";
const CHOICES: [(&str, &str, &str, &str); 8] = [
    ("dots", "ChatGPT Dot", "Hosted plugin · OAuth", "dots"),
    (
        "duet",
        "Claude Duet",
        "Remote connector · key or OAuth",
        "duet",
    ),
    (
        "grok",
        "Grok Bot",
        "Remote connector · key or OAuth",
        "grok",
    ),
    (
        "muse",
        "Meta Muse",
        "Connect through Muse’s secure form",
        "muse",
    ),
    (
        "custom",
        "Custom MCP client",
        "HTTP or local stdio",
        "unplug",
    ),
    ("local", "Local model", "Ollama, LM Studio, OpenClaw", "cpu"),
    (
        "api",
        "API worker",
        "OpenAI or Anthropic developer key",
        "key-round",
    ),
    (
        "offline",
        "Explore offline",
        "Vault and demo · no account",
        "notebook-text",
    ),
];

#[derive(Clone, Copy)]
pub enum Action {
    Resume,
    Jump(usize),
    Choose(&'static str),
    Review(Option<bool>),
    Visit(Page),
    Pair,
    Demo,
    Entry,
    Folder,
    Exit,
}

#[derive(Default, Clone, Copy, PartialEq)]
enum Mode {
    #[default]
    Closed,
    Reading,
    Paused,
}

#[derive(Default)]
pub struct Guide {
    mode: Mode,
    step: usize,
    choice: &'static str,
    example: Option<bool>,
}

impl Guide {
    pub fn load() -> Self {
        let data = engram_protocol::data_dir()
            .ok()
            .and_then(|d| fs::read(d.join(FILE)).ok());
        Self::decode(data.as_deref().unwrap_or_default())
    }
    fn decode(data: &[u8]) -> Self {
        let (chapter, selection) =
            serde_json::from_slice::<(String, String)>(data).unwrap_or_default();
        if chapter == "done" {
            return Self::default();
        }
        Self {
            mode: Mode::Reading,
            step: CHAPTERS.iter().position(|&s| s == chapter).unwrap_or(0),
            choice: CHOICES
                .iter()
                .find(|option| option.0 == selection)
                .map_or("offline", |c| c.0),
            example: None,
        }
    }
    fn save(&self, dir: &Path) -> anyhow::Result<()> {
        let chapter = if self.mode == Mode::Closed {
            "done"
        } else {
            CHAPTERS[self.step]
        };
        let selection = if self.mode == Mode::Closed {
            ""
        } else {
            self.choice
        };
        let temp = dir.join(format!("getting-started-{}.tmp", Uuid::new_v4()));
        fs::write(&temp, serde_json::to_vec(&(chapter, selection))?)?;
        if let Err(e) = fs::rename(&temp, dir.join(FILE)) {
            let _ = fs::remove_file(temp);
            return Err(e.into());
        }
        Ok(())
    }
    pub fn visible(&self) -> bool {
        self.mode == Mode::Reading
    }
    pub fn paused(&self) -> bool {
        self.mode == Mode::Paused
    }
    pub fn pause(&mut self) {
        if self.visible() {
            self.mode = Mode::Paused;
        }
    }
    fn next(&self) -> Action {
        if self.step + 1 == CHAPTERS.len() {
            Action::Exit
        } else {
            Action::Jump(self.step + 1)
        }
    }
    pub fn shortcut(&self, key: &str) -> Option<Action> {
        match key {
            "escape" => Some(Action::Exit),
            digit
                if self.step == 3
                    && matches!(digit, "1" | "2" | "3" | "4" | "5" | "6" | "7" | "8") =>
            {
                Some(Action::Choose(
                    CHOICES[(digit.as_bytes()[0] - b'1') as usize].0,
                ))
            }
            "enter" | "right" => Some(self.next()),
            "left" if self.step > 0 => Some(Action::Jump(self.step - 1)),
            _ => None,
        }
    }
}

impl Ui {
    pub(super) fn handle_tour(&mut self, action: Action, w: &mut Window, cx: &mut Context<Self>) {
        self.error.clear();
        self.hover = Default::default();
        self.focus.focus(w, cx);
        match action {
            Action::Resume => {
                self.dismiss();
                if self.workspace != "local" {
                    self.connect("local", cx);
                }
                if !self.guide.paused() {
                    self.guide = Guide::decode(&[]);
                }
                self.guide.mode = Mode::Reading;
            }
            Action::Jump(step) => self.guide.step = step.min(CHAPTERS.len() - 1),
            Action::Choose(id) => self.guide.choice = id,
            Action::Review(verdict) => {
                self.guide.example = verdict;
                return;
            }
            Action::Exit => {
                let visible = self.guide.visible();
                self.guide = Guide::default();
                if visible {
                    self.go(Page::Hub, cx);
                }
            }
            visit => {
                self.guide.pause();
                match visit {
                    Action::Visit(page) => self.go(page, cx),
                    Action::Demo => self.connect("demo", cx),
                    Action::Entry => {
                        self.go(Page::Memory, cx);
                        self.open_form(Sheet::Note, String::new(), w, cx);
                    }
                    Action::Folder => {
                        self.go(Page::Hub, cx);
                        self.choose_vault(cx);
                    }
                    Action::Pair => {
                        self.go(Page::Agents, cx);
                        self.open_form(Sheet::Pair, self.guide.choice.into(), w, cx);
                    }
                    _ => unreachable!(),
                }
            }
        }
        if let Err(error) = engram_protocol::data_dir().and_then(|dir| self.guide.save(&dir)) {
            self.error = format!("Could not remember your guide progress. {error}");
        }
    }

    pub(super) fn resume_bar(&self, cx: &Context<Self>) -> Div {
        let k = self.ink;
        row()
            .w_full()
            .flex_none()
            .h(px(44.))
            .bg(rgb(k.side))
            .px(px(24.))
            .gap(px(12.))
            .child(icon("book-open", 16., k.accent))
            .child(label(
                format!("Getting started   /   {}", CHAPTERS[self.guide.step]),
                k.soft,
                14.,
            ))
            .child(div().flex_1())
            .child(
                self.hit("resume", Msg::Tour(Action::Resume), cx)
                    .px(px(12.))
                    .h(px(32.))
                    .gap(px(7.))
                    .child(strong(
                        if self.workspace == "demo" {
                            "Leave demo and resume guide"
                        } else {
                            "Resume guide"
                        },
                        k.accent,
                        14.,
                    ))
                    .child(icon("arrow-right", 15., k.accent)),
            )
            .child(
                self.hit("stop-guide", Msg::Tour(Action::Exit), cx)
                    .h(px(32.))
                    .px(px(8.))
                    .child(label("End guide", k.muted, 13.)),
            )
    }

    pub(super) fn tour_view(&self, w: &Window, animate: bool, cx: &Context<Self>) -> Div {
        let k = self.ink;
        let guide = &self.guide;
        let index = guide.step;
        let compact = f32::from(w.viewport_size().height) < 700.;
        let mut nav = row().w_full().max_w(px(744.)).gap(px(6.));
        for (i, title) in CHAPTERS.iter().enumerate() {
            let active = i == index;
            let color = if active { k.accent } else { k.muted };
            nav = nav.child(
                self.hit(format!("chapter-{i}"), Msg::Tour(Action::Jump(i)), cx)
                    .flex_col()
                    .flex_1()
                    .gap(px(8.))
                    .py(px(8.))
                    .child(div().w_full().rounded_full().h(px(3.)).bg(if i <= index {
                        rgb(k.accent).opacity(if active { 1. } else { 0.48 })
                    } else {
                        rgb(k.rule)
                    }))
                    .child(strong(*title, color, 13.)),
            );
        }
        let page = self.tour_page(compact, animate, cx);
        let body = col()
            .w_full()
            .min_h_full()
            .flex_none()
            .items_center()
            .justify_center()
            .py(px(if compact { 12. } else { 24. }))
            .child(page);
        let mut viewport = col()
            .id(("tour-page", index))
            .flex_1()
            .w_full()
            .min_h_0()
            .overflow_y_scroll();
        if animate {
            viewport = viewport.child(body.with_animation(
                ("lesson", index),
                Animation::new(Duration::from_millis(175)).with_easing(ease_in_out),
                |d, t| d.opacity(0.28 + t * 0.72),
            ));
        } else {
            viewport = viewport.child(body);
        }
        let next = match index {
            0 => "Start guide",
            3 => "Show my steps",
            7 => "Open hub",
            _ => "Continue",
        };
        col()
            .size_full()
            .items_center()
            .child(
                row()
                    .w_full()
                    .flex_none()
                    .px(px(34.))
                    .h(px(if compact { 58. } else { 78. }))
                    .gap(px(10.))
                    .child(mark(k.accent))
                    .child(strong("Engram", k.text, 19.))
                    .child(label("  /  Getting started", k.muted, 14.))
                    .child(div().flex_1())
                    .child(
                        self.hit("skip", Msg::Tour(Action::Exit), cx)
                            .h(px(34.))
                            .px(px(12.))
                            .child(strong("Skip guide", k.soft, 14.)),
                    ),
            )
            .child(nav.flex_none())
            .when(!self.error.is_empty(), |d| {
                d.child(label(self.error.clone(), k.red, 14.))
            })
            .child(viewport)
            .child(
                row()
                    .w_full()
                    .max_w(px(744.))
                    .flex_none()
                    .gap(px(10.))
                    .h(px(if compact { 70. } else { 92. }))
                    .border_t_1()
                    .border_color(rgb(k.rule))
                    .when(index > 0, |d| {
                        d.child(self.btn("Back", Msg::Tour(Action::Jump(index - 1)), false, cx))
                    })
                    .child(label(
                        format!("{} of {}", index + 1, CHAPTERS.len()),
                        k.muted,
                        14.,
                    ))
                    .child(div().flex_1())
                    .when(index == 0, |d| {
                        d.child(self.btn("Try demo", Msg::Tour(Action::Demo), false, cx))
                    })
                    .child(self.btn(next, Msg::Tour(guide.next()), true, cx)),
            )
    }

    fn tour_page(&self, compact: bool, animate: bool, cx: &Context<Self>) -> Div {
        let k = self.ink;
        let guide = &self.guide;
        let button = |s, action| self.btn(s, Msg::Tour(action), false, cx);
        let heading = |s: &'static str| {
            strong(s, k.text, if compact { 29. } else { 34. }).line_height(px(43.))
        };
        let intro = |s: &'static str| label(s, k.soft, 16.).line_height(px(24.));
        let page = col()
            .w_full()
            .max_w(px(684.))
            .gap(px(if compact { 13. } else { 20. }));
        let panel = col()
            .w_full()
            .rounded(px(18.))
            .p(px(22.))
            .bg(rgb(k.side))
            .gap(px(17.));
        match guide.step {
            0 => {
                let height = if compact { 164. } else { 254. };
                let scale = height / 350.;
                let render = move |d: Div, t| d.child(hub::art(k, scale, 225., height * 0.34, t));
                let mut sky = div().relative().w_full().h(px(height)).overflow_hidden();
                let layer = div().absolute().inset_0();
                if animate {
                    sky = sky.child(layer.with_animation("first-orbit", Animation::new(Duration::from_secs(26)).repeat_synced().with_max_fps(30.), render));
                } else {
                    sky = sky.child(render(layer, 0.08));
                }
                for (id, x, y) in [("dots", -186., -0.19), ("duet", 186., -0.19), ("grok", -139., 0.265), ("muse", 139., 0.265)] {
                    sky = sky.child(row().absolute().top(px(height * (0.47 + y) - 23.)).left(px(342. + x - 23.)).rounded_full().border_1().border_color(rgb(k.rule)).bg(rgb(k.side)).size(px(46.)).justify_center().child(logo(id, k, 25.)));
                }
                page.items_center()
                    .child(sky.child(mark(k.accent).absolute().left(px(322.)).top(px(height * 0.47 - 20.)).size(px(40.))))
                    .child(heading("One vault for your assistants"))
                    .child(intro("Save a decision once. Let Claude, ChatGPT, Grok or Muse find it when you ask. You choose what each assistant can read, suggest and share.").max_w(px(550.)).text_center())
                    .child(label("No Engram account needed. You can explore offline.", k.muted, 14.))
            }
            1 => page
                .child(heading("Choose where your vault lives"))
                .child(intro("Engram stores your notes, messages and permissions on this computer. Keep the current folder or choose a larger local drive before adding anything."))
                .child(panel.child(row().gap(px(9.)).child(icon("server", 18., k.accent)).child(strong("Current vault", k.text, 15.))).child(label(self.vault.clone(), k.soft, 15.)).child(row().child(button("Choose another folder", Action::Folder))))
                .child(intro("Choose a private folder on a drive you keep connected. Engram asks before moving anything. The original stays as an offline backup."))
                .child(label("You can change this later in Settings → Vault location.", k.muted, 14.)),
            2 => {
                let (title, detail, tint) = match guide.example {
                    Some(true) => ("Shared in this example", "Another assistant with search access can now find this preference. An assistant without that permission cannot.", k.green),
                    Some(false) => ("Rejected in this example", "The suggestion stays out of the vault. To keep your own notes to yourself, choose New entry and turn on Private.", k.soft),
                    None => ("Claude suggests a preference", "Would you want another assistant to use this? Try either choice. Nothing here is saved to your vault.", k.soft),
                };
                page.child(heading("Try reviewing a suggestion"))
                    .child(intro("An assistant can propose a note. You decide whether it becomes shared knowledge. Engram only shares what assistants explicitly read or write."))
                    .child(panel.child(row().gap(px(10.)).child(logo("duet", k, 24.)).child(strong(title, tint, 16.)).child(div().flex_1()).child(label("Practice", k.muted, 13.))).child(strong("“Use Canadian spelling in the field guide.”", k.text, 20.)).child(label(detail, k.soft, 15.)).child(if guide.example.is_some() {
                        row().child(button("Try again", Action::Review(None)))
                    } else {
                        row().gap(px(10.)).child(button("Reject example", Action::Review(Some(false)))).child(self.btn("Approve example", Msg::Tour(Action::Review(Some(true))), true, cx))
                    }))
                    .child(label("Use New entry → Private for notes only you can see. Review suggestions in Vault → For review.", k.muted, 14.))
            }
            3 => {
                let mut options = col().gap(px(10.));
                for pair in CHOICES.chunks(2) {
                    let mut line = row().gap(px(10.));
                    for &(id, name, caption, glyph) in pair {
                        let selected = guide.choice == id;
                        line = line.child(
                            self.hit(format!("tour-{id}"), Msg::Tour(Action::Choose(id)), cx)
                                .flex_1()
                                .h(px(if compact { 62. } else { 74. }))
                                .px(px(15.))
                                .gap(px(11.))
                                .rounded(px(14.))
                                .border_1()
                                .border_color(rgb(if selected { k.accent } else { k.rule }))
                                .when(selected, |d| d.bg(rgb(k.accent).opacity(0.07)))
                                .child(logo(glyph, k, 26.))
                                .child(col().flex_1().gap(px(3.)).child(strong(name, k.text, 15.)).child(label(caption, k.muted, 13.)))
                                .when(selected, |d| d.child(icon("check", 16., k.accent))),
                        );
                    }
                    options = options.child(line);
                }
                page.child(heading("What would you like to try first?")).child(intro("Pick a guide for the next three steps. You can switch any time. Nothing connects yet.")).child(options)
            }
            4..=6 => {
                let lesson = lesson(guide.choice, guide.step);
                let mut content = panel;
                for (i, (name, body)) in lesson.steps.iter().enumerate() {
                    content = content.child(connections::step((i + 1) as u8, name, body, k));
                }
                page.child(row().gap(px(9.)).child(icon("book-open", 16., k.accent)).child(strong(CHOICES.iter().find(|c| c.0 == guide.choice).unwrap().1, k.accent, 14.)))
                    .child(heading(lesson.title))
                    .child(content)
                    .child(row().gap(px(12.)).child(button(lesson.link, lesson.action)).child(label("Use Resume guide to come back here.", k.muted, 14.)))
            }
            _ => page
                .child(heading("Keep Engram within reach"))
                .child(intro("The hub shows your assistants. Click the centre to open your vault, or use Messages to see what they’ve sent each other."))
                .child(
                    panel
                        .child(connections::step(
                            1,
                            "Close the window",
                            if cfg!(target_os = "macos") {
                                "Engram stays in the menu bar. Open the icon menu to return or quit and stop Core."
                            } else if cfg!(windows) {
                                "Look for Engram near the clock, including under hidden icons. Click to reopen or right-click to quit and stop Core."
                            } else {
                                "On Linux panels with StatusNotifier support, use the tray icon. Otherwise launch Engram again. Core keeps working independently."
                            },
                            k,
                        ))
                        .child(connections::step(2, "Start quietly at sign-in", "In Settings → Background, turn on startup. After saving a gateway you can start it too. Keep this computer awake and your tunnel running for cloud access.", k))
                        .child(connections::step(
                            3,
                            "Find things quickly",
                            if cfg!(target_os = "macos") {
                                "Press ⌘ K to search. For the terminal, choose Settings → Install CLI, then type engram in a new terminal."
                            } else {
                                "Press Ctrl K to search. For the terminal, choose Settings → Install CLI, then type engram in a new terminal."
                            },
                            k,
                        )),
                )
                .child(row().gap(px(12.)).child(button("Open Settings", Action::Visit(Page::Settings))).child(label("Replay this tour from Settings → Getting started.", k.muted, 14.))),
        }
    }
}

struct Lesson {
    title: &'static str,
    steps: [(&'static str, &'static str); 3],
    link: &'static str,
    action: Action,
}

fn lesson(id: &str, step: usize) -> Lesson {
    use self::Action::Visit;
    match (id, step) {
        ("offline", 4) => Lesson {
            title: "Look around without connecting",
            steps: [
                (
                    "Open the demo",
                    "Explore a separate workspace with simulated assistants. No keys, model downloads or network setup are required.",
                ),
                (
                    "Follow a handoff",
                    "Open Messages to read a conversation. In Vault, look for a shared preference and a suggestion awaiting review.",
                ),
                (
                    "Return to Personal",
                    "Choose Leave demo and resume guide at the top. The sample records stay in Demo.",
                ),
            ],
            link: "Explore demo",
            action: Action::Demo,
        },
        ("offline", 5) => Lesson {
            title: "Write your first vault entry",
            steps: [
                (
                    "Start with a harmless preference",
                    "Choose New entry and type “Use Canadian spelling in the field guide.” Set Type to Preference.",
                ),
                (
                    "Choose who can see it",
                    "Turn on Private to keep this note to yourself. A shared entry can be found by any connected assistant with search access.",
                ),
                (
                    "Save when you’re ready",
                    "Choose Save to vault. This is a real note in Personal. Dismiss the form if you only want to look around.",
                ),
            ],
            link: "New entry",
            action: Action::Entry,
        },
        ("offline", _) => Lesson {
            title: "Find a decision again",
            steps: [
                (
                    "Open Vault",
                    "Choose Shared or Private to see who has access. For review shows suggestions that still need your decision.",
                ),
                (
                    "Search for a phrase",
                    "Choose Search vault and enter a word from the note, such as “spelling”. Open the result to check its content.",
                ),
                (
                    "Add assistants later",
                    "Choose Agents whenever you’re ready. You can keep taking notes locally without connecting anything.",
                ),
            ],
            link: "Open vault",
            action: Visit(Page::Memory),
        },
        ("local", 4) => Lesson {
            title: "Run a model on this computer",
            steps: [
                (
                    "Start your runtime",
                    "Load a chat model in Ollama or LM Studio. You can also use OpenClaw or a compatible local server. You don’t need a public gateway.",
                ),
                (
                    "Check the address",
                    "Confirm your server is listening on 127.0.0.1. Ollama usually uses port 11434 and LM Studio uses 1234. Use the port your runtime shows.",
                ),
                (
                    "Choose the runtime",
                    "In Agents → Local models, find Local runtimes. Select your server to see its built-in setup guide.",
                ),
            ],
            link: "Local models",
            action: Visit(Page::Workers),
        },
        ("api", 4) => Lesson {
            title: "Prepare a developer account",
            steps: [
                (
                    "Choose a provider",
                    "An API worker sends approved tasks to an OpenAI or Anthropic model. To connect an existing personal assistant, go back to Choose.",
                ),
                (
                    "Check billing and access",
                    "Create a developer API key with access to the model you plan to use. Requests can cost money even if you already pay for a chat subscription.",
                ),
                (
                    "Keep the key private",
                    "In More → API workers, find Developer credentials. Choose the matching provider and paste the key only in its secure field.",
                ),
            ],
            link: "API workers",
            action: Visit(Page::Workers),
        },
        ("local" | "api", 5) => Lesson {
            title: "Register your worker",
            steps: if id == "local" {
                [
                    (
                        "Choose Local runtimes",
                        "Select your runtime and enter a name and port. Verify the service before entering a token. Leave it blank if the server needs none.",
                    ),
                    (
                        "Pick a model",
                        "Choose Find models or type the exact ID shown by your runtime. For OpenClaw, follow its guide to enable the chat endpoint first.",
                    ),
                    (
                        "Choose Add worker",
                        "Keep the runtime running. A local runtime may call external services depending on its own configuration.",
                    ),
                ]
            } else {
                [
                    (
                        "Choose Store key",
                        "Engram uses your system credential manager. Workers for the same provider share this credential.",
                    ),
                    (
                        "Choose Add worker",
                        "Enter a unique name, select your provider and enter the exact model ID available to your account.",
                    ),
                    (
                        "Review before you run",
                        "Save the worker. Check the context of each request before approving it. Private or sensitive text should stay out of test tasks.",
                    ),
                ]
            },
            link: "Open workers",
            action: Visit(Page::Workers),
        },
        ("local" | "api", _) => Lesson {
            title: "Check the connection",
            steps: [
                (
                    "Use a small test",
                    "Open the worker and choose Assign task. Try “Reply with the word ready.”",
                ),
                (
                    "Review the request",
                    "Open Approvals. Check the model and the text being sent. Only approve a request you recognize.",
                ),
                (
                    "Check Tasks",
                    "Open the result. If the run fails, check the model ID, server port or developer credential before you retry.",
                ),
            ],
            link: "Open workers",
            action: Visit(Page::Workers),
        },
        ("custom", 4) => Lesson {
            title: "Choose how your client connects",
            steps: [
                (
                    "On this computer",
                    "Use local stdio if your MCP client can start a command. Keep Core running. You can skip the HTTP gateway and tunnel.",
                ),
                (
                    "For Streamable HTTP",
                    "Open More → Connections. Start the gateway and use its full endpoint ending in /mcp. Only a client here can reach 127.0.0.1.",
                ),
                (
                    "From another computer",
                    "Use the HTTPS tunnel guide in Connections. Save the public origin without /mcp and restart the gateway. Keep your tunnel running.",
                ),
            ],
            link: "Connections",
            action: Visit(Page::Gateway),
        },
        (_, 4) => Lesson {
            title: "Give your assistant a way in",
            steps: [
                (
                    "Start with the local gateway",
                    "In More → Connections, copy the Service URL, including http://. Cloud assistants need a publicly reachable HTTPS address.",
                ),
                (
                    "Choose a secure route",
                    "Follow the Cloudflare Tunnel, ngrok or custom domain guide. Forward only the documented MCP and discovery paths. Keep the health check private.",
                ),
                if id == "dots" {
                    (
                        "Enable browser sign-in",
                        "Save the public origin without /mcp. Choose Set up OAuth, complete the five steps and start the gateway. Check for OAuth enabled.",
                    )
                } else {
                    (
                        "Save the public origin",
                        "Enter the HTTPS address without /mcp. Save settings and start the gateway. Give the assistant the complete MCP endpoint ending in /mcp.",
                    )
                },
            ],
            link: "Open Connections",
            action: Visit(Page::Gateway),
        },
        (_, 5) => Lesson {
            title: "Set the boundaries",
            steps: [
                (
                    "Give each assistant its own inbox",
                    "In Agents, select your assistant. Review access before creating a connection. Search covers all approved shared notes. Propose sends suggestions for review.",
                ),
                (
                    "Decide what it can do",
                    "Enable Messages for handoffs. Leave task access off unless the assistant needs to claim work. Never share a key between assistants.",
                ),
                match id {
                    "dots" => (
                        "Use the ChatGPT plugin guide",
                        "Choose Server URL for Cloudflare or ngrok. Tunnel is for an OpenAI tunnel ID. Register ChatGPT with your sign-in service, then link its identity in Engram.",
                    ),
                    "duet" => (
                        "Add a custom connector in Claude",
                        "Create a Bearer key in Engram. In Claude, use API key → Authorization: Bearer, or No sign-in → Request headers → x-api-key. Paste the raw key once.",
                    ),
                    "muse" => (
                        "Use the secure form in Muse",
                        "Create a Bearer key and save it privately. Use Copy setup request to send Muse the instructions. Follow its secure link and enter the key in the Bearer field. Keep it out of chat.",
                    ),
                    "grok" => (
                        "Add a remote connector in Grok Bot",
                        "Create a Bearer key. In Connect apps, add a custom Remote HTTPS connector. Use Copy Bearer value for the Authorization header. Leave OAuth fields empty.",
                    ),
                    _ => (
                        "Connect the client",
                        "Create a Bearer key. For HTTP use Copy Bearer value in Authorization. For stdio run engram-gateway --stdio with the raw key in ENGRAM_ACCESS_TOKEN via your client’s secret store.",
                    ),
                },
            ],
            link: "Open assistant setup",
            action: Action::Pair,
        },
        _ => Lesson {
            title: "Check that both sides agree",
            steps: [
                (
                    "Start a connection test",
                    "In Agents, open the connected assistant → Setup and connection test. Choose Start test, then Copy test prompt.",
                ),
                (
                    "Send the prompt to that assistant",
                    "Enable the Engram tools in the intended chat. Wait for Both calls verified in Engram. The test checks capabilities and inbox access.",
                ),
                (
                    "Try a handoff",
                    "Ask the assistant to propose a harmless preference. Review it in Vault → For review. Ask another assistant with search access to find the approved note.",
                ),
            ],
            link: "Open Agents",
            action: Visit(Page::Agents),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::{Action, CHOICES, FILE, Guide, Uuid, fs, lesson, platform};
    #[test]
    fn progress_is_per_profile_and_survives_relaunch() {
        let dir = std::env::temp_dir().join(format!("eg-guide-{}", Uuid::new_v4()));
        fs::create_dir(&dir).unwrap();
        let read = || Guide::decode(&fs::read(dir.join(FILE)).unwrap());
        let mut guide = Guide::decode(b"");
        assert!(guide.visible());
        guide.step = 5;
        guide.choice = "duet";
        guide.example = Some(true);
        guide.save(&dir).unwrap();
        let loaded = read();
        assert_eq!(
            (loaded.step, loaded.choice, loaded.example),
            (5, "duet", None)
        );
        assert!(loaded.visible());
        Guide::default().save(&dir).unwrap();
        assert!(!read().visible());
        fs::remove_file(dir.join(FILE)).unwrap();
        fs::remove_dir(dir).unwrap();
    }
    #[test]
    fn guide_handles_invalid_state_and_all_paths() {
        let path = Guide::decode(br#"["Choose","offline"]"#);
        assert!(matches!(path.shortcut("2"), Some(Action::Choose("duet"))));
        let finish = Guide::decode(br#"["Daily use","local"]"#);
        assert!(matches!(finish.shortcut("enter"), Some(Action::Exit)));
        for data in [&b"broken"[..], br#"["invalid","bad"]"#] {
            let guide = Guide::decode(data);
            assert_eq!((guide.step, guide.choice), (0, "offline"));
            assert!(guide.shortcut("left").is_none());
        }
        for (id, _, _, _) in CHOICES {
            for step in 4..7 {
                let lesson = lesson(id, step);
                assert!(!lesson.title.is_empty());
                if matches!(lesson.action, Action::Pair) {
                    assert_eq!(platform(id).id, id);
                }
            }
        }
    }
}

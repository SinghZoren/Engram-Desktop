//! Home shows the actual team. Before the first connection the same positions
//! are shortcuts to setup. The backdrop is a procedural GPUI canvas.
use super::*;
use std::f32::consts::TAU;

struct Node {
    title: String,
    glyph: String,
    action: Msg,
    active: bool,
    running: bool,
}

impl Ui {
    pub(super) fn topbar(&self, width: f32, cx: &Context<Self>) -> Div {
        let k = self.ink;
        let demo = self.workspace == "demo";
        let group_tab = !demo && width >= 850.;
        let compact = width < if group_tab { 1160. } else { 1070. };
        let unread = || {
            div()
                .size(px(7.))
                .ml(px(6.))
                .rounded_full()
                .bg(rgb(k.accent))
        };
        let mut tabs = row().gap(px(if compact { 2. } else { 8. }));
        for (page, title) in [
            (Page::Hub, "Hub"),
            (Page::Memory, "Vault"),
            (Page::Inbox, "Messages"),
            (Page::Group, "Group chat"),
            (Page::Agents, "Agents"),
        ] {
            if page == Page::Group && !group_tab {
                continue;
            }
            let current = self.page == page;
            tabs = tabs.child(
                self.hit(format!("nav-{title}"), Msg::Go(page), cx)
                    .h(px(34.))
                    .px(px(if compact { 9. } else { 15. }))
                    .rounded_full()
                    .when(current, |d| d.bg(rgb(k.active)))
                    .child(strong(title, if current { k.text } else { k.muted }, 14.))
                    .when(page == Page::Group && self.chat.unread, |d| {
                        d.child(unread())
                    }),
            );
        }
        let secondary = !(group_tab && self.page == Page::Group)
            && !matches!(
                self.page,
                Page::Hub | Page::Agents | Page::Inbox | Page::Memory
            );
        tabs = tabs.child(
            self.hit("more", open(Sheet::Menu, ""), cx)
                .gap(px(6.))
                .h(px(34.))
                .px(px(12.))
                .rounded_full()
                .when(secondary, |d| d.bg(rgb(k.active)))
                .child(strong(
                    if secondary && !compact {
                        self.page.label()
                    } else {
                        "More"
                    },
                    if secondary { k.text } else { k.muted },
                    14.,
                ))
                .child(icon("chevron-down", 13., k.muted))
                .when(!group_tab && self.chat.unread, |d| d.child(unread())),
        );
        let pending = list(&self.data, "approvals")
            .iter()
            .filter(|a| a["status"] == "pending")
            .count()
            + list(&self.data["group"], "requests")
                .iter()
                .filter(|s| matches!(string(s, "outcome"), "requested" | "prepared"))
                .count();
        let mut actions = row()
            .gap(px(7.))
            .flex_1()
            .justify_end()
            .child(self.small("search", open(Sheet::Search, ""), cx))
            .child(
                self.hit("requests", Msg::Go(Page::Approvals), cx)
                    .h(px(31.))
                    .px(px(6.))
                    .gap(px(4.))
                    .child(icon("shield-check", 18., k.soft))
                    .when(pending > 0 && !compact, |d| {
                        d.child(strong("Review", k.soft, 13.))
                    })
                    .when(pending > 0, |d| {
                        d.child(strong(pending.to_string(), k.accent, 12.))
                    }),
            )
            .child(self.small("settings", Msg::Go(Page::Settings), cx));
        let (title, action) = match self.page {
            Page::Tasks => ("New task", open(Sheet::NewTask, "")),
            Page::Inbox => ("Message", open(Sheet::Post, "")),
            Page::Group => ("Propose", open(Sheet::Group(GroupForm::Idea), "")),
            _ => ("New entry", open(Sheet::Note, "")),
        };
        {
            let t = self.hover.value("create");
            actions = actions.child(
                self.hit("create", action, cx)
                    .ml(px(6.))
                    .h(px(36.))
                    .rounded_full()
                    .gap(px(7.))
                    .px(px(if compact { 10. } else { 15. }))
                    .bg(rgb(k.active).blend(rgb(k.accent).opacity(0.18 * t)))
                    .child(icon("plus", 16., k.accent))
                    .when(!compact, |d| d.child(strong(title, k.text, 14.))),
            );
        }
        row()
            .w_full()
            .flex_none()
            .h(px(72.))
            .px(px(if compact { 16. } else { 30. }))
            .child(
                row().flex_1().child(
                    self.hit("space", open(Sheet::Workspace, ""), cx)
                        .gap(px(10.))
                        .h(px(38.))
                        .px(px(5.))
                        .child(mark(k.accent))
                        .child(strong("Engram", k.text, 19.))
                        .when(demo || !compact, |d| {
                            d.child(label(if demo { "Demo" } else { "Personal" }, k.muted, 13.))
                        })
                        .child(icon("chevron-down", 14., k.muted)),
                ),
            )
            .child(tabs)
            .child(actions)
    }
    pub(super) fn more_menu(&self, cx: &Context<Self>) -> Div {
        let k = self.ink;
        let mut panel = col()
            .occlude()
            .w(px(286.))
            .p(px(9.))
            .gap(px(2.))
            .rounded(px(14.))
            .bg(rgb(k.side))
            .border_1()
            .border_color(rgb(k.rule))
            .shadow_lg();
        for (page, title, glyph) in PAGES {
            if page == Page::Group && self.workspace != "local" {
                continue;
            }
            if matches!(page, Page::Hub | Page::Agents | Page::Inbox | Page::Memory) {
                continue;
            }
            panel = panel.child(
                self.hit(title, Msg::Go(page), cx)
                    .gap(px(12.))
                    .h(px(41.))
                    .px(px(12.))
                    .child(icon(glyph, 17., k.soft))
                    .child(label(
                        title,
                        if self.page == page { k.accent } else { k.text },
                        14.,
                    )),
            );
        }
        div()
            .absolute()
            .inset_0()
            .occlude()
            .flex()
            .justify_center()
            .items_start()
            .pt(px(62.))
            .pl(px(232.))
            .child(
                div()
                    .id("dismiss-menu")
                    .absolute()
                    .inset_0()
                    .on_click(cx.listener(|ui, _, w, cx| ui.dispatch(Msg::Close, w, cx))),
            )
            .child(panel)
    }
    fn nodes(&self) -> Vec<Node> {
        let agents = list(&self.data, "agents");
        let mut nodes = vec![];
        for agent in agents.iter().filter(|a| a["enabled"] == 1).take(6) {
            let id = string(agent, "id");
            let contact = find(&self.data, "connections", id);
            let personal = !contact.is_null();
            let glyph = if personal {
                string(contact, "platform")
            } else if !string(agent, "runtime").is_empty() {
                string(agent, "runtime")
            } else {
                match string(agent, "provider") {
                    "openai" => "dots",
                    "anthropic" => "duet",
                    _ => "",
                }
            };
            let active = if personal {
                matches!(
                    health(contact, Utc::now().timestamp_millis()),
                    "Recently active" | "Authenticated"
                )
            } else {
                agent["provider"] == "mock"
            };
            nodes.push(Node {
                title: string(agent, "name").into(),
                glyph: glyph.into(),
                active,
                running: list(&self.data, "tasks")
                    .iter()
                    .any(|t| t["agent"] == id && t["status"] == "running"),
                action: open(
                    if personal {
                        Sheet::Contact
                    } else {
                        Sheet::WorkerDetails
                    },
                    id,
                ),
            });
        }
        if nodes.is_empty() && self.workspace == "local" {
            for id in ["dots", "duet", "grok", "muse", "custom", "cpu"] {
                nodes.push(Node {
                    title: match id {
                        "cpu" => "Local model",
                        "custom" => "Custom MCP",
                        _ => platform(id).name,
                    }
                    .into(),
                    glyph: id.into(),
                    action: if id == "cpu" {
                        Msg::Go(Page::Workers)
                    } else {
                        open(Sheet::Pair, id)
                    },
                    active: false,
                    running: false,
                });
            }
        }
        nodes
    }
    fn node(
        &self,
        n: Node,
        index: usize,
        x: f32,
        y: f32,
        scale: f32,
        cx: &Context<Self>,
    ) -> Stateful<Div> {
        let k = self.ink;
        let id = format!("agent-orbit-{index}");
        let t = self.hover.value(&id);
        let radius = (32. * scale).clamp(24., 36.) * (1. + 0.065 * t);
        let tint = match n.glyph.as_str() {
            "duet" => 0xfa926d,
            "muse" => 0x77afff,
            "cpu" => 0x9ed2c9,
            _ => k.text,
        };
        let mut disk = row()
            .relative()
            .flex_none()
            .justify_center()
            .rounded_full()
            .size(px(2. * radius))
            .border_1()
            .border_color(
                rgb(if n.running {
                    k.green
                } else if k.dark {
                    0x424651
                } else {
                    0xd3d7e1
                })
                .blend(rgb(k.accent).opacity(t * 0.94)),
            )
            .bg(linear_gradient(
                165.,
                linear_color_stop(rgb(if k.dark { 0x292d38 } else { 0xffffff }), 0.),
                linear_color_stop(rgb(if k.dark { 0x11131a } else { 0xeff2fb }), 1.),
            ))
            .shadow_md();
        if n.glyph.is_empty() {
            disk = disk.child(strong(
                n.title
                    .split_whitespace()
                    .filter_map(|s| s.chars().next())
                    .take(2)
                    .collect::<String>()
                    .to_uppercase(),
                k.text,
                radius * 0.7,
            ));
        } else if n.glyph == "cpu" {
            disk = disk.child(icon(
                "cpu",
                radius * 0.95,
                if k.dark { tint } else { k.text },
            ));
        } else {
            disk = disk.child(logo(&n.glyph, k, radius * 1.16));
        }
        if n.active || n.running {
            disk = disk.child(
                div()
                    .absolute()
                    .bottom(px(1.))
                    .right(px(2.))
                    .rounded_full()
                    .size(px(13.))
                    .border_2()
                    .border_color(rgb(k.paper))
                    .bg(rgb(if n.running { k.accent } else { k.green })),
            )
        }
        self.interactive(col(), id, n.action, cx)
            .absolute()
            .left(px(x - 78.))
            .top(px(y - radius))
            .w(px(156.))
            .items_center()
            .gap(px(9.))
            .cursor_pointer()
            .child(disk)
            .child(strong(n.title, k.text, 14.).max_w(px(152.)).truncate())
            .when(n.running, |d| d.child(label("Working", k.accent, 12.)))
    }
    pub(super) fn hub(&self, w: &Window, cx: &Context<Self>) -> Div {
        let k = self.ink;
        let width = f32::from(w.viewport_size().width);
        let header = if self.guide.paused() { 116. } else { 72. };
        let height = (f32::from(w.viewport_size().height) - header).max(500.);
        let demo = self.workspace == "demo";
        let nodes = self.nodes();
        let count = nodes.len();
        let setup = !demo && list(&self.data, "agents").iter().all(|a| a["enabled"] != 1);
        let h = (height - 215.).clamp(318., 640.);
        let scale = (h / 492.).min(width / 1040.).clamp(0.58, 1.18);
        let rx = (width * 0.337).min(372. * scale);
        let ry = (h * 0.36).min((h * 0.53 - 75.) / 0.86);
        let live =
            w.is_window_active() && self.motion && self.sheet.is_none() && !cx.reduce_motion();
        let mut sky = div()
            .relative()
            .w_full()
            .flex_none()
            .h(px(h))
            .overflow_hidden();
        let phase = self.phase.clone();
        let moving = move |d: Div, t: f32| {
            phase.set(t);
            d.child(art(k, scale, rx, ry, t))
        };
        let background = div().absolute().inset_0();
        if live {
            sky = sky.child(
                background.with_animation(
                    "current",
                    Animation::new(Duration::from_secs(24))
                        .repeat_synced()
                        .with_max_fps(30.),
                    moving,
                ),
            );
        } else {
            sky = sky.child(moving(background, self.phase.get()))
        }
        let radius = (34. + 3. * self.hover.value("hub-center")) * scale;
        sky = sky.child(
            self.hit("hub-center", Msg::Go(Page::Memory), cx)
                .absolute()
                .left(px(width * 0.5 - radius))
                .top(px(h * 0.47 - radius))
                .size(px(radius * 2.))
                .rounded_full()
                .justify_center()
                .cursor_pointer()
                .child(mark(if k.dark { 0xffccae } else { k.accent }).size(px(radius))),
        );
        for (index, node) in nodes.into_iter().enumerate() {
            let (ox, oy) = match count {
                1 => (-1., 0.),
                2 => [(-1., 0.), (1., 0.)][index],
                3 => [(-0.87, -0.50), (0.87, -0.50), (0., 0.86)][index],
                4 => [(-0.79, -0.62), (0.79, -0.62), (-0.79, 0.62), (0.79, 0.62)][index],
                5 => [
                    (-0.66, -0.75),
                    (0.66, -0.75),
                    (-0.90, 0.43),
                    (0.90, 0.43),
                    (0., 0.86),
                ][index],
                _ => [
                    (-0.62, -0.785),
                    (0.62, -0.785),
                    (-1., 0.),
                    (1., 0.),
                    (-0.62, 0.785),
                    (0.62, 0.785),
                ][index],
            };
            sky = sky.child(self.node(
                node,
                index,
                width * 0.5 + ox * rx,
                h * 0.47 + oy * ry,
                scale,
                cx,
            ));
        }
        let mut foot = col()
            .items_center()
            .gap(px(12.))
            .w_full()
            .flex_none()
            .pt(px(12.));
        if setup {
            foot = foot
                .child(strong("Connect your assistants", k.text, 29.))
                .child(label(
                    "Choose an agent above to share notes and search your vault.",
                    k.muted,
                    15.,
                ))
                .child(
                    self.hit("try", Msg::Switch("demo"), cx)
                        .mt(px(8.))
                        .h(px(42.))
                        .px(px(21.))
                        .gap(px(10.))
                        .rounded_full()
                        .bg(rgb(k.active))
                        .child(icon("play", 15., k.accent))
                        .child(strong("Try demo", k.text, 14.)),
                );
        } else {
            let prompt = self.prompt.clone();
            let focus = prompt.read(cx).focus_handle(cx);
            foot = foot
                .child(
                    row()
                        .w(px(610.))
                        .rounded(px(18.))
                        .shadow_md()
                        .border_1()
                        .border_color(rgb(k.rule))
                        .bg(rgb(k.side))
                        .gap(px(13.))
                        .h(px(68.))
                        .pl(px(20.))
                        .pr(px(14.))
                        .child(icon("search", 19., k.muted))
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .cursor_text()
                                .on_mouse_down(MouseButton::Left, move |_, w, cx| {
                                    focus.focus(w, cx)
                                })
                                .on_action(cx.listener(|ui, _: &input::NewLine, w, cx| {
                                    ui.dispatch(Msg::Compose, w, cx)
                                }))
                                .child(prompt),
                        )
                        .child(
                            self.hit("compose", Msg::Compose, cx)
                                .rounded_full()
                                .justify_center()
                                .size(px(38.))
                                .bg(rgb(k.accent))
                                .child(icon("arrow-right", 19., k.paper)),
                        ),
                )
                .child(
                    row()
                        .gap(px(20.))
                        .child(
                            self.hit("vault-link", Msg::Go(Page::Memory), cx)
                                .gap(px(8.))
                                .p(px(7.))
                                .child(icon("book-open", 16., k.accent))
                                .child(label("Open vault", k.soft, 14.)),
                        )
                        .child(
                            self.hit(
                                "all",
                                Msg::Go(if demo { Page::Workers } else { Page::Agents }),
                                cx,
                            )
                            .p(px(7.))
                            .gap(px(7.))
                            .child(icon("users", 15., k.muted))
                            .child(label(
                                if demo {
                                    "Demo workers"
                                } else {
                                    "Manage agents"
                                },
                                k.soft,
                                13.,
                            )),
                        )
                        .child(
                            self.hit(
                                "add",
                                if demo {
                                    Msg::Switch("local")
                                } else {
                                    Msg::Go(Page::Workers)
                                },
                                cx,
                            )
                            .p(px(6.))
                            .gap(px(7.))
                            .child(icon(if demo { "arrow-left" } else { "cpu" }, 15., k.muted))
                            .child(label(
                                if demo {
                                    "Exit demo"
                                } else {
                                    "Local models & workers"
                                },
                                k.soft,
                                13.,
                            )),
                        ),
                );
        }
        col()
            .items_center()
            .min_h(px(height))
            .justify_center()
            .child(sky)
            .child(foot)
            .child(
                row()
                    .w_full()
                    .px(px(35.))
                    .h(px(54.))
                    .gap(px(9.))
                    .child(dot(k.green))
                    .child(label("Core running", k.muted, 12.))
                    .child(div().flex_1())
                    .child(key(
                        if cfg!(target_os = "macos") {
                            "⌘ K"
                        } else {
                            "Ctrl K"
                        },
                        k,
                    ))
                    .child(label("Search", k.muted, 12.)),
            )
    }
}

pub(super) fn art(k: Ink, scale: f32, rx: f32, ry: f32, time: f32) -> impl IntoElement {
    canvas(
        |_, _, _| (),
        move |bounds, _, w, _| {
            let width = f32::from(bounds.size.width);
            let height = f32::from(bounds.size.height);
            let origin = bounds.origin + point(px(width * 0.5), px(height * 0.47));
            let at = |x: f32, y: f32| origin + point(px(x), px(y));
            let dot = |w: &mut Window, x: f32, y: f32, r: f32, color: u32| {
                w.paint_quad(
                    fill(
                        Bounds::new(at(x - r, y - r), size(px(2. * r), px(2. * r))),
                        rgba(color),
                    )
                    .corner_radii(px(r)),
                );
            };
            let phase = time * TAU;
            let ink = if k.dark { 0xa8b9de00 } else { 0x415a8800 };
            // A stable sequence of stars. It never changes while switching workspaces.
            let mut seed = 617u32;
            let mut sample = || {
                seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
                (seed >> 8) as f32 / 16777216.
            };
            for i in 0..490 {
                let x = (sample() - 0.5) * width;
                let y = (sample() - 0.47) * height;
                let fade = (1. - (y / (height * 0.48)).abs()).max(0.);
                let glow = (sample() * 125. + 15.) * fade;
                let color = ink + glow as u32;
                dot(w, x, y, if i % 18 == 0 { 1.35 } else { 0.73 }, color);
            }
            // Keep the glow inside the canvas even in the shorter welcome view.
            let glow_scale = scale.min(height * 0.46 / 244.);
            for i in (0..24).rev() {
                let r = (106. + i as f32 * 6.) * glow_scale;
                dot(w, 0., 0., r, if k.dark { 0xd3543602 } else { 0xfa784403 });
            }
            for (radius, alpha) in [(0.75, 27), (1., 65), (1.30, 22)] {
                let mut path = PathBuilder::stroke(px(1.));
                for i in 0..=192 {
                    let a = i as f32 * TAU / 192.;
                    let p = at(radius * rx * a.cos(), radius * ry * a.sin());
                    if i == 0 {
                        path.move_to(p)
                    } else {
                        path.line_to(p)
                    }
                }
                if let Ok(path) = path.build() {
                    w.paint_path(path, rgba(ink + alpha));
                }
                for offset in [0.28, 3.78] {
                    let a = phase + offset / radius;
                    let x = radius * rx * a.cos();
                    let y = radius * ry * a.sin();
                    dot(w, x, y, 5., ink + 26);
                    dot(w, x, y, 2.2, ink + 194);
                }
            }
            // Each strand is a tilted, rippling ellipse. Together they make a
            // slowly turning, woven surface with a translucent central opening.
            let radius = 116. * scale;
            dot(
                w,
                0.,
                0.,
                radius * 0.91,
                if k.dark { 0x2b1723fa } else { 0xffd6cbdc },
            );
            for ring in 0..52 {
                let z = ring as f32 / 52.;
                let angle = TAU * z + phase;
                let (sy, cy) = angle.sin_cos();
                let mut path = PathBuilder::stroke(px((1.25 * scale).max(0.9)));
                for i in 0..=116 {
                    let a = TAU * i as f32 / 116.;
                    let r = radius * (0.94 + 0.052 * (a * 3. + angle * 2. + phase).cos());
                    let x = a.cos() * r;
                    let y = a.sin() * r * (0.69 + 0.105 * (angle * 3. - phase * 2.).cos())
                        + 0.072 * r * (a * 3. + phase).sin();
                    let p = at(x * cy - y * sy, x * sy + y * cy);
                    if i == 0 {
                        path.move_to(p)
                    } else {
                        path.line_to(p)
                    }
                }
                if let Ok(path) = path.build() {
                    w.paint_path(
                        path,
                        linear_gradient(
                            145.,
                            linear_color_stop(
                                rgba(if k.dark { 0xffddbadf } else { 0xe96c20cf }),
                                0.,
                            ),
                            linear_color_stop(
                                rgba(if k.dark { 0xfd5351bc } else { 0xc42b57ac }),
                                1.,
                            ),
                        ),
                    );
                }
            }
        },
    )
    .size_full()
}

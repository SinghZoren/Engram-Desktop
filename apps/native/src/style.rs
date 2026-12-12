use crate::catalog::platform;
use gpui::{prelude::*, *};

pub const SANS: &str = if cfg!(target_os = "windows") {
    "Segoe UI"
} else if cfg!(target_os = "macos") {
    ".SystemUIFont"
} else {
    "DejaVu Sans"
};
pub const SERIF: &str = if cfg!(target_os = "linux") {
    "DejaVu Serif"
} else {
    "Georgia"
};
#[derive(Copy, Clone)]
pub struct Ink {
    pub paper: u32,
    pub side: u32,
    pub text: u32,
    pub soft: u32,
    pub muted: u32,
    pub rule: u32,
    pub hover: u32,
    pub active: u32,
    pub accent: u32,
    pub green: u32,
    pub red: u32,
    pub dark: bool,
}
impl Ink {
    pub fn new(dark: bool) -> Self {
        if dark {
            Self {
                paper: 0x1b1e20,
                side: 0x151719,
                text: 0xf0eee7,
                soft: 0xc6c7c5,
                muted: 0x9fa4a5,
                rule: 0x35393a,
                hover: 0x282c2e,
                active: 0x37332f,
                accent: 0xff9266,
                green: 0x72c4a0,
                red: 0xf58979,
                dark,
            }
        } else {
            Self {
                paper: 0xfefdf9,
                side: 0xf3f2ec,
                text: 0x242825,
                soft: 0x494e49,
                muted: 0x6b716c,
                rule: 0xe2e3db,
                hover: 0xf6f5ef,
                active: 0xe4e5dc,
                accent: 0xb54420,
                green: 0x237555,
                red: 0xb53730,
                dark,
            }
        }
    }
    pub fn status(self, label: &str) -> u32 {
        match label {
            "Completed" | "Recently active" | "Ready" | "Approved" | "Received"
            | "Acknowledged" | "Authenticated" | "Running" | "Reachable" => self.green,
            "Revoked" | "Failed" | "Rejected" => self.red,
            "Pending" | "Needs approval" | "Queued" | "Waiting" => self.accent,
            _ => self.muted,
        }
    }
}
pub fn icon(id: &str, s: f32, c: u32) -> Svg {
    let bytes: &[u8] = match id {
        "activity" => include_bytes!("../icons/activity.svg"),
        "arrow-left" => include_bytes!("../icons/arrow-left.svg"),
        "arrow-right" => include_bytes!("../icons/arrow-right.svg"),
        "arrow-up-right" => include_bytes!("../icons/arrow-up-right.svg"),
        "book-open" => include_bytes!("../icons/book-open.svg"),
        "cable" => include_bytes!("../icons/cable.svg"),
        "check" => include_bytes!("../icons/check.svg"),
        "chevron-down" => include_bytes!("../icons/chevron-down.svg"),
        "chevron-right" => include_bytes!("../icons/chevron-right.svg"),
        "chevrons-up-down" => include_bytes!("../icons/chevrons-up-down.svg"),
        "circle-check" => include_bytes!("../icons/circle-check.svg"),
        "circle-dot" => include_bytes!("../icons/circle-dot.svg"),
        "circle" => include_bytes!("../icons/circle.svg"),
        "copy" => include_bytes!("../icons/copy.svg"),
        "cpu" => include_bytes!("../icons/cpu.svg"),
        "dots" => include_bytes!("../icons/dots.svg"),
        "duet" => include_bytes!("../icons/duet.svg"),
        "grok" => include_bytes!("../icons/grok.svg"),
        "inbox" => include_bytes!("../icons/inbox.svg"),
        "key-round" => include_bytes!("../icons/key-round.svg"),
        "list-checks" => include_bytes!("../icons/list-checks.svg"),
        "lmstudio" => include_bytes!("../icons/lmstudio.svg"),
        "lock" => include_bytes!("../icons/lock.svg"),
        "messages-square" => include_bytes!("../icons/messages-square.svg"),
        "moon" => include_bytes!("../icons/moon.svg"),
        "muse" => include_bytes!("../icons/muse.svg"),
        "notebook-text" => include_bytes!("../icons/notebook-text.svg"),
        "ollama" => include_bytes!("../icons/ollama.svg"),
        "openclaw" => include_bytes!("../icons/openclaw.svg"),
        "panel-left" => include_bytes!("../icons/panel-left.svg"),
        "play" => include_bytes!("../icons/play.svg"),
        "plus" => include_bytes!("../icons/plus.svg"),
        "repeat-2" => include_bytes!("../icons/repeat-2.svg"),
        "search" => include_bytes!("../icons/search.svg"),
        "settings" => include_bytes!("../icons/settings.svg"),
        "shield-check" => include_bytes!("../icons/shield-check.svg"),
        "square-pen" => include_bytes!("../icons/square-pen.svg"),
        "sun" => include_bytes!("../icons/sun.svg"),
        "users" => include_bytes!("../icons/users.svg"),
        "x" => include_bytes!("../icons/x.svg"),
        _ => include_bytes!("../icons/unplug.svg"),
    };
    svg().data(bytes).size(px(s)).flex_none().text_color(rgb(c))
}
pub fn logo(id: &str, ink: Ink, s: f32) -> Div {
    let p = platform(id);
    let color = if id == "duet" {
        0xd06441
    } else if id == "muse" {
        if ink.dark { 0x75a0ff } else { p.color }
    } else if id == "openclaw" {
        0xd5493b
    } else {
        ink.text
    };
    row().size(px(s)).justify_center().flex_none().child(icon(
        if id == "custom" { "unplug" } else { id },
        s * 0.88,
        color,
    ))
}
pub fn mark(c: u32) -> Svg {
    svg().data(br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 36 34"><path d="M0 10 19 0 36 9 29 13 19 8 7 14zm0 9 19-10 17 9-7 4-10-5-12 6zm0 9 19-10 17 9-7 4-10-5-12 6z"/></svg>"#).size(px(25.)).text_color(rgb(c))
}
pub fn row() -> Div {
    div().flex().flex_row().items_center().min_w_0()
}
pub fn col() -> Div {
    div().flex().flex_col().min_w_0()
}
pub fn label(s: impl Into<SharedString>, c: u32, n: f32) -> Div {
    div()
        .text_size(px(n))
        .line_height(px((n * 1.42).round()))
        .text_color(rgb(c))
        .child(s.into())
}
pub fn strong(s: impl Into<SharedString>, c: u32, n: f32) -> Div {
    label(s, c, n).font_weight(FontWeight::SEMIBOLD)
}
pub fn display(s: impl Into<SharedString>, ink: Ink) -> Div {
    label(s, ink.text, 39.)
        .font_family(SERIF)
        .line_height(px(48.))
}
pub fn dot(c: u32) -> Div {
    div().flex_none().bg(rgb(c)).size(px(6.)).rounded_full()
}
pub fn status(s: &str, ink: Ink) -> Div {
    let c = ink.status(s);
    row()
        .gap(px(7.))
        .child(dot(c))
        .child(label(s.to_owned(), c, 13.))
}
pub fn rule(ink: Ink) -> Div {
    div().w_full().h(px(1.)).flex_none().bg(rgb(ink.rule))
}
pub fn section(s: impl Into<SharedString>, ink: Ink) -> Div {
    row()
        .h(px(42.))
        .flex_none()
        .border_b_1()
        .border_color(rgb(ink.rule))
        .child(strong(s, ink.muted, 12.))
}
pub fn blank(title: &str, detail: &str, ink: Ink) -> Div {
    col()
        .items_center()
        .justify_center()
        .py(px(75.))
        .gap(px(10.))
        .child(icon("inbox", 29., ink.muted))
        .child(strong(title.to_owned(), ink.text, 18.))
        .child(
            label(detail.to_owned(), ink.muted, 14.)
                .max_w(px(430.))
                .text_center(),
        )
}
pub fn initials(text: &str, ink: Ink) -> Div {
    let initial: String = text
        .split_whitespace()
        .filter_map(|s| s.chars().next())
        .take(2)
        .collect::<String>()
        .to_uppercase();
    row()
        .flex_none()
        .size(px(30.))
        .justify_center()
        .rounded_full()
        .bg(rgb(ink.active))
        .child(strong(initial, ink.soft, 12.))
}
pub fn key(s: &str, ink: Ink) -> Div {
    label(s.to_owned(), ink.muted, 11.)
        .px(px(5.))
        .rounded(px(4.))
        .border_1()
        .border_color(rgb(ink.rule))
}
pub fn landscape(ink: Ink) -> Div {
    let graphite = if ink.dark { 0xaebfb7 } else { 0x465e57 };
    div()
        .relative()
        .w(px(348.))
        .h(px(132.))
        .flex_none()
        .child(
            div()
                .absolute()
                .left(px(132.))
                .top(px(22.))
                .size(px(47.))
                .rounded_full()
                .bg(rgb(if ink.dark { 0xd36a44 } else { 0xef7549 })),
        )
        .child(
            svg()
                .data(include_bytes!("../icons/ridge.svg"))
                .absolute()
                .inset_0()
                .w_full()
                .h_full()
                .text_color(rgb(graphite)),
        )
}

// Native input and UTF-16 selection adapted from GPUI 0.3.0 examples/input.rs.
// Copyright Zed Industries and contributors, Apache-2.0. See ../GPUI-LICENSE.
// Engram adds secret masking, multiline layout, caret scrolling and platform keys.
use gpui::{prelude::*, *};
use std::ops::Range;
use unicode_segmentation::UnicodeSegmentation;
actions!(
    text_input,
    [
        Backspace,
        Delete,
        Left,
        Right,
        SelectLeft,
        SelectRight,
        SelectAll,
        Home,
        End,
        ShowCharacterPalette,
        Paste,
        Cut,
        Copy,
        LineUp,
        LineDown,
        Enter,
        NewLine,
    ]
);

pub struct TextInput {
    multiline: bool,
    compact: bool,
    secret: bool,
    focus_handle: FocusHandle,
    pub content: SharedString,
    placeholder: SharedString,
    selected_range: Range<usize>,
    selection_reversed: bool,
    marked_range: Option<Range<usize>>,
    lines: Vec<Line>,
    is_selecting: bool,
}

impl TextInput {
    fn left(&mut self, _: &Left, window: &mut Window, cx: &mut Context<Self>) {
        if self.selected_range.is_empty() {
            self.move_to(self.previous_boundary(self.cursor_offset()), window, cx);
        } else {
            self.move_to(self.selected_range.start, window, cx)
        }
    }

    fn right(&mut self, _: &Right, window: &mut Window, cx: &mut Context<Self>) {
        if self.selected_range.is_empty() {
            self.move_to(self.next_boundary(self.selected_range.end), window, cx);
        } else {
            self.move_to(self.selected_range.end, window, cx)
        }
    }

    fn select_left(&mut self, _: &SelectLeft, window: &mut Window, cx: &mut Context<Self>) {
        self.select_to(self.previous_boundary(self.cursor_offset()), window, cx);
    }

    fn select_right(&mut self, _: &SelectRight, window: &mut Window, cx: &mut Context<Self>) {
        self.select_to(self.next_boundary(self.cursor_offset()), window, cx);
    }

    fn select_all(&mut self, _: &SelectAll, window: &mut Window, cx: &mut Context<Self>) {
        self.move_to(0, window, cx);
        self.select_to(self.content.len(), window, cx)
    }

    fn home(&mut self, _: &Home, window: &mut Window, cx: &mut Context<Self>) {
        self.move_to(0, window, cx);
    }

    fn end(&mut self, _: &End, window: &mut Window, cx: &mut Context<Self>) {
        self.move_to(self.content.len(), window, cx);
    }

    fn backspace(&mut self, _: &Backspace, window: &mut Window, cx: &mut Context<Self>) {
        if self.selected_range.is_empty() {
            let prev = self.previous_boundary(self.cursor_offset());
            if self.cursor_offset() == prev {
                window.play_system_bell();
                return;
            }
            self.select_to(prev, window, cx)
        }
        self.replace_text_in_range(None, "", window, cx)
    }

    fn delete(&mut self, _: &Delete, window: &mut Window, cx: &mut Context<Self>) {
        if self.selected_range.is_empty() {
            let next = self.next_boundary(self.cursor_offset());
            if self.cursor_offset() == next {
                window.play_system_bell();
                return;
            }
            self.select_to(next, window, cx)
        }
        self.replace_text_in_range(None, "", window, cx)
    }

    fn on_mouse_down(
        &mut self,
        event: &MouseDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.focus_handle.focus(window, cx);
        if event.click_count >= 2 {
            self.select_all(&SelectAll, window, cx);
            return;
        }
        self.is_selecting = true;
        window.request_virtual_keyboard();

        if event.modifiers.shift {
            self.select_to(self.index_for_mouse_position(event.position), window, cx);
        } else {
            self.move_to(self.index_for_mouse_position(event.position), window, cx)
        }
    }

    fn on_mouse_up(&mut self, _: &MouseUpEvent, _window: &mut Window, _: &mut Context<Self>) {
        self.is_selecting = false;
    }

    fn on_mouse_move(
        &mut self,
        event: &MouseMoveEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.is_selecting {
            self.select_to(self.index_for_mouse_position(event.position), window, cx);
        }
    }

    fn show_character_palette(
        &mut self,
        _: &ShowCharacterPalette,
        window: &mut Window,
        _: &mut Context<Self>,
    ) {
        window.show_character_palette();
    }

    fn paste(&mut self, _: &Paste, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(text) = cx.read_from_clipboard().and_then(|item| item.text()) {
            let text = text.replace("\r\n", "\n").replace('\r', "\n");
            let text = if self.multiline {
                text
            } else {
                text.replace('\n', " ")
            };
            self.replace_text_in_range(None, &text, window, cx);
        }
    }

    fn copy(&mut self, _: &Copy, _: &mut Window, cx: &mut Context<Self>) {
        if !self.secret && !self.selected_range.is_empty() {
            cx.write_to_clipboard(ClipboardItem::new_string(
                self.content[self.selected_range.clone()].to_string(),
            ));
        }
    }
    fn cut(&mut self, _: &Cut, window: &mut Window, cx: &mut Context<Self>) {
        if !self.secret && !self.selected_range.is_empty() {
            cx.write_to_clipboard(ClipboardItem::new_string(
                self.content[self.selected_range.clone()].to_string(),
            ));
            self.replace_text_in_range(None, "", window, cx)
        }
    }

    fn move_to(&mut self, offset: usize, window: &Window, cx: &mut Context<Self>) {
        self.selected_range = offset..offset;
        self.selection_reversed = false;
        window.notify_text_selection_changed(&self.focus_handle);
        cx.notify()
    }

    fn cursor_offset(&self) -> usize {
        if self.selection_reversed {
            self.selected_range.start
        } else {
            self.selected_range.end
        }
    }

    fn index_for_mouse_position(&self, position: Point<Pixels>) -> usize {
        if self.content.is_empty() {
            return 0;
        }
        let Some(line) = self
            .lines
            .iter()
            .rev()
            .find(|line| line.origin.y <= position.y)
            .or(self.lines.first())
        else {
            return self.cursor_offset();
        };
        let index = (line.start + line.layout.closest_index_for_x(position.x - line.origin.x))
            .min(self.content.len());
        self.content.floor_char_boundary(index)
    }
    fn select_to(&mut self, offset: usize, window: &Window, cx: &mut Context<Self>) {
        if self.selection_reversed {
            self.selected_range.start = offset
        } else {
            self.selected_range.end = offset
        };
        if self.selected_range.end < self.selected_range.start {
            self.selection_reversed = !self.selection_reversed;
            self.selected_range = self.selected_range.end..self.selected_range.start;
        }
        window.notify_text_selection_changed(&self.focus_handle);
        cx.notify()
    }

    fn offset_from_utf16(&self, offset: usize) -> usize {
        let mut utf8_offset = 0;
        let mut utf16_count = 0;

        for ch in self.content.chars() {
            if utf16_count >= offset {
                break;
            }
            utf16_count += ch.len_utf16();
            utf8_offset += ch.len_utf8();
        }

        utf8_offset
    }

    fn offset_to_utf16(&self, offset: usize) -> usize {
        let mut utf16_offset = 0;
        let mut utf8_count = 0;

        for ch in self.content.chars() {
            if utf8_count >= offset {
                break;
            }
            utf8_count += ch.len_utf8();
            utf16_offset += ch.len_utf16();
        }

        utf16_offset
    }

    fn range_to_utf16(&self, range: &Range<usize>) -> Range<usize> {
        self.offset_to_utf16(range.start)..self.offset_to_utf16(range.end)
    }

    fn range_from_utf16(&self, range_utf16: &Range<usize>) -> Range<usize> {
        self.offset_from_utf16(range_utf16.start)..self.offset_from_utf16(range_utf16.end)
    }

    fn previous_boundary(&self, offset: usize) -> usize {
        self.content
            .grapheme_indices(true)
            .rev()
            .find_map(|(idx, _)| (idx < offset).then_some(idx))
            .unwrap_or(0)
    }

    fn next_boundary(&self, offset: usize) -> usize {
        self.content
            .grapheme_indices(true)
            .find_map(|(idx, _)| (idx > offset).then_some(idx))
            .unwrap_or(self.content.len())
    }
}

impl EntityInputHandler for TextInput {
    fn text_for_range(
        &mut self,
        range_utf16: Range<usize>,
        actual_range: &mut Option<Range<usize>>,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<String> {
        let range = self.range_from_utf16(&range_utf16);
        actual_range.replace(self.range_to_utf16(&range));
        if self.secret {
            None
        } else {
            Some(self.content[range].to_string())
        }
    }

    fn selected_text_range(
        &mut self,
        _ignore_disabled_input: bool,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<UTF16Selection> {
        Some(UTF16Selection {
            range: self.range_to_utf16(&self.selected_range),
            reversed: self.selection_reversed,
        })
    }

    fn set_selected_text_range(
        &mut self,
        range_utf16: Range<usize>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.selected_range = self.range_from_utf16(&range_utf16);
        self.selection_reversed = false;
        window.notify_text_selection_changed(&self.focus_handle);
        cx.notify();
    }

    fn text_length_utf16(
        &mut self,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<usize> {
        Some(self.content.encode_utf16().count())
    }

    fn marked_text_range(
        &self,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<Range<usize>> {
        self.marked_range
            .as_ref()
            .map(|range| self.range_to_utf16(range))
    }

    fn unmark_text(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.marked_range = None;
        window.notify_text_input_changed(&self.focus_handle);
        cx.notify();
    }

    fn replace_text_in_range(
        &mut self,
        range_utf16: Option<Range<usize>>,
        new_text: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let range = range_utf16
            .as_ref()
            .map(|range_utf16| self.range_from_utf16(range_utf16))
            .or(self.marked_range.clone())
            .unwrap_or(self.selected_range.clone());

        if self.content.len() - range.len() + new_text.len() > 32768 {
            return;
        }
        self.content =
            (self.content[0..range.start].to_owned() + new_text + &self.content[range.end..])
                .into();
        self.selected_range = range.start + new_text.len()..range.start + new_text.len();
        self.selection_reversed = false;
        self.marked_range.take();
        window.notify_text_input_changed(&self.focus_handle);
        cx.notify();
    }

    fn replace_and_mark_text_in_range(
        &mut self,
        range_utf16: Option<Range<usize>>,
        new_text: &str,
        new_selected_range_utf16: Option<Range<usize>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let range = range_utf16
            .as_ref()
            .map(|range_utf16| self.range_from_utf16(range_utf16))
            .or(self.marked_range.clone())
            .unwrap_or(self.selected_range.clone());

        if self.content.len() - range.len() + new_text.len() > 32768 {
            return;
        }
        self.content =
            (self.content[0..range.start].to_owned() + new_text + &self.content[range.end..])
                .into();
        if !new_text.is_empty() {
            self.marked_range = Some(range.start..range.start + new_text.len());
        } else {
            self.marked_range = None;
        }
        let insertion_start_utf16 = self.offset_to_utf16(range.start);
        let inserted_length_utf16 = new_text.encode_utf16().count();
        self.selected_range = new_selected_range_utf16
            .map(|selected| {
                self.range_from_utf16(
                    &(insertion_start_utf16 + selected.start.min(inserted_length_utf16)
                        ..insertion_start_utf16 + selected.end.min(inserted_length_utf16)),
                )
            })
            .unwrap_or_else(|| range.start + new_text.len()..range.start + new_text.len());
        self.selection_reversed = false;

        window.notify_text_input_changed(&self.focus_handle);
        cx.notify();
    }

    fn bounds_for_range(
        &mut self,
        range: Range<usize>,
        _bounds: Bounds<Pixels>,
        window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<Bounds<Pixels>> {
        let range = self.range_from_utf16(&range);
        let line = self.lines.iter().rev().find(|l| l.start <= range.start)?;
        let begin = line
            .layout
            .x_for_index((range.start - line.start).min(line.layout.len()));
        let end = line
            .layout
            .x_for_index((range.end - line.start).min(line.layout.len()));
        Some(Bounds::new(
            line.origin + point(begin, px(0.)),
            size(end - begin, window.line_height()),
        ))
    }
    fn character_index_for_point(
        &mut self,
        p: Point<Pixels>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<usize> {
        Some(self.offset_to_utf16(self.index_for_mouse_position(p)))
    }
}
impl TextInput {
    pub fn new(
        value: &str,
        hint: &str,
        secret: bool,
        multiline: bool,
        cx: &mut Context<Self>,
    ) -> Self {
        let focus_handle = cx.focus_handle().tab_stop(true);
        cx.on_release(|input, _| {
            if input.secret {
                input.content = "".into();
            }
        })
        .detach();
        Self {
            focus_handle,
            content: value.to_owned().into(),
            placeholder: hint.to_owned().into(),
            multiline,
            compact: false,
            secret,
            selected_range: value.len()..value.len(),
            selection_reversed: false,
            marked_range: None,
            lines: vec![],
            is_selecting: false,
        }
    }
    pub fn composer(cx: &mut Context<Self>) -> Self {
        let mut input = Self::new("", "Message everyone…", false, true, cx);
        input.compact = true;
        input
    }
    pub fn composing(&self) -> bool {
        self.marked_range.is_some()
    }
    pub fn clear(&mut self, cx: &mut Context<Self>) {
        self.content = "".into();
        self.selected_range = 0..0;
        self.marked_range = None;
        self.selection_reversed = false;
        self.lines.clear();
        cx.notify();
    }
    fn vertical(&mut self, dy: f32, window: &mut Window, cx: &mut Context<Self>) {
        let off = self.cursor_offset();
        if let Some(line) = self.lines.iter().rev().find(|l| l.start <= off) {
            let x = line
                .layout
                .x_for_index((off - line.start).min(line.layout.len()));
            let point = line.origin + point(x, window.line_height() * dy);
            self.move_to(self.index_for_mouse_position(point), window, cx)
        }
    }
}
struct Line {
    layout: ShapedLine,
    start: usize,
    origin: Point<Pixels>,
}
struct TextElement {
    input: Entity<TextInput>,
}

impl Element for TextElement {
    type RequestLayoutState = ();
    type PrepaintState = Vec<Line>;
    fn id(&self) -> Option<ElementId> {
        None
    }
    fn source_location(&self) -> Option<&'static core::panic::Location<'static>> {
        None
    }
    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, ()) {
        let mut style = Style::default();
        style.size.width = relative(1.).into();
        style.size.height = relative(1.).into();
        (window.request_layout(style, [], cx), ())
    }
    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        b: Bounds<Pixels>,
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) -> Vec<Line> {
        let input = self.input.read(cx);
        let cursor = input.cursor_offset();
        let style = window.text_style();
        let lh = window.line_height();
        let source = if input.content.is_empty() {
            input.placeholder.clone()
        } else if input.secret {
            "*".repeat(input.content.len()).into()
        } else {
            input.content.clone()
        };
        let color = if input.content.is_empty() {
            style.color.opacity(0.48)
        } else {
            style.color
        };
        let shape = |text: &str| {
            window.text_system().shape_line(
                text.to_owned().into(),
                style.font_size.to_pixels(window.rem_size()),
                &[TextRun {
                    len: text.len(),
                    font: style.font(),
                    color,
                    background_color: None,
                    underline: None,
                    strikethrough: None,
                }],
                None,
            )
        };
        let mut lines = vec![];
        let mut offset = 0;
        for paragraph in source.split('\n') {
            let mut rest = paragraph;
            loop {
                let mut len = if input.multiline && rest.len() > 1024 {
                    rest.floor_char_boundary(1024)
                } else {
                    rest.len()
                };
                let mut layout = shape(&rest[..len]);
                if input.multiline && layout.width > b.size.width - px(3.) && !rest.is_empty() {
                    let index = layout.closest_index_for_x((b.size.width - px(6.)).max(px(1.)));
                    let first = rest.graphemes(true).next().unwrap().len();
                    let safe = rest.floor_char_boundary(index.min(len)).max(first);
                    len = rest[..safe]
                        .rfind(' ')
                        .filter(|i| *i > safe / 3)
                        .map_or(safe, |i| i + 1);
                    layout = shape(&rest[..len]);
                }
                let origin = point(b.left(), b.top() + lh * lines.len() as f32);
                lines.push(Line {
                    layout,
                    start: offset,
                    origin,
                });
                offset += len;
                rest = &rest[len..];
                if rest.is_empty() {
                    break;
                }
            }
            offset += 1;
        }
        if let Some(line) = lines.iter().rev().find(|l| l.start <= cursor) {
            let x = line
                .layout
                .x_for_index((cursor - line.start).min(line.layout.len()));
            let shift = point(
                (x - b.size.width + px(3.)).max(px(0.)),
                (line.origin.y + lh - b.bottom()).max(px(0.)),
            );
            for l in &mut lines {
                l.origin -= shift;
            }
        }
        lines
    }
    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        b: Bounds<Pixels>,
        _: &mut (),
        lines: &mut Vec<Line>,
        window: &mut Window,
        cx: &mut App,
    ) {
        let input = self.input.read(cx);
        let focus = input.focus_handle.clone();
        let range = input.selected_range.clone();
        let cursor = input.cursor_offset();
        let current = lines.iter().rposition(|l| l.start <= cursor);
        window.handle_input(&focus, ElementInputHandler::new(b, self.input.clone()), cx);
        let lh = window.line_height();
        for (i, l) in lines.iter().enumerate() {
            if l.origin.y + lh <= b.top() || l.origin.y >= b.bottom() {
                continue;
            }
            let x = |off: usize| {
                l.origin.x
                    + l.layout
                        .x_for_index(off.saturating_sub(l.start).min(l.layout.len()))
            };
            if focus.is_focused(window) {
                if !range.is_empty()
                    && range.end > l.start
                    && range.start < l.start + l.layout.len()
                {
                    window.paint_quad(fill(
                        Bounds::new(
                            point(x(range.start), l.origin.y),
                            size(x(range.end) - x(range.start), lh),
                        ),
                        rgba(0xc366434a),
                    ));
                } else if range.is_empty() && current == Some(i) {
                    window.paint_quad(fill(
                        Bounds::new(
                            point(x(cursor), l.origin.y + px(1.)),
                            size(px(1.5), lh - px(2.)),
                        ),
                        rgb(0xcb5a36),
                    ));
                }
            }
            let _ = l
                .layout
                .paint(l.origin, lh, TextAlign::Left, None, window, cx);
        }
        self.input
            .update(cx, |input, _| input.lines = std::mem::take(lines));
    }
}
impl Render for TextInput {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .w_full()
            .overflow_hidden()
            .on_action(cx.listener(|this, _: &LineUp, w, cx| this.vertical(-1., w, cx)))
            .on_action(cx.listener(|this, _: &LineDown, w, cx| this.vertical(1., w, cx)))
            .on_action(cx.listener(|this, _: &NewLine, w, cx| {
                if this.multiline {
                    this.replace_text_in_range(None, "\n", w, cx)
                } else {
                    cx.propagate()
                }
            }))
            .key_context("TextInput")
            .track_focus(&self.focus_handle(cx))
            .cursor(CursorStyle::IBeam)
            .on_action(cx.listener(Self::backspace))
            .on_action(cx.listener(Self::delete))
            .on_action(cx.listener(|this, _: &Enter, w, cx| {
                // GPUI resolves bindings before the window's key-down handler.
                // Leave plain Enter to the group composer when it has focus.
                if this.multiline && !this.compact {
                    this.replace_text_in_range(None, "\n", w, cx)
                } else {
                    cx.propagate()
                }
            }))
            .on_action(cx.listener(Self::left))
            .on_action(cx.listener(Self::right))
            .on_action(cx.listener(Self::select_left))
            .on_action(cx.listener(Self::select_right))
            .on_action(cx.listener(Self::select_all))
            .on_action(cx.listener(Self::home))
            .on_action(cx.listener(Self::end))
            .on_action(cx.listener(Self::show_character_palette))
            .on_action(cx.listener(Self::paste))
            .on_action(cx.listener(Self::cut))
            .on_action(cx.listener(Self::copy))
            .on_mouse_down(MouseButton::Left, cx.listener(Self::on_mouse_down))
            .on_mouse_up(MouseButton::Left, cx.listener(Self::on_mouse_up))
            .on_mouse_up_out(MouseButton::Left, cx.listener(Self::on_mouse_up))
            .on_mouse_move(cx.listener(Self::on_mouse_move))
            .h(px(if self.compact {
                let lines = self
                    .content
                    .split('\n')
                    .map(|s| s.chars().count().max(1).div_ceil(65))
                    .sum::<usize>();
                20. * lines.clamp(1, 4) as f32
            } else if self.multiline {
                100.
            } else {
                20.
            }))
            .text_size(px(14.))
            .line_height(px(20.))
            .child(TextElement { input: cx.entity() })
    }
}
impl Focusable for TextInput {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}
pub fn bind(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("backspace", Backspace, Some("TextInput")),
        KeyBinding::new("delete", Delete, Some("TextInput")),
        KeyBinding::new("left", Left, Some("TextInput")),
        KeyBinding::new("right", Right, Some("TextInput")),
        KeyBinding::new("shift-left", SelectLeft, Some("TextInput")),
        KeyBinding::new("shift-right", SelectRight, Some("TextInput")),
        KeyBinding::new("up", LineUp, Some("TextInput")),
        KeyBinding::new("down", LineDown, Some("TextInput")),
        KeyBinding::new("enter", Enter, Some("TextInput")),
        KeyBinding::new("shift-enter", NewLine, Some("TextInput")),
        KeyBinding::new("ctrl-a", SelectAll, Some("TextInput")),
        KeyBinding::new("ctrl-v", Paste, Some("TextInput")),
        KeyBinding::new("ctrl-c", Copy, Some("TextInput")),
        KeyBinding::new("ctrl-x", Cut, Some("TextInput")),
        KeyBinding::new("cmd-a", SelectAll, Some("TextInput")),
        KeyBinding::new("cmd-v", Paste, Some("TextInput")),
        KeyBinding::new("cmd-c", Copy, Some("TextInput")),
        KeyBinding::new("cmd-x", Cut, Some("TextInput")),
        KeyBinding::new("home", Home, Some("TextInput")),
        KeyBinding::new("end", End, Some("TextInput")),
        KeyBinding::new("ctrl-cmd-space", ShowCharacterPalette, Some("TextInput")),
    ]);
}

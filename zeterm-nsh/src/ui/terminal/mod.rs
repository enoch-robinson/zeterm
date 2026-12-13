// SPDX-License-Identifier: Apache-2.0
// Adapted from Longbridge NSH, nsh-base 0.9.0 src/term/ (see THIRD_PARTY.md).
//! Native NSH terminal adapted for cluster-aware cell layout and paced redraws.
mod find;
pub(super) mod fonts;
mod keys;
use super::palette;

use crate::grid::{Grid, cell_width as text_width};
use nsh_base::{
    TerminalEmulator, TerminalEmulatorEvent, TerminalLine, TerminalModes, TerminalRun,
    TerminalSize, input,
};
use std::{
    cell::{Cell, RefCell},
    collections::HashMap,
    rc::Rc,
    time::Duration,
};
use unicode_segmentation::UnicodeSegmentation;

use nsh_core::{
    element::{Style, measure_text, text_metrics},
    prelude::*,
    time::{Instant, now},
};

/// The props of [`Terminal`].
#[derive(Clone, Copy, PartialEq, Props)]
pub struct TerminalProps {
    /// How many lines scrolled off the top are kept (default 1000).
    #[prop(default = 1000)]
    pub scrollback: Prop<u32>,
    /// Override the user's terminal font for this pane.
    pub font_family: Prop<Option<SharedString>>,
    /// The font size, in points (default 13).
    #[prop(default = Points(13.0))]
    pub font_size: Prop<Points>,
    /// Minimum row height, in points (default 18).
    #[prop(default = Points(18.0))]
    pub line_height: Prop<Points>,
    /// What screen readers say the terminal is.
    pub accessibility_label: Prop<Option<SharedString>>,
    /// The Tailwind classes of the cursor, a box one cell wide over the
    /// cell it is at (its color, shape: `bg-foreground/60`, `w-0.5`).
    pub cursor_class: Prop<Option<SharedString>>,
    /// The style of the cursor, over `cursorClass`.
    #[prop(default)]
    pub cursor_style: Prop<Style>,
    /// Send what an input method composes as it changes, not only what it
    /// commits (default false): each letter of a word a phone's keyboard
    /// is still composing reaches the program as it is typed (another
    /// screen on the same session shows it), and a change to letters sent
    /// already (autocorrect, a suggestion, a cancel) sends backspaces and
    /// the new text. The composition is then not drawn at the cursor: the
    /// program echoes it. For keyboards that compose words; an input
    /// method that composes characters from letters (pinyin, kana) would
    /// send those letters and erase them.
    #[prop(default)]
    pub send_composing: Prop<bool>,
}

/// The events of a [`Terminal`].
#[derive(Debug, Clone, PartialEq, Event)]
pub enum TerminalEvent {
    /// The native input sink acquired keyboard focus.
    Activated,
    SurfacePressed,
    FindRequest,
    SplitRequest(nsh_core::geometry::Axis),
    /// Bytes for the program, as text: what the user typed or pasted, and
    /// the emulator's answers to the program's queries.
    #[args(data)]
    Data(SharedString),
    /// Protocol responses stay with the requesting PTY, even in a background tab.
    Reply(Vec<u8>),
    /// Native paste reports the text; a keyboard request needs a clipboard read.
    PasteRequest(Option<SharedString>),
    /// The terminal's size in cells changed (first once it is laid out):
    /// tell the program (a pseudo-terminal's window size).
    #[args(cols, rows)]
    Resize(u32, u32),
    /// The program set the title.
    #[args(title)]
    TitleChange(SharedString),
    /// The program rang the bell.
    Bell,
}

/// The methods of a [`Terminal`]'s ref.
pub struct TerminalApi {
    term: Term,
}

impl TerminalApi {
    pub(super) fn request_paste(&self) {
        self.term.cx.emit(TerminalEvent::PasteRequest(None));
    }

    pub(super) fn paste(&self, text: &str) {
        self.term.paste(text);
    }

    pub(super) fn parsed_bytes(&self) -> u64 {
        self.term.emu.borrow().parsed_bytes()
    }

    /// Feeds raw program output bytes directly to the emulator without
    /// requiring each chunk to be valid UTF-8 (for example, PTY or SSH
    /// reads split mid-character or mid-escape sequence).
    pub fn write_bytes(&self, data: &[u8], visible: bool) {
        self.term.write(data, visible);
    }

    /// A split sibling can return to view without receiving keyboard focus.
    pub fn reveal(&self) {
        if self.term.hidden_output.replace(false) {
            self.term.invalidate(true);
        }
    }
}

#[methods]
impl TerminalApi {
    /// Shows `data`, the program's output.
    pub fn write(&self, data: String) {
        self.term.write(data.as_bytes(), true);
    }

    /// Clear both screens, the parser and local input before opening a session.
    pub fn reset(&self) {
        self.term.emu.borrow_mut().reset_session();
        self.term.clear_input();
        self.term.invalidate(true);
    }

    /// The text of every line, scrollback and screen, one per line.
    pub fn text(&self) -> String {
        let emu = self.term.emu.borrow();
        (0..emu.line_count())
            .map(|i| emu.line(i).text().trim_end().to_owned())
            .collect::<Vec<_>>()
            .join("\n")
    }

    /// Takes the keyboard focus (showing the software keyboard).
    pub fn focus(&self) {
        self.reveal();
        self.term.sink.focus();
    }

    /// Forgets what was typed into the terminal's hidden input, as Enter
    /// does: for an app that sends Enter to the program itself (a key bar),
    /// so a phone's keyboard composes only what is typed next.
    pub fn clear_input(&self) {
        self.term.clear_input();
    }
}

#[derive(Clone)]
struct Term {
    emu: Rc<RefCell<Grid>>,
    /// The size in cells the emulator has, `None` before the first layout.
    size: Rc<Cell<Option<TerminalSize>>>,
    /// The size the latest layout gave while it waits to be applied, and
    /// when: a drag of the box's edge lays it out every frame.
    pending: Rc<Cell<Option<(TerminalSize, Instant)>>>,
    rev: Signal<u64>,
    last_paint: Rc<Cell<Option<Instant>>>,
    paint_pending: Rc<Cell<bool>>,
    hidden_output: Rc<Cell<bool>>,
    cx: Scope<TerminalEvent>,
    list: ElementRef,
    hit: Signal<Option<find::Hit>>,
    sink: ElementRef,
    focused: Signal<bool>,
    /// What an input method is composing in the hidden input (empty
    /// before it shows any text), `None` when nothing is: drawn at the
    /// cursor, which is hidden while it lasts.
    composition: Signal<Option<String>>,
    /// Where the rows are in the terminal and how big, as last laid out:
    /// the hidden input goes on the cursor's cell.
    rows_frame: Signal<Bounds<Points>>,
    /// What of the hidden input's text was sent.
    sink_text: Rc<RefCell<SinkText>>,
}

/// What the hidden input's text held and what of it the program has, so
/// each change sends only what is new, and an input method's composition
/// only what it commits, once.
///
/// The platforms agree on the order of a composition's events, not on its
/// text: a composition that starts or changes is reported before the
/// change of the text holding it, and one that ends after the change of
/// the text it committed. iOS, Android, the web and, for some edits,
/// AppKit keep the composed text in the field's text; Windows and
/// GTK report only committed text, sometimes a part while the rest goes on
/// composing. A composition carries no range of the field's text, so what
/// of a change is composed cannot be told apart from what is committed:
/// while a composition lasts nothing is sent, only the latest text is
/// kept, and its end sends what that text has that the program does not
/// (the commit, parts committed during it included; nothing when it was
/// cancelled).
///
/// With `live` ([`TerminalProps::send_composing`]), a change while it
/// composes is sent at once instead: what it adds, after a backspace for
/// each character it changed of what was sent (the input method rewrote
/// them). Only on platforms that keep the composed text in the field's
/// text; the others report no change while composing, so they send the
/// commit as before.
#[derive(Debug, Default)]
struct SinkText {
    /// The input's text up to what the program has.
    sent: String,
    /// An input method composes.
    composing: bool,
    /// The input's text last reported while it composes, until its end.
    pending: Option<String>,
    /// Composed text is sent as it changes.
    live: bool,
    /// Where in `sent` (in characters) the composition began: live, what
    /// was sent before it is never erased (an input method rewriting more
    /// than its composition, a suggestion for the whole input).
    composed_from: usize,
    /// The input is being emptied after a line was sent
    /// ([`Term::clear_input`]): its next change is that reset, not an
    /// edit for the program.
    clearing: bool,
}

/// What erases a character before the cursor (the Backspace key's byte).
const BACKSPACE: char = '\u{7f}';

impl SinkText {
    /// The input reported its text `text`: what to send of it.
    fn changed(&mut self, text: &str) -> String {
        if self.composing && self.live {
            return self.rewrite(text);
        }
        if self.composing {
            self.pending = Some(text.to_owned());
            return String::new();
        }
        self.commit(text)
    }

    /// The input's text is `text` while composing, live: the program gets
    /// it exactly, a backspace for each character sent that it no longer
    /// has, then what it adds.
    fn rewrite(&mut self, text: &str) -> String {
        let shared = self
            .sent
            .chars()
            .zip(text.chars())
            .take_while(|(a, b)| a == b)
            .count();
        let sent = self.sent.chars().count();
        let keep = shared.max(self.composed_from.min(sent));
        let mut out: String = std::iter::repeat_n(BACKSPACE, sent - keep).collect();
        let from = text
            .char_indices()
            .nth(keep)
            .map_or(text.len(), |(at, _)| at);
        out.push_str(&text[from..]);
        text.clone_into(&mut self.sent);
        out
    }

    /// An input method's composition started or changed (`composing`), or
    /// ended: what to send, what the end committed.
    fn composed(&mut self, composing: bool) -> String {
        if composing && !self.composing {
            self.composed_from = self.sent.chars().count();
        }
        self.composing = composing;
        if composing {
            return String::new();
        }
        match self.pending.take() {
            Some(text) => self.commit(&text),
            None => String::new(),
        }
    }

    /// The input's committed text is `text`: what the program does not
    /// have yet. A hardware key that deletes is bound and sends its bytes;
    /// a software keyboard's Delete edits the text, a backspace for each
    /// character taken off its end. Any other text that does not start
    /// with what was sent (the platform's own reset) sends what follows
    /// the part they share.
    fn commit(&mut self, text: &str) -> String {
        // The emptying lands as a change that drops the line (what was
        // typed after it was sent already); typing before it lands goes on
        // as usual.
        if self.clearing && !text.starts_with(self.sent.as_str()) {
            self.clearing = false;
            text.clone_into(&mut self.sent);
            return String::new();
        }
        // A software keyboard's Delete edits the text natively: one
        // backspace for each character it took off the end.
        if text.len() < self.sent.len() && self.sent.starts_with(text) {
            let removed = self.sent[text.len()..].chars().count();
            text.clone_into(&mut self.sent);
            return std::iter::repeat_n(BACKSPACE, removed).collect();
        }
        let shared: usize = self
            .sent
            .chars()
            .zip(text.chars())
            .take_while(|(a, b)| a == b)
            .map(|(a, _)| a.len_utf8())
            .sum();
        let typed = text[shared..].to_owned();
        text.clone_into(&mut self.sent);
        typed
    }
}

impl Term {
    // Deliver replies synchronously but coalesce bursts of PTY reads. A first
    // keystroke after idle paints immediately; a hidden window never blocks IO.
    fn invalidate(&self, interactive: bool) {
        if self.paint_pending.get() {
            return;
        }
        let now = now();
        if interactive
            && self
                .last_paint
                .get()
                .is_none_or(|last| now.saturating_duration_since(last) >= Duration::from_millis(16))
        {
            self.last_paint.set(Some(now));
            self.rev.update(|r| *r += 1);
            return;
        }
        self.paint_pending.set(true);
        let term = self.clone();
        let _frame = request_animation_frame(move |_| {
            term.paint_pending.set(false);
            term.last_paint.set(Some(nsh_core::time::now()));
            term.rev.update(|r| *r += 1);
        });
    }

    fn write(&self, bytes: &[u8], visible: bool) {
        let events = {
            let mut emu = self.emu.borrow_mut();
            emu.feed(bytes);
            emu.take_events()
        };
        self.hidden_output.set(!visible);
        if visible {
            self.invalidate(bytes.len() < 1024);
        }
        for event in events {
            match event {
                TerminalEmulatorEvent::Title(t) => {
                    self.cx.emit(TerminalEvent::TitleChange(t.into()))
                },
                TerminalEmulatorEvent::Bell => self.cx.emit(TerminalEvent::Bell),
                TerminalEmulatorEvent::Reply(bytes) => self.cx.emit(TerminalEvent::Reply(bytes)),
                _ => {},
            }
        }
    }

    fn send(&self, data: &str) {
        if !data.is_empty() {
            // Typing after a history search must reveal the live prompt.
            self.list.scroll_to_end(false);
            self.cx.emit(TerminalEvent::Data(data.to_owned().into()));
        }
    }

    /// A layout gave the cells `size`. The first one applies at once;
    /// later ones wait until the size has held [`RESIZE_SETTLE`], so a drag
    /// (a split's handle, a window's edge) neither re-wraps the emulator
    /// and redraws every row nor has the program redraw its screen at each
    /// column it crosses: the rows are clipped to the box meanwhile, as
    /// terminals do.
    fn resize(&self, size: TerminalSize) {
        if self.size.get().is_none() {
            return self.apply_size(size);
        }
        if self.size.get() == Some(size) {
            self.pending.set(None);
            return;
        }
        let at = now() + RESIZE_SETTLE;
        if self.pending.replace(Some((size, at))).is_none() {
            self.resize_after(RESIZE_SETTLE);
        }
    }

    /// Applies the pending size once it has held, waiting again while it
    /// changed.
    fn resize_after(&self, delay: Duration) {
        let term = self.clone();
        set_timeout(delay, move || {
            let Some((size, at)) = term.pending.get() else {
                return;
            };
            let left = at.saturating_duration_since(now());
            if left.is_zero() {
                term.pending.set(None);
                term.apply_size(size);
            } else {
                term.resize_after(left);
            }
        });
    }

    fn apply_size(&self, size: TerminalSize) {
        // The first layout reports its size even when it is the one the
        // emulator starts at.
        if self.size.get() == Some(size) {
            return;
        }
        self.size.set(Some(size));
        self.emu.borrow_mut().resize(size);
        self.rev.update(|r| *r += 1);
        self.cx
            .emit(TerminalEvent::Resize(size.cols as u32, size.rows as u32));
    }

    /// The hidden input's text changed: sends what was typed, nothing while
    /// an input method composes ([`SinkText`]).
    fn sink_changed(&self, text: &str, live: bool) {
        let typed = {
            let mut sink = self.sink_text.borrow_mut();
            sink.live = live;
            sink.changed(text)
        };
        self.send(&typed);
    }

    /// An input method's composition in the hidden input started, changed
    /// or ended: drawn at the cursor, hidden while it lasts; its end sends
    /// what it committed.
    fn sink_composed(&self, c: &Composition, live: bool) {
        // Sent as it changes, the program echoes it: not drawn as well.
        self.composition
            .set((c.composing && !live).then(|| c.text.clone()));
        let typed = {
            let mut sink = self.sink_text.borrow_mut();
            sink.live = live;
            sink.composed(c.composing)
        };
        self.send(&typed);
    }

    /// Empties the hidden input after a line was sent: a phone's keyboard
    /// composes only what is typed next, not every line typed into the
    /// input before (run together, they read as one long word it offers to
    /// correct). An edit like the user's, reported as a change that only
    /// deletes, so nothing goes to the program.
    fn clear_input(&self) {
        let typed = self.sink_text.borrow().sent.encode_utf16().count() as u32;
        if typed > 0 {
            self.sink_text.borrow_mut().clearing = true;
            self.sink.set_selection(0, typed);
            self.sink.insert_text("");
        }
    }

    /// A key the hidden input reported (a software keyboard's Delete on an
    /// empty input changes no text): a Backspace there erases on the
    /// program's side, unless it edits a composition.
    fn sink_key(&self, key: &str) {
        let empty = {
            let sink = self.sink_text.borrow();
            sink.sent.is_empty() && !sink.composing
        };
        if key == "Backspace" && empty {
            self.send(&BACKSPACE.to_string());
        }
    }

    fn paste(&self, text: &str) {
        let bracketed = self.emu.borrow().modes().bracketed_paste;
        self.send(&keys::encode_paste(text, bracketed));
    }

    fn bind_keys(&self) {
        let term = self.clone();
        effect(move || {
            if !term.focused.get() {
                return;
            }
            if !apple_keys() {
                let paste = term.clone();
                on_key_with(
                    "ctrl+shift+v",
                    KeyOptions {
                        when: nsh_core::keymap::When::Always,
                        for_focus: true,
                        ..Default::default()
                    },
                    move |_| paste.cx.emit(TerminalEvent::PasteRequest(None)),
                );
            }
            for (keys, bytes) in keys::bindings(apple_keys()) {
                let term = term.clone();
                on_key_with(
                    &keys,
                    KeyOptions {
                        when: nsh_core::keymap::When::Always,
                        repeat: true,
                        for_focus: true,
                        ..Default::default()
                    },
                    move |_| {
                        let modes = term.emu.borrow().modes();
                        let data = bytes.encode(modes);
                        term.send(&data);
                        if data == "\r" {
                            term.clear_input();
                        }
                    },
                );
            }
        });
    }
}

/// How long a new size must hold before the terminal takes it.
const RESIZE_SETTLE: Duration = Duration::from_millis(80);

/// The CSS `font` shorthand `measure_text` takes.
fn font_css(family: &str, size: Points) -> String {
    let families = nsh_core::css_font_families(family);
    format!(
        "{}px {}",
        size.0,
        if families.is_empty() {
            "monospace"
        } else {
            &families
        }
    )
}

fn font_family() -> SharedString {
    let name = fonts::current();
    if name.is_empty() {
        "monospace".into()
    } else {
        format!("{name}, monospace").into()
    }
}

/// How much the core grows the terminal's font sizes: the user's text size
/// (`fontScale`), 1 in a terminal (its Cells stay as they are).
fn text_scale() -> f32 {
    match nsh_base::terminal::is_terminal() {
        true => 1.0,
        false => nsh_core::element::font_scale(),
    }
}

pub(super) fn minimum_width(points: f32) -> f32 {
    let font = font_css(&font_family(), px(points) * text_scale());
    measure_text(&font, "0000000000").0 * 8.0
}

fn fit_cells(term: &Term, frame: Bounds<Points>, cell_width: Points, line_height: Points) {
    if frame.size.width.0 <= 0.0
        || frame.size.height.0 <= 0.0
        || cell_width.0 <= 0.0
        || line_height.0 <= 0.0
    {
        return;
    }
    let cols = (frame.size.width.0 / cell_width.0)
        .floor()
        .clamp(1.0, u16::MAX as f32) as u16;
    let rows = (frame.size.height.0 / line_height.0)
        .floor()
        .clamp(1.0, u16::MAX as f32) as u16;
    term.resize(TerminalSize::new(cols, rows));
}

/// A terminal: a program's output drawn with the platform's text engine,
/// the user's keys sent back to it. It owns the emulation, the scrollback
/// (scrolled like a list, following the end while the user is there), the
/// keyboard (text, arrows and control keys as the program expects them,
/// bracketed pastes) and its size in cells, and leaves the rest to the app:
/// the program and how bytes reach it, its background, padding and cursor
/// look. ANSI colors follow the active terminal theme; the extended cube,
/// grayscale ramp and explicit RGB values follow the wire protocol.
#[component(methods = TerminalApi)]
pub fn Terminal(props: TerminalProps, cx: Scope<TerminalEvent>) -> impl IntoElement {
    let size = TerminalSize::default();
    let scrollback = props.scrollback.get_untracked() as usize;
    let emu = Grid::with_palette(size, scrollback, palette::query);
    let term = Term {
        emu: Rc::new(RefCell::new(emu)),
        size: Rc::new(Cell::new(None)),
        pending: Rc::new(Cell::new(None)),
        rev: signal(0),
        last_paint: Rc::default(),
        paint_pending: Rc::default(),
        hidden_output: Rc::default(),
        cx,
        list: element_ref(),
        hit: signal(None),
        sink: element_ref(),
        focused: signal(false),
        composition: signal(None),
        rows_frame: signal(Bounds::default()),
        sink_text: Rc::default(),
    };
    cx.methods(TerminalApi { term: term.clone() });
    term.bind_keys();

    let family = move || props.font_family.get().unwrap_or_else(font_family);
    let font = computed(move || font_css(&family(), props.font_size.get() * text_scale()));
    let metrics = computed(move || {
        let measured = text_metrics(&font.get(), "0000000000");
        let minimum = props.line_height.get() * text_scale();
        (
            measured.width / 10.0,
            px(minimum.0.max(measured.height.0.ceil())),
        )
    });
    let cell_width = computed(move || metrics.get().0);
    let lh = computed(move || metrics.get().1);

    {
        let term = term.clone();
        // A second font change disposes the first effect run. Keep the resize
        // timer alive for the terminal, not just that individual run.
        let owner = Owner::current();
        effect(move || {
            let (cw, lh) = (cell_width.get(), lh.get());
            owner.run(|| fit_cells(&term, term.rows_frame.get_untracked(), cw, lh));
        });
    }

    let count = {
        let term = term.clone();
        move || {
            term.rev.get();
            term.emu.borrow().line_count()
        }
    };
    let row_term = term.clone();
    let rows = list(count, move |at| {
        row(row_term.clone(), props, font, cell_width, lh, at)
    })
    .element_ref(&term.list)
    .alignment(ListAlignment::Bottom)
    .estimated_item_size(lh.get_untracked());

    let split_item = |title: &'static str, axis| {
        let split_term = term.clone();
        nsh_core::element::desktop::MenuItem::new(title)
            .on_select(move || split_term.cx.emit(TerminalEvent::SplitRequest(axis)))
    };
    let find_term = term.clone();
    let paste_term = term.clone();
    let (layout_term, press_term) = (term.clone(), term.clone());
    view()
        .overflow_hidden()
        .font_family(family)
        .text_size(move || Length::from(props.font_size.get()))
        .text_color(palette::foreground)
        .on_press(move |_: &PressEvent| {
            press_term.cx.emit(TerminalEvent::SurfacePressed);
            press_term.sink.focus();
        })
        // A press focuses the sink: Tab goes to the sink, not to the box.
        .focusable(false)
        // The cells fill the box inside the app's padding.
        .child(
            // One selectable area: a drag selects across the lines.
            rows.selectable(true)
                .selection_menu(vec![
                    split_item(
                        super::controls::tr("Split right", "向右分屏"),
                        nsh_core::geometry::Axis::Horizontal,
                    ),
                    split_item(
                        super::controls::tr("Split down", "向下分屏"),
                        nsh_core::geometry::Axis::Vertical,
                    ),
                    nsh_core::element::desktop::MenuItem::new(super::controls::tr(
                        "Find in terminal",
                        "在终端中查找",
                    ))
                    .on_select(move || find_term.cx.emit(TerminalEvent::FindRequest)),
                    nsh_core::element::desktop::MenuItem::new(super::controls::tr("Paste", "粘贴"))
                        .on_select(move || paste_term.cx.emit(TerminalEvent::PasteRequest(None))),
                ])
                .flex_1()
                .min_h(px(0.0))
                .on_layout(move |b: &Bounds<Points>| {
                    if layout_term.rows_frame.get_untracked() != *b {
                        layout_term.rows_frame.set(*b);
                    }
                    fit_cells(
                        &layout_term,
                        *b,
                        cell_width.get_untracked(),
                        lh.get_untracked(),
                    );
                }),
        )
        .child(sink(term, props, cell_width, lh))
}

/// Line `at`: its runs, and the cursor when it is on it.
fn row(
    term: Term,
    props: TerminalProps,
    font: Memo<String>,
    cell_width: Memo<Points>,
    lh: Memo<Points>,
    at: Position,
) -> impl IntoElement {
    let line = {
        let term = term.clone();
        computed(move || {
            term.rev.get();
            term.emu.borrow().line(at.index())
        })
    };
    // The column of the cursor, shown or hidden, when it is on this line:
    // where an input method's composition is drawn (nowhere, so not drawn,
    // while the emulator has fewer lines than the screen's rows).
    let caret = {
        let term = term.clone();
        computed(move || {
            term.rev.get();
            let emu = term.emu.borrow();
            let first_screen = emu
                .line_count()
                .checked_sub(term.size.get().unwrap_or_default().rows as usize)?;
            let at_cursor = emu.cursor_position();
            (at.index() == first_screen + at_cursor.row as usize).then_some(at_cursor.col)
        })
    };
    let mark = term.hit;
    let composition = term.composition;
    // The composition on this line.
    let composing = computed(move || {
        caret.get()?;
        composition.get().filter(|text| !text.is_empty())
    });
    let cursor = computed(move || {
        // Hidden while an input method composes: a composition carries no
        // caret of its own, so no column would be where its caret is.
        if composition.with(Option::is_some) {
            return None;
        }
        term.rev.get();
        let emu = term.emu.borrow();
        let rows = term.size.get().unwrap_or_default().rows;
        let first_screen = emu.line_count().checked_sub(rows as usize)?;
        let cursor = emu.cursor()?;
        (at.index() == first_screen + cursor.row as usize).then_some(cursor.col)
    });
    // Paint changes must not remount selectable text or invalidate its layout.
    let glyphs = computed(move || {
        let cw = cell_width.get().0;
        let font = font.get();
        line.with(|line| segments(line, cw, |g| advance(&font, g)))
    });
    view()
        .h(move || Length::from(lh.get()))
        .justify_center()
        // The cells' backgrounds fill the whole row, as a terminal's do
        // (a span's background would only cover the glyphs' ink).
        .child(
            view()
                .absolute()
                .top_0()
                .bottom_0()
                .left_0()
                .right_0()
                .pointer_events(PointerEvents::None)
                .child(each(
                    move || line.with(backgrounds),
                    |band| band.start,
                    move |band, _| {
                        view()
                            .absolute()
                            .top_0()
                            .bottom_0()
                            .left(move || Length::from(cell_width.get() * band.get().start as f32))
                            .w(move || Length::from(cell_width.get() * band.get().width as f32))
                            .bg(move || {
                                band.get()
                                    .color
                                    .map(palette::resolve)
                                    .unwrap_or_else(palette::foreground)
                            })
                    },
                )),
        )
        .child(dynamic(move || {
            let Some(hit) = mark.get().filter(|h| h.row == at.index()) else {
                return view().hidden();
            };
            view()
                .absolute()
                .top_0()
                .bottom_0()
                .pointer_events(PointerEvents::None)
                .left(move || Length::from(cell_width.get() * hit.column as f32))
                .w(move || Length::from(cell_width.get() * hit.width.max(1) as f32))
                .bg(|| {
                    nsh_base::theme()
                        .color("warning")
                        .unwrap_or(nsh_base::theme().accent)
                        .opacity(0.30)
                })
        }))
        // The text, placed by cell as the backgrounds and the cursor are:
        // a font's own advances drift off the grid (a wide character's is
        // rarely two cells, and the text engine spaces CJK from Latin), so
        // the line is drawn as segments, each at its column. One selection
        // runs across them, and a copy gives the line whole.
        .child(dynamic(move || {
            let parts = glyphs.get();
            if parts.is_empty() {
                // An empty line keeps its empty text: a blank line stays in
                // a copy.
                return text("").select_text().into_element();
            }
            view()
                .absolute()
                .top_0()
                .bottom_0()
                .left_0()
                .right_0()
                .justify_center()
                .children(
                    parts
                        .into_iter()
                        .enumerate()
                        .map(|(i, part)| {
                            text("")
                                .select_text()
                                .whitespace_nowrap()
                                .when(i > 0, |t| t.continues_text(true))
                                .absolute()
                                .left(px(part.x))
                                .when(part.spacing != 0.0, |t| t.letter_spacing(px(part.spacing)))
                                .children(part.runs.into_iter().map(run_view).collect::<Vec<_>>())
                                .into_element()
                        })
                        .collect::<Vec<_>>(),
                )
                .into_element()
        }))
        // What an input method is composing, over the cells from the cursor
        // on, underlined as platforms mark it, on the theme's background.
        .child(when(
            move || composing.with(Option::is_some),
            move || {
                view()
                    .absolute()
                    .top_0()
                    .bottom_0()
                    .left(move || Length::from(cell_width.get() * caret.get().unwrap_or(0) as f32))
                    .justify_center()
                    .bg(palette::background)
                    .pointer_events(PointerEvents::None)
                    .child(
                        text(move || SharedString::from(composing.get().unwrap_or_default()))
                            .underline(),
                    )
            },
        ))
        .child(when(
            move || cursor.get().is_some(),
            move || {
                view()
                    .absolute()
                    .top_0()
                    .bottom_0()
                    .left(move || Length::from(cell_width.get() * cursor.get().unwrap_or(0) as f32))
                    .w(move || Length::from(cell_width.get()))
                    .pointer_events(PointerEvents::None)
                    .app_class(props.cursor_class)
                    .inline_style(props.cursor_style)
            },
        ))
}

#[derive(Clone, Copy, PartialEq)]
struct Band {
    start: usize,
    width: usize,
    // None denotes the terminal's foreground in reverse video.
    color: Option<nsh_base::TerminalColor>,
}

fn backgrounds(line: &TerminalLine) -> Vec<Band> {
    let mut bands = Vec::new();
    let mut start = 0;
    for run in &line.runs {
        let width = text_width(&run.text);
        let style = run.style;
        if width > 0 && (style.inverse || style.bg.is_some()) {
            bands.push(Band {
                start,
                width,
                color: if style.inverse { style.fg } else { style.bg },
            });
        }
        start += width;
    }
    bands
}

/// A piece of a line drawn as one text, at `x` in the row.
#[derive(Clone, Debug, PartialEq)]
struct Segment {
    /// Where it starts, in points from the row's start.
    x: f32,
    /// Letter spacing that makes each of its characters as wide as its
    /// cells (wide characters), else none.
    spacing: f32,
    /// Its runs, in the line's styles.
    runs: Vec<TerminalRun>,
}

/// Position extended graphemes using the very same widths as the PTY grid.
fn segments(line: &TerminalLine, cell: f32, mut advance: impl FnMut(&str) -> f32) -> Vec<Segment> {
    // A segment's kind: a cell wide as drawn, or `cells` wide drawn at
    // one advance (in hundredths of a point, so equal advances compare
    // equal).
    #[derive(PartialEq, Clone, Copy)]
    enum Kind {
        Narrow,
        Fitted { advance: i32, cells: usize },
    }
    let mut out: Vec<(Kind, bool, Segment)> = Vec::new();
    let mut col = 0usize;
    for run in &line.runs {
        let mut ink = run.style;
        if ink.inverse {
            ink.fg = None;
        } else {
            ink.bg = None;
        }
        for g in run.text.graphemes(true) {
            let width = text_width(g);
            let kind = if width < 2 && g.is_ascii() {
                Kind::Narrow
            } else {
                let drawn = advance(g);
                if width < 2 && (drawn - cell).abs() <= cell * 0.01 {
                    Kind::Narrow
                } else {
                    Kind::Fitted {
                        advance: (drawn * 100.0).round() as i32,
                        cells: width.max(1),
                    }
                }
            };
            let open = matches!(out.last(), Some((k, closed, _)) if *k == kind && !closed);
            if !open {
                let (x, spacing) = match kind {
                    Kind::Narrow => (cell * col as f32, 0.0),
                    Kind::Fitted { advance, cells } => {
                        let spacing = cells as f32 * cell - advance as f32 / 100.0;
                        (cell * col as f32 + spacing / 2.0, spacing)
                    },
                };
                out.push((
                    kind,
                    false,
                    Segment {
                        x,
                        spacing,
                        runs: Vec::new(),
                    },
                ));
            }
            let (_, closed, segment) = out.last_mut().expect("a segment");
            match segment.runs.last_mut() {
                Some(last) if last.style == ink => last.text.push_str(g),
                _ => segment.runs.push(TerminalRun::new(g, ink)),
            }
            *closed = kind != Kind::Narrow && g.ends_with('\u{200D}');
            col += width;
        }
    }
    out.into_iter().map(|(_, _, segment)| segment).collect()
}

thread_local! {
    /// Graphemes' advances by font, as the platform's text engine measures
    /// them.
    static ADVANCES: RefCell<HashMap<(String, String), f32>> = RefCell::new(HashMap::new());
}

/// How wide `font` draws `grapheme`, in points (measured once).
fn advance(font: &str, grapheme: &str) -> f32 {
    let key = (font.to_owned(), grapheme.to_owned());
    if let Some(width) = ADVANCES.with_borrow(|a| a.get(&key).copied()) {
        return width;
    }
    let width = measure_text(font, grapheme).0;
    // Never retain an unbounded stream of unique glyphs or large clusters.
    if grapheme.len() <= 128 {
        ADVANCES.with_borrow_mut(|a| {
            if a.len() >= 4096 {
                a.clear();
            }
            a.insert(key, width);
        });
    }
    width
}

fn run_view(run: TerminalRun) -> AnyElement {
    let s = run.style;
    let mut el = text(run.text);
    if s.inverse {
        el = el.text_color(move || {
            s.bg.map(palette::resolve)
                .unwrap_or_else(palette::background)
        });
    } else if let Some(fg) = s.fg {
        el = el.text_color(move || palette::resolve(fg));
    }
    if s.bold {
        el = el.font_weight(FontWeight::BOLD);
    }
    if s.italic {
        el = el.italic();
    }
    if s.underline {
        el = el.underline();
    }
    if s.strikethrough {
        el = el.line_through();
    }
    if s.dim || s.hidden {
        el = el.opacity(if s.hidden { 0.0 } else { 0.6 });
    }
    el.into_element()
}

/// The input that takes the keyboard: text and pastes (the keys with no
/// text are bound while it has the focus, [`Term::bind_keys`]). It sits on
/// the cursor's cell, so an input method opens its candidates at the
/// cursor; the composition is drawn by the cursor's row. It stays a point
/// wide: what was typed stays in it (it is never emptied, which would end
/// an input method's composition; [`SinkText`] sends what is new), and a
/// narrow input scrolls its end, where the composition is, to its one
/// point.
fn sink(
    term: Term,
    props: TerminalProps,
    cell_width: Memo<Points>,
    lh: Memo<Points>,
) -> impl IntoElement {
    let (change, compose, paste, focus, blur, submit, key) = (
        term.clone(),
        term.clone(),
        term.clone(),
        term.clone(),
        term.clone(),
        term.clone(),
        term.clone(),
    );
    // The cursor's cell in the terminal's points: the rows end at the
    // bottom of their frame (the list follows the end), what is left of a
    // row's height above them.
    let place = {
        let term = term.clone();
        computed(move || {
            term.rev.get();
            let at = term.emu.borrow().cursor_position();
            let frame = term.rows_frame.get();
            let lh = lh.get();
            let rows = term.size.get().unwrap_or_default().rows as f32;
            let above = (frame.size.height - lh * rows).max(Points(0.0));
            point(
                frame.origin.x + cell_width.get() * at.col as f32,
                frame.origin.y + above + lh * at.row as f32,
            )
        })
    };
    input()
        .element_ref(&term.sink)
        .absolute()
        .left(move || Length::from(place.get().x))
        .top(move || Length::from(place.get().y))
        .w(px(1.0))
        .h(move || Length::from(lh.get()))
        .pointer_events(PointerEvents::None)
        .p_0()
        .border(px(0.0))
        .bg(AdaptiveColor::TRANSPARENT)
        .text_color(AdaptiveColor::TRANSPARENT)
        // Not 0, which takes the input out of accessibility. A terminal
        // has no translucency and leaves a nearly transparent view out of
        // its geometry and focus: there the sink stays visible (its
        // transparent text draws nothing), as the editor's does.
        .opacity(if nsh_base::terminal::is_terminal() {
            1.0
        } else {
            0.02
        })
        .caret(false)
        .auto_correct(false)
        .auto_capitalize(AutoCapitalize::None)
        .paste_behavior(PasteBehavior::Report)
        // A software keyboard's return (Android's editor action, iOS's
        // return key) submits the input rather than pressing Enter: it is
        // the program's Enter, and the keyboard stays. A hardware Enter is
        // the key binding's, which takes it before the input submits.
        .submit_behavior(SubmitBehavior::Submit)
        .value(String::new())
        .label(move || props.accessibility_label.get().unwrap_or_default())
        .on_change(move |text: &str| {
            change.sink_changed(text, props.send_composing.get_untracked())
        })
        .on_composition_change(move |c: &Composition| {
            compose.sink_composed(c, props.send_composing.get_untracked())
        })
        .on_paste(move |p: &PasteEvent| {
            paste
                .cx
                .emit(TerminalEvent::PasteRequest(Some(p.text.clone().into())))
        })
        .on_key_press(move |k: &str| key.sink_key(k))
        .on_submit(move |_: &str| {
            submit.send("\r");
            submit.clear_input();
        })
        .on_focus(move || {
            focus.focused.set(true);
            focus.cx.emit(TerminalEvent::Activated);
        })
        .on_blur(move || blur.focused.set(false))
}

#[cfg(test)]
mod tests {
    use super::*;
    use nsh_base::{TerminalColor, TerminalStyle};

    #[test]
    fn reverse_video_swaps_which_color_changes_require_text_layout() {
        let render = |inverse, fg, bg| {
            let mut style = TerminalStyle::default();
            style.inverse = inverse;
            style.fg = fg;
            style.bg = bg;
            let line = TerminalLine::new(vec![
                TerminalRun::new("中", TerminalStyle::default()),
                TerminalRun::new("a\u{301}", style),
            ]);
            (segments(&line, 8., |_| 8.), backgrounds(&line))
        };
        let red = Some(TerminalColor::Indexed(1));
        let blue = Some(TerminalColor::Indexed(4));
        let (plain, bands) = render(false, None, red);
        assert_eq!(
            (bands[0].start, bands[0].width, bands[0].color),
            (2, 1, red)
        );
        assert_eq!(plain, render(false, None, blue).0);
        assert_ne!(plain, render(false, blue, red).0);
        let (reverse, bands) = render(true, None, red);
        assert_eq!(bands[0].color, None);
        assert_eq!(reverse, render(true, blue, red).0);
        assert_ne!(reverse, render(true, None, blue).0);
    }
}

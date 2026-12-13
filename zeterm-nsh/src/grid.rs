//! Alacritty grid adapter for NSH's native terminal view.
mod graphemes;
use graphemes::Writer;
pub(crate) use graphemes::cell_width;
use std::cell::RefCell;
use std::rc::Rc;

use alacritty_terminal::Term;
use alacritty_terminal::event::{Event, EventListener};
use alacritty_terminal::grid::Dimensions;
use alacritty_terminal::index::Line;
use alacritty_terminal::term::cell::{Cell, Flags};
use alacritty_terminal::term::{Config, MIN_COLUMNS, Osc52, TermMode};
use alacritty_terminal::vte::ansi::{Color, Processor, Rgb};
use nsh_base::{
    TerminalColor, TerminalCursor, TerminalEmulator, TerminalEmulatorEvent, TerminalLine,
    TerminalModes, TerminalRun, TerminalSize, TerminalStyle,
};

struct Size(TerminalSize);

impl Dimensions for Size {
    fn total_lines(&self) -> usize {
        self.screen_lines()
    }
    fn screen_lines(&self) -> usize {
        self.0.rows.into()
    }
    fn columns(&self) -> usize {
        usize::from(self.0.cols).max(MIN_COLUMNS)
    }
}

// TerminalApi drains events synchronously after each bounded PTY read.
#[derive(Clone, Default)]
struct Events {
    pending: Rc<RefCell<Vec<TerminalEmulatorEvent>>>,
    palette: Option<fn(usize) -> Option<Rgb>>,
}

impl EventListener for Events {
    fn send_event(&self, event: Event) {
        let event = match event {
            Event::Bell => TerminalEmulatorEvent::Bell,
            Event::Title(title) => TerminalEmulatorEvent::Title(title),
            Event::ResetTitle => TerminalEmulatorEvent::Title(String::new()),
            Event::PtyWrite(reply) => TerminalEmulatorEvent::Reply(reply.into_bytes()),
            Event::ColorRequest(index, reply) => {
                let Some(rgb) = self.palette.and_then(|resolve| resolve(index)) else {
                    return;
                };
                TerminalEmulatorEvent::Reply(reply(rgb).into_bytes())
            },
            _ => return,
        };
        self.pending.borrow_mut().push(event);
    }
}

pub struct Grid {
    term: Term<Events>,
    parser: Processor,
    parsed_bytes: u64,
    contiguous: bool,
    events: Events,
}

impl Grid {
    /// A new process must never finish an escape, UTF-8 sequence or pending
    /// reply left by its predecessor. Sending RIS through the old parser can
    /// itself terminate an OSC and emit a reply.
    pub(crate) fn reset_session(&mut self) {
        use alacritty_terminal::vte::ansi::Handler;
        self.parser = Processor::new();
        self.term.reset_state();
        self.events.pending.borrow_mut().clear();
        self.parsed_bytes = 0;
        self.contiguous = false;
    }

    /// Total bytes advanced through the VT parser, including control sequences.
    pub fn parsed_bytes(&self) -> u64 {
        self.parsed_bytes
    }

    pub fn new(size: TerminalSize, scrolling_history: usize) -> Self {
        Self::with_events(size, scrolling_history, Events::default())
    }

    // Resolve colors only at query time: appearance can change mid-session.
    pub(crate) fn with_palette(
        size: TerminalSize,
        history: usize,
        palette: fn(usize) -> Option<Rgb>,
    ) -> Self {
        Self::with_events(
            size,
            history,
            Events {
                palette: Some(palette),
                ..Events::default()
            },
        )
    }

    fn with_events(size: TerminalSize, scrolling_history: usize, events: Events) -> Self {
        let config = Config {
            scrolling_history,
            osc52: Osc52::Disabled,
            ..Config::default()
        };
        Self {
            term: Term::new(config, &Size(size), events.clone()),
            parser: Processor::new(),
            parsed_bytes: 0,
            contiguous: false,
            events,
        }
    }
}

fn color(value: Color) -> Option<TerminalColor> {
    match value {
        Color::Spec(c) => Some(TerminalColor::Rgb(c.r, c.g, c.b)),
        Color::Indexed(i) => Some(TerminalColor::Indexed(i)),
        Color::Named(c) => u8::try_from(c as usize).ok().map(TerminalColor::Indexed),
    }
}

fn style(cell: &Cell) -> TerminalStyle {
    let mut s = TerminalStyle::default();
    s.fg = color(cell.fg);
    s.bg = color(cell.bg);
    s.bold = cell.flags.contains(Flags::BOLD);
    s.dim = cell.flags.contains(Flags::DIM);
    s.italic = cell.flags.contains(Flags::ITALIC);
    s.underline = cell.flags.intersects(Flags::ALL_UNDERLINES);
    s.strikethrough = cell.flags.contains(Flags::STRIKEOUT);
    s.inverse = cell.flags.contains(Flags::INVERSE);
    s.hidden = cell.flags.contains(Flags::HIDDEN);
    s
}

impl TerminalEmulator for Grid {
    fn feed(&mut self, bytes: &[u8]) {
        let mut writer = Writer {
            term: &mut self.term,
            contiguous: &mut self.contiguous,
        };
        self.parser.advance(&mut writer, bytes);
        self.parsed_bytes = self.parsed_bytes.saturating_add(bytes.len() as u64);
        // The NSH emulator contract has no timer callback. Flush synchronized
        // updates at read boundaries rather than strand an unfinished frame.
        if self.parser.sync_timeout().sync_timeout().is_some() {
            self.parser.stop_sync(&mut writer);
        }
    }

    fn resize(&mut self, size: TerminalSize) {
        self.contiguous = false;
        self.term.resize(Size(size));
    }

    fn line_count(&self) -> usize {
        self.term.total_lines()
    }

    fn line(&self, index: usize) -> TerminalLine {
        if index >= self.line_count() {
            return TerminalLine::default();
        }
        let row = Line(index as i32 - self.term.history_size() as i32);
        let mut runs = Vec::<TerminalRun>::new();
        for cell in &self.term.grid()[row] {
            if cell.flags.contains(Flags::WIDE_CHAR_SPACER) {
                continue;
            }
            let current = style(cell);
            if runs.last().is_none_or(|run| run.style != current) {
                runs.push(TerminalRun::new(String::new(), current));
            }
            let text = &mut runs.last_mut().unwrap().text;
            text.push(cell.c);
            text.extend(cell.zerowidth().unwrap_or_default());
        }
        if let Some(run) = runs
            .last_mut()
            .filter(|r| r.style == TerminalStyle::default())
        {
            run.text.truncate(run.text.trim_end_matches(' ').len());
            if run.text.is_empty() {
                runs.pop();
            }
        }
        TerminalLine::new(runs)
    }

    fn cursor(&self) -> Option<TerminalCursor> {
        self.term
            .mode()
            .contains(TermMode::SHOW_CURSOR)
            .then(|| self.cursor_position())
    }

    fn cursor_position(&self) -> TerminalCursor {
        let point = self.term.grid().cursor.point;
        let mut cursor = TerminalCursor::default();
        cursor.col = point.column.0 as u16;
        cursor.row = point.line.0 as u16;
        cursor
    }

    fn modes(&self) -> TerminalModes {
        let mut modes = TerminalModes::default();
        modes.application_cursor = self.term.mode().contains(TermMode::APP_CURSOR);
        modes.bracketed_paste = self.term.mode().contains(TermMode::BRACKETED_PASTE);
        modes
    }

    fn take_events(&mut self) -> Vec<TerminalEmulatorEvent> {
        self.events.pending.take()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn new_session_discards_incomplete_sequences_replies_and_alternate_screen() {
        let mut grid = Grid::new(TerminalSize::new(8, 2), 3);
        for partial in [b"\x1b]0;unfinished".as_slice(), b"\xf0\x9f", b"\x1b[31;"] {
            grid.feed(b"one\r\ntwo\r\nthree\x1b[6n\x1b[?1049h\x1b[?2004h");
            grid.feed(partial);
            grid.reset_session();
            grid.feed(b"clean");
            assert!(grid.take_events().is_empty());
            assert!(!grid.modes().bracketed_paste);
            assert_eq!(grid.line_count(), 2);
            assert_eq!(grid.line(0).text(), "clean");
            assert_eq!(grid.parsed_bytes(), 5);
        }
    }

    #[test]
    fn replies_to_split_color_queries_in_order_without_answering_osc52() {
        let mut grid = Grid::with_palette(TerminalSize::default(), 0, |index| match index {
            256 => Some(Rgb {
                r: 0,
                g: 12,
                b: 255,
            }),
            257 => Some(Rgb { r: 1, g: 2, b: 3 }),
            42 => Some(Rgb {
                r: 0,
                g: 215,
                b: 135,
            }),
            _ => None,
        });
        for byte in b"\x1b]10;?\x07\x1b]52;c;?\x07\x1b]4;42;?\x07\x1b[6n\x1b]11;?\x1b\\" {
            grid.feed(&[*byte]);
        }
        assert_eq!(
            grid.take_events(),
            [
                TerminalEmulatorEvent::Reply(b"\x1b]10;rgb:0000/0c0c/ffff\x07".to_vec()),
                TerminalEmulatorEvent::Reply(b"\x1b]4;42;rgb:0000/d7d7/8787\x07".to_vec()),
                TerminalEmulatorEvent::Reply(b"\x1b[1;1R".to_vec()),
                TerminalEmulatorEvent::Reply(b"\x1b]11;rgb:0101/0202/0303\x1b\\".to_vec()),
            ]
        );
    }
}

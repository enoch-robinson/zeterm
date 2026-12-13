//! Extend an Alacritty cell across PTY reads without buffering VT controls.
//! The parser still owns UTF-8, CSI, OSC, modes, replies and screen changes.
use alacritty_terminal::Term;
use alacritty_terminal::grid::Dimensions;
use alacritty_terminal::index::Column;
use alacritty_terminal::term::{TermMode, cell::Flags};
use alacritty_terminal::vte::ansi::{cursor_icon::CursorIcon, *};
use unicode_segmentation::UnicodeSegmentation;
use unicode_width::{UnicodeWidthChar, UnicodeWidthStr};

use super::Events;

const MAX_CELL_MARKS: usize = 64;

pub(crate) fn cell_width(text: &str) -> usize {
    if text.is_ascii() {
        return text.len();
    }
    text.graphemes(true).map(UnicodeWidthStr::width).sum()
}

pub(super) struct Writer<'a> {
    pub term: &'a mut Term<Events>,
    pub contiguous: &'a mut bool,
}

impl Writer<'_> {
    fn extend(&mut self, c: char) -> bool {
        let grid = self.term.grid();
        let cursor = &grid.cursor;
        let row = cursor.point.line;
        let mut col = cursor.point.column;
        let at_start = !cursor.input_needs_wrap && col == Column(0);
        if !cursor.input_needs_wrap && !at_start {
            col -= 1;
        }
        if grid[row][col].flags.contains(Flags::WIDE_CHAR_SPACER) && col > Column(0) {
            col -= 1;
        }
        let base = &grid[row][col];
        let marks = base.zerowidth().unwrap_or_default();
        // Alacritty also attaches zero-width input after cursor movements,
        // even in column zero. Falling through there would bypass the cap.
        if marks.len() >= MAX_CELL_MARKS {
            return c.width() == Some(0);
        }
        if !*self.contiguous || at_start {
            return false;
        }
        let mut cluster = String::from(base.c);
        cluster.extend(marks);
        cluster.push(c);
        if cluster.graphemes(true).nth(1).is_some() {
            return false;
        }
        let wide = base.flags.contains(Flags::WIDE_CHAR);
        if !wide && cluster.width() == 2 {
            // VS16, a second regional indicator, etc. can turn an already
            // printed single cell into a double. Replay from its start so
            // Alacritty itself wraps, scrolls and sets the spacer flags.
            if col == self.term.last_column() && !self.term.mode().contains(TermMode::LINE_WRAP) {
                return false;
            }
            let old = base.clone();
            let cursor = &mut self.term.grid_mut().cursor;
            cursor.point.column = col;
            cursor.input_needs_wrap = false;
            if self.term.mode().contains(TermMode::INSERT) {
                self.term.delete_chars(1);
            }
            self.term.input('\u{3000}');
            let grid = self.term.grid_mut();
            let point = grid.cursor.point;
            let offset = if grid.cursor.input_needs_wrap { 1 } else { 2 };
            let cell = &mut grid[point.line][point.column - offset];
            *cell = old;
            cell.flags.insert(Flags::WIDE_CHAR);
            cell.push_zerowidth(c);
            return true;
        }
        if cluster.width() != if wide { 2 } else { 1 } {
            return false;
        }
        self.term.grid_mut()[row][col].push_zerowidth(c);
        true
    }
}

// Forward the vte Handler contract instead of reparsing escapes in a second
// UTF-8 scanner. Forwarded controls break adjacency even if the cursor returns.
macro_rules! forward {
    ($($name:ident($($arg:ident: $ty:ty),*);)*) => {$(
        fn $name(&mut self, $($arg: $ty),*) {
            *self.contiguous = false;
            Handler::$name(self.term, $($arg),*);
        }
    )*};
}

impl Handler for Writer<'_> {
    fn input(&mut self, c: char) {
        if c.is_ascii() || matches!(c, '\u{4e00}'..='\u{9fff}') || !self.extend(c) {
            self.term.input(c);
        }
        *self.contiguous = true;
    }

    // SGR changes the template for subsequent cells, not the position
    // or style of the base character of an unfinished grapheme.
    fn terminal_attribute(&mut self, attr: Attr) {
        self.term.terminal_attribute(attr);
    }

    forward! {
        set_title(arg0: Option<String>);
        set_cursor_style(arg0: Option<CursorStyle>);
        set_cursor_shape(arg0: CursorShape);
        goto(arg0: i32, arg1: usize);
        goto_line(arg0: i32);
        goto_col(arg0: usize);
        insert_blank(arg0: usize);
        move_up(arg0: usize);
        move_down(arg0: usize);
        identify_terminal(arg0: Option<char>);
        device_status(arg0: usize);
        move_forward(arg0: usize);
        move_backward(arg0: usize);
        move_down_and_cr(arg0: usize);
        move_up_and_cr(arg0: usize);
        put_tab(arg0: u16);
        backspace();
        carriage_return();
        linefeed();
        bell();
        substitute();
        newline();
        set_horizontal_tabstop();
        scroll_up(arg0: usize);
        scroll_down(arg0: usize);
        insert_blank_lines(arg0: usize);
        delete_lines(arg0: usize);
        erase_chars(arg0: usize);
        delete_chars(arg0: usize);
        move_backward_tabs(arg0: u16);
        move_forward_tabs(arg0: u16);
        save_cursor_position();
        restore_cursor_position();
        clear_line(arg0: LineClearMode);
        clear_screen(arg0: ClearMode);
        clear_tabs(arg0: TabulationClearMode);
        set_tabs(arg0: u16);
        reset_state();
        reverse_index();
        set_mode(arg0: Mode);
        unset_mode(arg0: Mode);
        report_mode(arg0: Mode);
        set_private_mode(arg0: PrivateMode);
        unset_private_mode(arg0: PrivateMode);
        report_private_mode(arg0: PrivateMode);
        set_scrolling_region(arg0: usize, arg1: Option<usize>);
        set_keypad_application_mode();
        unset_keypad_application_mode();
        set_active_charset(arg0: CharsetIndex);
        configure_charset(arg0: CharsetIndex, arg1: StandardCharset);
        set_color(arg0: usize, arg1: Rgb);
        dynamic_color_sequence(arg0: String, arg1: usize, arg2: &str);
        reset_color(arg0: usize);
        clipboard_store(arg0: u8, arg1: &[u8]);
        clipboard_load(arg0: u8, arg1: &str);
        decaln();
        push_title();
        pop_title();
        text_area_size_pixels();
        text_area_size_chars();
        set_hyperlink(arg0: Option<Hyperlink>);
        set_mouse_cursor_icon(arg0: CursorIcon);
        report_keyboard_mode();
        push_keyboard_mode(arg0: KeyboardModes);
        pop_keyboard_modes(arg0: u16);
        set_keyboard_mode(arg0: KeyboardModes, arg1: KeyboardModesApplyBehavior);
        set_modify_other_keys(arg0: ModifyOtherKeys);
        report_modify_other_keys();
        set_scp(arg0: ScpCharPath, arg1: ScpUpdateMode);
    }
}

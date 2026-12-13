use nsh_app_zeterm_nsh::grid::Grid;
use nsh_base::{TerminalColor, TerminalEmulator, TerminalEmulatorEvent, TerminalSize};

#[test]
fn preserves_unicode_and_styling_across_every_split() {
    let sample = "中文 cafe\u{301} A❤️B a👩‍💻b 🇨🇳";
    let bytes = format!("\x1b[1;4;38;2;12;34;56;48;5;201m{sample}\x1b[0m!");
    for split in 0..=bytes.len() {
        let mut vt = Grid::new(TerminalSize::default(), 0);
        vt.feed(&bytes.as_bytes()[..split]);
        vt.feed(&bytes.as_bytes()[split..]);
        let line = vt.line(0);
        assert_eq!(line.text(), format!("{sample}!"), "split {split}");
        assert_eq!(line.runs.len(), 2);
        let style = line.runs[0].style;
        assert!(style.bold && style.underline);
        assert_eq!(style.fg, Some(TerminalColor::Rgb(12, 34, 56)));
        assert_eq!(style.bg, Some(TerminalColor::Indexed(201)));
        assert_eq!(line.runs[1].style, Default::default());
    }
}

#[test]
fn replies_report_hidden_cursor_and_clipboard_queries_are_inert() {
    let mut vt = Grid::new(TerminalSize::default(), 0);
    vt.feed(b"\x1b[?25l\x1b[?1h\x1b[?2004h\x1b[4;7H\x1b[6n\x1b]52;c;?\x07");
    assert!(vt.cursor().is_none());
    let pos = vt.cursor_position();
    assert_eq!((pos.row, pos.col), (3, 6));
    assert!(vt.modes().application_cursor && vt.modes().bracketed_paste);
    assert_eq!(
        vt.take_events(),
        [TerminalEmulatorEvent::Reply(b"\x1b[4;7R".to_vec())]
    );
    assert!(vt.take_events().is_empty());
}

#[test]
fn bounded_history_survives_alternate_screen_but_not_reset() {
    let mut vt = Grid::new(TerminalSize::new(20, 2), 2);
    vt.feed(b"0\r\n1\r\n2\r\n3\r\n4");
    assert_eq!(vt.line_count(), 4);
    assert_eq!(vt.line(0).text(), "1");
    vt.feed(b"\x1b[?1049h\x1b[Halternate");
    assert_eq!(vt.line(0).text(), "alternate");
    vt.feed(b"\x1b[?1049l");
    assert_eq!(vt.line(3).text(), "4");
    vt.feed(b"\x1bc");
    assert_eq!(vt.line_count(), 2);
    assert!(vt.line(0).text().is_empty());
}

#[test]
fn grapheme_columns_survive_split_reads_replies_and_overwrite() {
    for sample in ["❤️", "👩‍💻", "👍🏽", "1️⃣", "👨‍👩‍👧‍👧", "🇨🇳"]
    {
        let input = format!("A\x1b[1m{sample}\x1b[0mB\x1b[6n");
        for split in 0..=input.len() {
            let mut vt = Grid::new(TerminalSize::new(10, 2), 0);
            vt.feed(&input.as_bytes()[..split]);
            vt.feed(&input.as_bytes()[split..]);
            let line = vt.line(0);
            assert_eq!(line.text(), format!("A{sample}B"));
            assert!(line.runs[1].style.bold);
            assert_eq!(vt.cursor_position().col, 4);
            assert_eq!(
                vt.take_events(),
                [TerminalEmulatorEvent::Reply(b"\x1b[1;5R".to_vec())],
                "{sample} split at {split}"
            );
            vt.feed(b"\x1b[2Gxy");
            assert_eq!(vt.line(0).text(), "AxyB");
        }
    }
}

#[test]
fn widening_at_the_margin_wraps_once_and_keeps_the_next_cell() {
    for sample in ["❤️", "1️⃣", "👩‍💻", "🇨🇳"] {
        let mut vt = Grid::new(TerminalSize::new(4, 2), 5);
        for byte in format!("abc{sample}X").as_bytes() {
            vt.feed(std::slice::from_ref(byte));
        }
        assert_eq!(vt.line(0).text(), "abc");
        assert_eq!(vt.line(1).text(), format!("{sample}X"));
        assert_eq!((vt.cursor_position().row, vt.cursor_position().col), (1, 3));
        vt.resize(TerminalSize::new(10, 2));
        assert_eq!(vt.line(0).text(), format!("abc{sample}X"));
    }
}

#[test]
fn styling_inside_a_cluster_keeps_the_base_style_and_next_column() {
    for (base, suffix) in [("❤", "\u{fe0f}"), ("👩", "\u{200d}💻"), ("🇨", "🇳")] {
        let mut vt = Grid::new(TerminalSize::new(8, 2), 0);
        vt.feed(format!("A{base}\x1b[1m{suffix}B").as_bytes());
        assert_eq!(vt.cursor_position().col, 4, "{base}{suffix}");
        let line = vt.line(0);
        assert_eq!(line.runs[0].text, format!("A{base}{suffix}"));
        assert_eq!(line.runs[1].text, "B");
        assert!(line.runs[1].style.bold);
    }
}

#[test]
fn marks_are_bounded_even_after_cursor_moves_and_split_reads() {
    let mut vt = Grid::new(TerminalSize::new(8, 2), 0);
    vt.feed(b"a");
    for _ in 0..128 {
        vt.feed("\x1b[2G\u{301}".as_bytes());
    }
    vt.feed("b\u{301}!".as_bytes());
    assert_eq!(
        vt.line(0).text(),
        format!("a{}b\u{301}!", "\u{301}".repeat(64))
    );
    assert_eq!(vt.cursor_position().col, 3);
}

#[test]
fn widening_in_insert_mode_shifts_the_tail_once_and_respects_no_wrap() {
    let mut vt = Grid::new(TerminalSize::new(8, 2), 0);
    vt.feed("abcdefg\x1b[3G\x1b[4h❤️".as_bytes());
    assert_eq!(vt.line(0).text(), "ab❤️cdef");
    assert_eq!(vt.cursor_position().col, 4);
    vt.feed("\x1b[4l\x1b[?7l\x1b[8G❤️Z".as_bytes());
    assert_eq!(vt.line(0).text(), "ab❤️cdeZ");
    assert_eq!(vt.cursor_position().row, 0);
}

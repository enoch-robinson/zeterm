//! Compare candidate parsers on byte boundaries without creating an application window.
use nsh_app_zeterm_nsh::grid::Grid;
use nsh_base::{TerminalEmulator, TerminalSize, VtEmulator};

fn main() {
    for input in [
        "中文 café",
        "中文 cafe\u{301}",
        "A❤️B",
        "a👩‍💻b",
        "🇨🇳",
        "终端 · 42",
    ] {
        let mut nsh = VtEmulator::new(TerminalSize::new(80, 24), 10000);
        let mut alt = Grid::new(TerminalSize::new(80, 24), 10000);
        for byte in input.as_bytes() {
            let part = std::slice::from_ref(byte);
            nsh.feed(part);
            alt.feed(part);
        }
        let nsh_text = nsh.line(0).text();
        println!(
            "{input:?}: NSH exact={} cols={}, Alacritty exact={} cols={}",
            nsh_text == input,
            nsh.cursor_position().col,
            alt.line(0).text() == input,
            alt.cursor_position().col,
        );
    }
}

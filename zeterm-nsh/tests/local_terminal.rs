//! Exercise the actual PTY and NSH terminal parser together, without a display server.
#![cfg(unix)]

use std::io::{Read, Write};
use std::sync::mpsc;
use std::time::Duration;

use nsh_app_zeterm_nsh::grid::Grid;
use nsh_base::{TerminalEmulator, TerminalSize};
use portable_pty::{CommandBuilder, PtySize, native_pty_system};

#[test]
fn shell_receives_resize_and_input_and_restores_primary_screen() -> anyhow::Result<()> {
    let pair = native_pty_system().openpty(PtySize::default())?;
    let mut reader = pair.master.try_clone_reader()?;
    let mut writer = pair.master.take_writer()?;
    let mut command = CommandBuilder::new("/bin/sh");
    // Wait for input before reading the size so the resize cannot race stty.
    command.args([
        "-c",
        r#"
        set -e
        test -t 0 && test -t 1 || exit 2
        stty echo
        printf 'primary:'
        IFS= read -r input
        printf 'size:'
        stty size
        stty -echo
        printf '\033[?1049h\033[2J\033[Halternate:'
        IFS= read -r alternate
        printf '%s\033[?1049l' "$alternate"
        printf '\033[32mreply:%s\033[0m\n' "$input"
    "#,
    ]);
    let mut child = pair.slave.spawn_command(command)?;
    drop(pair.slave);
    pair.master.resize(PtySize {
        cols: 101,
        rows: 31,
        ..PtySize::default()
    })?;
    let (tx, rx) = mpsc::sync_channel(1);
    std::thread::spawn(move || {
        let mut bytes = Vec::new();
        // Synchronize on PTY output instead of assuming how long a TUI
        // needs to turn off kernel echo and switch screens.
        let result = (|| -> std::io::Result<_> {
            for (prompt, input) in [
                ("primary:", "终端 café cafe\u{301}\n"),
                ("alternate:", "only-in-tui\n"),
            ] {
                while !bytes.ends_with(prompt.as_bytes()) {
                    let mut byte = [0];
                    reader.read_exact(&mut byte)?;
                    bytes.push(byte[0]);
                }
                writer.write_all(input.as_bytes())?;
                writer.flush()?;
            }
            reader.read_to_end(&mut bytes)?;
            Ok(bytes)
        })();
        let _ = tx.send(result);
    });
    let result = rx.recv_timeout(Duration::from_secs(5));
    if result.is_err() {
        child.kill()?;
    }
    let status = child.wait()?;
    let bytes = result??;
    assert!(status.success(), "{status:?}");

    let mut vt = Grid::new(TerminalSize::default(), 100);
    vt.resize(TerminalSize::new(101, 31));
    let leave = b"\x1b[?1049l";
    let boundary = bytes
        .windows(leave.len())
        .position(|seq| seq == leave)
        .unwrap();
    for byte in &bytes[..boundary] {
        // Split even UTF-8 scalars and VT escapes across reads.
        vt.feed(std::slice::from_ref(byte));
    }
    assert_eq!(vt.line(0).text(), "alternate:only-in-tui");
    vt.feed(&bytes[boundary..]);
    let screen: Vec<_> = (0..vt.line_count())
        .map(|row| vt.line(row).text().trim_end().to_owned())
        .collect();
    assert_eq!(screen.len(), 31);
    assert!(screen.iter().any(|s| s == "size:31 101"), "{screen:?}");
    assert!(
        screen.iter().any(|s| s == "reply:终端 café cafe\u{301}"),
        "{screen:?}"
    );
    assert_eq!(screen[0], "primary:终端 café cafe\u{301}");
    assert!(!screen.iter().any(|s| s.contains("only-in-tui")));
    Ok(())
}

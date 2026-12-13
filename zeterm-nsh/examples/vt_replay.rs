//! Deterministic VT throughput probe. This excludes PTY I/O and presentation.
use std::fmt::Write;
use std::time::Instant;

use nsh_base::{TerminalEmulator, TerminalSize, VtEmulator};

const MIB: usize = 1024 * 1024;
const ROWS: usize = 40;
const HISTORY: usize = 10_000;

fn main() {
    let mut input = String::with_capacity(MIB);
    for row in 0..MIB / 64 {
        let start = input.len();
        write!(input, "\x1b[38;2;1;92;200m{row:05} 终端 café\x1b[0m").unwrap();
        while input.len() - start < 62 {
            input.push('.');
        }
        input.push_str("\r\n");
    }
    assert_eq!(input.len(), MIB);
    let size = TerminalSize::new(144, ROWS as u16);
    println!("NSH");
    replay(&input, VtEmulator::new(size, HISTORY));
    println!("Alacritty via NSH");
    replay(&input, nsh_app_zeterm_nsh::grid::Grid::new(size, HISTORY));
}

fn replay(input: &str, mut vt: impl TerminalEmulator) {
    let mut times = Vec::new();
    let start = Instant::now();
    for _ in 0..60 {
        for chunk in input.as_bytes().chunks(16_381) {
            let now = Instant::now();
            vt.feed(chunk);
            times.push(now.elapsed());
        }
    }
    let elapsed = start.elapsed();
    assert_eq!(vt.line_count(), HISTORY + ROWS);
    // The final CRLF leaves one empty line beneath the final numbered line.
    for i in 0..vt.line_count() - 1 {
        let expected = MIB / 64 - (vt.line_count() - 1) + i;
        let line = vt.line(i).text();
        assert!(
            line.starts_with(&format!("{expected:05} 终端 café")),
            "line {i}: {line}"
        );
    }
    times.sort_unstable();
    let percentile = |pct: usize| times[(times.len() * pct).div_ceil(100) - 1].as_secs_f64() * 1e3;
    println!(
        "bytes={} retained={} elapsed_s={:.3} MiB/s={:.2} feed_p95_ms={:.3} feed_p99_ms={:.3}",
        input.len() * 60,
        vt.line_count(),
        elapsed.as_secs_f64(),
        60.0 / elapsed.as_secs_f64(),
        percentile(95),
        percentile(99)
    );
}

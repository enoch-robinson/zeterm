//! Blocking PTY operations stay off the NSH engine thread.
pub(crate) mod files;
pub(crate) mod remote;
pub(crate) mod transfer;
#[cfg(unix)]
mod unix;
use std::io::Read;
#[cfg(windows)]
use std::io::Write;
use std::thread;
#[cfg(unix)]
use unix::write_input;

use anyhow::Result;
use async_channel::{Receiver, Sender};
use portable_pty::{CommandBuilder, PtySize, native_pty_system};

pub enum Input {
    Data(Vec<u8>),
    Resize(PtySize),
}

enum Stop {
    Eof,
    WriteFailed,
}

pub enum Output {
    Ready,
    Bytes(Vec<u8>),
    Exited(u32),
    RemoteEnd(Option<u32>),
    Failed,
}

/// Closing a session must not queue behind a blocked write. Only the UI
/// owns strong senders for shutdown, so dropping the last handle cancels too.
#[derive(Clone)]
pub struct Session {
    stop: Sender<Stop>,
    pub input: Sender<Input>,
    pub files: Option<files::Remote>,
}

impl Session {
    pub fn close(&self) -> bool {
        self.input.close();
        self.stop.close()
    }

    pub fn same_channel(&self, other: &Self) -> bool {
        self.input.same_channel(&other.input)
    }
}

pub fn start(size: PtySize) -> std::io::Result<(Session, Receiver<Output>)> {
    start_program(size, CommandBuilder::new_default_prog)
}

fn start_program(
    size: PtySize,
    program: impl FnOnce() -> CommandBuilder + Send + 'static,
) -> std::io::Result<(Session, Receiver<Output>)> {
    let (input, commands) = async_channel::bounded(128);
    let (events, output) = async_channel::bounded(32);
    let (stop, shutdown) = async_channel::bounded(1);
    let eof = stop.downgrade();
    thread::Builder::new()
        .name("local-pty".into())
        .spawn(move || {
            if serve(size, program(), commands, &events, shutdown, eof).is_err() {
                let _ = events.send_blocking(Output::Failed);
            }
        })?;
    Ok((
        Session {
            stop,
            input,
            files: None,
        },
        output,
    ))
}

fn serve(
    size: PtySize,
    mut command: CommandBuilder,
    commands: Receiver<Input>,
    events: &Sender<Output>,
    shutdown: Receiver<Stop>,
    eof: async_channel::WeakSender<Stop>,
) -> Result<()> {
    let pair = native_pty_system().openpty(size)?;
    #[cfg(unix)]
    let (mut reader, mut writer, wake_reader) = unix::streams(pair.master.as_ref())?;
    #[cfg(windows)]
    let (mut reader, mut writer) = (pair.master.try_clone_reader()?, pair.master.take_writer()?);
    command.env("TERM", "xterm-256color");
    let mut child = pair.slave.spawn_command(command)?;
    drop(pair.slave);

    let abort = eof.clone();
    let output = events.clone();
    let drain = thread::Builder::new()
        .name("local-output".into())
        .spawn(move || {
            let result = output
                .send_blocking(Output::Ready)
                .map_err(|_| std::io::ErrorKind::BrokenPipe.into())
                .and_then(|()| copy_output(&mut reader, &output));
            if let Some(stop) = eof.upgrade() {
                if result.is_ok() && !output.is_closed() {
                    let _ = stop.try_send(Stop::Eof);
                } else {
                    stop.close();
                }
            }
            result
        });
    let queue = commands.clone();
    let write = thread::Builder::new()
        .name("local-input".into())
        .spawn(move || -> Result<()> {
            while let Ok(input) = queue.recv_blocking() {
                if queue.is_closed() {
                    break;
                }
                let result = match input {
                    Input::Data(data) => {
                        write_input(&mut writer, &data, || queue.is_closed()).map_err(Into::into)
                    },
                    Input::Resize(size) => pair.master.resize(size),
                };
                if result.is_err() {
                    if let Some(stop) = abort.upgrade() {
                        let _ = stop.try_send(Stop::WriteFailed);
                    }
                    return result;
                }
            }
            Ok(())
        });
    // An EOF notification preserves the real exit code. Closing the channel
    // instead interrupts blocked I/O by terminating the child first.
    let reason = if drain.is_ok() && write.is_ok() {
        shutdown.recv_blocking().ok()
    } else {
        None
    };
    commands.close();
    if !matches!(reason, Some(Stop::Eof)) && child.try_wait()?.is_none() {
        child.kill()?;
    }
    let status = child.wait()?;
    // Natural EOF is sent only after the reader has drained the PTY.
    #[cfg(unix)]
    drop(wake_reader);
    let written = write?
        .join()
        .map_err(|_| anyhow::anyhow!("writer stopped"))?;
    drain?
        .join()
        .map_err(|_| anyhow::anyhow!("reader stopped"))??;
    if matches!(reason, Some(Stop::WriteFailed)) {
        written?;
    }
    let _ = events.send_blocking(Output::Exited(status.exit_code()));
    Ok(())
}

#[cfg(windows)]
fn write_input(
    writer: &mut impl Write,
    data: &[u8],
    _closed: impl Fn() -> bool,
) -> std::io::Result<()> {
    writer.write_all(data)?;
    writer.flush()
}

fn copy_output(reader: &mut impl Read, events: &Sender<Output>) -> std::io::Result<()> {
    let mut buf = [0; 16 * 1024];
    loop {
        match reader.read(&mut buf) {
            Ok(0) => return Ok(()),
            Ok(n) => {
                if events
                    .send_blocking(Output::Bytes(buf[..n].to_vec()))
                    .is_err()
                {
                    return Ok(());
                }
            },
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
            Err(e) => return Err(e),
        }
    }
}

#[cfg(all(test, unix))]
mod tests {
    use std::sync::mpsc;
    use std::time::{Duration, Instant};

    use super::*;

    // Give every blocking test read a timeout without polling the production queue.
    fn forward(output: Receiver<Output>) -> mpsc::Receiver<Output> {
        let (tx, rx) = mpsc::sync_channel(1);
        thread::spawn(move || {
            while let Ok(event) = output.recv_blocking() {
                if tx.send(event).is_err() {
                    break;
                }
            }
        });
        rx
    }

    #[test]
    #[cfg(target_os = "linux")]
    fn repeated_sessions_release_processes_and_descriptors() {
        // Count descriptors in an isolated process so parallel tests cannot
        // hide a leak or create false positives.
        const KEY: &str = "ZETERM_TEST_SESSION_CHILD";
        if std::env::var_os(KEY).is_none() {
            let output = std::process::Command::new(std::env::current_exe().unwrap())
                .args([
                    "repeated_sessions_release_processes_and_descriptors",
                    "--nocapture",
                ])
                .env(KEY, "1")
                .output()
                .unwrap();
            // Keep the nested libtest report out of NSH's test counter.
            let stdout = String::from_utf8_lossy(&output.stdout);
            assert!(
                output.status.success(),
                "{stdout}\n{}",
                String::from_utf8_lossy(&output.stderr)
            );
            let summary = stdout
                .lines()
                .find(|line| line.contains("100 shells reaped;"))
                .expect("the isolated run must execute the lifecycle test");
            println!("{summary}");
            return;
        }
        let descriptors = || std::fs::read_dir("/proc/self/fd").unwrap().count();
        let before = descriptors();
        for i in 0..100 {
            let (session, output) = start_program(PtySize::default(), || {
                let mut command = CommandBuilder::new("/bin/sh");
                command.args(["-c", "printf '%s\\n' $$; read word"]);
                command
            })
            .unwrap();
            let rx = forward(output);
            let next = || rx.recv_timeout(Duration::from_secs(5)).unwrap();
            assert!(matches!(next(), Output::Ready));
            let mut pid = Vec::new();
            while !pid.ends_with(b"\n") {
                let Output::Bytes(chunk) = next() else {
                    panic!("missing shell PID")
                };
                pid.extend(chunk);
            }
            let pid: u32 = std::str::from_utf8(&pid).unwrap().trim().parse().unwrap();
            if i % 2 == 0 {
                assert!(session.close());
            } else {
                drop(session);
            }
            loop {
                match next() {
                    Output::Bytes(_) => continue,
                    Output::Exited(_) => break,
                    _ => panic!("shell did not exit cleanly"),
                }
            }
            assert!(!std::path::Path::new(&format!("/proc/{pid}")).exists());
        }
        let after = descriptors();
        println!("100 shells reaped; descriptors: {before} -> {after}");
        assert_eq!(before, after);
    }

    #[test]
    fn closing_an_interactive_session_reaps_the_child_and_closes_input() {
        let (session, output) = start_program(PtySize::default(), || {
            let mut command = CommandBuilder::new("/bin/sh");
            command.args(["-c", "printf 'running'; read word"]);
            command
        })
        .unwrap();
        let rx = forward(output);
        let mut closing = false;
        let mut phase = "ready";
        loop {
            match rx
                .recv_timeout(Duration::from_secs(5))
                .unwrap_or_else(|err| panic!("waiting for {phase}: {err}"))
            {
                Output::Ready => phase = "child output",
                Output::Bytes(_) if !closing => {
                    phase = "exit";
                    assert!(session.close());
                    closing = true;
                },
                Output::Bytes(_) => (),
                Output::Exited(_) => {
                    assert!(closing && session.input.is_closed());
                    break;
                },
                Output::RemoteEnd(_) | Output::Failed => panic!("close failed"),
            }
        }
    }

    #[test]
    #[cfg(target_os = "linux")]
    fn close_does_not_wait_for_another_owner_of_the_slave() {
        let (session, output) = start_program(PtySize::default(), || {
            let mut command = CommandBuilder::new("/bin/sh");
            command.args(["-c", "tty; read word"]);
            command
        })
        .unwrap();
        let rx = forward(output);
        let next = |phase| {
            rx.recv_timeout(Duration::from_secs(3))
                .unwrap_or_else(|err| panic!("waiting for {phase}: {err}"))
        };
        assert!(matches!(next("ready"), Output::Ready));
        let mut path = Vec::new();
        while !path.ends_with(b"\n") {
            let Output::Bytes(part) = next("slave name") else {
                panic!("no tty")
            };
            path.extend(part);
        }
        let path = std::str::from_utf8(&path).unwrap().trim();
        assert!(
            path.strip_prefix("/dev/pts/")
                .is_some_and(|n| n.parse::<u32>().is_ok())
        );
        // Model a descendant that keeps the slave open past its parent.
        let held = std::fs::File::open(path).unwrap();
        assert!(session.close());
        assert!(matches!(next("explicit close"), Output::Exited(_)));
        drop(held);
    }

    #[test]
    fn close_interrupts_a_backpressured_writer() {
        for explicit in [false, true] {
            let (session, output) = start_program(PtySize::default(), || {
                let mut command = CommandBuilder::new("/bin/sh");
                // Acknowledge the first byte, then leave the rest of the write
                // blocked in the kernel. Bound the child lifetime even on failure.
                command.args([
                    "-c",
                    "stty raw -echo; printf R; dd bs=1 count=1 2>/dev/null; exec sleep 8",
                ]);
                command
            })
            .unwrap();
            let rx = forward(output);
            let next = |phase: &str| {
                rx.recv_timeout(Duration::from_secs(3))
                    .unwrap_or_else(|err| panic!("explicit={explicit}, waiting for {phase}: {err}"))
            };
            assert!(matches!(next("ready"), Output::Ready));
            assert!(matches!(next("raw mode"), Output::Bytes(bytes) if bytes == b"R"));
            session
                .input
                .send_blocking(Input::Data(vec![b'x'; 1024 * 1024]))
                .unwrap();
            assert!(matches!(next("first byte"), Output::Bytes(bytes) if bytes == b"x"));
            while session.input.try_send(Input::Data(vec![b'y'])).is_ok() {}
            assert!(session.input.is_full());
            if explicit {
                assert!(session.close());
                assert!(session.input.is_closed());
            } else {
                drop(session);
            }
            assert!(matches!(next("exit"), Output::Exited(_)));
        }
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn backpressured_input_resumes_without_duplication_or_loss() {
        let (session, output) = start_program(PtySize::default(), || {
            let mut command = CommandBuilder::new("/bin/sh");
            command.args(["-c", "stty raw -echo; printf R; dd bs=1 count=1 2>/dev/null; dd bs=4096 count=256 iflag=fullblock 2>/dev/null"]);
            command
        }).unwrap();
        let rx = forward(output);
        let deadline = Instant::now() + Duration::from_secs(10);
        let next = || {
            rx.recv_timeout(deadline.saturating_duration_since(Instant::now()))
                .unwrap()
        };
        assert!(matches!(next(), Output::Ready));
        assert!(matches!(next(), Output::Bytes(bytes) if bytes == b"R"));
        let data = (0..=1024 * 1024)
            .map(|i| (i % 251) as u8)
            .collect::<Vec<_>>();
        session
            .input
            .send_blocking(Input::Data(data.clone()))
            .unwrap();
        let mut received = Vec::new();
        loop {
            match next() {
                Output::Bytes(bytes) => received.extend(bytes),
                Output::Exited(0) => break,
                _ => panic!("input replay failed"),
            }
        }
        assert_eq!(received.len(), data.len());
        assert!(received == data);
    }

    #[test]
    fn slow_consumer_gets_every_byte_before_exit() {
        // More than twice the output channel's 32 × 16 KiB capacity.
        let (_input, output) = start_program(PtySize::default(), || {
            let mut command = CommandBuilder::new("/bin/sh");
            command.args([
                "-c",
                "awk 'BEGIN { for(i=0;i<65537;i++) printf \"%016d\",i }'",
            ]);
            command
        })
        .unwrap();
        let rx = forward(output);
        let mut bytes = Vec::new();
        let deadline = Instant::now() + Duration::from_secs(15);
        loop {
            match rx
                .recv_timeout(deadline.saturating_duration_since(Instant::now()))
                .unwrap()
            {
                Output::Ready => (),
                Output::Bytes(chunk) => bytes.extend(chunk),
                Output::Exited(0) => break,
                Output::Exited(code) => panic!("unexpected exit {code}"),
                Output::RemoteEnd(_) | Output::Failed => panic!("PTY failed"),
            }
        }
        assert_eq!(bytes.len(), 65537 * 16);
        for (i, chunk) in bytes.as_chunks::<16>().0.iter().enumerate() {
            assert_eq!(chunk, format!("{i:016}").as_bytes());
        }
    }

    #[test]
    fn drains_output_before_reporting_the_exit_code() {
        let (session, output) = start_program(PtySize::default(), || {
            let mut command = CommandBuilder::new("/bin/sh");
            command.args(["-c", "read word; printf 'done:%s' \"$word\"; exit 7"]);
            command
        })
        .unwrap();
        let rx = forward(output);
        let mut bytes = Vec::new();
        loop {
            match rx.recv_timeout(Duration::from_secs(5)).unwrap() {
                Output::Ready => session
                    .input
                    .send_blocking(Input::Data(b"hello\n".to_vec()))
                    .unwrap(),
                Output::Bytes(data) => bytes.extend(data),
                Output::Exited(code) => {
                    assert_eq!(code, 7);
                    assert!(bytes.ends_with(b"done:hello"));
                    break;
                },
                Output::RemoteEnd(_) | Output::Failed => panic!("PTY failed"),
            }
        }
    }
}

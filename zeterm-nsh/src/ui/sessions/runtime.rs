//! Shared terminal presentation and transport ownership. A session has exactly one
//! owning pane; a restored pane never starts from a resize event.
use super::{Desk, Pane, Sessions, TerminalApi, controls, tr};
use crate::local::{self, Input, Output, Session};
use nsh_core::prelude::*;
use std::time::{Duration, Instant};

const PARSE_BUDGET: Duration = Duration::from_millis(4);

#[derive(Clone)]
pub(super) enum Slot {
    Idle,
    Restored,
    AwaitingSize,
    Mounting(Session, async_channel::Receiver<Output>),
    Starting(Session),
    Running(Session),
    Closing { remove_tab: bool },
}

impl Slot {
    pub fn restored(&self) -> bool {
        matches!(self, Self::Restored)
    }

    pub fn inactive(&self) -> bool {
        matches!(self, Self::Idle | Self::Restored)
    }

    fn input(&self) -> Option<&Session> {
        match self {
            Self::Starting(session) | Self::Running(session) => Some(session),
            _ => None,
        }
    }
}

impl Pane {
    pub fn files(self) -> Option<(String, local::files::Remote)> {
        let name = self.ssh_label.get()?;
        // Keep the immutable session number visible even for identical host names
        // or renamed tabs, including when reviewing a queued transfer.
        self.slot.with(|s| {
            Some((
                format!("SSH {} · {name}", self.id),
                s.input()?.files.clone()?,
            ))
        })
    }

    pub fn waiting(self) -> bool {
        self.slot.with(Slot::restored)
    }

    pub fn removable(self) -> bool {
        self.slot.with(Slot::inactive)
    }

    pub fn connected(self) -> bool {
        self.slot.with(|s| {
            matches!(
                s,
                Slot::Mounting(..) | Slot::Starting(_) | Slot::Running(_) | Slot::Closing { .. }
            )
        })
    }

    pub fn ready(self) -> bool {
        self.slot.with(|slot| matches!(slot, Slot::Running(_)))
    }

    pub fn action_disabled(self) -> bool {
        self.confirming.get()
            || self.slot.with(|slot| {
                matches!(
                    slot,
                    Slot::AwaitingSize | Slot::Mounting(..) | Slot::Closing { .. }
                )
            })
    }

    pub fn resized(self, size: portable_pty::PtySize, desk: Desk, tabs: Sessions) {
        self.size.set(Some(size));
        if self
            .slot
            .with_untracked(|s| matches!(s, Slot::AwaitingSize))
        {
            self.slot.set(Slot::Idle);
            launch(self, desk, tabs);
        } else if self
            .slot
            .with_untracked(|s| matches!(s, Slot::Mounting(..)))
        {
            self.mount_ssh(desk, tabs);
        } else {
            self.send(Input::Resize(size));
        }
    }

    // Leave early output in the bounded receiver until the keyed surface
    // reports a real grid. The first Resize also fires for a default-size grid.
    pub(super) fn mount_ssh(self, desk: Desk, tabs: Sessions) {
        let Some(size) = self.size.get_untracked() else {
            return;
        };
        if let Slot::Mounting(session, output) = self.slot.get_untracked() {
            self.bind(desk, tabs, session, output);
            self.send(Input::Resize(size));
        }
    }

    pub fn current(self) -> Option<Session> {
        self.slot.with_untracked(|slot| slot.input().cloned())
    }

    pub fn owns(self, current: &Session) -> bool {
        self.slot
            .with_untracked(|slot| slot.input().is_some_and(|s| s.same_channel(current)))
    }

    pub fn send(self, input: Input) {
        if self.slot.with_untracked(|s| {
            s.input()
                .is_some_and(|queue| queue.input.try_send(input).is_err())
        }) {
            self.status.set(
                tr(
                    "Input not sent · session busy or closed",
                    "输入未发送，会话繁忙或已关闭",
                )
                .into(),
            );
        }
    }
}

pub(in crate::ui) fn launch(pane: Pane, desk: Desk, tabs: Sessions) {
    if !pane.slot.with_untracked(Slot::inactive) {
        return;
    }
    if pane.ssh_label.with_untracked(Option::is_some) {
        // Explicit "Open local shell" commands get their own surface.
        tabs.add(desk, None);
        return;
    }
    let Ok((commands, output)) = local::start(pane.size.get_untracked().unwrap_or_default()) else {
        pane.status
            .set(tr("Could not start terminal", "无法启动本地终端").into());
        return;
    };
    desk.initial.set(false);
    pane.status.set(tr("Starting…", "正在启动…").into());
    pane.bind(desk, tabs, commands, output);
}

impl Pane {
    fn bind(
        self,
        desk: Desk,
        tabs: Sessions,
        commands: Session,
        output: async_channel::Receiver<Output>,
    ) {
        let pane = self;
        let Pane {
            slot,
            status,
            confirming,
            dialog,
            handle,
            ..
        } = pane;
        let remote = pane.ssh_label.with_untracked(Option::is_some);
        pane.owner.run(|| {
            if tabs.active.get_untracked() == pane {
                tabs.finding.set(false);
            }
            slot.set(Slot::Starting(commands));
            if let Some(api) = handle.api::<TerminalApi>() {
                api.reset();
                if tabs.active.get_untracked() == pane {
                    api.focus();
                }
            }

            let _reader = spawn(async move {
                let mut end = if remote {
                    tr("SSH connection failed", "SSH 连接异常")
                } else {
                    tr("Local shell failed", "本地终端异常")
                }
                .to_owned();
                let mut parsing = Duration::ZERO;
                while let Ok(event) = output.recv().await {
                    match event {
                        Output::Ready => {
                            if let Slot::Starting(current) = slot.get_untracked()
                                && !current.input.is_closed()
                            {
                                slot.set(Slot::Running(current));
                                if remote {
                                    status.set(tr("SSH connected", "SSH 已连接").into());
                                } else {
                                    status.set(tr("Connected", "已连接").into());
                                    desk.started();
                                }
                            }
                        },
                        Output::Bytes(bytes) => {
                            let start = Instant::now();
                            if let Some(api) = handle.api::<TerminalApi>() {
                                api.write_bytes(&bytes, tabs.splits.visible(pane.id));
                            }
                            // A continuously ready channel never suspends recv(). Return
                            // control to NSH without depending on a visible window's vsync.
                            parsing += start.elapsed();
                            if output.is_empty() {
                                parsing = Duration::ZERO;
                            } else if parsing >= PARSE_BUDGET {
                                timer(Duration::from_millis(1)).await;
                                parsing = Duration::ZERO;
                            }
                        },
                        Output::Exited(code) => {
                            end = format!("{} · {code}", tr("Exited", "已退出"));
                            break;
                        },
                        Output::RemoteEnd(code) => {
                            end = match code {
                                Some(code) => {
                                    format!("{} · {code}", tr("SSH exited", "SSH 已退出"))
                                },
                                None => tr("SSH disconnected", "SSH 已断开").into(),
                            };
                            break;
                        },
                        Output::Failed => break,
                    }
                }
                if std::env::var("ZETERM_PROBE").as_deref() == Ok("1")
                    && let Some(api) = handle.api::<TerminalApi>()
                {
                    let count = api.parsed_bytes();
                    let _report = blocking(move || eprintln!("zeterm parsed bytes: {count}"));
                }
                let remove_tab =
                    slot.with_untracked(|s| matches!(s, Slot::Closing { remove_tab: true }));
                batch(|| {
                    status.set(end);
                    confirming.set(false);
                    slot.set(Slot::Idle);
                });
                if let Some(prompt) = dialog.get_untracked() {
                    prompt.close();
                }
                if remove_tab {
                    tabs.finish_close(desk, pane);
                }
            });
        });
    }
}

pub(in crate::ui) fn toggle_shell(pane: Pane, desk: Desk, tabs: Sessions) {
    request_close(pane, desk, tabs, false);
}

pub(super) fn request_close(pane: Pane, desk: Desk, tabs: Sessions, remove_tab: bool) {
    let Pane {
        slot,
        status,
        confirming,
        dialog,
        handle,
        ..
    } = pane;

    let remote = pane.ssh_label.with_untracked(Option::is_some);
    let Some(current) = pane.current() else {
        if !remote && !remove_tab {
            launch(pane, desk, tabs);
        }
        return;
    };
    if confirming.get_untracked() {
        return;
    }
    confirming.set(true);
    let _decision = spawn(async move {
        let confirmed = controls::confirm_destructive(
            dialog,
            if remote {
                tr("Disconnect SSH session?", "断开 SSH 连接？")
            } else {
                tr("Close local shell?", "关闭本地终端？")
            },
            if remote && pane.transfer.active() {
                tr(
                    "This will stop the file transfer and may leave a partial file. Unsaved work may be lost.",
                    "断开将停止文件传输，可能留下不完整的文件，未保存的更改可能丢失。",
                )
            } else {
                tr(
                    "Running tasks may stop. Unsaved work may be lost.",
                    "运行中的任务可能停止，未保存的更改可能丢失。",
                )
            },
            if remote {
                tr("Disconnect", "断开")
            } else {
                tr("Close", "关闭")
            },
        )
        .await;
        // A natural exit during confirmation must never close a new session.
        if !pane.owns(&current) {
            return;
        }
        if confirmed && current.close() {
            slot.set(Slot::Closing { remove_tab });
            confirming.set(false);
            status.set(
                if remote {
                    tr("Disconnecting SSH…", "正在断开 SSH…")
                } else {
                    tr("Closing…", "正在关闭…")
                }
                .into(),
            );
            return;
        }
        confirming.set(false);
        if confirmed {
            status.set(
                if remote {
                    tr("Could not disconnect SSH · retry", "SSH 断开失败，请重试")
                } else {
                    tr("Could not close · retry", "关闭失败，请重试")
                }
                .into(),
            );
        }
        if let Some(api) = handle.api::<TerminalApi>() {
            api.focus();
        }
    });
}

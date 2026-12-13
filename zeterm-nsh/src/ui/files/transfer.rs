//! Shared presentation of a queue entry in Pulse and the SFTP footer.
use super::{Pane, controls, queue::Item, tr};
use crate::local::transfer::State;
use nsh_base::theme;
use nsh_core::prelude::*;
use zeterm_ssh::{TransferDirection::Upload, format_file_size};

pub(super) fn compact() -> bool {
    window().width.0 < 630. * nsh_core::element::font_scale()
}

impl Item {
    pub fn summary(self, details: bool) -> Option<String> {
        let state = self.state()?;
        let upload = self.plan()?.direction == Upload;
        Some(match state {
            State::Waiting => tr("Queued", "等待中").into(),
            State::Withdrawn => tr("Cancelled before start", "已取消，未开始").into(),
            State::NotStarted => tr("Disconnected before start", "连接已断开，未开始").into(),
            State::Active(sample) => {
                if self.stopping() {
                    return Some(tr("Cancelling…", "正在取消…").into());
                }
                let (done, total, rate) = (sample.bytes, sample.total, sample.rate);
                let verb = if sample.paused && self.paused() {
                    tr("Paused", "已暂停")
                } else if sample.paused {
                    tr("Resuming…", "正在继续…")
                } else if self.paused() {
                    tr("Pausing…", "正在暂停…")
                } else if sample.verifying {
                    tr("Verifying", "正在校验")
                } else if upload {
                    tr("Uploading", "上传中")
                } else {
                    tr("Downloading", "下载中")
                };
                let mut progress = format!("{verb} · {}", format_file_size(done));
                if let Some(n) = total {
                    progress.push_str(&format!(" / {}", format_file_size(n)));
                }
                if details && rate > 0 && !sample.paused && !self.paused() {
                    progress.push_str(&format!(" · {}/s", format_file_size(rate)));
                    if let Some(total) = total.filter(|n| *n > done) {
                        progress.push_str(&format!(
                            " · ≈ {}",
                            zeterm_ssh::format_duration((total - done).div_ceil(rate))
                        ));
                    }
                }
                progress
            },
            State::Complete(n) => format!(
                "{} · {}",
                if upload {
                    tr("Uploaded and verified", "已上传并校验")
                } else {
                    tr("Downloaded and verified", "已下载并校验")
                },
                format_file_size(n)
            ),
            State::Integrity => tr(
                "Content mismatch. Check destination.",
                "内容不一致，请检查目标文件。",
            )
            .into(),
            State::Unverified => tr(
                "Written, but couldn’t verify. Check destination.",
                "已写入，无法校验。请检查目标文件。",
            )
            .into(),
            State::Conflict => tr(
                "Target exists. Choose another name.",
                "目标已存在，请另存为其他名称。",
            )
            .into(),
            State::Cancelled => tr(
                "Cancelled. Check for a partial file.",
                "已取消，请检查残留文件。",
            )
            .into(),
            State::Denied => tr(
                "Permission denied. Check destination.",
                "权限不足，请检查目标。",
            )
            .into(),
            State::Interrupted => tr(
                "Transfer interrupted. Check destination.",
                "传输中断，请检查目标。",
            )
            .into(),
        })
    }

    pub(super) fn folders(self) -> (Option<String>, Option<String>) {
        let plan = self.plan();
        let Some(plan) = plan else {
            return (None, None);
        };
        let local = std::path::Path::new(&plan.local)
            .parent()
            .and_then(|p| p.to_str())
            .map(str::to_owned);
        let remote = plan.remote.rsplit_once('/').map(|(p, _)| {
            if p.is_empty() {
                "/".to_owned()
            } else {
                p.to_owned()
            }
        });
        (local, remote)
    }

    fn name(self) -> String {
        self.plan().map(|p| p.name.clone()).unwrap_or_default()
    }

    fn color(self) -> AdaptiveColor {
        if self.state().is_some_and(State::needs_attention) {
            theme().destructive
        } else {
            theme().foreground
        }
    }

    fn track(self) -> impl IntoElement {
        let fraction = move || match self.state() {
            Some(State::Active(sample)) => sample
                .total
                .filter(|n| *n > 0)
                .map(|n| 100. * sample.bytes as f32 / n as f32),
            _ => None,
        };
        when(
            move || fraction().is_some(),
            move || {
                controls::progress(
                    move || self.summary(false).unwrap_or_default(),
                    move || fraction().unwrap_or_default(),
                )
            },
        )
    }

    fn actions(self, pane: u64) -> impl IntoElement {
        view()
            .flex_row()
            .items_center()
            .gap_1()
            .flex_shrink_0()
            .child(when(
                move || self.active() && !self.stopping(),
                move || {
                    view()
                        .flex_row()
                        .gap_1()
                        .child(controls::live_secondary(
                            format!("pause-copy-{pane}-{}", self.id),
                            move || {
                                if self.paused() {
                                    tr("Resume", "继续")
                                } else {
                                    tr("Pause", "暂停")
                                }
                            },
                            move || self.toggle(),
                        ))
                        .child(controls::secondary(
                            format!("stop-copy-{pane}-{}", self.id),
                            tr("Cancel", "取消"),
                            move || self.cancel(),
                        ))
                },
            ))
            .child(when(
                move || self.state() == Some(State::Waiting),
                move || {
                    controls::secondary(
                        format!("withdraw-{pane}-{}", self.id),
                        tr("Cancel", "取消"),
                        move || self.cancel(),
                    )
                },
            ))
            .child(when(
                move || !self.active() && self.state() != Some(State::Waiting),
                move || {
                    controls::secondary(
                        format!("clear-copy-{pane}-{}", self.id),
                        tr("Dismiss", "关闭"),
                        move || self.dismiss(),
                    )
                },
            ))
    }

    pub fn activity(self, pane: Pane, open: impl Fn() + Copy + 'static) -> impl IntoElement {
        when(
            move || self.state().is_some(),
            move || {
                view()
                    .gap_1()
                    .px_3()
                    .py_2()
                    .child(
                        text(move || {
                            let Some(p) = self.plan() else {
                                return String::new();
                            };
                            if self.queue.len() == 1 {
                                return self.name();
                            }
                            let arrow = if p.direction == Upload { "↑" } else { "↓" };
                            format!("{arrow} {}  ·  {}", p.name, p.destination_folder)
                        })
                        .tooltip(controls::hint(
                            self.plan()
                                .map(|p| {
                                    if p.direction == Upload {
                                        p.remote.clone()
                                    } else {
                                        p.local.clone()
                                    }
                                })
                                .unwrap_or_default(),
                        ))
                        .text_sm()
                        .truncate()
                        .text_color(|| theme().foreground),
                    )
                    .child(self.track())
                    .child(
                        text(move || self.summary(false).unwrap_or_default())
                            .text_xs()
                            .tabular_nums()
                            .text_color(move || self.color()),
                    )
                    .child(
                        view()
                            .flex_row()
                            .items_center()
                            .justify_end()
                            .gap_1()
                            .child(when(
                                move || pane.ready(),
                                move || {
                                    controls::secondary(
                                        format!("files-copy-{}-{}", pane.id, self.id),
                                        tr("SFTP files", "SFTP 文件"),
                                        open,
                                    )
                                },
                            ))
                            .child(self.actions(pane.id)),
                    )
            },
        )
    }

    pub(super) fn footer(self, pane: Pane) -> impl IntoElement {
        when(
            move || self.state().is_some(),
            move || {
                view()
                    .style_with(move |s| {
                        if compact() {
                            s.flex_col()
                        } else {
                            s.flex_row().items_center()
                        }
                    })
                    .gap_2()
                    .flex_1()
                    .min_w(px(0.))
                    .child(
                        view()
                            .style_with(move |s| if compact() { s } else { s.flex_1() })
                            .min_w(px(0.))
                            .gap_1()
                            .child(
                                text(move || {
                                    if self.queue.full() {
                                        self.queue.capacity_hint().to_owned()
                                    } else {
                                        self.name()
                                    }
                                })
                                .truncate()
                                .text_xs()
                                .text_color(|| theme().muted_foreground),
                            )
                            .child(self.track()),
                    )
                    .child(
                        view()
                            .flex_row()
                            .gap_2()
                            .items_center()
                            .justify_end()
                            .flex_shrink(1.)
                            .child(
                                text(move || {
                                    self.summary(
                                        window().width.0 > 820. * nsh_core::element::font_scale(),
                                    )
                                    .unwrap_or_default()
                                })
                                .flex_shrink(1.)
                                .text_xs()
                                .tabular_nums()
                                .text_color(move || self.color()),
                            )
                            .child(self.actions(pane.id)),
                    )
            },
        )
    }
}

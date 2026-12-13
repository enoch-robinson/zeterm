//! A confirmation is valid only while both displayed paths still match.
use super::{Browser, Icon, Pane, controls, properties::property, tr};
use crate::local::{files::valid_name, transfer::Plan};
use nsh_base::theme;
use nsh_core::prelude::*;
use zeterm_ssh::TransferDirection::{Download, Upload};

#[derive(Clone, Copy)]
pub(super) struct Route {
    pub pane: Pane,
    pub source: Browser,
    pub target: Browser,
    pub download: bool,
    pub review: Signal<bool>,
}

impl Route {
    pub fn available(self) -> bool {
        self.pane.ready()
            && !self.pane.transfer.full()
            && self.source.available()
            && self.target.available()
            && self.source.selection.with(|e| {
                e.as_ref()
                    .is_some_and(|e| e.is_file() && valid_name(&e.name))
            })
    }

    pub fn trigger(self) -> impl IntoElement {
        controls::secondary(
            if self.download {
                "review-download"
            } else {
                "review-upload"
            },
            if self.download {
                tr("Download…", "下载…")
            } else {
                tr("Upload…", "上传…")
            },
            move || self.review.set(true),
        )
    }

    fn plan(self, name: String) -> Option<Plan> {
        if !valid_name(&name) {
            return None;
        }
        let file = self.source.selection.get_untracked()?;
        self.plan_for(file, name)
    }

    pub(super) fn plan_for(self, file: zeterm_ssh::DirEntry, name: String) -> Option<Plan> {
        if !file.is_file() || !valid_name(&file.name) {
            return None;
        }
        let destination_folder = self.target.path()?;
        let (local, remote, direction) = if self.download {
            (
                std::path::Path::new(&destination_folder)
                    .join(&name)
                    .to_str()?
                    .to_owned(),
                file.path,
                Download,
            )
        } else {
            (
                file.path,
                format!("{}/{name}", destination_folder.trim_end_matches('/')),
                Upload,
            )
        };
        Some(Plan {
            name,
            direction,
            local,
            remote,
            destination_folder,
        })
    }

    pub fn confirm(self) -> Option<impl IntoElement> {
        let name = signal(self.source.selection.get_untracked()?.name);
        let editing = signal(false);
        Some(
            view()
                .flex_1()
                .min_h(px(0.))
                .child(when(
                    move || editing.get(),
                    move || self.editor(name, editing),
                ))
                .child(when(
                    move || !editing.get(),
                    move || self.details(name.get_untracked(), editing),
                )),
        )
    }

    fn editor(self, name: Signal<String>, editing: Signal<bool>) -> impl IntoElement {
        use super::{controls::field::Validation, create::name_error};

        let draft = signal(name.get_untracked());
        let check = Validation::new(move || draft.with(|s| name_error(s)));
        let apply = move || {
            if Validation::check(&[check]) && self.available() && self.review.get_untracked() {
                name.set(draft.get_untracked());
                editing.set(false);
            }
        };
        view()
            .flex_1()
            .gap_2()
            .child(
                scroll()
                    .flex_1()
                    .min_h(px(0.))
                    .child(view().p_2().gap_2().child(check.input(
                        "copy-name",
                        if self.download {
                            tr("Save locally as", "本机文件名")
                        } else {
                            tr("Save remotely as", "远端文件名")
                        },
                        false,
                        true,
                        draft.get_untracked(),
                        move |s| draft.set(s.to_owned()),
                        apply,
                    ))),
            )
            .child(
                view()
                    .flex_row()
                    .items_center()
                    .justify_end()
                    .gap_2()
                    .child(controls::secondary(
                        "cancel-copy-name",
                        tr("Cancel", "取消"),
                        move || editing.set(false),
                    ))
                    .child(controls::action(
                        "apply-copy-name",
                        || tr("Review", "复核"),
                        || controls::ActionStyle::Primary,
                        move || !check.valid() || !self.available(),
                        apply,
                    )),
            )
    }

    fn details(self, name: String, editing: Signal<bool>) -> Option<impl IntoElement> {
        let plan = self.plan(name)?;
        let host = format!("{} · {}", self.pane.files()?.0, self.pane.account.get());
        let (from, to) = if self.download {
            (format!("{host} · {}", plan.remote), plan.local.clone())
        } else {
            (plan.local.clone(), format!("{host} · {}", plan.remote))
        };
        let cancel = move || self.review.set(false);
        Some(
            view()
                .flex_1()
                .min_h(px(0.))
                .gap_2()
                .child(
                    scroll().flex_1().min_h(px(0.)).child(
                        view()
                            .selectable(true)
                            .p_2()
                            .gap_3()
                            .child(property(tr("From", "来源"), from))
                            .child(property(tr("To", "目标"), to))
                            .child(
                                text(tr(
                                    "No overwrites. The destination is read back for SHA-256 verification.",
                                    "不会覆盖已有文件。写入后回读目标文件，核对 SHA-256。",
                                ))
                                .text_xs()
                                .text_color(|| theme().muted_foreground),
                            ),
                    ),
                )
                .child(
                    view()
                        .flex_row()
                        .items_center()
                        .justify_end()
                        .gap_2()
                        .child(controls::icon_action(
                            tr("Save as…", "另存为…"),
                            Icon::Edit.view(),
                            move || !self.available(),
                            move || editing.set(true),
                        ))
                        .child(view().flex_1())
                        .child(controls::secondary(
                            "cancel-copy",
                            tr("Cancel", "取消"),
                            cancel,
                        ))
                        .child(controls::action(
                            "start-copy",
                            move || {
                                if self.pane.transfer.active() {
                                    tr("Queue", "加入队列")
                                } else if self.download {
                                    tr("Download", "下载")
                                } else {
                                    tr("Upload", "上传")
                                }
                            },
                            || controls::ActionStyle::Primary,
                            move || !self.available(),
                            move || {
                                if self.available()
                                    && self.review.get_untracked()
                                    && self.plan(plan.name.clone()).as_ref() == Some(&plan)
                                {
                                    self.pane.transfer.enqueue(self.pane, vec![plan.clone()]);
                                }
                                cancel();
                            },
                        )),
                ),
        )
    }
}

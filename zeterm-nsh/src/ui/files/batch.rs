//! Build a bounded, ordered set of plans from one listing. Only a matching
//! second snapshot can cross the queue boundary.
use super::{controls, properties::property, review::Route, tr};
use crate::local::transfer::Plan;
use nsh_base::theme;
use nsh_core::prelude::*;

impl Route {
    pub(super) fn batch_ready(self) -> bool {
        self.pane.ready()
            && self.source.available()
            && self.target.available()
            && self.source.picking.get()
            && self.source.picked.len() > 0
            && self.source.picked.len() <= self.pane.transfer.remaining()
    }

    fn plans(self) -> Option<Vec<Plan>> {
        if !self.batch_ready() {
            return None;
        }
        self.source.current.with_untracked(|d| {
            let entries = &d.as_ref()?.entries;
            self.source
                .picked
                .keys()
                .into_iter()
                .map(|i| {
                    let file = entries.get(i)?;
                    self.plan_for(file.clone(), file.name.clone())
                })
                .collect()
        })
    }

    pub(super) fn batch_review(self) -> Option<impl IntoElement> {
        let plans = self.plans()?;
        let mut summary = view()
            .selectable(true)
            .p_2()
            .gap_2()
            .child(property(
                tr("SSH connection", "SSH 连接"),
                format!("{} · {}", self.pane.files()?.0, self.pane.account.get()),
            ))
            .child(
                text(tr(
                    "Keep existing files. Verify each new file with SHA-256.",
                    "保留已有文件，逐项校验新文件的 SHA-256。",
                ))
                .text_xs()
                .text_color(|| theme().muted_foreground),
            );
        for (i, plan) in plans.iter().enumerate() {
            let (from, to) = if self.download {
                (&plan.remote, &plan.local)
            } else {
                (&plan.local, &plan.remote)
            };
            summary = summary
                .child(
                    text(format!("{}. {}", i + 1, plan.name))
                        .text_sm()
                        .font_weight(FontWeight::MEDIUM),
                )
                .child(property(tr("From", "来源"), from.clone()))
                .child(property(tr("To", "目标"), to.clone()));
        }
        let back = move || self.source.reviewing.set(false);
        Some(
            view()
                .flex_1()
                .min_h(px(0.))
                .gap_1()
                .child(scroll().flex_1().min_h(px(0.)).child(summary))
                .child(
                    view()
                        .flex_row()
                        .items_center()
                        .justify_end()
                        .gap_1()
                        .child(
                            text(format!("{} {}", plans.len(), tr("selected", "项已选")))
                                .text_xs()
                                .truncate()
                                .flex_1()
                                .text_color(|| theme().muted_foreground),
                        )
                        .child(controls::secondary(
                            if self.download {
                                "batch-back-down"
                            } else {
                                "batch-back-up"
                            },
                            tr("Back", "返回"),
                            back,
                        ))
                        .child(controls::action(
                            if self.download {
                                "batch-download"
                            } else {
                                "batch-upload"
                            },
                            move || {
                                if self.download {
                                    tr("Download", "下载")
                                } else {
                                    tr("Upload", "上传")
                                }
                            },
                            || controls::ActionStyle::Primary,
                            move || !self.batch_ready(),
                            move || {
                                if self.source.reviewing.get_untracked()
                                    && self.plans().as_ref() == Some(&plans)
                                    && self.pane.transfer.enqueue(self.pane, plans.clone())
                                {
                                    self.source.finish_selection();
                                } else {
                                    back();
                                }
                            },
                        )),
                ),
        )
    }
}

//! User-authored tab labels are separate from the host and terminal title.
use super::{Pane, Sessions, controls, tr};
use controls::{Material, field::Validation};
use nsh_base::{dialog, theme};
use nsh_core::{ModalAnimation, prelude::*};

impl Pane {
    pub(in crate::ui) fn pin_label(self) -> &'static str {
        if self.pinned.get() {
            tr("Unpin tab", "取消固定标签")
        } else {
            tr("Pin tab", "固定标签")
        }
    }
    pub(super) fn decorated(self) -> bool {
        self.pinned.get() || self.alias.with(|s| !s.is_empty())
    }
}

impl Sessions {
    pub(in crate::ui) fn toggle_pin(self, pane: Pane) {
        if self.modal() {
            return;
        }
        batch(|| {
            self.panes.update(|panes| {
                let Some(index) = panes.iter().position(|p| *p == pane) else {
                    return;
                };
                panes.remove(index);
                let boundary = panes.partition_point(|p| p.pinned.get_untracked());
                pane.pinned.update(|p| *p = !*p);
                panes.insert(boundary, pane);
            });
        });
        self.save();
    }

    pub(in crate::ui) fn rename(self) {
        if !self.modal() {
            self.finding.set(false);
            self.renaming.set(true);
        }
    }

    pub(in crate::ui) fn editor(self) -> impl IntoElement {
        when(
            move || self.renaming.get(),
            move || {
                let pane = self.active.get_untracked();
                let draft = signal(pane.alias.get_untracked());
                let check = Validation::new(move || {
                    draft.with(|s| {
                        (!super::Saved::valid_name(s.trim())).then(|| {
                            tr(
                                "Use up to 48 characters without control codes.",
                                "最多 48 个字符，不能包含控制符。",
                            )
                        })
                    })
                });
                let dismiss = move || {
                    self.renaming.set(false);
                    self.active.get_untracked().focus();
                };
                on_key_with(
                    "escape",
                    KeyOptions {
                        when: nsh_core::keymap::When::Always,
                        ..Default::default()
                    },
                    move |_| dismiss(),
                );
                let apply = move || {
                    if !Validation::check(&[check]) {
                        return;
                    }
                    if self.active.get_untracked() == pane {
                        pane.alias
                            .set(draft.with_untracked(|s| s.trim().to_owned()));
                        self.save();
                    }
                    dismiss();
                };
                let label = tr("Rename tab", "重命名标签");
                dialog()
                    .label(label)
                    .on_cancel(dismiss)
                    .animation(|| {
                        if reduce_motion() {
                            ModalAnimation::None
                        } else {
                            ModalAnimation::Fade
                        }
                    })
                    .child(
                        view()
                            .flex_1()
                            .items_center()
                            .justify_center()
                            .bg(controls::scrim)
                            .child(
                                view()
                                    .w(|| {
                                        px((372. * nsh_core::element::font_scale())
                                            .min(window().width.0 - 32.))
                                    })
                                    .frame(controls::Frame::Dialog)
                                    .lit("popover", "panel-base")
                                    .shadow_md()
                                    .gap_3()
                                    .child(text(label).text_base().font_weight(FontWeight::MEDIUM))
                                    .child(check.input(
                                        "tab-name",
                                        tr("Tab name", "标签名称"),
                                        false,
                                        true,
                                        draft.get_untracked(),
                                        move |v| draft.set(v.to_owned()),
                                        apply,
                                    ))
                                    .child(
                                        text(if pane.remote() {
                                            tr(
                                                "Session only. Leave blank to reset.",
                                                "仅本次会话有效，留空恢复默认名称。",
                                            )
                                        } else {
                                            tr(
                                                "Saved locally. Leave blank to reset.",
                                                "保存在本机，留空恢复默认名称。",
                                            )
                                        })
                                        .text_xs()
                                        .text_color(|| theme().muted_foreground),
                                    )
                                    .child(
                                        view()
                                            .flex_row()
                                            .justify_end()
                                            .gap_2()
                                            .child(controls::secondary(
                                                "cancel-tab-name",
                                                tr("Cancel", "取消"),
                                                dismiss,
                                            ))
                                            .child(controls::action(
                                                "apply-tab-name",
                                                || tr("Save", "保存"),
                                                || controls::ActionStyle::Primary,
                                                move || !check.valid(),
                                                apply,
                                            )),
                                    ),
                            ),
                    )
            },
        )
    }
}

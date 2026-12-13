//! Native session strip, keyboard navigation and dormant-pane controls.
use super::{Desk, Pane, Sessions, Slot, launch};
use crate::ui::{
    controls::{self, tabs, tr},
    icon::Icon,
};
use nsh_base::theme;
use nsh_core::prelude::*;

impl Pane {
    pub(in crate::ui) fn busy_label(self) -> Option<&'static str> {
        self.slot.with(|slot| match slot {
            Slot::AwaitingSize | Slot::Mounting(..) => Some(tr("Opening…", "正在打开…")),
            Slot::Closing { .. } if self.remote() => Some(tr("Disconnecting…", "正在断开…")),
            Slot::Closing { .. } => Some(tr("Closing…", "正在关闭…")),
            _ => None,
        })
    }

    pub(in crate::ui) fn title(self) -> String {
        let alias = self.alias.get();
        self.ssh_label.with(|label| match label {
            Some(label) if !alias.is_empty() => format!("{alias} · SSH {label}"),
            None if !alias.is_empty() => alias,
            Some(label) => format!("SSH {} · {label}", self.id),
            None => format!("{} {}", tr("Local", "本地"), self.id),
        })
    }
}

impl Sessions {
    pub fn activity(
        self,
        files: impl Fn() + Copy + 'static,
        dismiss: impl Fn() + Copy + 'static,
    ) -> impl IntoElement {
        view()
            .p_1()
            .gap_1()
            .child(
                text(move || {
                    let (ready, total, remote) = self.panes.with(|panes| {
                        (
                            panes.iter().filter(|pane| pane.ready()).count(),
                            panes.len(),
                            panes.iter().any(|pane| pane.remote()),
                        )
                    });
                    format!(
                        "{}   ·   {ready} / {total} {}",
                        if remote {
                            tr("Sessions", "会话")
                        } else {
                            tr("This computer", "本机")
                        },
                        tr("connected", "已连接")
                    )
                })
                .px_2()
                .py_1()
                .text_xs()
                .text_color(|| theme().muted_foreground),
            )
            .child(each(
                self.panes,
                |p| p.id,
                move |item, _| {
                    let pane = item.get_untracked();
                    view()
                        .child(controls::detail_row(
                            Some(format!("activity-{}", pane.id)),
                            Icon::prompt(move || pane.ready()),
                            move || pane.title(),
                            move || {
                                if pane.waiting() {
                                    return tr("Not started", "尚未启动").to_owned();
                                }
                                let size = pane.size.get().unwrap_or_default();
                                format!("{}   ·   {} × {}", pane.status.get(), size.cols, size.rows)
                            },
                            move || self.active.get() == pane,
                            move || {
                                self.select(pane);
                                dismiss();
                            },
                        ))
                        .child(pane.transfer.activity(pane, move || {
                            if pane.ready() && !self.modal() {
                                self.activate(pane);
                                files();
                            }
                        }))
                },
            ))
    }

    pub fn prompt(self, pane: Pane, desk: Desk) -> impl IntoElement {
        when(
            move || pane.waiting(),
            move || {
                view()
                    .absolute()
                    .top_0()
                    .bottom_0()
                    .left_0()
                    .right_0()
                    .items_center()
                    .justify_center()
                    .gap_1()
                    .child(
                        text(move || pane.title())
                            .text_sm()
                            .text_color(move || theme().muted_foreground),
                    )
                    .child(
                        controls::actions::surface(tr("Open shell", "打开终端"))
                            .element_ref(&pane.open_button)
                            .test_id(&format!("open-pane-{}", pane.id))
                            .accessibility_label(move || {
                                Some(SharedString::from(format!(
                                    "{} · {}",
                                    tr("Open shell", "打开终端"),
                                    pane.title()
                                )))
                            })
                            .on_press(move || {
                                if self.modal() || desk.panel_open() {
                                    return;
                                }
                                self.select(pane);
                                launch(pane, desk, self);
                            }),
                    )
            },
        )
    }

    fn tab_item(self, pane: Pane, desk: Desk, viewport: tabs::Viewport) -> impl IntoElement {
        let selected = move || self.active.get() == pane;
        let frame = pane.tab_frame;
        effect(move || {
            if selected() {
                viewport.reveal(frame.get());
            }
        });
        let hover = signal(false);
        let show_close = move || hover.get() && !pane.pinned.get() && !pane.action_disabled();
        let tab = self.draggable_tab(
            pane,
            tabs::item(
                selected,
                dynamic(move || {
                    if show_close() {
                        view().size(px(20.)).into_element()
                    } else if pane.pinned.get() {
                        Icon::Pin.view().size(px(20.)).into_element()
                    } else {
                        Icon::prompt(move || pane.ready()).into_element()
                    }
                }),
                move || pane.title(),
            )
            .test_id(&format!("tab-{}", pane.id))
            .accessibility_label(move || {
                Some(SharedString::from(format!(
                    "{} · {}",
                    pane.title(),
                    if pane.pinned.get() {
                        format!("{} · {}", tr("Pinned", "已固定"), pane.status.get())
                    } else {
                        pane.status.get()
                    }
                )))
            })
            .on_press(move || self.select(pane)),
        );
        tab.justify_center()
            .on_mouse_enter(move |_: &nsh_core::MouseEvent| hover.set(true))
            .on_mouse_leave(move |_: &nsh_core::MouseEvent| hover.set(false))
            .on_mouse_up(move |e: &nsh_core::MouseEvent| {
                if e.button == Some(nsh_core::MouseButton::Middle) && !pane.pinned.get_untracked() {
                    self.close_tab(desk, pane);
                }
            })
            .child(when(show_close, move || {
                use controls::Control;
                nsh_base::button()
                    .absolute()
                    .left(px(10.))
                    .size(px(24.))
                    .rounded_full()
                    .items_center()
                    .justify_center()
                    .feedback()
                    .focusable(false)
                    .test_id(&format!("close-tab-{}", pane.id))
                    .accessibility_label(tr("Close tab", "关闭标签"))
                    .on_press(move || self.close_tab(desk, pane))
                    .child(Icon::Cancel.view().text_color(|| theme().foreground))
            }))
            .on_context_menu(move |event: &nsh_core::ContextMenuEvent| {
                self.tab_menu(pane, desk, event)
            })
    }

    pub fn bar(self, desk: Desk, blocked: impl Fn() -> bool + Copy + 'static) -> impl IntoElement {
        for key in [
            "mod+shift+w",
            "mod+shift+enter",
            "mod+shift+t",
            "mod+shift+d",
            "mod+shift+e",
            "ctrl+tab",
            "ctrl+shift+tab",
            "mod+shift+k",
            "mod+shift+j",
        ] {
            on_key_with(
                key,
                KeyOptions {
                    when: nsh_core::keymap::When::Always,
                    ..Default::default()
                },
                move |_| {
                    if blocked() || self.modal() {
                        return;
                    }
                    if key == "mod+shift+w" {
                        self.close_tab(desk, self.active.get_untracked());
                    } else if key == "mod+shift+enter" {
                        if !desk.initial.get_untracked() {
                            desk.focus_mode.update(|v| *v = !*v);
                            self.active.get_untracked().focus();
                        }
                    } else if key == "mod+shift+d" || key == "mod+shift+e" {
                        if !desk.initial.get_untracked() {
                            self.add(
                                desk,
                                Some(if key == "mod+shift+d" {
                                    nsh_core::geometry::Axis::Horizontal
                                } else {
                                    nsh_core::geometry::Axis::Vertical
                                }),
                            );
                        }
                    } else if key == "mod+shift+t" {
                        self.add(desk, None);
                    } else if self.panes.with_untracked(|v| v.len() > 1) {
                        self.select(self.neighbor(matches!(key, "ctrl+shift+tab" | "mod+shift+k")));
                    }
                },
            );
        }
        when(
            move || {
                !desk.focus_mode.get()
                    && self.panes.with(|v| {
                        v.len() > 1 || v.first().is_some_and(|p| p.remote() || p.decorated())
                    })
            },
            move || {
                let viewport = tabs::Viewport::new();
                viewport.animate_count(move || self.panes.with(Vec::len));
                let navigate = move |back| {
                    controls::icon_action(
                        if back {
                            tr("Previous tab", "上一个标签")
                        } else {
                            tr("Next tab", "下一个标签")
                        },
                        Icon::Chevron
                            .view()
                            .rotate(deg(if back { 180. } else { 0. })),
                        || false,
                        move || self.select(self.neighbor(back)),
                    )
                };
                view()
                    .flex_row()
                    .items_center()
                    .gap_2()
                    .px_3()
                    .py_1()
                    .flex_shrink_0()
                    .bg(move || theme().card)
                    .child(viewport.render(
                        tr("Terminal tabs", "终端标签"),
                        each(
                            self.panes,
                            |item| item.id,
                            move |item, _| self.tab_item(item.get_untracked(), desk, viewport),
                        ),
                        navigate(true),
                        navigate(false),
                    ))
                    .child(when(
                        move || self.active.get().removable(),
                        move || {
                            controls::actions::compact(
                                "remove-tab",
                                tr("Remove tab", "移除标签"),
                                move || self.close_tab(desk, self.active.get_untracked()),
                            )
                        },
                    ))
            },
        )
    }
}

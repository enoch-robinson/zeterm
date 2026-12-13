//! Only host IDs survive a successful connection, and only until the vault locks.
use super::{
    Desk, Icon, Panel,
    spaces::{group, heading, link},
    tr,
};
use crate::ui::{controls, sessions::Sessions, vault::Page};
use nsh_core::prelude::*;

impl Desk {
    pub fn home(self) {
        self.panel.set(Some(Panel::Home));
    }

    pub(super) fn destinations(
        self,
        tabs: Sessions,
        viewport: ElementRef,
        dismiss: impl Fn() + Copy + 'static,
    ) -> impl IntoElement {
        use crate::local::remote::{AddressError, Target};
        let address = signal(String::new());
        let error = signal(None);
        let review = signal(None::<Target>);
        let next = move || match address.with_untracked(|s| Target::quick(s)) {
            Ok(target) => {
                viewport.scroll_to(Default::default(), false);
                review.set(Some(target));
            },
            Err(reason) => error.set(Some(match reason {
                AddressError::User => tr(
                    "Enter user@host without a password.",
                    "请输入 用户名@主机，不要在地址中填写密码。",
                ),
                AddressError::Host => tr(
                    "Check the host name or IP address.",
                    "请检查主机名或 IP 地址。",
                ),
                AddressError::Port => tr(
                    "Use a port from 1 to 65535. For IPv6, use [address]:port.",
                    "端口范围为 1–65535；IPv6 请使用 [地址]:端口。",
                ),
            })),
        };
        let title = tr("Quick connect", "快速连接");
        view()
            .gap_3()
            .child(when(
                move || review.with(Option::is_none),
                move || {
                    view()
                        .gap_6()
                        .child(group().child(controls::field::command_line(
                            title,
                            "user@host:port",
                            address,
                            error,
                            next,
                        )))
                        .child(self.home_sections(tabs, dismiss))
                },
            ))
            .child(each(
                move || review.get().into_iter().collect::<Vec<_>>(),
                |_| (),
                move |item, _| {
                    view()
                        .w_full()
                        .self_center()
                        .max_w(px(840.))
                        .when(!reduce_motion(), |v| {
                            use nsh_core::animation::{
                                Easing, KeyframeTiming, MotionChannel, MotionSpec,
                            };
                            let enter = MotionSpec::new(
                                KeyframeTiming::new(controls::fast()).easing(Easing::EaseOut),
                            )
                            .values(MotionChannel::TranslateX, [12., 0.])
                            .values(MotionChannel::Opacity, [0.72, 1.]);
                            v.bind_motion(&motion().entering(enter))
                        })
                        .gap_6()
                        .child(heading(title))
                        .child(group().child(self.vault.review(
                            item.get_untracked(),
                            viewport,
                            self,
                            tabs,
                            dismiss,
                            move || review.set(None),
                        )))
                },
            ))
    }

    fn home_sections(
        self,
        tabs: Sessions,
        dismiss: impl Fn() + Copy + 'static,
    ) -> impl IntoElement {
        let local = move || {
            dismiss();
            tabs.add(self, None);
        };
        let hero = view()
            .gap_1()
            .child(controls::detail_row(
                Some("home-local".into()),
                Icon::Terminal.view(),
                || tr("Local shell", "本地终端").into(),
                move || {
                    if self.favorite.get() {
                        tr("Favorite · New local shell", "收藏 · 新建本地终端")
                    } else if self.recent.get() {
                        tr("Recent · New local shell", "最近 · 新建本地终端")
                    } else {
                        tr("Open a new terminal", "新建本地会话")
                    }
                    .into()
                },
                || false,
                local,
            ))
            .child(link(
                "home-add",
                Icon::Plus,
                tr("Add host", "添加主机"),
                tr("Save an SSH connection", "保存 SSH 连接信息"),
                move || self.open_library(Page::Editor),
            ))
            .child(when(
                move || tabs.can_reopen(),
                move || {
                    link(
                        "home-reopen",
                        Icon::Recent,
                        tr("Reopen closed tab", "重新打开已关闭标签"),
                        tr(
                            "Restore the tab without starting its shell",
                            "恢复标签，等待手动启动",
                        ),
                        move || {
                            dismiss();
                            tabs.reopen(self);
                        },
                    )
                },
            ));
        let left = view()
            .gap_3()
            .style_when(
                || window().width.0 >= 800. * nsh_core::element::font_scale(),
                |s| s.flex_1(),
            )
            .min_w(px(0.))
            .child(
                view()
                    .min_h(|| px(nsh_base::theme().number("control-compact").unwrap_or(32.)))
                    .justify_center()
                    .child(heading(tr("Quick start", "快速开始"))),
            )
            .child(hero)
            .child(heading(tr("Favorites and recent", "收藏与最近使用")))
            .child(self.vault.shortcuts(move |page| self.open_library(page)));
        let right = view()
            .gap_3()
            .style_when(
                || window().width.0 >= 800. * nsh_core::element::font_scale(),
                |s| s.flex_1(),
            )
            .min_w(px(0.))
            .child(when(
                move || self.initial.get(),
                || {
                    view()
                        .items_center()
                        .justify_center()
                        .flex_1()
                        .py_4()
                        .gap_3()
                        .child(super::welcome::illustration())
                        .child(heading(tr(
                            "Open sessions will appear here",
                            "打开的会话将在这里显示",
                        )))
                },
            ))
            .child(when(
                move || !self.initial.get(),
                move || {
                    view()
                        .flex_row()
                        .items_center()
                        .child(
                            view()
                                .flex_1()
                                .child(heading(tr("Continue working", "继续工作"))),
                        )
                        .child(controls::actions::resume(
                            move || tabs.active.get().title(),
                            dismiss,
                        ))
                },
            ))
            .child(when(
                move || !self.initial.get(),
                move || {
                    each(
                        tabs.panes,
                        |p| p.id,
                        move |item, _| {
                            let pane = item.get_untracked();
                            controls::detail_row(
                                Some(format!("home-pane-{}", pane.id)),
                                Icon::prompt(move || pane.ready()),
                                move || pane.title(),
                                move || {
                                    if pane.waiting() {
                                        tr("Not started", "尚未启动").into()
                                    } else {
                                        pane.status.get()
                                    }
                                },
                                move || tabs.active.get() == pane,
                                move || {
                                    tabs.activate(pane);
                                    dismiss();
                                },
                            )
                        },
                    )
                },
            ));
        view()
            .gap_4()
            .style_when(
                || window().width.0 >= 800. * nsh_core::element::font_scale(),
                |s| s.flex_row(),
            )
            .child(left)
            .child(right)
    }
}

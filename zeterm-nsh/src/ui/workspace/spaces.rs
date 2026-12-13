//! Management surfaces sit above the live workspace, never in the PTY layout.
use super::{Desk, Frame, Icon, Material, Panel, tr};
use crate::ui::{
    controls::{self, dock},
    sessions::Sessions,
    vault::Page,
};
use nsh_base::{dialog, theme};
use nsh_core::{ModalAnimation, prelude::*};

pub(super) fn heading(title: &'static str) -> impl IntoElement {
    text(title)
        .text_sm()
        .font_weight(FontWeight::MEDIUM)
        .text_color(|| theme().muted_foreground)
        .px_2()
}

pub(super) fn group() -> View {
    view().gap_1().p_2()
}

pub(super) fn link(
    id: &'static str,
    icon: Icon,
    title: &'static str,
    detail: &'static str,
    press: impl Fn() + 'static,
) -> impl IntoElement {
    controls::detail_row(
        Some(id.into()),
        icon.view(),
        move || title.into(),
        move || detail.into(),
        || false,
        press,
    )
}

impl Desk {
    fn rail(self, leave: impl Fn() + Copy + 'static) -> impl IntoElement {
        let key = move |id, label, icon, target: Panel| {
            dock::key(
                id,
                label,
                icon,
                move || self.panel.get() == Some(target),
                move || {
                    let current = self.panel.get_untracked();
                    if current != Some(target) {
                        if current == Some(Panel::Library) {
                            self.vault.dismiss();
                        }
                        if target == Panel::Library {
                            self.vault.show_page(Page::Hosts);
                        }
                        self.panel.set(Some(target));
                    }
                },
            )
        };
        dock::rail(
            view()
                .gap_1()
                .child(key(
                    "rail-home",
                    Panel::Home.label(),
                    Icon::Home,
                    Panel::Home,
                ))
                .child(dock::key(
                    "home-workspace",
                    tr("Workspace", "工作台"),
                    Icon::Terminal,
                    || false,
                    leave,
                ))
                .child(key(
                    "home-assets",
                    Panel::Library.label(),
                    Icon::Hosts,
                    Panel::Library,
                ))
                .child(key(
                    "home-files",
                    Panel::FileHub.label(),
                    Icon::Sftp,
                    Panel::FileHub,
                )),
            key(
                "home-settings",
                Panel::Settings.label(),
                Icon::Settings,
                Panel::Settings,
            ),
        )
    }

    pub(super) fn space(
        self,
        tabs: Sessions,
        dismiss: impl Fn() + Copy + 'static,
    ) -> impl IntoElement {
        let label = move || self.panel.get().unwrap_or(Panel::Home).label();
        on_key_with(
            "escape",
            KeyOptions {
                when: nsh_core::keymap::When::Always,
                ..Default::default()
            },
            move |_| dismiss(),
        );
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
                    .justify_center()
                    .items_center()
                    .bg(|| theme().background)
                    .px_4()
                    .pb_4()
                    .child(
                        view()
                            .flex_row()
                            .items_center()
                            .justify_center()
                            .gap_2()
                            .window_drag(true)
                            .h(move || px(self.toolbar_height.get().0.max(44.)))
                            .flex_shrink_0()
                            .text_color(|| theme().muted_foreground)
                            .child(Icon::Brand.view().size(px(16.)))
                            .child(text("Zeterm").text_sm().font_weight(FontWeight::MEDIUM)),
                    )
                    .child(
                        view()
                            .w_full()
                            .max_w(px(1240.))
                            .flex_1()
                            .min_h(px(0.))
                            .flex_row()
                            .gap_3()
                            .child(view().w(px(64.)).flex_shrink_0().child(self.rail(dismiss)))
                            .child(
                                view()
                                    .flex_1()
                                    .min_w(px(0.))
                                    .frame(Frame::Overlay)
                                    .lit("space-light", "space-base")
                                    .shadow_sm()
                                    .child(when(
                                        move || self.panel.get() != Some(Panel::Home),
                                        move || {
                                            view()
                                                .flex_row()
                                                .items_center()
                                                .gap_3()
                                                .px_4()
                                                .py_3()
                                                .child(
                                                    text(label)
                                                        .flex_1()
                                                        .text_xl()
                                                        .when(
                                                            nsh_core::prelude::locale().language()
                                                                == "en",
                                                            |t| t.letter_spacing(px(-0.3)),
                                                        )
                                                        .font_weight(FontWeight::MEDIUM)
                                                        .text_color(|| theme().foreground),
                                                )
                                                .child(controls::actions::resume(
                                                    move || {
                                                        if self.initial.get() {
                                                            tr("Workspace", "工作台").into()
                                                        } else {
                                                            tabs.active.get().title()
                                                        }
                                                    },
                                                    dismiss,
                                                ))
                                        },
                                    ))
                                    .child(
                                        view()
                                            .flex_1()
                                            .min_h(px(0.))
                                            .child(self.space_page(tabs, dismiss)),
                                    ),
                            ),
                    ),
            )
    }

    // Page ownership ends on navigation. The outer modal and rail
    // stay mounted, but fields, scroll positions and drafts never leak.
    fn space_page(self, tabs: Sessions, dismiss: impl Fn() + Copy + 'static) -> impl IntoElement {
        let first = stored(true);
        each(
            move || {
                self.panel
                    .get()
                    .filter(|page| page.is_space())
                    .into_iter()
                    .collect::<Vec<_>>()
            },
            |page| *page,
            move |item, _| {
                let page = item.get_untracked();
                let viewport = element_ref();
                let body = match page {
                    Panel::Home => self.destinations(tabs, viewport, dismiss).into_element(),
                    Panel::Library => self.library(tabs, viewport, dismiss).into_element(),
                    Panel::Settings => {
                        crate::ui::settings::preferences(self, self.preference).into_element()
                    },
                    Panel::FileHub => self.file_hub(tabs).into_element(),
                    _ => unreachable!(),
                };
                scroll().element_ref(&viewport).flex_1().child(
                    view()
                        .p_4()
                        .gap_3()
                        .text_color(|| theme().foreground)
                        .when(!first.replace(false) && !reduce_motion(), |v| {
                            use nsh_core::animation::{
                                Easing, KeyframeTiming, MotionChannel, MotionSpec,
                            };
                            let fade = MotionSpec::new(
                                KeyframeTiming::new(controls::instant()).easing(Easing::EaseOut),
                            )
                            .values(MotionChannel::Opacity, [0.72, 1.]);
                            v.bind_motion(&motion().entering(fade))
                        })
                        .child(body),
                )
            },
        )
    }

    pub(in crate::ui) fn in_library(self) -> bool {
        self.panel.get_untracked() == Some(Panel::Library)
    }

    pub(super) fn library(
        self,
        tabs: Sessions,
        viewport: ElementRef,
        dismiss: impl Fn() + Copy + 'static,
    ) -> impl IntoElement {
        let compact = || wide() && navigation_width().0 < 244. * nsh_core::element::font_scale();
        let target =
            move |id: &'static str, icon: Icon, title: &'static str, detail: &'static str, page| {
                controls::detail_row(
                    Some(id.into()),
                    icon.view(),
                    move || title.into(),
                    move || {
                        if compact() {
                            String::new()
                        } else {
                            detail.into()
                        }
                    },
                    move || self.vault.section() == page,
                    move || self.vault.choose_section(page),
                )
            };
        let navigation = view()
            .style_when(wide, |s| s.w(navigation_width))
            .gap_3()
            .child(heading(tr("Connections", "连接")))
            .child(
                view()
                    .gap_1()
                    .child(target(
                        "library-hosts",
                        Icon::Hosts,
                        tr("Hosts", "主机"),
                        tr("Search and connect", "搜索、编辑或通过 SSH 连接"),
                        Page::Hosts,
                    ))
                    .child(target(
                        "library-add",
                        Icon::Plus,
                        tr("Add host", "添加主机"),
                        tr("Address, port and tags", "地址、端口与标签"),
                        Page::Editor,
                    ))
                    .child(target(
                        "library-groups",
                        Icon::Group,
                        tr("Groups", "主机组"),
                        tr("Organize hosts", "组织主机并继承设置"),
                        Page::Groups,
                    ))
                    .child(target(
                        "library-identities",
                        Icon::Identity,
                        tr("Identities", "身份"),
                        tr("SSH authentication", "用户名与认证方式"),
                        Page::Identities,
                    )),
            )
            .child(heading(tr("Security", "安全")))
            .child(controls::detail_row(
                Some("library-vault".into()),
                self.vault.status_icon(),
                || Panel::Vault.label().into(),
                move || self.vault.summary(compact()),
                move || self.vault.section() == Page::Overview,
                move || self.vault.choose_section(Page::Overview),
            ));
        view()
            .gap_4()
            .style_when(wide, |s| s.flex_row())
            .child(navigation)
            .child(
                view()
                    .min_w(px(0.))
                    .gap_3()
                    .style_when(wide, |s| s.flex_1())
                    .child(
                        text(move || self.vault.section_title())
                            .text_sm()
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(|| theme().muted_foreground)
                            .px_2(),
                    )
                    .child(group().child(self.vault.content(viewport, self, tabs, dismiss))),
            )
    }

    pub(super) fn file_hub(self, tabs: Sessions) -> impl IntoElement {
        let available = move || {
            tabs.panes
                .with(|items| items.iter().any(|p| p.remote() && p.ready()))
        };
        let sessions = view()
            .gap_3()
            .min_w(px(0.))
            .style_when(wide, |s| s.w(navigation_width))
            .child(heading(tr("SFTP sessions", "SFTP 会话")))
            .child(
                group()
                    .child(when(
                        move || !available(),
                        || {
                            text(tr(
                                "Connect to a host to browse remote files.",
                                "连接主机后即可浏览远端文件。",
                            ))
                            .p_3()
                            .text_sm()
                            .text_color(|| theme().muted_foreground)
                        },
                    ))
                    .child(each(
                        move || {
                            tabs.panes.with(|items| {
                                items
                                    .iter()
                                    .filter(|p| {
                                        p.remote()
                                            && (p.ready()
                                                || p.transfer.present()
                                                || (!p.connected()
                                                    && self.vault.reconnect_page(p.id).is_some()))
                                    })
                                    .copied()
                                    .collect::<Vec<_>>()
                            })
                        },
                        |p| p.id,
                        move |item, _| {
                            let pane = item.get_untracked();
                            let open = move || {
                                if pane.ready() && !tabs.modal() {
                                    tabs.activate(pane);
                                    self.panel.set(Some(Panel::Files));
                                }
                            };
                            view()
                                .child(when(
                                    move || pane.ready(),
                                    move || {
                                        controls::detail_row(
                                            Some(format!("files-session-{}", pane.id)),
                                            Icon::Sftp.view(),
                                            move || pane.title(),
                                            || tr("Browse files", "浏览文件").into(),
                                            move || tabs.active.get() == pane,
                                            open,
                                        )
                                    },
                                ))
                                .child(when(
                                    move || {
                                        !pane.connected()
                                            && self.vault.reconnect_page(pane.id).is_some()
                                    },
                                    move || {
                                        controls::detail_row(
                                            Some(format!("files-reconnect-{}", pane.id)),
                                            Icon::Hosts.view(),
                                            move || pane.title(),
                                            || {
                                                tr(
                                                    "Disconnected · Review and reconnect",
                                                    "已断开 · 核对并重连",
                                                )
                                                .into()
                                            },
                                            || false,
                                            move || {
                                                if !pane.connected()
                                                    && let Some(page) =
                                                        self.vault.reconnect_page(pane.id)
                                                {
                                                    self.open_library(page);
                                                }
                                            },
                                        )
                                    },
                                ))
                                .child(pane.transfer.activity(pane, open))
                        },
                    ))
                    .child(link(
                        "files-connect",
                        Icon::Hosts,
                        tr("Choose a host", "选择主机"),
                        tr("Open an SSH connection", "建立 SSH 连接"),
                        move || self.open_library(Page::Hosts),
                    )),
            );
        view()
            .gap_4()
            .style_when(wide, |s| s.flex_row())
            .child(sessions)
            .child(
                view()
                    .gap_3()
                    .min_w(px(0.))
                    .style_when(wide, |s| s.flex_1())
                    .child(heading(tr("This computer", "本机")))
                    .child(group().child(crate::ui::files::local_browser())),
            )
    }
}

// Reserve space for the task before expanding the secondary navigation.
fn navigation_width() -> nsh_core::geometry::Points {
    px((window().width.0 - 640.).clamp(176., 288.))
}

fn wide() -> bool {
    window().width.0 >= 800. * nsh_core::element::font_scale()
}

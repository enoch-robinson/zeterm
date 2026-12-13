mod home;
mod spaces;
mod welcome;

use nsh_base::{button, dialog, radio, radio_group, theme};
use nsh_core::{ModalAnimation, prelude::*, storage::Storage};
use portable_pty::PtySize;

use super::{
    controls::{Control, Frame, Material, tr},
    icon::Icon,
    zoom::Zoom,
};

const PIN: &str = "pinAssets";
fn sidebar_width() -> f32 {
    (window().width.0 * 0.2)
        .clamp(208.0, 288.0)
        .max(200.0 * nsh_core::element::font_scale())
}

const FAVORITE: &str = "favoriteLocalShell";
const RECENT: &str = "recentLocalShell";

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Panel {
    Home,
    Library,
    FileHub,
    Assets,
    Vault,
    Activity,
    Settings,
    Files,
}

impl Panel {
    fn is_space(self) -> bool {
        matches!(
            self,
            Self::Home | Self::Library | Self::Settings | Self::FileHub
        )
    }

    fn label(self) -> &'static str {
        match self {
            Self::Library => tr("Assets", "资产"),
            Self::FileHub => tr("Files", "文件"),
            Self::Home => tr("Home", "首页"),
            Self::Files => tr("SFTP files", "SFTP 文件"),
            Self::Vault => tr("Local vault", "本地保险库"),
            Self::Assets => tr("Assets", "资产"),
            Self::Settings => tr("Settings", "设置"),
            Self::Activity => tr("Session activity", "会话活动"),
        }
    }
}

#[derive(Clone, Copy)]
pub struct Desk {
    pub tour: Signal<bool>,
    pub tour_unsaved: Signal<bool>,
    pub pinned: Signal<bool>,
    pub docked: Memo<bool>,
    pub pin_unsaved: Signal<bool>,
    preference: super::appearance::Preference,
    panel: Signal<Option<Panel>>,
    vault: super::vault::Vault,
    favorite: Signal<bool>,
    recent: Signal<bool>,
    unsaved: Signal<bool>,
    pub toolbar_height: Signal<Points>,
    pub initial: Signal<bool>,
    pub ready: Signal<bool>,
    pub status: Signal<String>,
    pub size: Signal<PtySize>,
    pub focus_mode: Signal<bool>,
    pub zoom: Zoom,
}

impl Desk {
    pub fn new(zoom: Zoom, preference: super::appearance::Preference) -> Self {
        let pinned = signal(Storage::get_item(PIN).as_deref() == Some("1"));
        let focus_mode = signal(false);
        let docked = computed(move || {
            !focus_mode.get()
                && pinned.get()
                && window().width.0 - sidebar_width() - 24.0
                    >= super::terminal::minimum_width(zoom.points())
        });
        Self {
            panel: signal(None),
            tour: signal(super::onboarding::first_launch()),
            tour_unsaved: signal(false),
            vault: super::vault::Vault::new(),
            focus_mode,
            pinned,
            docked,
            preference,
            pin_unsaved: signal(false),
            favorite: signal(Storage::get_item(FAVORITE).as_deref() == Some("1")),
            recent: signal(Storage::get_item(RECENT).as_deref() == Some("1")),
            unsaved: signal(false),
            toolbar_height: signal(px(52.0)),
            initial: signal(true),
            ready: signal(false),
            status: signal(tr("Ready", "就绪").to_owned()),
            size: signal(PtySize::default()),
            zoom,
        }
    }

    pub fn toggle_pin(self) {
        let pinned = !self.pinned.get_untracked();
        self.pinned.set(pinned);
        self.pin_unsaved
            .set(Storage::set_item(PIN, if pinned { "1" } else { "0" }).is_err());
    }

    fn assets(self) {
        if self.docked.get_untracked() {
            self.toggle_pin();
        } else {
            self.panel.set(Some(Panel::Assets));
        }
    }

    pub fn show_directory(self, page: super::vault::Page) {
        self.vault.show_page(page);
        self.open_vault();
    }

    pub fn open_library(self, page: super::vault::Page) {
        self.vault.show_page(page);
        self.panel.set(Some(Panel::Library));
    }

    pub fn open_files(self) {
        self.panel.set(Some(Panel::FileHub));
    }

    pub fn open_vault(self) {
        self.panel.set(Some(Panel::Vault));
    }

    pub fn settings(self) {
        self.panel.set(Some(Panel::Settings));
    }

    pub fn sidebar(
        self,
        connected: impl Fn() -> bool + Copy + 'static,
        start: impl Fn() + Copy + 'static,
        focus: impl Fn() + Copy + 'static,
    ) -> impl IntoElement {
        when(
            move || self.docked.get() && self.panel.get() != Some(Panel::Assets),
            move || {
                view()
                    .test_id("docked-assets")
                    .w(move || px(sidebar_width()))
                    .flex_shrink_0()
                    .p_2()
                    .child(
                        view()
                            .flex_1()
                            .frame(Frame::Overlay)
                            .lit("space-light", "space-base")
                            .shadow_md()
                            .child(scroll().flex_1().child(self.content(
                                Panel::Assets,
                                connected,
                                start,
                                focus,
                                true,
                            ))),
                    )
            },
        )
    }

    pub fn started(self) {
        if !self.recent.get_untracked() {
            self.recent.set(true);
            if Storage::set_item(RECENT, "1").is_err() {
                self.unsaved.set(true);
            }
        }
    }

    pub fn welcome(
        self,
        start: impl Fn() + Copy + 'static,
        blocked: impl Fn() -> bool + Copy + 'static,
    ) -> impl IntoElement {
        let actions = [
            ("h", Some(Panel::Home)),
            ("l", None),
            ("o", Some(Panel::Vault)),
            ("b", Some(Panel::Assets)),
            ("i", Some(Panel::Activity)),
            (",", Some(Panel::Settings)),
        ];
        let choose = move |panel| {
            if blocked() || self.panel.get_untracked().is_some() {
                return;
            }
            if panel == Some(Panel::Assets) {
                self.assets();
            } else if let Some(panel) = panel {
                self.panel.set(Some(panel));
            } else {
                start();
            }
        };
        for (key, panel) in actions {
            let shortcut = if key == "," {
                "mod+,".to_owned()
            } else {
                format!("mod+shift+{key}")
            };
            on_key_with(
                &shortcut,
                KeyOptions {
                    when: nsh_core::keymap::When::Always,
                    ..Default::default()
                },
                move |_| choose(panel),
            );
        }
        when(
            move || self.initial.get(),
            move || welcome::screen(self, choose),
        )
    }

    pub fn panel_open(self) -> bool {
        self.panel.get().is_some()
    }

    pub fn file_trigger(
        self,
        tabs: super::sessions::Sessions,
        blocked: impl Fn() -> bool + Copy + 'static,
    ) -> impl IntoElement {
        let available = move || {
            let pane = tabs.active.get();
            pane.remote() && pane.ready()
        };
        let open = move || {
            if !blocked() && available() {
                self.panel.set(Some(Panel::Files));
            }
        };
        when(available, move || {
            on_key_with(
                "mod+shift+f",
                KeyOptions {
                    when: nsh_core::keymap::When::Always,
                    ..Default::default()
                },
                move |_| open(),
            );
            button()
                .test_id("open-sftp")
                .accessibility_label(Panel::Files.label())
                .tooltip(super::controls::hint(tr(
                    "SFTP files · Mod+Shift+F",
                    "SFTP 文件 · Mod+Shift+F",
                )))
                .has_popup(true)
                .standard()
                .flex_row()
                .items_center()
                .gap_2()
                .px_2()
                .rounded(|| theme().radius)
                .feedback()
                .on_press(open)
                .child(Icon::Sftp.view())
        })
    }

    pub fn triggers(self) -> impl IntoElement {
        let assets = Panel::Assets;
        let activity = Panel::Activity;
        view()
            .flex_row()
            .flex_1()
            .items_center()
            .gap_2()
            .min_w(px(184.0))
            .child(
                button()
                    .test_id("assets")
                    .has_popup(true)
                    .accessibility_label(move || {
                        Some(SharedString::from(if self.docked.get() {
                            tr("Unpin assets", "取消固定资产栏")
                        } else {
                            assets.label()
                        }))
                    })
                    .expanded(move || Some(self.docked.get() || self.panel.get() == Some(assets)))
                    .on_press(move || self.assets())
                    .flex_row()
                    .items_center()
                    .gap_2()
                    .px_2()
                    .standard()
                    .rounded(move || theme().radius)
                    .text_color(move || theme().foreground)
                    .feedback()
                    .tooltip(super::controls::hint(move || {
                        if self.docked.get() {
                            tr("Unpin assets", "取消固定资产栏")
                        } else {
                            assets.label()
                        }
                    }))
                    .child(Icon::Sidebar.view().size(px(20.0))),
            )
            .child(
                view().flex_1().items_center().child(
                    button()
                        .test_id("pulse")
                        .tooltip(super::controls::hint(activity.label()))
                        .has_popup(true)
                        .expanded(move || Some(self.panel.get() == Some(activity)))
                        .accessibility_label(move || {
                            Some(SharedString::from(format!(
                                "{} · {}",
                                activity.label(),
                                self.status.get()
                            )))
                        })
                        .on_press(move || self.panel.set(Some(activity)))
                        .flex_row()
                        .items_center()
                        .gap_2()
                        .compact()
                        .px_3()
                        .py_1()
                        .max_w(relative(1.0))
                        .rounded_full()
                        .border_1()
                        .border_color(|| theme().color("island-edge").unwrap_or(theme().border))
                        .lit("island-light", "island")
                        .shadow_sm()
                        .feedback()
                        .child(Icon::prompt(move || self.ready.get()))
                        .child(
                            text(move || self.status.get())
                                .tabular_nums()
                                .truncate()
                                .flex_shrink(1.0)
                                .text_xs()
                                .text_color(move || theme().foreground),
                        ),
                ),
            )
    }

    fn content(
        self,
        panel: Panel,
        connected: impl Fn() -> bool + Copy + 'static,
        start: impl Fn() + Copy + 'static,
        dismiss: impl Fn() + Copy + 'static,
        docked: bool,
    ) -> impl IntoElement {
        let assets = panel == Panel::Assets;
        let was_connected = untracked(connected);
        let returning = move || if docked { connected() } else { was_connected };
        let open = move || {
            if !docked || connected() {
                dismiss();
            }
            if !returning() && !connected() {
                start();
            }
        };
        let local = move |id| {
            row(
                id,
                Icon::Terminal.view(),
                move || {
                    if returning() && connected() {
                        tr("Return to terminal", "返回终端")
                    } else if returning() {
                        tr("Session ended", "会话已结束")
                    } else {
                        tr("Open local shell", "打开本地终端")
                    }
                },
                move || returning() && !connected(),
                open,
            )
        };
        let filter = signal(Collection::All);
        let visible = move || match filter.get() {
            Collection::All => true,
            Collection::Favorites => self.favorite.get(),
            Collection::Recent => self.recent.get(),
        };
        view()
            .gap_2()
            .p_1()
            .when(assets, move |v| v.child(collections(filter, docked)))
            .child(
                text(tr("This computer", "本机"))
                    .text_xs()
                    .px_2()
                    .text_color(move || theme().muted_foreground),
            )
            .child(when(visible, move || local("asset-local")))
            .child(when(
                move || !visible(),
                move || {
                    text(move || {
                        if filter.get() == Collection::Favorites {
                            tr("No favorites", "暂无收藏")
                        } else {
                            tr("No recent sessions", "暂无最近会话")
                        }
                    })
                    .px_2()
                    .text_sm()
                    .text_color(move || theme().muted_foreground)
                },
            ))
            .when(assets, move |v| {
                v.child(when(visible, move || {
                    row(
                        "favorite-local",
                        Icon::favorite(self.favorite),
                        move || {
                            if self.favorite.get() {
                                tr("Remove favorite", "取消收藏")
                            } else {
                                tr("Add to favorites", "添加到收藏")
                            }
                        },
                        || false,
                        move || {
                            let next = !self.favorite.get_untracked();
                            self.favorite.set(next);
                            if Storage::set_item(FAVORITE, if next { "1" } else { "0" }).is_err() {
                                self.unsaved.set(true);
                            }
                        },
                    )
                }))
                .child(when(
                    move || self.unsaved.get(),
                    || {
                        text(tr("Changes not saved", "更改未保存"))
                            .text_sm()
                            .text_color(move || theme().destructive)
                    },
                ))
            })
            .when(assets, move |v| {
                v.child(row(
                    "asset-hosts",
                    Icon::Hosts.view(),
                    || tr("Hosts", "主机"),
                    || false,
                    move || self.open_library(super::vault::Page::Hosts),
                ))
                .child(row(
                    "asset-files",
                    Icon::Sftp.view(),
                    || Panel::FileHub.label(),
                    || false,
                    move || self.open_files(),
                ))
                .child(row(
                    "asset-vault",
                    Icon::Vault.view(),
                    || Panel::Vault.label(),
                    || false,
                    move || self.panel.set(Some(Panel::Vault)),
                ))
            })
            .when(!assets, move |v| {
                v.child(
                    text(move || self.status.get())
                        .text_base()
                        .px_2()
                        .text_color(move || theme().foreground),
                )
                .child(
                    text(move || {
                        let size = self.size.get();
                        format!(
                            "{} × {}   ·   {} pt",
                            size.cols,
                            size.rows,
                            self.zoom.points()
                        )
                    })
                    .px_2()
                    .text_sm()
                    .text_color(move || theme().muted_foreground),
                )
            })
    }

    pub fn overlay(
        self,
        tabs: super::sessions::Sessions,
        connected: impl Fn() -> bool + Copy + 'static,
        start: impl Fn() + Copy + 'static,
        focus: impl Fn() + Copy + 'static,
    ) -> impl IntoElement {
        let dismiss = move || {
            if matches!(
                self.panel.get_untracked(),
                Some(Panel::Vault | Panel::Library)
            ) {
                self.vault.dismiss();
            }
            self.panel.set(None);
            if !self.initial.get_untracked() {
                focus();
            }
        };
        each(
            move || self.panel.get().into_iter().collect::<Vec<_>>(),
            // Management pages share a modal owner; utility dialogs do not.
            |panel| (!panel.is_space()).then_some(*panel),
            move |item, _| {
                let panel = item.get_untracked();
                if panel.is_space() {
                    return self.space(tabs, dismiss).into_element();
                }
                let viewport = element_ref();
                let content = if panel == Panel::Activity
                    && tabs
                        .panes
                        .with_untracked(|v| v.len() > 1 || v.iter().any(|p| p.remote()))
                {
                    tabs.activity(move || self.panel.set(Some(Panel::Files)), dismiss)
                        .into_element()
                } else if panel == Panel::Vault {
                    self.vault
                        .content(viewport, self, tabs, dismiss)
                        .into_element()
                } else if panel == Panel::Files {
                    super::files::panel(tabs.active.get_untracked(), move || {
                        self.panel.set(Some(Panel::Activity))
                    })
                    .into_element()
                } else {
                    self.content(panel, connected, start, dismiss, false)
                        .into_element()
                };
                panel_shell(panel, self, dismiss, content, viewport).into_element()
            },
        )
    }
}

fn panel_shell(
    panel: Panel,
    desk: Desk,
    dismiss: impl Fn() + Copy + 'static,
    content: impl IntoElement,
    viewport: ElementRef,
) -> impl IntoElement {
    let assets = panel == Panel::Assets;
    if matches!(panel, Panel::Vault | Panel::Files) {
        // A focused native editor consumes Escape before Dialog's fallback.
        // Bind only for this mounted overlay, never for the terminal beneath.
        on_key_with(
            "escape",
            KeyOptions {
                when: nsh_core::keymap::When::Always,
                ..Default::default()
            },
            move |_| dismiss(),
        );
    }
    dialog()
        .label(panel.label())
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
                .p_3()
                .bg(super::controls::scrim)
                .when(assets, |v| v.items_start())
                .when(!assets, |v| v.items_center())
                .pt(move || {
                    if panel == Panel::Files
                        && window().height.0 < 500. * nsh_core::element::font_scale()
                    {
                        px(12.)
                    } else {
                        px((desk.toolbar_height.get().0 + 8.0).min(window().height.0 * 0.35))
                    }
                })
                .child(
                    view()
                        .flex_shrink(1.0)
                        .frame(Frame::Overlay)
                        .gap_2()
                        .when(assets, |v| v.h_full())
                        .w(move || {
                            px(if assets {
                                sidebar_width().min(window().width.0 - 24.0)
                            } else {
                                (match panel {
                                    Panel::Files => 880.0,
                                    Panel::Vault => 440.0,
                                    _ => 360.0,
                                } * nsh_core::element::font_scale())
                                .min(window().width.0 - 24.0)
                            })
                        })
                        .lit("popover", "panel-base")
                        .shadow_md()
                        .child(
                            view()
                                .flex_row()
                                .items_center()
                                .pl_3()
                                .gap_2()
                                .child(
                                    text(panel.label())
                                        .flex_1()
                                        .text_base()
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(move || theme().foreground),
                                )
                                .when(panel == Panel::Files, move |v| {
                                    v.child(super::controls::actions::compact(
                                        "files-switch",
                                        tr("Switch session", "切换会话"),
                                        move || desk.open_files(),
                                    ))
                                })
                                .child(super::controls::actions::dismiss(
                                    "dismiss-panel",
                                    tr("Close panel", "关闭面板"),
                                    dismiss,
                                )),
                        )
                        .child(
                            scroll()
                                .element_ref(&viewport)
                                .flex_shrink(1.0)
                                .min_h(px(0.0))
                                .child(content),
                        ),
                ),
        )
}

fn row(
    id: &'static str,
    icon: impl IntoElement,
    label: impl Fn() -> &'static str + Copy + 'static,
    disabled: impl Fn() -> bool + 'static,
    action: impl Fn() + 'static,
) -> impl IntoElement {
    button()
        .test_id(id)
        .accessibility_label(move || Some(SharedString::from(label())))
        .disabled(disabled)
        .flex_row()
        .items_center()
        .gap_2()
        .px_2()
        .py_2()
        .list_row()
        .rounded(move || theme().radius)
        .text_color(move || theme().foreground)
        .feedback()
        .on_press(action)
        .child(icon)
        .child(text(label).text_sm().flex_1())
}

#[derive(Clone, Copy, PartialEq)]
enum Collection {
    All,
    Favorites,
    Recent,
}

fn collections(selected: Signal<Collection>, docked: bool) -> impl IntoElement {
    let option = move |kind, icon: Icon, label: &'static str| {
        let active = move || selected.get() == kind;
        radio()
            .checked(active)
            .accessibility_label(label)
            .flex_row()
            .items_center()
            .px_2()
            .py_2()
            .gap_2()
            .list_row()
            .rounded(move || theme().radius)
            .bg(move || {
                if active() {
                    theme().background
                } else if docked {
                    theme().card
                } else {
                    theme().popover
                }
            })
            .text_color(move || {
                if active() {
                    theme().primary
                } else {
                    theme().foreground
                }
            })
            .feedback()
            .on_change(move |_: &bool| selected.set(kind))
            .child(icon.view())
            .child(text(label).text_sm().flex_1())
            .child(when(active, || Icon::Chevron.view()))
    };
    radio_group()
        .axis(nsh_core::geometry::Axis::Vertical)
        .accessibility_label(tr("Collections", "集合"))
        .gap_1()
        .pb_3()
        .child(option(
            Collection::All,
            Icon::Workspace,
            tr("All assets", "全部资产"),
        ))
        .child(option(
            Collection::Favorites,
            Icon::Favorites,
            tr("Favorites", "收藏"),
        ))
        .child(option(
            Collection::Recent,
            Icon::Recent,
            tr("Recent", "最近使用"),
        ))
}

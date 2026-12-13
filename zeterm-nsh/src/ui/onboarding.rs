//! A separate native window. Only an explicit action starts a session.
use super::{
    controls::{self, ActionStyle, secondary, tr},
    workspace::Desk,
};
use nsh_base::theme;
use nsh_core::{
    desktop::{WindowAttributes, WindowKind},
    element::{ImageSrc, desktop::window as native_window},
    geometry::size,
    prelude::*,
    storage::Storage,
};

const SEEN: &str = "welcomeSeenV1";

pub(super) fn first_launch() -> bool {
    Storage::get_item(SEEN).is_none()
        && Storage::get_item("localLayoutV1").is_none()
        && Storage::get_item("recentLocalShell").is_none()
}

#[derive(Clone, Copy, PartialEq)]
enum Step {
    Shell,
    Vault,
    Search,
}

impl Step {
    fn title(self) -> &'static str {
        match self {
            Self::Shell => tr("Welcome to Zeterm", "欢迎使用 Zeterm"),
            Self::Vault => tr("Keep hosts in a local vault", "用本地保险库管理主机"),
            Self::Search => tr("Find actions by name", "用键盘快速找到操作"),
        }
    }

    fn body(self) -> &'static str {
        match self {
            Self::Shell => tr(
                "Open a shell on this computer. Work offline without an account.",
                "从这台电脑的终端开始，无需注册，也无需联网。",
            ),
            Self::Vault => tr(
                "Set a passphrase, then add a host. Its name, address and tags stay encrypted on this computer.",
                "设置口令创建保险库，再添加第一台主机。名称、地址和标签一起加密保存在本机。",
            ),
            Self::Search => tr(
                "Search for “add host” or “settings” in Quick open. Type “welcome” to see this tour again.",
                "在快捷打开中输入“添加主机”或“设置”。搜索“欢迎”可以重新查看本引导。",
            ),
        }
    }

    fn shortcut(self) -> String {
        let key = match self {
            Self::Shell => "L",
            Self::Vault => "O",
            Self::Search => "P",
        };
        if apple_keys() {
            format!("⇧⌘{key}")
        } else {
            format!("Ctrl+Shift+{key}")
        }
    }

    fn art(self) -> &'static str {
        match self {
            Self::Shell => include_str!("onboarding/shell.svg"),
            Self::Vault => include_str!("onboarding/vault.svg"),
            Self::Search => include_str!("onboarding/search.svg"),
        }
    }
}

// Give enlarged type room before requiring vertical scrolling.
fn art_scale() -> f32 {
    (2.0 - nsh_core::element::font_scale()).clamp(0.42, 1.0)
}

fn progress(step: Signal<Step>) -> impl IntoElement {
    let index = move || match step.get() {
        Step::Shell => 0,
        Step::Vault => 1,
        Step::Search => 2,
    };
    view()
        .flex_row()
        .items_center()
        .gap_2()
        .child(
            view()
                .w(px(60.0))
                .h(px(4.0))
                .rounded_full()
                .bg(|| theme().border)
                .child(
                    view()
                        .w(px(20.0))
                        .h_full()
                        .rounded_full()
                        .bg(|| theme().primary)
                        .transition_transform()
                        .duration(controls::base)
                        .ease_out()
                        .translate_x(move || px(index() as f32 * 20.0)),
                ),
        )
        .child(
            text(move || format!("{} / 3", index() + 1))
                .text_xs()
                .text_color(|| theme().muted_foreground),
        )
}

pub(super) fn tour(
    desk: Desk,
    quick: Signal<bool>,
    connected: impl Fn() -> bool + Copy + 'static,
    start: impl Fn() + Copy + 'static,
    focus: impl Fn() + Copy + 'static,
) -> impl IntoElement {
    let finish = move || {
        desk.tour.set(false);
        desk.tour_unsaved.set(Storage::set_item(SEEN, "1").is_err());
    };
    let dismiss = move || {
        finish();
        if connected() {
            focus();
        }
    };
    let mut attrs = WindowAttributes::default();
    attrs.min_size = Some(Some(size(px(800.0), px(1.0))));
    native_window()
        .id("welcome")
        .parent("main")
        .kind(WindowKind::Dialog)
        .modal(true)
        .attributes(attrs)
        .title(tr("Getting started", "使用引导").to_owned())
        .default_size(size(px(800.0), px(488.0)))
        .open(desk.tour)
        .on_open_change(move |_| dismiss())
        .content(move || {
            let step = signal(Step::Shell);
            let activate = move |target| {
                finish();
                match target {
                    Step::Shell if connected() => focus(),
                    Step::Shell => start(),
                    Step::Vault => desk.open_vault(),
                    Step::Search => quick.set(true),
                }
            };
            let open = move || activate(step.get_untracked());
            for (key, target) in [
                ("mod+shift+l", Step::Shell),
                ("mod+shift+o", Step::Vault),
                ("mod+shift+p", Step::Search),
            ] {
                on_key(key, move |_| activate(target));
            }
            let forward = move || match step.get_untracked() {
                Step::Shell => step.set(Step::Vault),
                Step::Vault => step.set(Step::Search),
                Step::Search => dismiss(),
            };
            let back = move || match step.get_untracked() {
                Step::Search => step.set(Step::Vault),
                Step::Vault => step.set(Step::Shell),
                Step::Shell => dismiss(),
            };
            on_key("right", move |_| {
                if step.get_untracked() != Step::Search {
                    forward()
                }
            });
            on_key("left", move |_| {
                if step.get_untracked() != Step::Shell {
                    back()
                }
            });
            view()
                .flex_1()
                .font_family(|| {
                    theme()
                        .font_sans
                        .clone()
                        .unwrap_or_else(|| "system-ui".into())
                })
                .bg(|| theme().color("terminal").unwrap_or(theme().popover))
                .text_color(|| theme().foreground)
                .child(
                    scroll().flex_1().child(
                        view()
                            .px_8()
                            .py(|| px(32.0 * art_scale()))
                            .gap_4()
                            .items_center()
                            .child(
                                svg(move || ImageSrc::svg_markup(step.get().art()))
                                    .accessible(false)
                                    .w(|| px(400.0 * art_scale()))
                                    .h(|| px(156.0 * art_scale()))
                                    .text_color(|| theme().primary),
                            )
                            .child(
                                text(move || step.get().title())
                                    .text_2xl()
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_center(),
                            )
                            .child(
                                text(move || step.get().body())
                                    .max_w(|| px(504.0 * nsh_core::element::font_scale()))
                                    .text_sm()
                                    .text_center()
                                    .text_color(|| theme().muted_foreground),
                            )
                            .child(
                                view()
                                    .flex_row()
                                    .items_center()
                                    .gap_2()
                                    .child(controls::action(
                                        "welcome-action",
                                        move || match step.get() {
                                            Step::Shell if connected() => {
                                                tr("Return to terminal", "返回终端")
                                            },
                                            Step::Shell => tr("Open local shell", "打开本地终端"),
                                            Step::Vault => tr("Open vault", "打开保险库"),
                                            Step::Search => tr("Quick open", "快捷打开"),
                                        },
                                        || ActionStyle::Primary,
                                        || false,
                                        open,
                                    ))
                                    .child(
                                        text(move || step.get().shortcut())
                                            .text_sm()
                                            .text_color(|| theme().muted_foreground),
                                    ),
                            ),
                    ),
                )
                .child(
                    view()
                        .flex_row()
                        .flex_wrap()
                        .items_center()
                        .justify_between()
                        .bg(|| theme().card)
                        .px_6()
                        .py_3()
                        .child(view().flex_1().items_start().child(secondary(
                            "welcome-skip",
                            tr("Skip tour", "跳过引导"),
                            dismiss,
                        )))
                        .child(progress(step))
                        .child(
                            view()
                                .flex_1()
                                .flex_row()
                                .justify_end()
                                .gap_2()
                                .child(when(
                                    move || step.get() != Step::Shell,
                                    move || secondary("welcome-back", tr("Back", "上一步"), back),
                                ))
                                .child(when(
                                    move || step.get() != Step::Search,
                                    move || {
                                        secondary("welcome-next", tr("Next", "下一步"), forward)
                                    },
                                ))
                                .child(when(
                                    move || step.get() == Step::Search,
                                    move || secondary("welcome-done", tr("Done", "完成"), dismiss),
                                )),
                        ),
                )
        })
}

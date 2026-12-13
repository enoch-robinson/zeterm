//! The platform owns window controls, resize edges and native drag behavior.
use super::{
    appearance::Preference,
    controls::{self, Control, Material, tr},
    icon::Icon,
    quick_open,
    sessions::{Sessions, toggle_shell},
    terminal::TerminalApi,
    vault,
    workspace::Desk,
};
use nsh_base::theme;
use nsh_core::{
    desktop::{TitleBarOptions, TitleBarStyle},
    element::desktop::title_bar,
    geometry::Axis,
    prelude::*,
    storage::Storage,
};

const NATIVE: &str = "nativeTitleBar";
const HEIGHT: f32 = 48.0;

fn native() -> bool {
    Storage::get_item(NATIVE).as_deref() == Some("1")
}

pub(crate) fn options() -> TitleBarOptions {
    if native() {
        return TitleBarOptions::default();
    }
    let mut options = TitleBarOptions::default();
    options.style = TitleBarStyle::Hidden;
    options.height = Some(px(HEIGHT));
    options
}

pub(super) fn preference() -> impl IntoElement {
    let system = signal(native());
    let failed = signal(false);
    view()
        .gap_1()
        .child(controls::select_field(
            "window-chrome",
            tr("Title bar · after restart", "窗口栏 · 重启后生效"),
            vec![
                (false, "Zeterm".into()),
                (true, tr("System", "系统").into()),
            ],
            move || system.get(),
            move |value| {
                let saved = Storage::set_item(NATIVE, if value { "1" } else { "0" }).is_ok();
                failed.set(!saved);
                if saved {
                    system.set(value);
                }
            },
            |native| {
                if native {
                    "system".into()
                } else {
                    "zeterm".into()
                }
            },
        ))
        .child(when(
            move || failed.get(),
            || {
                text(tr("Title bar preference not saved", "窗口栏设置未保存"))
                    .text_xs()
                    .text_color(|| theme().destructive)
            },
        ))
}

fn brand(open: impl Fn() + 'static) -> impl IntoElement {
    nsh_base::button()
        .test_id("home")
        .accessibility_label(tr("Home", "首页"))
        .tooltip(controls::hint(tr(
            "Home · Mod+Shift+H",
            "首页 · Mod+Shift+H",
        )))
        .has_popup(true)
        .on_press(open)
        .feedback()
        .size(px(26.))
        .items_center()
        .justify_center()
        .rounded(|| theme().radius)
        .lit("key-light", "primary")
        .shadow_sm()
        .text_color(|| theme().primary_foreground)
        .child(Icon::Brand.view().size(px(20.)))
}

fn terminal_tools(tabs: Sessions, desk: Desk) -> impl IntoElement {
    let pane = move || tabs.active.get();
    let split = move |axis, label, icon: Icon| {
        controls::icon_action(
            label,
            icon.view(),
            || false,
            move || tabs.add(desk, Some(axis)),
        )
    };
    view()
        .flex_row()
        .gap_1()
        .items_center()
        .child(
            controls::actions::icon_button(
                tr("New local tab", "新建本地标签"),
                Icon::Plus.view(),
                || false,
                || false,
                move || tabs.add(desk, None),
            )
            .test_id("new-tab"),
        )
        .child(controls::icon_action(
            if apple_keys() {
                tr("Paste · ⌘V", "粘贴 · ⌘V")
            } else {
                tr("Paste · Ctrl+Shift+V", "粘贴 · Ctrl+Shift+V")
            },
            Icon::Paste.view(),
            move || !pane().ready(),
            move || {
                if let Some(api) = pane().handle.api::<TerminalApi>() {
                    api.request_paste();
                }
            },
        ))
        .child(split(
            Axis::Horizontal,
            tr("Split right · Mod+Shift+D", "向右分屏 · Mod+Shift+D"),
            Icon::SplitRight,
        ))
        .child(split(
            Axis::Vertical,
            tr("Split down · Mod+Shift+E", "向下分屏 · Mod+Shift+E"),
            Icon::SplitDown,
        ))
        .child(dynamic(move || {
            let focused = desk.focus_mode.get();
            controls::actions::icon_button(
                if focused {
                    tr("Exit focus mode", "退出专注模式")
                } else {
                    tr("Focus pane", "专注当前窗格")
                },
                if focused {
                    Icon::Collapse
                } else {
                    Icon::Expand
                }
                .view(),
                || false,
                || false,
                move || {
                    desk.focus_mode.set(!focused);
                    pane().focus();
                },
            )
            .test_id("focus-pane")
        }))
}

fn session_action(tabs: Sessions, desk: Desk) -> impl IntoElement {
    let connected = move || tabs.active.get().connected();
    let label = move || match (tabs.active.get().remote(), connected()) {
        (true, false) => tr("Open hosts", "打开主机"),
        (true, true) => tr("Disconnect SSH", "断开 SSH"),
        (false, true) => tr("Close shell", "关闭终端"),
        (false, false) => tr("Open local shell", "打开本地终端"),
    };
    let activate = move || {
        let pane = tabs.active.get_untracked();
        if pane.remote() && !pane.connected() {
            desk.show_directory(vault::Page::Hosts);
        } else {
            pane.owner.run(|| toggle_shell(pane, desk, tabs));
        }
    };
    let busy = move || tabs.active.get().busy_label();
    let disabled = move || tabs.active.get().action_disabled();
    dynamic(move || {
        if !desk.initial.get() {
            if let Some(status) = busy() {
                return controls::actions::busy_icon("local-session", status).into_element();
            }
            controls::actions::icon_button(
                label(),
                if connected() {
                    Icon::Power
                } else if tabs.active.get().remote() {
                    Icon::Hosts
                } else {
                    Icon::Terminal
                }
                .view(),
                || false,
                disabled,
                activate,
            )
            .test_id("local-session")
            .into_element()
        } else {
            controls::actions::live_action(
                "local-session",
                label,
                || controls::ActionStyle::Quiet,
                disabled,
                busy,
                activate,
            )
            .into_element()
        }
    })
}

pub(super) fn header(
    desk: Desk,
    tabs: Sessions,
    quick: Signal<bool>,
    preference: Preference,
) -> impl IntoElement {
    let blocked = move || desk.panel_open() || tabs.modal();
    let draggable = !native();
    let initial = move || desk.initial.get();
    view()
        .flex_row()
        .items_center()
        .flex_shrink_0()
        .gap_1()
        .window_drag(draggable)
        .min_h(move || px(HEIGHT.max(title_bar().top.0)))
        .pl(move || px(title_bar().left.0 + 12.))
        .pr(move || px(title_bar().right.0 + 12.))
        .py_1()
        .lit("chrome-light", "card")
        .on_layout(move |frame: &Bounds<Points>| desk.toolbar_height.set(frame.size.height))
        .child(brand(move || {
            if !blocked() && !quick.get_untracked() && !desk.tour.get_untracked() {
                desk.home();
            }
        }))
        .child(desk.triggers())
        .child(when(
            move || desk.zoom.unsaved.get() || tabs.unsaved.get(),
            move || {
                text(move || {
                    if desk.zoom.unsaved.get() {
                        tr("Font size not saved", "字号未保存")
                    } else {
                        tr("Layout not saved", "布局未保存")
                    }
                })
                .text_xs()
                .text_color(|| theme().destructive)
            },
        ))
        .child(desk.file_trigger(tabs, blocked))
        .child(quick_open::trigger(quick, blocked))
        .child(when(initial, move || {
            super::appearance::switch(preference, || {}, "")
        }))
        .child(when(move || !initial(), move || terminal_tools(tabs, desk)))
        .child(
            controls::actions::icon_button(
                tr("Settings", "设置"),
                Icon::Settings.view(),
                || false,
                || false,
                move || desk.settings(),
            )
            .test_id("workspace-settings"),
        )
        .child(session_action(tabs, desk))
}

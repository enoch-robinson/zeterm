use nsh_base::{CommandItem, command, dialog, theme};
use nsh_core::prelude::*;
use nsh_core::{ModalAnimation, geometry::Axis};

use super::{
    appearance::Preference,
    controls::{Frame, Material, actions, tr},
    icon::Icon,
    vault::Page,
    workspace::Desk,
};

pub fn trigger(
    open: Signal<bool>,
    blocked: impl Fn() -> bool + Copy + 'static,
) -> impl IntoElement {
    let show = move || {
        if !blocked() {
            open.set(true);
        }
    };
    on_key_with(
        "mod+shift+p",
        KeyOptions {
            when: nsh_core::keymap::When::Always,
            ..Default::default()
        },
        move |_| show(),
    );
    actions::icon_button(
        if apple_keys() {
            tr("Quick open · ⇧⌘P", "快捷打开 · ⇧⌘P")
        } else {
            tr("Quick open · Ctrl+Shift+P", "快捷打开 · Ctrl+Shift+P")
        },
        Icon::Search.view(),
        || false,
        || false,
        show,
    )
    .test_id("quick-open")
    .accessibility_label(tr("Quick open", "快捷打开"))
    .has_popup(true)
}

fn resize_actions() -> [(&'static str, &'static str, Axis, bool); 4] {
    [
        (
            "widen",
            tr("Widen pane", "加宽窗格"),
            Axis::Horizontal,
            true,
        ),
        (
            "narrow",
            tr("Narrow pane", "收窄窗格"),
            Axis::Horizontal,
            false,
        ),
        (
            "taller",
            tr("Make pane taller", "增高窗格"),
            Axis::Vertical,
            true,
        ),
        (
            "shorter",
            tr("Make pane shorter", "降低窗格高度"),
            Axis::Vertical,
            false,
        ),
    ]
}

pub fn palette(
    open: Signal<bool>,
    preference: Preference,
    desk: Desk,
    connected: impl Fn() -> bool + Copy + 'static,
    start: impl Fn() + Copy + 'static,
    focus: impl Fn() + Copy + 'static,
    tabs: super::sessions::Sessions,
) -> impl IntoElement {
    let zoom = desk.zoom;
    let guide = signal(false);
    let dismiss = move || {
        guide.set(false);
        open.set(false);
        if connected() {
            focus();
        }
    };
    when(
        move || open.get(),
        move || {
            let returning = untracked(connected);
            let items = move || {
                let session = if returning {
                    CommandItem::new("focus", tr("Return to terminal", "返回终端"))
                        .disabled(!connected())
                } else {
                    CommandItem::new("start", tr("Open local shell", "打开本地终端"))
                };
                let mode = preference.choice.get();
                let mut actions = vec![
                    session.keywords(["local", "shell", "terminal", "终端"]),
                    CommandItem::new("light", tr("Use light appearance", "使用浅色外观"))
                        .keywords(["theme", "light"])
                        .checked(mode == Appearance::Light),
                    CommandItem::new("dark", tr("Use dark appearance", "使用深色外观"))
                        .keywords(["theme", "dark"])
                        .checked(mode == Appearance::Dark),
                    CommandItem::new("system", tr("Follow system appearance", "跟随系统外观"))
                        .keywords(["theme", "system"])
                        .checked(mode == Appearance::System),
                ];
                actions.push(
                    CommandItem::new("new-tab", tr("New terminal tab", "新建终端标签"))
                        .shortcut("mod+shift+t")
                        .keywords(["tab", "new tab", "新建标签", "标签"]),
                );
                if tabs.can_reopen() {
                    actions.push(
                        CommandItem::new(
                            "reopen-tab",
                            tr("Reopen closed tab", "重新打开已关闭标签"),
                        )
                        .keywords(["reopen", "恢复标签"]),
                    );
                }
                if !desk.initial.get() {
                    actions.push(
                        CommandItem::new("close-tab", tr("Close tab", "关闭标签"))
                            .shortcut("mod+shift+w")
                            .disabled(tabs.active.get().action_disabled()),
                    );
                    actions.push(
                        CommandItem::new("rename-tab", tr("Rename tab", "重命名标签"))
                            .keywords(["rename", "重命名"]),
                    );
                    actions.push(
                        CommandItem::new("pin-tab", tabs.active.get().pin_label())
                            .keywords(["pin tab", "固定标签"]),
                    );
                    actions.push(
                        CommandItem::new("find-terminal", tr("Find in terminal", "在终端中查找"))
                            .keywords(["search", "find", "查找", "搜索"]),
                    );
                    actions.push(
                        CommandItem::new(
                            "focus-mode",
                            if desk.focus_mode.get() {
                                tr("Exit focus mode", "退出专注模式")
                            } else {
                                tr("Focus pane", "专注当前窗格")
                            },
                        )
                        .shortcut("mod+shift+enter")
                        .keywords([
                            "focus mode",
                            "maximize",
                            "专注",
                            "最大化",
                        ]),
                    );
                    actions.push(
                        CommandItem::new("right", tr("Split right", "向右分屏"))
                            .shortcut("mod+shift+d")
                            .keywords(["right", "左右", "分屏"]),
                    );
                    actions.push(
                        CommandItem::new("down", tr("Split down", "向下分屏"))
                            .shortcut("mod+shift+e")
                            .keywords(["down", "上下", "分屏"]),
                    );
                }
                if tabs.panes.with(|v| v.len() > 1) {
                    for (right, id, label) in [
                        (false, "move-left", tr("Move tab left", "向左移动标签")),
                        (true, "move-right", tr("Move tab right", "向右移动标签")),
                    ] {
                        actions.push(
                            CommandItem::new(id, label)
                                .keywords(["move tab", "移动标签"])
                                .disabled(tabs.move_target(right).is_none()),
                        );
                    }
                }
                if tabs.splits.grouped() {
                    let pane = tabs.active.get().id;
                    for other in tabs
                        .panes
                        .get()
                        .iter()
                        .filter(|p| p.id != pane && tabs.splits.visible(p.id))
                    {
                        let title = format!("{} {}", tr("Swap with pane", "交换窗格"), other.id);
                        actions.push(
                            CommandItem::new(format!("swap-{}", other.id), title)
                                .keywords(["swap", "交换"]),
                        );
                    }
                    for (id, label, axis, grow) in resize_actions() {
                        actions.push(
                            CommandItem::new(id, label)
                                .keywords([id, "resize", "split", "调整分屏", "窗格"])
                                .disabled(tabs.splits.resize_target(pane, axis, grow).is_none()),
                        );
                    }
                    actions.push(
                        CommandItem::new("equal", tr("Equalize panes", "均分窗格"))
                            .keywords(["split", "均分"]),
                    );
                    actions.push(
                        CommandItem::new("detach", tr("Return panes to tabs", "解除分屏"))
                            .keywords(["detach", "split", "解除"]),
                    );
                }
                actions.push(
                    CommandItem::new("hosts", tr("Manage hosts", "管理主机")).keywords([
                        "hosts",
                        "vault",
                        "主机",
                        "保险库",
                    ]),
                );
                actions.push(
                    CommandItem::new("add-host", tr("Add host", "添加主机")).keywords([
                        "add host",
                        "new host",
                        "新建主机",
                    ]),
                );
                actions.push(
                    CommandItem::new("groups", tr("Manage groups", "管理主机组")).keywords([
                        "groups",
                        "主机组",
                        "分组",
                    ]),
                );
                actions.push(
                    CommandItem::new("identities", tr("Manage identities", "管理身份")).keywords([
                        "identities",
                        "identity",
                        "credentials",
                        "身份",
                        "凭据",
                    ]),
                );
                actions.extend(zoom.actions());
                actions.push(
                    CommandItem::new("asset-center", tr("Asset center", "资产中心"))
                        .keywords(["assets", "资产"]),
                );
                actions.push(
                    CommandItem::new("file-center", tr("File center", "文件中心"))
                        .keywords(["files", "sftp", "文件"]),
                );
                actions.push(
                    CommandItem::new("home", tr("Home", "首页"))
                        .keywords(["home", "spaces", "首页", "空间"])
                        .shortcut("mod+shift+h"),
                );
                actions.push(
                    CommandItem::new("settings", tr("Settings", "设置"))
                        .keywords(["settings", "preferences", "设置"])
                        .shortcut("mod+,"),
                );
                actions.push(
                    CommandItem::new("guide", tr("Icon guide", "图标与概念"))
                        .keywords(["icons", "guide", "图例"]),
                );
                actions.push(
                    CommandItem::new("welcome", tr("Welcome to Zeterm", "欢迎使用 Zeterm"))
                        .keywords(["welcome", "tour", "引导", "欢迎"]),
                );
                actions
            };
            let close = move || {
                super::controls::actions::dismiss(
                    "dismiss-quick-open",
                    tr("Close quick open", "关闭快捷打开"),
                    dismiss,
                )
            };
            let choose = move |id: &SharedString| {
                match id.as_ref() {
                    "start" => start(),
                    "close-tab" => {
                        open.set(false);
                        tabs.close_tab(desk, tabs.active.get_untracked());
                        return;
                    },
                    "reopen-tab" => {
                        open.set(false);
                        tabs.reopen(desk);
                        return;
                    },
                    "rename-tab" => {
                        open.set(false);
                        tabs.rename();
                        return;
                    },
                    "pin-tab" => tabs.toggle_pin(tabs.active.get_untracked()),
                    action if action.starts_with("swap-") => {
                        if let Ok(id) = action[5..].parse() {
                            tabs.swap(tabs.active.get_untracked().id, id);
                        }
                    },
                    "move-left" | "move-right" => {
                        if let Some(target) = tabs.move_target(id.as_ref() == "move-right") {
                            tabs.reorder(tabs.active.get_untracked(), target);
                        }
                    },
                    "detach" | "equal" => {
                        tabs.splits
                            .reset(tabs.active.get_untracked().id, id.as_ref() == "detach");
                        tabs.save();
                    },
                    "new-tab" | "right" | "down" => {
                        open.set(false);
                        tabs.add(
                            desk,
                            match id.as_ref() {
                                "right" => Some(Axis::Horizontal),
                                "down" => Some(Axis::Vertical),
                                _ => None,
                            },
                        );
                        return;
                    },
                    "light" => preference.apply(Appearance::Light),
                    "dark" => preference.apply(Appearance::Dark),
                    "system" => preference.apply(Appearance::System),
                    "find-terminal" => {
                        open.set(false);
                        tabs.finding.set(true);
                        return;
                    },
                    "focus-mode" => desk.focus_mode.update(|v| *v = !*v),
                    "focus" => {},
                    "hosts" | "add-host" | "groups" | "identities" => {
                        open.set(false);
                        desk.show_directory(match id.as_ref() {
                            "groups" => Page::Groups,
                            "identities" => Page::Identities,
                            "add-host" => Page::Editor,
                            _ => Page::Hosts,
                        });
                        return;
                    },
                    "welcome" => {
                        open.set(false);
                        desk.tour.set(true);
                        return;
                    },
                    "asset-center" => {
                        open.set(false);
                        desk.open_library(Page::Hosts);
                        return;
                    },
                    "file-center" => {
                        open.set(false);
                        desk.open_files();
                        return;
                    },
                    "home" => {
                        open.set(false);
                        desk.home();
                        return;
                    },
                    "settings" => {
                        open.set(false);
                        desk.settings();
                        return;
                    },
                    "guide" => {
                        guide.set(true);
                        return;
                    },
                    action => {
                        if let Some((_, _, axis, grow)) =
                            resize_actions().into_iter().find(|(id, ..)| *id == action)
                        {
                            let pane = tabs.active.get_untracked().id;
                            if let Some((cut, ratio)) = tabs.splits.resize_target(pane, axis, grow)
                            {
                                tabs.splits.move_divider(cut, ratio);
                                tabs.save();
                            }
                        } else {
                            zoom.apply(action);
                        }
                    },
                }
                dismiss();
            };
            let search = move || {
                command()
                .test_id("palette")
                .items(items)
                .auto_focus(true)
                .accessibility_label(tr("Quick open", "快捷打开"))
                .search_accessibility_label(tr("Search actions", "搜索操作"))
                .placeholder(tr("Search actions", "搜索操作"))
                .w_full()
                .max_w(px(480.0))
                .flex_shrink(1.0)
                .frame(Frame::Overlay)
                .gap_2()
                .bg(move || theme().popover)
                .text_color(move || theme().popover_foreground)
                .search_bar_class("flex-row items-center gap-2 min-h-10 py-1 rounded-(--radius) bg-background px-3")
                .search_suffix(close())
                .search_class("flex-1 text-sm text-foreground")
                .search_prefix(
                    Icon::Search.view()
                        .text_color(move || theme().muted_foreground),
                )
                .item_class(concat!(
                    "min-h-9 py-2 justify-center rounded-(--radius) px-3 text-sm text-foreground ",
                    "focus:bg-primary focus:text-primary-foreground active:opacity-80 disabled:opacity-60"
                ))
                .empty(
                    text(tr("No matching actions", "没有匹配的操作"))
                        .p_3()
                        .text_color(move || theme().muted_foreground),
                )
                .on_cancel(dismiss)
                .on_select(choose)
            };
            dialog()
                .label(move || {
                    if guide.get() {
                        tr("Icon guide", "图标与概念")
                    } else {
                        tr("Quick open", "快捷打开")
                    }
                })
                .animation(move || {
                    if reduce_motion() {
                        ModalAnimation::None
                    } else {
                        ModalAnimation::Fade
                    }
                })
                .on_cancel(dismiss)
                .child(when(
                    move || guide.get(),
                    move || super::guide::index(dismiss),
                ))
                .child(when(
                    move || !guide.get(),
                    move || {
                        view()
                            .flex_1()
                            .items_center()
                            .px_4()
                            .pb_4()
                            .pt(move || px(((window().height.0 - 220.0) * 0.34).max(16.0)))
                            .bg(super::controls::scrim)
                            .child(search())
                    },
                ))
        },
    )
}

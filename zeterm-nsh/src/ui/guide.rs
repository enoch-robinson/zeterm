//! Bounded, read-only index of the visual vocabulary. No vault access.
use nsh_base::{button, collapsible, theme};
use nsh_core::{geometry::deg, prelude::*};

use super::{
    controls::{Control, Frame, Material, tool, tr},
    icon::Icon,
};

#[derive(Clone, Copy, PartialEq)]
struct Concept {
    icon: Icon,
    name: &'static str,
    chinese: &'static str,
    explanation: &'static str,
}

fn concepts() -> Vec<Concept> {
    vec![
        Concept {
            icon: Icon::Comments,
            name: "Comments",
            chinese: "评论",
            explanation: tr(
                "Discussion shared with people who can access this item.",
                "与有权查看此对象的成员讨论。私人备注不会自动分享。",
            ),
        },
        Concept {
            icon: Icon::Favorites,
            name: "Favorites",
            chinese: "收藏",
            explanation: tr(
                "A shortcut to an asset, not a second copy.",
                "收藏是原资产的快捷入口，不产生副本。",
            ),
        },
        Concept {
            icon: Icon::Group,
            name: "Group",
            chinese: "主机组",
            explanation: tr(
                "Hosts inherit settings from their nearest group unless overridden.",
                "主机优先使用自身配置，其次继承最近的主机组设置。",
            ),
        },
        Concept {
            icon: Icon::Hosts,
            name: "Hosts",
            chinese: "主机",
            explanation: tr(
                "Saved destinations. A session is one connection to a host.",
                "保存的连接目标。同一台主机可以有多个独立会话。",
            ),
        },
        Concept {
            icon: Icon::Identity,
            name: "Identity",
            chinese: "身份",
            explanation: tr(
                "A username and credential reference that hosts can share.",
                "可供多台主机复用的用户名和凭据引用。",
            ),
        },
        Concept {
            icon: Icon::Keychain,
            name: "Keychain",
            chinese: "钥匙串",
            explanation: tr(
                "Your credentials prove who you are to a server.",
                "保存用于向服务器证明你身份的密钥等凭据。",
            ),
        },
        Concept {
            icon: Icon::KnownHosts,
            name: "Known Hosts",
            chinese: "已知主机",
            explanation: tr(
                "Server fingerprints identify the other end. Verify changes before reconnecting.",
                "指纹用于识别对端。主机密钥变化时，重新连接前须核对。",
            ),
        },
        Concept {
            icon: Icon::Notes,
            name: "Notes",
            chinese: "私人备注",
            explanation: tr(
                "Personal context for a host, separate from shared comments.",
                "仅供自己查看的主机说明，与共享评论分开。",
            ),
        },
        Concept {
            icon: Icon::PortForwarding,
            name: "Port Forwarding",
            chinese: "端口转发",
            explanation: tr(
                "Routes a listening port through a connection to a destination.",
                "通过指定连接将监听端口的流量送到目标。",
            ),
        },
        Concept {
            icon: Icon::Recent,
            name: "Recent",
            chinese: "最近连接",
            explanation: tr(
                "Previously used destinations. History does not indicate a live connection.",
                "使用过的目标。最近连接不代表当前仍在线。",
            ),
        },
        Concept {
            icon: Icon::Sftp,
            name: "SFTP",
            chinese: "文件传输",
            explanation: tr(
                "Browse local and remote folders. Check both paths before transferring files.",
                "浏览本地与远程文件。传输前确认两端主机和目录。",
            ),
        },
        Concept {
            icon: Icon::Snippets,
            name: "Snippets",
            chinese: "命令片段",
            explanation: tr(
                "Reusable commands. Check parameters and destinations before running.",
                "可复用的命令。执行前检查参数与目标主机。",
            ),
        },
        Concept {
            icon: Icon::Tags,
            name: "Tags",
            chinese: "标签",
            explanation: tr(
                "Filter across groups without changing inherited settings.",
                "跨组筛选资产，不改变配置继承关系。",
            ),
        },
        Concept {
            icon: Icon::Terminal,
            name: "Terminal",
            chinese: "终端",
            explanation: tr(
                "An interactive view of a local or remote shell.",
                "与本地或远程 Shell 交互的工作区域。",
            ),
        },
        Concept {
            icon: Icon::Vault,
            name: "Vault",
            chinese: "保险库",
            explanation: tr(
                "An access boundary for assets and identities. Check the vault before sharing.",
                "管理资产与身份的权限边界。共享前确认所属保险库。",
            ),
        },
        Concept {
            icon: Icon::Workspace,
            name: "Workspace",
            chinese: "工作区",
            explanation: tr(
                "Tabs and split panes. Restoring a layout does not restore remote processes.",
                "标签页和分屏的布局。恢复布局不会恢复远程进程。",
            ),
        },
    ]
}

fn row(item: Concept, compact: Signal<bool>) -> impl IntoElement {
    let expanded = signal(false);
    let label = tr(item.name, item.chinese);
    let ink = move || {
        if expanded.get() {
            theme().primary
        } else {
            theme().muted_foreground
        }
    };
    let trigger = button()
        .accessibility_label(label)
        .expanded(move || Some(expanded.get()))
        .flex_row()
        .items_center()
        .gap_3()
        .px_3()
        .py_2()
        .list_row()
        .rounded(move || theme().radius)
        .bg(move || {
            if expanded.get() {
                theme().background
            } else {
                theme().popover
            }
        })
        .feedback()
        .on_press(move || expanded.update(|v| *v = !*v))
        .child(item.icon.disclosure(expanded))
        .child(
            view()
                .flex_1()
                .child(text(label).text_sm().text_color(move || theme().foreground))
                .child(when(
                    move || !compact.get(),
                    move || {
                        text(tr(item.chinese, item.name))
                            .text_xs()
                            .text_color(move || theme().muted_foreground)
                    },
                )),
        )
        .child(
            Icon::Chevron
                .view()
                .text_color(ink)
                .transition_transform()
                .duration(super::controls::fast)
                .ease_out()
                .rotate(move || deg(if expanded.get() { 90.0 } else { 0.0 })),
        );
    collapsible()
        .open(move || expanded.get())
        .reveal(true)
        .child(trigger)
        .content(
            view().pl(px(44.0)).pr_3().py_2().child(
                text(item.explanation)
                    .text_sm()
                    .text_color(move || theme().muted_foreground),
            ),
        )
}

pub fn index(dismiss: impl Fn() + Copy + 'static) -> impl IntoElement {
    let compact = signal(false);
    let reverse = signal(false);
    let items = move || {
        let mut entries = concepts();
        entries.sort_by_key(|item| item.name);
        if reverse.get() {
            entries.reverse();
        }
        entries
    };
    view()
        .flex_1()
        .items_center()
        .justify_center()
        .p_4()
        .bg(super::controls::scrim)
        .child(
            view()
                .w_full()
                .max_w(px(560.0))
                .max_h(px(600.0))
                .flex_shrink(1.0)
                .frame(Frame::Overlay)
                .bg(move || theme().popover)
                .child(
                    view()
                        .flex_row()
                        .items_center()
                        .flex_wrap()
                        .gap_2()
                        .p_2()
                        .child(
                            text(tr("Icon guide", "图标与概念"))
                                .text_base()
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(move || theme().foreground)
                                .flex_1(),
                        )
                        .child(
                            button()
                                .accessibility_label(tr("Close guide", "关闭图例"))
                                .on_press(dismiss)
                                .px_2()
                                .py_1()
                                .min_h(px(28.0))
                                .rounded(move || theme().radius)
                                .hover(|s| s.bg(move || theme().background))
                                .active(|s| s.bg(move || theme().border))
                                .focus_visible(|s| s.bg(super::controls::focus_surface))
                                .child(
                                    text("Esc")
                                        .text_xs()
                                        .text_color(move || theme().muted_foreground),
                                ),
                        ),
                )
                .child(
                    view()
                        .flex_row()
                        .flex_wrap()
                        .gap_2()
                        .px_2()
                        .pb_2()
                        .child(tool(
                            "guide-density",
                            move || {
                                if compact.get() {
                                    tr("Compact", "紧凑")
                                } else {
                                    tr("Standard", "标准")
                                }
                            },
                            Icon::density(compact),
                            compact,
                        ))
                        .child(tool(
                            "guide-sort",
                            move || if reverse.get() { "Z–A" } else { "A–Z" },
                            Icon::Sort
                                .view()
                                .transition_transform()
                                .duration(super::controls::fast)
                                .rotate(move || deg(if reverse.get() { 180.0 } else { 0.0 })),
                            reverse,
                        )),
                )
                .child(
                    scroll()
                        .flex_shrink(1.0)
                        .min_h(px(0.0))
                        .child(view().p_1().gap_1().child(each(
                            items,
                            |item| item.name,
                            move |item, _| row(item.get_untracked(), compact),
                        ))),
                ),
        )
}

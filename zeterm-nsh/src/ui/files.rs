//! Per-panel navigation, scoped to the pane that opened it.
mod batch;
mod create;
mod listing;
mod navigation;
mod path;
mod properties;
mod queue;
mod review;
mod transfer;
pub(super) use queue::Transfer;

use super::{
    controls::{self, tr},
    icon::Icon,
    sessions::Pane,
};
use crate::local::files::{Failure, Kind};
use navigation::Browser;
use nsh_base::theme;
use nsh_core::prelude::*;

fn message(failure: Failure) -> &'static str {
    match failure {
        Failure::Name => tr(
            "Use one name without slashes.",
            "请输入不含斜线的单个名称。",
        ),
        Failure::UnknownType => tr("Can’t identify file type", "无法确认类型，请刷新"),
        Failure::Exists => tr("Name already in use", "名称已存在"),
        Failure::Unconfirmed => tr(
            "Creation unconfirmed. Refresh to check.",
            "未确认是否创建，请刷新核对。",
        ),
        Failure::Created => tr("Created. Refresh to see it.", "已创建，请刷新查看。"),
        Failure::Access => tr("Permission denied", "权限不足"),
        Failure::Invalid => tr("Enter an absolute path", "请输入绝对路径"),
        Failure::Missing => tr("Folder not found", "找不到文件夹"),
        Failure::Unavailable => tr("SFTP unavailable", "SFTP 不可用"),
        Failure::Timeout => tr("Request timed out", "读取超时"),
        Failure::Read => tr("Could not read folder", "无法读取文件夹"),
    }
}

fn toolbar(title: String, server: bool, browser: Browser, transfer: bool) -> impl IntoElement {
    let history = move |label, icon: Icon, delta| {
        controls::icon_action(
            label,
            icon.view(),
            move || browser.blocked() || browser.neighbor(delta).is_none(),
            move || browser.go(delta),
        )
    };
    view()
        .flex_row()
        .items_center()
        .gap_1()
        .child(if server { Icon::Hosts } else { Icon::System }.view())
        .child(
            text(title)
                .flex_1()
                .ml_1()
                .truncate()
                .font_weight(FontWeight::MEDIUM)
                .text_sm(),
        )
        .when(transfer, |v| {
            v.child(controls::actions::icon_button(
                if server {
                    tr("Select remote files", "多选远端文件")
                } else {
                    tr("Select local files", "多选本机文件")
                },
                Icon::MultiSelect.view(),
                move || browser.picking.get(),
                move || !browser.available() || browser.inspecting.get(),
                move || {
                    if browser.picking.get_untracked() {
                        browser.finish_selection();
                    } else {
                        browser.selection.set(None);
                        browser.picking.set(true);
                    }
                },
            ))
        })
        .child(controls::icon_action(
            tr("Find in folder", "筛选当前目录"),
            Icon::Search.view(),
            move || browser.blocked() || browser.path().is_none(),
            move || browser.toggle_search(),
        ))
        .child(history(tr("Back", "后退"), Icon::Back, -1))
        .child(history(tr("Forward", "前进"), Icon::Chevron, 1))
        .child(controls::icon_action(
            tr("Parent folder", "上级文件夹"),
            Icon::Up.view(),
            move || browser.blocked() || browser.parent().is_none(),
            move || {
                if let Some(path) = browser.parent() {
                    browser.open(Some(path))
                }
            },
        ))
        .child(controls::icon_action(
            tr("Refresh", "刷新"),
            Icon::Refresh.view(),
            move || browser.blocked(),
            move || browser.open(browser.path()),
        ))
}

fn empty_folder(browser: Browser) -> impl IntoElement {
    view()
        .flex_1()
        .gap_2()
        .items_center()
        .justify_center()
        .text_color(|| theme().muted_foreground)
        .child(Icon::Group.view().size(px(32.)))
        .child(
            text(move || {
                if browser.picking.get() {
                    tr("No transferable files", "没有可传输的文件")
                } else if browser.query.with(String::is_empty) {
                    tr("No visible files", "没有可见文件")
                } else {
                    tr(
                        "No matches. Try a different name.",
                        "没有匹配项，请换个名称。",
                    )
                }
            })
            .text_sm(),
        )
}

fn column(
    title: String,
    browser: Browser,
    route: Option<review::Route>,
    hidden: Signal<bool>,
) -> impl IntoElement {
    let server = route.is_some_and(|r| r.download);
    let remaining = move || route.map_or(0, |r| r.pane.transfer.remaining());
    let reviewing = move || route.is_some_and(|r| r.review.get());
    let visible = computed(move || {
        let multi = browser.picking.get();
        let all = hidden.get();
        let query = browser.query.with(|s| s.to_lowercase());
        browser.current.with(|dir| {
            dir.as_ref()
                .map(|d| {
                    d.entries
                        .iter()
                        .enumerate()
                        .filter_map(|(i, e)| {
                            ((!multi || (e.is_file() && crate::local::files::valid_name(&e.name)))
                                && (all || !e.is_hidden())
                                && (query.is_empty() || e.name.to_lowercase().contains(&query)))
                            .then_some(i)
                        })
                        .collect::<Vec<_>>()
                })
                .unwrap_or_default()
        })
    });
    let inspecting = browser.inspecting;
    effect(move || {
        let _ = hidden.get();
        browser.picked.clear();
        browser.reviewing.set(false);
    });
    effect(move || {
        if browser.addressing.get() {
            browser.finish_selection();
        }
        if !route.is_some_and(|r| r.batch_ready()) {
            browser.reviewing.set(false);
        }
    });
    effect(move || {
        if !hidden.get()
            && browser
                .selection
                .with(|s| s.as_ref().is_some_and(|e| e.is_hidden()))
        {
            browser.selection.set(None);
        }
        if browser.selection.with(Option::is_none)
            || browser.blocked()
            || browser.failed.get().is_some()
        {
            inspecting.set(false);
        }
    });
    effect(move || {
        if let Some(route) = route
            && (!inspecting.get() || !route.available())
        {
            route.review.set(false);
        }
    });
    let location = if server {
        tr("Remote path", "远端路径")
    } else {
        tr("Local path", "本机路径")
    };
    let status = move || {
        if browser.picking.get() || browser.editing.get().is_some() || inspecting.get() {
            return String::new();
        }
        if browser.creating.get() {
            return tr("Creating…", "正在创建…").into();
        }
        if browser.busy.get() {
            return tr("Loading…", "正在读取…").into();
        }
        if browser.draft.get() != browser.path().unwrap_or_default() {
            return tr("Press Enter to open folder", "按 Enter 打开文件夹").to_owned();
        }
        if let Some(err) = browser.failed.get() {
            return message(err).to_owned();
        }
        if let Some(entry) = browser.selection.get() {
            return entry.path;
        }
        let n = visible.with(Vec::len);
        let skipped = browser
            .current
            .with(|d| d.as_ref().map_or(0, |d| d.skipped));
        if skipped > 0 {
            format!("{n}  ·  {skipped} {}", tr("skipped", "项未读取"))
        } else if n == 0 {
            String::new()
        } else {
            format!(
                "{n} {}",
                if n == 1 {
                    tr("item", "项")
                } else {
                    tr("items", "项")
                }
            )
        }
    };
    view()
        .flex_1()
        .min_w(px(0.))
        .gap_2()
        .p_2()
        .child(toolbar(title, server, browser, route.is_some()))
        .child(path::bar(browser, server, location))
        .child(
            view()
                .h(move || {
                    let h = window().height.0;
                    let scale = nsh_core::element::font_scale();
                    // Reserve the header, address and footer as system text grows.
                    let rows = (h * 0.45 / 56.).floor().clamp(2., 8.) * 56.;
                    let footer = if transfer::compact()
                        && route.is_some_and(|r| r.pane.transfer.present())
                    {
                        48. * scale
                    } else {
                        0.
                    };
                    px(rows.min((h - 168. - 96. * scale - footer).max(112.)))
                })
                .gap_2()
                .child(when(
                    move || browser.searching.get() && !browser.picking.get(),
                    move || listing::filter(browser, visible, server),
                ))
                .child(when(
                    move || browser.picking.get() && !browser.reviewing.get(),
                    move || {
                        text(move || {
                            if browser.picked.len() > remaining() {
                                tr(
                                    "Select fewer files or dismiss results.",
                                    "请减少选择或关闭已有结果。",
                                )
                            } else if browser.query.with(String::is_empty) {
                                tr("Select files to transfer", "选择要传输的文件")
                            } else {
                                tr("Select from filtered files", "从筛选结果中选择文件")
                            }
                        })
                        .text_xs()
                        .text_color(move || {
                            if browser.picked.len() > remaining() {
                                theme().destructive
                            } else {
                                theme().muted_foreground
                            }
                        })
                    },
                ))
                .child(when(
                    move || browser.reviewing.get(),
                    move || route.and_then(|r| r.batch_review()),
                ))
                .child(each(
                    move || browser.editing.get().into_iter().collect::<Vec<_>>(),
                    |kind| *kind,
                    move |kind, _| create::form(browser, server, kind.get_untracked()),
                ))
                .child(when(
                    move || {
                        !browser.blocked()
                            && browser.failed.get().is_none()
                            && visible.with(Vec::is_empty)
                    },
                    move || empty_folder(browser),
                ))
                .child(when(
                    move || {
                        !browser.blocked()
                            && !inspecting.get()
                            && !browser.reviewing.get()
                            && !visible.with(Vec::is_empty)
                    },
                    move || listing::rows(browser, visible),
                ))
                .child(when(
                    move || inspecting.get() && !reviewing(),
                    move || {
                        browser
                            .selection
                            .get_untracked()
                            .map(properties::properties)
                    },
                ))
                .child(when(reviewing, move || route.and_then(|r| r.confirm()))),
        )
        .child(
            view()
                .flex_row()
                .items_center()
                .gap_2()
                .min_h(|| px((20. * nsh_core::element::font_scale() + 8.).max(34.)))
                .child(when(
                    move || !browser.picking.get(),
                    move || {
                        text(status)
                            .flex_1()
                            .text_xs()
                            .truncate()
                            .text_color(move || {
                                if browser.failed.get().is_some()
                                    && browser.draft.get() == browser.path().unwrap_or_default()
                                {
                                    theme().destructive
                                } else {
                                    theme().muted_foreground
                                }
                            })
                    },
                ))
                .child(when(
                    move || browser.picking.get() && !browser.reviewing.get(),
                    move || {
                        browser.picked.bar(
                            if server {
                                "review-remote-files"
                            } else {
                                "review-local-files"
                            },
                            visible,
                            remaining,
                            move || browser.finish_selection(),
                            move || browser.reviewing.set(true),
                            move || route.is_some_and(|r| r.batch_ready()),
                        )
                    },
                ))
                .child(when(
                    move || {
                        !browser.blocked()
                            && browser.failed.get().is_none()
                            && browser.selection.with(Option::is_some)
                    },
                    move || {
                        controls::tool(
                            if server {
                                "remote-properties"
                            } else {
                                "local-properties"
                            },
                            move || {
                                if inspecting.get() {
                                    if nsh_core::element::font_scale() > 1.5 {
                                        tr("List", "列表")
                                    } else {
                                        tr("Back to list", "返回列表")
                                    }
                                } else {
                                    tr("Details", "属性")
                                }
                            },
                            Icon::Notes.view(),
                            inspecting,
                        )
                    },
                ))
                .child(when(
                    move || browser.available() && !inspecting.get() && !browser.picking.get(),
                    move || create::actions(browser, server),
                ))
                .child(when(
                    move || {
                        inspecting.get() && !reviewing() && route.is_some_and(|r| r.available())
                    },
                    move || route.map(|r| r.trigger()),
                ))
                .child(when(
                    move || {
                        !browser.blocked()
                            && browser.failed.get().is_some()
                            && browser.draft.get() == browser.path().unwrap_or_default()
                    },
                    move || {
                        controls::secondary(
                            if server {
                                "retry-remote"
                            } else {
                                "retry-local"
                            },
                            if browser.refresh_only() {
                                tr("Refresh", "刷新")
                            } else {
                                tr("Retry", "重试")
                            },
                            move || browser.retry(),
                        )
                    },
                )),
        )
}

pub(super) fn local_browser() -> impl IntoElement {
    let hidden = signal(false);
    let browser = Browser::new(None, None);
    view()
        .gap_1()
        .child(
            view()
                .flex_row()
                .child(column(tr("Local", "本机").into(), browser, None, hidden)),
        )
        .child(view().flex_row().child(controls::tool(
            "local-hidden",
            move || {
                if hidden.get() {
                    tr("Hide dotfiles", "隐藏点文件")
                } else {
                    tr("Show dotfiles", "显示点文件")
                }
            },
            Icon::Hidden.view(),
            hidden,
        )))
}

pub(super) fn panel(pane: Pane, show: impl Fn() + Copy + 'static) -> impl IntoElement {
    let Some((name, remote)) = pane.files() else {
        return text(tr("SSH session ended", "SSH 会话已结束")).into_element();
    };
    let hidden = signal(false);
    let (left, right) = pane.transfer.folders();
    let local = Browser::new(None, left);
    let remote = Browser::new(Some(remote), right);
    let route = |source, target, download| review::Route {
        pane,
        source,
        target,
        download,
        review: signal(false),
    };
    view()
        .gap_2()
        .p_1()
        .child(
            view()
                .flex_row()
                .gap_2()
                .child(column(
                    tr("Local", "本机").to_owned(),
                    local,
                    Some(route(local, remote, false)),
                    hidden,
                ))
                .child(view().w(px(1.)).bg(|| theme().border))
                .child(column(
                    name,
                    remote,
                    Some(route(remote, local, true)),
                    hidden,
                )),
        )
        .child(
            view()
                .flex_row()
                .px_2()
                .items_center()
                .gap_2()
                .child(controls::tool(
                    "files-hidden",
                    move || {
                        if hidden.get() {
                            tr("Hide dotfiles", "隐藏点文件")
                        } else {
                            tr("Show dotfiles", "显示点文件")
                        }
                    },
                    Icon::Hidden.view(),
                    hidden,
                ))
                .child(pane.transfer.footer(pane, local, remote, show))
                .child(when(
                    move || !pane.ready(),
                    || text(tr("SSH session ended", "SSH 会话已结束")).text_sm(),
                )),
        )
        .into_element()
}

//! Scoped to one column; cancelling drops the unsaved name.
use super::controls::field::Validation;
use super::{Browser, Icon, Kind, controls, message, tr};
use nsh_core::prelude::*;

fn label(server: bool, kind: Kind) -> &'static str {
    match (server, kind) {
        (true, Kind::File) => tr("New remote file", "新建远端文件"),
        (false, Kind::File) => tr("New local file", "新建本机文件"),
        (true, Kind::Folder) => tr("New remote folder", "新建远端文件夹"),
        (false, Kind::Folder) => tr("New local folder", "新建本机文件夹"),
    }
}

pub(super) fn actions(browser: Browser, server: bool) -> impl IntoElement {
    let action = move |kind, icon: Icon| {
        controls::icon_action(
            label(server, kind),
            icon.view(),
            || false,
            move || {
                browser.close_search();
                browser.editing.set(Some(kind));
            },
        )
    };
    view()
        .flex_row()
        .gap_1()
        .child(action(Kind::File, Icon::NewFile))
        .child(action(Kind::Folder, Icon::NewFolder))
}

pub(super) fn form(browser: Browser, server: bool, kind: Kind) -> impl IntoElement {
    let name = signal(String::new());
    let check = Validation::new(move || {
        browser
            .failed
            .get()
            .map(message)
            .or_else(|| name.with(|s| name_error(s)))
    });
    let create = move || {
        if Validation::check(&[check]) {
            browser.create(name.get_untracked());
            // A duplicate already in the listing is rejected synchronously.
            if browser.editing.get_untracked().is_some() {
                Validation::check(&[check]);
            }
        }
    };
    let cancel = move || {
        browser.editing.set(None);
        browser.failed.set(None);
    };
    view()
        .gap_2()
        .p_2()
        .child(check.input(
            if server { "remote-name" } else { "local-name" },
            label(server, kind),
            false,
            true,
            String::new(),
            move |s| {
                name.set(s.to_owned());
                browser.failed.set(None);
            },
            create,
        ))
        .child(
            view()
                .flex_row()
                .items_center()
                .justify_end()
                .gap_2()
                .child(controls::secondary(
                    if server {
                        "remote-cancel"
                    } else {
                        "local-cancel"
                    },
                    tr("Cancel", "取消"),
                    cancel,
                ))
                .child(controls::action(
                    if server {
                        "remote-create"
                    } else {
                        "local-create"
                    },
                    || tr("Create", "创建"),
                    || controls::ActionStyle::Primary,
                    move || !check.valid(),
                    create,
                )),
        )
}

pub(super) fn name_error(name: &str) -> Option<&'static str> {
    if crate::local::files::valid_name(name) {
        None
    } else if name.trim().is_empty() {
        Some(tr("Enter a name.", "请输入名称。"))
    } else if name.trim() != name {
        Some(tr(
            "Remove leading or trailing spaces.",
            "请移除名称首尾的空格。",
        ))
    } else if matches!(name, "." | "..") || name.contains(['/', '\\']) {
        Some(tr(
            "Enter one file name without a path.",
            "请输入单个文件名，不含路径。",
        ))
    } else {
        Some(tr(
            "Remove unsupported characters.",
            "请移除名称中不支持的字符。",
        ))
    }
}

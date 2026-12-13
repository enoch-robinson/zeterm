//! Stateless, virtualized rows. All identity comes from the loaded directory.
use super::{Browser, Icon, controls, tr};
use nsh_core::prelude::*;
use zeterm_ssh::{DirEntry, EntryType};

pub(super) fn rows(browser: Browser, visible: Memo<Vec<usize>>) -> impl IntoElement {
    list(
        move || visible.with(Vec::len),
        move |at| {
            let row = move || browser.entry(visible, at.index());
            let key = move || visible.with(|v| v.get(at.index()).copied());
            controls::selectable_row(
                None,
                Icon::file(move || row().is_some_and(|e| e.is_dir())),
                move || row().map(|e| e.name).unwrap_or_default(),
                move || row().as_ref().map(detail).unwrap_or_default(),
                move || {
                    if browser.picking.get() {
                        return key().is_some_and(|k| browser.picked.contains(k));
                    }
                    row().is_some_and(|e| {
                        browser
                            .selection
                            .with(|s| s.as_ref().is_some_and(|sel| sel.path == e.path))
                    })
                },
                move || {
                    if browser.picking.get_untracked() {
                        if let Some(k) = key() {
                            browser.picked.toggle(k);
                        }
                        return;
                    }
                    if let Some(entry) = row() {
                        browser.activate(entry);
                    }
                },
                move || {
                    if browser.picking.get() {
                        tr("✓ Selected", "✓ 已选")
                    } else {
                        tr("Current", "当前")
                    }
                },
            )
        },
    )
    .keys(move || {
        browser.current.with(|d| {
            visible.with(|ids| {
                ids.iter()
                    .filter_map(|&i| Some(d.as_ref()?.entries.get(i)?.path.clone()))
                    .collect::<Vec<_>>()
            })
        })
    })
    .estimated_item_size(px(56.))
    .flex_1()
    .min_h(px(0.))
}

pub(super) fn filter(
    browser: Browser,
    visible: Memo<Vec<usize>>,
    server: bool,
) -> impl IntoElement {
    controls::name_field(
        browser.query.get_untracked(),
        if server {
            "filter-remote"
        } else {
            "filter-local"
        },
        if server {
            tr("Find in remote folder", "筛选远端文件夹")
        } else {
            tr("Find in local folder", "筛选本机文件夹")
        },
        move |s| {
            browser.selection.set(None);
            browser.query.set(s.to_owned());
        },
        move || {
            if !browser.blocked()
                && visible.with(Vec::len) == 1
                && let Some(entry) = browser.entry(visible, 0)
            {
                browser.activate(entry);
            }
        },
    )
}

fn detail(entry: &DirEntry) -> String {
    let mut label = match entry.entry_type {
        EntryType::Directory => tr("Folder", "文件夹").to_owned(),
        EntryType::File => entry.formatted_size(),
        EntryType::Symlink => tr("Symbolic link", "符号链接").to_owned(),
        EntryType::Unknown => tr("Unknown type", "类型未知").to_owned(),
        EntryType::Other => tr("Other", "其他").to_owned(),
    };
    if let Some(mode) = entry.permissions {
        label.push_str(&format!("  ·  {}", mode.to_string_unix()));
    }
    label
}

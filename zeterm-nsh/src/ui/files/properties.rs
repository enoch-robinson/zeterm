//! Display the listing snapshot, without opening a remote file or following links.
use super::tr;
use nsh_base::theme;
use nsh_core::prelude::*;
use zeterm_ssh::{DirEntry, EntryType};

pub(super) fn property(label: &'static str, value: String) -> impl IntoElement {
    view()
        .gap_1()
        .child(
            text(label)
                .text_xs()
                .text_color(|| theme().muted_foreground),
        )
        .child(text(value).text_sm().text_color(|| theme().foreground))
}

pub(super) fn properties(file: DirEntry) -> impl IntoElement {
    let kind = match file.entry_type {
        EntryType::File => tr("File", "文件"),
        EntryType::Directory => tr("Folder", "文件夹"),
        EntryType::Symlink => tr("Symbolic link", "符号链接"),
        EntryType::Unknown => tr("Unknown type", "类型未知"),
        EntryType::Other => tr("Other", "其他"),
    };
    let mut content = view()
        .selectable(true)
        .p_2()
        .gap_3()
        .child(property(kind, file.path));
    if let Some(size) = file.size {
        content = content.child(property(
            tr("Size", "大小"),
            format!("{size} {}", tr("bytes", "字节")),
        ));
    }
    if let Some(mode) = file.permissions {
        content = content.child(property(
            tr("Permissions", "权限"),
            format!("{}  ·  {}", mode.to_string_unix(), mode.to_string_octal()),
        ));
    }
    if let Some(modified) = file.modified {
        content = content.child(property(
            tr("Modified", "修改时间"),
            zeterm_ssh::format_time(modified),
        ));
    }
    if let (Some(uid), Some(gid)) = (file.uid, file.gid) {
        content = content.child(property(
            tr("Owner / group", "所有者 / 组"),
            format!("UID {uid}  ·  GID {gid}"),
        ));
    }
    scroll().flex_1().min_h(px(0.)).child(content)
}

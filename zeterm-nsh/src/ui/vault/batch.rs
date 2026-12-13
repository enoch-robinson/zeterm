//! Only the current, unlocked directory can supply targets. Leaving review
//! destroys the passphrase; the worker applies one authenticated vault edit.
use super::{
    Change, Vault, controls,
    directory::Directory,
    hint,
    review::{Impact, ReviewRow, comparison, review_row},
    tr,
};
use nsh_base::theme;
use nsh_core::prelude::*;
use std::collections::BTreeSet;
use uuid::Uuid;
use zeroize::Zeroizing;
use zeterm_core::entities::catalog::{AssetError, HostEdit};

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Task {
    Favorites,
    Tags,
    Move,
}

fn describe(d: &Directory, id: Uuid, edit: &HostEdit) -> ReviewRow {
    let catalog = &d.catalog;
    let (Some(h), Ok(before)) = (catalog.hosts().get(&id), catalog.effective(id)) else {
        return ReviewRow::default();
    };
    let mut row = ReviewRow {
        title: format!(
            "{} · {}",
            h.name,
            super::hosts::endpoint(&h.address, before.port.0)
        ),
        ..Default::default()
    };
    match edit {
        HostEdit::Move(group) => {
            let path = |group: Option<Uuid>| {
                group
                    .map(|id| d.group_path(id))
                    .unwrap_or_else(|| tr("No group", "不分组").into())
            };
            let (mut from, mut to) = (path(h.group), path(*group));
            if from == to
                && let (Some(a), Some(b)) = (h.group, *group)
            {
                from.push_str(&format!(" · {a}"));
                to.push_str(&format!(" · {b}"));
            }
            row.route = Some(comparison(from, to));
            if let Ok(after) = catalog.resolve(id, h.settings, *group) {
                row.settings = Some(
                    Impact {
                        host: id,
                        before,
                        after,
                    }
                    .comparison(catalog, catalog),
                );
            }
        },
        HostEdit::Favorite(_) => {},
        HostEdit::Tag { value, add } => row
            .title
            .push_str(&format!("  ·  {} {value}", if *add { "+" } else { "−" })),
    }
    row
}

impl Vault {
    pub(super) fn batch_review(
        self,
        targets: BTreeSet<Uuid>,
        task: Task,
        back: impl Fn() + 'static,
    ) -> impl IntoElement {
        let total = targets.len();
        let title = match task {
            Task::Favorites => tr("Favorites", "收藏"),
            Task::Tags => tr("Edit tags", "修改标签"),
            Task::Move => tr("Move hosts", "移动主机"),
        };
        let add = signal(
            task != Task::Favorites
                || !self.directory.with_untracked(|d| {
                    targets
                        .iter()
                        .all(|id| d.catalog.hosts().get(id).is_some_and(|h| h.favorite))
                }),
        );
        let targets = stored(targets);
        let group = signal(None);
        let tag = signal(String::new());
        let edit = move || match task {
            Task::Move => HostEdit::Move(group.get()),
            Task::Favorites => HostEdit::Favorite(add.get()),
            Task::Tags => HostEdit::Tag {
                value: tag.with(|s| s.trim().to_owned()),
                add: add.get(),
            },
        };
        let affected = computed(move || {
            let edit = edit();
            self.directory
                .with(|d| targets.with(|ids| edit.affected(&d.catalog, ids)))
        });
        let count = move || affected.with(|r| r.as_ref().map_or(0, Vec::len));

        let header = view()
            .flex_row()
            .items_center()
            .gap_2()
            .child(
                text(format!("{title} · {total}"))
                    .flex_1()
                    .text_base()
                    .font_weight(FontWeight::MEDIUM),
            )
            .child(controls::actions::compact(
                "batch-back",
                tr("Back to selection", "返回多选"),
                back,
            ));
        let summary = text(move || {
            affected.with(|result| match result {
                Err(AssetError::Limit) => tr(
                    "A host would exceed 128 tags. Nothing will be saved.",
                    "有主机将超过 128 个标签，无法保存。",
                )
                .to_owned(),
                Err(AssetError::Invalid) if tag.with(String::is_empty) => tr(
                    "Enter a tag to preview the changes.",
                    "输入标签即可预览变化。",
                )
                .into(),
                Err(AssetError::Invalid) => tr(
                    "Enter one tag without commas, up to 1,024 bytes.",
                    "请输入一个不含逗号的标签，最多 1,024 字节。",
                )
                .to_owned(),
                Err(_) => tr(
                    "Host or group unavailable. Select again.",
                    "主机或组不可用，请重新选择。",
                )
                .to_owned(),
                Ok(ids) if ids.is_empty() => tr("No changes", "没有需要修改的主机").to_owned(),
                Ok(ids) => format!(
                    "{}: {} / {total}",
                    tr("Affected hosts", "受影响的主机"),
                    ids.len()
                ),
            })
        })
        .text_sm()
        .text_color(|| theme().muted_foreground)
        .accessibility_live_region(|| nsh_core::LiveRegion::Polite);
        let change = move |on: &'static str, off: &'static str| {
            controls::select_field(
                "batch-action",
                tr("Change", "修改内容"),
                vec![(true, on.into()), (false, off.into())],
                move || add.get(),
                move |v| add.set(v),
                |v| if v { "add".into() } else { "remove".into() },
            )
        };
        let fields = match task {
            Task::Move => view().child(controls::choice(
                "batch-group",
                tr("Destination", "目标组"),
                self.group_options(),
                group,
            )),
            Task::Favorites => view().child(change(
                tr("Add to favorites", "加入收藏"),
                tr("Remove from favorites", "取消收藏"),
            )),
            Task::Tags => view()
                .gap_2()
                .child(change(
                    tr("Add tag", "添加标签"),
                    tr("Remove tag", "移除标签"),
                ))
                .child(controls::field(
                    "batch-tag",
                    tr("One tag · case-sensitive", "单个标签 · 区分大小写"),
                    false,
                    true,
                    String::new(),
                    move |s| tag.set(s.into()),
                    || {},
                )),
        };
        view()
            .gap_2()
            .child(header)
            .child(fields)
            .child(summary)
            .child(when(
                move || count() > 0,
                move || self.batch_confirmation(targets, affected, edit),
            ))
    }

    fn batch_confirmation(
        self,
        targets: Stored<BTreeSet<Uuid>>,
        affected: Memo<Result<Vec<Uuid>, AssetError>>,
        edit: impl Fn() -> HostEdit + Copy + 'static,
    ) -> impl IntoElement {
        let count = move || affected.with(|r| r.as_ref().map_or(0, Vec::len));
        let ids = move || affected.with(|r| r.as_ref().cloned().unwrap_or_default());
        let row = move |id| self.directory.with(|d| describe(d, id, &edit()));
        // Small reviews share the page scroll. Only long batches need a nested list.
        let changes = view()
            .child(when(
                move || count() <= 4,
                move || {
                    each(
                        ids,
                        |id| *id,
                        move |item, _| review_row(move || row(item.get())),
                    )
                },
            ))
            .child(when(
                move || count() > 4,
                move || {
                    list(count, move |at| {
                        review_row(move || {
                            affected.with(|result| {
                                result
                                    .as_ref()
                                    .ok()
                                    .and_then(|ids| ids.get(at.index()).copied())
                                    .map(row)
                                    .unwrap_or_default()
                            })
                        })
                    })
                    .keys(ids)
                    .estimated_item_size(px(80.))
                    .h(|| px(window().height.0 * 0.36))
                },
            ));
        let pass = stored(Zeroizing::new(String::new()));
        let empty = signal(true);
        let save = move || {
            if count() > 0 && !empty.get_untracked() {
                self.save_change(Change::Batch(edit(), targets.get()), pass);
            }
        };
        view()
            .gap_1()
            .child(changes)
            .child(hint(tr(
                "Saving encrypts the vault again. Set up keychain unlock again afterward.",
                "保存会重新加密保险库，之后需重新设置钥匙串解锁。",
            )))
            .child(controls::field(
                "batch-pass",
                tr("Vault passphrase", "保险库口令"),
                true,
                false,
                String::new(),
                move |s| {
                    empty.set(s.is_empty());
                    pass.replace(Zeroizing::new(s.to_owned()));
                },
                || {},
            ))
            .child(controls::action(
                "batch-save",
                || tr("Apply changes", "应用修改"),
                || controls::ActionStyle::Primary,
                move || count() == 0 || empty.get(),
                save,
            ))
    }
}

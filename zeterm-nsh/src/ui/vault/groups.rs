use super::{
    Change, Page, Vault, hint,
    review::{Impact, ReviewRow, review_row},
    secret,
    worker::Notice,
};
use crate::ui::controls::{self, ActionStyle, choice, field, secondary, tr};
use nsh_base::theme;
use nsh_core::prelude::*;
use uuid::Uuid;
use zeroize::Zeroizing;
use zeterm_core::entities::catalog::{AssetError, Catalog, Group, Settings, Source};

#[derive(Clone, Copy)]
struct Draft {
    name: Signal<String>,
    parent: Signal<Option<Uuid>>,
    port: Signal<String>,
    identity: Signal<Option<Uuid>>,
}

impl Draft {
    fn read(self) -> Result<Group, &'static str> {
        let raw = self.port.get();
        let port = match raw.trim() {
            "" => None,
            value => Some(value.parse().map_err(|_| {
                tr(
                    "Enter a port from 1 to 65535 or leave it blank.",
                    "请输入 1 至 65535 的端口号，或留空继承。",
                )
            })?),
        };
        Ok(Group {
            name: self.name.get().trim().to_owned(),
            parent: self.parent.get(),
            settings: Settings {
                port,
                identity: self.identity.get(),
            },
        })
    }
}

fn problem(error: AssetError) -> &'static str {
    match error {
        AssetError::Cycle => tr(
            "A group cannot move into itself or a subgroup.",
            "不能将组移入自身或其子组。",
        ),
        AssetError::Limit => tr(
            "Check the group count and the 64-level nesting limit.",
            "请检查组数量和嵌套层级，最多支持 64 层。",
        ),
        AssetError::Missing => tr(
            "Group or identity unavailable. Reopen the group list.",
            "组或身份不可用，请重新打开组列表。",
        ),
        AssetError::Invalid => tr("Enter a valid group name.", "请输入有效的组名称。"),
        AssetError::InUse => tr(
            "Move hosts and subgroups out before removing this group.",
            "此组正在使用中，请先移出主机和子组再删除。",
        ),
    }
}

#[derive(PartialEq)]
struct Preview {
    name: String,
    rows: Vec<Impact>,
}

fn changes(current: &Catalog, next: &Catalog, id: Uuid) -> Result<Vec<Impact>, AssetError> {
    let mut rows = Vec::new();
    let Some(original) = current.groups().get(&id) else {
        return Ok(rows);
    };
    let group = next.groups().get(&id).ok_or(AssetError::Missing)?;
    let renamed = original.name != group.name;
    let moved = original.parent != group.parent || original.settings != group.settings;
    if !renamed && !moved {
        return Ok(rows);
    }
    for &host in current.hosts().keys() {
        let before = current.effective(host)?;
        let after = if moved { next.effective(host)? } else { before };
        // A source can change without changing the port or identity value.
        let uses_name = before.port.1 == Source::Group(id)
            || before
                .identity
                .is_some_and(|(_, source)| source == Source::Group(id));
        if before != after || (renamed && uses_name) {
            rows.push(Impact {
                host,
                before,
                after,
            });
        }
    }
    rows.sort_by_key(|row| (&current.hosts()[&row.host].name, row.host));
    Ok(rows)
}

impl Vault {
    pub(super) fn group_editor(
        self,
        id: Option<Uuid>,
        parent: Option<Uuid>,
        viewport: ElementRef,
    ) -> impl IntoElement {
        let key = id.unwrap_or_else(Uuid::new_v4);
        // One isolated working copy per editor. save_group rolls back rejected moves.
        let mut next = self.directory.with_untracked(|d| d.catalog.clone());
        let original = next.groups().get(&key).cloned();
        let saved = stored(
            original
                .as_ref()
                .map(|g| format!("{} · {key}", g.name))
                .unwrap_or_default(),
        );
        let removable = id.is_some() && next.remove_group(key).is_ok();
        let next = stored(next);
        let draft = Draft {
            name: signal(
                original
                    .as_ref()
                    .map(|g| g.name.clone())
                    .unwrap_or_default(),
            ),
            parent: signal(original.as_ref().and_then(|g| g.parent).or(parent)),
            port: signal(
                original
                    .as_ref()
                    .and_then(|g| g.settings.port)
                    .map(|p| p.to_string())
                    .unwrap_or_default(),
            ),
            identity: signal(original.as_ref().and_then(|g| g.settings.identity)),
        };
        let missing = id.is_some() && original.is_none();
        let preview = computed(move || {
            if missing {
                return Err(problem(AssetError::Missing));
            }
            let group = draft.read()?;
            next.with(|catalog| {
                catalog.save_group(key, group).map_err(problem)?;
                let rows = self
                    .directory
                    .with(|d| changes(&d.catalog, catalog, key).map_err(problem))?;
                Ok(Preview {
                    name: catalog.groups()[&key].name.clone(),
                    rows,
                })
            })
        });
        let confirm = signal(false);
        let pass = stored(Zeroizing::new(String::new()));
        let submit = move || {
            if confirm.get_untracked() && removable {
                self.save_change(Change::RemoveGroup(key), pass);
            } else if preview.with_untracked(Result::is_ok)
                && let Some(group) = next.with(|c| c.groups().get(&key).cloned())
            {
                self.save_change(Change::Group(key, group), pass);
            }
        };
        view()
            .gap_3()
            .child(when(
                move || !confirm.get(),
                move || {
                    view()
                        .gap_2()
                        .child(field(
                            "group-name",
                            tr("Group name", "组名称"),
                            false,
                            true,
                            draft.name.get_untracked(),
                            move |s| draft.name.set(s.into()),
                            || {},
                        ))
                        .child(choice(
                            "group-parent",
                            tr("Parent group", "父组"),
                            self.group_options(),
                            draft.parent,
                        ))
                        .child(field(
                            "group-port",
                            tr("SSH port · blank to inherit", "SSH 端口 · 留空继承"),
                            false,
                            false,
                            draft.port.get_untracked(),
                            move |s| draft.port.set(s.into()),
                            || {},
                        ))
                        .child(choice(
                            "group-identity",
                            tr("Identity", "身份"),
                            self.identity_options(),
                            draft.identity,
                        ))
                        .child(when(
                            move || {
                                preview.with(Result::is_err)
                                    && (id.is_some() || !draft.name.get().is_empty())
                            },
                            move || {
                                text(move || {
                                    preview.with(|r| r.as_ref().err().copied().unwrap_or_default())
                                })
                                .text_sm()
                                .text_color(|| theme().destructive)
                            },
                        ))
                        .when(id.is_some(), move |v| {
                            v.child(self.group_impact(preview, next))
                        })
                },
            ))
            .child(when(
                move || confirm.get(),
                move || {
                    text(move || format!("{} {}?", tr("Remove group", "移除组"), saved.get()))
                        .text_base()
                        .text_color(|| theme().foreground)
                },
            ))
            .child(hint(tr(
                "Saving encrypts the vault again. Set up keychain unlock again afterward.",
                "保存会重新加密保险库，之后需重新设置钥匙串解锁。",
            )))
            .child(secret(
                self,
                "group-pass",
                tr("Vault passphrase", "保险库口令"),
                pass,
                || {},
            ))
            .child(controls::action(
                "group-save",
                move || {
                    if confirm.get() {
                        tr("Confirm removal", "确认移除")
                    } else {
                        tr("Save group", "保存组")
                    }
                },
                move || {
                    if confirm.get() {
                        ActionStyle::Danger
                    } else {
                        ActionStyle::Primary
                    }
                },
                move || !confirm.get() && preview.with(Result::is_err),
                submit,
            ))
            .when(id.is_some() && !missing && !removable, |v| {
                v.child(hint(problem(AssetError::InUse)))
            })
            .child(
                view()
                    .flex_row()
                    .justify_between()
                    .child(secondary(
                        "group-cancel",
                        tr("Cancel", "取消"),
                        move || self.navigate(Page::Groups, viewport),
                    ))
                    .when(removable, move |v| {
                        v.child(when(
                            move || !confirm.get(),
                            move || {
                                secondary(
                                    "group-remove",
                                    tr("Remove group", "移除组"),
                                    move || {
                                        self.error(Notice::None);
                                        confirm.set(true);
                                        viewport.scroll_to(Default::default(), false);
                                    },
                                )
                            },
                        ))
                    }),
            )
    }

    fn group_impact(
        self,
        preview: Memo<Result<Preview, &'static str>>,
        next: Stored<Catalog>,
    ) -> impl IntoElement {
        let count = move || preview.with(|r| r.as_ref().map_or(0, |p| p.rows.len()));
        view()
            .gap_1()
            .child(when(
                move || preview.with(Result::is_ok),
                move || {
                    text(move || format!("{}: {}", tr("Affected hosts", "受影响的主机"), count()))
                        .text_sm()
                        .text_color(|| theme().foreground)
                },
            ))
            .child(when(
                move || count() > 0,
                move || {
                    list(count, move |at| {
                        review_row(move || {
                            preview.with(|result| {
                                let Some(row) =
                                    result.as_ref().ok().and_then(|p| p.rows.get(at.index()))
                                else {
                                    return ReviewRow::default();
                                };
                                self.directory.with(|d| {
                                    let Some(host) = d.catalog.hosts().get(&row.host) else {
                                        return ReviewRow::default();
                                    };
                                    ReviewRow {
                                        title: format!(
                                            "{} · {}",
                                            host.name,
                                            super::hosts::endpoint(
                                                &host.address,
                                                row.before.port.0
                                            )
                                        ),
                                        route: None,
                                        settings: Some(
                                            next.with(|c| row.comparison(&d.catalog, c)),
                                        ),
                                    }
                                })
                            })
                        })
                    })
                    .keys(move || {
                        preview.with(|result| {
                            result
                                .iter()
                                .flat_map(|p| &p.rows)
                                .map(|r| r.host)
                                .collect::<Vec<_>>()
                        })
                    })
                    .estimated_item_size(px(88.0))
                    .h(move || {
                        px(
                            (88.0 * nsh_core::element::font_scale() * count().min(3) as f32)
                                .min(window().height.0 * 0.4),
                        )
                    })
                },
            ))
    }
}

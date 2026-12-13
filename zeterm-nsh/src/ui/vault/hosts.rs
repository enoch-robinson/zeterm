//! Projection for the desktop. Private notes and credentials stay off the UI thread.
use super::batch::Task;
use std::{collections::BTreeSet, num::NonZeroU16};
use uuid::Uuid;
use zeterm_core::entities::catalog::Settings;

#[derive(Clone, Copy, PartialEq)]
enum Mode {
    Browse,
    Select,
    Review(Task),
}

#[derive(Clone, Default, PartialEq)]
pub struct Entry {
    pub id: Option<Uuid>,
    pub name: String,
    pub address: String,
    pub port: Option<NonZeroU16>,
    pub group: Option<Uuid>,
    pub identity: Option<Uuid>,
    pub favorite: bool,
    pub tags: Vec<String>,
    pub effective_port: u16,
}

impl Entry {
    pub(super) fn duplicate(mut self, suffix: &str) -> Self {
        self.id = None;
        self.favorite = false;
        self.name.push_str(suffix);
        self
    }

    fn matches(&self, query: &str) -> bool {
        if let Some(tag) = query.strip_prefix('#').filter(|v| !v.is_empty()) {
            return self.tags.iter().any(|v| v.to_lowercase() == tag);
        }
        query.is_empty()
            || self.name.to_lowercase().contains(query)
            || self.address.to_lowercase().contains(query)
            || (query.contains(':') && self.endpoint().to_lowercase() == query)
            || self.tags.iter().any(|v| v.to_lowercase().contains(query))
    }

    pub(super) fn endpoint(&self) -> String {
        endpoint(&self.address, self.effective_port)
    }
}

pub(super) fn endpoint(address: &str, port: u16) -> String {
    if address.contains(':') && !address.starts_with('[') {
        format!("[{address}]:{port}")
    } else {
        format!("{address}:{port}")
    }
}

use super::{Change, Page, Vault, hint, primary, worker::Notice};
use crate::ui::{
    controls::{self, ActionStyle, field, secondary, tr},
    icon::Icon,
};
use nsh_base::theme;
use nsh_core::element::ImageSrc;
use nsh_core::prelude::*;
use zeroize::Zeroizing;

fn first_host() -> impl IntoElement {
    // Two rack units on a short network branch, ready for another endpoint.
    const RACK: &str = r#"<svg viewBox="0 0 112 64" fill="none" stroke="currentColor"
        stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round">
        <path opacity=".45" d="M15 48h10q5 0 5-5v-1q0-5 5-5h3M80 21h7q5 0 5-5v-2"/>
        <circle cx="12" cy="48" r="3"/><circle cx="92" cy="11" r="3"/>
        <rect x="38" y="10" width="42" height="17" rx="4" fill="currentColor" fill-opacity=".06"/>
        <path d="M80 35q0-4-4-4H42q-4 0-4 4v9q0 4 4 4h24"/>
        <path d="M46 18.5h5M46 39.5h5M66 18.5h.5m5 0h.5" stroke-width="2.5"/>
        <circle cx="80" cy="48" r="10" fill="currentColor" fill-opacity=".1"/>
        <path d="M76 48h8m-4-4v8"/>
    </svg>"#;
    view()
        .items_center()
        .gap_2()
        .py_2()
        .child(
            svg(ImageSrc::svg_markup(RACK))
                .w(px(112.0))
                .h(px(64.0))
                .accessible(false)
                .text_color(|| theme().accent),
        )
        .child(
            text(tr("No hosts in this vault", "此保险库尚无主机"))
                .text_base()
                .text_center()
                .text_color(|| theme().foreground),
        )
        .child(
            text(tr(
                "Start with a host name and address.",
                "先为第一台主机填写名称和地址。",
            ))
            .text_sm()
            .text_center()
            .text_color(|| theme().muted_foreground),
        )
}

#[derive(Clone, Copy)]
pub(super) struct HostFilters {
    branch: Signal<Option<(Uuid, BTreeSet<Uuid>)>>,
    query: Signal<String>,
    favorites: Signal<bool>,
    reverse: Signal<bool>,
}

impl HostFilters {
    pub(super) fn browse(self, id: Uuid, ids: BTreeSet<Uuid>) {
        self.query.set(String::new());
        self.favorites.set(false);
        self.branch.set(Some((id, ids)));
    }
    pub(super) fn new() -> Self {
        Self {
            branch: signal(None),
            query: signal(String::new()),
            favorites: signal(false),
            reverse: signal(false),
        }
    }
}

impl Vault {
    pub(super) fn hosts(
        self,
        viewport: ElementRef,
        embedded: bool,
        filters: HostFilters,
    ) -> impl IntoElement {
        let HostFilters {
            branch,
            query,
            favorites,
            reverse,
        } = filters;
        let selected = signal(None::<Entry>);
        let mode = signal(Mode::Browse);
        let multi = move || mode.get() != Mode::Browse;
        let picked = controls::selection::Selection::new();
        let reviewing = move || matches!(mode.get(), Mode::Review(_));
        effect(move || {
            if favorites.get()
                && selected.with_untracked(|s| s.as_ref().is_some_and(|e| !e.favorite))
            {
                selected.set(None);
            }
        });
        let matches = computed(move || {
            let q = query.with(|s| s.trim().to_lowercase());
            let only_favorites = favorites.get();
            let descending = reverse.get();
            let groups = q
                .strip_prefix('@')
                .filter(|name| !name.is_empty())
                .map(|name| {
                    self.directory.with(|d| {
                        d.catalog
                            .groups()
                            .keys()
                            .copied()
                            .filter(|&id| d.group_path(id).to_lowercase().contains(name))
                            .collect::<std::collections::BTreeSet<_>>()
                    })
                });
            branch.with(|scope| {
                self.entries.with(|entries| {
                    let mut ids: Vec<_> = entries
                        .iter()
                        .enumerate()
                        .filter(|(_, h)| {
                            scope
                                .as_ref()
                                .is_none_or(|(_, ids)| h.group.is_some_and(|id| ids.contains(&id)))
                                && (!only_favorites || h.favorite)
                                && match &groups {
                                    Some(ids) => h.group.is_some_and(|id| ids.contains(&id)),
                                    None => h.matches(&q),
                                }
                        })
                        .map(|(i, _)| i)
                        .collect();
                    if descending {
                        ids.reverse();
                    }
                    ids
                })
            })
        });
        let edit = move |entry| {
            self.draft.set(entry);
            self.navigate(Page::Editor, viewport);
        };
        let add = move || {
            edit(Entry {
                group: branch.with_untracked(|scope| scope.as_ref().map(|(id, _)| *id)),
                ..Entry::default()
            })
        };
        let empty = self.entries.with_untracked(Vec::is_empty);
        let directory = view()
            .style_when(reviewing, |s| s.hidden())
            .gap_3()
            .child(when(
                move || branch.with(Option::is_some),
                move || {
                    let path = branch.with_untracked(|scope| {
                        scope
                            .as_ref()
                            .map(|(id, _)| self.directory.with_untracked(|d| d.group_path(*id)))
                            .unwrap_or_default()
                    });
                    view()
                        .flex_row()
                        .items_center()
                        .gap_2()
                        .child(controls::icon_action(
                            tr("Back to groups", "返回主机组"),
                            Icon::Back.view(),
                            || false,
                            move || self.navigate(Page::Groups, viewport),
                        ))
                        .child(
                            text(path)
                                .flex_1()
                                .text_sm()
                                .font_weight(FontWeight::MEDIUM),
                        )
                        .child(controls::icon_action(
                            tr("Add host here", "在此组添加主机"),
                            Icon::Plus.view(),
                            || false,
                            add,
                        ))
                        .child(controls::actions::compact(
                            "clear-branch",
                            tr("All hosts", "全部主机"),
                            move || {
                                selected.set(None);
                                picked.clear();
                                branch.set(None);
                            },
                        ))
                },
            ))
            .child(field(
                "host-search",
                tr(
                    "Search hosts, @group or #exact tag",
                    "搜索主机、@主机组 或 #精确标签",
                ),
                false,
                true,
                query.get_untracked(),
                move |s| {
                    selected.set(None);
                    picked.clear();
                    query.set(s.to_owned());
                },
                move || {
                    if empty {
                        add();
                    }
                },
            ))
            .when(empty, |v| v.child(first_host()))
            .child(when(multi, move || {
                let start = move |task| {
                    viewport.scroll_to(Default::default(), false);
                    mode.set(Mode::Review(task));
                };
                let disabled = move || picked.len() == 0;
                picked
                    .toolbar(
                        "host-review",
                        matches,
                        move || matches.with(Vec::len),
                        move || {
                            picked.clear();
                            mode.set(Mode::Browse);
                        },
                    )
                    .flex_wrap()
                    .child(controls::actions::secondary_when(
                        "host-favorite",
                        || tr("Favorites", "收藏"),
                        disabled,
                        move || start(Task::Favorites),
                    ))
                    .child(controls::actions::secondary_when(
                        "host-tag",
                        || tr("Tags", "标签"),
                        disabled,
                        move || start(Task::Tags),
                    ))
                    .child(controls::actions::secondary_when(
                        "host-move",
                        || tr("Move", "移动"),
                        disabled,
                        move || start(Task::Move),
                    ))
            }))
            .child(
                view()
                    .flex_row()
                    .items_center()
                    .flex_wrap()
                    .style_when(multi, |s| s.hidden())
                    .gap_2()
                    .when(!empty, |v| {
                        v.child(controls::tool(
                            "host-favorites",
                            move || tr("Favorites", "仅收藏"),
                            Icon::favorite(favorites),
                            favorites,
                        ))
                        .child(controls::tool(
                            "host-sort",
                            move || if reverse.get() { "Z–A" } else { "A–Z" },
                            Icon::Sort
                                .view()
                                .transition_transform()
                                .duration(controls::fast)
                                .rotate(move || {
                                    nsh_core::geometry::deg(if reverse.get() { 180.0 } else { 0.0 })
                                }),
                            reverse,
                        ))
                    })
                    .when(!embedded || empty, |v| {
                        v.child(view().flex_1().child(primary(
                            "host-add",
                            tr("Add host", "添加主机"),
                            add,
                        )))
                    })
                    .when(embedded && !empty, |v| {
                        v.child(controls::actions::compact(
                            "host-select",
                            tr("Select", "多选"),
                            move || {
                                selected.set(None);
                                mode.set(Mode::Select);
                            },
                        ))
                        .child(view().flex_1())
                        .child(
                            text(move || {
                                format!(
                                    "{} / {}",
                                    matches.with(Vec::len),
                                    self.entries.with(Vec::len)
                                )
                            })
                            .tabular_nums()
                            .text_sm()
                            .text_color(|| theme().muted_foreground),
                        )
                    }),
            )
            .child(when(
                move || !empty && matches.with(Vec::is_empty),
                move || {
                    if branch.with(Option::is_some)
                        && !favorites.get()
                        && query.with(String::is_empty)
                    {
                        return hint(tr(
                            "No hosts in this branch. Use + to add one.",
                            "此分支暂无主机。点击 + 添加。",
                        ))
                        .into_element();
                    }
                    hint(tr(
                        "No matches. Check your search and filters.",
                        "没有匹配的主机。请检查搜索内容和收藏筛选。",
                    ))
                    .into_element()
                },
            ))
            .child(when(
                move || !matches.with(Vec::is_empty),
                move || {
                    list(
                        move || matches.with(Vec::len),
                        move |at| {
                            let index = move || matches.with(|ids| ids.get(at.index()).copied());
                            let row = move || {
                                matches.with(|ids| {
                                    ids.get(at.index()).and_then(|&i| {
                                        self.entries.with(|items| items.get(i).cloned())
                                    })
                                })
                            };
                            view()
                                .flex_row()
                                .items_center()
                                .gap_1()
                                .child(view().flex_1().min_w(px(0.0)).child(
                                    controls::selectable_row(
                                        None,
                                        Icon::favorite_when(
                                            move || row().is_some_and(|h| h.favorite),
                                            Icon::Hosts,
                                        ),
                                        move || row().map(|h| h.name).unwrap_or_default(),
                                        move || {
                                            row()
                                                .map(|h| {
                                                    let endpoint = h.endpoint();
                                                    if h.tags.is_empty() {
                                                        endpoint
                                                    } else {
                                                        format!(
                                                            "{endpoint} · {}",
                                                            h.tags.join(", ")
                                                        )
                                                    }
                                                })
                                                .unwrap_or_default()
                                        },
                                        move || {
                                            if multi() {
                                                return index().is_some_and(|i| picked.contains(i));
                                            }
                                            selected.with(|current| {
                                                current.as_ref().is_some_and(|h| {
                                                    h.id == row().and_then(|r| r.id)
                                                })
                                            })
                                        },
                                        move || {
                                            if multi() {
                                                if let Some(i) = index() {
                                                    picked.toggle(i);
                                                }
                                                return;
                                            }
                                            if let Some(entry) = row() {
                                                if embedded {
                                                    let active = selected.with_untracked(|s| {
                                                        s.as_ref().is_some_and(|h| h.id == entry.id)
                                                    });
                                                    selected.set((!active).then_some(entry));
                                                } else {
                                                    edit(entry)
                                                }
                                            }
                                        },
                                        move || {
                                            if multi() {
                                                tr("Selected", "已选")
                                            } else {
                                                tr("Details", "详情")
                                            }
                                        },
                                    ),
                                ))
                                .child(when(
                                    move || !multi(),
                                    move || {
                                        secondary("ssh-host", tr("Connect", "连接"), move || {
                                            if let Some(id) = row().and_then(|e| e.id) {
                                                self.navigate(Page::Connect(id), viewport);
                                            }
                                        })
                                    },
                                ))
                        },
                    )
                    .keys(move || {
                        matches.with(|ids| {
                            self.entries.with(|entries| {
                                ids.iter()
                                    .filter_map(|&i| entries.get(i)?.id)
                                    .collect::<Vec<_>>()
                            })
                        })
                    })
                    .estimated_item_size(px(56.0))
                    .h(move || {
                        let height = 20.0 + 36.0 * nsh_core::element::font_scale();
                        let max_rows = if embedded && selected.with(Option::is_none) {
                            8.0
                        } else {
                            5.0
                        };
                        let rows = (window().height.0 * 0.4 / height)
                            .floor()
                            .clamp(1.0, max_rows);
                        px(height * rows.min(matches.with(Vec::len) as f32))
                    })
                },
            ))
            .when(embedded, |v| {
                v.child(each(
                    move || selected.get().into_iter().collect::<Vec<_>>(),
                    |h| h.id,
                    move |item, _| {
                        self.inspect_host(item.get_untracked(), edit, move || selected.set(None))
                    },
                ))
            })
            .when(!embedded, |v| {
                v.child(secondary(
                    "hosts-back",
                    tr("Back to vault", "返回保险库"),
                    move || self.navigate(Page::Overview, viewport),
                ))
            });
        view().child(directory).child(when(reviewing, move || {
            let keys = picked.keys();
            let ids = self.entries.with_untracked(|entries| {
                keys.into_iter()
                    .map(|i| entries.get(i)?.id)
                    .collect::<Option<BTreeSet<_>>>()
                    .unwrap_or_default()
            });
            let Mode::Review(task) = mode.get_untracked() else {
                unreachable!("mounted only during review")
            };
            self.batch_review(ids, task, move || {
                mode.set(Mode::Select);
                viewport.scroll_to(Default::default(), false);
            })
        }))
    }

    pub(super) fn editor(self, viewport: ElementRef) -> impl IntoElement {
        use super::controls::field::Validation;

        fn text_error(value: &str) -> Option<&'static str> {
            if value.len() > 1024 {
                Some(tr(
                    "Use at most 1,024 bytes.",
                    "请将内容缩短至 1,024 字节以内。",
                ))
            } else if value.contains(char::is_control) {
                Some(tr("Remove control characters.", "请移除控制字符。"))
            } else {
                None
            }
        }

        fn split_tags(raw: &str) -> impl Iterator<Item = &str> {
            raw.split(',').map(str::trim).filter(|v| !v.is_empty())
        }

        let original = self.draft.get_untracked();
        // A failed save may have left a renamed draft. Confirm deletion
        // against the persisted object rather than its unsaved fields.
        let saved = self.entries.with_untracked(|entries| {
            original.id.and_then(|id| {
                entries
                    .iter()
                    .find(|h| h.id == Some(id))
                    .map(|h| format!("{} · {}", h.name, h.endpoint()))
            })
        });
        let existing = saved.is_some();
        let saved = stored(saved.unwrap_or_default());
        let confirm = signal(false);
        let pass = stored(Zeroizing::new(String::new()));
        let group = signal(original.group);
        let identity = signal(original.identity);
        let host_id = original.id.unwrap_or_else(Uuid::new_v4);
        let favorite = signal(original.favorite);
        let name = signal(original.name);
        let address = signal(original.address);
        let port = signal(original.port.map(|p| p.to_string()).unwrap_or_default());
        let original_tags = stored(original.tags.join(", "));
        let tags = signal(original_tags.get());
        let name_check = Validation::new(move || {
            name.with(|raw| {
                let value = raw.trim();
                if value.is_empty() {
                    Some(tr("Enter a host name.", "请输入主机名称。"))
                } else {
                    text_error(value)
                }
            })
        });
        let address_check = Validation::new(move || {
            address.with(|raw| {
                let value = raw.trim();
                if value.is_empty() {
                    Some(tr("Enter a host address.", "请输入主机地址。"))
                } else if value.contains(char::is_whitespace) {
                    Some(tr(
                        "Remove spaces from the address.",
                        "请移除地址中的空格。",
                    ))
                } else {
                    text_error(value)
                }
            })
        });
        let port_check = Validation::new(move || {
            port.with(|raw| {
                let value = raw.trim();
                (!value.is_empty() && value.parse::<NonZeroU16>().is_err())
                    .then(|| tr("Port must be 1–65535", "端口范围为 1–65535"))
            })
        });
        let tags_check = Validation::new(move || {
            tags.with(|raw| {
                if original_tags.with(|original| original == raw) {
                    return None;
                }
                if split_tags(raw).take(129).count() > 128 {
                    return Some(tr("Use at most 128 tags.", "最多可添加 128 个标签。"));
                }
                split_tags(raw).find_map(text_error)
            })
        });
        let pass_empty = signal(true);
        let pass_check = Validation::new(move || {
            pass_empty
                .get()
                .then(|| tr("Enter the vault passphrase.", "请输入保险库口令。"))
        });
        let submit = move || {
            if !confirm.get_untracked()
                && !Validation::check(&[name_check, address_check, port_check, tags_check])
            {
                return;
            }
            if !Validation::check(&[pass_check]) {
                return;
            }
            let mut item = self.draft.get_untracked();
            let change = if confirm.get_untracked() {
                let Some(id) = item.id else { return };
                Change::Remove(id)
            } else {
                item.favorite = favorite.get_untracked();
                item.group = group.get_untracked();
                item.identity = identity.get_untracked();
                item.name = name.get_untracked().trim().to_owned();
                item.address = address.get_untracked().trim().to_owned();
                let raw = port.get_untracked();
                item.port = raw.trim().parse().ok();
                if tags.get_untracked() != original_tags.get() {
                    item.tags = split_tags(&tags.get_untracked())
                        .map(String::from)
                        .collect();
                }
                self.draft.set(item.clone());
                Change::Save(item)
            };
            self.save_change(change, pass);
        };
        let edit_field = move |check: Validation, id, label, value: Signal<String>, focus| {
            check.input(
                id,
                label,
                false,
                focus,
                value.get_untracked(),
                move |s| value.set(s.into()),
                || {},
            )
        };
        view()
            .gap_3()
            .child(when(
                move || !confirm.get(),
                move || {
                    view()
                        .gap_2()
                        .child(
                            view()
                                .flex_row()
                                .items_end()
                                .gap_2()
                                .child(view().flex_1().min_w(px(0.)).child(edit_field(
                                    name_check,
                                    "host-name",
                                    tr("Host name", "主机名称"),
                                    name,
                                    true,
                                )))
                                .child(controls::tool(
                                    "host-favorite",
                                    move || tr("Favorite", "收藏"),
                                    Icon::favorite(favorite),
                                    favorite,
                                )),
                        )
                        .child(edit_field(
                            address_check,
                            "host-address",
                            tr("Address", "地址"),
                            address,
                            false,
                        ))
                        .child(edit_field(
                            port_check,
                            "host-port",
                            tr("SSH port · blank to inherit", "SSH 端口 · 留空继承"),
                            port,
                            false,
                        ))
                        .child(edit_field(
                            tags_check,
                            "host-tags",
                            tr("Tags · comma separated", "标签 · 逗号分隔"),
                            tags,
                            false,
                        ))
                        .when(
                            self.directory
                                .with_untracked(|d| !d.catalog.groups().is_empty()),
                            move |v| {
                                v.child(controls::choice(
                                    "host-group",
                                    tr("Group", "组"),
                                    self.group_options(),
                                    group,
                                ))
                            },
                        )
                        .when(
                            self.directory
                                .with_untracked(|d| !d.catalog.identities().is_empty()),
                            move |v| {
                                v.child(controls::choice(
                                    "host-identity",
                                    tr("Identity", "身份"),
                                    self.identity_options(),
                                    identity,
                                ))
                            },
                        )
                        .child(
                            text(move || {
                                let raw = port.get();
                                let parsed = raw.trim().parse().ok();
                                if !port_check.valid() {
                                    return String::new();
                                }
                                self.directory.with(|d| {
                                    d.catalog
                                        .resolve(
                                            host_id,
                                            Settings {
                                                port: parsed,
                                                identity: identity.get(),
                                            },
                                            group.get(),
                                        )
                                        .map(|e| super::directory::describe(&d.catalog, e))
                                        .unwrap_or_default()
                                })
                            })
                            .text_sm()
                            .text_color(|| theme().muted_foreground),
                        )
                },
            ))
            .child(when(
                move || confirm.get(),
                move || {
                    text(move || format!("{} {}?", tr("Remove", "移除"), saved.get()))
                        .text_base()
                        .text_color(|| theme().foreground)
                },
            ))
            .child(hint(tr(
                "Saving encrypts the vault again. Set up keychain unlock again afterward.",
                "保存会重新加密保险库，之后需重新设置钥匙串解锁。",
            )))
            .child(pass_check.input(
                "host-pass",
                tr("Vault passphrase", "保险库口令"),
                true,
                false,
                String::new(),
                move |s| {
                    pass.replace(Zeroizing::new(s.into()));
                    pass_empty.set(s.is_empty());
                    if matches!(
                        self.status.get_untracked().notice,
                        Notice::Short | Notice::Mismatch | Notice::Incorrect
                    ) {
                        self.error(Notice::None);
                    }
                },
                || {},
            ))
            .child(controls::action(
                "host-save",
                move || {
                    if confirm.get() {
                        tr("Confirm removal", "确认移除")
                    } else {
                        tr("Save host", "保存主机")
                    }
                },
                move || {
                    if confirm.get() {
                        ActionStyle::Danger
                    } else {
                        ActionStyle::Primary
                    }
                },
                || false,
                submit,
            ))
            .child(
                view()
                    .flex_row()
                    .justify_between()
                    .child(secondary(
                        "host-cancel",
                        tr("Cancel", "取消"),
                        move || {
                            self.draft.set(Entry::default());
                            self.navigate(Page::Hosts, viewport)
                        },
                    ))
                    .when(existing, move |v| {
                        v.child(when(
                            move || !confirm.get(),
                            move || {
                                secondary(
                                    "host-remove",
                                    tr("Remove host", "移除主机"),
                                    move || {
                                        self.error(Notice::None);
                                        confirm.set(true);
                                        viewport.scroll_to(Default::default(), false)
                                    },
                                )
                            },
                        ))
                    }),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::vault::directory::Directory;
    use zeterm_core::entities::catalog::{Catalog, Group, Host};
    use zeterm_storage::vault::Vault as LocalVault;

    #[test]
    fn duplicate_keeps_inheritance_without_replacing_or_copying_private_notes() {
        let group = Uuid::new_v4();
        let original = Uuid::new_v4();
        let mut catalog = Catalog::default();
        catalog
            .save_group(
                group,
                Group {
                    name: "Lab".into(),
                    parent: None,
                    settings: Settings {
                        port: NonZeroU16::new(2222),
                        identity: None,
                    },
                },
            )
            .unwrap();
        catalog
            .save_host(
                original,
                Host {
                    name: "Build".into(),
                    address: "::1".into(),
                    settings: Settings::default(),
                    group: Some(group),
                    favorite: true,
                    tags: vec!["ci".into()],
                    private_note: "synthetic".into(),
                },
            )
            .unwrap();
        let mut vault = LocalVault::default();
        vault.set_catalog(catalog.clone()).unwrap();
        let source = Directory::new(catalog, vec![]).entries().pop().unwrap();
        assert!(source.matches("[::1]:2222"));
        Change::Save(source.duplicate(" (copy)"))
            .apply(&mut vault)
            .unwrap();
        let catalog = vault.catalog();
        assert_eq!(catalog.hosts().len(), 2);
        assert_eq!(catalog.hosts()[&original].private_note, "synthetic");
        let (&id, copy) = catalog
            .hosts()
            .iter()
            .find(|(id, _)| **id != original)
            .unwrap();
        assert!(copy.private_note.is_empty() && !copy.favorite);
        assert_eq!(copy.tags, ["ci"]);
        assert_eq!(copy.settings.port, None);
        assert_eq!(catalog.effective(id).unwrap().port.0, 2222);
    }
}

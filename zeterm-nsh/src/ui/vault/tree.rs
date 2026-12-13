//! The validated catalog limits depth to 64. Preorder makes each branch a
//! contiguous range, even when two paths have exactly the same display name.
use super::{Page, Vault, directory::references, hint, hosts::HostFilters, primary};
use crate::ui::{
    controls::{self, secondary, tr},
    icon::Icon,
};
use nsh_core::prelude::*;
use std::collections::{BTreeMap, BTreeSet};
use uuid::Uuid;
use zeterm_core::entities::catalog::Catalog;

#[derive(Clone, Copy)]
struct Row {
    id: Uuid,
    depth: usize,
    children: usize,
    ambiguous: bool,
    hosts: usize,
    end: usize,
}

impl Row {
    fn summary(self, vault: Vault) -> String {
        let count =
            |n: usize, one: &str, many: &str| format!("{n} {}", if n == 1 { one } else { many });
        let mut parts = Vec::new();
        if self.hosts > 0 {
            parts.push(count(
                self.hosts,
                tr("host", "台主机"),
                tr("hosts", "台主机"),
            ));
        }
        if self.children > 0 {
            parts.push(count(
                self.children,
                tr("subgroup", "个子组"),
                tr("subgroups", "个子组"),
            ));
        }
        if parts.is_empty() {
            parts.push(tr("Empty group", "空组").to_owned());
        }
        if self.depth > 0 {
            parts.push(vault.directory.with(|d| d.group_path(self.id)));
        }
        parts.join(" · ")
    }
}

#[derive(Default)]
struct Tree {
    rows: Vec<Row>,
}

impl Tree {
    fn new(catalog: &Catalog) -> Self {
        let mut children = BTreeMap::<Option<Uuid>, Vec<Uuid>>::new();
        for (&id, group) in catalog.groups() {
            children.entry(group.parent).or_default().push(id);
        }
        for siblings in children.values_mut() {
            siblings.sort_by_key(|id| (&catalog.groups()[id].name, *id));
        }
        let mut counts = BTreeMap::<Uuid, usize>::new();
        for group in catalog.hosts().values().filter_map(|host| host.group) {
            *counts.entry(group).or_default() += 1;
        }
        let mut tree = Self::default();
        for &root in children.get(&None).into_iter().flatten() {
            tree.append(root, 0, &children, &counts);
        }
        let mut seen = BTreeMap::new();
        for i in 0..tree.rows.len() {
            let g = &catalog.groups()[&tree.rows[i].id];
            if let Some(other) = seen.insert((g.parent, &g.name), i) {
                tree.rows[i].ambiguous = true;
                tree.rows[other].ambiguous = true;
            }
        }
        tree
    }

    fn append(
        &mut self,
        id: Uuid,
        depth: usize,
        children: &BTreeMap<Option<Uuid>, Vec<Uuid>>,
        counts: &BTreeMap<Uuid, usize>,
    ) -> usize {
        let index = self.rows.len();
        let descendants = children.get(&Some(id)).map_or(&[][..], Vec::as_slice);
        self.rows.push(Row {
            id,
            depth,
            children: descendants.len(),
            ambiguous: false,
            hosts: 0,
            end: 0,
        });
        let mut total = counts.get(&id).copied().unwrap_or_default();
        for &child in descendants {
            total += self.append(child, depth + 1, children, counts);
        }
        self.rows[index].end = self.rows.len();
        self.rows[index].hosts = total;
        total
    }

    fn visible(&self, closed: &BTreeSet<Uuid>) -> Vec<usize> {
        let mut visible = Vec::new();
        let mut index = 0;
        while let Some(row) = self.rows.get(index) {
            visible.push(index);
            index = if closed.contains(&row.id) {
                row.end
            } else {
                index + 1
            };
        }
        visible
    }

    fn branch(&self, index: usize) -> BTreeSet<Uuid> {
        self.rows[index..self.rows[index].end]
            .iter()
            .map(|r| r.id)
            .collect()
    }
}

impl Vault {
    pub(super) fn groups(
        self,
        viewport: ElementRef,
        filters: HostFilters,
        closed: Signal<BTreeSet<Uuid>>,
        embedded: bool,
    ) -> impl IntoElement {
        let tree = self.directory.with_untracked(|d| Tree::new(&d.catalog));
        let empty = tree.rows.is_empty();
        let refs = stored(references(
            tree.rows.iter().filter(|r| r.ambiguous).map(|r| r.id),
        ));
        let tree = stored(tree);
        let visible = computed(move || closed.with(|ids| tree.with(|t| t.visible(ids))));
        view()
            .gap_3()
            .when(empty, |v| {
                v.child(hint(tr(
                    "Add a group to share a port or identity across hosts.",
                    "添加组，让多台主机共用端口或身份。",
                )))
            })
            .child(primary(
                "group-add",
                tr("Add group", "添加组"),
                move || self.navigate(Page::NewGroup(None), viewport),
            ))
            .when(!empty, move |v| {
                v.child(
                    list(
                        move || visible.with(Vec::len),
                        move |at| {
                            let index = move || visible.with(|rows| rows.get(at.index()).copied());
                            let row = move || index().map(|i| tree.with(|t| t.rows[i]));
                            let name = move || {
                                self.directory.with(|d| {
                                    row()
                                        .and_then(|r| d.catalog.groups().get(&r.id))
                                        .map(|g| g.name.clone())
                                        .unwrap_or_default()
                                })
                            };
                            let expanded = move || {
                                row().is_some_and(|r| closed.with(|ids| !ids.contains(&r.id)))
                            };
                            let toggle = move || {
                                if let Some(r) = row() {
                                    closed.update(|ids| {
                                        if !ids.remove(&r.id) {
                                            ids.insert(r.id);
                                        }
                                    });
                                }
                            };
                            let browse = move || {
                                if let Some(i) = index() {
                                    let (id, ids) = tree.with(|t| (t.rows[i].id, t.branch(i)));
                                    filters.browse(id, ids);
                                    self.navigate(Page::Hosts, viewport);
                                }
                            };
                            let edit = move || {
                                if let Some(r) = row() {
                                    self.navigate(Page::Group(r.id), viewport);
                                }
                            };
                            view()
                                .flex_row()
                                .items_center()
                                .pl(move || px(16. * row().map_or(0, |r| r.depth.min(4)) as f32))
                                .child(view().w(px(36.)).child(when(
                                    move || row().is_some_and(|r| r.children > 0),
                                    move || controls::actions::disclosure(name, expanded, toggle),
                                )))
                                .child(view().flex_1().min_w(px(0.)).child(controls::detail_row(
                                    None,
                                    Icon::Group.view(),
                                    move || match row().filter(|r| r.ambiguous) {
                                        Some(r) => format!(
                                            "{} · {}",
                                            refs.with(|labels| labels[&r.id].clone()),
                                            name()
                                        ),
                                        None => name(),
                                    },
                                    move || {
                                        let Some(r) = row() else { return String::new() };
                                        r.summary(self)
                                    },
                                    || false,
                                    browse,
                                )))
                                .child(controls::icon_action(
                                    tr("Add subgroup", "添加子组"),
                                    Icon::Plus.view(),
                                    || false,
                                    move || {
                                        if let Some(r) = row() {
                                            self.navigate(Page::NewGroup(Some(r.id)), viewport);
                                        }
                                    },
                                ))
                                .child(controls::icon_action(
                                    tr("Edit group", "编辑组"),
                                    Icon::Edit.view(),
                                    || false,
                                    edit,
                                ))
                        },
                    )
                    .keys(move || {
                        visible.with(|rows| {
                            tree.with(|t| rows.iter().map(|&i| t.rows[i].id).collect::<Vec<_>>())
                        })
                    })
                    .estimated_item_size(px(56.))
                    .h(move || {
                        let height = 20. + 36. * nsh_core::element::font_scale();
                        let rows = (window().height.0 * 0.45 / height).floor().clamp(1., 8.);
                        px(height * rows.min(visible.with(Vec::len) as f32))
                    }),
                )
            })
            .when(!embedded, |v| {
                v.child(secondary(
                    "groups-back",
                    tr("Back to vault", "返回保险库"),
                    move || self.navigate(Page::Overview, viewport),
                ))
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use zeterm_core::entities::catalog::{Group, Host};

    #[test]
    fn same_named_branches_keep_distinct_members_and_nested_fold_state() {
        let mut catalog = Catalog::default();
        let [a, b, c, d, e] = [1, 2, 3, 4, 5].map(Uuid::from_u128);
        for (id, parent, name) in [
            (a, None, "West"),
            (b, None, "West"),
            (c, Some(a), "Lab"),
            (d, Some(b), "Lab"),
            (e, Some(c), "QA"),
        ] {
            catalog
                .save_group(
                    id,
                    Group {
                        name: name.into(),
                        parent,
                        settings: Default::default(),
                    },
                )
                .unwrap();
        }
        for (i, group) in [Some(a), Some(e), Some(d), None].into_iter().enumerate() {
            catalog
                .save_host(
                    Uuid::new_v4(),
                    Host {
                        name: format!("node-{i}"),
                        address: "node.invalid".into(),
                        group,
                        settings: Default::default(),
                        tags: vec![],
                        favorite: false,
                        private_note: String::new(),
                    },
                )
                .unwrap();
        }
        let tree = Tree::new(&catalog);
        assert_eq!(tree.branch(0), BTreeSet::from([a, c, e]));
        assert_eq!(tree.branch(3), BTreeSet::from([b, d]));
        assert!(tree.rows[0].ambiguous && tree.rows[3].ambiguous);
        assert!(!tree.rows[1].ambiguous);
        assert_eq!(tree.rows[0].hosts, 2);
        assert_eq!(tree.rows[3].hosts, 1);
        let mut closed = BTreeSet::from([a, c]);
        assert_eq!(tree.visible(&closed), [0, 3, 4]);
        closed.remove(&a);
        assert_eq!(tree.visible(&closed), [0, 1, 3, 4]);
    }
}

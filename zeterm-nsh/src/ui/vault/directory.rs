//! Display metadata shared by host, identity and group editors.
use super::{Vault, hosts::Entry, tr};
use std::collections::{BTreeMap, BTreeSet};
use uuid::Uuid;
use zeterm_core::entities::catalog::{Catalog, Credential, Effective, Source};

#[derive(Clone, Default)]
pub(super) struct Directory {
    pub catalog: Catalog,
    pub credentials: Vec<Uuid>,
}

impl Directory {
    pub fn new(catalog: Catalog, mut credentials: Vec<Uuid>) -> Self {
        let keys: BTreeSet<_> = catalog
            .identities()
            .values()
            .filter_map(|i| match i.credential {
                Credential::PrivateKey(id) => Some(id),
                _ => None,
            })
            .collect();
        credentials.retain(|id| !keys.contains(id));
        Self {
            catalog,
            credentials,
        }
    }

    // Catalog validation guarantees an acyclic, depth-bounded hierarchy.
    pub(super) fn group_path(&self, id: Uuid) -> String {
        let mut path = Vec::new();
        let mut next = Some(id);
        while let Some(group) = next.and_then(|key| self.catalog.groups().get(&key)) {
            path.push(group.name.as_str());
            next = group.parent;
        }
        path.reverse();
        path.join(" / ")
    }

    pub fn entries(&self) -> Vec<Entry> {
        let mut rows: Vec<_> = self
            .catalog
            .hosts()
            .iter()
            .map(|(&id, h)| Entry {
                id: Some(id),
                name: h.name.clone(),
                address: h.address.clone(),
                port: h.settings.port,
                identity: h.settings.identity,
                group: h.group,
                effective_port: self.catalog.effective(id).map(|v| v.port.0).unwrap_or(22),
                favorite: h.favorite,
                tags: h.tags.clone(),
            })
            .collect();
        rows.sort_by(|a, b| a.name.cmp(&b.name).then(a.id.cmp(&b.id)));
        rows
    }
}

// Use a compact reference in dense rows. Expand colliding suffixes rather
// than presenting different credentials as the same choice.
pub(super) fn references(ids: impl Iterator<Item = Uuid>) -> BTreeMap<Uuid, String> {
    let mut labels = BTreeMap::new();
    let mut seen = BTreeMap::new();
    for id in ids {
        let suffix = id.as_u128() as u32;
        if let Some(first) = seen.insert(suffix, id) {
            labels.insert(first, first.to_string());
            labels.insert(id, id.to_string());
        } else {
            labels.insert(id, format!("{suffix:08x}"));
        }
    }
    labels
}

fn options(empty: &str, mut items: Vec<(Uuid, String)>) -> Vec<(Option<Uuid>, String)> {
    items.sort_by(|a, b| a.1.cmp(&b.1).then(a.0.cmp(&b.0)));
    let refs = references(items.iter().map(|item| item.0));
    let mut result = vec![(None, empty.to_owned())];
    for (index, (id, label)) in items.iter().enumerate() {
        let duplicate = (index > 0 && items[index - 1].1 == *label)
            || items.get(index + 1).is_some_and(|next| next.1 == *label);
        result.push((
            Some(*id),
            if duplicate {
                format!("{} · {label}", refs[id])
            } else {
                label.clone()
            },
        ));
    }
    result
}

impl Vault {
    pub(super) fn group_options(self) -> Vec<(Option<Uuid>, String)> {
        self.directory.with_untracked(|d| {
            options(
                tr("No group", "不分组"),
                d.catalog
                    .groups()
                    .iter()
                    .map(|(&id, _)| (id, d.group_path(id)))
                    .collect(),
            )
        })
    }
    pub(super) fn identity_options(self) -> Vec<(Option<Uuid>, String)> {
        self.directory.with_untracked(|d| {
            options(
                tr("Inherit", "继承"),
                d.catalog
                    .identities()
                    .iter()
                    .map(|(&id, i)| (id, format!("{} · {}", i.name, i.username)))
                    .collect(),
            )
        })
    }
}

pub(super) fn describe(catalog: &Catalog, effective: Effective) -> String {
    let [port, identity] = describe_fields(catalog, effective);
    format!("{} {port} · {identity}", tr("Port", "端口"))
}

pub(super) fn describe_fields(catalog: &Catalog, effective: Effective) -> [String; 2] {
    let source = |origin| match origin {
        Source::Global => tr("Global", "全局").to_owned(),
        Source::Host(_) => tr("Host", "主机").to_owned(),
        Source::Group(id) => catalog
            .groups()
            .get(&id)
            .map(|g| format!("{} {}", tr("Group", "组"), g.name))
            .unwrap_or_default(),
    };
    let identity = effective
        .identity
        .and_then(|(id, origin)| {
            catalog
                .identities()
                .get(&id)
                .map(|i| format!("{} · {} ({})", i.name, i.username, source(origin)))
        })
        .unwrap_or_else(|| tr("No identity", "未设置身份").into());
    [
        format!("{} ({})", effective.port.0, source(effective.port.1)),
        identity,
    ]
}

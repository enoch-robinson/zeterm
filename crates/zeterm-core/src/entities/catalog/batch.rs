//! A batch changes a single property across an explicit set of host IDs.
//! Validation runs before mutation, including the tag limit on every target.
use super::{AssetError, Catalog, Result, valid};
use std::collections::BTreeSet;
use uuid::Uuid;

#[derive(Clone, PartialEq, Eq)]
pub enum HostEdit {
    Move(Option<Uuid>),
    Favorite(bool),
    Tag { value: String, add: bool },
}

impl HostEdit {
    /// Skip no-ops. The same preflight runs on the public directory for review
    /// and on the authenticated catalog immediately before commit.
    pub fn affected(&self, catalog: &Catalog, targets: &BTreeSet<Uuid>) -> Result<Vec<Uuid>> {
        if targets.is_empty() {
            return Err(AssetError::Invalid);
        }
        match self {
            Self::Move(Some(id)) if !catalog.groups.contains_key(id) => {
                return Err(AssetError::Missing);
            },
            Self::Tag { value, .. }
                if !valid(value) || value.trim() != value || value.contains(',') =>
            {
                return Err(AssetError::Invalid);
            },
            _ => {},
        }
        let mut changed = Vec::new();
        for &id in targets {
            let host = catalog.hosts.get(&id).ok_or(AssetError::Missing)?;
            let different = match self {
                Self::Move(group) => host.group != *group,
                Self::Favorite(on) => host.favorite != *on,
                Self::Tag { value, add } => {
                    let present = host.tags.contains(value);
                    if *add && !present && host.tags.len() >= 128 {
                        return Err(AssetError::Limit);
                    }
                    *add != present
                },
            };
            if different {
                changed.push(id);
            }
        }
        Ok(changed)
    }

    pub fn apply(&self, catalog: &mut Catalog, targets: &BTreeSet<Uuid>) -> Result<usize> {
        let changed = self.affected(catalog, targets)?;
        for id in &changed {
            let host = catalog
                .hosts
                .get_mut(id)
                .expect("preflight checked all targets");
            match self {
                Self::Move(group) => host.group = *group,
                Self::Favorite(on) => host.favorite = *on,
                Self::Tag { value, add: true } => host.tags.push(value.clone()),
                Self::Tag { value, add: false } => host.tags.retain(|tag| tag != value),
            }
        }
        Ok(changed.len())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::entities::catalog::{Group, Host, Settings};
    use std::num::NonZeroU16;

    #[test]
    fn batch_is_atomic_and_preserves_notes_and_explicit_overrides() {
        let [a, b, group] = [1, 2, 3].map(Uuid::from_u128);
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
        for id in [a, b] {
            catalog
                .save_host(
                    id,
                    Host {
                        name: "Same".into(),
                        address: "node.invalid".into(),
                        group: None,
                        settings: Settings {
                            port: if id == b { NonZeroU16::new(2223) } else { None },
                            identity: None,
                        },
                        favorite: id == a,
                        private_note: "private".into(),
                        tags: if id == b {
                            (0..128).map(|i| i.to_string()).collect()
                        } else {
                            vec![]
                        },
                    },
                )
                .unwrap();
        }
        let ids = BTreeSet::from([a, b]);
        let tag = HostEdit::Tag {
            value: "prod".into(),
            add: true,
        };
        assert_eq!(tag.apply(&mut catalog, &ids), Err(AssetError::Limit));
        assert!(catalog.hosts[&a].tags.is_empty());
        assert_eq!(
            HostEdit::Move(None).apply(&mut catalog, &BTreeSet::from([a, group])),
            Err(AssetError::Missing)
        );
        assert_eq!(
            HostEdit::Favorite(true).affected(&catalog, &ids).unwrap(),
            [b]
        );
        assert_eq!(HostEdit::Favorite(true).apply(&mut catalog, &ids), Ok(1));
        assert_eq!(
            HostEdit::Tag {
                value: "1".into(),
                add: false
            }
            .apply(&mut catalog, &ids),
            Ok(1)
        );
        assert_eq!(tag.apply(&mut catalog, &ids), Ok(2));
        assert_eq!(tag.apply(&mut catalog, &ids), Ok(0));
        HostEdit::Move(Some(group))
            .apply(&mut catalog, &ids)
            .unwrap();
        assert_eq!(catalog.effective(a).unwrap().port.0, 2222);
        assert_eq!(catalog.effective(b).unwrap().port.0, 2223);
        assert_eq!(catalog.hosts[&b].private_note, "private");
        assert_eq!(catalog.hosts[&b].tags.len(), 128);
    }
}

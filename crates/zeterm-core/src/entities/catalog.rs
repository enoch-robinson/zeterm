//! One vault's asset graph. Names are presentation only; references always use IDs.
use std::{collections::BTreeMap, num::NonZeroU16};

mod batch;
pub use batch::HostEdit;

use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum AssetError {
    #[error("unknown asset")]
    Missing,
    #[error("group cannot contain itself")]
    Cycle,
    #[error("asset is referenced")]
    InUse,
    #[error("invalid asset")]
    Invalid,
    #[error("asset limit exceeded")]
    Limit,
}

type Result<T> = std::result::Result<T, AssetError>;
const MAX_ITEMS: usize = 10_000;
const MAX_DEPTH: usize = 64;

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Credential {
    Agent,
    Password(Uuid),
    PrivateKey(Uuid),
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Identity {
    pub name: String,
    pub username: String,
    pub credential: Credential,
}

#[derive(Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Settings {
    pub port: Option<NonZeroU16>,
    pub identity: Option<Uuid>,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Group {
    pub name: String,
    pub parent: Option<Uuid>,
    pub settings: Settings,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Host {
    pub name: String,
    pub address: String,
    pub group: Option<Uuid>,
    pub settings: Settings,
    pub tags: Vec<String>,
    pub favorite: bool,
    pub private_note: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    Global,
    Group(Uuid),
    Host(Uuid),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Effective {
    pub port: (u16, Source),
    pub identity: Option<(Uuid, Source)>,
}

#[derive(Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Records {
    pub defaults: Settings,
    pub groups: Vec<(Uuid, Group)>,
    pub hosts: Vec<(Uuid, Host)>,
    pub identities: Vec<(Uuid, Identity)>,
}

#[derive(Clone, Default)]
pub struct Catalog {
    defaults: Settings,
    groups: BTreeMap<Uuid, Group>,
    hosts: BTreeMap<Uuid, Host>,
    identities: BTreeMap<Uuid, Identity>,
}

fn valid(value: &str) -> bool {
    !value.trim().is_empty() && value.len() <= 1024 && !value.contains(char::is_control)
}

fn insert<T>(map: &mut BTreeMap<Uuid, T>, id: Uuid, value: T) -> Result<()> {
    if id.is_nil() {
        return Err(AssetError::Invalid);
    }
    if map.len() >= MAX_ITEMS && !map.contains_key(&id) {
        return Err(AssetError::Limit);
    }
    map.insert(id, value);
    Ok(())
}

impl Catalog {
    /// Keep private notes out of the desktop list and preview models.
    pub fn directory(&self) -> Self {
        let hosts = self
            .hosts
            .iter()
            .map(|(&id, h)| {
                (
                    id,
                    Host {
                        name: h.name.clone(),
                        address: h.address.clone(),
                        group: h.group,
                        settings: h.settings,
                        tags: h.tags.clone(),
                        favorite: h.favorite,
                        private_note: String::new(),
                    },
                )
            })
            .collect();
        Self {
            defaults: self.defaults,
            groups: self.groups.clone(),
            identities: self.identities.clone(),
            hosts,
        }
    }

    pub fn records(&self) -> Records {
        Records {
            defaults: self.defaults,
            groups: self.groups.iter().map(|(&k, v)| (k, v.clone())).collect(),
            hosts: self.hosts.iter().map(|(&k, v)| (k, v.clone())).collect(),
            identities: self
                .identities
                .iter()
                .map(|(&k, v)| (k, v.clone()))
                .collect(),
        }
    }

    pub fn is_empty(&self) -> bool {
        self.defaults == Settings::default()
            && self.groups.is_empty()
            && self.hosts.is_empty()
            && self.identities.is_empty()
    }

    pub fn hosts(&self) -> &BTreeMap<Uuid, Host> {
        &self.hosts
    }
    pub fn groups(&self) -> &BTreeMap<Uuid, Group> {
        &self.groups
    }
    pub fn identities(&self) -> &BTreeMap<Uuid, Identity> {
        &self.identities
    }

    pub fn set_defaults(&mut self, settings: Settings) -> Result<()> {
        self.check_identity(settings)?;
        self.defaults = settings;
        Ok(())
    }

    fn check_identity(&self, settings: Settings) -> Result<()> {
        if settings
            .identity
            .is_some_and(|id| !self.identities.contains_key(&id))
        {
            return Err(AssetError::Missing);
        }
        Ok(())
    }

    pub fn save_identity(&mut self, id: Uuid, identity: Identity) -> Result<()> {
        if !valid(&identity.name) || !valid(&identity.username) {
            return Err(AssetError::Invalid);
        }
        insert(&mut self.identities, id, identity)
    }

    pub fn identity_uses(&self, id: Uuid) -> Vec<Source> {
        let mut uses = Vec::new();
        if self.defaults.identity == Some(id) {
            uses.push(Source::Global);
        }
        for (&key, group) in &self.groups {
            if group.settings.identity == Some(id) {
                uses.push(Source::Group(key));
            }
        }
        for (&key, host) in &self.hosts {
            if host.settings.identity == Some(id) {
                uses.push(Source::Host(key));
            }
        }
        uses
    }

    pub fn remove_identity(&mut self, id: Uuid) -> Result<()> {
        if !self.identity_uses(id).is_empty() {
            return Err(AssetError::InUse);
        }
        self.identities.remove(&id).ok_or(AssetError::Missing)?;
        Ok(())
    }

    // Check all paths after a move: a valid parent might put descendants over the limit.
    fn check_tree(&self) -> Result<()> {
        for (&id, group) in &self.groups {
            let mut parent = group.parent;
            let mut depth = 1;
            while let Some(key) = parent {
                if key == id {
                    return Err(AssetError::Cycle);
                }
                depth += 1;
                if depth > MAX_DEPTH {
                    return Err(AssetError::Limit);
                }
                parent = self.groups.get(&key).ok_or(AssetError::Missing)?.parent;
            }
        }
        Ok(())
    }

    fn put_group(&mut self, id: Uuid, group: Group) -> Result<()> {
        if !valid(&group.name) {
            return Err(AssetError::Invalid);
        }
        self.check_identity(group.settings)?;
        insert(&mut self.groups, id, group)
    }

    pub fn save_group(&mut self, id: Uuid, group: Group) -> Result<()> {
        let old = self.groups.get(&id).cloned();
        self.put_group(id, group)?;
        if let Err(error) = self.check_tree() {
            if let Some(previous) = old {
                self.groups.insert(id, previous);
            } else {
                self.groups.remove(&id);
            }
            return Err(error);
        }
        Ok(())
    }

    pub fn remove_group(&mut self, id: Uuid) -> Result<()> {
        if self.groups.values().any(|g| g.parent == Some(id))
            || self.hosts.values().any(|h| h.group == Some(id))
        {
            return Err(AssetError::InUse);
        }
        self.groups.remove(&id).ok_or(AssetError::Missing)?;
        Ok(())
    }

    pub fn save_host(&mut self, id: Uuid, host: Host) -> Result<()> {
        if !valid(&host.name)
            || !valid(&host.address)
            || host.address.contains(char::is_whitespace)
            || host.tags.len() > 128
            || host.tags.iter().any(|t| !valid(t))
            || host.private_note.len() > 65536
        {
            return Err(AssetError::Invalid);
        }
        self.check_identity(host.settings)?;
        if host.group.is_some_and(|g| !self.groups.contains_key(&g)) {
            return Err(AssetError::Missing);
        }
        insert(&mut self.hosts, id, host)
    }

    pub fn remove_host(&mut self, id: Uuid) -> Result<()> {
        self.hosts.remove(&id).ok_or(AssetError::Missing)?;
        Ok(())
    }

    pub fn effective(&self, id: Uuid) -> Result<Effective> {
        let host = self.hosts.get(&id).ok_or(AssetError::Missing)?;
        self.resolve(id, host.settings, host.group)
    }

    /// Resolve a draft without installing it or cloning the asset graph.
    pub fn resolve(&self, id: Uuid, settings: Settings, group: Option<Uuid>) -> Result<Effective> {
        self.check_identity(settings)?;
        let mut port = None;
        let mut identity = None;
        let mut inherit = |settings: Settings, source| {
            port = port.or_else(|| settings.port.map(|p| (p.get(), source)));
            identity = identity.or_else(|| settings.identity.map(|key| (key, source)));
        };
        inherit(settings, Source::Host(id));
        let mut group = group;
        while let Some(key) = group {
            let parent = self.groups.get(&key).ok_or(AssetError::Missing)?;
            inherit(parent.settings, Source::Group(key));
            group = parent.parent;
        }
        inherit(self.defaults, Source::Global);
        Ok(Effective {
            port: port.unwrap_or((22, Source::Global)),
            identity,
        })
    }
}

impl TryFrom<Records> for Catalog {
    type Error = AssetError;

    fn try_from(records: Records) -> Result<Self> {
        let mut catalog = Self::default();
        for (id, identity) in records.identities {
            if catalog.identities.contains_key(&id) {
                return Err(AssetError::Invalid);
            }
            catalog.save_identity(id, identity)?;
        }
        catalog.set_defaults(records.defaults)?;
        for (id, group) in records.groups {
            if catalog.groups.contains_key(&id) {
                return Err(AssetError::Invalid);
            }
            catalog.put_group(id, group)?;
        }
        catalog.check_tree()?;
        for (id, host) in records.hosts {
            if catalog.hosts.contains_key(&id) {
                return Err(AssetError::Invalid);
            }
            catalog.save_host(id, host)?;
        }
        Ok(catalog)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn moving_a_subtree_recomputes_each_field_and_invalid_moves_roll_back() {
        let [a, b, child, x, y, user] = std::array::from_fn(|_| Uuid::new_v4());
        let mut catalog = Catalog::default();
        catalog
            .save_identity(
                user,
                Identity {
                    name: "ops".into(),
                    username: "operator".into(),
                    credential: Credential::Agent,
                },
            )
            .unwrap();
        let group = |parent, port, identity| Group {
            name: "same".into(),
            parent,
            settings: Settings {
                port: NonZeroU16::new(port),
                identity,
            },
        };
        catalog
            .save_group(a, group(None, 2222, Some(user)))
            .unwrap();
        catalog.save_group(b, group(None, 2223, None)).unwrap();
        catalog.save_group(child, group(Some(a), 0, None)).unwrap();
        for (id, port) in [(x, 0), (y, 2022)] {
            catalog
                .save_host(
                    id,
                    Host {
                        name: "same".into(),
                        address: "demo.invalid".into(),
                        group: Some(child),
                        settings: Settings {
                            port: NonZeroU16::new(port),
                            identity: None,
                        },
                        tags: vec![],
                        favorite: false,
                        private_note: String::new(),
                    },
                )
                .unwrap();
        }
        assert_eq!(catalog.identity_uses(user), [Source::Group(a)]);
        assert_eq!(catalog.remove_identity(user), Err(AssetError::InUse));
        assert_eq!(catalog.remove_group(child), Err(AssetError::InUse));
        assert_eq!(
            catalog.save_group(a, group(Some(child), 0, None)),
            Err(AssetError::Cycle)
        );
        assert_eq!(
            catalog.effective(x).unwrap(),
            Effective {
                port: (2222, Source::Group(a)),
                identity: Some((user, Source::Group(a)))
            }
        );
        assert_eq!(catalog.effective(y).unwrap().port, (2022, Source::Host(y)));
        catalog.save_group(child, group(Some(b), 0, None)).unwrap();
        assert_eq!(catalog.effective(x).unwrap().port, (2223, Source::Group(b)));
        assert_eq!(catalog.effective(y).unwrap().identity, None);
        catalog.remove_group(a).unwrap();
        catalog
            .set_defaults(Settings {
                identity: Some(user),
                port: None,
            })
            .unwrap();
        assert_eq!(
            catalog.effective(x).unwrap().identity,
            Some((user, Source::Global))
        );
        catalog.set_defaults(Settings::default()).unwrap();
        catalog.remove_identity(user).unwrap();
        assert_eq!(
            catalog.save_group(child, group(None, 0, Some(user))),
            Err(AssetError::Missing)
        );
        assert_eq!(catalog.effective(x).unwrap().port, (2223, Source::Group(b)));
    }

    #[test]
    fn unordered_records_reject_cycles_duplicate_ids_and_orphans() {
        let [a, b] = std::array::from_fn(|_| Uuid::new_v4());
        let group = |parent| Group {
            name: "node".into(),
            parent,
            settings: Settings::default(),
        };
        let load = |groups| {
            Catalog::try_from(Records {
                groups,
                ..Records::default()
            })
            .err()
        };
        assert_eq!(load(vec![(a, group(Some(b))), (b, group(None))]), None);
        assert_eq!(
            load(vec![(a, group(Some(b))), (b, group(Some(a)))]),
            Some(AssetError::Cycle)
        );
        assert_eq!(
            load(vec![(a, group(None)), (a, group(None))]),
            Some(AssetError::Invalid)
        );
        assert_eq!(load(vec![(a, group(Some(b)))]), Some(AssetError::Missing));
    }
}

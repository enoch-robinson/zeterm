//! Apply a single authenticated edit to the complete vault on the worker thread.
use super::hosts::Entry;
use std::collections::BTreeSet;
use uuid::Uuid;
use zeroize::Zeroizing;
use zeterm_core::entities::catalog::{Credential, Group, Host, HostEdit, Identity, Settings};
use zeterm_storage::vault::{Vault, VaultError};

pub enum Change {
    Group(Uuid, Group),
    RemoveGroup(Uuid),
    Identity(Uuid, Identity, Option<Zeroizing<String>>),
    RemoveIdentity(Uuid),
    Save(Entry),
    Batch(HostEdit, BTreeSet<Uuid>),
    Remove(Uuid),
}

impl Change {
    pub fn apply(self, vault: &mut Vault) -> Result<(), VaultError> {
        let mut catalog = vault.catalog().clone();
        match self {
            Self::Group(id, group) => catalog.save_group(id, group),
            Self::RemoveGroup(id) => catalog.remove_group(id),
            Self::Identity(id, identity, password) => {
                let prior = catalog.identities().get(&id).map(|item| item.credential);
                if matches!(prior, Some(Credential::PrivateKey(_)))
                    && prior != Some(identity.credential)
                {
                    return Err(VaultError::Invalid);
                }
                if let Credential::Password(key) = identity.credential
                    && catalog
                        .identities()
                        .values()
                        .any(|item| item.credential == Credential::PrivateKey(key))
                {
                    return Err(VaultError::Invalid);
                }
                if let Some(secret) = password {
                    let Credential::Password(key) = identity.credential else {
                        return Err(VaultError::Invalid);
                    };
                    if secret.is_empty() || vault.get(key).is_some() {
                        return Err(VaultError::Invalid);
                    }
                    vault.put(key, secret)?;
                }
                catalog.save_identity(id, identity)
            },
            Self::RemoveIdentity(id) => {
                // v2 stores the key type on its identity, not on the secret.
                if catalog
                    .identities()
                    .get(&id)
                    .is_some_and(|i| matches!(i.credential, Credential::PrivateKey(_)))
                {
                    return Err(VaultError::Invalid);
                }
                catalog.remove_identity(id)
            },
            Self::Remove(id) => catalog.remove_host(id),
            Self::Batch(edit, targets) => edit.apply(&mut catalog, &targets).map(|_| ()),
            Self::Save(entry) => {
                let mut host = match entry.id {
                    Some(id) => catalog
                        .hosts()
                        .get(&id)
                        .cloned()
                        .ok_or(VaultError::Invalid)?,
                    None => Host {
                        name: String::new(),
                        address: String::new(),
                        settings: Settings::default(),
                        group: None,
                        tags: vec![],
                        favorite: false,
                        private_note: String::new(),
                    },
                };
                host.name = entry.name;
                host.address = entry.address;
                host.group = entry.group;
                host.settings = Settings {
                    port: entry.port,
                    identity: entry.identity,
                };
                host.favorite = entry.favorite;
                host.tags = entry.tags;
                catalog.save_host(entry.id.unwrap_or_else(Uuid::new_v4), host)
            },
        }
        .map_err(|_| VaultError::Invalid)?;
        vault.set_catalog(catalog)
    }
}

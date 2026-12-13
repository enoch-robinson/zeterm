//! Portable local credential snapshots. All operations involving passphrases
//! or files are blocking: call them on a worker, never on the NSH thread.
pub mod migration;
mod session;

pub use session::VaultSession;
use std::{
    collections::BTreeMap,
    fs::File,
    io::{Read, Write},
    path::Path,
};

pub use age::secrecy::SecretString;
use age::{Decryptor, scrypt, secrecy::ExposeSecret};
use serde::{Deserialize, Serialize};
use tempfile::NamedTempFile;
use uuid::Uuid;
use zeroize::Zeroizing;
use zeterm_core::entities::catalog::{Catalog, Credential, Records};

const MAX_BYTES: usize = 16 * 1024 * 1024;
const MAX_ARCHIVE: usize = MAX_BYTES + 8192;
const MAX_ENTRIES: usize = 10_000;
const MAX_SECRET: usize = 128 * 1024;
const LOG_N: u8 = 17;

#[derive(Debug, thiserror::Error)]
pub enum VaultError {
    #[error("vault locked")]
    Locked,
    #[error("empty vault passphrase")]
    EmptyPassphrase,
    #[error("incorrect passphrase or invalid backup")]
    Invalid,
    #[error("vault limit exceeded")]
    Limit,
    #[error("encryption failed")]
    Encryption,
    #[error("backup destination already exists")]
    Exists,
    #[error("vault changed or busy")]
    Conflict,
    #[error("cannot access vault file")]
    Io,
}

type Result<T> = std::result::Result<T, VaultError>;

/// Identifiers are opaque references, not hostnames or usernames.
#[derive(Default)]
pub struct Vault {
    secrets: BTreeMap<Uuid, Zeroizing<String>>,
    catalog: Catalog,
}

/// The version and all record metadata are inside the authenticated payload.
/// Encode a list instead of an object to reject duplicate identifiers on import.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Snapshot<T> {
    zeterm_vault_version: u8,
    entries: T,
    #[serde(skip_serializing_if = "Option::is_none")]
    catalog: Option<Records>,
}

/// A locked vault contains ciphertext only. Neither type implements Debug.
pub struct LockedVault(Vec<u8>);

impl Vault {
    pub fn put(&mut self, id: Uuid, secret: Zeroizing<String>) -> Result<()> {
        if secret.len() > MAX_SECRET
            || (self.secrets.len() >= MAX_ENTRIES && !self.secrets.contains_key(&id))
        {
            return Err(VaultError::Limit);
        }
        self.secrets.insert(id, secret);
        Ok(())
    }

    pub fn get(&self, id: Uuid) -> Option<&str> {
        self.secrets.get(&id).map(|s| s.as_str())
    }

    pub fn catalog(&self) -> &Catalog {
        &self.catalog
    }

    /// Install a staged graph only if all local secret references resolve.
    pub fn set_catalog(&mut self, catalog: Catalog) -> Result<()> {
        if catalog
            .identities()
            .values()
            .any(|identity| match identity.credential {
                Credential::Agent => false,
                Credential::Password(id) | Credential::PrivateKey(id) => {
                    !self.secrets.contains_key(&id)
                },
            })
        {
            return Err(VaultError::Invalid);
        }
        self.catalog = catalog;
        Ok(())
    }

    pub fn remove(&mut self, id: Uuid) -> bool {
        if self.catalog.identities().values().any(|identity| {
            matches!(identity.credential,
                Credential::Password(key) | Credential::PrivateKey(key) if key == id
            )
        }) {
            return false;
        }
        self.secrets.remove(&id).is_some()
    }

    /// Seal before discarding the live state; a failed save must leave it usable.
    pub fn seal(&self, passphrase: SecretString) -> Result<LockedVault> {
        check_passphrase(&passphrase)?;
        let snapshot = Snapshot {
            zeterm_vault_version: if self.catalog.is_empty() { 1 } else { 2 },
            catalog: (!self.catalog.is_empty()).then(|| self.catalog.records()),
            entries: self.secrets.iter().collect::<Vec<_>>(),
        };
        // Size the secret buffer before writing so it never reallocates.
        let mut count = Counter(0);
        serde_json::to_writer(&mut count, &snapshot).map_err(|_| VaultError::Limit)?;
        let mut plain = Zeroizing::new(Vec::with_capacity(count.0));
        serde_json::to_writer(&mut *plain, &snapshot).map_err(|_| VaultError::Encryption)?;
        let mut recipient = scrypt::Recipient::new(passphrase);
        recipient.set_work_factor(LOG_N);
        age::encrypt(&recipient, &plain)
            .map(LockedVault)
            .map_err(|_| VaultError::Encryption)
    }

    pub fn lock(self) {
        drop(self);
    }
}

fn check_passphrase(passphrase: &SecretString) -> Result<()> {
    if passphrase.expose_secret().is_empty() {
        return Err(VaultError::EmptyPassphrase);
    }
    Ok(())
}

struct Counter(usize);

impl Write for Counter {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        self.0 += bytes.len();
        if self.0 > MAX_BYTES {
            return Err(std::io::ErrorKind::FileTooLarge.into());
        }
        Ok(bytes.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

impl LockedVault {
    /// Scope the keychain lookup to this exact ciphertext, never to a user
    /// supplied path or an unverified identifier in an imported archive.
    pub fn keychain_id(&self) -> Uuid {
        use sha2::{Digest, Sha256};
        let hash = Sha256::digest(&self.0);
        Uuid::from_bytes(hash[..16].try_into().unwrap())
    }

    /// Do not publish any record until age authenticates the final chunk.
    pub fn unlock(&self, passphrase: SecretString) -> Result<Vault> {
        check_passphrase(&passphrase)?;
        // The supported format has one short scrypt stanza. Bound header
        // parsing independently of the (much larger) payload limit.
        if !self.0.starts_with(b"age-encryption.org/v1\n-> scrypt ")
            || !self.0[..self.0.len().min(4096)]
                .windows(5)
                .any(|w| w == b"\n--- ")
        {
            return Err(VaultError::Invalid);
        }
        let stanza = self
            .0
            .split(|&byte| byte == b'\n')
            .nth(1)
            .ok_or(VaultError::Invalid)?;
        if stanza.rsplit(|&byte| byte == b' ').next() != Some(LOG_N.to_string().as_bytes()) {
            return Err(VaultError::Invalid);
        }
        let decryptor = Decryptor::new_buffered(&self.0[..]).map_err(|_| VaultError::Invalid)?;
        if !decryptor.is_scrypt() {
            return Err(VaultError::Invalid);
        }
        let mut identity = scrypt::Identity::new(passphrase);
        identity.set_max_work_factor(LOG_N);
        let mut reader = decryptor
            .decrypt(std::iter::once(&identity as _))
            .map_err(|_| VaultError::Invalid)?;
        let mut plain = Zeroizing::new(Vec::with_capacity(self.0.len()));
        reader
            .read_to_end(&mut plain)
            .map_err(|_| VaultError::Invalid)?;
        decode(&plain)
    }

    pub fn read(path: &Path) -> Result<Self> {
        let file = File::open(path).map_err(|_| VaultError::Io)?;
        let meta = file.metadata().map_err(|_| VaultError::Io)?;
        if !meta.is_file() || meta.len() > MAX_ARCHIVE as u64 {
            return Err(VaultError::Limit);
        }
        let mut bytes = Vec::new();
        file.take(MAX_ARCHIVE as u64 + 1)
            .read_to_end(&mut bytes)
            .map_err(|_| VaultError::Io)?;
        if bytes.len() > MAX_ARCHIVE {
            return Err(VaultError::Limit);
        }
        Ok(Self(bytes))
    }

    /// Authenticate the base snapshot before applying a local edit. Only the
    /// caller's explicit edit can change an existing vault; backup/restore
    /// never reach the replacement path.
    pub fn edit(
        &self,
        path: &Path,
        passphrase: SecretString,
        change: impl FnOnce(&mut Vault) -> Result<()>,
    ) -> Result<LockedVault> {
        let mut vault = self.unlock(passphrase.clone())?;
        change(&mut vault)?;
        let revision = vault.seal(passphrase)?;
        drop(vault);
        self.commit(path, &revision)?;
        Ok(revision)
    }

    fn commit(&self, path: &Path, revision: &LockedVault) -> Result<()> {
        use same_file::Handle;
        if !std::fs::symlink_metadata(path)
            .map_err(|_| VaultError::Io)?
            .is_file()
        {
            return Err(VaultError::Io);
        }
        let temp = stage_ciphertext(&revision.0, path)?;
        let current = File::options()
            .read(true)
            .write(true)
            .open(path)
            .map_err(|_| VaultError::Io)?;
        current.try_lock().map_err(|_| VaultError::Conflict)?;
        let locked = Handle::from_file(current).map_err(|_| VaultError::Io)?;
        let mut bytes = Vec::new();
        locked
            .as_file()
            .take(MAX_ARCHIVE as u64 + 1)
            .read_to_end(&mut bytes)
            .map_err(|_| VaultError::Io)?;
        // A previous writer may have replaced the path after we opened the
        // handle but before the lock was acquired.
        if bytes != self.0 || Handle::from_path(path).map_err(|_| VaultError::Io)? != locked {
            return Err(VaultError::Conflict);
        }
        temp.persist(path).map_err(|_| VaultError::Io)?;
        Ok(())
    }

    /// The only temporary file contains ciphertext. Never overwrite a backup.
    pub fn backup(&self, destination: &Path) -> Result<()> {
        write_ciphertext(&self.0, destination)
    }
}

fn stage_ciphertext(ciphertext: &[u8], destination: &Path) -> Result<NamedTempFile> {
    let parent = destination.parent().ok_or(VaultError::Io)?;
    let mut file = NamedTempFile::new_in(parent).map_err(|_| VaultError::Io)?;
    file.write_all(ciphertext).map_err(|_| VaultError::Io)?;
    file.as_file().sync_all().map_err(|_| VaultError::Io)?;
    Ok(file)
}

fn write_ciphertext(ciphertext: &[u8], destination: &Path) -> Result<()> {
    stage_ciphertext(ciphertext, destination)?
        .persist_noclobber(destination)
        .map_err(|e| match e.error.kind() {
            std::io::ErrorKind::AlreadyExists => VaultError::Exists,
            _ => VaultError::Io,
        })?;
    Ok(())
}

fn decode(plain: &[u8]) -> Result<Vault> {
    if plain.len() > MAX_BYTES {
        return Err(VaultError::Limit);
    }
    let snapshot: Snapshot<Vec<(Uuid, Zeroizing<String>)>> =
        serde_json::from_slice(plain).map_err(|_| VaultError::Invalid)?;
    let catalog = match (snapshot.zeterm_vault_version, snapshot.catalog) {
        (1, None) => Catalog::default(),
        (2, Some(records)) => Catalog::try_from(records).map_err(|_| VaultError::Invalid)?,
        _ => return Err(VaultError::Invalid),
    };
    let mut vault = Vault::default();
    for (id, secret) in snapshot.entries {
        if vault.secrets.contains_key(&id) {
            return Err(VaultError::Invalid);
        }
        vault.put(id, secret)?;
    }
    vault.set_catalog(catalog)?;
    Ok(vault)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encrypted_backup_never_overwrites_and_authenticates_the_last_chunk() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("backup.age");
        let pass = || SecretString::from("synthetic-only passphrase".to_owned());
        let mut vault = Vault::default();
        let id = Uuid::new_v4();
        let value = Zeroizing::new("synthetic-only credential".repeat(3000));
        vault.put(id, value.clone()).unwrap();
        let identity = Uuid::new_v4();
        let mut catalog = Catalog::default();
        catalog
            .save_identity(
                identity,
                zeterm_core::entities::catalog::Identity {
                    name: "synthetic-only identity".into(),
                    username: "operator".into(),
                    credential: Credential::Password(id),
                },
            )
            .unwrap();
        assert!(
            Vault::default()
                .set_catalog(Catalog::try_from(catalog.records()).unwrap())
                .is_err()
        );
        vault.set_catalog(catalog).unwrap();
        let archive = vault.seal(pass()).unwrap();
        vault.lock();
        archive.backup(&path).unwrap();
        let bytes = std::fs::read(&path).unwrap();
        for needle in ["synthetic-only", &id.to_string()] {
            assert!(!bytes.windows(needle.len()).any(|s| s == needle.as_bytes()));
        }
        assert!(matches!(
            LockedVault(vec![1]).backup(&path),
            Err(VaultError::Exists)
        ));
        assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 1);
        let mut restored = LockedVault::read(&path).unwrap();
        assert!(matches!(
            restored.unlock("incorrect".to_owned().into()),
            Err(VaultError::Invalid)
        ));
        let mut unlocked = restored.unlock(pass()).unwrap();
        assert!(unlocked.get(id) == Some(value.as_str()));
        *restored.0.last_mut().unwrap() ^= 1;
        assert!(matches!(restored.unlock(pass()), Err(VaultError::Invalid)));
        restored.0.truncate(bytes.len() - 17);
        assert!(matches!(restored.unlock(pass()), Err(VaultError::Invalid)));
        assert!(unlocked.get(id) == Some(value.as_str()));
        assert!(unlocked.catalog().identities().contains_key(&identity));
        assert!(!unlocked.remove(id));
        unlocked.set_catalog(Catalog::default()).unwrap();
        assert!(unlocked.remove(id));
        assert!(unlocked.get(id).is_none());
    }

    #[test]
    fn authenticated_edit_preserves_the_base_on_failure_and_rejects_replacement() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("current.age");
        let backup = dir.path().join("original.age");
        let pass = || SecretString::from("synthetic-edit".to_owned());
        let id = Uuid::new_v4();
        let base = Vault::default().seal(pass()).unwrap();
        base.backup(&path).unwrap();
        base.backup(&backup).unwrap();
        assert!(matches!(
            base.edit(&path, "wrong".to_owned().into(), |_| panic!(
                "unauthenticated edit"
            )),
            Err(VaultError::Invalid)
        ));
        assert!(matches!(
            base.edit(&path, pass(), |v| {
                v.put(id, Zeroizing::new("not committed".into()))?;
                Err(VaultError::Limit)
            }),
            Err(VaultError::Limit)
        ));
        assert_eq!(std::fs::read(&path).unwrap(), base.0);
        let updated = base
            .edit(&path, pass(), |v| v.put(id, Zeroizing::new("saved".into())))
            .unwrap();
        assert_ne!(base.keychain_id(), updated.keychain_id());
        assert_eq!(
            LockedVault::read(&path)
                .unwrap()
                .unlock(pass())
                .unwrap()
                .get(id),
            Some("saved")
        );
        assert_eq!(std::fs::read(&backup).unwrap(), base.0);
        // Simulate a different process restoring the original after this
        // editor loaded the newer revision.
        std::fs::remove_file(&path).unwrap();
        base.backup(&path).unwrap();
        assert!(matches!(
            updated.commit(&path, &updated),
            Err(VaultError::Conflict)
        ));
        assert_eq!(std::fs::read(&path).unwrap(), base.0);
        assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 2);
    }

    #[test]
    fn concurrent_revisions_cannot_clobber_or_leave_a_staging_file() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("current.age");
        let original = LockedVault(vec![1]);
        original.backup(&path).unwrap();
        let barrier = std::sync::Barrier::new(2);
        let run = |byte| {
            barrier.wait();
            original.commit(&path, &LockedVault(vec![byte]))
        };
        std::thread::scope(|scope| {
            let other = scope.spawn(|| run(2));
            let first = run(3);
            let second = other.join().unwrap();
            assert!(matches!(
                (&first, &second),
                (Ok(()), Err(VaultError::Conflict)) | (Err(VaultError::Conflict), Ok(()))
            ));
            assert_eq!(
                std::fs::read(&path).unwrap(),
                [if first.is_ok() { 3 } else { 2 }]
            );
        });
        assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 1);
    }

    #[test]
    fn invalid_records_and_excessive_resources_are_rejected() {
        let id = Uuid::new_v4();
        assert!(
            decode(br#"{"zeterm_vault_version":1,"entries":[]}"#)
                .unwrap()
                .catalog()
                .is_empty()
        );
        let duplicate =
            format!(r#"{{"zeterm_vault_version":1,"entries":[["{id}","a"],["{id}","b"]]}}"#);
        for payload in [
            duplicate.as_str(),
            r#"{"zeterm_vault_version":2,"entries":[]}"#,
            r#"{"zeterm_vault_version":1,"entries":[],"extra":1}"#,
        ] {
            assert!(matches!(
                decode(payload.as_bytes()),
                Err(VaultError::Invalid)
            ));
        }
        let mut vault = Vault::default();
        assert!(matches!(
            vault.seal(String::new().into()),
            Err(VaultError::EmptyPassphrase)
        ));
        assert!(matches!(
            vault.put(id, Zeroizing::new("x".repeat(MAX_SECRET + 1))),
            Err(VaultError::Limit)
        ));
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("oversized");
        File::create(&path)
            .unwrap()
            .set_len(MAX_ARCHIVE as u64 + 1)
            .unwrap();
        assert!(matches!(LockedVault::read(&path), Err(VaultError::Limit)));
    }
}

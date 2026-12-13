//! One serialized worker per desktop. Only ciphertext and an expiring session
//! survive a request. No credential or filesystem path is returned to NSH.
use std::{path::PathBuf, sync::Arc, time::Duration};

use super::{Change, directory::Directory, hosts::Entry};
use async_channel::{Receiver, Sender};
use uuid::Uuid;
use zeroize::Zeroizing;
use zeterm_storage::{
    secret::{KeyringSecretStore, SaveOutcome, SecretStore},
    vault::{LockedVault, SecretString, Vault, VaultError, VaultSession},
};

const IDLE: Duration = Duration::from_secs(60);

#[derive(Clone, Copy, PartialEq)]
pub enum Operation {
    Create,
    Unlock,
    Restore,
    Backup,
    Edit,
    Lock,
}

pub enum Command {
    Vault(Box<Request>),
    Connect(crate::local::remote::Attempt),
}

pub struct Request {
    pub operation: Operation,
    pub change: Option<Change>,
    pub path: String,
    pub backup: String,
    pub passphrase: SecretString,
    pub credential: Zeroizing<String>,
    pub remember: bool,
    pub keychain: bool,
}

impl Request {
    pub fn lock() -> Self {
        Self {
            operation: Operation::Lock,
            change: None,
            path: String::new(),
            backup: String::new(),
            passphrase: String::new().into(),
            credential: Zeroizing::new(String::new()),
            remember: false,
            keychain: false,
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
pub enum Notice {
    None,
    Mismatch,
    Short,
    Incorrect,
    Exists,
    Path,
    Io,
    Keychain,
    Once,
    Remembered,
    BackedUp,
    Updated,
    Conflict,
    InvalidAsset,
    Expired,
    Failed,
}

#[derive(Clone, Copy, PartialEq)]
pub struct Status {
    pub count: Option<usize>,
    pub notice: Notice,
    pub unsaved: bool,
}

impl Status {
    pub const LOCKED: Self = Self {
        count: None,
        notice: Notice::None,
        unsaved: false,
    };
}

struct Unlocked {
    path: PathBuf,
    archive: Arc<LockedVault>,
    session: VaultSession,
    unsaved: bool,
}

fn destination(value: &str) -> Result<PathBuf, Notice> {
    let path = PathBuf::from(value);
    if path.is_absolute() && path.file_name().is_some() {
        Ok(path)
    } else {
        Err(Notice::Path)
    }
}

fn failure(error: VaultError) -> Notice {
    match error {
        VaultError::Invalid | VaultError::EmptyPassphrase | VaultError::Limit => Notice::Incorrect,
        VaultError::Exists => Notice::Exists,
        VaultError::Io => Notice::Io,
        VaultError::Conflict => Notice::Conflict,
        VaultError::Locked => Notice::Expired,
        VaultError::Encryption => Notice::Failed,
    }
}

async fn execute(request: Request, open: &mut Option<Unlocked>) -> Result<Notice, Notice> {
    let op = request.operation;
    if op == Operation::Lock {
        *open = None;
        return Ok(Notice::None);
    }
    if op == Operation::Edit {
        let current = open.as_mut().ok_or(Notice::Expired)?;
        current.session.user_activity().await.map_err(failure)?;
        let change = request.change.ok_or(Notice::InvalidAsset)?;
        let base = current.archive.clone();
        let path = current.path.clone();
        let pass = request.passphrase.clone();
        let revision = tokio::task::spawn_blocking(move || {
            let mut authenticated = false;
            base.edit(&path, pass, |v| {
                authenticated = true;
                change.apply(v)
            })
            .map_err(|e| {
                if authenticated && matches!(e, VaultError::Invalid | VaultError::Limit) {
                    Notice::InvalidAsset
                } else {
                    failure(e)
                }
            })
        })
        .await
        .map_err(|_| Notice::Failed)??;
        // Never serve a stale backup after the replacement succeeds.
        let path = current.path.clone();
        *open = None;
        let archive = Arc::new(revision);
        let session = archive
            .clone()
            .open_session(request.passphrase, IDLE)
            .await
            .map_err(failure)?;
        *open = Some(Unlocked {
            archive,
            path,
            session,
            unsaved: false,
        });
        return Ok(Notice::Updated);
    }
    if op == Operation::Backup {
        let current = open.as_ref().ok_or(Notice::Expired)?;
        current.session.user_activity().await.map_err(failure)?;
        let archive = current.archive.clone();
        let path = destination(&request.backup)?;
        tokio::task::spawn_blocking(move || archive.backup(&path))
            .await
            .map_err(|_| Notice::Failed)?
            .map_err(failure)?;
        return Ok(Notice::BackedUp);
    }
    *open = None;
    let (archive, passphrase, path) = tokio::task::spawn_blocking(move || {
        let path = if request.path.is_empty() {
            let dir = dirs::data_local_dir()
                .ok_or(Notice::Path)?
                .join("dev.zeterm.desktop");
            if op != Operation::Unlock {
                std::fs::create_dir_all(&dir).map_err(|_| Notice::Io)?;
            }
            dir.join("vault.age")
        } else {
            destination(&request.path)?
        };
        let archive = match op {
            Operation::Create => {
                let mut vault = Vault::default();
                if !request.credential.is_empty() {
                    vault
                        .put(Uuid::new_v4(), request.credential)
                        .map_err(failure)?;
                }
                vault.seal(request.passphrase.clone()).map_err(failure)?
            },
            Operation::Restore => {
                LockedVault::read(&destination(&request.backup)?).map_err(failure)?
            },
            _ => LockedVault::read(&path).map_err(failure)?,
        };
        let passphrase = if request.keychain {
            let key = format!("credential:{}", archive.keychain_id());
            KeyringSecretStore::with_service("dev.zeterm.desktop.vault")
                .get_password(&key)
                .ok()
                .flatten()
                .ok_or(Notice::Keychain)?
                .into()
        } else {
            request.passphrase
        };
        Ok::<_, Notice>((Arc::new(archive), passphrase, path))
    })
    .await
    .map_err(|_| Notice::Failed)??;

    // Authenticate the entire backup before publishing even a new destination.
    let session = archive
        .clone()
        .open_session(passphrase.clone(), IDLE)
        .await
        .map_err(failure)?;
    let copy = archive.clone();
    let saved_path = path.clone();
    let notice = tokio::task::spawn_blocking(move || {
        if op != Operation::Unlock {
            copy.backup(&path).map_err(failure)?;
        }
        Ok::<_, Notice>(if request.remember {
            match KeyringSecretStore::with_service("dev.zeterm.desktop.vault")
                .save_credential(copy.keychain_id(), passphrase)
            {
                SaveOutcome::Saved(_) => Notice::Remembered,
                SaveOutcome::Unconfirmed(_) => Notice::Once,
            }
        } else {
            Notice::None
        })
    })
    .await
    .map_err(|_| Notice::Failed)??;
    session.credential_count().await.map_err(failure)?;
    *open = Some(Unlocked {
        path: saved_path,
        archive,
        session,
        unsaved: notice == Notice::Once,
    });
    Ok(notice)
}

pub enum Event {
    Reply(Status, Vec<Entry>, Box<Directory>),
    Expired,
}

async fn serve(commands: Receiver<Command>, events: Sender<Event>) {
    let mut open: Option<Unlocked> = None;
    loop {
        let next = if let Some(current) = &mut open {
            tokio::select! {
                result = commands.recv() => Some(result),
                _ = current.session.wait_locked() => None,
            }
        } else {
            Some(commands.recv().await)
        };
        let notice = match next {
            Some(Ok(Command::Connect(attempt))) => {
                attempt
                    .start(open.as_ref().map(|current| &current.session))
                    .await;
                continue;
            },
            Some(Ok(Command::Vault(request))) => {
                execute(*request, &mut open).await.unwrap_or_else(|e| e)
            },
            Some(Err(_)) => break,
            None => {
                open = None;
                if events.send(Event::Expired).await.is_err() {
                    break;
                }
                continue;
            },
        };
        let mut status = Status {
            notice,
            ..Status::LOCKED
        };
        if let Some(current) = &open {
            status.count = current.session.credential_count().await.ok();
            status.unsaved = current.unsaved;
            if status.count.is_none() {
                open = None;
                status = Status {
                    notice: Notice::Expired,
                    ..Status::LOCKED
                };
            }
        }
        let mut directory = Directory::default();
        if let Some(current) = &open {
            match current.session.directory().await {
                Ok((catalog, credentials)) => directory = Directory::new(catalog, credentials),
                Err(_) => {
                    open = None;
                    status = Status {
                        notice: Notice::Expired,
                        ..Status::LOCKED
                    };
                },
            }
        }
        let entries = directory.entries();
        if events
            .send(Event::Reply(status, entries, Box::new(directory)))
            .await
            .is_err()
        {
            break;
        }
    }
}

pub fn start(commands: Receiver<Command>, events: Sender<Event>) {
    let _ = std::thread::Builder::new()
        .name("vault".into())
        .spawn(move || {
            if let Ok(runtime) = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
            {
                runtime.block_on(serve(commands, events));
            }
        });
}

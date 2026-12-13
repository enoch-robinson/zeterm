//! File operations on the active SSH transport; no second login.
use async_channel::{Receiver, Sender};
use std::{fs, io, path::PathBuf, time::Duration};
use tokio::sync::oneshot;
use zeterm_ssh::{DirEntry, EntryType, SftpClient, SftpError, SshConnection};

#[derive(Clone)]
pub struct Directory {
    pub path: String,
    pub parent: Option<String>,
    pub entries: Vec<DirEntry>,
    pub skipped: usize,
}

#[derive(Clone, Copy, PartialEq)]
pub enum Failure {
    Name,
    Exists,
    UnknownType,
    Unconfirmed,
    Created,
    Access,
    Missing,
    Invalid,
    Unavailable,
    Timeout,
    Read,
}

impl From<io::Error> for Failure {
    fn from(err: io::Error) -> Self {
        match err.kind() {
            io::ErrorKind::AlreadyExists => Self::Exists,
            io::ErrorKind::PermissionDenied => Self::Access,
            io::ErrorKind::NotFound | io::ErrorKind::NotADirectory => Self::Missing,
            _ => Self::Read,
        }
    }
}

impl From<SftpError> for Failure {
    fn from(err: SftpError) -> Self {
        match err {
            SftpError::PermissionDenied(_) => Self::Access,
            SftpError::FileNotFound(_) | SftpError::DirectoryNotFound(_) => Self::Missing,
            SftpError::Timeout => Self::Timeout,
            _ => Self::Read,
        }
    }
}

/// Creation is a single non-recursive operation. The retry path can only list.
pub fn valid_name(name: &str) -> bool {
    !matches!(name, "" | "." | "..")
        && (!cfg!(windows) || (!name.contains(':') && !name.ends_with('.')))
        && name.trim() == name
        && !name.contains(['/', '\\'])
        && !name.chars().any(|c| {
            c.is_control() || matches!(c, '\u{2028}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
        })
        && std::path::Path::new(name).file_name() == Some(std::ffi::OsStr::new(name))
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub enum Kind {
    File,
    Folder,
}

pub struct Create {
    pub kind: Kind,
    pub name: String,
}

pub enum Operation {
    List(Option<String>),
    Create(String, Create),
    Inspect(String),
}

pub enum Loaded {
    Folder(Directory),
    Item(DirEntry),
    Created,
}

pub struct Request {
    operation: Operation,
    reply: oneshot::Sender<Result<Loaded, Failure>>,
}

#[derive(Clone)]
pub struct Remote {
    pub browse: Sender<Request>,
    pub jobs: Sender<super::transfer::Job>,
}

pub async fn request(tx: &Remote, operation: Operation) -> Result<Loaded, Failure> {
    let lost = if matches!(operation, Operation::Create(..)) {
        Failure::Unconfirmed
    } else {
        Failure::Unavailable
    };
    let (reply, result) = oneshot::channel();
    tx.browse
        .try_send(Request { operation, reply })
        .map_err(|_| Failure::Unavailable)?;
    result.await.unwrap_or(Err(lost))
}

pub async fn serve(ssh: &SshConnection, requests: Receiver<Request>) {
    let mut sftp = None;
    while let Ok(Request {
        operation,
        mut reply,
    }) = requests.recv().await
    {
        let writing = matches!(operation, Operation::Create(..));
        let work = async {
            let client = match &sftp {
                Some(client) => client,
                None => sftp.insert(ssh.open_sftp().await.map_err(|_| Failure::Unavailable)?),
            };
            match operation {
                Operation::List(path) => remote(client, path).await.map(Loaded::Folder),
                Operation::Inspect(path) => {
                    let entry = client
                        .lstat(&path)
                        .await
                        .map_err(|_| Failure::UnknownType)?;
                    if entry.entry_type == EntryType::Unknown {
                        return Err(Failure::UnknownType);
                    }
                    Ok(Loaded::Item(entry))
                },
                Operation::Create(parent, Create { kind, name }) => {
                    if !parent.starts_with('/') || !valid_name(&name) {
                        return Err(Failure::Name);
                    }
                    let child = format!("{}/{name}", parent.trim_end_matches('/'));
                    match kind {
                        Kind::File => client.create_new_file(&child).await,
                        Kind::Folder => client.mkdir(&child).await,
                    }
                    .map_err(|err| match err {
                        SftpError::PermissionDenied(_) => Failure::Access,
                        SftpError::FileExists(_) => Failure::Exists,
                        _ => Failure::Unconfirmed,
                    })?;
                    Ok(Loaded::Created)
                },
            }
        };
        let result = tokio::select! {
            biased;
            _ = reply.closed() => {sftp = None; continue},
            result = tokio::time::timeout(Duration::from_secs(15), work) =>
                result.unwrap_or(Err(if writing {Failure::Unconfirmed} else {Failure::Timeout})),
        };
        if matches!(
            result,
            Err(Failure::Timeout | Failure::Read | Failure::Unconfirmed)
        ) {
            sftp = None;
        }
        let _ = reply.send(result);
    }
}

async fn remote(client: &SftpClient, path: Option<String>) -> Result<Directory, Failure> {
    let path = match path {
        Some(path) if !path.starts_with('/') => return Err(Failure::Invalid),
        Some(path) => path,
        None => client.home_directory().await?,
    };
    if !path.starts_with('/') || path.contains('\0') {
        return Err(Failure::Invalid);
    }
    // Use the exact same absolute path for the listing, address and row keys.
    let path = client.absolute_path(&path).await;
    let parent = (path != "/").then(|| {
        let (p, _) = path.rsplit_once('/').unwrap_or_default();
        if p.is_empty() {
            "/".into()
        } else {
            p.to_owned()
        }
    });
    let entries = client.list_dir(&path).await?;
    Ok(Directory {
        path,
        parent,
        entries,
        skipped: 0,
    })
}

pub fn local(operation: Operation) -> Result<Directory, Failure> {
    let (path, create) = match operation {
        Operation::List(path) => (path, None),
        Operation::Create(path, create) => (Some(path), Some(create)),
        Operation::Inspect(_) => return Err(Failure::UnknownType),
    };
    if let Some(Create { kind, name }) = create {
        let dir = path
            .as_deref()
            .map(std::path::Path::new)
            .filter(|p| p.is_absolute())
            .ok_or(Failure::Invalid)?;
        if !valid_name(&name) {
            return Err(Failure::Name);
        }
        let child = dir.join(name);
        match kind {
            Kind::File => {
                fs::File::create_new(child)?;
            },
            Kind::Folder => fs::create_dir(child)?,
        }
        return list_local(path).map_err(|_| Failure::Created);
    }
    list_local(path)
}

fn list_local(path: Option<String>) -> Result<Directory, Failure> {
    let dir = path
        .map(PathBuf::from)
        .or_else(dirs::home_dir)
        .ok_or(Failure::Missing)?;
    if !dir.is_absolute() {
        return Err(Failure::Invalid);
    }
    let dir = if dir
        .components()
        .any(|p| p == std::path::Component::ParentDir)
    {
        dir.canonicalize()?
    } else {
        dir
    };
    let mut entries = Vec::new();
    let mut skipped = 0;
    for item in fs::read_dir(&dir)? {
        let Ok(item) = item else {
            skipped += 1;
            continue;
        };
        let path = item.path();
        // Never turn a lossy display name into an address for a different file.
        let (Some(path), Ok(metadata)) = (path.to_str(), item.metadata()) else {
            skipped += 1;
            continue;
        };
        let kind = if metadata.is_symlink() {
            EntryType::Symlink
        } else if metadata.is_dir() {
            EntryType::Directory
        } else if metadata.is_file() {
            EntryType::File
        } else {
            EntryType::Other
        };
        let mut entry =
            DirEntry::new(item.file_name().to_string_lossy(), path, kind).with_size(metadata.len());
        entry.modified = metadata.modified().ok();
        #[cfg(unix)]
        {
            use std::os::unix::fs::{MetadataExt, PermissionsExt};
            entry.uid = Some(metadata.uid());
            entry.gid = Some(metadata.gid());
            entry.permissions = Some(zeterm_ssh::FilePermissions::new(
                metadata.permissions().mode(),
            ));
        }
        entries.push(entry);
    }
    entries.sort_by_cached_key(|v| (!v.is_dir(), v.name.to_lowercase(), v.name.clone()));
    Ok(Directory {
        path: dir.to_str().ok_or(Failure::Invalid)?.to_owned(),
        parent: dir.parent().and_then(|p| p.to_str()).map(str::to_owned),
        entries,
        skipped,
    })
}

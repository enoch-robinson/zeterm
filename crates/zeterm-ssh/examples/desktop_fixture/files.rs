//! A synthetic SFTP namespace on the loopback SSH test endpoint.
use russh_sftp::protocol::{
    Attrs, Data, File, FileAttributes, Handle, Name, OpenFlags, Status, StatusCode, Version,
};
use std::{collections::HashMap, path::Path, sync::Arc};
use tokio::{
    fs,
    io::{AsyncReadExt, AsyncSeekExt, AsyncWriteExt},
};

pub struct Files {
    sent: usize,
    mask: u8,
    dir: Arc<Path>,
}

impl Files {
    pub fn new(dir: Arc<Path>) -> Self {
        // Distinct payloads make cross-session delivery observable.
        let mask = if dir.ends_with("peer") { 0xff } else { 0 };
        Self { sent: 0, dir, mask }
    }
}

impl russh_sftp::server::Handler for Files {
    type Error = StatusCode;

    fn unimplemented(&self) -> Self::Error {
        StatusCode::OpUnsupported
    }

    async fn init(&mut self, _: u32, _: HashMap<String, String>) -> Result<Version, StatusCode> {
        Ok(Version::new())
    }

    async fn realpath(&mut self, id: u32, path: String) -> Result<Name, StatusCode> {
        if path != "." {
            return Err(StatusCode::NoSuchFile);
        }
        Ok(Name {
            id,
            files: vec![File::dummy("/work")],
        })
    }

    async fn open(
        &mut self,
        id: u32,
        path: String,
        flags: OpenFlags,
        _: FileAttributes,
    ) -> Result<Handle, StatusCode> {
        if path == "/work/reports/b-skip.txt" {
            fs::write(self.dir.join("opened-skip"), b"")
                .await
                .map_err(|_| StatusCode::Failure)?;
            return Err(StatusCode::PermissionDenied);
        }
        if path == "/work/reports/a-slow.txt" && flags.bits() == OpenFlags::READ.bits() {
            return Ok(Handle {
                id,
                handle: "/work/notes.txt".into(),
            });
        }
        if path == "/work/reports/c-existing.txt" && flags.bits() == OpenFlags::READ.bits() {
            return Ok(Handle { id, handle: path });
        }
        if matches!(path.as_str(), "/work/reports/周报.txt" | "/work/notes.txt")
            && flags.bits() == OpenFlags::READ.bits()
        {
            return Ok(Handle { id, handle: path });
        }
        if path == "/work/reports/备忘.txt" && flags.bits() == OpenFlags::READ.bits() {
            if fs::try_exists(self.dir.join("deny-verify"))
                .await
                .unwrap_or(false)
            {
                fs::write(self.dir.join("denied-verify"), b"")
                    .await
                    .map_err(|_| StatusCode::Failure)?;
                return Err(StatusCode::PermissionDenied);
            }
            return Ok(Handle {
                id,
                handle: "verify-upload".into(),
            });
        }
        let name = match path.as_str() {
            "/work/reports/备忘.txt" => "remote-upload",
            "/work/reports/rival.txt" => "rival",
            "/work/empty/draft.txt" => "draft.txt",
            "/work/empty/race.txt" => "race.txt",
            "/work/empty/blocked.txt" => {
                fs::write(self.dir.join("denied-write"), b"")
                    .await
                    .map_err(|_| StatusCode::Failure)?;
                return Err(StatusCode::PermissionDenied);
            },
            _ => return Err(StatusCode::PermissionDenied),
        };
        if flags.bits() != (OpenFlags::WRITE | OpenFlags::CREATE | OpenFlags::EXCLUDE).bits() {
            return Err(StatusCode::PermissionDenied);
        }
        if name == "rival" {
            fs::File::create_new(self.dir.join("rival"))
                .await
                .map_err(|_| StatusCode::Failure)?
                .write_all(b"other writer")
                .await
                .map_err(|_| StatusCode::Failure)?;
        }
        if name == "race.txt" {
            fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(self.dir.join("attempts"))
                .await
                .map_err(|_| StatusCode::Failure)?
                .write_all(b"x")
                .await
                .map_err(|_| StatusCode::Failure)?;
        }
        fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(self.dir.join(name))
            .await
            .map_err(|_| StatusCode::Failure)?;
        Ok(Handle { id, handle: path })
    }

    async fn mkdir(
        &mut self,
        id: u32,
        path: String,
        _: FileAttributes,
    ) -> Result<Status, StatusCode> {
        if path != "/work/empty/archive" {
            return Err(StatusCode::PermissionDenied);
        }
        fs::create_dir(self.dir.join("archive"))
            .await
            .map_err(|_| StatusCode::Failure)?;
        self.close(id, String::new()).await
    }

    async fn opendir(&mut self, id: u32, path: String) -> Result<Handle, StatusCode> {
        let checkpoint = match path.as_str() {
            "/" => "root",
            "/work" => "work",
            "/work/reports" => "reports",
            "/work/empty" => "empty",
            "/many" => "many",
            "/sparse" => "sparse",
            "/sparse/folder" => "resolved",
            "/sparse/link" => "followed",
            "/work/private" => "denied",
            "/work/empty/archive"
                if fs::try_exists(self.dir.join("archive"))
                    .await
                    .unwrap_or(false) =>
            {
                "archive-open"
            },
            _ => return Err(StatusCode::NoSuchFile),
        };
        fs::write(self.dir.join(format!("listed-{checkpoint}")), b"")
            .await
            .map_err(|_| StatusCode::Failure)?;
        if checkpoint == "empty" && fs::remove_file(self.dir.join("hold-refresh")).await.is_ok() {
            tokio::time::sleep(std::time::Duration::from_secs(17)).await;
        }
        if checkpoint == "denied" {
            return Err(StatusCode::PermissionDenied);
        }
        if checkpoint == "reports" {
            tokio::time::sleep(std::time::Duration::from_millis(360)).await;
        }
        self.sent = 0;
        Ok(Handle { id, handle: path })
    }

    async fn read(
        &mut self,
        id: u32,
        handle: String,
        offset: u64,
        len: u32,
    ) -> Result<Data, StatusCode> {
        if handle == "verify-upload" {
            let mut file = fs::File::open(self.dir.join("remote-upload"))
                .await
                .map_err(|_| StatusCode::Failure)?;
            file.seek(std::io::SeekFrom::Start(offset))
                .await
                .map_err(|_| StatusCode::Failure)?;
            let mut data = vec![0; len.min(32768) as usize];
            let n = file
                .read(&mut data)
                .await
                .map_err(|_| StatusCode::Failure)?;
            if n == 0 {
                return Err(StatusCode::Eof);
            }
            data.truncate(n);
            if offset == 0 {
                if fs::try_exists(self.dir.join("mismatch"))
                    .await
                    .unwrap_or(false)
                {
                    data[0] ^= 1;
                }
                fs::write(self.dir.join("verifying"), b"")
                    .await
                    .map_err(|_| StatusCode::Failure)?;
                tokio::time::sleep(std::time::Duration::from_millis(800)).await;
            }
            return Ok(Data { id, data });
        }
        let limit = match handle.as_str() {
            "/work/reports/周报.txt" => 2048,
            "/work/notes.txt" => 4 * 1024 * 1024,
            _ => return Err(StatusCode::PermissionDenied),
        };
        if offset >= limit {
            return Err(StatusCode::Eof);
        }
        if handle == "/work/notes.txt" {
            tokio::time::sleep(std::time::Duration::from_millis(150)).await;
        }
        let end = limit.min(offset + u64::from(len.min(32768)));
        Ok(Data {
            id,
            data: (offset..end).map(|i| i as u8 ^ self.mask).collect(),
        })
    }

    async fn write(
        &mut self,
        id: u32,
        handle: String,
        offset: u64,
        data: Vec<u8>,
    ) -> Result<Status, StatusCode> {
        if handle != "/work/reports/备忘.txt" || offset > 8 * 1024 * 1024 {
            return Err(StatusCode::PermissionDenied);
        }
        let mut file = fs::OpenOptions::new()
            .append(true)
            .open(self.dir.join("remote-upload"))
            .await
            .map_err(|_| StatusCode::Failure)?;
        if file
            .metadata()
            .await
            .map_err(|_| StatusCode::Failure)?
            .len()
            != offset
        {
            return Err(StatusCode::Failure);
        }
        file.write_all(&data)
            .await
            .map_err(|_| StatusCode::Failure)?;
        file.flush().await.map_err(|_| StatusCode::Failure)?;
        self.close(id, String::new()).await
    }

    async fn fstat(&mut self, id: u32, handle: String) -> Result<Attrs, StatusCode> {
        self.lstat(id, handle).await
    }

    async fn lstat(&mut self, id: u32, path: String) -> Result<Attrs, StatusCode> {
        let size = match path.as_str() {
            "/work/reports/rival.txt" => {
                let size = fs::metadata(self.dir.join("rival"))
                    .await
                    .map_err(|_| StatusCode::NoSuchFile)?
                    .len();
                fs::write(self.dir.join("observed-rival"), b"")
                    .await
                    .map_err(|_| StatusCode::Failure)?;
                Some(size)
            },
            "/work/reports/备忘.txt" | "verify-upload" => Some(
                fs::metadata(self.dir.join("remote-upload"))
                    .await
                    .map_err(|_| StatusCode::NoSuchFile)?
                    .len(),
            ),
            "/work/reports/周报.txt" => Some(2048),
            "/work/reports/c-existing.txt" | "/work/reports/b-skip.txt" => Some(2048),
            "/work/notes.txt" | "/work/reports/a-slow.txt" => Some(4 * 1024 * 1024),
            _ => None,
        };
        if size.is_some() {
            return Ok(Attrs {
                id,
                attrs: FileAttributes {
                    size,
                    permissions: Some(0o100600),
                    ..FileAttributes::empty()
                },
            });
        }
        let (checkpoint, permissions) = match path.as_str() {
            "/sparse/folder" => ("folder", Some(0o40750)),
            "/sparse/link" => ("link", Some(0o120777)),
            "/sparse/unknown" => ("unknown", None),
            _ => return Err(StatusCode::NoSuchFile),
        };
        fs::write(self.dir.join(format!("looked-{checkpoint}")), b"")
            .await
            .map_err(|_| StatusCode::Failure)?;
        Ok(Attrs {
            id,
            attrs: FileAttributes {
                permissions,
                ..FileAttributes::empty()
            },
        })
    }

    async fn readdir(&mut self, id: u32, handle: String) -> Result<Name, StatusCode> {
        if handle == "/many" && self.sent < 10_000 {
            let files = (self.sent..self.sent + 100)
                .map(|i| {
                    File::new(
                        format!("report-{i:05}.txt"),
                        FileAttributes {
                            size: Some(i as u64),
                            permissions: Some(0o100640),
                            ..FileAttributes::empty()
                        },
                    )
                })
                .collect();
            self.sent += 100;
            return Ok(Name { id, files });
        }
        if self.sent > 0 {
            return Err(StatusCode::Eof);
        }
        self.sent = 1;
        let folder = |name| {
            File::new(
                name,
                FileAttributes {
                    permissions: Some(0o40750),
                    ..FileAttributes::empty()
                },
            )
        };
        let file = |name| {
            File::new(
                name,
                FileAttributes {
                    size: Some(if matches!(name, "notes.txt" | "a-slow.txt") {
                        4 * 1024 * 1024
                    } else {
                        2048
                    }),
                    uid: Some(1001),
                    gid: Some(1002),
                    mtime: Some(1_709_164_800),
                    atime: Some(1_709_164_800),
                    permissions: Some(0o100640),
                    ..FileAttributes::empty()
                },
            )
        };
        let files = match handle.as_str() {
            "/" => vec![folder("work")],
            "/sparse" => ["folder", "link", "unknown"]
                .into_iter()
                .map(|name| File::new(name, FileAttributes::empty()))
                .collect(),
            "/work" => vec![
                folder("reports"),
                folder("empty"),
                folder("private"),
                file("notes.txt"),
                file(".profile"),
            ],
            "/work/empty"
                if fs::try_exists(self.dir.join("archive"))
                    .await
                    .unwrap_or(false) =>
            {
                let mut entries = vec![folder("archive")];
                if fs::try_exists(self.dir.join("draft.txt"))
                    .await
                    .unwrap_or(false)
                {
                    entries.push(File::new(
                        "draft.txt",
                        FileAttributes {
                            size: Some(0),
                            permissions: Some(0o100600),
                            ..FileAttributes::empty()
                        },
                    ));
                }
                if fs::try_exists(self.dir.join("race.txt"))
                    .await
                    .unwrap_or(false)
                {
                    entries.push(file("race.txt"));
                }
                entries
            },
            "/work/reports" => {
                let mut entries = vec![file("周报.txt")];
                if fs::try_exists(self.dir.join("batch"))
                    .await
                    .unwrap_or(false)
                {
                    entries.extend([
                        file("a-slow.txt"),
                        file("b-skip.txt"),
                        file("c-existing.txt"),
                    ]);
                }
                if let Ok(meta) = fs::metadata(self.dir.join("remote-upload")).await {
                    entries.push(File::new(
                        "备忘.txt",
                        FileAttributes {
                            size: Some(meta.len()),
                            permissions: Some(0o100600),
                            ..FileAttributes::empty()
                        },
                    ));
                }
                entries
            },
            _ => return Err(StatusCode::Eof),
        };
        Ok(Name { id, files })
    }

    async fn close(&mut self, id: u32, handle: String) -> Result<Status, StatusCode> {
        let marker = match handle.as_str() {
            "verify-upload" => Some("verified-close"),
            "/work/reports/备忘.txt" => Some("closed-upload"),
            "/work/reports/周报.txt" => Some("closed-download"),
            "/work/notes.txt" => Some("closed-slow"),
            _ => None,
        };
        if let Some(name) = marker {
            fs::write(self.dir.join(name), b"")
                .await
                .map_err(|_| StatusCode::Failure)?;
        }
        Ok(Status {
            id,
            status_code: StatusCode::Ok,
            error_message: String::new(),
            language_tag: String::new(),
        })
    }
}

//! 单个普通文件的排他复制。取消或失败可能留下部分文件；路径可能已被替换，
//! 因而不按名称删除或重试。SFTP v3 依赖服务端遵守 EXCL，且没有原子 NOFOLLOW。
//! 检查末级对象不能防住父目录或源路径并发替换，回读只核对已传数据，不证明来源未被替换。

use russh_sftp::{
    client::{error::Error as RemoteError, fs::File as RemoteFile},
    protocol::{FileAttributes, OpenFlags, StatusCode},
};
use sha2::{Digest, Sha256};
use std::{fs::Metadata, io, path::Path};
use tokio::{
    fs::{self, File},
    io::{AsyncRead, AsyncReadExt, AsyncSeekExt, AsyncWrite, AsyncWriteExt},
};
use tokio_util::sync::CancellationToken;

use super::{SftpClient, SftpError, SftpResult, TransferDirection};

#[derive(Clone, Copy, Debug)]
pub enum CopyProgress {
    Copying(u64, Option<u64>),
    Verifying(u64, u64),
}

impl SftpClient {
    /// 下载到新文件。总长未知时复制进度没有总量，读至 EOF。
    /// 只有返回成功才表示写入、大小检查与远端 CLOSE 均已确认。
    pub async fn download_new<F: Future<Output = ()> + Send>(
        &self,
        source: &str,
        destination: &Path,
        cancel: &CancellationToken,
        mut progress: impl FnMut(CopyProgress) -> F + Send,
    ) -> SftpResult<u64> {
        check_cancel(cancel)?;
        let source = self.transfer_path(source).await?;
        let session = self.transfer_session(cancel).await?;
        let attrs = session
            .symlink_metadata(&source)
            .await
            .map_err(remote_error)?;
        require_file(attrs.file_type().is_file())?;
        check_cancel(cancel)?;
        let mut remote = session.open(&source).await.map_err(remote_error)?;
        drop(session);
        let result = async {
            check_cancel(cancel)?;
            let total = check_handle(&remote, attrs.size).await?;
            check_cancel(cancel)?;
            progress(CopyProgress::Copying(0, total)).await;
            check_cancel(cancel)?;
            let mut options = File::options();
            options.read(true).write(true).create_new(true);
            #[cfg(unix)]
            options.mode(0o600);
            let mut local = options.open(destination).await.map_err(io_error)?;
            let expected = self
                .copy_bytes(
                    &mut remote,
                    &mut local,
                    TransferDirection::Download,
                    total,
                    cancel,
                    &mut progress,
                )
                .await?;
            local.sync_all().await.map_err(io_error)?;
            let handle = local.metadata().await.map_err(io_error)?;
            let named = fs::symlink_metadata(destination).await.map_err(io_error)?;
            check_local_file(&named, &handle)?;
            check_size(expected.0, Some(handle.len()))?;
            local.rewind().await.map_err(|_| SftpError::Unverified)?;
            let bytes = verify(&mut local, expected, cancel, &mut progress).await?;
            let named = fs::symlink_metadata(destination)
                .await
                .map_err(|_| SftpError::Unverified)?;
            check_local_file(&named, &handle).map_err(verification_error)?;
            Ok(bytes)
        }
        .await;
        finish(remote, result, cancel).await
    }

    /// 仅当远端明确报告目标不存在时才请求排他创建。等待 WRITE、CLOSE，
    /// 然后用 LSTAT 确认目标并回读核验内容；不能确认时返回错误，保留现场。
    pub async fn upload_new<F: Future<Output = ()> + Send>(
        &self,
        source: &Path,
        destination: &str,
        cancel: &CancellationToken,
        mut progress: impl FnMut(CopyProgress) -> F + Send,
    ) -> SftpResult<u64> {
        check_cancel(cancel)?;
        let named = fs::symlink_metadata(source).await.map_err(io_error)?;
        require_file(named.is_file())?;
        let mut local = File::open(source).await.map_err(io_error)?;
        let handle = local.metadata().await.map_err(io_error)?;
        check_local_file(&named, &handle)?;
        let total = Some(handle.len());
        let destination = self.transfer_path(destination).await?;
        let session = self.transfer_session(cancel).await?;
        // 只信任协议状态码，不能根据服务端的错误描述猜测目标不存在。
        match session.symlink_metadata(&destination).await {
            Ok(_) => return Err(SftpError::FileExists("destination".into())),
            Err(RemoteError::Status(s)) if s.status_code == StatusCode::NoSuchFile => {},
            Err(error) => return Err(remote_error(error)),
        }
        drop(session);
        check_cancel(cancel)?;
        progress(CopyProgress::Copying(0, total)).await;
        let session = self.transfer_session(cancel).await?;
        let opened = session
            .open_with_flags_and_attributes(
                &destination,
                OpenFlags::WRITE | OpenFlags::CREATE | OpenFlags::EXCLUDE,
                FileAttributes {
                    permissions: Some(0o600),
                    ..FileAttributes::empty()
                },
            )
            .await;
        // SFTP v3 has no EEXIST. A competing creator can win between LSTAT
        // and OPEN. Only report an observed target; never retry the write.
        let mut remote = match opened {
            Ok(file) => file,
            Err(RemoteError::Status(status)) if status.status_code == StatusCode::Failure => {
                check_cancel(cancel)?;
                if session.symlink_metadata(&destination).await.is_ok() {
                    return Err(SftpError::FileExists("destination".into()));
                }
                return Err(remote_error(RemoteError::Status(status)));
            },
            Err(error) => return Err(remote_error(error)),
        };
        drop(session);
        let result = async {
            check_cancel(cancel)?;
            check_handle(&remote, Some(0)).await?;
            let expected = self
                .copy_bytes(
                    &mut local,
                    &mut remote,
                    TransferDirection::Upload,
                    total,
                    cancel,
                    &mut progress,
                )
                .await?;
            remote.flush().await.map_err(io_error)?;
            check_size(
                expected.0,
                Some(local.metadata().await.map_err(io_error)?.len()),
            )?;
            Ok(expected)
        }
        .await;
        let expected = finish(remote, result, cancel).await?;
        // Reopen read-only: a server may accept writes yet deny readback.
        let session = self.transfer_session(cancel).await?;
        let saved = session
            .symlink_metadata(&destination)
            .await
            .map_err(|_| SftpError::Unverified)?;
        require_file(saved.file_type().is_file()).map_err(verification_error)?;
        check_size(expected.0, saved.size)?;
        check_cancel(cancel)?;
        let mut reader = session
            .open(&destination)
            .await
            .map_err(|_| SftpError::Unverified)?;
        drop(session);
        let verified = async {
            check_handle(&reader, Some(expected.0)).await?;
            verify(&mut reader, expected, cancel, &mut progress).await
        }
        .await;
        finish(reader, verified, cancel)
            .await
            .map_err(verification_error)
    }

    // 规范化会移除尾斜杠和点分量，不能把目录请求当成普通文件。
    async fn transfer_path(&self, path: &str) -> SftpResult<String> {
        if path.contains('\0') || matches!(path.rsplit('/').next(), Some("" | "." | "..")) {
            return Err(SftpError::InvalidPath("Invalid remote file name".into()));
        }
        Ok(self.absolute_path(path).await)
    }

    async fn transfer_session(
        &self,
        cancel: &CancellationToken,
    ) -> SftpResult<tokio::sync::MutexGuard<'_, russh_sftp::client::SftpSession>> {
        let session = cancel
            .run_until_cancelled(self.session.lock())
            .await
            .ok_or(SftpError::Cancelled)?;
        check_cancel(cancel)?;
        Ok(session)
    }

    async fn copy_bytes<F: Future<Output = ()> + Send>(
        &self,
        source: &mut (impl AsyncRead + Unpin),
        destination: &mut (impl AsyncWrite + Unpin),
        direction: TransferDirection,
        total: Option<u64>,
        cancel: &CancellationToken,
        mut progress: impl FnMut(CopyProgress) -> F + Send,
    ) -> SftpResult<(u64, [u8; 32])> {
        let mut hash = Sha256::new();
        let mut buffer = vec![0; self.config.buffer_size.clamp(1, 64 * 1024)];
        let mut bytes = 0u64;
        loop {
            check_cancel(cancel)?;
            let n = source.read(&mut buffer).await.map_err(io_error)?;
            check_cancel(cancel)?;
            if n == 0 {
                check_size(bytes, total)?;
                return Ok((bytes, hash.finalize().into()));
            }
            bytes = bytes.checked_add(n as u64).ok_or(SftpError::Integrity)?;
            if total.is_some_and(|size| bytes > size) {
                return Err(SftpError::Integrity);
            }
            destination
                .write_all(&buffer[..n])
                .await
                .map_err(io_error)?;
            // Tokio 文件写入可能仍在阻塞线程中。远端 WRITE 已等待 STATUS，
            // 其 flush 是可选的 fsync 扩展，只需在上传结束时执行一次。
            if direction == TransferDirection::Download {
                destination.flush().await.map_err(io_error)?;
            }
            check_cancel(cancel)?;
            hash.update(&buffer[..n]);
            progress(CopyProgress::Copying(bytes, total)).await;
        }
    }
}

/// Verify exactly the bytes streamed, including EOF, without buffering the file.
async fn verify<F: Future<Output = ()> + Send>(
    file: &mut (impl AsyncRead + Unpin),
    expected: (u64, [u8; 32]),
    cancel: &CancellationToken,
    progress: &mut (impl FnMut(CopyProgress) -> F + Send),
) -> SftpResult<u64> {
    let (size, digest) = expected;
    let mut hash = Sha256::new();
    let mut offset = 0;
    let mut buf = vec![0; 32768];
    loop {
        check_cancel(cancel)?;
        progress(CopyProgress::Verifying(offset, size)).await;
        check_cancel(cancel)?;
        let n = file
            .read(&mut buf)
            .await
            .map_err(|_| SftpError::Unverified)?;
        if n == 0 {
            if offset != size || <[u8; 32]>::from(hash.finalize()) != digest {
                return Err(SftpError::Integrity);
            }
            return Ok(size);
        }
        if n as u64 > size - offset {
            return Err(SftpError::Integrity);
        }
        hash.update(&buf[..n]);
        offset += n as u64;
    }
}

fn verification_error(error: SftpError) -> SftpError {
    match error {
        SftpError::Cancelled | SftpError::Integrity => error,
        _ => SftpError::Unverified,
    }
}

// 不丢弃在途 OPEN、WRITE 或 CLOSE。取消在请求之间生效，可能等待请求超时。
async fn finish<T>(
    mut remote: RemoteFile,
    result: SftpResult<T>,
    cancel: &CancellationToken,
) -> SftpResult<T> {
    let closed = remote.shutdown().await.map_err(io_error);
    let bytes = result?;
    closed?;
    check_cancel(cancel)?;
    Ok(bytes)
}

async fn check_handle(file: &RemoteFile, expected: Option<u64>) -> SftpResult<Option<u64>> {
    let attrs = match file.metadata().await {
        Ok(attrs) => attrs,
        Err(RemoteError::Status(s)) if s.status_code == StatusCode::OpUnsupported => {
            return Ok(expected);
        },
        Err(error) => return Err(remote_error(error)),
    };
    if let Some(kind) = super::entry_type(&attrs) {
        require_file(kind.is_file())?;
    }
    if let Some(size) = attrs.size {
        check_size(size, expected)?;
    }
    Ok(expected.or(attrs.size))
}

fn check_local_file(named: &Metadata, handle: &Metadata) -> SftpResult<()> {
    require_file(named.is_file() && handle.is_file())?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        if (named.dev(), named.ino()) != (handle.dev(), handle.ino()) {
            return Err(SftpError::InvalidPath("Local file changed".into()));
        }
    }
    check_size(named.len(), Some(handle.len()))
}

fn require_file(regular: bool) -> SftpResult<()> {
    if !regular {
        return Err(SftpError::InvalidPath("Not a regular file".into()));
    }
    Ok(())
}

fn check_cancel(cancel: &CancellationToken) -> SftpResult<()> {
    if cancel.is_cancelled() {
        return Err(SftpError::Cancelled);
    }
    Ok(())
}

fn check_size(bytes: u64, expected: Option<u64>) -> SftpResult<()> {
    if expected.is_some_and(|size| size != bytes) {
        return Err(SftpError::Integrity);
    }
    Ok(())
}

// 外部错误文本可能含路径或任意服务端数据，仅保留类别。
fn remote_error(error: RemoteError) -> SftpError {
    match error {
        RemoteError::Timeout => SftpError::Timeout,
        RemoteError::Status(s) if s.status_code == StatusCode::NoSuchFile => {
            SftpError::FileNotFound("remote file".into())
        },
        RemoteError::Status(s) if s.status_code == StatusCode::PermissionDenied => {
            SftpError::PermissionDenied("remote file".into())
        },
        _ => SftpError::Protocol("Remote file operation failed".into()),
    }
}

fn io_error(error: io::Error) -> SftpError {
    match error.kind() {
        io::ErrorKind::AlreadyExists => SftpError::FileExists("destination".into()),
        io::ErrorKind::PermissionDenied => SftpError::PermissionDenied("file".into()),
        io::ErrorKind::NotFound => SftpError::FileNotFound("file".into()),
        io::ErrorKind::TimedOut => SftpError::Timeout,
        kind => SftpError::Io(kind.into()),
    }
}

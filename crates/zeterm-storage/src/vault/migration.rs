//! Read-only pre-migration backup. The age payload is a complete SQLite file,
//! deliberately separate from the JSON asset vault. Never open a user database
//! with the application's create/migrate options for this operation.
use std::path::Path;

use age::scrypt;
use sqlx::{ConnectOptions, Connection, sqlite::SqliteConnectOptions};
use zeroize::Zeroize;

use super::{LOG_N, Result, SecretString, VaultError, check_passphrase};

const MAX_DATABASE: i64 = 128 * 1024 * 1024;

/// Copy committed pages, including pages in the WAL, under one read transaction.
/// No source path, SQL diagnostic or row value is included in returned errors.
pub async fn backup_database(
    source: &Path,
    destination: &Path,
    passphrase: SecretString,
) -> Result<()> {
    check_passphrase(&passphrase)?;
    let mut db = SqliteConnectOptions::new()
        .filename(source)
        .read_only(true)
        .pragma("trusted_schema", "OFF")
        .pragma("query_only", "ON")
        .disable_statement_logging()
        .connect()
        .await
        .map_err(|_| VaultError::Io)?;
    let mut snapshot = db.begin().await.map_err(|_| VaultError::Io)?;
    let pages: i64 = sqlx::query_scalar("PRAGMA main.page_count")
        .fetch_one(&mut *snapshot)
        .await
        .map_err(|_| VaultError::Invalid)?;
    let page_size: i64 = sqlx::query_scalar("PRAGMA main.page_size")
        .fetch_one(&mut *snapshot)
        .await
        .map_err(|_| VaultError::Invalid)?;
    let size = pages.checked_mul(page_size).ok_or(VaultError::Limit)?;
    if !(1..=MAX_DATABASE).contains(&size) {
        return Err(VaultError::Limit);
    }
    let mut bytes = snapshot
        .serialize(None)
        .await
        .map_err(|_| VaultError::Invalid)?;
    let destination = destination.to_owned();
    // End the read transaction before the expensive KDF. No await while holding
    // the plaintext allocation between receipt and handing it to the worker.
    drop(snapshot);
    drop(db);
    tokio::task::spawn_blocking(move || {
        let mut recipient = scrypt::Recipient::new(passphrase);
        recipient.set_work_factor(LOG_N);
        let result = if bytes.len() as i64 == size && bytes.starts_with(b"SQLite format 3\0") {
            age::encrypt(&recipient, &bytes).map_err(|_| VaultError::Encryption)
        } else {
            Err(VaultError::Invalid)
        };
        bytes.as_mut().zeroize();
        super::write_ciphertext(&result?, &destination)
    })
    .await
    .map_err(|_| VaultError::Encryption)?
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Database;

    #[tokio::test]
    async fn committed_wal_is_restorable_and_uncommitted_data_stays_out() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("source.db");
        let backup = dir.path().join("snapshot.db.age");
        let pass = || SecretString::from("synthetic backup phrase".to_owned());
        assert!(backup_database(&path, &backup, pass()).await.is_err());
        assert!(!path.exists());
        let db = Database::new(path.clone()).await.unwrap();
        db.init().await.unwrap();
        let mut writer = db.pool().acquire().await.unwrap();
        sqlx::query("PRAGMA wal_checkpoint(TRUNCATE)")
            .execute(&mut *writer)
            .await
            .unwrap();
        let insert = "INSERT INTO secrets(key,password,created_at,updated_at) VALUES(?1,'synthetic-only-secret',0,0)";
        sqlx::query(insert)
            .bind("committed")
            .execute(&mut *writer)
            .await
            .unwrap();
        let mut pending = writer.begin().await.unwrap();
        sqlx::query(insert)
            .bind("pending")
            .execute(&mut *pending)
            .await
            .unwrap();
        let marker = b"synthetic-only-secret";
        let prior = std::fs::read(&path).unwrap();
        assert!(!prior.windows(marker.len()).any(|w| w == marker));
        backup_database(&path, &backup, pass()).await.unwrap();
        assert!(prior == std::fs::read(&path).unwrap());
        pending.rollback().await.unwrap();
        let encrypted = std::fs::read(backup).unwrap();
        assert!(!encrypted.windows(marker.len()).any(|w| w == marker));
        // Synthetic restore only. A real migration must not leave this plaintext copy.
        let mut identity = scrypt::Identity::new(pass());
        identity.set_max_work_factor(LOG_N);
        let plain = zeroize::Zeroizing::new(age::decrypt(&identity, &encrypted).unwrap());
        let restored = dir.path().join("restored.db");
        std::fs::write(&restored, &*plain).unwrap();
        let mut copy = SqliteConnectOptions::new()
            .filename(restored)
            .read_only(true)
            .connect()
            .await
            .unwrap();
        let check: String = sqlx::query_scalar("PRAGMA integrity_check")
            .fetch_one(&mut copy)
            .await
            .unwrap();
        assert_eq!(check, "ok");
        let count: i64 = sqlx::query_scalar("SELECT count(*) FROM secrets WHERE key='committed' AND password='synthetic-only-secret'").fetch_one(&mut copy).await.unwrap();
        assert_eq!(count, 1);
        let total: i64 = sqlx::query_scalar("SELECT count(*) FROM secrets")
            .fetch_one(&mut copy)
            .await
            .unwrap();
        assert_eq!(total, 1);
    }
}

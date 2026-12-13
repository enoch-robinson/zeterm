//! Time-limited read access to an authenticated snapshot. Edits are staged
//! separately, so an idle timeout cannot discard unsaved changes.
use std::{sync::Arc, time::Duration};

use tokio::{sync::Mutex, task::JoinHandle, time::Instant};
use uuid::Uuid;

use super::{LockedVault, Result, SecretString, Vault, VaultError};

struct Open {
    vault: Vault,
    deadline: Instant,
}

pub struct VaultSession {
    state: Arc<Mutex<Option<Open>>>,
    idle: Duration,
    timer: JoinHandle<()>,
}

impl LockedVault {
    /// Decrypt on a blocking worker before starting the idle clock. Cancelling
    /// the caller cannot publish a late result into another session.
    pub async fn open_session(
        self: Arc<Self>,
        passphrase: SecretString,
        idle: Duration,
    ) -> Result<VaultSession> {
        if idle.is_zero() || idle > Duration::from_secs(86400) {
            return Err(VaultError::Limit);
        }
        let vault = tokio::task::spawn_blocking(move || self.unlock(passphrase))
            .await
            .map_err(|_| VaultError::Invalid)??;
        Ok(VaultSession::new(vault, idle))
    }
}

impl VaultSession {
    fn new(vault: Vault, idle: Duration) -> Self {
        let mut deadline = Instant::now() + idle;
        let state = Arc::new(Mutex::new(Some(Open { vault, deadline })));
        let weak = Arc::downgrade(&state);
        let timer = tokio::spawn(async move {
            loop {
                tokio::time::sleep_until(deadline).await;
                let Some(state) = weak.upgrade() else { break };
                let mut guard = state.lock().await;
                let Some(open) = guard.as_ref() else { break };
                deadline = open.deadline;
                if Instant::now() >= deadline {
                    *guard = None;
                    break;
                }
            }
        });
        Self { state, idle, timer }
    }

    async fn access<T>(&self, f: impl FnOnce(&mut Open) -> T) -> Result<T> {
        let mut guard = self.state.lock().await;
        // Check at use as well: the timer may not have been scheduled yet.
        match guard.as_mut() {
            Some(open) if Instant::now() < open.deadline => Ok(f(open)),
            _ => {
                *guard = None;
                Err(VaultError::Locked)
            },
        }
    }

    /// Background reads do not extend the deadline. Keep the callback short;
    /// do not perform network or disk I/O while borrowing a credential.
    pub async fn with_secret<T>(&self, id: Uuid, f: impl FnOnce(Option<&str>) -> T) -> Result<T> {
        self.access(|open| f(open.vault.get(id))).await
    }

    /// Wait for the same deadline that actually clears the credentials.
    pub async fn wait_locked(&mut self) {
        let _ = (&mut self.timer).await;
    }

    /// Project display metadata while the session is live. Never expose the
    /// secret map, and do not renew the session for background refreshes.
    pub async fn directory(&self) -> Result<(zeterm_core::entities::catalog::Catalog, Vec<Uuid>)> {
        self.access(|open| {
            let vault = &open.vault;
            (
                vault.catalog().directory(),
                vault.secrets.keys().copied().collect(),
            )
        })
        .await
    }

    pub async fn credential_count(&self) -> Result<usize> {
        self.access(|open| open.vault.secrets.len()).await
    }

    pub async fn user_activity(&self) -> Result<()> {
        self.access(|open| open.deadline = Instant::now() + self.idle)
            .await
    }

    pub async fn lock(&self) {
        *self.state.lock().await = None;
        self.timer.abort();
    }
}

impl Drop for VaultSession {
    fn drop(&mut self) {
        self.timer.abort();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::time::advance;

    #[tokio::test(start_paused = true)]
    async fn background_reads_do_not_renew_or_revive_access() {
        let idle = Duration::from_secs(10);
        let id = Uuid::new_v4();
        let mut vault = Vault::default();
        vault.put(id, "fixture".to_owned().into()).unwrap();
        let session = VaultSession::new(vault, idle);
        advance(Duration::from_secs(7)).await;
        session.user_activity().await.unwrap();
        advance(Duration::from_secs(5)).await;
        assert!(session.with_secret(id, |s| s.is_some()).await.unwrap());
        advance(Duration::from_secs(5)).await;
        assert!(matches!(
            session.user_activity().await,
            Err(VaultError::Locked)
        ));
        assert!(matches!(
            session.with_secret(id, |_| panic!()).await,
            Err(VaultError::Locked)
        ));
    }

    #[tokio::test(start_paused = true)]
    async fn idle_timer_clears_unattended_state_and_manual_lock_is_immediate() {
        let idle = Duration::from_secs(10);
        let first = VaultSession::new(Vault::default(), idle);
        let second = VaultSession::new(Vault::default(), idle);
        first.lock().await;
        assert!(first.state.lock().await.is_none());
        assert!(second.state.lock().await.is_some());
        tokio::time::sleep(idle + Duration::from_millis(1)).await;
        assert!(second.state.lock().await.is_none());
    }
}

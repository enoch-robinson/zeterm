//! One independent SFTP copy lane per authenticated terminal. The panel can close
//! while the owning pane continues to consume the most recent progress sample.
use async_channel::{Receiver, Sender};
use std::{
    path::Path,
    time::{Duration, Instant},
};
use tokio::sync::watch;
use tokio_util::sync::CancellationToken;
use zeterm_ssh::{CopyProgress, SftpError, SshConnection, TransferDirection};

#[derive(Clone, PartialEq)]
pub struct Plan {
    pub direction: TransferDirection,
    pub name: String,
    pub local: String,
    pub remote: String,
    pub destination_folder: String,
}

#[derive(Clone, Copy, PartialEq, Default)]
pub struct Sample {
    pub bytes: u64,
    pub total: Option<u64>,
    pub rate: u64,
    pub verifying: bool,
    pub paused: bool,
}

#[derive(Clone, Copy, PartialEq)]
pub enum State {
    Waiting,
    Withdrawn,
    NotStarted,
    Active(Sample),
    Complete(u64),
    Conflict,
    Cancelled,
    Denied,
    Interrupted,
    Integrity,
    Unverified,
}

impl State {
    pub fn needs_attention(self) -> bool {
        matches!(
            self,
            Self::Interrupted
                | Self::NotStarted
                | Self::Integrity
                | Self::Unverified
                | Self::Denied
                | Self::Conflict
        )
    }

    pub fn active(self) -> bool {
        matches!(self, Self::Active(_))
    }
}

pub struct Job {
    pub plan: Plan,
    pub stop: CancellationToken,
    pub pause: watch::Receiver<bool>,
    pub events: Sender<State>,
}

impl Job {
    // The SSH worker reaches this checkpoint only between confirmed blocks.
    // Keep the handles open and suspend without polling or holding a watch lock.
    async fn checkpoint(&self, sample: Sample, pause: bool) {
        if pause {
            let mut gate = self.pause.clone();
            let _ = self.events.force_send(State::Active(Sample {
                paused: true,
                ..sample
            }));
            tokio::select! {
                _ = self.stop.cancelled() => return,
                ready = gate.wait_for(|paused| !paused) => {
                    if ready.is_err() {
                        self.stop.cancel();
                        return;
                    }
                }
            }
        }
        let _ = self.events.force_send(State::Active(sample));
    }
}

pub async fn serve(ssh: &SshConnection, jobs: Receiver<Job>) {
    while let Ok(job) = jobs.recv().await {
        let outcome = match copy(ssh, &job).await {
            Ok(n) => State::Complete(n),
            Err(SftpError::FileExists(_)) => State::Conflict,
            Err(SftpError::Io(e)) if e.kind() == std::io::ErrorKind::AlreadyExists => {
                State::Conflict
            },
            Err(SftpError::Integrity) => State::Integrity,
            Err(SftpError::Unverified) => State::Unverified,
            Err(SftpError::Cancelled) => State::Cancelled,
            Err(SftpError::PermissionDenied(_)) => State::Denied,
            Err(_) => State::Interrupted,
        };
        let _ = job.events.force_send(outcome);
    }
}

async fn copy(ssh: &SshConnection, job: &Job) -> zeterm_ssh::SftpResult<u64> {
    let client = tokio::select! {
        biased;
        _ = job.stop.cancelled() => return Err(SftpError::Cancelled),
        opened = tokio::time::timeout(Duration::from_secs(15), ssh.open_sftp()) =>
            opened.map_err(|_| SftpError::Timeout)??,
    };
    let mut start = None;
    let mut last = None::<Instant>;
    let progress = move |event| {
        let (bytes, total, verifying) = match event {
            CopyProgress::Copying(n, total) => (n, total, false),
            CopyProgress::Verifying(n, total) => (n, Some(total), true),
        };
        let now = Instant::now();
        let pause = *job.pause.borrow();
        // Start a new rate window after resuming or changing phase. Time
        // spent waiting for the user must not inflate the remaining time.
        if bytes == 0 || pause {
            start = None;
            last = None;
        }
        let (since, offset) = *start.get_or_insert((now, bytes));
        let elapsed = now.duration_since(since);
        let rate = if elapsed >= Duration::from_millis(500) {
            (bytes.saturating_sub(offset) as f64 / elapsed.as_secs_f64()) as u64
        } else {
            0
        };
        let publish =
            last.is_none_or(|then| now.duration_since(then) >= Duration::from_millis(100));
        if publish {
            last = Some(now);
        }
        if pause {
            start = None;
        }
        async move {
            if publish {
                job.checkpoint(
                    Sample {
                        bytes,
                        total,
                        rate,
                        verifying,
                        paused: false,
                    },
                    pause,
                )
                .await;
            }
        }
    };
    let local = Path::new(&job.plan.local);
    let remote = &job.plan.remote;
    match job.plan.direction {
        TransferDirection::Upload => client.upload_new(local, remote, &job.stop, progress).await,
        TransferDirection::Download => {
            client
                .download_new(remote, local, &job.stop, progress)
                .await
        },
    }
}

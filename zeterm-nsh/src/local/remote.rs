//! A terminal transport on the vault runtime. The UI receives public host
//! metadata, a one-use trust decision and, only after login, bounded PTY queues.
mod address;
use super::{Input, Output, Session};
pub use address::AddressError;
use async_channel::{Receiver, Sender};
use futures::StreamExt;
use portable_pty::PtySize;
use std::{sync::Arc, time::Duration};
use tokio::sync::oneshot;
use uuid::Uuid;
use zeroize::Zeroizing;
use zeterm_core::{
    entities::catalog::{Catalog, Credential},
    errors::ConnectionError,
    traits::TerminalConnection,
};
use zeterm_ssh::{HostKeyVerification, SshConfig, SshConnection};
use zeterm_storage::vault::VaultSession;

#[derive(Clone, PartialEq, Eq)]
pub struct Target {
    pub saved: Option<(Uuid, Credential)>,
    pub name: String,
    pub host: String,
    pub port: u16,
    pub username: String,
    pub identity: String,
}

impl Target {
    pub fn resolve(catalog: &Catalog, id: Uuid) -> Result<Self, Failure> {
        let entry = catalog.hosts().get(&id).ok_or(Failure::Unavailable)?;
        let effective = catalog.effective(id).map_err(|_| Failure::Unavailable)?;
        let (identity, _) = effective.identity.ok_or(Failure::Identity)?;
        let user = catalog
            .identities()
            .get(&identity)
            .ok_or(Failure::Identity)?;
        let host = entry
            .address
            .strip_prefix('[')
            .and_then(|s| s.strip_suffix(']'))
            .unwrap_or(&entry.address);
        if host.is_empty()
            || (host.contains(':') && host.parse::<std::net::Ipv6Addr>().is_err())
            || host
                .chars()
                .any(|c| c.is_whitespace() || c.is_control() || "!*?,|#@[]/".contains(c))
        {
            return Err(Failure::Address);
        }
        match user.credential {
            Credential::PrivateKey(_) => return Err(Failure::Key),
            Credential::Password(key)
                if catalog
                    .identities()
                    .values()
                    .any(|i| i.credential == Credential::PrivateKey(key)) =>
            {
                return Err(Failure::Key);
            },
            _ => {},
        }
        Ok(Self {
            saved: Some((id, user.credential)),
            name: entry.name.clone(),
            host: host.to_owned(),
            port: effective.port.0,
            username: user.username.clone(),
            identity: user.name.clone(),
        })
    }
}

pub struct Attempt {
    pub target: Target,
    pub password: Option<Zeroizing<String>>,
    pub size: PtySize,
    pub events: Sender<Event>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Failure {
    Identity,
    Key,
    Address,
    Unavailable,
    Authentication,
    Blocked,
    Timeout,
    Transport,
}

pub enum Event {
    Changed {
        saved: String,
        received: String,
    },
    Verify {
        algorithm: String,
        fingerprint: String,
        reply: oneshot::Sender<Option<bool>>,
    },
    Connected(Session, Receiver<Output>),
    Failed(Failure),
}

impl Attempt {
    pub async fn start(mut self, vault: Option<&VaultSession>) {
        if self.events.is_closed() {
            return;
        }
        match self.prepare(vault).await {
            Ok(client) => {
                tokio::spawn(connect(client, self.events));
            },
            Err(failure) => {
                let _ = self.events.try_send(Event::Failed(failure));
            },
        }
    }

    async fn prepare(&mut self, vault: Option<&VaultSession>) -> Result<SshConnection, Failure> {
        let t = &self.target;
        if let Some((id, _)) = t.saved {
            let vault = vault.ok_or(Failure::Unavailable)?;
            let (catalog, _) = vault.directory().await.map_err(|_| Failure::Unavailable)?;
            if Target::resolve(&catalog, id)? != *t {
                return Err(Failure::Unavailable);
            }
            vault
                .user_activity()
                .await
                .map_err(|_| Failure::Unavailable)?;
        }
        let path = dirs::data_local_dir()
            .ok_or(Failure::Unavailable)?
            .join("dev.zeterm.desktop")
            .join("known_hosts");
        let mut config = SshConfig::new(&t.host, &t.username)
            .with_host_key_verification(HostKeyVerification::KnownHostsFile(path))
            .with_port(t.port);
        if self.size.cols >= 2 && self.size.rows > 0 {
            config = config.with_terminal_size(self.size.cols, self.size.rows);
        }
        config = match t.saved {
            None => match self.password.take() {
                Some(mut password) => config.with_password(std::mem::take(&mut *password)),
                None => config.with_agent(),
            },
            Some((_, Credential::Agent)) => config.with_agent(),
            Some((_, Credential::Password(key))) => vault
                .ok_or(Failure::Unavailable)?
                .with_secret(key, |s| {
                    s.filter(|p| !p.is_empty()).map(|p| config.with_password(p))
                })
                .await
                .map_err(|_| Failure::Unavailable)?
                .ok_or(Failure::Unavailable)?,
            Some((_, Credential::PrivateKey(_))) => return Err(Failure::Key),
        };
        let prompts = self.events.clone();
        Ok(
            SshConnection::new(config).with_host_key_confirm_callback(Arc::new(
                move |_, _, algorithm, fingerprint, reply| {
                    let _ = prompts.try_send(Event::Verify {
                        algorithm: algorithm.to_owned(),
                        fingerprint: fingerprint.to_owned(),
                        reply,
                    });
                },
            )),
        )
    }
}

async fn connect(mut client: SshConnection, events: Sender<Event>) {
    let result = tokio::select! {
        biased;
        _=events.closed()=>return,
        result=client.connect_once()=>result,
    };
    if let Err(error) = result {
        if let Some((saved, received)) = client.changed_fingerprints() {
            let _ = events.send(Event::Changed { saved, received }).await;
            return;
        }
        let failure = if client.host_key_blocked() {
            Failure::Blocked
        } else {
            match error {
                ConnectionError::Authentication(_) => Failure::Authentication,
                ConnectionError::Timeout => Failure::Timeout,
                _ => Failure::Transport,
            }
        };
        let _ = events.send(Event::Failed(failure)).await;
        return;
    }
    let (stop, shutdown) = async_channel::bounded(1);
    let (input, commands) = async_channel::bounded(128);
    let (send, output) = async_channel::bounded(32);
    let (browse, requests) = async_channel::bounded(2);
    let (jobs, transfers) = async_channel::bounded(1);
    let files = super::files::Remote { browse, jobs };
    if events
        .send(Event::Connected(
            Session {
                stop,
                input,
                files: Some(files),
            },
            output,
        ))
        .await
        .is_ok()
    {
        let _ = send.try_send(Output::Ready);
        let terminal = async {
            tokio::select! {
                biased;
                _=shutdown.recv()=>Output::RemoteEnd(None),
                end=read(&client,&send)=>end,
                end=write(&client,commands)=>end,
            }
        };
        tokio::pin!(terminal);
        let end = tokio::select! {
            end = &mut terminal => end,
            () = async {tokio::join!(super::files::serve(&client,requests), super::transfer::serve(&client,transfers));} => terminal.await,
        };
        let _ = send.send(end).await;
    }
    let _ = tokio::time::timeout(Duration::from_secs(2), client.close()).await;
}

async fn read(client: &SshConnection, send: &Sender<Output>) -> Output {
    let mut stream = client.receive_stream();
    while let Some(packet) = stream.next().await {
        let Ok(bytes) = packet else {
            return Output::Failed;
        };
        if send.send(Output::Bytes(bytes)).await.is_err() {
            return Output::RemoteEnd(None);
        }
    }
    Output::RemoteEnd(client.exit_status())
}

async fn write(client: &SshConnection, commands: Receiver<Input>) -> Output {
    while let Ok(input) = commands.recv().await {
        let result = match input {
            Input::Data(bytes) => client.write(&bytes).await,
            Input::Resize(size) => client.resize(size.rows, size.cols).await,
        };
        if result.is_err() {
            return Output::Failed;
        }
    }
    Output::RemoteEnd(None)
}

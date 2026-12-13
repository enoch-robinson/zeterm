//! Real SSH transport on an ephemeral loopback port, no OS accounts or processes.
use futures::StreamExt;
use russh::{
    Channel, ChannelId, Pty,
    keys::ssh_key::private::Ed25519Keypair,
    server::{self, Auth, Session},
};
use std::{
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    },
    time::Duration,
};
use tokio::{net::TcpListener, time::timeout};
use zeterm_core::traits::{ConnectionInfo, TerminalConnection};
use zeterm_ssh::{AuthMethod, HostKeyVerification, SshConfig, SshConnection};

#[derive(Clone, Copy, PartialEq)]
enum Mode {
    Echo,
    EofFirst,
    EofOnly,
    PendingAuth,
    RejectPty,
    RejectShell,
    Silent,
}

struct Endpoint {
    mode: Mode,
    attempts: Arc<AtomicUsize>,
    auth_started: Arc<tokio::sync::Notify>,
    auth_accepted: Arc<tokio::sync::Notify>,
    shell_accepted: Arc<tokio::sync::Notify>,
    size: (u32, u32),
}

impl server::Handler for Endpoint {
    type Error = russh::Error;
    async fn auth_password(&mut self, user: &str, password: &str) -> Result<Auth, Self::Error> {
        self.attempts.fetch_add(1, Ordering::SeqCst);
        self.auth_started.notify_one();
        if self.mode == Mode::PendingAuth {
            std::future::pending::<()>().await;
        }
        Ok(if user == "fixture" && password == "synthetic" {
            Auth::Accept
        } else {
            Auth::reject()
        })
    }
    async fn auth_succeeded(&mut self, _: &mut Session) -> Result<(), Self::Error> {
        self.auth_accepted.notify_one();
        Ok(())
    }
    async fn channel_open_session(
        &mut self,
        _channel: Channel<server::Msg>,
        reply: server::ChannelOpenHandle,
        _: &mut Session,
    ) -> Result<(), Self::Error> {
        reply.accept().await;
        Ok(())
    }
    async fn pty_request(
        &mut self,
        id: ChannelId,
        _: &str,
        w: u32,
        h: u32,
        _: u32,
        _: u32,
        _: &[(Pty, u32)],
        s: &mut Session,
    ) -> Result<(), Self::Error> {
        self.size = (w, h);
        if self.mode == Mode::RejectPty {
            s.channel_failure(id)
        } else {
            s.channel_success(id)
        }
    }
    async fn shell_request(&mut self, id: ChannelId, s: &mut Session) -> Result<(), Self::Error> {
        match self.mode {
            Mode::Silent => Ok(()),
            Mode::RejectShell => s.channel_failure(id),
            _ => {
                s.data(id, format!("{}x{}", self.size.0, self.size.1))?;
                s.channel_success(id)?;
                self.shell_accepted.notify_one();
                Ok(())
            },
        }
    }
    async fn window_change_request(
        &mut self,
        _: ChannelId,
        w: u32,
        h: u32,
        _: u32,
        _: u32,
        _: &mut Session,
    ) -> Result<(), Self::Error> {
        self.size = (w, h);
        Ok(())
    }
    async fn data(
        &mut self,
        id: ChannelId,
        input: &[u8],
        s: &mut Session,
    ) -> Result<(), Self::Error> {
        if self.size == (120, 40) && input == b"x" {
            for n in 0..=200 {
                s.data(id, vec![n])?;
            }
        }
        if self.mode == Mode::EofOnly {
            return s.eof(id);
        }
        if self.mode == Mode::EofFirst {
            s.eof(id)?;
            s.exit_status_request(id, 37)?;
            return s.close(id);
        }
        s.exit_status_request(id, 0)?;
        s.eof(id)?;
        s.close(id)
    }
}

struct Fixture {
    listener: Arc<TcpListener>,
    attempts: Arc<AtomicUsize>,
    auth_started: Arc<tokio::sync::Notify>,
    auth_accepted: Arc<tokio::sync::Notify>,
    shell_accepted: Arc<tokio::sync::Notify>,
    dir: tempfile::TempDir,
}

impl Fixture {
    async fn new() -> Self {
        Self {
            listener: Arc::new(TcpListener::bind(("127.0.0.1", 0)).await.unwrap()),
            attempts: Arc::default(),
            auth_started: Arc::default(),
            auth_accepted: Arc::default(),
            shell_accepted: Arc::default(),
            dir: tempfile::tempdir().unwrap(),
        }
    }
    fn client(&self, mode: Mode, seed: u8) -> SshConnection {
        self.with_key(mode, Ed25519Keypair::from_seed(&[seed; 32]).into())
    }

    fn with_key(&self, mode: Mode, key: russh::keys::PrivateKey) -> SshConnection {
        let port = self.listener.local_addr().unwrap().port();
        let listener = self.listener.clone();
        let handler = Endpoint {
            mode,
            attempts: self.attempts.clone(),
            auth_started: self.auth_started.clone(),
            auth_accepted: self.auth_accepted.clone(),
            shell_accepted: self.shell_accepted.clone(),
            size: (0, 0),
        };
        tokio::spawn(async move {
            let config = server::Config {
                keys: vec![key],
                ..Default::default()
            };
            let (stream, _) = listener.accept().await.unwrap();
            if let Ok(running) = server::run_stream(Arc::new(config), stream, handler).await {
                let _ = running.await;
            }
        });
        SshConnection::new(
            SshConfig::new("127.0.0.1", "fixture")
                .with_port(port)
                .with_terminal_size(90, 30)
                .with_password("synthetic")
                .with_keepalive(None)
                .with_connect_timeout(Duration::from_secs(2))
                .with_host_key_verification(HostKeyVerification::KnownHostsFile(
                    self.dir.path().join("known_hosts"),
                )),
        )
    }
}

fn approve(connection: SshConnection) -> SshConnection {
    connection
        .with_host_key_confirm_callback(Arc::new(|_, _, _, _, tx| tx.send(Some(true)).unwrap()))
}

#[tokio::test]
#[ignore = "requires OpenSSH ssh-keygen"]
async fn rsa_host_key_survives_a_pinned_reconnect() {
    let f = Fixture::new().await;
    let path = f.dir.path().join("host");
    let generated = std::process::Command::new("ssh-keygen")
        .args(["-q", "-t", "rsa", "-b", "3072", "-N", "", "-f"])
        .arg(&path)
        .status()
        .unwrap();
    assert!(generated.success());
    let key = russh::keys::load_secret_key(path, None).unwrap();
    let first = approve(f.with_key(Mode::Echo, key.clone()));
    first.connect().await.unwrap();
    first.close().await.unwrap();
    let pin = std::fs::read_to_string(f.dir.path().join("known_hosts")).unwrap();
    assert_eq!(pin.split_whitespace().nth(1), Some("ssh-rsa"));
    let known = f.with_key(Mode::Echo, key);
    known.connect().await.unwrap();
    known.close().await.unwrap();
    assert_eq!(f.attempts.load(Ordering::SeqCst), 2);
}

#[tokio::test]
async fn trust_precedes_auth_and_changed_key_never_receives_a_password() {
    let f = Fixture::new().await;
    assert!(f.client(Mode::Echo, 1).connect().await.is_err());
    assert_eq!(f.attempts.load(Ordering::SeqCst), 0);
    let client = approve(f.client(Mode::Echo, 1));
    client.connect().await.unwrap();
    client.close().await.unwrap();
    let known = f.client(Mode::Echo, 1);
    known.connect().await.unwrap();
    known.close().await.unwrap();
    let mut changed = approve(f.client(Mode::Echo, 2));
    assert!(changed.connect_once().await.is_err());
    assert!(changed.host_key_blocked());
    let (saved, received) = changed.changed_fingerprints().unwrap();
    assert_ne!(saved, received);
    assert!(saved.starts_with("SHA256:") && received.starts_with("SHA256:"));
    assert!(matches!(changed.config().auth_method, AuthMethod::None));

    let path = f.dir.path().join("known_hosts");
    let known = std::fs::read_to_string(&path).unwrap();
    for contents in [format!("@revoked {}", known.trim()), "malformed".into()] {
        std::fs::write(&path, contents).unwrap();
        let blocked = approve(f.client(Mode::Echo, 1));
        assert!(blocked.connect().await.is_err());
        assert!(blocked.host_key_blocked());
        assert!(blocked.changed_fingerprints().is_none());
    }
    assert_eq!(f.attempts.load(Ordering::SeqCst), 2);
}

#[tokio::test]
async fn denied_or_unanswered_requests_never_publish_a_session() {
    let f = Fixture::new().await;
    for mode in [Mode::RejectPty, Mode::RejectShell, Mode::Silent] {
        let client = approve(f.client(mode, 1));
        let result = timeout(Duration::from_secs(6), client.connect())
            .await
            .unwrap();
        if mode == Mode::Silent {
            assert!(matches!(
                result,
                Err(zeterm_core::errors::ConnectionError::Timeout)
            ));
        } else {
            assert!(matches!(
                result,
                Err(zeterm_core::errors::ConnectionError::Connection(_))
            ));
        }
        assert!(!client.is_connected());
        assert!(client.connected_at().is_none());
    }
}

#[tokio::test]
async fn terminal_drains_more_than_one_channel_queue_and_reaches_eof() {
    let f = Fixture::new().await;
    let client = approve(f.client(Mode::Echo, 1));
    client.connect().await.unwrap();
    let mut stream = client.receive_stream();
    let first = timeout(Duration::from_secs(3), stream.next())
        .await
        .unwrap()
        .unwrap()
        .unwrap();
    assert_eq!(first, b"90x30");
    client.resize(40, 120).await.unwrap();
    client.write(b"x").await.unwrap();
    let result = timeout(Duration::from_secs(4), async {
        let mut output = Vec::new();
        while let Some(chunk) = stream.next().await {
            output.extend(chunk.unwrap());
        }
        output
    })
    .await
    .unwrap();
    assert_eq!(result, (0..=200).collect::<Vec<u8>>());
    assert_eq!(client.exit_status(), Some(0));
    assert!(matches!(
        client.config().auth_method,
        AuthMethod::Password(_)
    ));
    assert!(!client.is_connected());
    assert!(client.write(b"x").await.is_err());
    client.close().await.unwrap();
}

#[tokio::test]
async fn closing_a_pending_prompt_invalidates_the_reply_and_never_authenticates() {
    let fixture = Fixture::new().await;
    let (send, mut prompts) = tokio::sync::mpsc::channel(1);
    let client = fixture
        .client(Mode::Echo, 1)
        .with_host_key_confirm_callback(Arc::new(move |_, _, _, _, reply| {
            send.try_send(reply).unwrap();
        }));
    let mut attempt = Box::pin(client.connect());
    let mut reply = tokio::select! {
        result=&mut attempt=>panic!("unexpected early completion: {result:?}"),
        reply=prompts.recv()=>reply.unwrap(),
    };
    client.close().await.unwrap();
    assert!(matches!(
        attempt.await,
        Err(zeterm_core::errors::ConnectionError::Disconnected)
    ));
    timeout(Duration::from_secs(2), reply.closed())
        .await
        .unwrap();
    assert!(reply.send(Some(true)).is_err());
    assert!(!fixture.dir.path().join("known_hosts").exists());
    assert_eq!(fixture.attempts.load(Ordering::SeqCst), 0);
}

#[tokio::test]
async fn closing_during_password_authentication_cannot_publish_a_late_session() {
    let f = Fixture::new().await;
    let client = approve(f.client(Mode::PendingAuth, 1));
    let mut attempt = Box::pin(client.connect());
    tokio::select! {
        result=&mut attempt=>panic!("unexpected early completion: {result:?}"),
        _=f.auth_started.notified()=>{}
    }
    client.close().await.unwrap();
    assert!(matches!(
        attempt.await,
        Err(zeterm_core::errors::ConnectionError::Disconnected)
    ));
    assert!(!client.is_connected());
    assert!(client.connected_at().is_none());
}

#[tokio::test]
async fn closing_at_server_success_prevents_late_channel_and_output_publication() {
    // Drive connect in this task so the server can acknowledge success, but
    // the client cannot commit it between the notification and close().
    for after_shell in [false, true] {
        let f = Fixture::new().await;
        let client = approve(f.client(Mode::Echo, 1));
        let checkpoint = if after_shell {
            &f.shell_accepted
        } else {
            &f.auth_accepted
        };
        let mut attempt = Box::pin(client.connect());
        tokio::select! {
            biased;
            _ = checkpoint.notified() => {},
            result = &mut attempt => panic!("connection finished before cancellation: {result:?}"),
        }
        client.close().await.unwrap();
        assert!(matches!(
            attempt.await,
            Err(zeterm_core::errors::ConnectionError::Disconnected)
        ));
        assert_eq!(f.attempts.load(Ordering::SeqCst), 1);
        assert!(!client.is_connected());
        assert!(client.connected_at().is_none());
        assert!(client.write(b"x").await.is_err());
        assert!(client.receive_stream().next().await.is_none());
    }
}

#[tokio::test]
async fn eof_waits_for_late_status_but_not_indefinitely() {
    let f = Fixture::new().await;
    for (mode, expected) in [(Mode::EofFirst, Some(37)), (Mode::EofOnly, None)] {
        let mut client = approve(f.client(mode, 1));
        client.connect_once().await.unwrap();
        assert!(matches!(client.config().auth_method, AuthMethod::None));
        assert_eq!(client.exit_status(), None);
        let mut stream = client.receive_stream();
        client.write(b"x").await.unwrap();
        timeout(Duration::from_secs(2), async {
            while let Some(chunk) = stream.next().await {
                chunk.unwrap();
            }
        })
        .await
        .unwrap();
        assert_eq!(client.exit_status(), expected);
        assert!(!client.is_connected());
    }
}

#[tokio::test]
async fn dropping_one_shot_auth_clears_primary_and_fallback_secrets() {
    let f = Fixture::new().await;
    let mut config = f.client(Mode::PendingAuth, 1).config().clone();
    config.fallback_auth_methods = vec![
        AuthMethod::Password("synthetic".into()),
        AuthMethod::PublicKey {
            key_path: "unused".into(),
            passphrase: Some("synthetic".into()),
        },
    ];
    let mut client = approve(SshConnection::new(config));
    tokio::select! {
        result = client.connect_once() => panic!("unexpected early completion: {result:?}"),
        _ = f.auth_started.notified() => {}
    }
    assert!(matches!(client.config().auth_method, AuthMethod::None));
    assert!(matches!(
        client.config().fallback_auth_methods.as_slice(),
        [
            AuthMethod::None,
            AuthMethod::PublicKey {
                passphrase: None,
                ..
            }
        ]
    ));
}

#[tokio::test]
async fn network_failure_does_not_report_a_host_key_block() {
    let f = Fixture::new().await;
    let client = approve(f.client(Mode::Echo, 1));
    client.connect().await.unwrap();
    client.close().await.unwrap();
    let changed = approve(f.client(Mode::Echo, 2));
    assert!(changed.connect().await.is_err());
    assert!(changed.host_key_blocked());
    drop(f);
    assert!(changed.connect().await.is_err());
    assert!(!changed.host_key_blocked());
}

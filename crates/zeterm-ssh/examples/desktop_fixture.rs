//! Loopback-only SSH endpoint for desktop probes. Pass one private scratch directory.
#[path = "desktop_fixture/files.rs"]
mod files;
use russh::{
    Channel, ChannelId, MethodKind, MethodSet, Pty,
    keys::ssh_key::private::Ed25519Keypair,
    server::{self, Auth, Session},
};
use std::{env, io, path::Path, sync::Arc};
use tokio::{fs, net::TcpListener, sync::Mutex};

// Publish whole decimal values so a concurrent probe never sees a truncated file.
async fn publish(path: &Path, value: u64) -> io::Result<()> {
    let pending = path.with_extension("pending");
    fs::write(&pending, value.to_string()).await?;
    fs::rename(pending, path).await
}

struct Endpoint {
    dir: Arc<Path>,
    attempts: Arc<Mutex<u64>>,
    pending: Option<Channel<server::Msg>>,
    shell: Option<ChannelId>,
    size: (u32, u32),
}

impl server::Handler for Endpoint {
    type Error = russh::Error;

    async fn auth_publickey(
        &mut self,
        user: &str,
        key: server::VerifiedPublicKey<'_>,
    ) -> Result<Auth, Self::Error> {
        let Ok(public) = fs::read_to_string(self.dir.join("agent.pub")).await else {
            return Ok(Auth::reject());
        };
        if user != "read"
            || !russh::keys::PublicKey::from_openssh(&public)
                .is_ok_and(|expected| expected.key_data() == key.public_key.key_data())
        {
            return Ok(Auth::reject());
        }
        fs::write(self.dir.join("signed"), key.algorithm.as_str()).await?;
        Ok(Auth::Accept)
    }

    async fn auth_password(&mut self, user: &str, password: &str) -> Result<Auth, Self::Error> {
        let mut count = self.attempts.lock().await;
        *count = count
            .checked_add(1)
            .ok_or_else(|| io::Error::other("auth-count overflow"))?;
        publish(&self.dir.join("auth-count"), *count).await?;
        drop(count);
        // Keep authentication pending until the UI probe has sent Cancel.
        // A fixed delay can elapse during a slow Broadway screenshot.
        let delay = self.dir.join("delay");
        if fs::try_exists(&delay).await? {
            fs::write(self.dir.join("auth-pending"), b"").await?;
            tokio::time::timeout(std::time::Duration::from_secs(12), async {
                while fs::try_exists(&delay).await? {
                    tokio::time::sleep(std::time::Duration::from_millis(25)).await;
                }
                Ok::<_, io::Error>(())
            })
            .await
            .map_err(|_| io::Error::from(io::ErrorKind::TimedOut))??;
        }
        let deny = fs::try_exists(self.dir.join("deny")).await?;
        Ok(
            if !deny && user == "write" && password == "samplecredential9" {
                Auth::Accept
            } else {
                Auth::reject()
            },
        )
    }

    async fn channel_open_session(
        &mut self,
        channel: Channel<server::Msg>,
        reply: server::ChannelOpenHandle,
        _: &mut Session,
    ) -> Result<(), Self::Error> {
        self.pending = Some(channel);
        reply.accept().await;
        Ok(())
    }

    async fn subsystem_request(
        &mut self,
        id: ChannelId,
        name: &str,
        session: &mut Session,
    ) -> Result<(), Self::Error> {
        if name != "sftp" || self.shell.is_none() {
            return session.channel_failure(id);
        }
        let Some(channel) = self.pending.take().filter(|c| c.id() == id) else {
            return session.channel_failure(id);
        };
        session.channel_success(id)?;
        fs::write(self.dir.join("sftp"), b"").await?;
        tokio::spawn(russh_sftp::server::run(
            channel.into_stream(),
            files::Files::new(self.dir.clone()),
        ));
        Ok(())
    }

    async fn pty_request(
        &mut self,
        id: ChannelId,
        _: &str,
        width: u32,
        height: u32,
        _: u32,
        _: u32,
        _: &[(Pty, u32)],
        session: &mut Session,
    ) -> Result<(), Self::Error> {
        self.size = (width, height);
        session.channel_success(id)
    }

    async fn window_change_request(
        &mut self,
        _: ChannelId,
        width: u32,
        height: u32,
        _: u32,
        _: u32,
        _: &mut Session,
    ) -> Result<(), Self::Error> {
        self.size = (width, height);
        publish(
            &self.dir.join("resized"),
            u64::from(width) * 10000 + u64::from(height),
        )
        .await?;
        Ok(())
    }

    async fn shell_request(
        &mut self,
        id: ChannelId,
        session: &mut Session,
    ) -> Result<(), Self::Error> {
        self.shell = Some(id);
        self.pending.take();
        fs::write(self.dir.join("opened"), b"").await?;
        session.channel_success(id)?;
        session.data(
            id,
            "Session ready\r\nPress x to test input or q to exit.\r\n",
        )
    }

    async fn data(
        &mut self,
        id: ChannelId,
        input: &[u8],
        session: &mut Session,
    ) -> Result<(), Self::Error> {
        if self.shell != Some(id) {
            return Ok(());
        }
        for byte in input {
            match byte {
                b'x' => {
                    fs::write(self.dir.join("received"), b"").await?;
                    session.data(id, "Input received\r\n")?;
                },
                b'q' => {
                    session.exit_status_request(id, 0)?;
                    session.eof(id)?;
                    return session.close(id);
                },
                _ => {},
            }
        }
        Ok(())
    }
}

fn config(seed: u8, method: MethodKind) -> Arc<server::Config> {
    Arc::new(server::Config {
        keys: vec![Ed25519Keypair::from_seed(&[seed; 32]).into()],
        methods: MethodSet::from(&[method][..]),
        ..Default::default()
    })
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let mut args = env::args_os().skip(1);
    let Some(path) = args.next() else {
        anyhow::bail!("usage: desktop_fixture <scratch-directory> [loopback-port]");
    };
    // A restarted fixture must be reachable at the reviewed vault endpoint.
    let port = args
        .next()
        .map(|v| v.to_string_lossy().parse::<u16>())
        .transpose()?
        .unwrap_or(0);
    anyhow::ensure!(args.next().is_none());
    let dir: Arc<Path> = Arc::from(Path::new(&path));
    let count = match fs::read_to_string(dir.join("auth-count")).await {
        Ok(value) => value.trim().parse()?,
        Err(error) if error.kind() == io::ErrorKind::NotFound => 0,
        Err(error) => return Err(error.into()),
    };
    let attempts = Arc::new(Mutex::new(count));
    let method = if fs::try_exists(dir.join("agent.pub")).await? {
        MethodKind::PublicKey
    } else {
        MethodKind::Password
    };
    let original = config(1, method);
    let rotated = config(2, method);
    let listener = TcpListener::bind(("127.0.0.1", port)).await?;
    publish(&dir.join("port"), listener.local_addr()?.port().into()).await?;

    loop {
        let (stream, _) = listener.accept().await?;
        let config = if fs::try_exists(dir.join("rotate")).await? {
            rotated.clone()
        } else {
            original.clone()
        };
        let handler = Endpoint {
            dir: dir.clone(),
            attempts: attempts.clone(),
            pending: None,
            shell: None,
            size: (80, 24),
        };
        let finished = dir.join("finished");
        tokio::spawn(async move {
            if let Ok(running) = server::run_stream(config, stream, handler).await {
                let _ = running.await;
                let _ = fs::write(finished, b"").await;
            }
        });
    }
}

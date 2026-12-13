//! SSH Handler模块
//!
//! 实现 russh 的 client::Handler trait，处理 SSH 连接事件。

use std::path::PathBuf;
use std::sync::Arc;

use parking_lot::Mutex;
use russh::ChannelId;
use russh::client::{Handler, Session};
use russh::keys::{HashAlg, PublicKey, PublicKeyOrCertificate};
use tokio::sync::mpsc;
use tracing::{debug, error, info, warn};

use crate::config::HostKeyVerification;
use crate::known_hosts::KNOWN_HOSTS_FILENAME;
use crate::trust::{self, Decision};

/// SSH 数据接收器类型
pub type DataSender = mpsc::UnboundedSender<Vec<u8>>;
pub type DataReceiver = mpsc::UnboundedReceiver<Vec<u8>>;

/// 主机密钥确认回调结果
/// - `None`: 用户拒绝，中止连接
/// - `Some(true)`: 用户接受，保存到 known_hosts
/// - `Some(false)`: 用户接受，但不保存（临时信任）
///
/// 使用异步通道模式支持 UI 确认对话框
pub type HostKeyConfirmCallback =
    Arc<dyn Fn(&str, u16, &str, &str, tokio::sync::oneshot::Sender<Option<bool>>) + Send + Sync>;

/// 不安全模式标志
/// 当设置为 true 时，跳过所有主机密钥验证（仅用于测试环境）
type InsecureFlag = bool;

/// SSH Handler 状态
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HandlerState {
    /// 初始状态
    Initial,
    /// 已验证主机密钥
    HostKeyVerified,
    /// 已认证
    Authenticated,
    /// 会话已建立
    SessionEstablished,
    /// 已断开
    Disconnected,
}

#[derive(Clone)]
pub(crate) enum Block {
    Unverified,
    Changed { saved: String, received: String },
}

/// SSH 事件处理器
pub struct SshHandler {
    pub(crate) host_key_blocked: Arc<Mutex<Option<Block>>>,
    pub(crate) pending: Option<tokio_util::sync::CancellationToken>,
    /// 数据发送通道（Option 允许在断开时关闭）
    data_sender: Option<DataSender>,
    /// 主机密钥验证策略
    pub host_key_verification: HostKeyVerification,
    /// 是否允许不安全连接（跳过验证）
    allow_insecure: InsecureFlag,
    /// 当前状态
    state: Arc<Mutex<HandlerState>>,
    /// 服务器主机名（用于主机密钥验证）
    server_host: String,
    /// 服务器端口
    server_port: u16,
    /// 主机密钥确认回调（用于首次连接时询问用户）
    host_key_confirm_callback: Option<HostKeyConfirmCallback>,
}

impl SshHandler {
    /// 创建新的 SSH Handler
    ///
    /// # 参数
    /// - `data_sender`: 数据发送通道
    /// - `host_key_verification`: 主机密钥验证策略
    /// - `server_host`: 服务器主机名
    /// - `server_port`: 服务器端口
    /// - `allow_insecure`: 是否允许不安全连接（跳过主机密钥验证，不推荐）
    pub fn new(
        data_sender: DataSender,
        host_key_verification: HostKeyVerification,
        server_host: String,
        server_port: u16,
        allow_insecure: InsecureFlag,
    ) -> Self {
        Self::with_sender(
            Some(data_sender),
            host_key_verification,
            server_host,
            server_port,
            allow_insecure,
        )
    }

    pub(crate) fn with_sender(
        data_sender: Option<DataSender>,
        host_key_verification: HostKeyVerification,
        server_host: String,
        server_port: u16,
        allow_insecure: bool,
    ) -> Self {
        Self {
            pending: None,
            host_key_blocked: Arc::default(),
            data_sender,
            host_key_verification,
            allow_insecure,
            state: Arc::new(Mutex::new(HandlerState::Initial)),
            server_host,
            server_port,
            host_key_confirm_callback: None,
        }
    }

    /// 设置主机密钥确认回调
    pub fn with_host_key_confirm_callback(mut self, callback: HostKeyConfirmCallback) -> Self {
        self.host_key_confirm_callback = Some(callback);
        self
    }

    /// 设置主机密钥确认回调（可变引用版本）
    pub fn set_host_key_confirm_callback(&mut self, callback: HostKeyConfirmCallback) {
        self.host_key_confirm_callback = Some(callback);
    }

    /// 异步等待主机密钥确认
    ///
    /// 当需要用户确认主机密钥时，发送请求到 UI 层并等待响应
    pub async fn request_host_key_confirm(
        &self,
        host: &str,
        port: u16,
        key_type: &str,
        fingerprint: &str,
    ) -> Option<bool> {
        if let Some(ref callback) = self.host_key_confirm_callback {
            let (tx, rx) = tokio::sync::oneshot::channel();

            // 调用回调，传入发送端
            callback(host, port, key_type, fingerprint, tx);

            // 等待用户响应，超时 60 秒
            match tokio::time::timeout(tokio::time::Duration::from_secs(60), rx).await {
                Ok(result) => result.ok().flatten(),
                Err(_) => {
                    warn!("Host key confirmation timed out after 60 seconds");
                    None
                },
            }
        } else {
            warn!("No SSH host confirmation handler; rejecting unknown key");
            None
        }
    }

    /// 获取当前状态
    pub fn state(&self) -> HandlerState {
        *self.state.lock()
    }

    /// 设置状态
    pub fn set_state(&self, new_state: HandlerState) {
        let mut state = self.state.lock();
        debug!("SSH handler state: {:?} -> {:?}", *state, new_state);
        *state = new_state;
    }

    /// 关闭数据发送通道///
    /// 当连接断开时调用此方法，关闭 data_sender，
    /// 使receive_stream() 返回的流能够正常结束。
    fn close_data_sender(&mut self) {
        if let Some(sender) = self.data_sender.take() {
            drop(sender);
            info!("Data sender closed, receive stream will end");
        }
    }

    pub fn known_hosts_path(&self) -> Option<PathBuf> {
        match &self.host_key_verification {
            HostKeyVerification::AutoAccept => None,
            HostKeyVerification::KnownHostsFile(path) => Some(path.clone()),
            HostKeyVerification::Strict | HostKeyVerification::AskOnFirstConnect => {
                dirs::home_dir().map(|home| home.join(".ssh").join(KNOWN_HOSTS_FILENAME))
            },
        }
    }

    async fn lookup(&self, key: &PublicKey, remember: bool) -> Decision {
        let Some(path) = self.known_hosts_path() else {
            return Decision::Blocked;
        };
        let host = self.server_host.clone();
        let port = self.server_port;
        let key = key.clone();
        match tokio::task::spawn_blocking(move || trust::check(&path, &host, port, &key, remember))
            .await
        {
            Ok(Ok(result)) => result,
            _ => {
                error!("Cannot verify or persist SSH host identity");
                Decision::Blocked
            },
        }
    }

    fn block_host_key(&self, reason: Block) -> bool {
        *self.host_key_blocked.lock() = Some(reason);
        false
    }

    async fn verify_host_key_async(&self, key: &PublicKey) -> bool {
        if self.allow_insecure || self.host_key_verification == HostKeyVerification::AutoAccept {
            warn!("SSH host verification explicitly disabled");
            return true;
        }
        match self.lookup(key, false).await {
            Decision::Trusted => return true,
            Decision::Blocked => return self.block_host_key(Block::Unverified),
            Decision::Changed { saved, received } => {
                return self.block_host_key(Block::Changed { saved, received });
            },
            Decision::Unknown if self.host_key_verification == HostKeyVerification::Strict => {
                return false;
            },
            Decision::Unknown => {},
        }
        let Some(remember) = self
            .request_host_key_confirm(
                &self.server_host,
                self.server_port,
                key.algorithm().as_str(),
                &key.fingerprint(HashAlg::Sha256).to_string(),
            )
            .await
        else {
            return false;
        };
        // A second prompt or an external editor could have changed trust while
        // the user was deciding. Even one-time acceptance must recheck.
        match self.lookup(key, remember).await {
            Decision::Trusted => true,
            Decision::Unknown => !remember,
            Decision::Blocked => self.block_host_key(Block::Unverified),
            Decision::Changed { saved, received } => {
                self.block_host_key(Block::Changed { saved, received })
            },
        }
    }
}

impl Handler for SshHandler {
    type Error = russh::Error;

    /// 检查服务器公钥（异步版本）
    ///
    /// 支持异步主机密钥确认，当需要用户确认时会等待用户响应
    async fn check_server_key(
        &mut self,
        presented: &PublicKeyOrCertificate,
    ) -> Result<bool, Self::Error> {
        // A host certificate requires principal, time and CA validation.
        let PublicKeyOrCertificate::PublicKey {
            key: server_public_key,
            ..
        } = presented
        else {
            return Ok(self.block_host_key(Block::Unverified));
        };
        let accepted = if let Some(pending) = self.pending.take() {
            tokio::select! {
                biased;
                _=pending.cancelled()=>false,
                accepted=self.verify_host_key_async(server_public_key)=>accepted,
            }
        } else {
            self.verify_host_key_async(server_public_key).await
        };

        if accepted {
            self.set_state(HandlerState::HostKeyVerified);
            info!("Server key accepted");
        } else {
            error!("Server key rejected");
        }

        Ok(accepted)
    }

    /// 处理通道数据
    async fn data(
        &mut self,
        channel: ChannelId,
        data: &[u8],
        _session: &mut Session,
    ) -> Result<(), Self::Error> {
        debug!("Received {} bytes on channel {:?}", data.len(), channel);

        if let Some(ref sender) = self.data_sender
            && let Err(e) = sender.send(data.to_vec())
        {
            error!("Failed to send data to receiver: {}", e);
        }

        Ok(())
    }

    /// 处理扩展数据（stderr）
    async fn extended_data(
        &mut self,
        channel: ChannelId,
        ext: u32,
        data: &[u8],
        _session: &mut Session,
    ) -> Result<(), Self::Error> {
        debug!(
            "Received {} bytes of extended data (ext={}) on channel {:?}",
            data.len(),
            ext,
            channel
        );

        // 将stderr 数据也发送到主数据流
        if let Some(ref sender) = self.data_sender
            && let Err(e) = sender.send(data.to_vec())
        {
            error!("Failed to send extended data to receiver: {}", e);
        }

        Ok(())
    }

    /// 处理 EOF
    async fn channel_eof(
        &mut self,
        channel: ChannelId,
        _session: &mut Session,
    ) -> Result<(), Self::Error> {
        info!("Channel {:?} received EOF", channel);
        // 关闭数据发送通道，使 receive_stream 能够正常结束
        self.close_data_sender();
        Ok(())
    }

    /// 处理通道关闭
    async fn channel_close(
        &mut self,
        channel: ChannelId,
        _session: &mut Session,
    ) -> Result<(), Self::Error> {
        info!("Channel {:?} closed", channel);
        self.set_state(HandlerState::Disconnected);
        // 确保数据发送通道关闭
        self.close_data_sender();
        Ok(())
    }

    /// 处理通道打开确认
    async fn channel_open_confirmation(
        &mut self,
        channel: ChannelId,
        max_packet_size: u32,
        window_size: u32,
        _session: &mut Session,
    ) -> Result<(), Self::Error> {
        info!(
            "Channel {:?} opened: max_packet_size={}, window_size={}",
            channel, max_packet_size, window_size
        );
        self.set_state(HandlerState::SessionEstablished);
        Ok(())
    }

    /// 处理通道打开失败
    async fn channel_open_failure(
        &mut self,
        channel: ChannelId,
        reason: russh::ChannelOpenFailure,
        description: &str,
        _language: &str,
        _session: &mut Session,
    ) -> Result<(), Self::Error> {
        error!(
            "Channel {:?} open failed: {:?} - {}",
            channel, reason, description
        );
        Ok(())
    }
}

/// 创建数据通道
pub fn create_data_channel() -> (DataSender, DataReceiver) {
    mpsc::unbounded_channel()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_handler_state_initial() {
        let (sender, _receiver) = create_data_channel();
        let handler = SshHandler::new(
            sender,
            HostKeyVerification::AutoAccept,
            "localhost".to_string(),
            22,
            false,
        );
        assert_eq!(handler.state(), HandlerState::Initial);
    }

    #[test]
    fn test_handler_state_transition() {
        let (sender, _receiver) = create_data_channel();
        let handler = SshHandler::new(
            sender,
            HostKeyVerification::AutoAccept,
            "localhost".to_string(),
            22,
            false,
        );

        handler.set_state(HandlerState::HostKeyVerified);
        assert_eq!(handler.state(), HandlerState::HostKeyVerified);

        handler.set_state(HandlerState::Authenticated);
        assert_eq!(handler.state(), HandlerState::Authenticated);
    }

    #[test]
    fn test_create_data_channel() {
        let (sender, mut receiver) = create_data_channel();

        // 发送数据
        sender.send(vec![1, 2, 3]).unwrap();

        // 接收数据
        let data = receiver.try_recv().unwrap();
        assert_eq!(data, vec![1, 2, 3]);
    }

    #[test]
    fn test_handler_with_known_hosts() {
        let (sender, _receiver) = create_data_channel();
        let handler = SshHandler::new(
            sender,
            HostKeyVerification::AskOnFirstConnect,
            "example.com".to_string(),
            22,
            false,
        );
        // 验证 known_hosts 存储已初始化
        assert!(handler.known_hosts_path().is_some());
    }

    #[test]
    fn test_handler_auto_accept_no_store() {
        let (sender, _receiver) = create_data_channel();
        let handler = SshHandler::new(
            sender,
            HostKeyVerification::AutoAccept,
            "example.com".to_string(),
            22,
            false,
        );

        // AutoAccept 模式不需要 known_hosts 存储
        assert!(handler.known_hosts_path().is_none());
    }

    #[test]
    fn test_handler_with_callback() {
        let (sender, _receiver) = create_data_channel();
        let callback: HostKeyConfirmCallback =
            Arc::new(|_host, _port, _key_type, _fingerprint, response_sender| {
                let _ = response_sender.send(Some(true)); // 总是接受并保存
            });

        let handler = SshHandler::new(
            sender,
            HostKeyVerification::AskOnFirstConnect,
            "example.com".to_string(),
            22,
            false,
        )
        .with_host_key_confirm_callback(callback);

        assert!(handler.host_key_confirm_callback.is_some());
    }
}

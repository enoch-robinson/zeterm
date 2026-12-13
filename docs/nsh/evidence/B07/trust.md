# B07 · SSH 主机身份决策

2026-12-12 · Linux。`cargo test --workspace --locked --test handshake_trust`：4 通过、0 失败。使用临时文件与合成 Ed25519 公钥，通过 [russh Handler 入口](../../../../crates/zeterm-ssh/tests/handshake_trust.rs) 验证，不访问真实主机、用户目录或密钥。

1. 询问路径缺少回调、拒绝或超时不再自动放行。暂停时钟下等待 60 秒，迟到回复无法写入。仅本次信任不创建文件。
2. 明确保存后可重新验证；变更密钥直接阻断。OpenSSH `|1|` 哈希名称按端口匹配，撤销优先于同一公钥的其他匹配，格式异常阻断。
3. 确认期间外部写入不同身份，临时与持久信任均拒绝，现有内容不被替换。正常追加保留注释、无关条目及末尾无换行的内容。
4. [实现](../../../../crates/zeterm-ssh/src/trust.rs) 使用 russh 的 OpenSSH 解析器；HMAC-SHA1 仅用于 OpenSSH 哈希主机名查找，向用户显示 SHA-256 指纹。文件操作在阻塞工作线程执行，追加前加文件锁并再次检查，拒绝超过 16 MiB 的文件。锁不能阻止不协作的外部程序直接替换路径。证书颁发机构标记不等同于直接信任裸公钥。

旧显式 `AutoAccept` 和 `allow_insecure` 仍可绕过验证，不应暴露给产品连接路径。此轮未验收实际网络握手、认证取消、受控服务、证书、跨平台文件锁和桌面指纹确认。资产编辑器的旧 `KnownHostsStore` 不是握手信任源。

## 回环 SSH 传输

2026-12-12，Linux，russh 0.56.0。运行 `cargo test --locked -p zeterm-ssh --test loopback_terminal`。使用[临时 TCP 监听与合成 SSH 服务](../../../../crates/zeterm-ssh/tests/loopback_terminal.rs)，仅绑定 127.0.0.1 随机端口，临时信任文件，测试密钥和测试认证值。未调用操作系统账户、真实密钥链或外部主机。

初版 1 通过、2 失败：PTY 被拒仍发布已连接；201 个连续数据包在 4 秒内未到 EOF。russh 同时向 Handler 和容量 100 的 Channel 投递，之前只读 Handler，另一路积满后阻塞。现终端连接直接使用有界 Channel，按 PTY、Shell 顺序等待确认，缓冲抢先到达的输出（上限 1 MiB），认证及通道建立有超时，结束时清除状态。调试格式隐藏认证值。

复测 5 通过、0 失败：

- 未确认拒绝，明确保存后同端口重连，无需再问。替换密钥阻断；四次连接只有两次可信握手进入密码认证。
- 两项取消：等待主机确认时关闭，旧回复失效且不写文件；密码认证等待中关闭，返回断开，不发布会话。
- PTY 拒绝、Shell 拒绝、Shell 无响应分别失败，超时有独立错误，连接时间为空。
- 收到确认前的 90×30 首包，调整到 120×40 后发送一个字节，逐字节核验 201 个包、EOF、断开后禁止写入。

同轮工作区格式、全目标检查、严格 Clippy 通过；工作区 397 通过、0 失败、33 忽略。未测系统 OpenSSH 互操作、远端真实进程、网络断连恢复、桌面指纹弹窗及实际桌面凭据交接。

## 桌面 SSH 交接

2026-12-12 · Linux GTK Broadway，1040×680，russh 0.66.1，Release SHA-256 `36bbe7201463312d0800658c92ad45119bd9173f97dd6be6d54b310e30cb06f0`，切换中性黑主题之前。使用临时 HOME、隔离 D-Bus、合成 age 保险库、127.0.0.1 随机端口与合成 Ed25519 密钥。只保存合成界面。复现：

```sh
cargo build --release --locked -p nsh-app-zeterm-nsh -p zeterm-storage -p zeterm-ssh --bin zeterm --example directory_fixture --example desktop_fixture
python3 -B zeterm-nsh/tools/broadway_probe.py target/ssh.json --ssh target/release/examples/desktop_fixture target/release/examples/directory_fixture --binary target/release/zeterm
```

- [主机](ssh29.list.png) → [继承端口和身份](ssh29.review.png) → [核验指纹](ssh29.verify.png)。Esc、拒绝均无认证、无记录。仅本次信任可建立 Shell，服务端收到尺寸与输入，q 后[退出码 0，末屏保留](ssh29.exit.png)。
- [深色保存](ssh29.dark.png)追加一条绑定端口的记录。受控服务拒绝密码后[重试](ssh29.auth-error.png)成功。取消[断开确认](ssh29.disconnect.png)可继续输入；再次确认后[断开](ssh29.closed.png)，服务端报告连接结束。
- 认证延迟 2 秒，[连接中](ssh29.connecting.png)取消后[返回列表](ssh29.aborted.png)，服务端未收到 Shell 请求。换钥[并列显示两枚指纹并阻断](ssh29.changed.png)，认证计数仍为 5（3 成功、1 拒绝、1 取消）。保险库密文与已保存记录未变化；检查的配置、日志、信任文件中未匹配合成凭据、备注及输出标记。
- Cargo 全目标、严格 Clippy、工作区测试通过，回环 8/8。NSH CLI 独立工作区的 quickjs-jit-stdlib 与 rsa 依赖冲突，未通过。尚未验收系统 SSH Agent、证书、多因素、跨平台互操作、物理设备与恢复。

## 认证取消同步复测

2026-12-12 Linux GTK，Release `f574facfe1eab224380a2253ff997787f4f77ec682e129c0638b626e125e4c01`。相同程序在固定延迟 2 秒的脚本中曾观察到 Shell 打开。原脚本不保证点击时仍处于认证中，截图和调度也占用延迟窗口。

改用显式同步的 desktop_fixture：第五次认证进入等待后发布检查点，探针确认计数为 5、[截取连接中](ssh38.connecting.png)、点击取消，才允许服务端继续；等待连接结束后检查无 Shell 请求、[回到主机列表](ssh38.aborted.png)。[再换钥](ssh38.changed.png)计数仍为 5。结果 `{"authentications":5,"cancelled_before_shell":true,"input_received":true,"unchanged_vault":true,"unchanged_pin":true,"plaintext_markers":false}`。本次修正测试同步，没有改动产品认证代码。认证成功与取消几乎同时到达的边界仍需验证。

### 服务端接受与取消的交界

Linux，russh 0.66.1，隔离目录、临时回环端口。运行 `cargo test --locked -p zeterm-ssh --test loopback_terminal -- --include-ignored`，10/10 通过，含 RSA 3072。新增 `closing_at_server_success_prevents_late_channel_and_output_publication` 在同一任务轮询连接与服务端通知：分别于认证接受、Shell 发送首包并接受时优先处理通知，先关闭再继续轮询。两轮均只认证一次，连接返回 Disconnected，无连接时间、不能写、无首包泄入。仅覆盖服务端刚接受且客户端未提交，未覆盖桌面已经收到 Connected 后与撤销竞争的时序。

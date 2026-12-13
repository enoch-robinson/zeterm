# NSH 0.9 与 SSH 的 RSA 依赖收敛

2026-12-12，Linux x86_64，Rust 1.100.1，NSH 0.9.0 (24aaed6)。

## 原因和边界

NSH 的描述、测试和开发宿主独立解析包含 JS 的工作区。quickjs-jit-stdlib 0.14.2 申请 `rsa ^0.10.0-rc.19` 的 `sha2` 特性；russh 0.66.1 需要稳定版 `^0.10`。0.10.0 已把 SHA-2 改为必选依赖。Cargo 无法在同一兼容范围里同时满足两个约束。

[根配置](../../../../.cargo/config.toml)将 0.10.0 指向[适配包](../../../../zeterm-nsh/tools/nsh-rsa-compat/Cargo.toml)。包只转发特性、重新导出 RustCrypto，并按发布包内的 `.cargo_vcs_info.json` 锁定提交 `48270237f4cd9c75ed511f1079518369f2213892`。比较 crates.io 与 Git 的两个 `src/` 目录，`diff -qr` 无差异。0.9.10 保持独立。补丁必须在根生效：若只在应用目录配置，CLI 运行 Cargo 时会改变根锁文件来源，下次从根运行 --locked 失败。

## 复核

- `cargo tree -e features --manifest-path .nsh/rust/Cargo.toml --locked --offline`（应用目录）：同一适配包下见 quickjs-jit-stdlib 0.14.2、russh 0.66.1 和 ssh-key 0.7.0-rc.13，特性包含 default、encoding、pkcs1v15、sha2、std。
- 根 fmt、全目标 check、严格 Clippy 通过；工作区测试 404 通过，0 失败，33 忽略。测试后再次执行 `cargo metadata --locked --offline --format-version 1` 成功。proc-macro-error2 2.0.1 有未来兼容性警告。
- 应用目录 `nsh check`：checked 24.9s，built 2m22s。首次开发宿主探针在描述程序构建 9m33s 后触及 10 分钟超时。

- Release `1e0ba89654414ed774efd290dc573476049c5f351c1ca6463f234a46d7a8d7a3`：GTK 受控 SSH 回环返回 `{"authentications":5,"cancelled_before_shell":true,"input_received":true,"unchanged_vault":true,"unchanged_pin":true,"plaintext_markers":false}`。首次探针读到前次认证计数；第五次测试开始前清除旧检查点，等待新计数并严格断言 5，取消后仍检查没有打开 Shell。此夹具使用 Ed25519 主机密钥，不能证明 RSA 主机互通。

- 单独执行 `cargo test --locked -p zeterm-ssh --test loopback_terminal -- --include-ignored`，**9 通过、0 失败、0 忽略**。其中 `rsa_host_key_survives_a_pinned_reconnect` 用 OpenSSH ssh-keygen 在临时目录生成 RSA 3072 位密钥，russh 回环服务只提供此密钥，首连批准后核对落盘的公钥类型，再不带审批回调重连成功。两次认证恰好命中两次。此项依赖外部工具，常规测试默认忽略；不是对外部 OpenSSH 服务端的互通认证。

升级时的移除条件见[开发说明](../../../../zeterm-nsh/README.md)。无网络构建之前需先缓存 Git 及子模块。该补丁未改动自动生成的工程或本机注册表。

无 target、无 .nsh 的隔离源码副本（复用离线依赖缓存）中，nsh check 检查 9m26s、构建 8m17s，通过；根 Cargo.lock 前后 SHA-256 均为 `6ed7ad4c1829442002d45e4286a4fc210582e842e2e2e8ffd9bc6471c7ebe10a`。nsh test 与 nsh run 后续任务取消，未获得最终结果。

新主机目录 Release f574facf 的桌面复验中，第五次认证取消后观察到 Shell 打开。两秒固定延迟未能证明点击发生于认证完成前。夹具已改用显式等待取消再释放认证，[同步复测通过](../B07/trust.md#认证取消同步复测)。

## Linux CLI 宿主恢复

应用加入 SSH 和文件子通道后，在当前工作区依次通过 `python3 zeterm-nsh/tools/nsh_linux.py check`、`test`（55/55）与 `run --target linux`。修正文件开关传入的图标类型后，CLI 日志确认运行 Rust 宿主（无 JS 运行时）；在隔离 HOME 下通过快捷打开进入[设置窗口](cli48.png)。GTK Broadway 输出一次 Gdk frame timings 重复提交警告，未阻断操作，尚未验证物理呈现时序。不是对无缓存副本的完整复测。

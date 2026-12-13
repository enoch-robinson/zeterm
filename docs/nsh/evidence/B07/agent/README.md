# SSH Agent · Linux GTK

2026-12-12，OpenSSH 10.6p1，隔离目录和临时 socket，真实 GTK Broadway，Debug 338401bb110ff7b523f1b06d8d25bddc75c10b595ef75afb451e81e0666d0f83。仅合成身份，未读取系统 Agent。

```sh
cargo build --locked -p nsh-app-zeterm-nsh -p zeterm-storage -p zeterm-ssh --bin zeterm --example directory_fixture --example desktop_fixture
for alg in rsa ed25519; do
  python3 -B zeterm-nsh/tools/broadway_probe.py "target/$alg.json" --binary target/debug/zeterm --ssh target/debug/examples/desktop_fixture target/debug/examples/directory_fixture --agent "$alg"
done
```

Ed25519 轮加 `--dark`。[复核](rsa-44.review.png)继承的 Reader 身份与用户名，保存主机指纹，[空 Agent 提示](ed25519-44.empty-agent.png)后确认服务端没有开启 Shell。向本轮独立 OpenSSH Agent 加载新生成的用户密钥，删除临时私钥文件后重试。服务端在签名验证回调中核对公钥和用户名，实际算法为 rsa-sha2-512 与 ssh-ed25519。两轮均无密码请求，[Shell](ed25519-44.agent-shell.png)收到 x，q [正常退出](rsa-44.agent-exit.png)，密文与信任记录不变。密码流程与显式同步取消另测通过。

明暗检查：浮层圆角、12 点辅助字、14 点错误说明无裁切；[悬停](rsa-44.agent-hover.png)与按下的[浅](rsa-44.agent-pressed.png) / [深](ed25519-44.agent-pressed.png)色阶有区别，错误和重试就地呈现。未验读屏、精准时长、硬件令牌、用户证书、Windows 与 macOS。

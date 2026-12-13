# B01 · 本地工作区、资产抽屉与会话活动

2026-12-12，Linux GTK Broadway，NSH 0.9.0。Release SHA-256 `2e1880a5d095bf71a868429975a64cb21baf014eea06854a78c779a4c87eb3df`。

```sh
cargo build --release --locked
python3 -B zeterm-nsh/tools/broadway_probe.py target/workspace.png --workspace --binary target/release/zeterm
```

```text
zeterm parsed bytes: 145
zeterm parsed bytes: 58
Workspace: 4 focus returns, no SIGWINCH or stray input; PTY: [91, 22]
Workspace restart: keyboard launch from Recent and PTY focus OK
```

- 800×568：[首次打开](workspace.home.png) → [资产](workspace.assets.png) → [悬停](workspace.hover.png) → [按住收藏](workspace.pressed.png) → [收藏集合](workspace.favorites.png)。只保存本机入口的收藏及成功启动标记。
- 从收藏启动隔离的真实 PTY。浅色 [活动](workspace.light.pulse.png)、[最近](workspace.light.recent.png)，深色 [活动](workspace.dark.pulse.png)、[最近](workspace.dark.recent.png)。四次 Esc 后子进程每次只读到预期的 x，未收到尺寸变更信号。左上红块是合成进度标记。[正常退出](workspace.exit.png)后保留终端内容。
- 结束应用进程，用同一隔离目录重启。[深色与收藏标记仍在，键盘选中最近](workspace.restored.png)。Ctrl+Shift+B → Tab → ↓ → ↓ → Tab → Enter，启动新进程并收到 x、q。未恢复旧进程。
- 另用调试构建、中文及 GTK 200% 字体核验 [首页](workspace.large-minhome.png)、[资产](workspace.large-minassets.png)、[活动](workspace.large-minpulse.png)；`nsh run --target linux` 原生宿主也能打开抽屉。字体缩放不代表物理高 DPI。
- `cargo fmt --all -- --check`、全目标检查、严格 Clippy、工作区测试（371 通过、33 忽略）、`nsh check`、`nsh test`（38/38）通过。此前 NSH 整套运行时反压关闭测试一次超时，单测连续 30 次通过，已加阶段信息，未调整 3 秒门槛，根因待查。调试探针曾未在 3.5 秒内读到目标尺寸，增加拖动按下和释放前的停留后调试和 Release 均通过。
- GTK 仍提示重复帧时序和配色接口警告。当前仅本机单会话；远端资产、常驻树、传输聚合、读屏、物理帧率和其他平台未验收。

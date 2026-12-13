# B01 · 设置与固定本机资产栏

2026-12-12，Linux NSH 0.9.0，GTK Broadway。Release SHA-256 `cc0b711593a74cbf05760bc88f8054eeb702502acb114c0a30ba565e7bde6744`。

```sh
cargo build --release --locked
python3 -B zeterm-nsh/tools/broadway_probe.py target/pin.json --settings --binary target/release/zeterm
# Settings PTY: [[117, 28], [93, 28], [91, 28], [93, 28]]
```

- [原始数据](pin.json)：同一 PTY 内 `os.get_terminal_size(0)` 读数。[浅色设置](pin.light.png) → [悬停](pin.hover.png) → [按住](pin.press.png) → [深色](pin.dark.png) → [常驻](pin.docked.png)。14 点字，固定后从 117 降到 93 列；拖到 [800 点](pin.compact.png) 时侧栏收起，仍有 91 列；拖回 [1024 点](pin.restored.png) 时自动恢复到 93 列。每次返回仅收到预期的 x，行数保持 28。色块是探针标记。
- 用独立目录和 `/bin/sh` [搜索设置](settings.fromquick.png)，切到 [15 点、深色、固定](settings.darkpin.png)，关闭后从[侧栏](settings.dock.png) [打开终端](settings.run.png)，[活动](settings.info.png)显示 88×26。[退出](settings.pinexit.png)后可重开，保留输出。结束应用进程后用同一目录[重启](settings.restart.png)，[设置仍为深色、15 点、固定](settings.saved.png)。
- 复查：圆角、字号、间距、行对齐、明暗配色、悬停与按压有区别，默认字号下还原按钮禁用，Esc 有焦点环。固定后未选项改用侧栏底色。另在调试构建检查 [800 点中文、200% 字体](settings.prefs.png) 和 `nsh run --target linux`。并行检查初次共用 Broadway 端口导致空白截图，已隔离重跑并复核。
- 复用宿主 Fade 和外观底片，侧栏直接布局。已检查开合和切换终态、无头减少动态路径；未测物理时序、系统减少动态及读屏。GTK 仍有帧时序和配色提示。仅本机单会话，尚未接入分组主机树或多会话。
- `cargo fmt --all -- --check`、工作区全目标检查、严格 Clippy、工作区测试（371 通过、33 忽略）、`nsh check`、`nsh test`（40/40）、Release 通过。

# B01 / B09 · 本地多会话标签

2026-12-12，Linux GTK Broadway、NSH 0.9.0。Release SHA-256 `9157425b42412c2222508fe44f29bdb9c1d63a45c7dac383e1576f427ccbbbfe`。测试只用临时 HOME 和合成内容。

```sh
cargo build --release --locked
python3 -B zeterm-nsh/tools/broadway_probe.py target/tabs.json --tabs --binary target/release/zeterm
# Tabs: input, plain/bracketed paste, background DSR, exit 7 and removal: {'a-small': [91, 20], 'b-small': [91, 20], 'a-alone': [91, 22]}
```

## 双 PTY 输入与生命周期

- 两个独立原始模式子进程逐字节断言。A 收到 a，选取并复制 `first`。新建 B 后 A 在后台发出光标位置查询并收到第 5 行第 17 列的响应，B 只收到 b 和带括号标记的 `first`。[B 浅色](tabs.second.png)
- 切换深色、拖到 800×568。回到 A 之前两边已分别读回 91×20；Ctrl+Tab 返回 A，Shift+Insert 收到不带标记的相同文本。[A 深色](tabs.first.png)
- 点击 B，发送 q 后[退出码 7](tabs.exit.png)。移除 B，A 收到 z，读回 91×22，仍能独立退出。[剩余会话](tabs.remaining.png) · [尺寸原始数据](tabs.json)。调试版另跑 `--paste`，取消、确认、重开隔离通过。跨异步剪贴板读取时切出再切回的竞态由切换代数检查，尚未做延迟注入。
- 用 `/bin/sh` 经[快捷打开](tabs.viaquick.png)及[新建按钮](tabs.third.png)打开第二、三个标签。[确认期间按 Ctrl+Tab](tabs.confirm3.png) 未换目标，Esc [取消后输入](tabs.cancel3.png)。再次确认[关闭第三个](tabs.stop3.png)，[第一个仍接收命令](tabs.survived.png)，[第三个保留退出状态](tabs.closed3.png)。
- 后台自然退出未覆盖[前台状态](tabs.bgexit.png)，切回可见[退出码 6](tabs.bgstatus.png)。已验证[悬停](tabs.hover.png)、[按住](tabs.pressed.png)和选中，圆角、文字、间距和图标对齐，退出时提示符下划线消失。调试版另验 800 点中文、200% 字体[运行](tabs.large.png)和[退出](tabs.large-exit.png)，`nsh run --target linux` 双标签启动。实测 Ctrl+Shift+Tab 在 Broadway 没有切换，采用已验证的 Ctrl+Shift+K / J 作为反向和正向入口。物理动效时序、系统减少动态及读屏未验。

## 十标签短时检查

同一窗口从一个 `/bin/sh` 连续新建至[十个](tabs.ten.png)，Ctrl+Shift+K [后退](tabs.back.png)、Ctrl+Shift+J [前进](tabs.forward.png)、Ctrl+Tab [回绕](tabs.wrap.png)，当前标签自动滚入视野。逐个 `exit`、移除九个，回到[一个](tabs.one.png)。读取 `/proc` 进程及描述符计数：[快照](tabs.counts.json)。

| Shell 数 | 应用 RSS KiB | Shell 合计 KiB | 应用 FD |
|---:|---:|---:|---:|
| 1 | 66768 | 4540 | 13 |
| 10 | 82404 | 44432 | 40 |
| 1 | 83208 | 4316 | 13 |

应用与 Shell 合计增量 54.23 MiB。移除后 FD 恢复，应用 RSS 未回到起点。仅短时抽样，单标签和多标签行数不同，不能据此通过同尺寸稳态资源门禁。仍需反复开关检查增长趋势、填满滚屏以及持续输出下 100 次切换。

## 工程门禁

格式、全目标检查、严格 Clippy、工作区测试（371 通过、33 忽略）、Release、`nsh check`、`nsh test`（41/41）通过。初版 `new tab` 搜索无结果，补齐关键词并通过回归。GTK 偶发重复帧时序提示。仅验证 Linux 本地标签，分屏、跨窗口、布局恢复、远端及其他系统待验。

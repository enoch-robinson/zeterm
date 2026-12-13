# 五空间 · 当前目标和会话切换

2026-12-13，Linux GTK Broadway，Release SHA-256 `b33fe735885ba54084df4b78fc97fec3384bd074c7950205a50cf25e085c4134`。隔离 HOME、合成 PTY、两个独立回环服务，未使用真实主机。

## 运行检查

- [首页](ret201.home.png) / [深色](ret201d.home.png)：标题右侧以提示符、当前窗格、Esc 表达返回目标；点击后原三窗可见，键盘重开首页。沿用紧凑按钮半径、字号与对齐，长名称截断。设置[浅色](ret201.preferences.png) / [深色筛选](ret201d.filter.png)后 Esc，原布局不变，输入到[右下窗格](ret201.resumed.png) / [深色](ret201d.resumed.png)。
- 资产键[悬停](ret201.hover.png) → [按下](ret201.pressed.png) → [当前](ret201.groups.png)，深色[悬停](ret201d.hover.png) → [按下](ret201d.pressed.png) → [当前](ret201d.groups.png)。检查内缩、相邻键位置和无描边选中。截图 y=181 左缘从 x=42 向内收约 1 点；当前键上、下采样红通道浅色 117→89，深色 98→73。即时反馈 120 ms，减少动态时禁用缩放及淡入。截图证明起止状态，未测真屏动画曲线。
- 同时保持 [Build 和 Deploy](pair201.both.png) 在线，从 [Files](pair201.sessions.png) 打开 [SSH 1](pair201.first-files.png)，[切换会话](pair201.switch.png)至 [SSH 2](pair201.second-files.png)，退出后输入，再切回 [SSH 1](pair201.again.png)。[深色双会话](pair201d.sessions.png) / [深色 SSH 2](pair201d.second-files.png)。两端各认证一次，先后列出各自 `/work`，终端按 Deploy、Build 顺序收到输入；检查第二端未提前打开 SFTP，第一端未误收第二端输入，库密文未变。[浅色结果](pair201.json) / [深色结果](pair201d.json)。未覆盖双端同时写入或断线恢复。

## 帧工作量

Linux 7.3.7，Ryzen 7 5825U 虚拟机、虚拟显示、默认字体、1040×680，三轮串行 `--spaces --fps`。监视器覆盖标题返回键，计时轮改用轨道工作台键；无监视器的明暗轮点击标题返回键。NSH 每秒输出滚动窗口统计，以下是 `frame` 工作时间，不含硬件呈现；虚拟时钟报告 30 Hz，不能由此推算真实掉帧数。

| 轮次 | 最差窗口 p95 (ms) | 最大值 (ms) | 超 6.94 ms 的 p95 窗口 |
| --- | ---: | ---: | ---: |
| [1](rate201-1.fps.txt) | 7.19 | 20.87 | 2/15 |
| [2](rate201-2.fps.txt) | 7.17 | 15.32 | 2/15 |
| [3](rate201-3.fps.txt) | 7.52 | 15.50 | 2/15 |

非空窗口 p95 均低于 60/120 Hz 工作预算，但三轮末段均超 144 Hz 预算，单帧峰值也有超限。需在物理屏定位 Files → Settings → Workspace 末段开销并复测；不作为高刷通过结论。

## 复现

沿用[上一轮](../floating/README.md)的构建和 `probe` 函数。每次使用独立输出名，加 `--dark` 复测明暗。

```sh
probe target/zeterm-tmp/duo.json --ssh target/release/examples/desktop_fixture target/release/examples/directory_fixture --multi-remote
for n in 1 2 3; do probe "target/zeterm-tmp/rate-$n.json" --spaces --fps; done
python3 -B zeterm-nsh/tools/verify_broadway.py docs/nsh/evidence/B01/session-routing/rate201-*.json
AWS_LC_SYS_PREBUILT_NASM=1 cargo check --locked --target x86_64-pc-windows-gnu -p nsh-app-zeterm-nsh
cargo check --locked --target aarch64-apple-darwin -p zeterm-core
```

Linux、Windows、macOS 三种 NSH 无头配置验证快捷键、返回目标、待机分屏与存储不变。Windows GNU 应用交叉检查通过；macOS ARM 核心通过，应用受 Apple SDK 和目标编译器缺失阻塞。Windows MSVC、macOS 原生窗口、物理屏及读屏仍待实机。

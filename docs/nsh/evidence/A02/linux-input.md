# A02 · Linux 终端输入、查询与持续输出

2026-12-12，Linux x86_64，AMD Ryzen 7 5825U，共享宿主；GTK 4.24.2 Broadway、NSH 0.9.0、Playwright Python 1.65.3，Chromium 视口 1520×1040，缩放 1，默认跟随系统，Noto Sans Mono 14，行高 20。隔离 HOME、临时合成 PTY 程序、仅回环监听。宿主供电、物理刷新率、真实合成呈现未测。Broadway 仍有重复帧时间警告，一次早期实验退出出现 `double free or corruption (!prev)`，未确定来源，不能据此通过稳定性门禁。

本文保留初测时的失败样本与构建条件。后续字宽修复、合帧复测和解析计数见[后续复测](graphemes.md)；色板调整见[终端色板](../A03/palette.md)。

## GTK 预编辑与终端按键

- 失败（修复前）：Ctrl+Shift+U 后输入十六进制。[预编辑](compose-preedit.png)可见，使用[空格提交](compose-space.png)得到正确 UTF-8；[回车提交](compose-enter-before.png)时却先到达 PTY 一个 `0d`，可能误提交已有命令。
- 通过（当前 Linux 桌面入口）：GTK 窗口捕获阶段对预编辑非空的文本控件，将 Return、退格和 Esc 先交给其原有输入法。只在 GTK 确认处理后停止传播。未自行拼接字符，也未把预编辑文字发给会话。
- [探针](../../../../zeterm-nsh/tools/broadway_probe.py)先取消 `61`，再输入 `4e2dd`、退格、Enter；`6587`、空格；`00e9`、Enter。最后单独按 Enter、退格、Esc、`!`。真实 raw PTY 按字节比对 `中文é` + `0d 7f 1b 21`，验证取消无泄漏、三次提交无额外换行、普通按键仍可用。[结果](compose-fixed.png)。未测外部拼音候选窗口、其他平台或第三方输入法。
- 复现：在仓库根运行 `cargo build --locked --release`，再运行 `python3 zeterm-nsh/tools/broadway_probe.py target/zeterm-tmp/compose.png --compose`。需 GTK Broadway、Python Playwright 和 Chromium。

## 应用查询与备用屏

- 通过：同一 raw PTY 发送 `OSC 10;? BEL` 和 `OSC 11;? BEL`，切换外观后再次发送。[浅色](palette-light.png)为 `#17202B`、`#FCFDFE`，[深色](palette-dark.png)为 `#EFF3FA`、`#0D1015`，与 NSH 实际文字 foreground 和背景 terminal 令牌一致。逐字节回放验证查询和光标报告顺序、BEL/ST 终止符及 OSC 52 隔离。
- tmux 3.8 + Vim 9.2：按[原命令](selection.md)启动 950 ms 后，[输入前截图](tmux-early.png)已有备用屏。第 1.005 秒到第 2.443 秒两次读取 PTY 均为 ECHO 关闭。逐字符间隔 55 ms，[插入文字](early-grid-light.png)完整，退出后[主屏](early-grid-dark.png)未出现输入前缀，Shell 退出码 7。此次未复现最初残留，不能排除在切屏前已发生系统回显。随后在 Release 复现，见下。
- Release 启动后等 100 ms [截图](tmux-fast.png)，读到 177 ms 时 ECHO 已关，退出画面与前次一致。改为 Enter 后立刻逐字输入，2、59、117、174、232、289、518、746、1089、1261、1434 ms 的采样均为 ECHO 开且 socket 不存在。Vim 中仍收到全部文字，但[返回主屏](immediate-grid-dark.png)可见带插入命令 i 的完整前缀。证据符合备用屏启用前内核回显；不能通过删行或丢弃早期输入处理。`tests/local_terminal.rs` 以 PTY 提示符同步两个阶段，核对主屏 ECHO、备用屏关闭 ECHO 后的独立内容、退出后原文和光标恢复。仍未捕获原故障当次的输出切屏边界。

## 字素显示

失败：`python3 zeterm-nsh/tools/broadway_probe.py target/zeterm-tmp/widths.json --widths`。Noto Color Emoji，逐行写 A、样本、查询光标，再写带背景的 B。[12 组结果](widths.json)、[浅色](widths.light.png)与[深色](widths.dark.png)。中文、两种重音、普通文本心形、单人 Emoji 和旗帜等 7 组通过。彩色心形和键帽各占 1 列，人物与电脑、带肤色手势各 4 列，家庭 8 列，预期各 2 列。Alacritty 0.25.1 的 Term::input 与 NSH 0.9.0 的 text_width/segments 逐码点计算宽度，后者在 ZWJ 处切段。修复须统一解析、折行、查询、绘制和复制的字素边界，不能仅调整回报列号。

## 输出探针

仓库根下执行 `python3 zeterm-nsh/tools/broadway_probe.py target/zeterm-tmp/round.json`。每轮重启，调整窗口并在 PTY 核对 144×40，历史上限 10,000 行。1,000 次按键串行等待每次对应的颜色标记。随后每秒写 64 个 16 KiB 混合 ANSI、中英文、重音字符的块，持续 60 秒。块内重复序号避免滚屏漏采；允许合帧。最后核对最终序号 4840 和光标响应 `CSI 1;9 R`，不能据此推出每个中间字节都已渲染。

JSON `samples` 各列为序号、浏览器单调时钟毫秒、从 keydown 到首次在动画帧观察到相应标记的毫秒（非按键则为空）。`frames` 是不同进度标记的可观测更新数。`interval_p95_ms` 是连续更新间隔；`longest_gap_ms` 还含启动输出到首次更新。均受 GTK、Broadway 传输和浏览器采样影响，不是应用渲染工作时长。使用 `--fps` 可单独开启 NSH 监视器（GTK 0.9.0 即使配置 hidden 仍可能绘制面板，见[复核](../B09/memfd.md)），另存 `.fps.txt`，其中 `frame` 是主线程工作毫秒（均值/中位数/p95/最大），每秒记录滚动窗口，不能把各窗口的 p95 平均当成全程 p95。

队列连续可读时，累计解析达 4 ms 后通过 NSH 定时器让出执行机会，保留顺序、背压和退出排空；计时在每个 PTY 块之后检查，不保证单次耗时上界。调试版 2 MiB 合成负载各一次：可观测更新 2 → 106，最长间隔 3633.8 → 596.5 ms，写入用时 3.421 → 7.367 秒。保留吞吐代价，不作为 Release 门禁依据。

### 三轮 Release 代理量

已加入解析预算，尚未接入 GTK 输入修复和颜色查询时的 NSH 版 SHA-256 `b7490089b5a68fdcb1448b2fb5333133962b857f2a03b94e028d1eda6f36fcbe`。每轮 60 MiB。按原始记录重算最近秩分位数，核对编号单调、按键一一对应、末屏序号与光标。三轮[末屏](broadway-1.png) PNG 逐字节一致，去重保留一份。

| 轮次 / 原始值 | 写入秒 | 键 p95 ms | 键 p99 ms | 可观测更新 | 间隔 p95 ms | 最长间隔 ms |
|---|---:|---:|---:|---:|---:|---:|
| [1](broadway-1.json) | 60.0001 | 57.4 | 64.8 | 3367 | 26.4 | 269.3 |
| [2](broadway-2.json) | 60.0001 | 61.1 | 64.9 | 3151 | 33.2 | 265.1 |
| [3](broadway-3.json) | 60.0002 | 67.9 | 87.8 | 1743 | 71.1 | 1221.7 |

代理量失败：最差第 3 轮 67.9/87.8 ms，超过 32/50 ms。共享宿主同期有构建和其他诊断负载，特别是第三轮；未剔除。三轮都不是物理屏幕或 60 Hz 门禁验收。

### 合帧前 Release 主线程测量

Release SHA-256 `4f650f8c62d363eb8e2d309a69f8e1c669e8b82949aa00111d66b2dd65e81a02`，同一命令加 `--keys 10 --seconds 60 --fps`，按键仅用于预热。NSH 日志报告刷新率为 30 Hz；即使设为 hidden，三张末屏在右上角 x=968–1254、y=122–200 内仍有差异，其余像素一致。每轮 62,914,560 字节，序号 3850 和末尾光标均正确。保留所有日志，包括启动、调度阻塞、同期其他测试的影响。

| 轮 / 原始耗时 | 样本行 | 最差窗口 frame p95 ms | frame 最大 ms | 最长标记间隔 ms | 进度 / 末屏 |
|---|---:|---:|---:|---:|---|
| [1](nsh-1.fps.txt) | 61 | 208.64 | 1189.30 | 5666.5 | [数据](nsh-1.json) / [图](nsh-1.png) |
| [2](nsh-2.fps.txt) | 65 | 75.39 | 289.67 | 259.2 | [数据](nsh-2.json) / [图](nsh-2.png) |
| [3](nsh-3.fps.txt) | 62 | 318.08 | 2571.06 | 5606.6 | [数据](nsh-3.json) / [图](nsh-3.png) |

失败：存在秒级停顿。共享宿主及 Broadway 帧时间警告限制归因；不能以写入速率或解析器基准代替 UI 流畅性。下一步在真实合成器隔离负载，区分批次提交、主线程执行及宿主调度，补齐解析计数和切换测试。

## 工程复验

`cargo fmt --all -- --check`、`cargo check --workspace --all-targets --locked`、`cargo clippy --workspace --locked -- -D warnings`、`cargo build --locked --release` 通过。隔离 HOME 运行 `cargo test --workspace --locked`：354 通过、0 失败、33 忽略。应用目录 `nsh check && nsh test` 通过，14/14，含上述 Rust 测试中的 10 项。

# A02 · 终端组件选型

核对本机实际解析的 `nsh-base 0.9.0` 源码，区分两条独立路径：

- `nsh-platform-tui`：把 NSH 应用画到一个已有终端，不能替代 Shell 的伪终端。
- `nsh-base/src/term/mod.rs`：feature `term` 下有可嵌入的 `terminal()`。它用虚拟列表显示网格，`TerminalApi::write_bytes` 可接收分块原始输出，`TerminalEvent::Data` 回传输入及设备响应，`Resize` 提供列和行。默认组合输入仅提交最终文本，适合中文输入法。

初测组合原生视图、内置 `VtEmulator` 与 MIT 许可的 `portable-pty 0.9.0`。后者提供系统 PTY、尺寸调整和子进程句柄；SSH 将复用同一视图，独立实现字节通道。下文记录组合字形实测后的选型调整。

源码 `src/term/vt.rs` 支持备用屏、宽字符、括号粘贴、颜色和查询回复。源码覆盖不等于实际程序兼容。若组合字形、鼠标协议、滚屏重排或吞吐实测不达标，先通过 `TerminalEmulatorFactory` 接入现有 alacritty_terminal 对比，保留原生控件及输入路径。只有绘制本身无法达标才评估自定义原生视图。

## 复现

在 `zeterm-nsh/` 运行 `cargo test --test local_terminal`。Unix 测试启动真实 /bin/sh，检查标准流均为 TTY、调整为 101 列 31 行、输入中文和重音字符、切换备用屏，再逐字节送入 NSH 模拟器。核对的是子进程报告的窗口尺寸和主屏内容，不覆盖 GUI 或输入法。

2026-12-12，Linux x86_64，NSH 0.9.0 + portable-pty 0.9.0：`shell_receives_resize_and_input_and_restores_primary_screen ... ok`，1 passed，0 failed，0.07 秒。这是后端回路结果，尚未覆盖窗口内输入。

后续需在三桌面实际对比全屏程序、IME、输出压力、帧耗时与内存，Windows 另验 ConPTY。

## Linux 窗口端到端检查

2026-12-12，GTK 4.24.2 原生宿主，Broadway 显示服务仅绑定回环地址，渲染器为 broadway。以隔离 HOME 启动应用，点击 Open local shell，经真实键盘输入 `echo Zeterm; stty size`，得到 Zeterm 和 28 行 117 列。点击 Dark 后不重新点击终端，输入 `echo active; exit 7`，保留旧输出，新增 active、logout，状态切为 Exited · 7。见[浅色连接](linux-shell.png)与[深色退出](linux-dark.png)窗口上部裁图。

同版 `cargo test --locked --offline` 通过 3 项：PTY/VT 回路、退出前排空输出、双主题对比度。GTK 有 frame timings 和 color scheme 警告，需在桌面合成器复查。当前仅验证首个连接切片，主题持久化、动效、窄屏和键盘导航未验收。

### 后续实测：窄屏与全屏应用

初次 NSH 无头运行在默认 390 点视口无法找到 Ready。工具栏改为分组换行，状态组保留最小宽度。Linux GTK 实际拖动窗口从 1024 缩至 390 点，状态、三态主题及打开按钮均可见，见[窄窗口](narrow.png)。320 点及测试运行器结果单独核验。

在同一宿主启动 `vim -Nu NONE -i NONE -n -X`（Vim 9.2），进入插入模式输入文本，Esc 后执行 `:q!`。返回原 Shell 时备用屏内容未泄漏，输入 `echo restored` 正常回显。见 [Vim 备用屏](vim.png) 和[退出后主屏](vim-exit.png)。此项只覆盖 Vim 基础切屏及键盘输入。

`cargo test --offline --locked --lib` 两项通过（0.34 秒）。其中有界输出检查从真实 PTY 接收 65,537 条定长记录，共 1,048,592 字节，按序验证每条内容和退出码。该测试验证传输完整性，不测绘制帧率。

## 逐字节对照与桌面适配

2026-12-12，Linux x86_64。`cargo run --locked --example vt_compare` 对同一 80×24 网格逐字节写入，比较首行原文和光标列。两端通过 NSH 的 `TerminalEmulator` 接口读取。

| 样本 | NSH 0.9.0 原文 | Alacritty 0.25.1 适配后原文 | 两者列数 |
|---|---|---|---|
| 中文 café（预组） | 通过 | 通过 | 9 |
| 中文 cafe + U+0301 | 失败 | 通过 | 9 |
| A❤ + U+FE0F + B | 失败 | 通过 | 3 |
| a👩‍💻b（ZWJ） | 失败 | 通过 | 6 |
| 🇨🇳 | 通过 | 通过 | 2 |
| 终端 · 42 | 通过 | 通过 | 9 |

初版选择通过 `TerminalEmulatorFactory` 接入 Alacritty，保留 NSH 原生视图、输入与滚动。两者均为 Apache-2.0，portable-pty 为 MIT。Alacritty 沿用旧版依赖，关闭默认 serde 特性；包体增量与其他平台维护成本尚未验证。`src/grid.rs` 将可见行按样式分段，保留零宽附加符号，禁止程序通过 OSC 52 读写剪贴板。NSH 每次读取后取走事件；因无定时回调，同步更新在读取边界刷新，跨块原子性待验证。随后确认组合 Emoji 的光标列数与绘制边界均有错位。

现行方案见[字素网格与刷新节奏复测](graphemes.md)：应用内适配 NSH 原生终端视图，直接构造 Grid，共享字素度量并合并连续绘制。

`cargo test --locked --test grid` 3/3 通过：每个切分位置的 Unicode 与真彩、隐藏光标坐标和查询回复、方向键和括号粘贴模式、剪贴板查询、滚屏上限、备用屏和重置。`tests/local_terminal.rs` 通过真实 PTY 验证了分解重音输入。Linux GTK 实际窗口读取测试文件，[浅色网格](grid-light.png)中两种 café 均带重音，`stty size` 输出 28 117；切换到[深色网格](grid-dark.png)后继续输入并退出，状态为 7。GTK 仍报告帧时间和颜色方案警告。文件回放不能证明 IME 候选窗、选区复制、Emoji 宽度、ANSI 颜色对比度或帧耗时通过。

### 进程与描述符

`cargo test --locked --lib repeated_sessions -- --nocapture`：Linux 独立测试进程交替显式关闭、释放最后一个输入句柄，各 50 次。逐次核查直接子进程 PID 已离开 /proc，前后统计 /proc/self/fd。输出 `100 shells reaped; descriptors: 4 -> 4`。不覆盖不读取输入时的大块阻塞写、后台孙进程与 Windows 句柄。
### 嵌套全屏程序

在新网格中执行 `tmux -S ./test.sock -f /dev/null new 'vim -Nu NONE -n -i NONE -X'`，临时 HOME、独立 socket。首次在启动后约 950 ms 输入，退出时主屏带有输入前缀；尚不能排除提前输入发生在 TTY 切换前。复测在 4.3 秒时截图确认已进入备用屏，再输入，见 [Vim 插入模式与 tmux 状态行](tmux-vim.png)。切到深色，Esc、`:q!` 后[主屏](tmux-exit.png)仅有命令和 tmux 退出提示，`echo restored; exit 7` 回显正确。在独立 Python PTY 直接运行同一 tmux 3.8 / Vim 9.2 命令，两种时序均已关闭 TTY 回显、进入备用屏，未复现残留。需进一步区分真实窗口启动负载及 Shell、PTY、VT 的时序。

## Linux Release 解析性能

`cargo build --locked --release --example vt_replay` 后连续运行 `target/release/examples/vt_replay` 三次。每轮顺序为 NSH、Alacritty 适配器；同一 144×40 网格、10,000 行历史、每条 64 字节（含真彩、中文和重音），每块最多 16,381 字节，每种实现总计 62,914,560 字节。六次均验证了保留行数 10,040 及其中所有非空行的序号与文字前缀。计时仅含内存回放和解析，不含校验、PTY、用户输入或绘制。

| 轮次 | 实现 | 秒 | MiB/s | feed p95 ms | feed p99 ms |
|---|---|---:|---:|---:|---:|
| 1 | NSH | 1.241 | 48.36 | 0.372 | 1.840 |
| 1 | Alacritty | 0.925 | 64.85 | 0.322 | 0.452 |
| 2 | NSH | 1.482 | 40.50 | 0.586 | 3.187 |
| 2 | Alacritty | 0.956 | 62.76 | 0.377 | 0.479 |
| 3 | NSH | 1.357 | 44.23 | 0.513 | 1.711 |
| 3 | Alacritty | 1.542 | 38.91 | 1.592 | 3.339 |

较早单独测 NSH 的吞吐为 68.48、68.76、66.44 MiB/s。共享宿主负载未隔离，本组 Alacritty 最慢轮为 38.91 MiB/s，不能断言更快。切换依据为原文保真；质量门禁的 60 Hz 呈现、输入延迟、空闲资源仍未测。

### 单会话空闲采样（工作区合并前的 NSH 版）

Linux 7.3.7-300.fc45.x86_64，Release SHA-256 `2e5618ce231f4210d0a718cd3e91853ce3ccae6683e220ec443b9cf3d854c1c5`，Noto Sans Mono 14 点、行高 20 点、默认跟随系统，GTK Broadway。无物理刷新率与供电状态证据，结果仅作 Linux 宿主诊断。首次通过键入重定向命令获取 Shell PID 时未生成文件，该次无效。

改为读取应用各线程的 `/proc/<pid>/task/*/children`，核对唯一 /bin/sh 的可执行文件、隔离工作目录及标准输入 PTY。预检默认窗口为 117×28；将右下角拖动 +227、+240 点后从 PTY 读回 144×40。测量前检查实际尺寸，不符合则终止该轮。

每轮重启应用，稳定 60 秒后每 5 秒取样，含首末共 61 点。每行依次为单调时钟经过秒数、应用累计 CPU 秒、应用 RSS MiB、Shell 累计 CPU 秒、Shell RSS MiB。读 /proc/<pid>/stat 的第 14、15、24 字段，按系统时钟频率及页大小换算。单核占用为 CPU 秒增量除以实际经过秒数 × 100%。分列 Shell，不含外部显示服务和自动化工具。[原始 183 个样本](idle.csv)。

| 轮 | 秒 | 应用峰值 MiB | Shell 峰值 MiB | 同时刻合计峰值 MiB | 单核平均 CPU |
|---|---:|---:|---:|---:|---:|
| 1 | 300.343 | 63.313 | 4.051 | 67.363 | 0.00% |
| 2 | 300.241 | 61.496 | 4.160 | 65.656 | 0.00% |
| 3 | 300.206 | 61.973 | 4.266 | 66.238 | 0.00% |

三轮应用与 Shell 的 CPU 累计计数均未增加，表示低于本次采样分辨率。最差一轮合计峰值 67.363 MiB。均为新应用，未运行旧界面。

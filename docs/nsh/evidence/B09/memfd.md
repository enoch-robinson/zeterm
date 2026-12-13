# B09 · GTK 定时回调慢写与探针隔离

2026-12-12，Linux，环境与[上轮恢复与切换](restore.md)一致。测的是合成数据、隔离 HOME 和两个真实 PTY。两种显示后端分开报告。

## 文件与调用栈

旧 Release `cae217e3b25cac05056acf83f9481423a37f99931688c0a454ac51405a2eefb3`。仅附加到 GTK 主线程，在首个流式标记出现后、开始切换前执行；限制字符串输出为 0，不采集输入或输出内容：

```sh
DEBUGINFOD_URLS='' strace -p "$gtk_pid" -s 0 -yy -tt -T -e trace=write -k -o "$TMPDIR/gtk-write"
```

- 广覆盖轮主线程 7,650 次 `writev`（X11 套接字为主），65 次 `write`，最长 `write` 30.125 ms。窄化至 `write` 并记录栈，捕获[一次 585.869 ms 的 396 字节写入](stderr-stack.txt)。目标是 fd 2 → `target/zeterm-tmp/#3590812 (deleted)`，即父进程重定向的 `TemporaryFile`。不是布局快照 `storage.json`。
- 栈自下而上为 GLib 主循环 → `g_timeout_dispatch` → Zeterm 的五个未符号化地址 → libc `__write`。Release 去符号，无法仅凭地址确认全部 Rust 函数。结合约每秒一次、长度与 NSH 输出一致，源码 `nsh-platform-linux-0.9.0/src/fps.rs:672–700` 的 `start_logging` 用 `timeout_add_local` 触发 `log_line`，后者向 `nsh::fps` 记录统计，应用 `env_logger` 默认同步输出至 stderr。
- 首次调用栈追踪中跟踪器阻塞，应用清理超时，已回收该轮隔离进程；禁用调试符号网络查询后采集成功。跟踪会引入 `ptrace_stop`，`-T` 包含调度和跟踪影响。这证明存在同步写磁盘路径，不能证明该次耗时全部来自设备，更不能反推此前 625 ms 或 1,600.757 ms 样本的文件。

## 监视器本身的开销

复核[虚拟显示](persistent-x11.png)和[浏览器](memfd-broadway3.png)末屏发现，即使设置 `NSH_FPS=hidden`，GTK 宿主右上仍绘制 FPS 面板。NSH 0.9.0 的 `nsh-platform-linux/src/surface.rs:411–423` 启用统计时在存在 overlay 的情况下调用 `fps::show`。面板未遮挡左侧标记，但会增加工作量和改变截图，不能用整屏哈希判断这些插桩轮次的终端一致性。已修正文档。关闭帧监视器时不传 `--trace` / `--fps`。

## 修正与复测方式

[两套探针共用](../../../../zeterm-nsh/tools/broadway_probe.py) Linux `memfd_create`，仅把诊断 stderr 移出磁盘临时目录。PTY、NSH 帧统计、实际布局写入和最终数据文件均保留。X11 每隔至少 100 ms 记录真实采样时刻、两个线程的等待点和 GTK 系统调用编号；仅 x86-64 对写调用标记描述符类别，不保存 `/proc` 参数。3 秒超时保留已完成样本和本次停顿现场，不能计入完整轮次。

固定中间 Release `92447d12b6ddd8fd508cc44ca16d5d811fa5b24057456829dd4f5f1cba982a3f`，含 A03 控件与标签视图拆分，早于窗格槽位变更。无调试器，X11 与 Broadway 交替串行；每轮 1 MiB/s、60 秒、100 次切换。与旧版并非单变量对照。

```sh
for i in 1 2 3; do
  python3 -B zeterm-nsh/tools/xvfb_switch.py target/memfd-x11-$i.json --trace
  python3 -B zeterm-nsh/tools/broadway_probe.py target/memfd-broadway$i.json --switch --seconds 60 --fps
done
python3 -B zeterm-nsh/tools/verify_broadway.py target/memfd-*.json
```

单位 ms。所有完整轮次都已检查 100 次交替、流式编号严格递增、末标记 3840、DSR 和解析量 62,914,593 字节。NSH 窗口 p95 与按键至可见的 p95 不是同一指标。

| 样本 | p50 | p95 | p99 | 最大 | frame p95 窗口中位 / 最差 | layout / paint 最差窗口 p95 |
|---|---:|---:|---:|---:|---:|---:|
| [memfd-x11-1](memfd-x11-1.json) · [帧](memfd-x11-1.fps.txt) · [末屏](memfd-x11-1.png) | 28.172 | 65.91 | 93.131 | 804.728 | 9.72 / 24.88 | 11.32 / 27.02 |
| [memfd-x11-2](memfd-x11-2.json) · [帧](memfd-x11-2.fps.txt) · [末屏](memfd-x11-2.png) | 27.315 | 42.529 | 45.822 | 46.744 | 7.95 / 47.37 | 7.24 / 40.31 |
| [memfd-x11-3](memfd-x11-3.json) · [帧](memfd-x11-3.fps.txt) · [末屏](memfd-x11-3.png) | 37.641 | 69.433 | 846.856 | 1387.792 | 12.78 / 24.76 | 12.67 / 29.36 |
| [memfd-broadway1](memfd-broadway1.json) · [帧](memfd-broadway1.fps.txt) · [末屏](memfd-broadway1.png) | 86.8 | 271.2 | 355.5 | 393.200 | 6.495 / 25.31 | 3.32 / 155.38 |
| [memfd-broadway3](memfd-broadway3.json) · [帧](memfd-broadway3.fps.txt) · [末屏](memfd-broadway3.png) | 116.4 | 302.5 | 349 | 368.900 | 5.79 / 28.56 | 8.66 / 72.04 |
| [memfd-broadway4](memfd-broadway4.json) · [帧](memfd-broadway4.fps.txt) · [末屏](memfd-broadway4.png) | 121.4 | 265.7 | 371.6 | 431.900 | 4.8 / 14.24 | 2.4 / 48.85 |
| [persistent-x11](persistent-x11.json) · [帧](persistent-x11.fps.txt) · [末屏](persistent-x11.png) | 21.807 | 35.611 | 43.008 | 65.673 | 7.69 / 21.55 | 4.5 / 23.1 |
| [persistent-x11-2](persistent-x11-2.json) · [帧](persistent-x11-2.fps.txt) · [末屏](persistent-x11-2.png) | 21.656 | 34.474 | 46.59 | 61.010 | 6.68 / 17.46 | 4.37 / 21.88 |
| [persistent-x11-3](persistent-x11-3.json) · [帧](persistent-x11-3.fps.txt) · [末屏](persistent-x11-3.png) | 21.836 | 33.638 | 40.775 | 42.994 | 6.48 / 16.07 | 4.25 / 16.79 |

## 观测边界

X11 启动独立驱动时，第 1 轮第 78 次切换 804.728 ms，驱动返回耗时 675.936 ms。第 3 轮第 45 次 1387.792 ms，驱动返回耗时 1371.844 ms；第 56、73 次同样在命令返回前已超过 100 ms。三轮驱动命令 p95 分别为 18.653、10.490、24.056 ms。轮询从命令完成后才开始，驱动耗时可与应用响应重叠，不能从总时间扣除后宣称为应用延迟。采样时间也表明这些等待点都在驱动返回之后，不能据此定位返回之前的调用。

Broadway 第 2 轮在 100 次切换全部观测完之前流式端已结束，原正确性门槛拒绝该轮，未生成完整统计。探针随后增加 `.overrun.json` 保存同类超时的时间样本；补测编号 4，失败轮不计作通过。

按方向拆分，Broadway 三轮切向静态端 p95 为 84.9 / 90.5 / 91.3 ms，超 100 ms 分别 0 / 2 / 2 次。切向流式端 p95 为 292.2 / 332.8 / 352.7 ms，**150 次全部超过 100 ms**。下文用新版本分段追踪消息到达后的工作。

Broadway 三轮分别匹配 50/50 次切回流式端，首条 ≥64 KiB 消息到达 p95 为 83.3 / 96.2 / 101.5 ms，到达后至标记可见 p95 为 225.7 / 255.0 / 255.8 ms。包长只是代理量，不能证明每条消息对应哪一帧，分位数也不能相加。总切换 p95 最差 302.5 ms，未过 100 ms 门槛。

## 持久驱动对照

同一 Release 和隔离 Xvfb，追加三轮 `--trace --libxdo libxdo.so.4`，用一个私有连接发出同样的零延迟组合键。仍用 xdotool 初始化焦点和尺寸。未带编号的 persistent-x11 是第一轮。键盘调用 p95 依次 3.954 / 2.963 / 2.999 ms，三轮最差单次 7.837 ms。标记可见 p95 最差 35.611 ms，最大 65.673 ms，300 次中未见 >100 ms。合成回放不再每次启动进程，但不是对生产应用的性能修改；三轮未复现长尾不证明已消除。frame 最差窗口 p95 21.55 ms，仍超过 16.7 ms 预算。保留独立进程版作为对照，未核验物理桌面呈现。


## 窗格槽位调整后复测

2026-12-12，Release `655270a93d09a634b297c36be28746cd428bea120f2cec4218f8f0ce0008f766`，同一 144×40 工作负载。下列两组均未开启 NSH FPS。X11 使用持久连接、无帧跟踪；Broadway 在隔离浏览器端记录分段时间。所有完整轮次均解析 62,914,593 字节且通过末标记和光标校验。

```sh
python3 -B zeterm-nsh/tools/xvfb_switch.py target/slot-x11-1.json --libxdo libxdo.so.4
python3 -B zeterm-nsh/tools/broadway_probe.py target/slot-batches.json --switch --seconds 60 --display-trace
python3 -B zeterm-nsh/tools/verify_broadway.py target/slot-x11-1.json target/slot-batches.json
```

| 直接帧缓冲 | p95 ms | p99 ms | 最大 ms |
|---|---:|---:|---:|
| [1](slot-x11-1.json) · [末屏](slot-x11-1.png) | 33.974 | 36.951 | 54.965 |
| [2](slot-x11-2.json) · [末屏](slot-x11-2.png) | 39.697 | 50.111 | 57.613 |
| [3](slot-x11-3.json) · [末屏](slot-x11-3.png) | 32.223 | 38.713 | 45.418 |

300 次没有超过 100 ms，三张末屏 SHA-256 均为 `fb7a3a1434077ec21b1c11041ddfedf56fda8d2ccce2a69f35410c0d2e643e7f`。仅限虚拟显示。

### Broadway 分段追踪

新增 `--display-trace`。用弱引用按对象身份关联 ≥64 KiB 消息与其最终解析批次，只保留浏览器时钟时间，不保存消息内容。按键到标记区间内只有一批完整记录时才用于分段，三轮各匹配 50/50 次切向流式端。`handleCommands` 包含节点构造等工作；其返回至 `handleDisplayCommands` 开始之间包含同批后续工作、纹理解码以及等待动画帧，不能直接当作 GPU 耗时。DOM 列仅指同步调用时长，不包含以后发生的布局与合成。单位 ms、各列独立 p95，不相加。

| 样本 | 总切换 | 流式端 | 到消息 | 分派等待 | 最后一次解析 | 批次等待 | DOM | 至标记 |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| [1](slot-batches.json) · [末屏](slot-batches.png) | 252.7 | 255.6 | 72.1 | 0.1 | 96.0 | 106.3 | 0.7 | 22.7 |
| [2](slot-batches-2.json) · [末屏](slot-batches-2.png) | 183.7 | 208.8 | 69.1 | 0.1 | 54.4 | 78.5 | 0.6 | 21.2 |
| [3](slot-batches-3.overrun.json) | 超出时间窗 | — | — | — | — | — | — | — |
| [4](slot-batches-4.overrun.json) | 超出时间窗 | — | — | — | — | — | — | — |
| [5](slot-batches-5.json) · [末屏](slot-batches-5.png) | 235.5 | 292.0 | 77.5 | 0.1 | 107.8 | 107.6 | 0.8 | 24.8 |

第 3、4 轮最后一次标记分别耗时 305.8、325.2 ms；最后一次预定在 59.7 秒，完成检查时输出已结束，保留失败现场，不放宽时限。三轮完整数据中 150 次回到流式端全部超过 100 ms，静态端只有 4/150 超过。消息到达后，浏览器命令处理和批次等待比同步 DOM 提交更值得继续追踪。需进一步区分纹理准备、同批节点处理及动画帧调度。**暂不能判定桌面切换达标。**


## Pulse 版 · Broadway 纹理传输对照

2026-12-12，Linux，Release `0489dc117a14d3dd826b90ed6fc2315973d1eebf8095fba4e0c9cae3b66d0424`。利用 GTK Broadway 自带的 `?datauri` 开关，让浏览器直接使用内联 PNG 地址，减少逐张创建 Blob URL 的成本。仅改变探针访问参数，保留默认 Blob 路径。共享机器有并行构建及测试负载，六轮探针串行，顺序 A B B A A B。无 FPS，144×40，每轮 60 秒、100 次、62,914,593 字节，末标记 3840、光标检查通过，各轮匹配 50 个流式批次。

```sh
python3 -B zeterm-nsh/tools/broadway_probe.py target/blob.json --switch --seconds 60 --display-trace
python3 -B zeterm-nsh/tools/broadway_probe.py target/datauri.json --switch --seconds 60 --display-trace --data-uri
python3 -B zeterm-nsh/tools/verify_broadway.py docs/nsh/evidence/B09/pulse-*.json
```

| 模式 | 总 p95 ms | 解析 p95 ms | 批次等待 p95 ms | 超 100 ms（静态 / 流式） |
|---|---:|---:|---:|---:|
| A [1](pulse-blob.json) | 306.2 | 110.4 | 119.4 | 1 / 50 |
| A [2](pulse-blob-2.json) | 292.7 | 97.1 | 127.5 | 2 / 50 |
| A [3](pulse-blob-3.json) | 281.9 | 108.1 | 122.8 | 3 / 50 |
| B [1](pulse-datauri.json) | 128.9 | 12.2 | 26.5 | 0 / 14 |
| B [2](pulse-datauri-2.json) | 125.6 | 15.2 | 33.7 | 0 / 30 |
| B [3](pulse-datauri-3.json) | 125.2 | 9.8 | 24.8 | 0 / 35 |

[默认末屏](pulse-blob.png)与[内联末屏](pulse-datauri.png)等六张 PNG 的 SHA-256 均为 `1714a630cf12bcbf929ffafe08958b16860d265b81512aff539ee03aed1d3a30`。B 组按键至大包到达 p95 为 84.3 / 78.1 / 78.6 ms。浏览器纹理传输对长尾有明显影响，仍有 79/150 次切回流式端超过 100 ms，三轮均未过门禁。不能据此推断原生桌面获得同样提升。

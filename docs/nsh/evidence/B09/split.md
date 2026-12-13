# B09 · 本地分屏与会话资源

2026-12-12，Fedora 45 容器、Linux 7.3.7-300.fc45.x86_64、AMD Ryzen 7 5825U，NSH 0.9.0、GTK Broadway、Playwright Chromium，默认主题，100% 缩放，14 点 monospace（fc-match: Noto Sans Mono）。临时 HOME、合成内容。供电模式和物理刷新率不可取。分屏 Release SHA-256 `2a7b2a1b13f9d60a1e97ab867f24adb2bab4c14f4288e0d0daea7bbc378ee73e`；基线为[标签版](../B01/tabs.md) `9157425b42412c2222508fe44f29bdb9c1d63a45c7dac383e1576f427ccbbbfe`。

```sh
cargo build --release --locked
probe=zeterm-nsh/tools/broadway_probe.py
for axis in right down; do
  python3 -B "$probe" "target/$axis.json" --split "$axis" --binary target/release/zeterm
done
python3 -B "$probe" target/switch.json --switch --seconds 60 --binary target/release/zeterm
for n in 1 10; do
  python3 -B "$probe" "target/idle-$n.json" --idle --idle-sessions "$n" --binary target/release/zeterm
done
```

## 横纵分屏

两个 raw PTY 按顺序逐字节比对。A 收到 `a`，复制 `first`，拆出 B。A 在非焦点状态收到自己的光标位置响应 `ESC[5;17R`；B 收到 `b` 和带括号标记的 `first`。拖动分隔线、切换深色并缩到 800×568，分别从 PTY 读取实际行列。点击 A 后 Shift+Insert 发送无括号的 `first`；点击 B 后 `q` 仅让 B 退出，保留退出码 7。移除 B 后 A 收到 `z`、报告新尺寸，最后收到 `q`。

| 分屏 | A / B（列×行） | 移除 B 后 | 视觉记录 |
|---|---|---|---|
| [向右](right.json) | 53×20 / 34×20 | 91×22 | [浅色](right.second.png) · [拖动](right.drag.png) · [深色](right.first.png) · [退出](right.exit.png) · [恢复](right.remaining.png) |
| [向下](down.json) | 91×11 / 91×7 | 91×22 | [浅色](down.second.png) · [拖动](down.drag.png) · [深色](down.first.png) · [退出](down.exit.png) · [恢复](down.remaining.png) |

[左右](group.side.png)后点击左窗向下拆出[第三窗](group.three.png)，右窗同样操作得到[四窗](group.four.png)。分别在 /bin/sh 执行合成回显与 stty size。拖动[整组分隔线](group.drag.png)后从快捷打开执行[均分](group.equal.png)。第四窗延迟输出期间[切出](group.away.png)，选择第一窗[返回](group.return.png)，第四窗无需获取焦点就显示 arrived。[解除分屏](group.detached.png)后第一窗保留历史且恢复 117 列。800 点中文 200% 字体下检查[运行](zoom.large.png)和[退出](zoom.large-exit.png)，工具栏、标签与焦点框可辨。

## 资源与切换

**空滚屏基线，单轮。** 每个 `/bin/sh` 均通过 `/proc/<pid>/fd/0` 确认为 144×40，启动后预热 60 秒，随后每 5 秒读一次 `/proc`，共 61 点。应用及其 Shell 的 RSS 相加（共享页可能重复计算），不含测试浏览器和 Broadway 服务。两组并行，原始列为经过秒数、应用 CPU 秒、应用 RSS MiB、Shell 合计 CPU 秒、Shell 合计 RSS MiB。

| 会话数 | 采样时长 | 应用峰值 MiB | Shell 合计 MiB | 总峰值 MiB |
|---|---:|---:|---:|---:|
| [1](idle-1.json) | 300.193 s | 66.125 | 4.414 | 70.539 |
| [10](idle-10.json) | 300.245 s | 85.219 | 41.250 | 126.469 |

增量 55.930 MiB，低于 90 MiB；两组 CPU 计数未增长。该结果只对应标签版，不足以通过三轮、满滚屏和跨平台门禁。

**持续输出。** 144×40，1 MiB/s 混合 ANSI 60 秒。两 PTY 间按 Ctrl+Tab 100 次，同一浏览器时钟记录 keydown 至 rAF 发现目标终端可见色块。样本为 `[色块序号, 开始毫秒, 结束毫秒]`，65535 为静态会话。计时含 GTK、传输和浏览器开销，不能代替物理呈现或 NSH 渲染耗时。末屏色块应为 3840、光标应在 1:9、解析应为 62,914,593 字节（含起始标记和末尾查询）。15 秒试跑未能覆盖全部切换，未计入正式结果。

[基线](switch-baseline.json) p50 / p95 / p99 为 107.3 / 227.8 / 291.2 ms，[末屏](switch-baseline.png)和计数通过。切到静态端与恢复流式端各 50 次，后者较慢。仍需定位重建可见行、文本布局和传输各自的耗时。

[分屏版复测](switch.json)：100 次切换，60.0004 秒，p50 / p95 / p99 为 130.5 / **338.7** / 522.1 ms。最慢为首次切到静态端的 1399.5 ms，未剔除。切往静态端 p95 137.2 ms，切回流式端 p95 430.7 ms（基线分别为 87.9、254.9 ms）。[末屏](switch.png)、查询、62,914,593 字节总数及两端尺寸通过。两版各一轮、共享宿主负载未控制，不能据此判定差异原因。**切换超出 100 ms 预算**，需在固定环境三轮复测，并区分首切与后续切换。

复算：`python3 -B zeterm-nsh/tools/verify_broadway.py docs/nsh/evidence/B09/{idle-*,switch*}.json`。检查时间不重叠、静态端与递增流式标记交替、字节数及原始样本分位数。

## 工程检查

根目录 `cargo fmt --all -- --check`、`cargo check --workspace --all-targets --locked`、`cargo clippy --workspace --locked -- -D warnings`、`cargo test --workspace --locked`（372 通过、33 忽略）、Release 构建通过。`zeterm-nsh/` 下 `nsh check && nsh test` 42/42；`nsh run -v --target linux` 启动并向下分屏。调试版探针 `--tabs`、`--workspace`、`--settings`、`--quick-open`、`--paste` 回归通过。GTK 偶发重复帧时序与主题设置提示。跨窗口移动、重启布局恢复、物理动效、辅助技术及其他系统未验。

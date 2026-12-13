# B09 · 流式输出切换剖析

2026-12-12，Linux，硬件与版本见[分屏记录](split.md)。同一共享宿主，Fedora 45 容器，14 点等宽字体、默认外观、无调试器。没有物理显示器或供电遥测。**Broadway 仍超出 100 ms，Xvfb 直接采样三轮低于该值，不能合并或据此放行桌面门禁。**

- 改前 Release `2a7b2a1b13f9d60a1e97ab867f24adb2bab4c14f4288e0d0daea7bbc378ee73e`，历史单轮 [338.7 ms](switch.json)。
- 固定新 Release `70c0cc35db8cde64f42290c8771d0709224f7d7f67a3a6bfcbcc0630d523a1e3`。构建后复制到独立路径并核对 SHA-256。各环境三轮分别串行，诊断另跑。
- 两端 144×40，10,000 行历史。流式 PTY 每秒 64 块 × 16 KiB 混合 ANSI、中英文，静态 PTY 保留独立标记 65535。60 秒内 Ctrl+Tab 100 次，方向各 50 次。复算按最近秩，不剔除首次、最慢或调度异常样本。
- 每轮都检查流式标记严格递增，静态标记交替出现；末标记 3840、光标响应 `ESC[1;9R`、解析量 **62,914,593**（60 MiB 加起始标记和末尾查询），静态端最后只收到 q。采样值为标记、起止毫秒；两个平台分别用浏览器单调时钟、相对开始的宿主单调时钟。

## 正式计时（毫秒）

| 环境 / 样本 | p50 | p95 | p99 | 最大 | 切往静态 p95 | 切往流式 p95 |
|---|---:|---:|---:|---:|---:|---:|
| Broadway [1](switch-run1.json) | 98.6 | 205.8 | 225.6 | 240.0 | 71.4 | 225.5 |
| Broadway [2](switch-run2.json) | 133.1 | 330.3 | 345.8 | 363.6 | 121.3 | 344.9 |
| Broadway [3](switch-run3.json) | 145.5 | 377.2 | 419.1 | 441.5 | 102.0 | 392.4 |
| Xvfb [改前单轮](x11-before.json) | 29.076 | 52.649 | 82.235 | 147.439 | 40.008 | 54.054 |
| Xvfb [1](x11-run1.json) | 32.580 | 54.706 | 79.011 | 625.063 | 56.163 | 51.660 |
| Xvfb [2](x11-run2.json) | 24.401 | 36.084 | 41.698 | 58.193 | 26.296 | 38.341 |
| Xvfb [3](x11-run3.json) | 24.336 | 37.430 | 38.925 | 55.186 | 27.323 | 38.215 |

Broadway 计 keydown 至浏览器动画帧看到目标色块。三轮[末屏](switch-run3.png)与[改前](switch.png) PNG SHA-256 均为 `1714a630cf12bcbf929ffafe08958b16860d265b81512aff539ee03aed1d3a30`。

Xvfb 21.1.26，GTK X11 / Cairo，单独授权的 1600×1100 虚拟显示，不监听 TCP。先从两端 PTY 实测尺寸，再从启动 xdotool 前计到共享帧缓冲目标像素变化，轮询间隔约 2 ms，含命令调度。第一轮仅核验末标记、计数与光标，第 45 次切换出现 625 ms 长尾，原因未定。后续增加 PNG 留证，首次检查 XWD 色彩掩码索引错误，已修正；[改前](x11-before.png)、[第二轮](x11-run2.png)、[第三轮](x11-run3.png) SHA-256 均为 `fb7a3a1434077ec21b1c11041ddfedf56fda8d2ccce2a69f35410c0d2e643e7f`。此环境通过 Fedora 签名 RPM 在 target 内解包工具，Xvfb 的 xkbcomp 查找目录改为工具本地目录。xkbcomp 对部分扩展键给出警告。机器已有系统安装时直接调用 Xvfb 即可。

## 耗时分解

NSH 监视器仅用于诊断，Broadway 报告 30 Hz。下表为各日志窗口的 p95 中位数 / 最差值，单位 ms，不是整轮原始帧 p95。`layout` 为 GTK 分配，`core` 含 NSH 提交工作，`paint` 含快照与 GSK 渲染，不能相加。

| 顺序配对 | frame | layout | paint | core | 切往流式 p95 |
|---|---|---|---|---|---:|
| [改前](profile-control.json) · [帧日志](profile-control.fps.txt) | 3.54 / 7.73 | 0 / 1.60 | 2.87 / 13.16 | 0.70 / 7.38 | 195.4 |
| [新版本](profile-candidate.json) · [帧日志](profile-candidate.fps.txt) | 3.84 / 6.75 | 0 / 1.85 | 2.89 / 13.11 | 0.59 / 10.60 | 190.4 |

两次均有 50/50 次切回流式端时，WebSocket 在可见前收到至少 64 KiB 消息。按键至首个此类消息的 p95 为 61.0 / 57.9 ms，消息到达至可见的 p95 为 145.0 / 146.3 ms。只统计时间和长度，不能确认该消息恰好对应目标帧，也不能将两个分位数相加。另一次[早期剖析](switch-before.json)切换 p95 217.4 ms；[新版高延迟样本](switch-after.json)为 374.3 ms，frame 最差窗口 p95 42.96 ms、首条大消息到达后仍需 p95 341.5 ms。共享宿主波动明显，布局不能单独解释长尾，**没有证据表明整体切换稳定提速**。下一步需物理显示下采集 GTK 提交至合成呈现的时间，另定位偶发长停顿。

## 局部优化与正确性

终端行按起始列复用背景色带，文字分段仅保留影响字形显示的属性。反显时交换用于文字与底色的颜色。颜色变化仍按原始字素列宽定位，纯背景更新不重建可选择文本。未改 PTY 流、滚屏上限和刷新预算。

单独回放 39 行固定文字、变色背景，各 12 秒，1 MiB/s，含 NUL 填充。顺序为改前、新版、新版、改前；第一对来自临时探针，后将相同负载纳入 `--bands`。每次解析 12,583,236 字节。去掉启动与结束窗口，按帧日志 `splitlines()[6:-1]` 的 10 行取中位数：

- 改前 [1](bands-control.fps.txt) / [2](bands-control2.fps.txt)：CPU 27.0% / 26.5% 单核，core 窗口 p95 1.45 / 1.53 ms。
- 新版 [1](bands-candidate.fps.txt) / [2](bands-candidate2.fps.txt)：CPU 18.5% / 21.0%，core 窗口 p95 0.36 / 0.53 ms。第二轮可见更新间隔 p95 19.2 ms，高于对照 17 ms。第一对末屏差异仅在监视器区域（x=973–1249，y=122–200）。

新增反显、宽字符及组合音标布局测试。格式、全目标检查、严格 Clippy、工作区 373 通过 33 忽略、`nsh check && nsh test` 43/43、Release 通过。调试版双主题 516 项颜色查询与色块、字宽、跨行粘贴、标签、横纵分屏回归通过。

## 复现

```sh
cargo build --release --locked
d=target/switch-check
mkdir -p "$d"
cp target/release/zeterm "$d/zeterm"
sha256sum "$d/zeterm"
p=zeterm-nsh/tools
for i in 1 2 3; do
  python3 -B "$p/broadway_probe.py" "$d/switch-$i.json" --switch --seconds 60 --binary "$d/zeterm"
done
for i in 1 2 3; do
  python3 -B "$p/xvfb_switch.py" "$d/x11-$i.json" --binary "$d/zeterm"
done
python3 -B "$p/broadway_probe.py" "$d/profile.json" --switch --fps --binary "$d/zeterm"
python3 -B "$p/broadway_probe.py" "$d/bands.json" --bands --fps --keys 10 --seconds 12 --binary "$d/zeterm"
python3 -B "$p/verify_broadway.py" "$d"/*.json
```

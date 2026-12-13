# A03 · 原生图标与概念

2026-12-12，Linux、NSH 0.9、GTK Broadway，隔离 HOME。除另注的大字截图，均来自 Release `23b603b6acbffc7811e12aa6fbb87b9356790bca98fab9e0f43d4f28be8a277d`。首次取图时构建尚未完成，旧制品按压底仍为 #CDD9EE，已用新制品重跑并逐项取色。设计及各模块位置见[资产与交互语法](../../../../DESIGN.md)。图例是只读组件样板，使用同一套 UI 与原生窗口，不包含用户数据，不代表主机管理、共享评论、保险库或 SFTP 已可用。

```sh
cargo build --locked --release
python3 -B zeterm-nsh/tools/broadway_probe.py target/guide.png --guide
```

也可在 `zeterm-nsh` 下 `nsh run --target linux`，按 Ctrl+Shift+P，搜索 `guide` 后按 Enter。Tab 依次到关闭、密度、排序、概念行；空格展开。Esc 返回终端。测试夹具的左上色块是合成 PTY 计数标记。

| 检查 | 结果 |
|---|---|
| 几何与层次 | [浅色](guide.light.png)、[深色](guide.dark.png)。560 点上限、面板 16 与工具 8 点圆角，外层 8 点内距；行内图文相隔 12 点，释义与标题左沿对齐。面板实体色，不模糊终端。 |
| 排版与缩放 | 标题 16 中等，行名及正文 14，第二语言 12。另以调试构建设置 `gtk-xft-dpi=196608`，窗口 320×568，中文 UI [键盘展开评论](guide.focus.png)，中英文分行、正文折行，焦点环完整。系统未安装 zh_CN 区域，GTK 报回退，NSH 显示中文。 |
| 控件与色彩 | [浅悬停](guide.light.hover.png)、[按住](guide.light.pressed.png)、[深悬停](guide.dark.hover.png)、[按住](guide.dark.pressed.png)。浅色按压底原为 #CDD9EE，次行对比仅 4.44:1；改为 #D2DEF2，并把对应文本回归提升到 4.5:1。取 (435,306) 实色底，按字色令牌复算，浅色悬停/按压 5.13/4.66，深色 5.89/4.94。 |
| 动效 | [浅色中间帧](guide.light.opening.png)、[深色中间帧](guide.dark.opening.png)。按下释放后请求延迟 35 ms 截图；检查文件夹前盖、旋转箭头与行展开，截图时刻包含显示服务延迟，不能用于精确计时。 |
| 身份与输入 | 标准改紧凑，A–Z 改 Z–A，[浅色](guide.light.compact.png)、[深色](guide.dark.compact.png)。NSH Headless 检查切换后释义仍跟随原条目，减少动态效果开启。真实 raw PTY 两轮 Esc 后仅收到下一次 x，随后[退出](guide.exited.png)，提示符下划线收回。 |
| 边界 | 16 项固定本地词表，加载、断网重试、库权限不适用。物理高 DPI、系统减少动态效果、读屏、其他宿主与完整动效时序未测；GTK 仍有帧计时及系统换色提示。大字探针有过自动输入未生效，增加窗口与搜索就绪间隔后实测通过，不能排除快速输入问题。 |

### 快捷打开复测

同一 Release 构建后首次运行 `--quick-open`，按 Enter 后 8 秒未观察到首个 PTY 标记。首次无失败截图，不能判断是焦点、启动还是显示链路。带额外截图的诊断轮成功。保留原 450 ms 打开间隔、8 秒超时和全部断言，仅增加超时截图与最后可见标记。独立连续三轮原流程全部通过，每轮解析 117 字节，覆盖启动、取消、返回、输入隔离及未完成 OSC 后重开。间歇故障未定位，不视为已修复。

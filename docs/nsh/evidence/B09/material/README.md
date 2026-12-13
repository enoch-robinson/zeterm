# 轻曜黑与柔光白 · 工作台交互

2026-12-13，Linux GTK 4 Broadway，临时用户目录与合成 PTY。主体截图 Debug SHA-256 `664f5cdd8fec5962466bbebc26be658acba54ad1e9f391dbc060763685964299`。选区菜单截图采自本轮修正查找框焦点前的 Debug。

- [深色工作台](dark.png) / [浅色工作台](light.png)：PNG (112,315) 实测 #161616 / #F5F5F5；窗口栏 (130,17) 到 (130,52) 为 #282828 → #212121 / #FFFFFF → #FBFBFB。默认深色终端实测 #161616。图标与文字居中、圆角和间距沿用控件体系；光感采用静态渐变，选中无高亮边框。
- [深色设置](dark-settings.png) / [浅色设置](light-settings.png)：面板分组、标签和字段对齐；明暗对比由 tests/theme.rs 覆盖。独立终端预设不随 UI 切换。
- [标签菜单](menu.png) / [终端选区菜单](selection.png)。在第 3 项活动时对第 1 项打开菜单并选择[专注](focus.png)，Ctrl+Shift+Enter [恢复](restore.png)。宿主原生菜单悬停可见，未逐个平台复验按压、读屏或实际刷新率。
- [吸附](snapped.png) 后根比例 0.6666667，拖动第 2 项到第 1 项[上边缘](edge.png)，[释放](docked.png) 后仍选中 1，左侧上下为 2、1，右侧为 3。[布局](layout.json) / [中央交换](swap.png)。早期并行 GTK 探针读到旧快照，调整异步快照等待上限后通过，未确认根因。
- [查找](find-light.png)：快捷打开输入 find in，搜索 s，Enter 从 1/2 到 2/2，输入 zzz 后无结果，Esc 后 PTY 收到 x。另用 340 行填充数据隔开[首条](find.png)和[第二条](next.png)所在区域，确认历史定位。逐行区分大小写，最多 1000 项；持续输出时需等待输出停顿。未覆盖正则、跨行与高吞吐检索。

根目录执行 `python3 -B zeterm-nsh/tools/broadway_probe.py target/zeterm-tmp/dock.json --dock --binary target/debug/zeterm`；用独立文件名另跑 `--drag --dark`。NSH 61/61，工作区 411 通过、34 忽略，格式、全目标检查、严格 Clippy 及 Linux Runner 通过。

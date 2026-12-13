# 选中与键盘焦点分离

2026-12-13 · Linux GTK 4 Broadway，隔离配置，Debug SHA-256 `7d97d5134c5d2e096e2444bd1dcd34198770b450f5fc66b3956c128e73e3e8e3`。

全局核对 Rust 界面、内联样式类、GTK 对话框样式与主题：检查边线、环、轮廓、阴影及选中状态绑定。根因是 Select 关闭后仍有焦点，原 focus_within 对指针也画环。统一让焦点环仅在键盘输入方式下显示。下拉选中行保留原生语义，加勾和字重，浏览底色独立。共享控件覆盖配色、字体、标题栏、主机组、身份与认证方式。按钮、标签、外观单选、列表、文件多选、引导、分屏及终端选区未发现直接按选中状态画边框的代码。结构边线和错误提示保留。

| 对照 | 浅色 | 深色 |
|---|---|---|
| 修复前，指针选完残留环 | [浅](before148.picked.png) | [深](before148d.picked.png) |
| 修复后，指针选完 | [浅](sel150.picked.png) | [深](sel150d.picked.png) |
| Tab 导航到字体 | [浅](sel150.keyboard.png) | [深](sel150d.keyboard.png) |
| 选中 Dracula，悬停 Nord | [浅](sel150.hover.png) | [深](sel150d.hover.png) |

圆角、间距、文字及勾标对齐已查看；明暗底色与标记可区分。悬停不移动勾，按下后弹层收起，再选不残留环。勾选即时更新，没有新增布局动效。另查看 [800 点](sel151.open.png)、[200%](scale152.open.png)、[800 点 200%](scale153.open.png)，最后一种高度下滚动列表末项部分可见。未逐屏实测、未验收物理触摸、读屏、强制色和其他系统。

根目录运行 `python3 -B zeterm-nsh/tools/broadway_probe.py target/zeterm-tmp/selection.json --selection-style --binary target/debug/zeterm`，另换文件名加 `--dark`。两次指针选择前后检查同一边缘像素分布，Tab 后检查下一控件焦点出现、前项无环。明暗均通过。工作区 411 通过、34 忽略，格式、全目标、严格 Clippy、NSH check 及 62 项测试通过。

## 确认框按钮 · 不使用焦点描边

Linux GTK Debug `70d400f805eb49f73a7231106527d2c686666eb25b306da275dc9617d0b54ebd`。原生确认框有独立 CSS，旧的 `:focus-visible` 绘制 2 px 亮边。仅以按钮底色变化提示焦点，文字不加下划线，保留取消优先及原生 Tab 顺序。[原样](dialog-old.png) → [深色](dialog-dark.png) / [浅色](dialog-light.png)；Tab 后 [深色](dialog-dark-tab.png) / [浅色](dialog-light-tab.png)。图片为实际窗口局部裁切。

`--tab-close` 明暗实测通过。悬停关闭键、Esc 取消、中键打开、Tab 切换、确认关闭、相邻焦点与重开正常。按钮尺寸、字形与间距稳定，无新增过渡。对比按钮上沿外侧 140×5 区域与面板底色，修复前深色样本 19 种颜色，修复后两种主题、两个焦点位置均只有面板底色。

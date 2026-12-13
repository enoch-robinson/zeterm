# B01 · 五空间导航首轮

Linux GTK Broadway，2026-12-13，Debug SHA-256 `626788086f1c0097bdf497492816ff68120d6a6edfc4ceb4ccd4e8dcd3e9290f`。临时用户目录、合成 PTY。

从根目录执行 `python3 -B zeterm-nsh/tools/broadway_probe.py target/zeterm-tmp/spaces.json --spaces --binary target/debug/zeterm`，更换输出名加 `--dark` 复测。

- [浅色首页](spaces2.home.png) / [深色首页](spaces2d.home.png)：点击品牌键打开，四行图标及主次文字对齐，边距与圆角沿用 Overlay；没有选中描边。工作台显示 Local 3，点击返回。
- 键盘打开首页后进入[设置](spaces2d.settings.png)，Esc [回到第三窗格](spaces2d.resumed.png)。核对三窗完整快照（左右约 60:40，右侧上下 1:1，选中 3）与 PTY 输入回执。切换使用原生淡入，未测物理帧率。
- 本轮是导航入口；远端 SFTP、解锁后连接与跨平台需单独验收。

快捷打开搜索 home，检查资产行的[悬停](spaces3.hover.png)、[按压](spaces3d.press.png)，底色变化、无位移。点击后进入[主机解锁提示](spaces3.assets.png)，Esc 后打开[资产侧栏](spaces3d.sidebar.png)可见主机入口。

# 连续工作面 · 视觉降噪

Linux GTK Broadway，Debug cd1ae58d2db2317d7baaa9a6e9752d7b127931ee29bf9be7ba72d3086d261428。临时目录和合成数据。

- [旧设置](../task-layout/nav221.settings.png) / [浅色](nav251.settings.png) / [深色](nav251d.settings.png)：去除分区重复渐变和投影，保留真实终端样张的细结构线；检查留白、同心内缩、行基线、字重和当前分类勾。默认、[悬停](nav251.category-hover.png)、[按下](nav251d.category-pressed.png)、[终端分类](nav251.terminal-only.png)、[还原全部](nav251.all-restored.png)、[搜索](nav251d.filter.png)及字号还原禁用态实测。
- [窄窗](sm252.narrow.png) / [滚动到底](sm252d.bottom.png)；[主机属性](ins251.details.png)、[暗色窄窗](ins251d.scroll.png)显示保险库解锁状态点和文字。主机重排后复制端点[回填](ins251.paste.png)。
- [首页](nav251d.home.png) / [资产](nav251.assets.png) / [文件](nav251d.files.png)。broadway_probe.py --rapid-spaces（深色另加 --dark），连续切换 12 次后进入分类、还原全部、Esc 回工作台，原分屏比例与输入归属通过。记录 [浅色](nav251.json) / [深色](nav251d.json)。GTK 报帧计时提交警告，未逐帧验证。
- 按 theme.json 的工作面渐变两端计算：辅助文字浅色最低 6.41:1，暗色最低 8.26:1；禁用底色与辅助文字分别 5.82:1、7.43:1。仅为令牌计算，不代表全界面对比度审计。未验证长标题各语种断行、字体数字特性跨平台支持、实时传输与读屏。
- 格式、应用全目标严格 Clippy、ui::vault 3 项、NSH check、floating rail 定向测试通过。

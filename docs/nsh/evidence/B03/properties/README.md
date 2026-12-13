# 主机详情 · 对象与操作就近排列

Linux GTK Broadway，Debug ab68093224be5f9567e33a180f230bf27e2a579dd63499c4f18f08cfe73a4db1。隔离合成库。此处为本地设计迭代，未核对外部参考站点的视觉或动效。

- [先前](../inspector/ins225.details.png) → [现在](ins248.details.png) / [暗色](ins248d.details.png)。名称同行提供编辑、副本和关闭，地址与复制同行。分组、端口、身份、标签按同一基线排列，详情与批量复核共享属性列。检查内缩、圆角、字级、间距与两种主题下的字段辨识。
- 搜索 @West 选择 Build，[排序](ins248.sorted.png)后仍指向 Build。[复制](ins248.copied.png)显示系统已接收请求，未声称写入已确认；[回填](ins248.paste.png)命中原端点。未实测系统直接确认、拒绝写入或读屏播报。
- [800 点暗色](ins248d.narrow.png)与[滚动后](ins248d.scroll.png)核对操作归属。没有新过渡，按钮沿用共享反馈；未逐帧测量。
- Rust 格式、应用全目标严格 Clippy、ui::vault 三项测试通过。
- NSH check 通过。broadway_probe.py --inspect-hosts [浅色](ins249.json)与[深色](ins249d.json)完成 [Build 副本](ins249.duplicate.png)、[Deploy 编辑](ins249d.edit.png)并核对原密文未改；后续两台回环主机各认证一次，目录读取和终端输入归属通过。

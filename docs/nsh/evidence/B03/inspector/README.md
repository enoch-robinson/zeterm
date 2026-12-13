# Assets · 主机检查器

Linux GTK Broadway，Debug 46e9c337ad29db3b12ee233a8fbb1937430efd861027016a1033ae3abfa9aecb。隔离目录和合成保险库。验收后将副本命名后缀从数据操作移至调用方，并补充独立保存测试。

- [Build](ins225.details.png) 继承 West 的端口和身份；[Deploy](ins225d.override.png) 覆盖端口。明暗检查分区标题、行对齐、字级、底色和检查器圆角，无选中描边。
- 搜索 @West 包含 Lab 子组。[反序](ins225.sorted.png)后仍选中 Build，[复制端点回填](ins225.paste.png)只命中 Build。候选、展开、排序、复制状态由实图核对。
- [副本](ins225.duplicate.png)未收藏，保留继承和标签。[返回目录](ins225d.restored.png)保留搜索与排序。[编辑 Deploy](ins225d.edit.png)转[新建](ins225d.new.png)为空白表单。检查阶段密文未变且无认证。独立 Rust 用例 duplicate_keeps_inheritance_without_replacing_or_copying_private_notes 验证新 UUID、原备注隔离和继承。
- [浅色](ins225.json) / [深色](ins225d.json)：实际连接两台回环主机，各认证一次并完成目录读取、终端输入。使用 broadway_probe.py --ssh target/release/examples/desktop_fixture target/debug/examples/directory_fixture --inspect-hosts，深色另加 --dark。
- [800 点窗口](assets227.narrow.png)：详情随宽度换行，短窗口下[向下滚动](assets227d.scrolled.png)可见全部操作。NSH check、跨空间草稿清理用例、格式和应用严格 Clippy 通过。

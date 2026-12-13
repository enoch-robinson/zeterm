# Assets · 主机组分支浏览

Linux GTK Broadway，Debug 7ffeef263b327e7df93a9fc67f98071a3096988b457d7a44932c00948a7746e5。隔离目录和合成保险库。

- [浅色](tree230.tree.png)、[深色](tree230d.tree.png)：West 包含 2 台主机，直接下级为 Lab。核对行高、缩进、文字和行尾按钮对齐、无选中描边。对照[收起](tree230.closed.png)和[展开](tree230.expanded.png)的箭头方向及列表高度；未逐帧测量。
- [父组](tree230.branch.png)与[子组](tree230d.leaf.png)共享两台主机，[空组](tree230.empty.png)无匹配。可[退出范围](tree230.cleared.png)、[以 West 为父组新建](tree230.subgroup.png)和[编辑 Lab](tree230.edit-group.png)。检查阶段密文不变、两台均未认证。
- 继续双端回环，各认证一次，目录及输入归属见[浅色](tree230.json)、[深色](tree230d.json)。运行 broadway_probe.py --ssh target/release/examples/desktop_fixture target/debug/examples/directory_fixture --inspect-groups；深色另加 --dark。
- Rust 用例 same_named_branches_keep_distinct_members_and_nested_fold_state 覆盖同名父组、同名子组、未归组主机、树计数与嵌套折叠恢复。
- [空组新建主机](tree231.add-here.png)预选 East，端口与身份继承已显示。[独立保险库入口](st233.groups.png)也可浏览层级。NSH check、跨空间草稿清理、应用严格 Clippy 与格式通过。

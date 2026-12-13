# Assets · 就地操作与逐字段复核

Linux GTK Broadway，隔离目录，合成加密库与两台本机回环主机。Debug b68a589399ad65751b8bc94e49dc6fcdf4c4ce38405a427fa7b26e01a3f046ca（之后 Clippy 移除两处冗余闭包）。

- 复现：仓库根执行 `python3 -B zeterm-nsh/tools/broadway_probe.py target/context.json --ssh target/release/examples/desktop_fixture target/debug/examples/directory_fixture --batch-hosts --binary target/debug/zeterm`，深色加 `--dark`。需先构建对应示例与桌面程序。
- [多选](bulk244.selection.png)直接选[收藏](bulk244.favorites.png)、[标签](bulk244d.tags.png)、[移动](bulk244.move.png)，直接进移动比[原操作菜单](../batch/bulk238.actions.png)少两次点击。检查了按钮[悬停](n244.hover.png)、[按下](n244.pressed.png)、目标组[展开](bulk244.destinations.png)、[返回仍选两项](bulk244.returned.png)与[筛选后全选](bulk244.one.png)。这些操作后、提交前核对密文未变。
- [浅色](bulk244.move.png) / [深色](bulk244d.move.png)：对照标题字重、圆角、行距、标签列对齐、字段颜色和提交禁用态。Build 继承新端口，Deploy 保留主机端口，两台均切换身份。共享按钮底色反馈，切换任务和字段立即更新，未做逐帧计时。
- 800 点窗口：[旧](../batch/bulk239.narrow.png) → [新](n244.narrow.png)。导航收起描述，保留锁定状态。2 项复核共享页面滚动，[页尾](n244.scroll.png)可见口令与提交。未在窄窗写库。
- 默认尺寸用 Tab、Enter 提交添加 prod；示例程序重新解锁核查两台主机的标签、凭据、收藏、备注和分组身份均正确，无 SSH 认证。[浅色](bulk244.json) / [深色](bulk244d.json)。收藏与移动仅复核；本轮未实测 5 项及以上的虚拟列表、组编辑保存或其他平台。
- 格式与应用全目标严格 Clippy 通过；`cargo test --locked -p nsh-app-zeterm-nsh --lib ui::vault` 三项通过，含端口同时变化时同名身份的区分。
- 复测 Debug 7f53225622c2392e7e7b30579641e98233e66ef197ea90fba087917625c6dd8c：[深色禁用](n246d.disabled.png)、[悬停](n246d.hover.png)、[按下](n246d.pressed.png)、[窄窗](n246d.narrow.png)及[滚动到页尾](n246d.scroll.png)。NSH check 和 floating rail 定向测试通过。

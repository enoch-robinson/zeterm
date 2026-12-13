# 首页快速连接和无描边焦点

Linux GTK Broadway，Debug 3160225fe536bdfac9082237323f4a101778d804fb9bcb5af9ff5cb6ec0a43dc。

- [密码路径](quick219.address.png) / [Agent 路径](quick219d.address.png)：地址栏直接聚焦，按 Enter 核对，[指纹](quick219.verify.png)仅信任一次。两个隔离回环均在核对前未认证，成功后验证终端输入，未新建保险库、信任记录或在偏好写入测试地址与密码。见[密码结果](quick219.json)、[Ed25519 结果](quick219d.json)。
- 下拉选择后切换 Tab：[浅色](flat219.keyboard.png) / [深色](flat219d.keyboard.png)。检查外缘像素不变、内部底色变化。字段、按钮和标签不使用高亮环，保留原生角色和键盘导航。
- 从根执行 `python3 -B zeterm-nsh/tools/broadway_probe.py target/zeterm-tmp/quick.json --binary target/debug/zeterm --ssh target/release/examples/desktop_fixture target/release/examples/directory_fixture --quick-connect`；另取输出名加 `--agent ed25519 --dark`。选择器使用 `--selection-style` 及 `--selection-style --dark` 代替 SSH 参数。

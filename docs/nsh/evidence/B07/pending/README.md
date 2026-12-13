# SSH 原位反馈

Linux GTK Broadway，Debug 311ab04c0c4d71ca6a139a019de91f39644f8f578d31a94a3a00055e74367010。broadway_probe.py --quick-connect 在连接与认证时分别暂挂隔离回环服务以观察等待画面，应用内无测试延时。

- [密码表单](q257.password.png) → [正在连接](q257.busy.png) → [下一帧采样](q257.turn.png)。检查按钮、取消位置和等待图形。 [密码结果](q257.json)
- [Agent](q257d.review.png) → [正在连接](q257d.busy.png) → [核对指纹](q257d.verify.png) → [正在认证](q257d.auth.png)。指纹保留，仅本次信任原位反馈，拒绝原位变为取消。[Agent 结果](q257d.json)
- 两次均验证终端输入回执、无新保险库和无信任持久化。应用全目标严格 Clippy、格式与 ui::vault 三项通过。未实测信任并保存的忙态、取消与连接交接竞态、工具栏忙态和减少动态模式。

# B03 · Linux GTK 主机编辑

2026-12-12，NSH 0.9.0，Broadway，默认窗口和字号，隔离数据目录与不可用的系统密钥链。Release SHA-256 `b090ff7a5b4956d1d2db14b342908e7d95c1af2bbc2f50d6c47b457adb21a024`，早于 Esc、列表高度和共享行调整。

运行 `python3 -B zeterm-nsh/tools/broadway_probe.py target/hosts.json --hosts --binary target/release/zeterm`。合成库内键盘新增 North，按标签 BLUE 过滤、改名 South，关闭浮层切暗色，锁库后口令重开，确认删除。三次密文改变，均有 age 文件头，四份密文及诊断日志未检出合成口令、凭据和地址标记。结果：`{"changes": 3, "plaintext_marker": false}`。截图人工核对：[重新打开](reopened.png)、[确认](confirm.png)、[删除后](removed.png)。只验证同一进程内锁定重开。

另用 `cargo run --locked -p zeterm-storage --example catalog_fixture -- target/catalog.age` 创建全新合成库，探针改用 `--catalog target/catalog.age`。初版万条列表能滚动并按标签找到节点 09999，但末行显示不全。未测百次输入至结果可见的 p95。

初版 NSH 全套出现输入框 Esc 取消失败与 PTY 排空超时。给保险库浮层单独绑定 Esc 后，Release `dce0881af7cdd4aae83214f328c374fd02a1064d715d5088093f63cd910c8c20` 同轮 nsh check、nsh test 50/50 通过。PTY 偶发超时原因未定。共享行及失败草稿删除目标修订需单独复验。

## 共享行复测

Linux GTK Broadway，Release `bc1f81c944f1f762b5b3c07ba392b1e9f0bece6fbfe71f55517f370f521914bb`。工作区格式、全目标检查、严格 Clippy、392 通过 / 0 失败 / 33 忽略，nsh check 与 50/50 通过。含真实 age 编辑：错误口令不进入修改回调，回调失败原库不变，成功重开后读取新值，旧备份保留，替换后拒绝陈旧提交。

同条件万条合成库：[默认窗口完整四行与悬停](catalog-all.png)，滚动后检索 [env_09999](catalog-single.png)，[点击后核对编辑对象](catalog-chosen.png)。白色浮层、圆角输入和主操作边缘清晰，图文对齐，标题、次行及中英文标签完整，焦点环可见，单条结果下方不再保留整屏空白。未覆盖物理高 DPI、读屏、逐帧时长及本轮大字。

## 首次添加与快捷打开

Linux GTK Broadway，Release `f7e4c558408da1d0d93b3d7432c22f9beef47eefbdec55d55847e8a1e3a8a428`，按上文 --hosts 命令复验。空库提供[静态机架插图及添加入口](entry-empty.png)。已解锁时快捷打开 add host [聚焦空白名称](entry-quick-add.png)，锁定后 manage hosts [提示解锁](entry-quick-locked.png)，成功后[自动进入主机列表](entry-quick-unlocked.png)。深色键盘焦点可见，图标与说明居中。

[改名失败](entry-rejected.png)保留草稿但清空口令，逐字节核对原库未变；[删除确认](entry-confirm.png)显示持久化对象 South，未沿用草稿 Unsaved 或残留错误。成功新增、编辑、删除共三次密文改变，四版密文和诊断日志均未检出测试标记。跨平台、读屏及冲突提示实机待验。

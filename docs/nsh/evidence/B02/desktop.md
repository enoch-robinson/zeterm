# B02 · 桌面保险库

2026-12-12，Linux GTK 4 / Broadway、NSH 0.9.0，Release SHA-256 `1cf0c17ce9e00f52c117323315fafb3bce95d889d7bee39700dbf404a7d9a1a9`。使用临时 HOME、XDG_DATA_HOME 和 XDG_CONFIG_HOME；会话总线指向 `/dev/null`，只用合成口令和凭据。程序运行在 GTK 原生宿主，浏览器仅负责 Broadway 显示与输入。

```sh
cargo build --release --locked
python3 -B zeterm-nsh/tools/broadway_probe.py target/vault.json --vault --binary target/release/zeterm
python3 -B zeterm-nsh/tools/broadway_probe.py target/vault.json --large-vault --binary target/release/zeterm
```

- 通过：[快捷键打开](desktop.unlock.png)、[两次输入不一致](desktop.mismatch.png)、[三处掩码与焦点](desktop.masked.png)、[提交等待](desktop.working.png)、[创建](desktop.created.png)、[备份](desktop.backup.png)、[手动锁](desktop.locked.png)、[错误口令](desktop.incorrect.png)。Linux Ctrl+Shift+U 与 Unicode 输入冲突，已换 Ctrl+Shift+O。
- 通过：系统无法确认保存时仍可[仅本次使用](desktop.once.png)，手动锁定后[系统解锁失败](desktop.device.png)，没有假成功。该版提示的“未保存”仅代表未获确认，后续修订为直接说明系统未确认。
- 通过：Esc、切换深色、[从备份恢复](desktop.restore.png)，截断末尾 19 字节后[拒绝恢复](desktop.corrupt.png)，确认目标不存在；换用完整备份[恢复成功](desktop.restored.png)，真实等待 61.5 秒后[自动锁定](desktop.expired.png)，[再次解锁](desktop.reopened.png)后导出。原库、备份、恢复库、再次导出四份 281 字节密文相同。扫描临时目录常规文件（排除探针脚本）及应用 stderr 未见两项测试秘密。[机器结果](desktop.json)
- 视觉：浅色创建与深色恢复的表单标签、字段和主操作左右边缘对齐，表面与控件分级圆角，12/14/16 点字号、12 点组距。检查[悬停](desktop.hover.png)、[按下](desktop.pressed.png)、[大字键盘焦点](desktop.large-focus.png)。800×568、200% 字体 Tab 可滚到创建按钮；首次 Enter 后[创建页沿用旧滚动位置](desktop.large-create.png)，未通过，需重置。外部物理显示、高 DPI、读屏、逐帧时长、系统减少动态和实际锁屏未测。
- 未测：系统后端成功保存与再次授权、跨平台重启、睡眠、独立安全评审及旧库迁移。已提交的写盘和系统请求不会因关闭弹层回滚。仅凭据数量可见，尚不能据此启动 SSH。

## 大字修复复测

Release `30e786e755161dd7a1ae21217fbc6ea6988752b193336aa1ee45632b8f47d7c3`，两条命令输出前缀改为 recheck。800×568、200% 字体按 Tab 六次再按 Enter，[说明与首字段完整可见，焦点环在文件字段](recheck.large-create.png)。[系统未确认保存](recheck.once.png)使用更准确的警示语。全程重新执行至[自动锁定](recheck.expired.png)、重新解锁和导出，[四份密文与扫描](recheck.json)通过。此构建早于 B03 资产目录和 B04 迁移备份。

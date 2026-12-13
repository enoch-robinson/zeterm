# B01 / B09 · 窗口栏与终端操作

2026-12-13，Linux GTK 4 Broadway、独立临时配置和合成 PTY。Release SHA-256 `6199bafc0f6ef018052143d39e45abbb50a1ae91f52c89c181ed99de910f3d41`。

- [浅色](light.png) / [深色](dark.png) / [系统标题栏](system.png) / [800 点、GTK 200%](large.png)。系统栏以启动偏好 nativeTitleBar=1 核对，设置按钮写入由 NSH 测试覆盖。宿主负责窗口按钮。未验证实体桌面窗口管理器、Windows 或 macOS。
- [标签横拖](order.png) 后顺序 2、1、3；[交换预览](preview.png) 按 Esc 取消，随后再拖并释放，[活动窗格 3 到左侧](swapped.png)，保留两层分隔比例。对照保存的 [浅色布局](layout.json) / [深色布局](dark-layout.json)。并行探针曾在松手后读到旧布局；最终探针先让指针进入目标，松手后移开，按完整布局等待异步保存。未确定早期失败原因。
- [选区](selection.png) 以 Ctrl+Shift+C 复制，Ctrl+Shift+V 取消、Shift+Insert [确认](confirmation.png)、窗口栏粘贴普通多行。夹具按字节核对括号模式、普通模式、单行，以及退出后重新打开不会收到旧内容。标签及两个分屏方向另验输入隔离、后台 DSR、退出 7 和移除。
- [四窗键盘调整](restore.json) 从 27×13 到 30×14，[重启](restored.png) 后仍为 30×14，方向键透传。此处未覆盖跨窗口移动。

根目录复现：先创建 target/zeterm-tmp，构建 Release。分别用 `--drag`、`--drag --dark`、`--paste`、`--tabs`、`--split right --dark`、`--split down` 替换下例的 --drag，输出使用不同文件名。

```sh
python3 -B zeterm-nsh/tools/broadway_probe.py target/zeterm-tmp/drag.json --drag --binary target/release/zeterm
python3 -B zeterm-nsh/tools/resize_probe.py target/zeterm-tmp/resize.json --dark --binary target/release/zeterm
```

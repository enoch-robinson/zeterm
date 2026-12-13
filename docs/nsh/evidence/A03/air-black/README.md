# 轻曜黑与终端样张 · Linux GTK

2026-12-12，GTK Broadway 虚拟显示，默认窗口 1040×680，NSH 0.9.0。原生程序真实截图，不使用 HTML 模拟控件。[中文明暗并排](comparison.png)由[浅色](zh32.settings.png)与[深色](zh32.dark.png)裁切，右侧仅在预览 Nord。工作台：[明](zh32.home.png) / [暗](zh32.darkhome.png)。首次引导：[明](tour32.intro.png) / [暗](tour32.dark.png) / [大字](tour32.large-vault.png)。

```sh
cargo build --locked
for mode in specimen palette settings tour; do
  python3 -B zeterm-nsh/tools/broadway_probe.py "target/$mode.json" --"$mode" --binary target/debug/zeterm
done
```

- 通过：系统 UI 字与终端等宽字独立。Linux Pango 后台枚举，排除了被 Fontconfig 替换的未安装字体。这台环境提供 [5 个真实字体族](specimen32.fonts.png)和系统默认。启动读入 Nord + Source Code Pro，在 200% 文字下检查[上部](large32.top.png)与[滚动后](large32.bottom.png)。
- 通过：[Dracula](specimen32.draft.png)、[Nord](wide32.nord.png)、[Solarized Light](wide32.solarized.png)、[Tokyo Night](wide32.tokyo.png)、[跟随界面](specimen32.reset.png)。Esc 关闭试选没有写入，应用后检查偏好，切换界面明暗时独立预设保持。[真实 PTY 既有色块](specimen32.terminal.png)未重发，仍切到 Dracula，OSC 10、11、4;4 与预设一致，还原清空两项。默认明暗各 258 项查询通过。
- 通过：面板 16、选择器 8、样张 12 逻辑点，检查中英文标题、样张字形、12 点标签和 14 点正文，两列选项及八点间距；[悬停](settings32.hover.png)、[按下](settings32.press.png)、[800 点](settings32.compact.png)可操作。字号与终端行高同步。固定栏与缩放实测 117×28 → 93×28 → 91×28 → 93×28。深色遮罩初版提亮背景，已改为黑色半透。深色悬浮表面保留层差，终端不加模糊。
- 工作区测试 404 通过、33 忽略；Release `54bd2d823031cda8126bf859ff7187590ee465e08a61f41902240d74fb962d53` 通过上述四组探针。末次调整遮罩与文案后用 Debug 验证中文明暗、specimen、settings，应用测试 36 通过，全目标检查、格式和严格 Clippy 通过。
- 当时受阻（[依赖修复与新一轮结果](../../A01/rsa.md)）：NSH CLI 独立工作区 quickjs-jit-stdlib 0.14.2 使用 rsa/sha2，russh 0.66.1 需要不提供该特性的 rsa 0.10.0，nsh check/test 解析失败。开发宿主未验收。GTK 帧提交和配色接口有警告。未测物理显示、动效逐帧、减少动态、读屏、macOS、Windows 和各终端预设的所有颜色组合。

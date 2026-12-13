# A03 · 同心圆角

2026-12-13，Linux GTK Broadway，Debug SHA-256 `6a81767395f8a9f82bfa865b9c9ab5824bfbe538583e77b7b32d7792c57c21e7`。临时用户目录和合成会话，以下为原尺寸局部截图。

- 关闭确认框：[调整前](../selection/dialog-dark.png) → [深色](dark.png) / [浅色](light.png)。以深色裁图左上角为原点，卡片右下外缘 (363,182)，按钮右下外缘 (347,166)，半径分别为 24 和 8，圆心同为 (339,158)。内缩含 1 点卡片边线。取消、Tab、确认、兄弟窗格焦点及重开通过。
- 重命名：[深色](rename-dark.png) / [浅色](rename-light.png)。保存键右、下各留 16 点。固定、解除固定、拖序通过。
- [快捷打开](quick-dark.png)及查找（[深色](search-dark.png) / [浅色](search-light.png)）：外 16、内 8，间距 8。查找切换、错误恢复及返回终端通过。
- 外观分段与下拉（[深色](picker-dark.png) / [浅色](picker-light.png)）：分段外 12、内 8，间距 4；下拉选项内 4，边线加留白 5，外 9。鼠标选择无残留焦点环。

复测：从根目录运行 `python3 -B zeterm-nsh/tools/broadway_probe.py target/zeterm-tmp/corners.json --tab-close --binary target/debug/zeterm`，分别替换模式为 `--tab-lifecycle`、`--find`、`--selection-style`，更换输出名加 `--dark`。快捷打开用 Ctrl+Shift+P 查看。

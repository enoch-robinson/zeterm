# B01 · 桌面最小宽度

2026-12-12，Linux GTK Broadway、NSH 0.9.0。桌面主窗口用 `WindowAttributes.min_size` 交由系统限制内容宽度，单位为逻辑点，外框另计。NSH 要求两个数均为正，故高度传 1，不另设产品高度限制。默认桌面启动大小仍为 1040×680。移动端不套用该约束。

```sh
cargo build --locked
python3 -B zeterm-nsh/tools/broadway_probe.py target/min.png --large-paste --binary target/debug/zeterm
```

- 直接拖动原生窗口右下角，目标宽度约 320。GTK 实际分配停在 800×568。再次向外拖动 224 点，读回 1024×568，窗口可继续放大。探针同时断言两次分配；截图含窗口装饰及部分外部空白。
- 另用调试构建和原始 PTY 尺寸夹具，在保持高度不变时从右边缘向内拖 450 点，再从新边缘向内拖 315 点，最后向外拖回 224 点。每次布局稳定后按 x，子进程用 `os.get_terminal_size(0)` 读到 [117×28 → 91×28 → 91×28 → 117×28](grid.json)。第二次向内拖没有继续压缩网格。
- 100% [浅色窗口](min.light.png)、[快捷打开进入图例](min.guide.png)。800 点时隐藏快捷键文字，命令仍可用。默认行距、图标和同心圆角不变。
- 200% 系统字体：[缩小前](min.wide.png)、[最小宽度粘贴确认](min.minimum.png)、[关闭确认](min.close.png)、[会话退出](min.closed.png)、[恢复放大](min.restored.png)。初测 Connected 被拆成两行，空间不足时收起工具栏中与系统标题重复的应用名。长操作组仍可换行。Esc 取消粘贴，下一次 x 到达原 PTY；关闭使用合成子进程。
- 拖动直接由系统处理，无另加过渡。既有 320 点截图仅作旧构建历史记录。macOS 和 Windows 共享该窗口属性，仍待各自主机验证。系统缩放与真实高 DPI 不等价。

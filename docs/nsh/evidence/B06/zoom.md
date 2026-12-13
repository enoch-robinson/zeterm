# 终端字号 · Linux GTK Broadway

2026-12-12，Release SHA-256 `6413cfa71606fd7ae4753e4f596dae4f6126697b4a6f45cb4b93d2fe4a57c6b2`。运行 `python3 zeterm-nsh/tools/broadway_probe.py target/zoom.json --zoom`。默认窗口、100% 字体。读取真实 raw PTY 尺寸，检查每次调整后只有检查键到达子进程。

- 初始 14 点 117×28，快速四次 Ctrl+= 后[浅色 18 点 92×21](zoom.larger.png)，切深色 Ctrl+- 后[17 点 97×23](zoom.smaller.png)，快捷打开搜索 reset 并执行后[14 点 117×28](zoom.reset.png)。[原始值](zoom.json)。光标紧随末字，工具栏尺寸、间距和圆角不随终端字号改变，既有各行保留。无字号插值。
- 连按原会使响应式绑定清理首个尺寸计时器。将其作用域移到终端，使用最终布局。NSH 32/32，含中英文、超范围偏好、上下限、重置和外观独立性；工作区 368 通过，33 忽略。Linux CLI 原生宿主[窄窗](zoom-host.png)，[200% 字体末项导航](zoom-large.png)，还原在默认值时禁用。未验物理高 DPI、读屏与其他原生平台。

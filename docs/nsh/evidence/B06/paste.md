# B06 · 终端复制与粘贴保护

2026-12-12，Release SHA-256 `42e67c896c8c6e73e55a6851418fd6dabba48e00b1695e767cc48aca0308a914`。Linux 原生 GTK 4.24.2、NSH 0.9.0、Broadway，隔离 HOME 和显示服务、无真实 Shell 输入。测试进程在 raw PTY 中只比较预置字节，不向日志保存剪贴板或会话流。

```sh
cargo build --locked --release
python3 zeterm-nsh/tools/broadway_probe.py target/paste.png --paste
python3 zeterm-nsh/tools/broadway_probe.py target/psmall.png --large-paste
```

## 输入行为

首次复现：拖动跨行选取后，Ctrl+Shift+C 和 Shift+Insert 能传回两行，但 Ctrl+Shift+V 没有触发粘贴；两行之间的换行原本会直接作为回车发往 PTY。改为仅在终端聚焦时绑定非 Apple 端 Ctrl+Shift+V，显式读取 NSH 剪贴板；原生粘贴事件沿用 `PasteBehavior::Report`，两条路径共用确认。对异步剪贴板读取与确认结果均核对原始会话，退出时关闭确认框。

- [选择](paste.selection.png)：拖选两行，Ctrl+Shift+C，Ctrl+Shift+V，Esc 取消，验证只有下一次按下的 `x` 到达子进程。
- 切深色、打开 DEC 2004，Shift+Insert 后确认。验证前后标记各一次，行间一个 CR。关闭 DEC 2004、切浅色、Ctrl+Shift+V 确认，只有正文与 CR。再只复制首行，粘贴无需确认并检查下一次按键，排除额外尾随字节。
- 再次打开确认框，让子进程自行退出，重新启动后验证首个输入为新键。测试只使用本轮 Broadway 显示服务的剪贴板。
- 单元测试覆盖尾随换行、CRLF、制表符、方向控制符、组合字符、含终止标记的 ESC 与 C1、NUL、DEL、1 MiB 边界。控制字符与超限内容整段拒绝；未验证各系统原生剪贴板是否会先截断 NUL。

## 外观与局限

NSH 0.9.0 的 GTK `AlertDialog` 内置浅色危险按钮白字对比度仅 3.76:1，固定像素字体也不会跟随字体 DPI。保留 NSH 对话框的语义、焦点、Esc 及回调，Linux 通过 GTK 样式提供器将非 Sheet 确认框绑定主题令牌。版本升级时复核宿主类名。

- [浅色](paste.light.png)、[深色](paste.dark.png)：默认聚焦取消；12 点圆角面板、8 点圆角操作、20 点内距与 8 点按钮间距。标题和正文按 96 dpi 分别为 16、14 逻辑点，文字换行，不回显剪贴板。危险按钮实测底色与主题相符，按令牌计算字色对比度浅色 6.46:1、深色 7.96:1。
- [浅色悬停](paste.light.hover.png)、[深色悬停](paste.dark.hover.png)，文字对比度 8.26:1、9.44:1。[浅色按住](paste.light.pressed.png)、[深色按住](paste.dark.pressed.png)：焦点环移动至确认键；按住时底色仍是悬停色，未观察到独立按压色。保留此差异，不判定按压动效验收通过。
- `gtk-xft-dpi=196608`：[字号修复前](paste.scale-before.png)、[宽窗](psmall.wide.png)、[窄窗](psmall.narrow.png)。系统字体放大后，原关闭按钮所需宽度 349 点，[在 320 点窗口被裁切](close.scale-before.png)。标题保留动作对象，按钮改用短动词，[修正后](psmall.close.png)完整显示并[实际关闭](psmall.closed.png)。
- 一次并行采样复用了相同显示编号，出现无法连接显示服务及重开超时，不能作为产品验收。探针改用独立的本地端口和显示编号。GTK 仍有帧计时与系统换色提示。物理高 DPI、读屏、系统减少动效、macOS 和 Windows 待测。

## 工程复核

工作区格式、全目标检查、严格 Clippy、Release 构建通过。工作区 371 通过、33 忽略，NSH 检查与 35/35 通过；`nsh run --target linux` 启动 Rust 原生宿主。以上 100% 与 200% 截图来自同一固定 Release，在独立 Broadway 显示服务中采集。

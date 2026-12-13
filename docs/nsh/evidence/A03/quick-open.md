# 快捷打开 · Linux GTK Broadway

2026-12-12，NSH 0.9.0，100% 缩放。仓库根目录运行 `cargo build --release --locked` 和 `python3 zeterm-nsh/tools/broadway_probe.py target/quick.png --quick-open`。测试使用隔离目录与真实 PTY，固定字节交互，不读取用户终端。

- **键盘与焦点**：Ctrl+Shift+P → Enter 启动；再打开，输入不存在的操作，Esc 清空、Esc 关闭，按 x；再打开，搜索 terminal，Enter 返回，按 x。子进程仅响应连续的 x，两个标记顺序均正确。另在交互 Shell 中输入 `echo before`，打开面板后取消，接着输入 `after; exit 7`，[结果](quick-resume.png)是 beforeafter 及退出码 7。追加重开检查：首个进程切到备用屏、开启括号粘贴后以半截 OSC 退出。从快捷打开再次启动，验证新会话首个标记及首键回显均正确。读取任务由工作区持有，关闭面板不会中止输出。
- **状态**：[已连接](quick-active.png)显示返回动作；[无结果](quick-empty.png)保留搜索框。面板打开时记录动作身份；会话在弹层内结束时禁用返回，避免变为新建。外观与工具栏共用偏好，Headless 覆盖中文操作、方向键、无结果、清空、选择和关闭。
- **几何与字号**：[浅色](quick-fade-late.png) / [深色](quick-dark-wide.png)面板上限 480 点，外角 16，内缩 8，内角 8。正文 14，辅助 12；选择行与搜索框左右对齐。约 [320 点窄窗](quick-narrow-open.png)隐藏快捷键提示，操作组换行，左右保留 16 点；窄窗样本在反馈颜色修正前采集。
- **颜色与反馈**：原先整体透明度使按压文字变淡，改用独立背景色。首次深色危险操作按压对比仅 4.35:1，修正后亮暗令牌对比测试通过。实测[浅色悬停](quick-hover.png)、[按压](quick-pressed.png)、[深色悬停](quick-dark-hover.png)、[按压](quick-dark-pressed.png)，字形不动，底色可区分。图标复用 20 单位网格、1.5 描边。
- **焦点**：最初 Tab 后的环为默认灰色，原因是组件构造时立即读取主题。改用响应式 `ring_color` 后，实测[浅色 Tab](quick-key-light.png)与[深色 Shift+Tab](quick-key-dark.png)均使用应用焦点色，控件与相邻元素不位移。
- **动效**：入口底色 120 ms，面板选择即时更新。已采集打开[早期](quick-fade-early.png)与稳定态；截图不能证明淡入时长或帧率。减少动态效果下禁用过渡和 Dialog 淡入，已测操作；实际系统级减少动效、物理 2× 缩放、读屏、跨端按键与高对比模式未验。GTK 仍报告帧时间与主题设置警告。

## 工程检查

Linux 运行 `nsh run --target linux`，首次构建宿主用时 5 分 27 秒，早期探针等待上限不足。延长启动超时后 [NSH 原生开发宿主](quick-nsh-host.png)成功打开面板。正式桌面入口为根目录 `cargo run --locked`，GTK 输入补丁在该入口安装，CLI 截图不作为输入法证据。

修正焦点后：`cargo fmt --all -- --check`、`cargo check --workspace --all-targets --locked`、`cargo clippy --workspace --locked -- -D warnings` 通过，`cargo test --workspace --locked` 367 通过、0 失败、33 忽略；应用目录 `nsh check && nsh test` 29/29（含 6 项界面测试）。

## 200% 字体缩放

在临时 `XDG_CONFIG_HOME/gtk-4.0/settings.ini` 写入 `[Settings]` 和 `gtk-xft-dpi=196608`，对应 GTK 192 dpi、NSH font_scale 2。隔离启动调试二进制，按 Ctrl+Shift+P，搜索 dark 后 Enter；收窄窗口，重新打开，方向键上移至最后一项，Enter 跟随系统。

- [修正前](scale-before.png)：约 380 点宽时，固定 36 点行高使最后两行相互覆盖。
- [宽窗浅色](quick-scaled-open.png)和[窄窗深色](quick-scaled-small-open.png)：入口、搜索框和列表项改用最小高度，按内容扩展，提示快捷键按可用宽度与字号折算。字形和选中底片不再交叠。
- [约 320×568 点](quick-low-scaled-320-last.png)：搜索提示省略，搜索框完整可访问名称不变；末行折为两行，方向键可滚到最后一项。[较高窗口执行后](quick-more-scaled-320-result.png)已回到系统模式、焦点环在快捷打开上。

这是字体放大验证。物理显示器 2× 像素密度、外部读屏和跨屏移动仍未验证。

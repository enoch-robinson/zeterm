# A03 · 外观选择器

2026-12-12，Fedora Linux、GTK 4 Broadway、NSH 0.9.0。隔离 HOME 和 XDG_DATA_HOME，使用系统浅色外观。窗口上部截取自实际 Rust 应用。

1. [跟随系统](system-light.png)：显示器与太阳并列；启动本地 Shell 后用鼠标切换深色，继续输入，原会话输出保留。
2. [重启](dark-restart.png)：系统仍为浅色，重启后读到深色偏好，月亮选中，终端尚未启动。
3. [键盘选择](light-keyboard.png)：Tab 进入组，左箭头选中太阳，窗口恢复浅色，隔离的 NSH storage.json 中 appearance 为 light。

圆角、图标、间距、对齐和明暗选中状态已目视检查。主题选择用 48×28 点等宽段，外半径 12、内半径 8，内缩 4。焦点使用不挤占空间的 ring。仅选中系统模式时显示生效外观。尚需验证低动态模式、键盘焦点对比、悬停与按下反馈、系统实时换色、读屏和多平台效果。图像不能证明过渡流畅。


新版运行 `nsh check`、`cargo fmt -- --check`、`cargo clippy --locked --offline --all-targets -- -D warnings` 均成功；`nsh test` 7 passed, 0 failed（4 Rust + 3 UI）。新增 UI 测试覆盖偏好优先级和减少动态效果条件下的方向键选择。

## 本地会话操作

2026-12-12 · GTK Broadway。使用 NSH Button 和 AlertDialog。[深色确认](pre-cancel.png)按 Esc 后无需额外点击即可输入 `echo resumed`；[浅色确认](light-confirm.png)中可见原会话输出及取消焦点环；确认后[退出状态](closed.png)保留输出并恢复打开按钮。标题、说明和两个操作未截断，弹窗居中、按钮间距一致。尚未验证高 DPI、读屏和过渡时间。

后续补充：GTK 确认框明暗令牌、默认取消焦点、200% 字体与 320 点窄窗关闭修正见[粘贴与关闭确认](../B06/paste.md)。

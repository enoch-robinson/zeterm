# A03 · 原生控件反馈与会话边界

2026-12-12，Linux GTK 4、NSH 0.9。应用使用真实原生按钮、单选项和标签；图例与四窗工作区由 Broadway 呈现。测试使用隔离 HOME 与合成 PTY。

## 可维护性

- [设计规范](../../../../DESIGN.md)与 [theme.json](../../../../zeterm-nsh/theme.json) 定义紧凑、常规、列表最小高度 32 / 34 / 36 点及焦点宽度 2 点。[主题测试](../../../../zeterm-nsh/tests/theme.rs)验证令牌可解析、尺寸有序、焦点宽度与文本对比度。
- [Control](../../../../zeterm-nsh/src/ui/controls.rs) 覆盖 Button、Radio、Tab。三者的 NSH 交互构建器是分别生成的固有方法，使用同一实现扩展，保留原生键盘与可访问语义。外观、图例、快捷打开、会话、设置、工作区 14 处调用 `.feedback()`。共用 120 ms 悬停与按压过渡，减少动态时置零。选中、危险、主操作各自表达意图。
- [会话集合](../../../../zeterm-nsh/src/ui/sessions.rs)统一更新活动项、粘贴代次与布局；[视图](../../../../zeterm-nsh/src/ui/sessions/view.rs)处理标签、焦点滚动、键盘与恢复入口；[窗格运行时](../../../../zeterm-nsh/src/ui/sessions/runtime.rs)消费 PTY 事件。槽位枚举替代独立的自动启动、待恢复、已就绪标记与可选通道。只有 Starting 和 Running 持有输入通道。关闭确认是可撤销操作；确定关闭后进入 Closing，继续排空输出，无法再发送数据或移除窗格，直至退出。
- 这是本机终端的展示层边界；未覆盖远程重连、跨窗口迁移、原生读屏和全部组件变体。

## 复验命令

```sh
cargo build --locked --release
for mode in guide lifecycle restore tabs paste large-paste palette; do
  python3 -B zeterm-nsh/tools/broadway_probe.py "target/$mode.json" "--$mode"
done
```

第一次并行调试运行在恢复后读取选中项时失败。截图已选中左下，四个 PTY 的输入与尺寸也已核对，未留存失败时的文件值，不能确定原因。NSH 文件后端异步 `sync_all` 后原子替换，固定截图延迟不能充当提交确认。探针改为最多 4 秒观察选中项提交，保留完整 ID、比例、尺寸、键盘与无自动进程断言。调试版和中间 Release `92447d12…` 复跑通过；中间版的布局 JSON 与启动前、待连接、首次启动、恢复、深色五张截图均和[前次恢复](../B09/restore.md)逐字节相同。

## 当前 Release 实测

SHA-256 `655270a93d09a634b297c36be28746cd428bea120f2cec4218f8f0ce0008f766`。使用 [GTK 探针](../../../../zeterm-nsh/tools/broadway_probe.py)。

- `--guide`：对真实截图 (435,298) 起的 96×16 点色块逐像素核对。浅色[悬停](slot-guide.light.hover.png) `#E1E8F3`、[按压](slot-guide.light.pressed.png) `#D2DEF2`，深色[悬停](slot-guide.dark.hover.png) `#2B3444`、[按压](slot-guide.dark.pressed.png) `#334054`，四组各 1,536 像素全部匹配令牌。[展开中间态](slot-guide.light.opening.png)能看到箭头旋转、后续行下移；[紧凑逆序](slot-guide.dark.compact.png)切换成功。两轮 Esc 后均只有 `x` 进入原 PTY。截图非精确动效计时。
- `--lifecycle`：先 Esc 取消关闭、原 PTY 收到 `x`。再打开[关闭确认](slot-lifecycle.confirming.png)，让子进程自行退出，[显示退出码 7](slot-lifecycle.exited.png)且对话框消失；没有自行重开。用户点击后[新 PTY](slot-lifecycle.reopened.png)仅接收 `y`、`q` 后[正常退出](slot-lifecycle.finished.png)。探针在弹窗区检查危险按钮实色面积，防止未弹出却误判通过。
- `--restore`：强杀后[未自动连接](slot-restore.waiting.png)，焦点在左下 C，Enter 仅启动 C；800 点[深色四窗](slot-restore.dark.png)。[实测 JSON](slot-restore.json) 与上次逐字节相同；A 53×9、B 34×12、C 53×15、D 34×12。`--tabs`：[双 PTY](slot-tabs.json) 均为 91×20，独立输入、粘贴、DSR、退出码 7 与移除后 91×22 均通过。
- `--paste`：普通、括号、多行确认与取消、退出重开隔离。`--large-paste`：200% 字体，内容宽度从 800 恢复到 1024，高度 568；[关闭前](slot-large-paste.close.png)默认聚焦取消，正文完整换行，[关闭后](slot-large-paste.closed.png)保留末屏。`--palette`：每主题 258 项颜色查询与实际色块核验通过。
- `cargo fmt --all -- --check`、全工作区 `check --all-targets --locked`、严格 Clippy、Release 构建通过。`cargo test --workspace --locked`：376 通过、33 忽略；`nsh check && nsh test`：48/48。GTK 偶有重复帧时间与颜色方案接口提示，仍需物理主机核查。

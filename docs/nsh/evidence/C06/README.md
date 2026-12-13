# C06 · 双栏传输与会话活动

2026-12-12，Linux x86_64，NSH 0.9.0 原生 Rust 应用，GTK 4 Broadway 虚拟显示。测试使用独立 HOME、合成加密库、仅回环监听的受控 SSH/SFTP 服务、合成文件；核对两端落盘内容。不是公网或第三方服务器互操作测试。

```sh
cargo build --release --locked -p nsh-app-zeterm-nsh -p zeterm-storage -p zeterm-ssh \
  --bin zeterm --example directory_fixture --example desktop_fixture
probe() {
  python3 -B zeterm-nsh/tools/broadway_probe.py "target/$1.json" \
    --binary target/release/zeterm --ssh target/release/examples/desktop_fixture \
    target/release/examples/directory_fixture "${@:2}"
}
probe transfer --transfer
probe mismatch --dark --verify-failure mismatch --disconnect-transfer
probe unreadable --dark --verify-failure deny-verify
probe large --dark --large-sftp
```

## 调试版验证

Debug `53d220290e0431118f8b3c3a5a2a2b1299c4c9b96285960f1d3bf1a7b2dfb119`。命令同上，改用 debug 路径。校验错误通过服务端标记和真实画面核对；JSON 中的 `verify_fault` 是注入条件。

- [复核](files75d.download-review.png)列出账号、主机、端口、两侧路径和回读规则。确认前未创建目标。下载 2,048 字节、上传 1,048,579 字节逐字节吻合；[回读中](files75l.verifying.png)与[通过](files75l.uploaded.png)分开，已刷新目标列表，保留原选中行。下载同名时[提示冲突](files75l.conflict.png)。
- 回读时服务端只翻转第一个字节但不改变长度，[内容不一致](files76d.mismatch.png)。允许写入但拒绝重新打开读取，[已写入、无法校验](files75d.deny-verify.png)。两者均未显示为成功。
- 浅色轮 4 MiB 受控慢下载在 229,376 字节暂停，Esc 返回原 Shell，服务端收到输入；[会话活动](files75l.activity.png)显示原文件与进度，点继续后写入增长，点 SFTP [重开原目录](files75l.reopened.png)，核对[取消](files75l.cancelled.png)后保留的 720,896 字节完整前缀。深色拒绝回读轮分别为 262,144 和 786,432 字节。每轮只有一次 SSH 认证，原库字节不变，未保存 known_hosts。
- 受并行构建影响，一轮在途块尚未完成时已开始比对暂停文件长度，截图已显示暂停。探针改为先保留暂停截图再跨时间窗口核对，仍要求返回终端并打开 Pulse 后长度不变。曾在关闭保险库后读取已销毁的账号导致 SSH 未交接，现于关闭前取出账号。
- [800 点宽、200% 文字复核](files75x.large-review-more.png)路径独立滚动，[取消](files75x.large-return.png)返回原属性。首次大字下载成功但状态行底部被裁，已给双行任务区留出高度。

## 视觉和边界

- 圆角与层次：沿用 16 点浮层、主题控件和 4 点进度轨；系统正文 14、状态 12，字段换行。等宽两栏由单线分隔，任务名与进度同一左边缘，末端操作靠右。浅深状态使用主题文字及错误色，有明确文本。
- [悬停](files75l.hover-copy.png)和[按住](files75l.pressed-copy.png)颜色不同，按钮与相邻内容位置不变。Esc、Ctrl+Shift+I 和终端返回输入已验。控件复用原生 Button、Progress 和 Dialog，按采样更新，进度不做逐帧补间。完整键盘路径、读屏、物理高 DPI、减少动态及准确反馈时长未验。
- 限制：每窗格一个任务，暂停依赖当前连接。无跨连接恢复、队列调度、限速、远端中转或自动清理保证。目录项大小是读取目录时的快照，进行中的字节数以任务行为准。未验磁盘满、几十 GiB 文件、源并发改写或跨平台。

## 断线和大字复测

Debug `aa5fa9b9e4408afa77e943bb5984fceca584fe97634c343016c2e09711dbe055`。深色轮下载后先在本地把数据改成等长的另一段内容，再次下载返回冲突，逐字节证明编辑未被覆盖。4 MiB [传输](files77d.running.png)在 163,840 字节暂停，继续后终止回环服务，保留 688,128 字节正确前缀。[文件面板](files77d.disconnected.png)同时显示 SSH 已结束和传输中断，[Pulse](files77d.offline-activity.png)保留记录，已撤下继续及打开文件操作。等待后文件未增长，认证未重试。800 点、200% 系统文字下[复核下载](files77x.large-download-review.png)并[完成](files77x.large-download-complete.png)，校验结果、文件名和关闭按钮均完整显示。两轮均仅认证一次，原库未变。

## Release 复测

Linux Release `9a934bf942aac73cde50bd7b5c0f8cfa96b11e256f91a6d8b528e97606bdf198`，同次构建应用与两个夹具，早于面包屑。三轮各认证一次。浅色[上传通过](files78l.uploaded.png)，[暂停](files78l.activity.png) 229,376 字节，恢复后取消保留 786,432 字节；深色[等长错误](files78d.mismatch.png)，相同位置暂停，恢复后[断线](files78d.offline-activity.png)保留 819,200 字节。两轮均核对完整前缀、同名编辑未被替换及 Shell 收发。深色 [800 点、200% 文字](files78x.large-download-complete.png)完成 2,048 字节下载。工作区格式、全目标 check、严格全目标 Clippy 通过；测试 409 通过、0 失败、34 忽略。

## 路径编辑与暂停中取消

Linux Debug `3e52459314d1c276402e6b47bb4c47ba4091debf36e5dea846cf8250619d28a8`，深色 `--verify-failure deny-verify`。打开下载复核后[编辑目标路径](files84d.review-withdrawn.png)，原栏自动回到属性，取消编辑后需重新复核；确认前目标不存在。慢下载在 262,144 字节暂停，从 Pulse 继续并跳回原目录。再从 [Pulse 暂停](files84d.pulse-paused.png)，保持在 786,432 字节，[直接取消](files84d.cancelled.png)后服务端确认关闭，文件大小未增加，逐字节核对前缀。全程一次认证，终端仍可收发。

## 另存为与并发重名

2026-12-12，Linux x86_64，GTK 4 Broadway、NSH 0.9.0，独立 HOME 和合成 SSH 服务。复用上方传输与大字命令。Debug `a888558007876cad09e25d4c30061fdb05ef4e89391595cb026baceed72e6553`。使用同一应用、目录生成器和 SSH 夹具。

- [另存为悬停](files88l.rename-hover.png)显示提示，按住时[加深底色](files88l.rename-pressed.png)。铅笔按钮占 32 点，操作行与右端确认按钮对齐，按压未改变位置。沿用控件令牌与圆角、12 点标签和 14 点正文、8 点间隔，深浅以文字和禁用态同时反馈。
- 首次使用普通输入框时，非法名称按 Enter 导致失焦，换成支持初始值的共享名称字段。[复测](files88l.invalid-copy-name.png)输入 ../rival.txt，Enter 不提交，2 点焦点环保留，Ctrl+A 改正后 Enter 进入[路径复核](files88d.rival-review.png)。此时服务端没有创建目标。
- 上传确认后，服务端第一次 LSTAT 返回不存在，收到带 EXCL 的 OPEN 时先创建内容为 other writer 的同名文件，返回通用 Failure。观察到客户端第二次 LSTAT；[冲突提示](files88l.upload-conflict.png)显示目标已存在。逐字节核对竞争写入未被覆盖。两轮均保留本地等长编辑，另存为 [copy.txt](files88d.saved-copy.png) 内容与 2,048 字节源一致。两轮各一次认证，终端输入正常。
- 深色 800 点宽、200% 字体：[输入 discard.txt](files87x.large-save-as.png)、[取消](files87x.large-discard-name.png)后按[原名下载](files87x.large-download-complete.png)，未生成草稿文件。大字首轮误点取消按钮左侧，已校正。并行运行时首次下载结束时间不稳定，探针改为等待受控服务 CLOSE 再操作任务行。
- 控件复用原生 Button 和 Input，切换无离场动画。截图验证正常、编辑、禁用、错误、取消、成功；未测准确反馈时长、减少动态、全键盘链路、读屏、物理高 DPI 和其他平台。
- Cargo 格式、全目标检查、严格全目标 Clippy 通过，工作区 409 通过、0 失败、34 忽略。NSH check、56/56 与 Linux Runner 启动通过。保留 proc-macro-error2 未来兼容性警告及虚拟显示 GDK 帧计时警告。

Release `96f7670e233e53852311525ba56085a9fd23bd78946096e718ab5d0a40ae6949`，以上方 probe 命令分别运行：

- [浅色 --transfer](files89l.json)：冲突后重开复核，[将备忘.txt.bak 另存为备忘.txt](files89l.renamed-upload-review.png)，点复核后目标仍不存在。确认上传后[回读通过](files89l.uploaded.png)，本机原文件和远端新文件均为 1,048,579 字节，逐字节一致。
- [深色 --dark --verify-failure mismatch --disconnect-transfer](files89d.json)：同样保留并发写入，上传校验注入等长错误，随后[周报.txt 下载到 copy.txt](files89d.copy-review.png)，验证副本 2,048 字节，原本机编辑未变。慢下载恢复后断开，前缀 884,736 字节。
- [浅色 --large-sftp](files89x.json)：[800 点、200% 文字](files89x.large-save-as.png)放弃草稿并按原名下载。三轮均只认证一次。

## 窗格传输队列

2026-12-12 · Linux x86_64，GTK 4 Broadway，NSH 0.9.0，隔离 HOME、合成数据和真实 SSH/SFTP 回环。复用页首 probe 函数；Debug 改为 target/debug。Debug 应用 SHA-256 `b65f1683ca6f8696a11a5e6affe93d107b65f5a99b3d7a633218d340dd42963b`。

- `probe queue --queue` 和 `probe queue-dark --dark --queue`：[浅色](files93l.json)、[深色](files93d.json)通过。4 MiB 下载在 98,304 字节暂停。另两项使用相同远端来源、不同本机目标。取消 [skip.txt](files93d.withdrawn.png) 后等待数从 2 降至 1，未产生该文件。取消当前项，服务端观察到 CLOSE，keep.txt 自动下载，逐字节验证 2,048 字节，首项大小未增长。每轮只认证一次。
- 关闭 Pulse，在原 Shell 输入 x，再打开，三项[保留](files93d.retained.png)。[关闭中间结果](files93d.dismissed.png)后，点最后一项的 SFTP 文件，[恢复 Documents 和 reports](files93l.task-folders.png)，服务端收到对应列表请求。
- 首次画面长路径挤掉文件名。调整为先列方向和文件名，目录尾部截断，[悬停看完整目标](files93l.queue-target.png)。沿用 16 点浮层圆角、14 点标题、12 点状态、4 点行距和进度轨，操作右对齐。取消后按钮原位切换；失败用错误色及文字。离开后重新打开，Esc 有 2 点焦点环。
- `probe queue-full --dark --queue --disconnect-transfer`：[8 项满载](files94d.queued.png)停止显示新增入口。终止服务，重新打开 Pulse，[首项中断与等待项未开始](files94d.offline-retained.png)分别呈现，操作只剩关闭。[落盘核对](files94d.json)：首项 98,304 字节，余下 7 项均未创建。
- `probe large --dark --large-sftp`：[800 点宽、200% 字体单项下载](files93x.large-download-complete.png) [通过](files93x.json)。补跑 `probe queue-large --large-sftp --queue`：[浅色双项](files96x.large-queued.png)和 [Pulse 明细](files96x.large-activity.png)通过，两次下载各 2,048 字节，底部状态换行后仍可关闭，[会话输入](files96x.json)正常。真机高 DPI、读屏、减少动态、精确帧时、跨平台未验。当前逐个复核入队，记录仅属窗格内存，不跨重启。

- `probe queue-mixed --queue --verify-failure mismatch`：[四项混排](files94m.mixed-results.png) [通过](files94m.json)。首项暂停时上传目标不存在，取消后服务端接收 6 字节 sample，回读故意翻转首字节。Pulse 显示校验失败，后两项分别落盘 2,048 字节，逐字节一致。

- 工程门禁：`cargo fmt --all -- --check`、`cargo check --workspace --all-targets --locked`、全目标 Clippy `-D warnings` 通过。`cargo test --workspace --locked` 汇总 409 通过、0 失败、34 忽略。通过 `zeterm-nsh/tools/nsh_linux.py` 执行 NSH check、test（56/56）、run，Linux Runner 启动成功。保留 proc-macro-error2 未来兼容性提示、虚拟显示 GDK 帧时间警告。

Release `0bd09e36342f09244c4b4b7bece284e6fe131a6719e49a0193bf686205355ad7` 同版复测通过：

- [浅色等待](files95l.queue.png) / [数据](files95l.json)、[深色重开](files95d.retained.png) / [数据](files95d.json)：首项 98,304 字节停止，第二项目标不存在，第三项 2,048 字节核对通过。
- [满载断线](files95f.offline-retained.png) / [数据](files95f.json)：7 个等待目标均未写入。
- [双向传输回归](files95t.json)：下载 2,048 字节，上传 1,048,579 字节，改名、冲突保护、暂停和取消通过。四轮各认证一次。

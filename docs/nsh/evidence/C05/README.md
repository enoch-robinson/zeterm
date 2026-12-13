# C05 · 同一 SSH 连接的文件浏览与新建目录

2026-12-12，Linux x86_64、NSH 0.9.0、GTK Broadway，Debug `58869b83a9df7cd4518dd01b5b89bb54579e7cf849a3a2d68aab2832e13023bc`。独立 HOME、合成加密保险库、回环 TCP 上的 russh 0.66.1 和 russh-sftp 2.1.1 受控服务。远端清单是合成数据，创建仅允许夹具固定的沙箱路径。本机与受控服务都核对了实际文件系统。未接触用户 SSH 或系统密钥链。

```sh
cargo build --locked -p nsh-app-zeterm-nsh -p zeterm-storage -p zeterm-ssh --bin zeterm --example directory_fixture --example desktop_fixture
for mode in light dark; do
  flag=""
  if [ "$mode" = dark ]; then flag=--dark; fi
  python3 -B zeterm-nsh/tools/broadway_probe.py "target/files-$mode.json" $flag --sftp \
    --binary target/debug/zeterm --ssh target/debug/examples/desktop_fixture target/debug/examples/directory_fixture
done
```

两轮结果均为 `{"authentications":1,"shell_input":true,"created_both":true,"retried_denial":true}`。服务端只在已有 Shell 的同一连接上接受 SFTP 请求；关闭面板后 x 到达原 Shell，q 正常关闭。验证只信任本次、未写 known_hosts、保险库字节不变。

- [明](files52l.files.png) / [暗](files52d.files.png)：Ctrl+Shift+F 打开，左侧本机主目录，右侧是 REALPATH "." 返回的 /work。相同边距、同宽双栏，标题、工具行和路径对齐，浮层 16 点、控件用主题圆角。系统字 14 / 12 点，权限为独立次行。窄至 [800 点](files52d.minimum.png) 仍保留地址和全部工具；长路径在单行字段内横向查看。
- [悬停](files52l.hover.png)与[按下](files52l.pressed.png)底色逐级加深，行高不变。[加载](files52l.loading.png)期间禁用导航，[中文文件](files52l.both.png)两侧分别显示 6 B 和 2.00 KB。服务端检查点核对进入、后退、前进、上级和刷新。两次[权限拒绝](files52l.denied.png)均留在原目录，重试只读同一被拒绝目标。
- 地址栏 Enter 进入[空目录](files52d.empty.png)。[名称聚焦](files52d.new-folder.png)后输入 ../archive，首次发现原生默认提交丢焦点。改为保留焦点提交，[非法名称](files52l.invalid.png)无法提交且能直接全选改正。两栏[创建结果](files52d.created-both.png)均已核对，远端能继续进入新目录。切换点文件后[选中隐藏项](files52l.selected.png)。
- 服务按 100 项一批返回 [10,000 项](files52l.many.png)。滚轮事件仅滚动了几行，未测从头连续滚到底；当前目录搜索先[无匹配](files52l.no-match.png)，输入大写 REPORT-09999 后 Enter [选中最后一项](files52l.last.png)，路径与大小正确，无额外目录请求。缩小后选择保持，Esc [返回终端](files52d.back.png)。
- 已观察原生浮层开合、控件反馈、错误和选中切换。未测准确动效时长、减少动态、200% 字体、物理高 DPI、读屏、文件操作断网及跨平台。未做竞品对照。NSH 列表回收不等于网络分页；库的 read_dir 仍会汇集整个结果，极大目录的内存上限需另验。

## 排他创建与并发冲突

Linux GTK、Debug `41df2b71447f5ab8a8b39ec958bbcf0d74b1e0969251e0e1a4597d312caf24c2`。同上命令的浅色轮通过。原 Release 的本地目录断言失败时截图仍处于“正在创建”，探针已改为等待沙箱路径出现再检查类型，不据此推定失败原因。

- 每栏[纸页与文件夹](files62l.files-created.png)使用独立加号线条图标、32 点按钮、悬停提示、本机 / 远端可访问名称。[重复名称](files62l.duplicate.png)在字段旁提示，可全选改正。左侧 local.txt、右侧 draft.txt 实际均为 0 字节，既有中文文件内容不变。
- 两栏分别在输入 race.txt 后、提交前由探针另写入 2,048 字节。[左侧明确同名，右侧通用失败提示核对](files62l.conflicts.png)。本机排他创建，服务端校验 WRITE、CREATE 和 EXCLUDE 三标记并使用独占创建，冲突返回 SFTP v3 Failure。[两侧刷新](files62l.refreshed.png)后逐字节核实另一写入者的内容，两侧都未截断。服务端只见一次 race.txt 打开尝试，整个会话仅认证一次。
- 同上命令以 `--large-sftp --dark` 替代 `--sftp`，GTK 字体 DPI 200%。初次发现工具栏状态断字、底部操作不可见。缩短本机标题，图标收起重复文字，浮层利用上部余量。复测 [800 点宽](files62d.minimum.png)的路径、列表、创建和隐藏项均可达；[非法名和禁用](files62d.invalid.png)、[取消](files62d.cancel.png)、[创建本机文件](files62d.created.png)、[Esc 返回](files62d.back.png)及 Shell 收发通过。焦点环、输入、错误与取消没有重叠，底部两组图标对齐。文字缩放不是物理高 DPI。

## 文件属性和异常恢复

2026-12-12，Linux GTK Broadway，Debug `dfdafca91ad1834900d4c08278d6d17269170ab48ae35f7233d1c9b3146b9c13`。同上双轮命令、受控回环服务。明暗各 1 次 SSH 认证，Esc 后原 Shell 收发成功；大字轮曾未进入连接确认，所截画面仍在主机列表，调整页面切换等待后重跑通过。

- 两栏[浅色](files68l.properties.png) / [深色](files68d.properties.png)属性：完整可选路径、6 与 2048 字节、权限及八进制、2024-02-29 UTC、UID / GID。未多发目录请求，[返回列表](files68l.return-to-list.png)保留选中。800 点、200% [独立滚动](files69x.properties-more.png)，左右底行按字号预留空间。12 / 14 点标签与值，主题色与同一套控件，路径可换行。
- 隐藏已选点文件时[收起属性并清除选择](files68l.dotfile-hidden.png)。[条目缺少类型](files68l.sparse.png)时确认没有逐项请求；按需 LSTAT 区分[链接本身](files68l.link.png)、[仍然未知](files68d.unknown.png)、[可进入的目录](files68l.resolved.png)。未提供的大小、时间和身份字段不显示。确认服务端未收到链接对应的 OPENDIR。
- [写权限拒绝](files68d.denied-write.png)后的刷新只读，服务端没有第二次写请求。深色轮中服务端在排他创建、CLOSE 均确认后延迟响应刷新，界面[明确已创建](files68d.refresh-timeout.png)，用户刷新后读回空文件。客户端库请求也有独立超时，不能从截图推断由哪层触发。
- `cargo test --locked -p zeterm-ssh --lib sftp::tests` 25/25。真实 SFTP v3 双工流验证 chmod 只传 permissions，非空文件改为 0640 后内容、属主、组和修改时间保持；跨类型非相邻重名整批拒绝，缺少大小与 0 字节区分，闰日和特殊权限位正确。chmod 仅验证协议层。未验读屏、物理高 DPI、准确过渡时间及 Windows / macOS。

## 双栏路径导航

2026-12-12，Linux GTK Broadway，Debug `3e52459314d1c276402e6b47bb4c47ba4091debf36e5dea846cf8250619d28a8`，使用上文的 `--sftp` 和 `--dark --sftp`。明暗各认证一次，Esc 后原 Shell 收到输入。

- [两侧深路径](files81l.forward.png)在同一基线上显示，当前目录和最近两级父目录使用不同字重和明度。点击 [work](files81l.breadcrumb.png) 和 [根目录](files81d.root-path.png) 后均核对服务端列目录记录，本机选中项未丢失；逐次后退回到 reports。
- 点铅笔，输入 /many 后[取消](files81l.cancel-path.png)，确认未发送列目录请求。拒绝访问后[输入绝对路径](files81l.typing.png)，Enter 打开 /work/empty。深浅两轮继续完成创建冲突、链接不跟随、万项筛选，深色另验刷新超时。
- 首轮链接属性返回操作点在按钮外，已按实际界面调整探针。大字和普通版并行时曾在主机指纹出现前点击，后续探针等待指纹卡片绘制。
- 同一 Debug 版本，深色 800 点宽、200% 文字。进入 [Documents](files85x.documents.png) 后仅保留最近一级父目录，新建本机文件并[下载、校验周报](files85x.large-download-complete.png)，两侧当前目录名完整。初次指纹采样位置落在卡片上方，另一次进入目录后过早点击新建；修正取样位置及目录切换等待后通过。工作区格式、全目标 check 与严格 Clippy 通过，测试 409 通过、34 忽略；NSH check 和 56 项测试通过。

# Zeterm · Rust + NSH

仓库根目录统一维护 Cargo 工作区和锁文件。使用 Rust 1.97+（2024 版）、NSH CLI 0.9.0 和原生开发库（Linux 需要 GTK 4.14+、pkg-config）。在仓库根运行 `cargo run --locked` 启动桌面应用，二进制名为 `zeterm`。

```sh
cargo fetch --locked
cargo check --workspace --locked --all-targets
cargo test --locked --workspace
cargo clippy --workspace --locked --all-targets -- -D warnings
cargo fmt --all -- --check
cd zeterm-nsh
nsh check
nsh test
nsh run
```

Linux 构建环境与隔离方法见[基线](../docs/nsh/evidence/A01/linux.md)。`nsh.json` 指向 Rust `App`；`App.test.tsx` 仅用于无头测试。

### Linux 并行构建与缓存

日常改 Rust 界面用根目录 `cargo run --locked`。NSH 各命令共用生成工程和构建目录，请在根目录依次执行：

```sh
python3 zeterm-nsh/tools/nsh_linux.py check &&
python3 zeterm-nsh/tools/nsh_linux.py test &&
python3 zeterm-nsh/tools/nsh_linux.py run --target linux
```

入口固定使用 `zeterm-nsh/target`，默认 4 个 Cargo 任务（可用 CARGO_BUILD_JOBS 调整），同一时间只接受一个 NSH 命令。运行窗口关闭前锁仍有效。收到 INT、TERM 或 HUP 时转发到子进程组。直接调用 nsh 不受入口互斥保护。根 Cargo 继续使用 `target`；同一工作区的 check、test、clippy 请串行，避免切换工具链和编译配置造成多套缓存。

排查用 `lslocks -o PID,COMMAND,MODE,PATH`、`ps -o pid,ppid,pgid,etime,pcpu,args -p PID` 和 `du -sh target zeterm-nsh/target`。先确认持锁者、停止对应构建并核对锁释放，再清理过期缓存。不要删锁文件解锁。

### NSH 0.9 的 RSA 兼容层

从仓库根或其子目录执行上述命令，让 Cargo 自动读取根 `.cargo/config.toml`。NSH 的独立工作区同时解析 quickjs-jit-stdlib 0.14.2 与 russh 0.66.1。前者请求已取消的 `rsa/sha2` 特性，后者需要稳定版 0.10。仓库内的 `tools/nsh-rsa-compat` 仅映射特性并重新导出固定版本的 RustCrypto RSA，首次构建需能获取 GitHub 源码及其子模块。不要直接编辑 `.nsh`。升级 NSH 后若 QuickJS 已适配稳定版，移除该补丁与适配目录、刷新根锁文件并重新验证两套构建及 SSH 回环。

## 首次使用

首次启动出现独立的“使用引导”窗口。用左右方向键或“上一步 / 下一步”浏览本地终端、保险库与快捷打开。每一步的主按钮可直接开始操作；Esc、关闭、跳过或完成都会返回工作台。不会自动创建账户或运行命令。按 Ctrl+Shift+P（macOS 用 Cmd+Shift+P）搜索“欢迎”可重看。

空白工作台提供本地终端和本地保险库入口。也可在快捷打开搜索“管理主机”或“添加主机”，未解锁时先选择库并解锁或创建。保存主机时需要重新输入库口令，新密文需重新设置系统解锁。可按名称、地址、完整端点或标签检索；输入 `@West` 匹配主机组路径（含子组）；输入 `#prod` 精确匹配整个标签（忽略大小写）。名称旁的星标随主机一起加密保存。列表支持只看收藏和切换名称升降序。点击主机行的“连接”核对 SSH 目标。

## 首页与空间导航

点击左上角 Zeterm 图标、按 Ctrl+Shift+H（macOS：Cmd+Shift+H），或在快捷打开搜索“首页”。通过左侧悬浮导航切换空间，设置键独立放在底部。

- **首页**：快速连接可输入 `user@host`、`user@host:port` 或 `ssh://user@[IPv6]:port`，默认端口 22。按 Enter 核对目标，选择 SSH Agent 或单独填写密码。无需打开保险库；临时主机不会加入资产或最近列表，“信任并保存”只记录主机公钥。也可新建本地终端、添加或选择 SSH 主机、切换窗格或重开最近关闭的本地标签。解锁后显示收藏和最近成功连接的主机；锁库时清空本次最近记录。
- **资产**：选择主机、添加主机、主机组、身份或本地保险库。锁定时先解锁，再进入所选分区。点主机行展开详情，查看组路径、端口和身份来源；再次点击收起。在地址旁复制完整端点；在主机名旁编辑或创建副本。系统尚未确认写入时显示“已请求复制”，确认后才显示勾。副本保留组、身份引用、端口设置与标签，不复制私密备注或收藏标记，保存前不写库。取消编辑或返回连接列表时保留本次筛选。
- **设置**：按外观、终端、布局分类浏览，或输入中英文关键词筛选。
- **文件**：可独立浏览本机。选择已连接的 SSH 会话打开对应双栏 SFTP；没有连接时可从这里选择主机。用“切换会话”重选目标。远端栏和传输复核显示 SSH 会话编号，同名主机也能区分。
- **批量修改**：在资产 → 主机中先筛选，再点“多选”。勾选各行或全选当前结果；更改搜索内容或清除分支范围会清空选择。直接点“收藏”“标签”或“移动”。收藏和标签可以在复核页选择添加或移除。标签每次一个，区分大小写。移动预览逐项列出组路径、端口和身份来源，保留的配置标为“不变”；“不分组”会解除组归属。返回多选可调整范围。仅发生变化的主机列入复核，输入保险库口令并应用后写入一次新密文。
- **主机组**：用箭头展开或折叠，主机数包含所有子组，子组数只统计直接下级。点组名浏览整个分支，可继续搜索、筛选收藏或用“全部主机”移除范围。树中行尾的加号创建子组，铅笔编辑当前组；进入分支后，路径旁的加号在该组新建主机。同级重名组用短编号区分。
- **工作台**：点击首页“继续工作”旁的窗格名、其他管理页右上角的返回键，或按 Esc 返回，导航轨收起。仅查看管理空间不会启动待机窗格或重放终端内容。

多台主机可以同时传输。某台主机断线时，文件中心会保留中断提示。若保险库仍处于同一次解锁且主机仍在，点击“已断开 · 核对并重连”，再次核对连接目标并连接。新会话使用独立编号，其他会话继续运行。中断的文件可能不完整；检查后可另存为新名称重新传输，重连不会自动续写。

## 字体与终端主题

按 Ctrl+,（macOS：Cmd+,）打开设置。顶部切换浅色、深色或跟随系统。终端可独立选择跟随界面、Dracula、Nord、Solarized Light、Tokyo Night。字体下拉列出系统等宽和本机可用的常见等宽字体。预览中的命令、相似字形、中文与色点只是排版样张，不读取会话内容。

点击“应用”更新所有终端。关闭设置会放弃尚未应用的字体和配色。点击“默认”再应用恢复系统等宽字体和跟随界面；字号单独实时调整，用 Ctrl+0 还原。程序指定的真彩色不会被主题覆盖。

## 本地会话

桌面主窗口最小内容宽度为 800 逻辑点，达到下限后拖动边缘不再缩窄。

本地工作区快捷键（macOS 将 Ctrl 换成 Cmd）：

- 默认使用 Zeterm 窗口栏。拖动空白区移动窗口，最小化、最大化和关闭由系统处理。在设置中切换系统窗口栏，重启生效。
- Ctrl+, 打开设置，调整外观、终端字号和固定资产栏。固定偏好在重启后保留；侧栏会在终端剩余不足 80 列时自动收起，空间恢复后重新显示。
- Ctrl+Shift+B 打开资产抽屉；侧栏常驻时取消固定。在集合中按上下键切换全部、收藏、最近使用，Tab 到本机条目后按 Enter 打开或返回终端。
- Ctrl+Shift+I 查看会话活动、终端行列和字号。Esc 关闭面板并返回原会话。
- Ctrl+Shift+L 在当前标签打开本地终端，已运行时不会重复启动。
- Ctrl+Shift+T 或快捷打开搜索 `new tab`（“新建标签”）新建独立本地会话。首次使用时在空白工作区直接打开，第二个会话起显示标签栏。
- 在已打开的终端按 Ctrl+Shift+D 向右分屏，Ctrl+Shift+E 向下分屏。再次分屏只拆分当前窗格。也可在快捷打开中搜索“分屏”。
- 右键标签或用快捷打开搜索“重命名标签”“固定标签”。名称最多 48 个字符，留空恢复默认。固定项在左侧，固定与普通项分别排序。单个本地会话也能通过快捷打开命名或固定。SSH 名称和固定状态仅本次会话有效。
- Ctrl+Shift+W 或右键“关闭标签”。未固定标签还可悬停点击关闭键或按中键。运行中需确认，关闭后优先选中原分隔线另一侧。右键或快捷打开搜索“重新打开已关闭标签”，可依次找回本次窗口内最近 16 个本地标签的名称、位置与固定状态，重新启动前等待确认，不恢复进程、输出或 SSH 连接。
- Ctrl+Shift+Enter 切换专注模式，暂时收起固定侧栏与标签栏，放大当前窗格。退出恢复原分屏和比例。也可右键标签或点窗口栏的四角图标。
- 在快捷打开中搜索“查找”，或右键标签、终端选区打开查找。默认按行精确匹配，`Aa` 切换大小写，`.*` 切换正则。忽略空匹配，最多定位前 1000 项。Enter 下一处，Esc 返回终端，再输入时回到实时输出。持续输出暂停后刷新。
- 拖动分隔手柄接近三分之一、二分之一、三分之二时吸附。将同组标签拖到另一窗格上、下、左、右边缘，可以把原会话移到该侧；松手前确认半区预览。
- 横拖标签改变顺序；拖到同组另一窗格中央，出现“交换窗格”后松手交换位置，Esc 取消。也可在快捷打开中搜索“移动标签”或“交换”。
- 点击窗格或选择对应标签切换输入目标，圆角选中底面和终端光标标出当前窗格。标签栏放不下时，右侧出现前后切换按钮，支持首尾循环。拖动分隔线调整比例；在快捷打开中搜索“均分窗格”恢复等分，或“解除分屏”将整组还原为独立标签。解除不会结束进程。
- Ctrl+Shift+J / K 切到下一个或上一个标签，也可按 Ctrl+Tab 向前循环。切换时后台程序继续运行，粘贴请求不会跟着切到新会话。

多标签时自动保存标签顺序、分屏方向、比例和选中项。重启后按 Enter 打开选中的窗格，或点击各窗格的“打开终端”。仅启动新进程，不回放命令或输出。本地标签的自定义名称和固定顺序也随布局保存。仅剩一个未命名、未固定的本地标签或没有本地标签时清除布局。布局快照最多 64 个窗格、16 层分割、16 KiB；超限时提示未保存。

收藏与最近使用仅记录两个本机标记，最近使用在 PTY 就绪后写入。重启后可从最近使用打开新进程，不恢复原进程或输出。

选择“打开本地终端”启动系统 Shell。按 Ctrl+Shift+P（macOS 为 Cmd+Shift+P）或点“快捷打开”，可搜索打开或返回终端、切换浅色、深色或跟随系统。方向键移动，Enter 执行，Esc 先清空搜索再关闭。按 Ctrl+=、Ctrl+-、Ctrl+0（macOS 使用 Cmd）放大、缩小、还原终端字号，也可在快捷打开中搜索“字号”。可调范围 10–32 点，默认 14 点。字号和窗口大小改变后会同步更新 PTY 尺寸。外观选择器支持方向键，偏好保存在 NSH Storage。用 Shell 自身的 `exit` 退出，或点击“关闭终端”并确认；Esc 取消确认并回到原会话。退出后保留输出，重新打开时清空网格。多个标签时可移除已退出标签。当前仅支持本地多会话，尚未迁移旧库。

快捷打开搜索 `guide` 或“图标与概念”，Enter 查看 16 个中英术语，Tab 移动、空格展开释义，切换标准/紧凑或 A–Z/Z–A 排序，Esc 返回。图例只读，不访问任何库，列出的概念不代表相应远程功能已接入。

Linux 终端中拖动选取多行，Ctrl+Shift+C 复制，点窗口栏的剪贴板图标或按 Ctrl+Shift+V、Shift+Insert 粘贴。含换行（含结尾换行）、制表符或方向控制符时先确认，Esc 取消。其他控制字符和超过 1 MiB 的内容整次拒绝。确认时会话已结束则丢弃本次粘贴。

## 回放与诊断

```sh
cargo run --locked --example vt_compare
cargo run --locked --release --example vt_replay
cargo test --locked --lib repeated_sessions -- --nocapture  # Linux
```

对照样本、性能指标边界与截图见[终端选型](../docs/nsh/evidence/A02/selection.md)。执行进度以[实施台账](../.agents/tasks/nsh-rebuild/plan.md)为准。

Linux GTK 实际 PTY 检查（仓库根目录，需 gtk4-broadwayd、Python Playwright 和 Chromium）：

```sh
cargo build --release --locked
python3 zeterm-nsh/tools/broadway_probe.py target/compose.png --compose
python3 zeterm-nsh/tools/broadway_probe.py target/widths.json --widths
python3 zeterm-nsh/tools/broadway_probe.py target/palette.json --palette
python3 zeterm-nsh/tools/broadway_probe.py target/zoom.json --zoom
python3 zeterm-nsh/tools/broadway_probe.py target/paste.png --paste
python3 zeterm-nsh/tools/broadway_probe.py target/psmall.png --large-paste
python3 zeterm-nsh/tools/broadway_probe.py target/quick.png --quick-open
python3 zeterm-nsh/tools/broadway_probe.py target/guide.png --guide
python3 zeterm-nsh/tools/broadway_probe.py target/idle.json --idle
python3 zeterm-nsh/tools/broadway_probe.py target/idle-10.json --idle --idle-sessions 10
python3 zeterm-nsh/tools/broadway_probe.py target/tabs.json --tabs
python3 zeterm-nsh/tools/broadway_probe.py target/restore.json --restore
python3 zeterm-nsh/tools/broadway_probe.py target/lifecycle.png --lifecycle
python3 zeterm-nsh/tools/broadway_probe.py target/right.json --split right
python3 zeterm-nsh/tools/broadway_probe.py target/down.json --split down
python3 zeterm-nsh/tools/broadway_probe.py target/switch.json --switch --seconds 60
python3 zeterm-nsh/tools/broadway_probe.py target/profile.json --switch --seconds 60 --fps
python3 zeterm-nsh/tools/broadway_probe.py target/batches.json --switch --seconds 60 --display-trace
python3 zeterm-nsh/tools/broadway_probe.py target/datauri.json --switch --seconds 60 --display-trace --data-uri
python3 zeterm-nsh/tools/broadway_probe.py target/frames.json --fps
python3 -B zeterm-nsh/tools/verify_broadway.py target/idle.json target/frames.json target/switch.json target/profile.json
```

切换测试固定两个 144×40 的 PTY，在一个持续输出时用 Ctrl+Tab 切换 100 次。正式计时关闭监视器；另加 `--fps` 记录 NSH 帧统计与 Broadway 大消息到达时间，只保存长度和时间。每次使用独立输出名，避免将旧帧日志与新样本配对。

多标签下按 `Mod+Shift+I` 查看本机会话活动，选择行可切换窗格。恢复后显示“尚未启动”的窗格只会获得焦点，按 Enter 才创建新进程。

`--data-uri` 仅用于切换探针，采用 GTK Broadway 自带的 `?datauri` 纹理传输策略。与默认 Blob 分开统计，不能替代桌面验收。

可另用 `python3 -B zeterm-nsh/tools/xvfb_switch.py target/x11.json` 直接采样 GTK / X11 虚拟显示像素，再用同一复算脚本核验。需要 Xvfb、xauth、xdotool、小端 XRGB 显示及 Linux /proc。加 `--libxdo libxdo.so.4`（按系统实际 SONAME）可在私有 Xvfb 上复用键盘连接，窗口设置仍需 xdotool。两种驱动及两个显示环境的结果分别统计。两种探针以 Linux memfd 接收诊断输出，避免 GTK 定时器同步写入磁盘日志。GTK 0.9.0 下 `--trace` 与 `--fps` 均可能显示帧监视面板。X11 加 `--trace` 记录 NSH 帧统计和切换停顿的线程等待点；在 x86-64 可区分部分写调用的描述符类别，不保存调用参数或文件名。详见[切换剖析](../docs/nsh/evidence/B09/switch.md)。

字宽与色板检查发现不匹配时返回非零。`--palette` 在同一会话核对明暗外观的 256 个索引色和默认前景、背景。持续输出探针核对解析总量（含起始标记、按键回显和光标查询）、末屏标记与光标。仅在探针环境中输出会话总字节数。`--idle` 使用隔离的 `/bin/sh`，核对 144×40 网格，稳定 60 秒后采样 5 分钟。`verify_broadway.py` 可复核空闲样本，也接受一个或多个带解析计数的 JSON，读取同名 `.fps.txt`，复算延迟分位、首帧与后续最长间隔，并逐轮核对序号与总量。见[复测及测量边界](../docs/nsh/evidence/A02/graphemes.md)和[快捷打开](../docs/nsh/evidence/A03/quick-open.md)。

## 本地保险库

在欢迎页或资产栏打开“本地保险库”，也可按 `Ctrl+Shift+O`（macOS 为 `Cmd+Shift+O`）。留空文件路径时使用当前用户本地数据目录下的 `dev.zeterm.desktop/vault.age`。自定义位置须输入完整文件路径，父目录需已存在。

1. **创建**：口令至少 12 个字符，重复输入以校验。可同时保存第一项 SSH 密码。保险库文件使用 age v1 加密；新建和恢复都不覆盖已有文件。
2. **解锁**：默认仅使用本次输入。主动选择“解锁并将口令保存到系统钥匙串”才请求保存，后续可用“使用系统钥匙串解锁”。系统无法确认保存时会显示“仅本次使用，系统未确认保存口令”。这条提示针对口令，保险库文件仍为密文。
3. **锁定**：点击“立即锁定”，或等待保险库闲置 60 秒。普通终端输出和标签切换不会续期。关闭浮层不等于手动锁定。
4. **备份与恢复**：解锁后指定新文件保存加密备份。恢复时填写备份路径、新库路径和原口令，完整验证后才写入。旧的有效备份仍可恢复；请自行核对备份日期。备份与原件共用口令，不能用于找回遗失口令。

旧数据库和历史密钥链数据不会自动导入。Linux 需可用的 Secret Service 才能保存设备口令。

### 分组与身份

- 解锁后点“身份”，或在快捷打开中搜索“管理身份”。填写名称、SSH 用户名，选择 SSH Agent、已有库内密码或新建 SSH 密码。只显示凭据引用。删除身份前须先解除主机、组等直接引用；移除身份会保留库内密码。私钥身份目前只能改名称及用户名。
- 打开“主机组”或搜索“管理主机组”，设置父组、默认端口与身份。移动组时先核对受影响主机及新旧配置，输入库口令保存。不能移入自身或子组，删除前须移出子组和主机。
- 主机和组的端口与身份分别继承。主机的显式设置优先，其次是最近的组及其祖先，再到全局；端口缺省为 22。打开主机编辑器查看生效值与来源。保存配置不会自动连接。

### 使用 SSH Agent

在身份编辑器中选 SSH Agent，指定 SSH 用户名。Linux 上应用使用启动环境的 `SSH_AUTH_SOCK`，私钥由 Agent 保管。若 Agent 为空，请在外部终端用 `ssh-add` 加载所需密钥，再点“重试”。RSA 登录使用 SHA-2 签名，Agent 身份不会自动改用库中的密码。

### 打开 SSH 终端

1. 在“身份”中创建密码身份，或选择 SSH Agent。为主机或其父组指定身份，保存后返回“管理主机”。
2. 点击主机右侧的“连接”。核对主机名称、用户名、地址、实际端口、身份和认证方式，点击“通过 SSH 连接”。点击行左侧仍可编辑。当前桌面不能直接使用私钥文件或证书。
3. 首次连接时，向服务器管理员核实算法和 SHA-256 指纹。“拒绝”返回列表，“仅本次信任”不写文件，“信任并保存”将地址和公钥以 OpenSSH 文本格式写入用户本地数据目录下的 `dev.zeterm.desktop/known_hosts`。该文件独立于加密保险库，供本机 Zeterm 共用，不写入系统的 `~/.ssh/known_hosts`。换钥时阻断连接，先核对旧、新指纹；不会自动覆盖。
4. 点击取消或按 Esc 可中止未完成的连接。已保存信任不会因后续认证失败而撤回。认证及 PTY、Shell 请求成功后打开 SSH 标签，已有终端保留。锁定保险库不结束已建立的 SSH 会话。
5. 按“断开 SSH”并确认，或在远端正常退出；末屏保留，可移除标签。重启不会自动恢复 SSH 连接。

### 浏览本机和远端文件

1. 连接 SSH 后点击工具栏的 **SFTP**，或按 Ctrl+Shift+F（macOS 为 Cmd+Shift+F）。右栏通过当前连接请求 SFTP 子系统，服务端需要允许此请求。左栏从本机主目录开始，右栏从服务器返回的登录目录开始。
2. 点击文件夹进入目录，点路径条上的父目录名可直接返回。点当前目录名或铅笔可查看和编辑完整路径，点 × 放弃编辑。输入绝对路径并按 Enter 打开，清空后按 Enter 返回主目录。两侧独立后退、前进、返回上级、刷新。底部开关同时显示或隐藏两侧的点文件。选中文件后点“属性”查看完整路径、字节数、权限、修改时间（UTC）和所有者信息；仅显示实际取得的字段。“返回列表”保留选择。类型未知的条目会在点击时补查；符号链接只查看链接本身。每栏的放大镜只筛选当前目录内已读取的名称，忽略大小写。剩一条结果时按 Enter 可以进入目录或选中文件，再点放大镜退出筛选。
3. 在目标栏右下角点击带加号的纸页（新建空文件）或文件夹，输入单个名称，按 Enter 或点击“创建”。同名时可直接改正；即使别人先创建了同名文件，也不会覆盖。创建结果不确定时先刷新核对；“重试”和“刷新”只读取目录。
4. 按 Esc 返回终端。本次浏览历史随面板关闭而清除。关闭面板不能撤回已经送达的创建请求。

### 上传、下载和核验

1. 先在另一栏打开目标文件夹。选中本机普通文件，点“属性 → 上传…”；从远端取回文件则在右栏点“属性 → 下载…”。核对账号、端点和两侧完整路径后确认。更改目标目录后需重新复核。
2. 如需更换目标文件名，点复核页左下角的铅笔，输入单个文件名，按 Enter 或点“复核”。检查更新后的完整路径，再点“上传”或“下载”。取消改名会恢复上一次复核的名称。源文件名不变。
3. 传输不会替换同名文件。遇到同名提示时，关闭提示，再次打开上传或下载复核并另存为其他名称。写入后会回读目标并核对 SHA-256，上传因此需要远端读取权限和额外下载流量。“无法校验”表示已经写入但未确认内容；“内容不一致”表示核对失败。请检查目标文件，避免把未核验的副本当作备份。
4. 任务行可以暂停、继续或取消。Esc 关闭文件面板后，终端仍可用。按 Ctrl+Shift+I（macOS 为 Cmd+Shift+I）从会话活动控制任务；点“SFTP 文件”返回这次传输的目录。
5. 每个 SSH 窗格可保留 8 项（包括结果）。传输中继续选择普通文件，复核后点“加入队列”。文件按确认顺序逐个处理。点“队列”可取消指定等待项、查看结果或返回对应目录。队列满时关闭一条结果即可腾出位置。暂停只在当前连接有效；取消或断线可能留下部分文件，重新发送前请先核对目标。

### 多选与批量传输

点击本机或远端栏放大镜左边的勾选图标。点击行，或按 Tab 聚焦文件行后用空格切换选择；“全选”只选当前可见的普通文件，“清空”保留多选模式。数字为已选数 / 队列剩余名额。超出容量时减少选择或先到会话活动关闭旧结果。

点“复核…”检查连接和每一对完整路径，返回可继续调整。编辑另一侧路径会撤回复核。确认后按列表顺序执行，遇到重名保留已有文件，后续任务继续。状态岛优先显示待检查数量；点开可逐项取消、查看结果或返回目录。

### 键盘调整分屏

Ctrl+Shift+P（macOS Cmd+Shift+P）搜索“调整分屏”或 “resize”，选择加宽、收窄、增高或降低窗格高度。每次移动最近的同轴分隔线 5 个百分点，比例范围 20%–80%。普通方向键仍发送给终端。

开发新界面参阅[原生组件使用指南](../docs/nsh/CONTROLS.md)。

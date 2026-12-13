# Zeterm NSH · 实施台账

唯一进度源。契约见 [能力图](../../../docs/nsh/capability-map.md) 与 [质量门禁](../../../docs/nsh/QUALITY.md)。阶段为建议顺序，实际依赖以各项为准。每项交付同 ID 的行为契约，检查须覆盖其全部条件。可按平台拆子项；父项全过才勾选。


## 0 · 验证与基线

- [ ] **A01 锁定工具链与旧版基线** · 前置 - · [契约](../../../docs/nsh/FEATURES.md#a01)。验证：干净环境跑 nsh check、nsh test、原生启动；记录旧版无法复现项。
  - [x] Linux 既有环境：旧版工作区检查、NSH 检查和 5 项测试、GTK 窗口启动。[基线](../../../docs/nsh/evidence/A01/linux.md)
  - [x] 记录旧版提交、可恢复制品及已有工作树改动；核对[历史清单](../../../docs/nsh/evidence/A01/assets.tsv)全部 124 项路径、内容哈希及关联任务。
  - [x] 建立 [41 项 Termius 公开能力对标矩阵](../../../docs/nsh/evidence/A01/comparison.md)，区分五端实测与待验证项。
  - [x] Linux 三态主题基线：无构建缓存的独立源码副本检查、7/7 测试、构建和真实 Shell 启动。[记录和截图](../../../docs/nsh/evidence/A01/linux.md)
  - [x] 核对核心与存储测试（158 通过、1 忽略）。按用户要求取消旧版图形测量及新旧对比。[记录](../../../docs/nsh/evidence/A01/linux.md)
  - [x] Linux 统一工作区默认构建及启动，NSH 检查与 13/13 测试通过。[证据](../../../docs/nsh/evidence/A01/linux.md)
  - [x] Linux [NSH 构建互斥、取消与缓存清理](../../../docs/nsh/evidence/A01/linux.md#构建锁与缓存)。
  - [x] Linux [独立 CLI 工作区检查、55/55 与 GTK 设置窗口启动](../../../docs/nsh/evidence/A01/rsa.md#linux-cli-宿主恢复)。
  - [ ] 复核其他桌面平台工具链。
- [ ] **A02 终端技术选型** · 前置 A01 · [契约](../../../docs/nsh/FEATURES.md#a02)。验证：三桌面运行中文输入、全屏程序、调整大小与持续输出，附帧耗时、内存和选型记录。
  - [x] Linux：PTY 尺寸、分块字节流、Vim 备用屏、超过队列容量的输出完整性。[结果](../../../docs/nsh/evidence/A02/selection.md)
  - [x] Linux：逐字节比较两个 VT 实现，接入保留组合字符的网格，验证真实明暗窗口、100 次进程回收与文件描述符。[结果](../../../docs/nsh/evidence/A02/selection.md)
  - [x] Linux：双解析器三轮 Release 回放，tmux 内 Vim 就绪后输入和恢复主屏。[实测](../../../docs/nsh/evidence/A02/selection.md)
  - [x] Linux GTK Broadway：NSH Release 单会话 144×40 三轮空闲采样。[原始数据](../../../docs/nsh/evidence/A02/idle.csv)
  - [x] Linux GTK 原生预编辑提交、编辑、取消和普通按键回归；明暗主题 OSC 10/11 查询。[实测](../../../docs/nsh/evidence/A02/linux-input.md)
  - [x] Linux 实际 PTY 验证切屏前回显和备用屏内容归属；记录 tmux 启动窗口。[证据](../../../docs/nsh/evidence/A02/linux-input.md)
  - [x] Linux：5 组组合 Emoji 修复，12/12 光标与明暗绘制检查；三轮合帧复测未再出现秒级停顿。[实测与限制](../../../docs/nsh/evidence/A02/graphemes.md)
  - [x] Linux：跨 SGR 字素、插入与无换行边界、异常长组合符上限；新会话隔离未完成 OSC、UTF-8、CSI、备用屏和待发回复。[测试](../../../zeterm-nsh/tests/grid.rs) · [重开验证](../../../docs/nsh/evidence/A03/quick-open.md)
  - [x] Linux：三轮每轮 1,000 次按键、60 MiB，实测解析 62,945,155 字节/轮与预期吻合。[原始值与复算](../../../docs/nsh/evidence/A02/graphemes.md)
  - [ ] 输入代理量 p95 64.5 ms、p99 65.3 ms，仍有 700 ms 更新间隔。定位调度与呈现，补物理 60 Hz、候选窗和其他宿主。[失败样本及三轮测量](../../../docs/nsh/evidence/A02/linux-input.md)
- [ ] **A03 设计系统** · 前置 A01 · [契约](../../../docs/nsh/FEATURES.md#a03)。验证：切换系统外观、键盘巡游、减少动态效果，按 DESIGN 双主题验收。
  - [x] Linux GTK [选中不加高亮边框，保留键盘导航焦点环](../../../docs/nsh/evidence/A03/interactions/README.md#选中与键盘焦点)，四窗格明暗与恢复实测。
  - [x] Linux GTK [共享按钮、双主题主机字段纠错和首错聚焦](../../../docs/nsh/evidence/A03/interactions/README.md#按钮与表单)。
  - [x] Linux [中性黑明暗界面、系统 UI 字体和终端样张](../../../docs/nsh/evidence/A03/air-black/README.md)：实测五种终端配色、可用等宽字体、试选放弃、应用和还原。其他平台与辅助功能待验。
  - [x] Linux：三态外观、系统模式状态提示、键盘切换、重启后恢复。[结果](../../../docs/nsh/evidence/A03/appearance.md)
  - [x] Linux：复用 NSH Button、AlertDialog，验证关闭、Esc 取消及继续输入。[明暗截图](../../../docs/nsh/evidence/A03/appearance.md)
  - [x] Linux：共享图标和反馈色、NSH Dialog + Command、按键与窄窗交互，校验明暗悬停和按压对比。[截图](../../../docs/nsh/evidence/A03/quick-open.md)
  - [x] Linux：200% 字体下修复窄窗操作行重叠，验证 320×568 点键盘滚动。[实测](../../../docs/nsh/evidence/A03/quick-open.md)
  - [x] Linux：终端语义色板、516 项协议查询与反显在同一会话内核验明暗切换。[实测](../../../docs/nsh/evidence/A03/palette.md)
  - [x] Linux：16 项原生双语图例、文件夹展开、名称排序与密度切换，200% 字体键盘展开、按压对比修正。[截图与验证](../../../docs/nsh/evidence/A03/guide.md)
  - [x] Linux：原生 Button / Radio / Tab 共用尺寸、按压、悬停与键盘焦点，六处功能模块接入；拆分会话标签视图。[核验](../../../docs/nsh/evidence/A03/controls.md)
  - [x] Linux：拆分动作、字段、动效和双行列表，主题数值解析与对比测试通过；[万条主机虚拟行和筛选复验](../../../docs/nsh/evidence/B03/desktop.md#共享行复测)。
  - [ ] 完善控件库和组件样板；验证动效时间、读屏、缩放、系统换色及其他平台。

## 1 · 离线可用的桌面工作台

- [ ] **B01 应用骨架** · 前置 A03 · [契约](../../../docs/nsh/FEATURES.md#b01)。验证：断网冷启，用键盘找回最近项，重启检查模式和焦点。
  - [x] Linux：快捷打开搜索启动、返回本地终端、切换三态外观，验证真实 PTY 输入隔离及退出重开。[证据](../../../docs/nsh/evidence/A03/quick-open.md)
  - [x] Linux：终端提示符随真实 PTY 就绪与退出改变，图例返回同一会话。[实测](../../../docs/nsh/evidence/A03/guide.md)
  - [ ] 快捷打开：Release 首次启动探针 8 秒无首标记，原间隔连续复测 3/3 通过；已补失败时截图与最后标记，待定位。[记录](../../../docs/nsh/evidence/A03/guide.md)
  - [x] Linux：桌面窗口拖至下限 800 点并重新放大至 1024，检查 100%/200% 字体。[实测](../../../docs/nsh/evidence/B01/minimum.md)
  - [ ] Windows / macOS：验证原生最小宽度、高 DPI 和窗口贴靠。
  - [x] Linux：本机资产抽屉与 Pulse，800 点双主题、四次 Esc 返回、网格不变、重启后键盘从最近打开。[实测](../../../docs/nsh/evidence/B01/workspace.md)
  - [x] Linux：外观、字号、固定本机资产栏设置，重启保留偏好；按实际字宽保留 80 列，缩小回退、放大恢复。[实测](../../../docs/nsh/evidence/B01/settings.md)
  - [x] Linux 本地多会话标签：双 PTY 输入、粘贴模式、后台查询、尺寸、独立退出与移除；十标签切换及回收。[实测](../../../docs/nsh/evidence/B01/tabs.md)
  - [x] Linux：Pulse 多会话双行控件、键盘定位待启动窗格及四个独立 PTY 逐项退出。[明暗截图与网格](../../../docs/nsh/evidence/B01/pulse.md)
  - [x] Linux GTK：[独立首次引导窗口、工作台空状态](../../../docs/nsh/evidence/B01/tour.md)，验证重看、重启、方向键、Esc 和实际 PTY 输入，800 点大字复验。
  - [ ] 接入分组主机树、远端最近及跨任务活动聚合；验证延迟剪贴板读取期间切出再切回。
- [ ] **B02 本地保险库** · 前置 A03 · [契约](../../../docs/nsh/FEATURES.md#b02)。验证：模拟锁库、损坏备份、错误口令和系统拒绝；检查文件及日志无测试秘密。
  - [x] Linux 存储层：age 加密快照、错误口令与截断、自动锁、密钥链不可用时不生成已保存引用。[验证](../../../docs/nsh/evidence/B02/vault.md)
  - [x] Linux GTK：创建、手动锁、错误口令、密钥链不可用仅本次、加密备份、截断拒绝、恢复、60 秒自动锁与重新解锁。[截图和扫描](../../../docs/nsh/evidence/B02/desktop.md)
  - [x] Linux GTK：[修复大字键盘切页的滚动偏移](../../../docs/nsh/evidence/B02/desktop.md#大字修复复测)，复验系统未确认保存、恢复与超时。
  - [ ] 复验锁屏、睡眠、系统授权、跨平台及历史明文迁移。
- [ ] **B03 主机与身份** · 前置 B02 · [契约](../../../docs/nsh/FEATURES.md#b03)。验证：一万条搜索；移动组、循环引用、同名与删除使用中身份，核对生效值。
  - [x] Linux：组移动、来源、拒绝环和删除引用中身份；SQLite 一万条、三轮各 100 次查询，最差 p95 45.597 ms，仅含查询与解码。[测试及样本](../../../docs/nsh/evidence/B03/search.md)
  - [x] [v2 资产目录与凭据引用同封存](../../../docs/nsh/evidence/B03/search.md)，验证 v1 读取、引用与删除保护。
  - [x] Linux GTK：[加密主机新增、标签检索、改名、锁定重开和确认删除](../../../docs/nsh/evidence/B03/desktop.md)。
  - [x] Linux GTK：[主机空态、快捷打开后解锁直达、改名失败后删除对象核对](../../../docs/nsh/evidence/B03/desktop.md#首次添加与快捷打开)。
  - [x] Linux GTK：[组移动预览、循环阻断、身份分配与独立密码关联](../../../docs/nsh/evidence/B03/directory.md)，锁库重开并验证主机逐字段覆盖、引用及私人备注保留。
  - [x] Linux GTK：[收藏随主机加密、名称升降序、精确标签与万条目录组合筛选](../../../docs/nsh/evidence/B03/filters/README.md)。
  - [ ] B03 其他资产视图与排序、跨页选中及焦点恢复、私人备注及评论作用域；团队权限与 D03 联验。
- [ ] **B04 迁移与导入导出** · 前置 B03 · [契约](../../../docs/nsh/FEATURES.md#b04)。验证：按架构迁移演练；重复导入不翻倍，未知字段和不可导出秘密明确列出。
  - [x] Linux：[只读 WAL 加密快照与合成还原](../../../docs/nsh/evidence/B04/backup.md)，移除旧明文写入后端，拒绝主机内联密码回写。
- [ ] **B05 本地终端** · 前置 A02 B01 · [契约](../../../docs/nsh/FEATURES.md#b05)。验证：各端执行交互程序、快速开关 100 次，检查进程与句柄。
  - [x] Linux：PTY 停止读取且输入满队时，显式关闭与释放末个句柄均回收子进程；1 MiB + 1 字节双向回放一致。[反压复现与验证](../../../docs/nsh/evidence/B05/backpressure.md)
  - [x] Linux Broadway：新增输入线程后三轮各 5 分钟，含 Shell 最差 67.629 MiB，CPU 计数无增长。[样本与复算](../../../docs/nsh/evidence/B05/backpressure.md)
  - [x] Linux：[额外从端仍打开时显式关闭会话](../../../docs/nsh/evidence/B05/backpressure.md#额外从端句柄与显式关闭)，回归 7/7，连续开关 100 次后描述符不增。
  - [ ] 复核物理桌面资源、实际退出应用、后代进程及其他平台。
  - [x] Linux：窗格槽位、会话集合、标签视图分离；验证关闭取消、确认中自然退出、重开输入、四窗恢复及 200% 字体关闭。[证据](../../../docs/nsh/evidence/A03/controls.md)
  - [ ] 反压关闭测试曾在 NSH 整套运行时超时，单测 30 次及整套重跑通过。已补阶段诊断，待定位。[记录](../../../docs/nsh/evidence/B01/workspace.md)
- [ ] **B06 终端正确性** · 前置 B05 · [契约](../../../docs/nsh/FEATURES.md#b06)。验证：固定字节流分块回放比对网格；Vim、tmux、中英混排、Emoji、跨行复制和缩放实测。
  - [x] Linux：终端字号快捷键、上下限、还原及真实 PTY 尺寸收敛。[证据](../../../docs/nsh/evidence/B06/zoom.md)
  - [x] Linux：跨行复制、粘贴确认与取消、括号模式及退出重开隔离；200% 字体下的粘贴与关闭确认。[实测](../../../docs/nsh/evidence/B06/paste.md)
  - [ ] GTK 确认框按住时焦点移动但底色仍为悬停色；核对真实桌面按压、减少动态效果和读屏。
- [ ] **B07 SSH 首次连接** · 前置 B03 B05 · [契约](../../../docs/nsh/FEATURES.md#b07)。验证：受控测试服务覆盖首连、信任、替换主机密钥、认证取消、超时与正常退出。
  - [x] Linux Handler：首连缺失确认拒绝、仅本次、保存、哈希名称、换钥与撤销、超时和确认期间并发变更。[测试边界](../../../docs/nsh/evidence/B07/trust.md)
  - [x] Linux：[回环 SSH 服务验证真实握手、换钥、认证取消、PTY/Shell 拒绝、超时、尺寸与连续输出](../../../docs/nsh/evidence/B07/trust.md#回环-ssh-传输)，5/5 通过。
  - [x] Linux [桌面 SSH 交接](../../../docs/nsh/evidence/B07/trust.md#桌面-ssh-交接)：保险库密码、首连核验、认证取消、终端输入与退出、换钥阻断，russh 0.66.1 Release 通过。
  - [x] Linux [NSH 0.9 与 russh 0.66.1 依赖收敛](../../../docs/nsh/evidence/A01/rsa.md)：根锁文件、nsh check、Release SSH 回环验证通过；含 RSA 3072 首连与固定密钥重连的 9 项传输测试全部通过。
  - [x] Linux [显式同步确认认证期间取消后未打开 Shell](../../../docs/nsh/evidence/B07/trust.md#认证取消同步复测)。
  - [x] Linux [服务端接受认证或 Shell 后、客户端提交前取消](../../../docs/nsh/evidence/B07/trust.md#服务端接受与取消的交界)，回环 10/10。
  - [ ] 复核桌面已收到 Connected 时撤销与交接的顺序。
  - [x] Linux [OpenSSH Agent 实机登录](../../../docs/nsh/evidence/B07/agent/README.md)：无密钥拒绝、加载后重试、RSA SHA-2 与 Ed25519 实际签名、输入和退出。
  - [ ] 其他平台 Agent、证书、交互认证、快速连接与跨平台宿主验收。
- [ ] **B08 连接恢复** · 前置 B07 · [契约](../../../docs/nsh/FEATURES.md#b08)。验证：断网、切网、唤醒、快速关闭后晚到事件，验证无重复会话或重复命令。
- [ ] **B09 工作区** · 前置 B06 B08 · [契约](../../../docs/nsh/FEATURES.md#b09)。验证：四分屏跨窗口移动并重启；逐窗验证输入、尺寸、焦点与断连隔离。
  - [x] Linux [品牌栏、分屏拖柄、标签重排与同组交换](../../../docs/nsh/evidence/B09/chrome/README.md)：明暗拖动、取消、粘贴字节、四窗键盘调整和重启。
  - [x] Linux GTK [嵌套分屏键盘调整、输入隔离与重启恢复](../../../docs/nsh/evidence/A03/interactions/README.md#键盘分屏)。

  - [x] Linux 本地横纵分屏、嵌套四窗、拖动、均分、解除与焦点管理。双 PTY 逐字节验证粘贴、查询、独立退出与尺寸恢复。[证据](../../../docs/nsh/evidence/B09/split.md)
  - [x] Linux 本地多标签与四窗布局恢复：强杀后手动重连，顺序、选中位置、比例、输入与尺寸隔离实测。[证据](../../../docs/nsh/evidence/B09/restore.md)
  - [ ] 同尺寸 144×40 空滚屏标签版单轮增量 55.930 MiB；分屏版补三轮及满滚屏、反复移除后 RSS。核对 GTK 反向 Tab 组合键。[数据](../../../docs/nsh/evidence/B09/split.md)

  - [x] Linux 固定 Release 双 PTY 持续输出，Broadway / Xvfb 各三轮 60 秒、100 次切换；核对末屏、解析量、方向分位数与 NSH 帧开销。[实测](../../../docs/nsh/evidence/B09/switch.md)
  - [x] Linux：诊断日志改用 memfd，三轮对照独立进程与持久连接驱动。定位独立驱动第 45 次等待 1371.844 ms；持久驱动插桩三轮最差 p95 35.611 ms。Broadway 完整三轮最差 302.5 ms，另有一次超出输出时段。[证据](../../../docs/nsh/evidence/B09/memfd.md)
  - [x] 槽位版 Linux 持久驱动无 FPS 三轮最差 p95 39.697 ms、最大 57.613 ms；Broadway 分段定位到命令处理和批次等待，三轮完整样本回到流式端 150/150 超预算，另两轮超出时间窗。[原始样本与分段](../../../docs/nsh/evidence/B09/memfd.md#窗格槽位调整后复测)
  - [x] Linux Broadway 纹理传输对照：默认 Blob / 内联 PNG 各三轮最差 p95 为 306.2 / 128.9 ms，末屏一致，均未达标。[分段数据](../../../docs/nsh/evidence/B09/memfd.md#pulse-版--broadway-纹理传输对照)
  - [ ] 切换 p95 目标 ≤ 100 ms：早期 Xvfb 最差 54.706 ms，但出现一次 625 ms 长尾；Broadway 最差 377.2 ms。新诊断复现 1600.757 ms GTK 写访问等待，另有一次 3 秒超时；另一次主线程定时器写探针临时日志耗时 585.869 ms，[栈与内存日志复验](../../../docs/nsh/evidence/B09/memfd.md)；原长尾归因与物理 60 Hz 合成呈现验收待做。[追踪](../../../docs/nsh/evidence/B09/restore.md)

## 2 · 专业连接、文件与效率

- [ ] **C01 网络路径** · 前置 B07 · [契约](../../../docs/nsh/FEATURES.md#c01)。验证：受控双跳、代理拒绝、链环、转发关闭与取消清理。
- [ ] **C02 端口转发** · 前置 B07 · [契约](../../../docs/nsh/FEATURES.md#c02)。验证：验证双向数据、端口冲突、断连和退出释放。
- [ ] **C03 补充协议** · 前置 B05 B03 · [契约](../../../docs/nsh/FEATURES.md#c03)。验证：Mosh 切网、Telnet 测试端、串口回环与拔出，逐平台记录限制。
- [ ] **C04 强认证** · 前置 B07 · [契约](../../../docs/nsh/FEATURES.md#c04)。验证：真机取消、硬件拔出、证书过期和恢复路径；不静默降低认证强度。
- [ ] **C05 SFTP 双栏** · 前置 B07 · [契约](../../../docs/nsh/FEATURES.md#c05)。验证：非 ASCII 路径、符号链接、只读目录、大文件夹和并发修改冲突。
  - [x] Linux GTK [同一 SSH 连接上的双栏浏览、地址与独立历史、名称筛选、点文件、权限读取和新建目录](../../../docs/nsh/evidence/C05/README.md)。明暗各一次认证，万项筛选选中第 10,000 项，Esc 回原终端。
  - [x] Linux GTK [双栏排他创建空文件、并发重名、刷新不重放及 200% 字体创建](../../../docs/nsh/evidence/C05/README.md#排他创建与并发冲突)。
  - [x] Linux [双栏文件属性、按需补查类型、权限拒绝和写后刷新超时](../../../docs/nsh/evidence/C05/README.md#文件属性和异常恢复)。修复并验证协议层 chmod 不截断文件。
  - [x] Linux GTK [双栏面包屑、根目录切换、完整路径编辑与放弃](../../../docs/nsh/evidence/C05/README.md#双栏路径导航)。
  - [x] Linux GTK [普通文件多选、可见项全选、隐藏项变更清空与恢复筛选](../../../docs/nsh/evidence/A03/interactions/README.md#多选和传输结果)。
  - [ ] 补目录收藏、符号链接目标与导航、权限修改、文件改名/删除、预览与冲突回写、外部编辑器、终端目录联动；验证大目录资源边界和离线恢复。
- [ ] **C06 传输中心** · 前置 C05 · [契约](../../../docs/nsh/FEATURES.md#c06)。验证：大文件中断并变更源，禁止盲续；多文件重名、磁盘满、校验失败与临时文件清理。
  - [x] Linux GTK [普通文件双向传输、同名拒绝、SHA-256 回读、暂停、继续、取消及 Pulse 定位](../../../docs/nsh/evidence/C06/README.md)。受控服务等长内容变动和拒绝回读均不报成功。
  - [x] Linux GTK [上传与下载另存为、非法名称键盘纠正、取消草稿及远端排他创建并发重名](../../../docs/nsh/evidence/C06/README.md#另存为与并发重名)，Release 明暗和大字复测。
  - [x] Linux GTK [窗格 8 项顺序队列、逐项取消、结果保留与目录定位、满载断线、上传核验失败后继续下载](../../../docs/nsh/evidence/C06/README.md#窗格传输队列)。
  - [x] Linux GTK [双向批量复核、整批入队、冲突保护及状态岛异常优先](../../../docs/nsh/evidence/A03/interactions/README.md#多选和传输结果)。
  - [ ] 并发与限速、拖放、批量冲突与覆盖策略、断线后源指纹复核与续传、失败重试、远端中转、磁盘满和临时资源清理。
- [ ] **C07 命令面板与 Shell 集成** · 前置 B09 · [契约](../../../docs/nsh/FEATURES.md#c07)。验证：纯键盘切换、快捷键冲突、关闭历史、跨库隔离和无集成 Shell。
- [ ] **C08 片段与自动化** · 前置 C07 · [契约](../../../docs/nsh/FEATURES.md#c08)。验证：三台一台失败，检查取消、秘密遮罩、目标变化重新确认、重连不重复执行。
- [ ] **C09 会话记录** · 前置 B08 · [契约](../../../docs/nsh/FEATURES.md#c09)。验证：测试敏感输出、锁库、保留期限、回放无副作用和关闭后不再落盘。
- [ ] **C10 上下文联动** · 前置 B09 C06 C07 · [契约](../../../docs/nsh/FEATURES.md#c10)。验证：按质量文档与 Termius 同任务对比，验证恢复路径与误操作率。
  - [x] Linux GTK [Pulse 内暂停、继续、取消及回到传输目录](../../../docs/nsh/evidence/C06/README.md#路径编辑与暂停中取消)，断线后保留结果。

## 3 · 同步、协作与开放能力

- [ ] **D01 个人端到端加密同步** · 前置 B04 · [契约](../../../docs/nsh/FEATURES.md#d01)。验证：双设备离线并改、时钟漂移、旧快照、撤销和恢复；服务端存储检查无内容明文。
- [ ] **D02 自托管与账户** · 前置 D01 · [契约](../../../docs/nsh/FEATURES.md#d02)。验证：空环境部署并恢复备份，服务中断时本地继续工作，校验跨租户隔离。
- [ ] **D03 团队管理** · 前置 D02 · [契约](../../../docs/nsh/FEATURES.md#d03)。验证：管理员、编辑、只读、离职四角色矩阵，验证服务端拒绝及失效会话。
- [ ] **D04 实时协作** · 前置 D03 B09 · [契约](../../../docs/nsh/FEATURES.md#d04)。验证：两端争用、撤权、过期、网络分区；旧控制者无法继续写入。
- [ ] **D05 团队日志** · 前置 D03 C09 · [契约](../../../docs/nsh/FEATURES.md#d05)。验证：跨库拒绝、撤权、到期清理、策略变更与离线副本边界。
- [ ] **D06 基础设施接入** · 前置 B04 · [契约](../../../docs/nsh/FEATURES.md#d06)。验证：逐适配器验证分页、撤权、限流、重复同步和本地覆盖保留。
- [ ] **D07 合规集成** · 前置 D03 · [契约](../../../docs/nsh/FEATURES.md#d07)。验证：沙箱验证字段、重试去重、吊销和脱敏；未取得接入资格标阻塞。
- [ ] **D08 可选 AI** · 前置 C07 · [契约](../../../docs/nsh/FEATURES.md#d08)。验证：断网、取消、恶意终端文本、秘密样本、模型超时；关闭时无请求，结果不自动执行。

## 4 · 移动与交付

- [ ] **E01 移动核心** · 前置 B08 C05 · [契约](../../../docs/nsh/FEATURES.md#e01)。验证：双端真机横竖屏、输入法、后台挂起、弱网、解锁、文件授权。
- [ ] **E02 跨端连续性** · 前置 E01 D04 D05 C08 C06 D08 · [契约](../../../docs/nsh/FEATURES.md#e02)。验证：桌面建库→手机连接→平板协作→撤销设备，检查离线和重连。
- [ ] **E03 桌面替代验收** · 前置 B04 B09 C01 C02 C03 C04 C08 C09 C10 · [契约](../../../docs/nsh/FEATURES.md#e03)。验证：运行桌面验收矩阵、迁移与性能门禁，干净构建并检查依赖树。
  - [x] 按用户要求提前删除 GPUI 界面、入口及构建依赖，根工作区默认启动 NSH。[记录](../../../docs/nsh/evidence/A01/linux.md)
  - [ ] 验证旧库迁移、中断恢复与回滚，核验替代界面和协议回归覆盖。
  - [x] 清理旧 UI 成员、依赖与 patch，统一锁文件，核对 cargo metadata、cargo tree 和唯一入口。[记录](../../../docs/nsh/evidence/A01/linux.md)
  - [ ] 发布前复核所有成员、依赖特性、构建脚本和残留引用。
  - [ ] 迁移有效测试和样例，移除过期夹具、旧主题及失效配置；保留验证历史数据兼容性所需的样本。
  - [ ] 更新 AGENTS.md、CI、打包路径、文档索引和用户指南；移除过时设计与研究文档，必要历史资料明确标注适用版本。
  - [ ] 用 git grep 核查旧框架名、路径及命令，检查文档链接；从干净检出执行全量检查和三桌面安装冒烟测试，提交逐项清理证据。
- [ ] **E04 完整替代验收** · 前置 E02 E03 D06 D07 · [契约](../../../docs/nsh/FEATURES.md#e04)。验证：按质量文档全量复验，所有前置和逐平台差异有证据，未解决缺口不得宣称完成。

## 交接

2026-12-13 · B07 [快速连接自适应](../../../docs/nsh/evidence/B07/responsive/README.md)：核对页从左对齐 520 点上限改为居中伸缩至 840 点，默认明暗与 800 点窄窗回环通过。

2026-12-13 · A03/B07 [快速连接原位反馈](../../../docs/nsh/evidence/B07/pending/README.md)：连接时保持操作区高度，核验后保留指纹，信任按钮原位显示认证。GTK 明色密码、暗色 Agent 回环与终端输入通过。取消竞态仍待专项验证。

2026-12-13 · A03/B01 [连续工作面降噪](../../../docs/nsh/evidence/B01/quiet/README.md)：首页、资产、文件与设置分组去掉重复阴影和卡片。分类左对齐、勾选，属性基线对齐，计数等宽；已解锁增加状态点。明暗快速切页、设置筛选与还原、返回终端回执、800 点暗色详情检查通过。

2026-12-13 · A03/B03 [主机详情就近操作](../../../docs/nsh/evidence/B03/properties/README.md)：编辑与副本放在主机名旁，地址旁复制。详情、移动复核共用属性列；GTK 反序后复制回填、明暗和 800 点暗色实图已检查。外部设计参考站点网络超时，待核对。

2026-12-13 · A03/B03 [主机就地操作与字段复核](../../../docs/nsh/evidence/B03/context/README.md)：选中直接进入收藏、标签或移动。窄窗简化二级导航；小批量共用页面滚动，移动和组编辑共享字段预览。同名身份独立区分。明暗批量加标签后重新解锁、800 点滚动至提交区通过。拖放归组待做。

2026-12-13 · A03/B03 [资产主机批量修改](../../../docs/nsh/evidence/B03/batch/README.md)：资产空间支持多选、当前结果全选、移动到组、增删单标签、设置或取消收藏。移动复核展示继承变化。明暗合成库批量添加标签并重新解锁通过，核心批量操作原子性测试通过。拖放归组仍待推进。

2026-12-13 · A03/B03 [主机组树与分支浏览](../../../docs/nsh/evidence/B03/tree/README.md)：支持分支折叠、子树统计、范围内搜索、新建子组和预选组添加主机。明暗回环、同名组隔离及嵌套折叠测试通过。下一步批量管理。

2026-12-13 · A03/B03 [资产目录和主机检查器](../../../docs/nsh/evidence/B03/inspector/README.md)：按组路径和完整端点过滤，排序保留目标，详情展示继承，复制与副本草稿已接入。明暗双端回环、剪贴板回填及独立副本保存测试通过。批量操作、拖动归组仍待推进。

2026-12-13 · A03/B01 [首页与管理工作面减层](../../../docs/nsh/evidence/B01/task-layout/README.md)：地址栏取代独立标题，返回目标合入会话区；导航键组收短，移除灰底和重复卡片。Linux GTK 明暗连续换页、分屏输入、快速连接及双远端切换通过。

2026-12-13 · A03/B01/B07 [全局无高亮描边与首页快速连接](../../../docs/nsh/evidence/B07/quick/README.md)。所有输入方式含键盘聚焦只用底色和光标。Linux GTK 明暗、无库密码与 Agent 回环及双远端回归通过。按用户要求暂停 144 Hz 专项，下一阶段继续资产管理体验。

2026-12-13 · B01/B07/C05/C06 [连续导航与双端下载恢复](../../../docs/nsh/evidence/B01/continuity/README.md)：共用外壳、内容短淡入、重连核对。Debug 和 Release 双端并发下载、单端中断与重连通过，Release 明暗重列目录、12 次快速切换与输入回执通过；Release 三轮布局及输入通过，帧耗时波动，144 Hz 未达标。格式、全目标、Clippy、Windows GNU、NSH 68/68 通过；并行构建时 PTY 用例超时，工作区单独复测 412 通过、34 忽略。

2026-12-13 · B01/B09/C05 [目标与双远端切换](../../../docs/nsh/evidence/B01/session-routing/README.md)：导航键按压、标题返回目标、SFTP 会话切换与复核编号。Release 明暗双端认证、目录与输入归属通过。NSH 68/68，Rust 412 通过、34 忽略，格式、全目标、严格 Clippy 通过。Windows GNU 应用、macOS ARM 核心交叉检查通过；缺 Apple SDK 与原生桌面设备。三轮最差窗口 p95 7.52 ms，末段超 144 Hz 预算，待实屏定位，另需双端并发写入与断线验证。

2026-12-13 · B01/B03/C05/B09 [五空间第二轮](../../../docs/nsh/evidence/B01/floating/README.md)：接入悬浮导航、收藏与最近、资产分区、设置检索、本机浏览与远端选择。Linux Release 明暗三窗布局和指定窗格输入通过；回环 SSH → SFTP → 原终端仅认证一次。格式、全目标检查、严格 Clippy、工作区 412 通过/34 忽略、NSH check 与 66/66 通过。待验多远端并发切换、跨平台与物理刷新率。

2026-12-13 · B01/B09 五空间：[首页导航及主机入口](../../../docs/nsh/evidence/B01/spaces/README.md)已接入，Linux 明暗三窗往返与输入回执通过。品牌键成为首个 Tab 停靠点，已更新外观键盘测试；NSH check、65/65 测试、格式、全目标检查、严格 Clippy 通过，工作区 412 通过、34 忽略。下一步将首页扩展为常用与最近入口，逐步扩展资产、文件、设置独立内容区；待验远端文件目标与跨平台。

2026-12-13 · A03 [同心圆角](../../../docs/nsh/evidence/A03/corners/README.md)：统一分段、浮层和对话框内缩与圆角，GTK 卡片计入边线。主题数值缺失时使用对应默认间距，修复启动失败。Linux 明暗关闭、重命名、选择与查找通过。格式、全目标、严格 Clippy、工作区 412 通过 / 34 忽略、NSH check 和 64/64 通过。

2026-12-13 · A03 [原生确认框焦点修正](../../../docs/nsh/evidence/A03/selection/README.md)：取消与关闭按钮仅通过底色提示焦点，去除外环和文字下划线，`--tab-close` 增加两种焦点位置的像素回归，明暗通过。格式、全目标检查、严格 Clippy、NSH check 及 64/64 测试通过（先前 PTY 输出排空测试曾超时）。

2026-12-13 · B06/B09 [标签关闭、重开与后台查找](../../../docs/nsh/evidence/B09/close-find/README.md)：悬停、中键、快捷键、相邻焦点、局部让位、最近本地标签、正则与大小写开关已接入。Linux 明暗 `--tab-close`、`--find` 和安全粘贴回归通过。工作区 412 通过、34 忽略；800 点大字明暗通过，双标签探针首次超时后复测通过；待批量关闭、持续输出检索、跨窗和物理屏验收。

2026-12-13 · A03 [全局选中态复核](../../../docs/nsh/evidence/A03/selection/README.md)：修复指针选择后残留的焦点环，统一键盘焦点判断，选择器使用勾和字重。新增 `--selection-style` 明暗像素回归。工作区 411 通过、34 忽略，NSH 62/62，格式、全目标与严格 Clippy 通过。

2026-12-13 · B01/B09 [标签重命名、固定与让位](../../../docs/nsh/evidence/B09/lifecycle/README.md)：菜单和快捷打开共用动作，组内拖动按相邻标签中点让位，本地名称和固定顺序随布局恢复。明暗 GTK 三窗探针、重启恢复用例通过；追加一次 Esc 取消和空名重置的 GTK 验证通过，末次工程复检通过。待补悬停关闭、中键关闭、最近关闭、跨窗及物理屏动效验收。

2026-12-13 · A03/B01/B06/B09 [轻曜黑与柔光白、查找、专注与重排](../../../docs/nsh/evidence/B09/material/README.md)：深色基准 #161616；标签和终端选区菜单、按行查找、专注、吸附及同组边缘投放接入。Linux 工作区 411 通过、34 忽略；NSH 61/61，格式、全目标、严格 Clippy 及 Runner 通过。待做跨窗、标签生命周期、正则与跨行查找、持续输出压力和跨平台验收。

2026-12-13 · B09 [原生滑动标签与长列表](../../../docs/nsh/evidence/B09/tabs/README.md)：明暗分帧、800 点 16 标签、200% 文字、拖动与 PTY 回归。格式、全目标检查、严格 Clippy、工作区 410 通过 / 34 忽略、NSH 59/59 和 Linux Runner 通过。GTK 反向切换使用 Ctrl+Shift+K；另查 Ctrl+Shift+Tab 宿主分发。实体屏帧率待测。

2026-12-13 · B01/B09 [工作台交互](../../../docs/nsh/evidence/B09/chrome/README.md)：窗口栏、原生选区、粘贴、手柄及同组交换已接入。格式、全目标检查、严格 Clippy、工作区 410 通过 / 34 忽略、NSH check、58/58 和 Linux Runner 启动通过。待验证跨窗移动、其他平台窗口行为，并继续迁移依赖旧栏坐标的其他探针。

2026-12-13 · Linux [基础交互回归](../../../docs/nsh/evidence/A03/interactions/README.md)：按钮、字段校验、双栏普通文件多选、批量复核、Pulse 错误计数与分屏键盘操作已接入。组件入口及示例见[使用指南](../../../docs/nsh/CONTROLS.md)。工作区 410 通过、34 忽略，NSH 57/57，Release `09a24ed07017146c8fd3046f7a122d5721d2641127222c589c7b8b6082b07fbb`。后续推进 C05 目录收藏及 C06 限速与续传。

2026-12-12 · Linux C05 双栏属性与写后恢复已复验。C06 接通单文件传输、暂停和 SHA-256 回读，Pulse 可返回相应目录。代码在 zeterm-ssh/src/sftp/copy.rs、zeterm-nsh/src/local/transfer.rs 与 ui/files/{review,transfer}.rs。Release 断线和大字复测通过。双栏路径导航已接入 ui/files/path.rs。C06 另存为与并发重名已在 Linux Release 复验，工作区 409 通过、34 忽略，NSH 56/56。C06 窗格队列已接入 ui/files/queue.rs，按 ID 保留结果，逐项取消与断线保护通过 Linux Release 明暗回环，工作区 409 通过、34 忽略，NSH 56/56。后续见上方交接。B05 NSH 原偶发超时仍未证明同源。

### 资产图交接（历史）

2026-12-12 · B02 桌面已接入，大字切页已修复，B03 资产图与加密往返通过，B04 合成 WAL 只读备份已验证。桌面已接入基础主机编辑；已核对万条合成库的可见行及编辑对象。工作区 392 通过、33 忽略，NSH 50/50。后续已接入原生三步引导、空状态和快捷主机入口，复验错误口令及删除确认，格式、严格 Clippy、Release、NSH 51/51 通过。分组、身份、凭据关联、移动差异与来源已接通并完成 Linux 加密往返。受控 TCP SSH 握手及终端通道通过，最新工作区 397 通过、33 忽略；桌面 SSH 连接尚未接入。

### 保险库接入前

2026-12-12 · Linux B01/B09：工作区、设置、标签与横纵分屏已接入本地 PTY。该轮桌面 Release `0489dc117a14d3dd826b90ed6fc2315973d1eebf8095fba4e0c9cae3b66d0424`，工作区 385 通过、33 忽略，NSH 49/49。Pulse 已接入本机多窗格；B02、B07 的存储及信任检查仅完成后端切片。资源与切换详见 [B09 实测](../../../docs/nsh/evidence/B09/split.md)。[切换剖析](../../../docs/nsh/evidence/B09/switch.md)已区分虚拟帧缓冲与 Broadway 延迟，生产验收仍未通过；本地布局已可恢复；命名布局、跨窗口移动及远端任务聚合待做。

### 早期基线

2026-12-12 · Linux A02/A03/B01/B05/B06：统一工作区与原生入口。工作区 371 通过、33 忽略，格式、全目标检查、严格 Clippy、Release 构建、NSH 检查与 36/36、CLI 原生宿主启动通过。已核验字号、明暗色板、跨行粘贴保护及写入阻塞时回收。固定 Release `42e67c896c8c6e73e55a6851418fd6dabba48e00b1695e767cc48aca0308a914` 已复核 144×40 三轮空闲复测，最差合计 67.629 MiB。此前 60 MiB 三轮解析量一致但输入延迟仍超标；图例已接入，尚未接入实际资产与远端动作。其他桌面、物理输入延迟、高 DPI、读屏与旧库安全迁移未验。

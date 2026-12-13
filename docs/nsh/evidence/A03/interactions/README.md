# A03 · 原生基础交互回归

2026-12-13，Linux GTK 4 Broadway，Rust 2024、NSH 0.9。使用隔离 HOME、合成保险库、回环 SSH/SFTP 和本机 PTY。截图中端口与路径均为临时夹具。浏览器仅承载 GTK 帧和输入。操作指南见[组件选型](../../../CONTROLS.md)。

## 版本和复验

- `102`、`104`、`107` 及 `host105`：Release SHA-256 `baf829f1da73f8c0e0c44545fe292e9ecd30152922b27c0cfde21ce80d206828`。
- `files105`：修正筛选文本恢复后的 Debug `0e83ccee9b1be8b65db199b767129538aef710faa392ec537431d42628c3aadc`。
- `106`、`108`、`111`：修正后 Release `09a24ed07017146c8fd3046f7a122d5721d2641127222c589c7b8b6082b07fbb`。工作区格式、全目标检查、严格 Clippy、410 通过 / 0 失败 / 34 忽略。NSH check、57/57 及 Linux Runner 启动通过；Broadway 有重复提交帧时序警告。
- 根目录执行以下命令，明暗分别运行（深色追加 `--dark`）；不同场景使用独立输出文件。大字用 `--large-sftp --batch`，批量上传用 `--batch-upload`，混合核验失败用 `--queue --verify-failure mismatch`，均替换最后一条的 `--batch`。

```sh
cargo build --release --locked -p nsh-app-zeterm-nsh -p zeterm-storage -p zeterm-ssh --bin zeterm --example directory_fixture --example desktop_fixture
mkdir -p target/interaction
python3 -B zeterm-nsh/tools/resize_probe.py target/interaction/resize.json --binary target/release/zeterm
python3 -B zeterm-nsh/tools/broadway_probe.py target/interaction/host.json --hosts --binary target/release/zeterm
python3 -B zeterm-nsh/tools/broadway_probe.py target/interaction/files.json --ssh target/release/examples/desktop_fixture target/release/examples/directory_fixture --binary target/release/zeterm --batch
```

## 选中与键盘焦点

2026-12-13 · Linux GTK Debug `8197f41b67cae5b0494293533324ccbf41c1b6a25094afeec264843fcbe73001`。复用上方 resize_probe.py，指定 target/debug/zeterm。下方 104 版为历史记录，窗格选中样式以本节为准。

- 通过：[浅色](resize114.resized.png)和[深色](resize114d.resized.png)活动窗格均无高亮外框，标签短线和光标标识当前目标，分隔线保持中性。重启后[浅色](resize114.restored.png)、[深色](resize114d.restored.png)只有获得键盘焦点的打开按钮显示焦点环。圆角、字号、间距、对齐与网格未见变化；选中即时切换，未增加动画。悬停和按压沿用原控件，此轮未单测。
- [浅色记录](resize114.json) / [深色记录](resize114d.json)：六次调整、方向键透传及重启恢复 30×13 均通过。并行构建期间首次启动探针超时，另一次网格已改变但保存检查超时；重跑原探针通过，时序波动原因未确认。

## 键盘分屏

通过：[浅色命令](resize104.commands.png)、[深色命令](resize104d.commands.png)。四窗嵌套，在第四窗分别加宽、收窄、增高、降低，再加宽、增高。实际 PTY 从 27×12 到 30×12、27×12、27×13、27×12、30×12、30×13。仅最近同轴分隔线变更，外层始终 0.50；[调整后](resize104.resized.png)重启先恢复[休眠布局](resize104d.restored.png)，手动打开为 30×13。每步核对方向键字节、焦点、命令未泄漏到 PTY。[浅色数据](resize104.json) / [深色数据](resize104d.json)。20%–80% 限位由 `keyboard_resize_uses_nearest_matching_cut_even_at_a_limit` 覆盖。

## 按钮与表单

通过：键盘切换收藏，输入 65536 再按保存，端口获得焦点并提示范围。直接全选改为 2222，提示消失，名称、地址和收藏仍在。随后完成新增、修改、删除，拒绝错误口令；加密文件及探针检查未检出合成明文标记。[浅色错误](host105l.first-error.png) / [纠正](host105l.corrected-port.png) / [结果](host105l.json)；[深色错误](host105d.first-error.png) / [纠正](host105d.corrected-port.png) / [结果](host105d.json)。

通过：[新建目录](files107c.invalid.png)和[另存为](files107t.invalid-copy-name.png)均在原字段提示去掉路径。纠正后[创建](files107c.json)与[改名传输](files107t.json)成功。

## 多选和传输结果

- 通过：Tab 穿过双栏工具栏与本机虚拟列表，[焦点进入已选远端行](files111l.keyboard-focus.png)。空格取消选中，焦点留在行上，计数变成 0/8，复核禁用。[浅色](files111l.keyboard-toggle.png) / [数据](files111l.json) · [深色](files111d.keyboard-toggle.png) / [数据](files111d.json)。鼠标单击切换选择，未自动移动键盘焦点。

- 通过：远端出现上传冲突后[切到本机 Shell](files108u.background-error.png)，仍显示 1 项待检查，同时显示本机连接状态。[回环数据](files108u.json)。

- 通过：全选 9 项、剩余 8 个名额时，[保留选择且禁止复核](files106l.capacity-blocked.png)。另一栏[全选 4 项](files106d.picked-all.png)并[逐项复核](files106l.batch-review.png)。第一项暂停后取消，保留 229376 字节；第二项取消等待，服务端未收到 OPEN；第三项重名保留原内容；第四项校验 2048 字节。状态岛显示 1 项待检查、1 项已校验、2 项已取消，[关闭冲突后](files106l.conflict-dismissed.png)撤下待检查数。[浅色](files106l.batch-results.png) / [数据](files106l.json) · [深色](files106d.batch-results.png) / [数据](files106d.json)。
- 通过：[满队列断线](files107f.offline-retained.png)同时保留 8 项异常计数和断线状态；[7 项等待文件未创建](files107f.json)。修正筛选后复验[上传冲突](files106u.upload-results.png) / [数据](files106u.json)与[大字复核](files106x.large-batch-review.png) / [数据](files106x.json)。

- 通过：隐藏项开关变化时清空[旧选择](files105l.visibility-reset.png)。输入 `ITEM` 后[全选得到 7 项](files105d.filter-all.png)，退出多选仍显示[原筛选词和 7 项结果](files105l.filter-return.png)。[浅色](files105l.json) / [深色](files105d.json)。
- 通过：批量上传复核时[编辑目标路径](files102u.batch-withdrawn-review.png)，复核撤回，原选项保留，未写目标；放弃地址编辑、重新复核并确认。竞争创建保留 `other writer`，第二项上传并核验 6 字节。[活动列表](files102u.upload-results.png) / [数据](files102u.json)。
- 通过：故意让上传回读不一致，后续两次下载成功后，状态岛仍以 1 项待检查开头。[结果](files104m.mixed-results.png) / [数据](files104m.json)。
- 通过：800 点宽、200% 文字下[选择](files104x.large-selection.png)、[复核](files104x.large-batch-review.png)、[返回保留两项](files104x.large-batch-back.png)，退出后完成单文件下载。[数据](files104x.json)。

## 视觉检查范围

圆角、字号、间距和对齐：明暗主题下字段、按钮及操作条对齐；大字复核正文滚动，返回与确认保留在底部。颜色和状态：错误同时有文字与边框，选择有计数与标记。悬停和按压：[浅色悬停](host105l.hover.png)、[按压](host105l.pressed.png)、[深色悬停](host105d.hover.png)、[按压](host105d.pressed.png)。动效：已检查交互前后和焦点返回，未测物理逐帧时长、减少动态系统设置和读屏实机；忙碌禁用已接入 NSH，未独立测量连续按压次数。Windows、macOS 未测。
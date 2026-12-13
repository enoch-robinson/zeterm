# 原生界面组件使用指南

从 [设计规范](../../DESIGN.md) 和 [主题](../../zeterm-nsh/theme.json) 开始，组件入口为 [ui/controls.rs](../../zeterm-nsh/src/ui/controls.rs)。以下路径相对 `zeterm-nsh/src/ui/`。生产和验收使用同一套 Rust 控件。

## 按任务选组件

| 需要 | 首选 | 已接入示例 |
|---|---|---|
| 表单主操作、次要表面或危险操作 | `controls::action` + `ActionStyle::{Primary,Quiet,Danger}` | `vault/hosts.rs` |
| 打开、连接、关闭等异步动作 | `controls::actions::live_action`，传入实时禁用条件和忙碌文案 | `mod.rs`、`sessions/view.rs` |
| 次操作、动态标题、临时禁用 | `secondary`、`live_secondary`、`actions::secondary_when` | `files/transfer.rs`、`controls/selection.rs` |
| 紧凑按钮、独立表面 | `actions::compact`、`actions::surface` | `sessions/view.rs` |
| 图标操作 / 开关 | `icon_action` / `actions::icon_toggle`；有文字时用 `tool` | `files.rs` |
| 可选设置、浮层关闭 | `actions::quiet`、`actions::dismiss` | `settings.rs`、`quick_open.rs`、`workspace.rs` |
| 纯输入、名称、受控地址 | `field`、`name_field`、`address` | `vault.rs`、`files/listing.rs`、`files/path.rs` |
| 需要字段级纠错 | `controls::field::Validation` | `vault/hosts.rs`、`files/create.rs`、`files/review.rs` |
| 选择一项、带继承关系的资产 | `select_field`、`choice` | `settings/specimen.rs`、`vault/hosts.rs` |
| 当前项、可勾选行、批量操作 | `detail_row`、`selectable_row`、`selection::Selection` | `files/listing.rs`、`files/batch.rs` |
| 危险确认、提示、确定进度 | `confirm_destructive`、`hint`、`progress` | `sessions/runtime.rs`、`files/transfer.rs` |

## 边界与状态

- 贴角控件两侧等距时，用 `Material::frame(Frame::Segment | Overlay | Dialog)` 同时设置留白和外圆角。外圆角 = 控件圆角 + 实际内缩，边线计入内缩。独立控件无需跟随远处的容器角。[尺寸与实图](evidence/A03/corners/README.md)。

- GTK 原生确认框在 `ui/gtk_dialog.rs` 单独适配。按钮获得默认或键盘焦点时，仅用底色表达，文字不加下划线，禁用轮廓线与模拟描边的阴影。[明暗实测](evidence/A03/selection/README.md)。

- 全局规则：选中、输入、鼠标与键盘聚焦均禁用高亮边框、内外环、下划线及模拟描边。使用共享 `control-focus`、`field-focus` 整面底色，输入框保留插入光标。下拉以勾和字重表达选择；中性结构边线不随状态变化。

- `controls/actions.rs` 的 `base` 把尺寸、意图、状态映射到 NSH Button。标题、可访问名称、实际行为同步更新。禁用和忙碌均阻止提交；选中由调用方持有。`busy_label` 返回 `Some` 时显示正在执行的动作，直到后台返回终态。可取消的操作要单独保留取消入口。危险操作要有明确的对象和确认流程。
- 工具栏特殊布局可用 `Control::compact / standard / list_row` 与 `feedback`，优先复用现有按钮。改颜色、尺寸或时长先找主题令牌，动效从 `controls/motion.rs` 读取。禁用、选中、错误、成功不能仅靠颜色。视觉变化不应改变终端网格。
- `Validation::new` 接收纯校验函数，返回本地化的 `Option<&'static str>`。`input` 在修改后显示错误；提交时 `Validation::check(&[...])` 按屏幕顺序检查并聚焦第一个错误。Enter 和按钮应进同一校验逻辑。保留原生输入和 IME，口令放 `Stored<Zeroizing<String>>`，响应树只放必要的空值等状态。后端仍独立检查。具体文件名、端口和标签规则属于业务模块。
- `Selection` 只保存同一目录快照中的原始索引，不保存虚拟列表的可见行号。行复用时在渲染和触发时读取当前选择模式。替换、排序、筛选和切目录前清空受影响的选择。全选覆盖所有可见项，不做静默截断。普通文件和可用容量由调用方定义。
- `files/batch.rs` 负责生成计划和复核；`files/queue.rs` 负责整批准入、执行和结果；`files/transfer.rs` 负责单项呈现。已复核列表与当前计划逐项一致才提交。整批入队不等同于事务写入：每项独立排他创建、核验和结算。摘要与行颜色共同使用 `State::needs_attention`，不要用最后一项的结果替代整个队列。

## 交付检查

按 [质量门禁](QUALITY.md) 运行实际宿主。至少观察普通、悬停、按压、键盘焦点、禁用或忙碌、失败恢复；选择类再检查取消、集合变化、容量边界。双语、明暗、800 点宽和 200% 文字下核对是否可操作。测试键盘命令时同时核对焦点恢复和 PTY 输入。新组件应附一个真实使用点及可复验的证据。
### 工作台分隔手柄

`ui/controls/divider.rs` 封装 NSH ResizeHandle。主题 `grip-width` 和 `grip-length` 只控制圆头短柄；命中区交给宿主。调用方传入轴、可访问名称、开始、按累计位移更新和保存回调。结束时先应用最后位移再保存。分屏比例约束保留在 `ui/split.rs`，组件不持有会话状态。

### 会话标签栏

`ui/controls/tabs.rs` 的 `Viewport` 统一管理滚动边界、溢出入口和原生 Tabs 指示器。`item` 保留原生 Tab 角色与选择状态。业务层绑定会话标识、状态、焦点和拖动。4 点内边与间距，32 点最小高度，14 点中等字重，长标签截断。轨道和选中底面使用 `tab-track` 与 `tab-surface`。只在选中项被裁切时移动视口，手动滚动不触发自动回拉。见[分帧实测](evidence/B09/tabs/README.md)。

### 柔光材质

`controls::Material::lit` 使用语义色令牌提供静态上方漫射光。窗口栏从 chrome-light 到 card，状态岛从 island-light 到 island，弹层从 popover 到 panel-base，主要操作从 key-light 到 primary。标签槽从 rail-top 到 tab-track，滑动底面从 tab-light 到 tab-surface。终端底色始终实色，光照不参与命中、布局和文字栅格。

### 检查器和公开值复制

- `controls::inspector` 使用共享 Overlay 内缩与同心半径，标题、对象操作与关闭键同行；由页面持有选中实体，按稳定 ID 挂载内容。检查器不抢输入焦点，不自动发起网络请求。
- `controls::property` 统一详情与变更复核的属性列，名称按字号缩放，值可换行。端点旁放复制，编辑、副本归属主机名。
- `controls::actions::copy_value` 仅接收可公开的显示值。系统确认显示勾和“已复制”，已提交但未确认、失败分别反馈；切换对象时释放旧反馈。禁止传入密码、私钥和私密备注。

### 层级导航

共享 `controls::actions::disclosure` 提供展开状态、动态名称和方向箭头。展开状态由树持有并用实体 ID 索引，不存在回收行内。行主体浏览下级，编辑和新建使用独立按钮。嵌套超过四层后保持缩进上限，完整路径由分支页展示。

### 主机多选和复核

`controls::selection::Selection::toolbar` 提供计数、全选和退出，文件通过 `bar` 追加传输复核，主机追加收藏、标签、移动。`vault/hosts.rs` 用 `Mode` 表达浏览、多选和复核三态。选中键对应当前解锁期间的不可变目录下标，不能使用虚拟列表行号。清空范围或改变查询时重置选择。进入复核时一次性转换为 UUID 集合，隐藏原列表和连接入口，复核内容按 UUID 回收行。返回多选销毁口令和预览。无实际变化时不显示提交区。`vault/review.rs` 为移动主机和编辑组共用字段对照；批量修改最多四项时用页面滚动，更多时按 UUID 虚拟化。

### 工作面与分类

- 管理空间的普通分组用 `workspace::spaces::group` 留白，不带阴影。设置分区保留内容内缩，终端样张独立呈现真实配色。
- `controls::actions::category` 用于持续筛选，当前行显示勾和底色。禁用表面由 `disabled_surface` 统一处理，图标按钮透明，其余使用 `control-disabled`，禁用时不使用主键光照。属性名和值按文字基线对齐；计数、速率、剩余时间优先用 `tabular_nums`，不切换界面字体。

### 请求中的操作

全宽操作用 `live_action` 的 busy_label 同时控制忙态、禁用、可访问名称和等待图形；工具栏用同尺寸 `busy_icon`。减少动态时等待图形静止。认证表单卸载前记录布局高度，仅用于保持下一状态的操作位置，不保留输入副本。信任选择等待时保留指纹，原拒绝键变为取消。

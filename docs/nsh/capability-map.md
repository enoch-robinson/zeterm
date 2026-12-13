# 能力图

每行指向同一份[行为契约](FEATURES.md)的具体条目。箭头含义：本项依赖右侧 ID；横跨模块的依赖按条目计算，例如 B05 只需要工作台的 B01，不需要 B09。[执行台账](../../.agents/tasks/nsh-rebuild/plan.md)记录进度。

[五空间导航](FEATURES.md#五空间导航)：首页、悬浮导航与工作台 B01/B09，资产 B02/B03，文件 C05/C06，设置 A03 与各项偏好所属契约。Pulse、搜索、帮助共享。

模块 | 职责 | 契约 → 直接前置（– 为起点）
---|---|---
foundation | 框架与公共控件 | [A01](FEATURES.md#a01) → -；[A02](FEATURES.md#a02) → A01；[A03](FEATURES.md#a03) → A01
workspace | 工作台与布局 | [B01](FEATURES.md#b01) → A03；[B09](FEATURES.md#b09) → B06 B08；[C10](FEATURES.md#c10) → B09 C06 C07
vault | 资产视图、身份、备注与评论、迁移 | [B02](FEATURES.md#b02) → A03；[B03](FEATURES.md#b03) → B02；[B04](FEATURES.md#b04) → B03；[C04](FEATURES.md#c04) → B07
terminal | 模拟器与本地会话 | [B05](FEATURES.md#b05) → A02 B01；[B06](FEATURES.md#b06) → B05
remote | 远程协议与隧道 | [B07](FEATURES.md#b07) → B03 B05；[B08](FEATURES.md#b08) → B07；[C01](FEATURES.md#c01) → B07；[C02](FEATURES.md#c02) → B07；[C03](FEATURES.md#c03) → B05 B03
files | 文件与传输 | [C05](FEATURES.md#c05) → B07；[C06](FEATURES.md#c06) → C05
productivity | 命令、片段与记录 | [C07](FEATURES.md#c07) → B09；[C08](FEATURES.md#c08) → C07；[C09](FEATURES.md#c09) → B08
sync | 加密同步与部署 | [D01](FEATURES.md#d01) → B04；[D02](FEATURES.md#d02) → D01
team | 权限与协同 | [D03](FEATURES.md#d03) → D02；[D04](FEATURES.md#d04) → D03 B09；[D05](FEATURES.md#d05) → D03 C09
integration | 外部系统 | [D06](FEATURES.md#d06) → B04；[D07](FEATURES.md#d07) → D03
assistant | 模型辅助 | [D08](FEATURES.md#d08) → C07
mobile | 移动适配 | [E01](FEATURES.md#e01) → B08 C05；[E02](FEATURES.md#e02) → E01 D04 D05 C08 C06 D08
release | 交付与回退 | [E03](FEATURES.md#e03) → B04 B09 C01 C02 C03 C04 C08 C09 C10；[E04](FEATURES.md#e04) → E02 E03 D06 D07

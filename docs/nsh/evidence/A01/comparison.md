# Termius 功能对标基线 · A01

2026-12-12，P = [官方套餐功能表](https://termius.com/pricing)，D = [官方文档与导航](https://docs.termius.com/)。版本为当天公开网页，非指定客户端版本。P 页列出能力，D 页解释概念；场景列是 Zeterm 应执行的对照实验，不能反推 Termius 在所有平台均有该行为。付费功能也计入。发票、付款方式、客户经理、SLA、合同和 SOC 2 报告属于商业或外部认证事项，不计为已实现功能。

每个端的单元格表示 **本次 NSH 重构** 的证据：— 尚无通过证据；局部 = 仅有链接所示的子场景。五端 Termius 同版本客户端的实操结果均待验证；没有安装版本、账号、硬件或沙箱时不得记为通过或不支持。E03/E04 按端填写实测版本、差异、耗时与证据。目标和任务状态分别见[功能契约](../../FEATURES.md)与[台账](../../../../.agents/tasks/nsh-rebuild/plan.md)。

来源 | 参考能力 | 操作与观察点 | 验收 | Zeterm 的约束或增益 | Windows | macOS | Linux | iOS | Android
---|---|---|---|---|---|---|---|---|---
D | 主机、组和标签 | 组内嵌套主机，改组端口后检查子项继承 | [B03](../../FEATURES.md#b03) | 显式显示来源，保留主机覆盖 | — | — | [局部](../B03/directory.md) | — | —
D | 多协议主机 | 同一资产分别启动 SSH、SFTP，端口独立 | [B03](../../FEATURES.md#b03) [B07](../../FEATURES.md#b07) [C05](../../FEATURES.md#c05) | 同一身份引用不复制秘密 | — | — | — | — | —
D | Keychain | 轮换身份后检查多个引用主机 | [B02](../../FEATURES.md#b02) [B03](../../FEATURES.md#b03) | 变更前可预览影响范围 | — | — | — | — | —
P | Local vault | 离线解锁、查找并备份本地主机 | [B02](../../FEATURES.md#b02) | 无账号、锁库后拒绝读取 | — | — | — | — | —
D | 迁移与导入 | 导入用户可导出的主机、组、凭据引用 | [B04](../../FEATURES.md#b04) | 先预览；重复导入幂等，报告无法恢复项 | — | — | — | — | —
P | Local terminal | 打开 Shell、运行 Vim、退出并恢复提示符 | [B05](../../FEATURES.md#b05) [B06](../../FEATURES.md#b06) | 受控滚屏和原生网格 | — | — | [局部](../A02/selection.md) | — | —
D | SSH | 接入已保存主机并验证已知主机指纹 | [B07](../../FEATURES.md#b07) [B08](../../FEATURES.md#b08) | 指纹变化必须中止，断网重连不重放 | — | — | [局部](../B07/trust.md) | — | —
P | SSH certificates | 选择证书、校验到期与取消 | [B07](../../FEATURES.md#b07) [C04](../../FEATURES.md#c04) | 区分证书和设备认证 | — | — | — | — | —
P | FIDO2、SSH ID | 硬件介质或设备密钥连接并取消 | [C04](../../FEATURES.md#c04) | 不可用时不静默降级 | — | — | — | — | —
P | Touch ID、Face ID、PIN | 锁库后通过支持的设备途径解锁 | [C04](../../FEATURES.md#c04) | 按设备能力验证 | — | — | — | — | —
P | Jump host / Host chain | 双跳登录并分别模拟各跳不可用 | [C01](../../FEATURES.md#c01) | 定位实际失败节点 | — | — | — | — | —
P | SOCKS / HTTP proxy | 配置代理并检查拒绝后的恢复入口 | [C01](../../FEATURES.md#c01) | 可查看最终路径 | — | — | — | — | —
P | Agent forwarding | 逐主机启用和撤销 | [C01](../../FEATURES.md#c01) | 默认关闭 | — | — | — | — | —
P | Port forwarding | 启停本地、远程、动态隧道并检查释放 | [C02](../../FEATURES.md#c02) | 按所属连接定位冲突 | — | — | — | — | —
P | Telnet | 连接受控测试端并关闭 | [C03](../../FEATURES.md#c03) | 明文协议标识 | — | — | — | — | —
P | Mosh | 网络切换后继续工作 | [C03](../../FEATURES.md#c03) | 显示依赖与恢复状态 | — | — | — | — | —
P | Serial | 修改参数、拔出并重连测试设备 | [C03](../../FEATURES.md#c03) | 明确各宿主的物理能力 | — | — | — | — | —
P | SFTP | 打开目录、下载、上传和权限修改 | [C05](../../FEATURES.md#c05) [C06](../../FEATURES.md#c06) | 中断后核对源再续传 | — | — | [浏览](../C05/README.md) / [单文件传输](../C06/README.md) | — | —
D | Workspaces | 聚焦、分屏、广播、保存并恢复模板 | [B09](../../FEATURES.md#b09) [C08](../../FEATURES.md#c08) | 布局与进程分开恢复；广播目标常显 | — | — | — | — | —
P | Environment variables | 按主机设置环境并验证生效 | [C07](../../FEATURES.md#c07) | 敏感项不随布局流转 | — | — | — | — | —
D | Shell command history | 在历史中检索并插入旧命令 | [C07](../../FEATURES.md#c07) | 按库隔离，用户可禁用 | — | — | — | — | —
D | Terminal autocomplete | 通过历史、片段和路径补全 | [C07](../../FEATURES.md#c07) | 本地补全优先；秘密不出现在普通候选中 | — | — | — | — | —
D | AI command generation | 自然语言生成命令草稿 | [D08](../../FEATURES.md#d08) | 模型可替换、显式选择上下文 | — | — | — | — | —
D | Snippets | 保存常用命令，从终端面板插入 | [C08](../../FEATURES.md#c08) | 参数化预览 | — | — | — | — | —
P | Snippet multi-execution | 选择多台主机、检查逐台执行状态 | [C08](../../FEATURES.md#c08) | 目标变更重新确认 | — | — | — | — | —
P | Startup snippets | 连接后运行指定片段 | [C08](../../FEATURES.md#c08) | 网络重连不重复执行 | — | — | — | — | —
D | Side panel | 终端内切换外观、历史和片段 | [C07](../../FEATURES.md#c07) [C10](../../FEATURES.md#c10) | 关闭后恢复原焦点 | — | — | — | — | —
D | Session logs、Log bookmarks | 检索主机记录并添加书签 | [C09](../../FEATURES.md#c09) | 区别于自动采集：默认关闭，提供脱敏导出 | — | — | — | — | —
P | Personal cloud vault | 两台设备分别修改后同步 | [D01](../../FEATURES.md#d01) | 离线冲突保留副本，可自托管 | — | — | — | — | —
P | Sync across desktop and mobile | 桌面保存、手机读取并连接 | [D01](../../FEATURES.md#d01) [E01](../../FEATURES.md#e01) [E02](../../FEATURES.md#e02) | 明确是否为新连接 | — | — | — | — | —
P | Two-factor authentication | 账户二次验证与恢复 | [D02](../../FEATURES.md#d02) | 撤销旧设备 | — | — | — | — | —
P | Team vault、Secure data sharing | 邀请成员共享指定库 | [D03](../../FEATURES.md#d03) | 其他库不可见 | — | — | — | — | —
P | Multiple vaults、Granular access | 不同角色访问多个团队库 | [D03](../../FEATURES.md#d03) | 逐库授权，验证服务端拒绝 | — | — | — | — | —
P | Approved domains、SAML SSO | 验证域限制、单点登录、离职撤销 | [D03](../../FEATURES.md#d03) | 检查旧会话失效 | — | — | — | — | —
P | Team management console | 查看成员、变更角色并审计 | [D03](../../FEATURES.md#d03) | 操作可追溯 | — | — | — | — | —
P | Terminal multiplayer | 只读加入、交接控制、撤回 | [D04](../../FEATURES.md#d04) | 只允许一名写入者 | — | — | — | — | —
P | Shared session logs、Retention policy | 按主机、成员、设备筛选，设置保留期 | [D05](../../FEATURES.md#d05) | 记录可见范围与删除边界 | — | — | — | — | —
P | AWS、DigitalOcean、Azure | 分别同步资产清单并重复导入 | [D06](../../FEATURES.md#d06) | 增量预览、保留本地覆盖 | — | — | — | — | —
P | API bridge、Ansible | 导入清单并处理冲突 | [D06](../../FEATURES.md#d06) | 记录来源和拒绝原因 | — | — | — | — | —
P | Vanta | 导出授权范围内的合规信息 | [D07](../../FEATURES.md#d07) | 沙箱核验撤权与脱敏 | — | — | — | — | —
D | Mobile terminal | 软键盘和外接键盘操作会话、切换应用 | [E01](../../FEATURES.md#e01) [E02](../../FEATURES.md#e02) | 真机验证弱网恢复 | — | — | — | — | —

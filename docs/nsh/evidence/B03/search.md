# B03 · 资产继承与 SQLite 查询

2026-12-12 Linux 7.3.7-300.fc45.x86_64，AMD Ryzen 7 5825U，共享构建环境。`cargo build --locked -p zeterm-storage --release --example host_search` 后串行执行 `target/release/examples/host_search` 三次。示例 SHA-256 `b46ea4d67575c12b07e1e908ca469d97dd61dd0e6ece62e10cf27ba97de8d1cb`。

每轮新建独立临时 SQLite 库，写入一万条合成主机。100 次按固定顺序查询中文名称、ASCII 大写地址、含下划线标签、中文标签和组。逐次比对完整 ID 序列，时间从调用查询到行解码返回，原始单位微秒。创建时间相同按 ID 降序。三轮全部结果相符。

| 原始数据 | p50 ms | p95 ms | 最大 ms |
|---|---:|---:|---:|
| [1](search-1.json) | 21.352 | 39.235 | 47.818 |
| [2](search-2.json) | 15.223 | 37.270 | 57.330 |
| [3](search-3.json) | 27.326 | 45.597 | 57.660 |

`cargo test --locked -p zeterm-storage --lib repository::host_repository`：8 通过；包含字面 `%`、`_`、转义引号、中文及同名稳定顺序。此处只测 SQLite 仓库，不能代替加密库检索或从输入到可见结果的 100 ms 门禁。

`cargo test --locked -p zeterm-core catalog`：2 通过。不同 ID 同名组、同名主机、子树移动、逐字段生效来源、拒绝删除被引用身份或非空组、环路回退、无序导入、悬空与重复 ID。尚未接入桌面资产编辑、移动前差异预览和主机连接。

加密往返：工作区测试验证 v2 身份及凭据同封存，拒绝悬空密码引用，存在身份时无法移除对应凭据，无目录 v1 继续可读。该测试未接入桌面编辑器。

# B02 · 本地保险库与系统密钥链边界

2026-12-12，Linux，隔离临时目录和合成数据。[设计与限制](../../ARCHITECTURE.md#本地保险库--凭据快照边界)。

```sh
cargo test --workspace --locked vault::
cargo test --locked -p zeterm-storage --test keyring_isolation
cargo tree --locked -p zeterm-storage -e features | grep 'keyring feature'
```

- [加密备份](../../../../crates/zeterm-storage/src/vault.rs)：通过。单条凭据跨越 age 分块边界，落盘扫描无测试标记与 UUID，二次保存拒绝覆盖、无临时残留。错误口令、末字节篡改、截断均未发布部分数据，原已解锁内容仍可读。未知版本、重复 ID、额外字段、超限文件及空口令被拒绝。
- [只读会话](../../../../crates/zeterm-storage/src/vault/session.rs)：通过。Tokio 暂停时钟验证 10 秒超时、第 7 秒主动续期、第 12 秒后台读取、第 17 秒禁止恢复权限。独立会话手动锁定及无人访问时的定时清空通过。未测系统睡眠、锁屏和进程转储。
- [系统后端不可用](../../../../crates/zeterm-storage/tests/keyring_isolation.rs)：通过。keyring 3.6.3 原先未选平台功能，可能使用模拟存储；Linux 依赖树现含 `async-secret-service`、`async-io`、`crypto-rust`。子进程清空环境，以不存在的会话总线服务测试真实适配器。返回 `Unconfirmed` 及可供本次使用的秘密，没有伪造已保存引用。隔离目录为空，捕获的标准输出和错误无测试标记。未调用用户密钥链。
- 已删除凭据模块中记录原始标识、密码长度和底层错误的诊断输出。新保存入口使用 UUID 引用。Windows 默认明文助手已删除，历史表保留，旧明文后端已移除，见[迁移前备份](../B04/backup.md)，未迁移或删除旧数据。需继续检查第三方调试日志、旧引用与真实后端的读取授权。

工作区 385 通过、0 失败、33 忽略；本页覆盖其中 5 项。后续[桌面验证](desktop.md)已覆盖仅本次使用；未验收原生授权对话框、实际持久化、跨平台恢复和独立安全审查。

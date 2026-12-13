# B04 · 迁移前一致性备份

2026-12-12 Linux，SQLx 0.8.6，临时目录合成数据库。`cargo test --locked -p zeterm-storage --lib committed_wal`。

- 通过：源路径不存在时不新建。建立合成历史表并截断 WAL，提交一个样本后另开一笔未提交事务，确认主文件不含标记。只读连接生成 age 加密快照，源主文件逐字节不变，输出不含样本明文。
- 通过：用 age 单独解密至隔离测试目录，SQLite `PRAGMA integrity_check` 为 `ok`，仅有已提交的一条凭据，逐值比对一致。只有测试将合成数据还原为临时明文。
- 通过：`cargo test --locked -p zeterm-storage --lib repository::host_repository` 8 项，写入和修改拒绝明文密码、无前缀值和明文私钥口令，错误无样本标记，原身份保持 Agent。
- 未测：真实用户库、Windows 文件锁与系统授权。尚未实现迁移预览、映射和用户选择，不能将本页视作正式迁移或回滚通过。

# Zeterm

仓库根是唯一 Cargo 工作区。`cargo run --locked` 启动 `zeterm-nsh` 的 `zeterm` 桌面程序。NSH CLI 在 `zeterm-nsh/` 运行。开发命令、系统依赖见 [应用指南](zeterm-nsh/README.md)。

- 持续重构时先读 [GOAL.md](GOAL.md)、[完整目标](docs/nsh/OBJECTIVE.md)与所列规格。以[实施台账](.agents/tasks/nsh-rebuild/plan.md)为唯一进度源。按用户最新要求，旧版图形界面已退场，不再运行或对比旧版。
- 修改窗口、布局、组件或动效时，先读 [DESIGN.md](DESIGN.md) 和 NSH 指南。Rust 原生控件放在 `zeterm-nsh/src/ui`，主题来自 `theme.json`。涉及可见变化要实际运行，按[质量门禁](docs/nsh/QUALITY.md)留证。
- 业务实体与状态机在 `zeterm-core`，SSH/SFTP 在 `zeterm-ssh`，存储和迁移在 `zeterm-storage`。`zeterm-mock` 只用于测试。核对功能是否已接入应用，不能仅凭后端存在宣布可用。
- 数据迁移先读[架构与回退约束](docs/nsh/ARCHITECTURE.md)。只用隔离目录和合成数据测试，避免调用真实密钥链；不得记录凭据或原始会话流。
- 使用 Rust 2024、仓库 rustfmt 和 Clippy 配置。异步延迟使用 `tokio::time::sleep`，互斥锁使用 `parking_lot` 或 `tokio::sync`。NSH 界面线程不执行阻塞 I/O。
- 提交前在根运行 `cargo fmt --all -- --check`、`cargo check --workspace --all-targets --locked`、`cargo test --workspace --locked`、`cargo clippy --workspace --locked -- -D warnings`。应用变更再运行 `cd zeterm-nsh && nsh check && nsh test`。平台构建矩阵见 `.github/workflows/build.yml`。
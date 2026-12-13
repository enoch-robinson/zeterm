# A01 · Linux 构建基线

2026-12-12，Fedora 45 x86_64，GTK 4.24.2，Rust 1.100.1，NSH 0.9.0 (24aaed6)。

## 可恢复起点

[按文件的历史资产清单](assets.tsv)覆盖基线提交的 124 个路径：56 替换、48 迁移、10 保留、9 删除、1 保护。gate 列是对应行为验收节点，不是立即删除许可；旧应用依赖项在 E03 退场前仍要能构建。对照 `git archive e82791f` 逐文件重算 Git blob SHA-1，124/124 匹配，所有 gate 均存在于台账。在新目录解包可恢复旧工程，校验完成后已移除临时 tar，Git 提交可按下方命令重建。

迁移输入：`crates/zeterm-core/src/config/mod.rs` 与 `crates/zeterm-storage/src/database.rs` 指向 `dirs::config_dir()/zeterm/{config.toml,hosts.toml,zeterm.db}`。旧版 SQLite 快照含 WAL 风险及 Windows 明文 secrets，禁止直接将旧目录作为新应用的数据目录。测试使用独立 HOME/XDG_DATA_HOME，不读写用户库。

测试平台：AMD Ryzen 7 5825U，Linux x86_64，8 个可用逻辑 CPU。GTK Broadway 的网络转发与合成器不等同于真实 60 Hz 桌面，帧时测试须说明采样边界。另见 [41 项公开功能对照实验](comparison.md)。

- 旧提交：`e82791f866c74f620d20db6f8e7ecd690aa2741f`。用 `git archive <提交>` 导出到独立目录；本机 tar 流 SHA-256 为 `947dfd19e2cae3a0f33e8e1882d4c130b4e1eca62c784ac9c5ad44edf62161e2`。只含已提交源码，不含用户数据或未提交的规划文档。
- 开工前已有 `ISSUES.md` 删除、`docs/README.md` 修改和未跟踪的重构文档。未重置工作区。
- 旧版首次离线检查缺少 Zed Git 依赖；联网解析后编译 SQLite 时系统盘空间耗尽。这个结果不能用作功能或性能基线。
- 恢复空间后用工具链原版 Cargo 在仓库根重试 `cargo check --workspace --locked --offline -j 3`，退出码 0，用时 9m58s。旧版报告未用依赖和 proc-macro-error2 未来兼容性警告。

## 新版工程

`nsh init zeterm-nsh --template rust` 生成独立 Cargo 工作区。保留 NSH 生成的注册、root 和桌面宿主。隔离构建可避免旧 GPUI 的 Git 依赖参与新应用解析。该独立工作区已并入仓库根。

本机默认 Cargo 是带共享构建目录的分支版本，曾在写入 fingerprint 时间戳时报目录不存在。可在仓库根使用随 rustc 提供的 Cargo，限制构建临时目录在工作盘：

```sh
mkdir -p target/zeterm-tmp
export PATH="$(rustc --print sysroot)/bin:$PATH"
export TMPDIR="$PWD/target/zeterm-tmp"
export CARGO_PROFILE_DEV_DEBUG=0
cd zeterm-nsh
nsh check
nsh test
cargo build --locked
```

没有默认图形显示器。Linux 可用 GTK Broadway 检查原生窗口；无头测试不能代替桌面输入法、显示缩放与真机交互。macOS、Windows、移动设备均待实测。

模板期 Linux 宿主已构建。GTK Broadway 本地回环启动后保持运行至 4 秒超时（124），只说明进程未立即退出，不计视觉验收。初版 `cargo test --offline --test theme` 1/1 通过（0.01 秒），检查两套外观的 NSH 解析及 12 组对比度。

首个终端窗口版：修复 390 点宽度下状态不可见后，`nsh check` 成功，`nsh test` 5/5 通过（3 个 Rust、2 个 UI 测试）。UI 用例含 1040 → 390 → 320 → 640 点调整和初始深色窄窗口。NSH 提示导出 App 缺文档注释，已补充。此记录对应切换前的独立工程。

## 独立源码构建与启动

2026-12-12，Linux。复制的是三态主题基线，先于关闭确认和 Alacritty 适配器。Cargo.lock SHA-256 为 `7dd52295787936269bc319223bd8abf6a852be85bf7aa03dd3a4bb80de69befc`，生成的调试二进制 SHA-256 为 `0015a55dab80d6e9ecb8878324eba98e8e392639aa496dc7f0efd33d41bb67b5`。新目录不带 target、.nsh 或旧 GPUI 代码，复用已下载的 Cargo 依赖源码及系统工具。复现方法（从仓库根开始，使用上文 PATH、TMPDIR 和调试配置）：

```sh
set -eo pipefail
dest=$(mktemp -d "$TMPDIR/a01-clean-XXXXXXXX")
git ls-files -co --exclude-standard -z -- zeterm-nsh | tar -c --null -T - | tar -x -C "$dest"
cd "$dest/zeterm-nsh"
export CARGO_NET_OFFLINE=true
nsh check
nsh test
cargo build --locked --offline
```

检查通过，测试 7/7（4 Rust、3 UI），构建成功，合计 1335.627 秒。以隔离 HOME 和 XDG_DATA_HOME 运行该副本的 `target/debug/nsh-app-zeterm-nsh`，GTK Broadway 仅监听回环地址。打开真实 Shell，`cat sample; stty size` 显示 28 行 117 列，切换深色后 `echo active; exit 7` 正常。见[浅色](clean-light.png)、[深色](clean-dark.png)。该版本丢失分解重音，见 [A02 对照与修复](../A02/selection.md)。GTK 图形警告仍可复现。

当前工作区锁文件已变更，首次离线 NSH 检查缺少 miow 0.6.1，运行 `cargo fetch --locked` 补齐后检查及测试通过。首次报告 14 项，其中 Linux 进程回收测试的子进程被重复计数，实际为 9 Rust + 4 UI。上述独立基线不能替代 E03 最终版本的干净检出、安装和升级验证。

修复重复计数后，子进程输出由父测试捕获，必须有 100 次回收完成标志，失败时保留完整错误。离线 `nsh check && nsh test` 输出 `13 tests: 13 passed, 0 failed (10.9s)`，进程回收用例仅出现一次。`cargo clippy --locked --all-targets -- -D warnings` 与 `cargo fmt -- --check` 通过。

按用户后续指示，旧版图形测量和新旧对比不适用。旧程序已退出工作区，数据迁移与回滚仍须独立验证。

## 统一入口

删除旧入口前在隔离 HOME、XDG_CONFIG_HOME、XDG_DATA_HOME 中运行 `cargo test --locked --offline -j 3 --lib -p zeterm-core -p zeterm-storage`。核心 111 项通过，存储 47 项通过、1 项系统密钥链集成测试按原有标记忽略。未接触用户密钥链。

按用户要求删除旧界面和原启动层。独立于 UI 的连接管理、重连控制器及其测试迁入 zeterm-ssh；四个连接流测试迁入 zeterm-mock，两项数据库测试迁入 zeterm-storage。旧组件类型、全局初始化和绘制实现专用测试随入口退场。尚未移植的键位、鼠标、选区、字宽、主题、分屏、传输等行为用例可由清单的 Git blob 提取，例如 `git show e82791f:crates/zeterm/src/ui/terminal_view/key_mapping.rs`，按 B06、B09、C05、C06 验收。历史条目不计入新应用测试数。

当前使用根 Cargo.lock 和默认成员 zeterm-nsh；在根运行 `cargo run --locked`。上述独立构建命令仅描述先前基线，当前验证须检出完整工作区。CI 保留四个桌面构建目标和标签发布依赖关系，Linux 采用 GTK 4 开发库，产物为 zeterm 或 zeterm.exe。actionlint 本地通过，托管运行和保护规则未验证。

根工作区锁定 image 0.25.10（NSH 使用 LoopCount）、sha1 0.11.0（与 digest 0.11.3 兼容）。`cargo metadata` 返回唯一桌面程序 `zeterm-nsh/src/main.rs`，Cargo.lock 不含 GPUI 或 Git 依赖。根目录 `cargo build --locked` 后实际启动 `target/debug/zeterm`，检查[浅色 Shell 与中文](unified-light.png)、[深色退出码 7](unified-dark.png)。`nsh check -v` 无类型错误，`nsh test` 13/13；`cargo fmt --all -- --check`、`git diff --check`、`actionlint` 通过。旧版运行测量不再属于验收范围。

统一工作区最终锁文件下，隔离 HOME、XDG_CONFIG_HOME、XDG_DATA_HOME 运行 `cargo test --locked --workspace --no-fail-fast -j4`：353 passed、0 failed、33 ignored（21 项 SSH 集成用例、1 项系统密钥链测试、11 项文档用例）。NSH 报告包含同一组 9 项 Rust 应用测试，不能与工作区重复相加。

清理合并后暴露的 Clippy 诊断，`cargo clippy --workspace --locked -- -D warnings`、`cargo check --workspace --all-targets --locked` 及格式检查通过；再次运行全部工作区测试，353 通过、0 失败、33 忽略。

## 构建锁与缓存

Linux 2026-12-12：取消探针后，父进程已退出的 nsh run 仍带着 cargo build 和活跃的 rustc；lslocks 显示该 Cargo 持有应用 target/debug 的 .cargo-build-lock 和 .cargo-artifact-lock 写锁。同期的测试宿主及检查会在同目录排队。没有看到循环等待。确认 cwd、日志重定向和进程组后停止遗留探针，复核锁释放才清理。移除过期散列构建、旧应用 Release、增量目录及两份嵌套 target，工作盘可用 47 GiB → 78 GiB；另移除隔离副本和依赖调查临时目录约 4.1 GiB。保留根 Release、当前依赖、取证截图及 Git 历史。

Linux 入口见[开发说明](../../../../zeterm-nsh/README.md)。以隔离的占位子进程验证监督逻辑：第二个命令非零退出并显示第一个 PID；给入口发 TERM 后子进程退出并被回收；随后 nsh --version 成功。此检查只验证构建调度，不计入产品测试。

清理后根工作区串行复验：`cargo fmt --all -- --check`、`cargo check --workspace --all-targets --locked`、`cargo clippy --workspace --all-targets --locked -- -D warnings` 均通过；`cargo test --workspace --locked` 404 通过、0 失败、34 忽略。新增的忽略项为依赖 ssh-keygen 的 [RSA 回环](rsa.md)，已单独运行通过。连接历史时间戳测试改用调用前后的 Unix 秒范围校验，移除无效的 10 ms 等待。

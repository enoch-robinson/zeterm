# Zeterm 开发与发布

日常开发从 `main` 切短分支，通过 PR 合回 `main`。发布使用已经合入的提交和独立版本标签。普通推送、合并、手动运行 Build 都不会创建 Release。

## 日常开发

1. `git fetch origin`，从最新主线创建分支，例如 `git switch -c fix/quick-connect-width origin/main`。新增功能用 `feat/`，修复用 `fix/`，工程维护用 `chore/`，版本准备用 `release/`。已有分支接着开发，无需重写历史。
2. 按[应用指南](zeterm-nsh/README.md)安装 Rust 1.97+、rustfmt、Clippy、NSH CLI 0.9.0 和平台开发库。根目录 `cargo run --locked`。开发时先跑受影响模块，提交前从根目录执行 `bash scripts/verify.sh`（Windows 使用 Git Bash）。它串行运行格式、工作区全目标检查、测试、严格 Clippy、NSH check/test，首个失败即停止。不要同时在同一构建目录跑另一轮检查。
3. `git diff --check`，逐项暂存并检查 `git diff --cached`。一项变更一个提交，标题说明目的，如 `fix(ssh): 保持认证时取消按钮的位置`。测试数据使用隔离目录和合成凭据，截图、日志及产物不得包含真实凭据或会话流。
4. `git push -u origin HEAD` 后向 `main` 开 PR，说明行为变化、验证和回退。UI 变更按[质量门禁](docs/nsh/QUALITY.md)附明暗和最小窗口实图。涉及存储须给出兼容性与还原证据。检查通过、评审完成后合并，优先 squash 单一任务。

## 自动化检查

[Build 工作流](.github/workflows/build.yml)使用仓库锁文件。`Quality` 与本地共用脚本；Linux CI 下载固定版本的 NSH 并校验 SHA-256。

| 事件 | 检查对象 | 结果 |
|---|---|---|
| `feat/**`、`fix/**`、`chore/**`、`release/**`、`dev` 推送 | 分支提交 | Quality |
| 目标为 `main` 或 `master` 的 PR | GitHub 的 PR 合并候选 | Quality → 四目标 Release 构建 |
| `main`、`master` 推送或手动运行 | 当前提交或所选引用 | Quality → 四目标构建，产物保留 7 天 |
| `v*` 标签推送 | 标签指向的提交 | 校验版本与主线归属 → Quality → 四目标构建 → Release 草稿 |

构建目标为 Windows x64、Linux x64、macOS x64 和 macOS ARM64。任一前置任务失败，后续任务不执行。只有创建草稿的任务获得仓库内容写权限。构建成功不等于原生平台实机验收。

**管理员设置**：在 `main` 的 Ruleset 要求 PR 和 `Quality`、`Build - Windows x64`、`Build - Linux x64`、`Build - macOS x64`、`Build - macOS ARM64` 全部成功；限制 `v*` 标签创建到发布维护者，禁止更新和删除。工作流本身不能强制阻止直接合并或推送。首次启用前先确认检查名与托管结果。

## 准备版本

- 版本使用 `X.Y.Z` 或 `X.Y.Z-alpha.N`、`X.Y.Z-beta.N`、`X.Y.Z-rc.N`（N 从 1 开始）。修复递增补丁，兼容功能递增次版本，不兼容变更明确说明迁移。先在版本 PR 同步根 `Cargo.toml`、`zeterm-nsh/Cargo.toml`、`zeterm-nsh/nsh.json`，递增 `build`。用 `cargo check --workspace` 更新锁文件并审查差异。
- 执行 `python3 scripts/release_version.py v0.1.0`（Python 3.11+，替换为实际标签）和完整验证。PR 说明新增、修复、已知限制、升级与回退方式。合入后核对 `main` 的构建及目标 SHA。
- 仅在决定发布时，由维护者从干净工作区执行以下命令。首次使用新流程，应先合入工作流，再打标签；旧提交可能仍包含自动公开的旧流程。

```sh
git fetch origin --tags
git switch --detach origin/main
git log -1 --oneline
tag=v0.1.0-rc.1  # 替换为已合入的版本
python3 scripts/release_version.py "$tag" &&
git tag -a "$tag" -m "Zeterm $tag" &&
git push origin "refs/tags/$tag"
```

## 发布与回退

1. 在 Actions 核对标签、提交、四个构建和草稿。下载草稿中四个带版本号的压缩包及 `SHA256SUMS`，在空目录运行 `sha256sum -c SHA256SUMS`（macOS：`shasum -a 256 -c SHA256SUMS`）。校验和用于检测文件损坏，不替代代码签名。
2. 在对应平台解压、启动，验证本地终端、隔离保险库、回环 SSH 指纹核对与 SFTP。记录平台、签名/公证状态和已知限制；当前流水线输出二进制压缩包，不自动签名或公证。确认预发布标记、发行说明、迁移与回退步骤，再由维护者在 GitHub 手动公开。
3. 草稿不完整时先停止公开，核对失败步骤；同一 SHA 的基础设施失败可清理未公开草稿后重跑原工作流。代码问题用新 PR 和新版本，禁止移动已推送标签。已公开版本发现问题，标记受影响版本、指向上一可用版本并发修复版。涉及存储先备份，按[迁移与回退约束](docs/nsh/ARCHITECTURE.md)恢复兼容副本，禁止旧程序直接打开已升级的唯一数据。

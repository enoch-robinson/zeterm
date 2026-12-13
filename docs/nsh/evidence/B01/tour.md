# B01 · 首次使用与空工作台

2026-12-12，Linux GTK 4 / Broadway，NSH 0.9.0。调试二进制 SHA-256 `4e810d6bdb769906bb373098b6314c59c2042ea48b08f93fb1f65e96a8823194`。隔离 HOME、系统总线与本地数据，PTY 内运行合成探针。

```sh
cargo build --locked
python3 -B zeterm-nsh/tools/broadway_probe.py target/tour.json --tour --binary target/debug/zeterm
```

- [首次浅色引导](tour-intro.png) → 点击下一步、方向键返回再前进 → [快捷打开](tour-search.png) → 完成 → [本地工作区](tour-workspace.png)。未创建 PTY。页码原来随按钮个数移动，改为两侧等宽后保持居中。
- 切换深色，通过快捷打开搜索 welcome 重看，[第二步](tour-dark.png)直接打开本地保险库。确认 welcomeSeenV1 写入后重启，直接出现工作区。
- 800×568、200% 字体的[工作台](tour-large-workspace.png)及[独立引导](tour-large-vault.png)。首轮主操作在滚动区下方，现已缩小引导图形，工作区短窗收起装饰，五项操作均可见。Esc 退出；再次打开引导按 Ctrl+Shift+L [启动 PTY](tour-shell.png)，实测首个 x 键到达目标进程。
- 视觉检查：明暗主题主次文字可辨，标题与插画中轴对齐，按钮圆角与悬停底色沿用共用控件，页脚与内容分层，放大后说明换行且操作可达。插画静态，步骤切换直接更新。未测物理高 DPI、读屏、系统减少动态、按压逐帧和其他平台。

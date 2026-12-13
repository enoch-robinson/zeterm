# B01 · Pulse 多会话定位

2026-12-12 · Linux GTK Broadway，Release `0489dc117a14d3dd826b90ed6fc2315973d1eebf8095fba4e0c9cae3b66d0424`。NSH 49/49，含双标签、非连续 ID、减少动态下的选择与 Esc。实测使用四个独立 PTY，不依赖模拟会话。

```sh
cargo build --release --locked
python3 -B zeterm-nsh/tools/broadway_probe.py target/pulse.json --restore --binary target/release/zeterm
```

- 强制结束四窗后重启，[浅色 0/4](pulse2.dormant.png) 选中 3。点击第一行，[重新打开](pulse2.dormant-a.png) 已选中 1。Tab 三次、Enter 定位 3，此时 `/proc` 子进程列表仍为空。再按 Enter 才[启动 3](pulse2.selected.png)。
- [深色 800 点 4/4](pulse2.activity.png) 逐行显示状态与实际网格。按 4、2、1、3 的顺序在 Pulse 选中目标并发 `q`，探针逐个核对指定 PTY 的退出检查点：[3/4](pulse2.after-d.png)、[2/4](pulse2.after-b.png)、[1/4](pulse2.after-a.png)、[全部退出](pulse2.exited.png)。退出项保持原顺序，最终无子进程。
- [重启前](pulse2.old.png)和[重启后](pulse2.new.png)网格依次为 53×9、34×12、53×15、34×12，分隔树及选中项一致。[原始记录](pulse2.json)。
- 首次 Release 在[四窗已显示](pulse.old.png)后读取存储时，ID 列表断言失败，未保存当时的 ID，原因未确定。原探针只等待选中项提交，现让完整 ID 列表和选中项共同满足原 4 秒窗口，超时报告数量与选中项。复测通过；不保证强杀时尚未落盘的变化可恢复。

- 增加第三次启动验证 200% 字体：首次尝试在存储文件尚不存在时触发 StopIteration，现由同一个 4 秒窗口覆盖创建与更新。复测 800 点宽，[第四行键盘焦点](pulse2.large-focus.png) 与第三行当前项可区分，Enter 后[焦点移到第四窗的启动按钮](pulse2.large-selected.png)，已核对落盘选中项为 4 且没有子进程。

这里只覆盖本地会话。远程连接、传输、转发任务、实体设备读屏与其他桌面系统仍待验收。

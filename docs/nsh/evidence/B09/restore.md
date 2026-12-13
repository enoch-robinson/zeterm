# B09 · 重启恢复与切换停顿

2026-12-12，Linux GTK，Release `cae217e3b25cac05056acf83f9481423a37f99931688c0a454ac51405a2eefb3`。环境与[上次切换](switch.md)相同。所有进程使用临时 HOME 和合成数据。

## 实际重启

```sh
cargo build --locked --release
python3 -B zeterm-nsh/tools/broadway_probe.py target/restore.json --restore
python3 -B zeterm-nsh/tools/xvfb_switch.py target/trace.json --trace
python3 -B zeterm-nsh/tools/verify_broadway.py target/trace.json
```

建立四个 raw PTY，分别拖动整组左右比例和左侧上下比例，选中左下 C。确认 NSH Storage 已写出后强制结束应用进程，在同一 HOME 重新启动。检查选中项 3、标签顺序 1/2/3/4、分隔方向和三个比例 0.5996094 / 0.3983364 / 0.5 完全相同。启动后没有子进程，Enter 只启动 C，其余依次点击 A、B、D 启动。每个新 PTY 只能收到预期的小写、大写字符和 q；逐窗退出后检查无子进程。

原生标题栏初始宽度在恢复前后相差 16 点，故两次均拖至同一 800 点内容宽度再读尺寸，不用误差容忍。前后完全一致：左上 A 53×9，右上 B 34×12，左下 C 53×15，右下 D 34×12。

[布局与尺寸](restore.json) · [重启前](restore.old.png) · [恢复未连接](restore.waiting.png) · [Enter 只打开 C](restore.selected.png) · [重连后](restore.new.png) · [深色](restore.dark.png) · [退出](restore.exited.png)

快照 `localLayoutV1` 只含布局标识、选中项和分割树。拒绝未知字段、悬空引用、重复叶子、非法比例、超限输入（16 KiB、64 窗格、16 层切分）。坏数据回到欢迎页；载入时不回写。用户移除至单标签时移除快照。NSH 文件后端异步写入，测试未证明强杀瞬间尚未落盘的变化可恢复。首轮调试验收在最后 PTY 刚写出退出标记后立即关闭宿主，清理超时；增加末屏与子进程回收检查后调试及 Release 通过，原 5 秒退出门槛保留。未验证跨窗口、命名布局和远端恢复。

## X11 长尾

诊断设置 `NSH_FPS=hidden`，但 GTK 0.9.0 仍绘制右上角监视器（[复核](memfd.md)），每轮仍是 60 秒 / 100 次 / 62,914,593 字节；记录驱动命令耗时、轮询最大间隔、GTK 与引擎线程的 `/proc` 调度计数差。后续增加每超过 100 ms 采样一次两个线程等待点（GTK、NSH 顺序）。不读取会话内容。诊断运行不能替代无插桩的物理显示验收。

| 样本 | p95 ms | 最大 ms | 观察 |
|---|---:|---:|---|
| [初查](restore-trace.json) | 77.911 | 2451.478 | 第 91 次 GTK CPU 5.893 ms、可运行排队 0.008 ms，轮询间隔最大 2.297 ms；[日志](restore-trace.fps.txt)出现无帧窗口 |
| [线程 1](restore-engine.json) | 52.808 | 82.116 | 未超过 100 ms |
| [线程 2](restore-engine2.json) | 60.418 | 92.396 | 未超过 100 ms |
| 线程 3 | — | >3000 | 目标标记超时，中止，无完整统计；随后增加失败现场留存 |
| [线程 4](restore-engine4.json) | 50.417 | 1600.757 | 第 52 次切回流式端，前 15 次采样 GTK 均在 `do_get_write_access` |

第 52 次驱动 5.355 ms，轮询最大间隔 2.45 ms，GTK CPU 9.163 ms、可运行排队 0，NSH 引擎 CPU 43.333 ms、排队 0.01 ms。[帧日志](restore-engine4.fps.txt)的最差窗口 frame / layout / paint p95 分别为 30.20 / 15.75 / 30.07 ms。该次停顿主要表现为主线程阻塞，等待点指向文件系统写访问；没有采到具体文件或调用栈，不能归因于布局保存，也不能外推至上次 625 ms 的异常。NSH Storage 的文件写入由独立 nsh-storage 线程执行。下一步关联 GTK 线程慢系统调用、文件类别与时间范围。

## 工程验证

格式、全目标检查、严格 Clippy、工作区 375 通过 33 忽略、Release 构建、`nsh check && nsh test` 47/47 通过。含损坏快照拒绝、已移除分隔标识恢复、恢复后键盘切换及清除快照。

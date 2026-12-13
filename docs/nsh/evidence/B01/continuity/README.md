# 连续导航与双端下载恢复

Linux GTK Broadway，隔离目录与合成回环 SSH。导航外壳、标题和返回动作在管理页间保留，仅内容页按路由重新挂载，非首屏 120 ms 原位淡入。减少动态时直接显示。

Debug [双端下载](retry207.concurrent.png) → [Build 中断](retry207.offline.png) → [重新核对](retry207.reconnect-review.png) → [新会话](retry207.reconnected.png) → [Deploy 校验完成](retry207.recovered.png)。[深色恢复](retry208d.recovered.png) / [重开目录](retry208d.reopened-files.png)。两端文件同名但字节模式相反，先验证同时增长，再终止 Build 服务。重启后人工核对并重连，检查新窗格输入、Deploy 全量 4 MiB、原部分文件不变、认证次数 2/1。[浅色结果](retry207.json) / [深色含重列目录](retry208d.json)。不自动续写。

Release `737f8661fbbeec1b6987aff496b42ee2e7daed617aae632798c5d07556cef529`，三轮串行 `--spaces --fps` 均通过布局和输入断言。滚动窗口 frame p95 最差值分别 15.88、7.59、5.50 ms，峰值 64.14、24.15、18.57 ms。前两轮仍有窗口超过 144 Hz 的 6.94 ms，首轮 paint 峰值 37.43 ms；相对[原基线](../session-routing/README.md)波动加大，不能认定性能提升。虚拟时钟无法验收物理刷新率。

按[构建指南](../floating/README.md)准备 `probe` 后：

```sh
probe target/zeterm-tmp/pair.json --ssh target/release/examples/desktop_fixture target/release/examples/directory_fixture --concurrent-downloads
probe target/zeterm-tmp/rapid.json --rapid-spaces
python3 -B zeterm-nsh/tools/verify_broadway.py docs/nsh/evidence/B01/continuity/rate209-*.json
```

Release 明暗四组通过：[双端恢复](recovery210.json) / [深色恢复](recovery210d.json)，[新会话目录](recovery210.reopened-files.png) / [深色](recovery210d.reopened-files.png)；12 次连续切换后[浅色](rapid210.settled.png) / [深色](rapid210d.settled.png)，原布局与右下窗格输入回执通过。GTK 有帧计时和主题设置警告。

# B05 · 本地 PTY 输入反压与关闭

2026-12-12，Linux，portable-pty 0.9.0，真实 Unix PTY，临时子进程与合成数据。命令：

```sh
cargo test --locked --lib local::tests -- --nocapture
```

## 复现与结果

`close_interrupts_a_backpressured_writer` 先设 raw、关闭回显。子进程只读回一个字节并回传作握手，随后 8 秒不读。父端写入 1 MiB，收到握手后关闭，要求在 3 秒内收到 `Exited`。

- 失败：关闭原本与数据同队，`write_all` 被阻塞，3.02 秒超时。
- 失败：分拆写线程和退出通道后，`kill` 和 `wait` 已返回，阻塞写仍不能 `join`，3.01 秒超时。仅把关闭请求提到独立线程不够。
- 通过：Unix 采用非阻塞主端，在有待写数据且内核缓冲区满时才等待可写，每次最多 50 ms 后复查关闭状态。增强后的回归还会填满 128 项输入队列，分别显式关闭和丢弃最后一个会话句柄，两次均在超时前回收。这里模拟句柄释放，不等价于物理关闭应用进程。
- 通过：`backpressured_input_resumes_without_duplication_or_loss` 逐字节比对 1,048,577 字节往返，覆盖零字节和非 UTF-8 内容；`slow_consumer_gets_every_byte_before_exit` 再核对反向 1,048,592 字节顺序。其他用例检查交互关闭、自然退出码 7、退出前排空、100 次开关后 PID 消失和描述符 4 → 4。6/6 通过。

## 实现边界

`portable-pty` 负责分配、启动和 resize。Unix 的 `take_writer` 释放时也会写入换行和 EOT；改用从 `MasterPty::as_raw_fd()` 借用后立即复制的 CLOEXEC 描述符，保留原主端的所有权。`rustix` 1.1.3 已在锁文件中，通过 event 特性提供 `poll`，复用 `ioctl_fionbio`，MIT 或 Apache-2.0。读端空闲时无限期等待可读，处理 Linux 最后一个从端关闭的 EIO。写入成功只推进实际接受的字节数。读、写、进程控制分别阻塞在各自任务中，关闭不经过数据队列，不向新会话重放。

本轮比原来多一个输入线程，历史内存、CPU 与延迟数据不能直接外推。Windows 使用原 ConPTY 读写器与独立关闭通路，仍需验证阻塞写、句柄和子进程树；macOS 也未实测。未覆盖脱离终端且继承从端句柄的后代、终止信号拒绝、整机休眠及 8 小时压力。

## 新通路空闲资源复测

2026-12-12；Linux GTK Broadway，Release SHA-256 `42e67c896c8c6e73e55a6851418fd6dabba48e00b1695e767cc48aca0308a914`，早于图例和终端状态字形。独立启动隔离 `/bin/sh`，逐轮核验 PTY 为 144×40。预热 60 秒，之后每 5 秒采样，含首末各 61 点。数据顺序：经过秒数、应用累计 CPU 秒、应用 RSS MiB、Shell 累计 CPU 秒、Shell RSS MiB。复算脚本检查网格、样本数、计数器、时长和摘要。

| 轮 | 秒 | 应用峰值 MiB | Shell 峰值 MiB | 同时合计峰值 MiB |
|---|---:|---:|---:|---:|
| [1](idle-1.json) | 300.226 | 49.984 | 3.949 | 53.934 |
| [2](idle-2.json) | 300.208 | 63.234 | 4.180 | 67.414 |
| [3](idle-3.json) | 300.255 | 63.637 | 3.992 | 67.629 |

三轮 `/proc` 时钟计数均无增长，单核均值在该精度下为 0.000%。RSS 和 CPU 在此条件下符合预算。未纳入显示服务和采样工具，非物理 60 Hz 设备验收。复算命令：

```sh
python3 -B zeterm-nsh/tools/verify_broadway.py docs/nsh/evidence/B05/idle-*.json
```

## 额外从端句柄与显式关闭

Linux，2026-12-12。加入目录搜索后执行整套 NSH 测试，交互会话关闭超时一次（54/55）。在原测试中增加就绪、输出、退出分阶段诊断。另用 `close_does_not_wait_for_another_owner_of_the_slave` 稳定复现退不出的情况：真实 /bin/sh 报告 tty 后等输入，父进程打开同一 /dev/pts/N 并一直持有至收到退出事件。修复前等待显式关闭 3.04 s 后失败。该复现没有证明之前的偶发失败同源。

Unix 后台读取线程同时等待 PTY 和独立管道。子进程回收后释放管道写端，使阻塞在 poll 的读线程即使没有从端 EOF 也能返回；自然关闭仍在输出排空后发出 EOF。修复后 `cargo test --locked -p nsh-app-zeterm-nsh --lib local::tests -- --nocapture` 7/7，合计 5.60 s；100 个 Shell 均已回收，描述符 4 → 4。工作区 405 通过、34 忽略，NSH 56/56、GTK 启动通过。仅验证显式关闭时的额外句柄，不证明任意子进程树均已退出或 Windows 行为。

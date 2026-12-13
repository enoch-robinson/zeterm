# 五空间第二轮 · Linux GTK Release

2026-12-13，GTK Broadway，隔离 HOME、合成 PTY 和回环 SSH。Release SHA-256：`a5a989a471e3829c6810ffc01db1662a60c6e6256f7111a30912a74d8151f7f0`。

| 操作 | 浅色 | 深色 |
| --- | --- | --- |
| 品牌键打开首页 | [首页](float194.home.png) | [首页](float194d.home.png) |
| 资产键反馈 | [悬停](float194.hover.png) / [按下](float194.pressed.png) | [悬停](float194d.hover.png) / [按下](float194d.pressed.png) |
| 选择主机组 | [解锁提示](float194.groups.png) | [解锁提示](float194d.groups.png) |
| 设置中搜索 font | [全部](float194.preferences.png) / [结果](float194.filter.png) | [全部](float194d.preferences.png) / [结果](float194d.filter.png) |
| 无远端时浏览本机 | [文件](float194.files.png) | [文件](float194d.files.png) |
| Esc 后向右下窗格输入 x | [回执](float194.resumed.png) / [布局](float194.json) | [回执](float194d.resumed.png) / [布局](float194d.json) |

往返前后对比完整布局：左 1，右上 2、右下 3，选中 3。浅色初测全局颜色计数超时；改为检查右下窗格中精确的合成 PTY 回执色 `rgb(93, 0, 1)`，避免其他灰色表面干扰，两套主题通过。

[已连接主机](loop193.recent.png) → [选择会话](loop193.hub.png) → [双栏 SFTP](loop193.files.png)。服务端确认列出 `/work`，Esc 后原 SSH 接收输入并正常退出，仅认证一次，库密文未变，未写入 known_hosts。[结果](loop193.json)。

从仓库根复测：

```sh
cargo build --release --locked -p nsh-app-zeterm-nsh -p zeterm-storage -p zeterm-ssh --bin zeterm --example directory_fixture --example desktop_fixture
mkdir -p target/zeterm-tmp
probe() { python3 -B zeterm-nsh/tools/broadway_probe.py --binary target/release/zeterm "$@"; }
probe target/zeterm-tmp/light.json --spaces
probe target/zeterm-tmp/dark.json --spaces --dark
probe target/zeterm-tmp/loop.json --ssh target/release/examples/desktop_fixture target/release/examples/directory_fixture --space-files
```

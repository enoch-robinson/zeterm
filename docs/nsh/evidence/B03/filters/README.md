# 主机收藏、名称排序和精确标签

Linux GTK Broadway，1040×680，隔离 HOME，禁用系统密钥链，合成地址和凭据。2026-12-12。

## 一万条主机

用 `cargo run --locked -p zeterm-storage --example catalog_fixture -- target/catalog.age` 创建全新的合成库，然后执行 `python3 -B zeterm-nsh/tools/broadway_probe.py target/catalog.json --catalog target/catalog.age --binary target/debug/zeterm`。暗色轮次在临时偏好中增加 `"appearance":"dark"`。

- [初始](night36.all.png)为 00001–00004；[仅收藏](night36.favorites.png)出现 00010、00020、00030、00040；[名称降序](night36.descending.png)首条为 10000，下一条为 09990。虚拟行按主机 UUID 标识，排序基于名称和 UUID，同名不合并。
- 搜索 [#env_0001](light36.not-prefix.png) 不匹配前缀。补一个 0 后，[亮](light36.exact.png) / [暗](night36.exact.png)均只显示节点 00010。取消范围和排序后滚动、按 env_09999 普通检索，[打开的记录](light36.chosen.png)为 09999，地址、端口 2299 和标签一致。截图逐项核对，探针退出码本身不能证明可见结果。
- 16 点浮层、8 点控件、8 点工具间距，双行列表与 12 点辅助字，星形及排序箭头和文字居中。焦点环、悬停、选中和无匹配提示可见；未验按住状态、逐帧时长、减少动态、读屏和其他平台。离开目录再进入时筛选重置，跨页恢复选中和焦点待做。

## 加密编辑

Release `f574facfe1eab224380a2253ff997787f4f77ec682e129c0638b626e125e4c01`。键盘 Tab 到[星标，空格切换](hosts35.favorite.png)，重新认证保存 North。[#BLUE](hosts35.tag.png) 命中小写 blue。改名 South、切换深色、锁库并使用口令[重新打开](hosts35.reopened.png)，星标保留。未把收藏或标签写进偏好文件。

Release 再跑 --hosts 通过：`{"changes":3,"plaintext_marker":false}`。--catalog 同版复测确认收藏降序首条 10000、精确匹配 00010、滚动后选择 09999。

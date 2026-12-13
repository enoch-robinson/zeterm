# Assets · 主机多选与批量复核

Linux GTK Broadway，Debug 41230c8c59dc100f2280b9c496d0b529c4d4e14276b5c4663a0afa5d06500edb，临时目录、两台合成主机和加密保险库。

- [浅色多选](bulk238.selection.png) / [深色菜单](bulk238d.actions.png)：选择时收起连接，复用文件选择栏，选中只用底色和标记。对照两套主题检查标题、行对齐、按钮间距、圆角、文字、底色与禁用反馈；沿用共享按键、下拉动效，未逐帧测量。
- [收藏复核](bulk238.favorites.png)、[移动到 East](bulk238.move.png)。Build 端口从继承 West 变为继承 East，Deploy 的主机级端口保留，身份均变化。[返回](bulk238.returned.png)仍为两项；[筛选 Build](bulk238.filtered.png)清为 0/1，[全选](bulk238.one.png)仅选中 Build。复核未提交前检查密文不变。
- 清除筛选后全选，[添加 prod](bulk238d.tags.png)，输入合成口令后 Tab、Enter 提交。[更新结果](bulk238d.saved.png)为两台均包含 ci、prod。用 directory_fixture --verify-batch 重新解锁检查组、身份、原凭据、收藏和私密备注。两台均未发起认证。见[浅色结果](bulk238.json)、[深色结果](bulk238d.json)。
- 复现：用本次构建的 directory_fixture，运行 broadway_probe.py --ssh target/release/examples/desktop_fixture target/debug/examples/directory_fixture --batch-hosts，深色加 --dark。
- 核心实体测试 entities::catalog 3 项通过，覆盖标签数量超限不部分写入、无效目标、重复添加、移除、收藏、移动与显式端口保留。移动与收藏在界面复核，实际写库回读针对标签添加。
- [800 点窗口](bulk239.narrow.png)移动复核时生效来源换行，长列表可[内部滚动](bulk239.scroll.png)。此尺寸未验证最终提交。

# 标签关闭与后台查找

2026-12-13 · Linux GTK 4 Broadway，临时用户目录、合成 PTY。以下命令从仓库根执行，另换输出名加 `--dark` 验证明暗。

- `python3 -B zeterm-nsh/tools/broadway_probe.py target/zeterm-tmp/close.json --tab-close --binary target/debug/zeterm`。Debug `a8b537c310248f1f5f2659d1fbed07760199e4ac9edf60588ebe3970fcdf9bbc`。三窗中[悬停第二项](close157.hover.png)，名称无位移，[点击关闭](close157.confirm.png)后 Esc 取消，核对三窗原比例。再用[中键确认](close157d.middle.png)，[第三项接收焦点](close157d.removed.png)，右侧占满原来的两窗区域。快捷打开搜索 reopen，[新编号 4 等待启动](close157.reopened.png)，顺序 1、4、3，分隔线与剩余叶节点不变。
- `python3 -B zeterm-nsh/tools/broadway_probe.py target/zeterm-tmp/find.json --find --binary target/debug/zeterm`。Debug `28e6b0c6465608a4da884b3554cf55443c0ccca26aa09fd45bd1cebd6d0f9af8`。相隔 241 行的两处输出，[默认匹配一处](search161.exact.png)，[忽略大小写两处](search161d.case.png)，[正则首项](search161d.regex.png)与[下一处](search161.next.png)；[无效查询](search161.invalid.png)停用导航，[修正后恢复](search161d.recovered.png)。Esc 后输入 x，[返回实时输出](search161d.resumed.png)，原 PTY 收到预期字节。安全粘贴回归通过。

图标、字重、间距、对齐和圆角按明暗实图查看，选中使用底面，键盘焦点独立。预览仅证明已采集的交互状态；未按硬件帧率验收过渡效果。持续输出仍需短暂停顿供查找刷新，未实现跨行。

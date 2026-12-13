# 标签命名、固定与组内重排

2026-12-13 · Linux GTK 4 Broadway，临时用户目录、合成 PTY，Debug SHA-256 `0eeae32138b34cb4dae8450d6742d6b62d80ebd47d1c28df1ad684dafe050083`。

1. 右分屏、下分屏后，从快捷打开重命名第三项为 Build logs：[浅色](life143.editing.png) / [深色](life143d.editing.png)。
2. [固定](life143d.pinned.png) 后顺序 3、1、2。尝试[越过分组边界](life143d.blocked.png)，标签保持在左侧，布局未变。
3. 取消固定，向右[拖动](life143.moving.png)长标签，短标签向左让位。[释放](life143.reordered.png)后顺序为 1、3、2；[快照](life143.json)中选中项仍为 3，两个分隔标识、方向、比例和叶节点均未变。截图仅验证交互状态，不代表物理显示器的帧率。

在仓库根执行，深色另加 `--dark` 并使用独立输出文件：

```sh
python3 -B zeterm-nsh/tools/broadway_probe.py target/zeterm-tmp/lifecycle.json --tab-lifecycle --binary target/debug/zeterm
```

追加验证 · Debug `f8a1c181eee58e6401529e274dd59ef68cc5ec827ecc3c9b9fbd14630eed3091`：GTK 编辑输入框默认先失焦，现由弹窗处理 Escape。改为 Draft 后[一次 Esc 取消](cancel146.cancel.png)，保留 Build logs；再次编辑，Ctrl+A、退格、Enter [恢复默认名](cancel146.reset.png)，等待完整快照确认 names 已移除。

# B03 · 分组与身份的加密往返

2026-12-12，Linux GTK 4 / Broadway、NSH 0.9.0，1040×680，100% 字体，Release SHA-256 `8da791ac6ba635c989395976b60876cb1bf86b79a533eaf83f2934366ca05702`。隔离 HOME 与数据目录，禁用系统密钥链。仅使用合成凭据和 .invalid 地址。

```sh
cargo build --release --locked
cargo build --locked --release -p zeterm-storage --example directory_fixture
python3 -B zeterm-nsh/tools/broadway_probe.py target/directory.json --directory target/release/examples/directory_fixture --binary target/release/zeterm
```

- 通过：[选择父组](directory-parents.png)，选自身时[拒绝循环](directory-cycle.png)，原文件未变。Lab 从 East 移到 West，保存前[预览](directory-preview.png)准确列出 Build 的 2201 → 2222、Reader → Writer 和各自来源。[保存后](directory-moved.png)列表显示新父组。
- 通过：快捷打开管理身份，[认证方式](directory-auth.png)可见 Agent、新密码和已有凭据引用。首次探针点击在输入框边缘，实际保存为 Agent，独立解密校验拒绝该结果。改用输入框中心后[两个字段均掩码](directory-submit-identity.png)，验证 Operator 的新密码独立于原凭据。Writer 有[组引用](directory-references.png)，无移除入口。
- 通过：手动锁定、切换深色、通过快捷打开重新解锁进入[主机列表](directory-reopened.png)。[继承状态](directory-effective.png)与移动预览相同。使用方向键、Enter [仅覆盖身份](directory-override.png)后保存；[Operator 详情](directory-credential.png)显示直接引用 Build。独立进程再次解密，核对身份来自主机、端口仍来自 West，标签、收藏、私人备注、原密码保持。结果 `{"changes":3,"reopened":true,"plaintext_marker":false}`，四份密文及诊断日志未命中五项合成标记。
- 视觉检查：亮暗文字、输入框圆角与焦点环清晰，列表次行按父级或认证方式排列。首版凭据 UUID 末尾被截断，改为短引用前置、补上关联名称，碰撞时保留完整 UUID。选择菜单用原生焦点高亮，切页和预览即时反馈，长表单可滚动。未测本轮 200% 字体、读屏、减少动态、逐帧按压、其他平台、批量移动性能与所有删除分支。

工作区初次集成测试 392 通过、33 忽略；列表优化后严格 Clippy、Release、nsh check 与 nsh test 51/51 通过。此处只验证资产和凭据关联，不代表真实远程认证。

另以 `nsh run --target linux` 在隔离 Broadway 运行开发宿主，关闭引导后快捷打开 manage groups，[锁定时提示目标](directory-cli.png)。首次探针等待 canvas 超时；改为实际宿主 div 后通过。GTK 报重复提交帧时间的警告，未测物理显示时序。

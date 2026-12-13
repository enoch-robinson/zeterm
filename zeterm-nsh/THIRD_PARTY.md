# 第三方代码

`src/ui/terminal/mod.rs` 与 `keys.rs` 源自 [Longbridge NSH](https://github.com/longbridge/nsh) 发布的 nsh-base 0.9.0（src/term/mod.rs、keys.rs），遵循 [Apache License 2.0](LICENSE-APACHE)。本地适配保留原生虚拟列表、输入与按键处理，使用应用网格、字素布局、语义终端色板、粘贴授权和合帧刷新。升级 NSH 时核对输入、焦点、复制及渲染差异。若上游开放字素布局和帧合并接口，优先切回原生封装。

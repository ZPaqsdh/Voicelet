# voicelet-native（历史实验，已排除构建）

这里保存 ADR-005 终止前的原生 UI 实验：gallery/settings/window 与旧 native bin。它们不再属于 workspace（根 `Cargo.toml` 的 `workspace.exclude`），不参与 `cargo build/test --workspace`，也不随主程序发布。

- 共享的 `render/theme/text/draw` 已迁到 `crates/voicelet-ui/`；安装器 UI 也使用该 crate。
- 本目录文件是历史快照，可能引用旧路径/旧类型，不保证可单独编译；需要研究时再按 `crates/voicelet-ui` 的接口修正。
- 产品界面仍以 `app/ui/index.html` 为准；不要运行 `verify/build-app.js`。

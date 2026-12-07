# Contributing

谢谢愿意帮 Voicelet 试错。测试期最需要的是真实使用反馈，不急着堆功能。

## 报问题

开 Issue 时写这几样：

- Voicelet 版本（关于页能看到）。
- Windows 版本，是否用 SayAll / VB-Cable。
- 复现步骤，越短越好。
- 实际结果和预期结果。
- 相关日志或截图。**不要贴个人音频、聊天记录、带用户名的路径。**

崩溃、上屏失败、模型下载失败、安装/卸载失败优先处理。

## 提功能

先说使用场景：你平时怎么用语音输入，哪一步卡住，现有做法为什么不行。不要先写一大段方案；场景对上了再讨论实现。

## 提 PR

- 一个 PR 只做一件事；顺手重构请单独提。
- 先跑 `cargo fmt --check` 和 `cargo test --workspace`。
- 改了行为就补测试或复现步骤；没有验证的“应该可以”不算。
- 不提交模型、exe、dll、安装包、截图、日志、个人配置。
- 可以用 AI 辅助写代码，但你得自己读懂、跑过、对结果负责；不接受未经审查的批量生成内容。
- 提交即表示同意以 Apache-2.0 授权你的贡献。

## 本地开发

```sh
cargo build --release -p voicelet
cargo test --workspace
```

运行需要把 `app\ui`、`app\runtime`、`WebView2Loader.dll` 放到 exe 同级。打包用：

```powershell
.\packaging\build.ps1 -Repo ZPaqsdh/Voicelet -Tag v0.2.0-beta.1 -Channel beta
```

## 发布

发布由维护者做：改 CHANGELOG、打 tag、构建三资产、校验 SHA256、发 Release。外部 PR 合并前需要先过测试和许可证检查。

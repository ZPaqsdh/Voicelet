# Voicelet 文档索引

公开仓库只保留开发源码、UI、构建/测试脚本和必要说明；完整开发跟踪、证据截图与设计草稿留在项目本地，不入库。

| 文档 | 管什么 | 入口 |
|---|---|---|
| 项目 README | 是什么 / 功能 / 下载 / 词库与 DLC 入口 | [`../README.md`](../README.md) |
| 更新日志 | 各版本对用户的变更 | [`../CHANGELOG.md`](../CHANGELOG.md) |
| 打包与发布 | 本地构建、三资产、签名与上传 | [`../packaging/README.md`](../packaging/README.md) |
| 发布规范与流程 | 版本号 / tag / 标题 / 固定 6 件资产 / 9 步发布 | [`release/release-process.md`](release/release-process.md) |
| Release notes 模板 | 每次发版文案模板 | [`../packaging/release-notes-template.md`](../packaging/release-notes-template.md) |
| P8 Gate 4 清单 | 发布前实机/VM/UAC/签名逐项签字 | [`release/p8-gate4-checklist.md`](release/p8-gate4-checklist.md) |
| 安装包说明 | 随包 README.txt | [`README.txt`](README.txt) |
| 本地词库 | 词包下载、格式与模板（独立仓库） | https://github.com/ZPaqsdh/Voicelet-packs |
| DLC 增强包 | 后续可选增强包入口（独立仓库） | https://github.com/ZPaqsdh/Voicelet-dlc |

## 仓库边界

- **主仓库**：`src/`、`crates/`、`app/ui/`、`assets/icon/`、`packaging/`、`verify/`、`.github/` 等源码与构建测试脚本；运行时二进制由 `packaging/fetch-runtime.ps1` 下载，不提交。
- **`packs/` 子模块**：内置与可下载词包（[Voicelet-packs](https://github.com/ZPaqsdh/Voicelet-packs)）。
- **`dlc/` 子模块**：后续 DLC 增强包骨架（[Voicelet-dlc](https://github.com/ZPaqsdh/Voicelet-dlc)）。
- 证据/截图、原型、实验、计划、内部跟踪文档不进入公开仓库。

# Voicelet 文档索引

公开仓库只保留开发源码、UI、构建/测试脚本和必要说明；完整开发跟踪、证据截图与设计草稿留在项目本地，不入库。

| 文档 | 管什么 | 入口 |
|---|---|---|
| 项目 README | 是什么 / 功能 / 下载 / 词库与 DLC 入口 | [`../README.md`](../README.md) |
| 软件说明与开发路线图 | 软件是什么、前端/后端是什么、第 1–8 步做了什么/完成没、最终成品、维护与可持续发展 | [`软件说明与开发路线图.md`](软件说明与开发路线图.md) |
| 缺陷台账（按状态分表） | **未处理 2 条** 看 [`../BUG记录表.md`](../BUG记录表.md)；**已处理 123 条** 归档 [`../BUG记录/已处理.md`](../BUG记录/已处理.md) | [`../BUG记录表.md`](../BUG记录表.md) |
| 测试验收（录屏实测） | 唯一验收方式：像用户一样真实操作并全程录屏；目录与操作记录规则 | [`../操作规范.md`](../操作规范.md) §六/§十四 · [`evidence/录屏实测/README.md`](evidence/录屏实测/README.md) |
| 质量闭环（发版五关/回归脚本） | 发版五关、反馈闭环、质量日报命令与指标、回归脚本清单 | [`quality/README.md`](quality/README.md) |
| 模型接入与 GPU | ModelSpec 能力位、当前 GPU 覆盖、新模型准入门槛与未完成项 | [`模型接入与GPU.md`](模型接入与GPU.md) |
| 后续计划表（2026-12-31） | S1 解耦 → S2 更新功能 → S3 扩展接口 → S4 大版本发布，含验收与挂账 | [`plans/2026-12-31-follow-up-plan.md`](plans/2026-12-31-follow-up-plan.md) |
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

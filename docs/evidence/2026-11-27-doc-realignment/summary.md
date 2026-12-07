# 开发版优先 · 记录与定序

> 日期：2026-11-27 ｜ 性质：**文档定序，不改产品代码**。

## 做了什么

- 新建 ADR-012：开发版/首启优先，发布工程延期；顺序冻结为 开发版收口 → 全功能测试 → Beta → 发布 → 反馈/PR 循环。
- 新建 `docs/architecture/voicelet-shipping/installer-deferred-design.md`：记录三产物、原生安装器 UI、默认路径未决、三根/UDF、版本模块、快捷方式/自启、公开 GitHub/Apache-2.0、用户环境清单；明确“不是计划、不是进度、不是第二路线图”。
- `项目跟踪.md`：新增唯一推进表（顺序/阶段/里程碑/启动条件/完成判据/状态/证据）、M11–M15、T36–T47、R15–R18、ADR-012 行与新交接。
- 同步 `CHANGELOG.md`、`README.md`、`AGENTS.md`、`操作规范.md`、`docs/README.md`、`docs/evidence/README.md`。
- `BUG记录表.md` 登记 BUG-076–080：首启可跳过、未证明文字落框、“进度自动保存”未实现、缺环境预检、热键无冲突拒绝。

## 验证

- `node verify/doc-check.js`：**PASS**，`links=166 adr=1 deferred=1 table=项目跟踪.md tableCount=1`；覆盖相对链接、占位符、唯一推进表、ADR 五段、延期设计必填议题、证据索引。
- `git diff --check`：exit 0（仅有 Git 的 LF→CRLF 提示）。
- 输出见 `doc-check.txt`、`git-diff-check.txt`。

## 边界

- 未安装器、未打包、未拆分程序/数据根、未改 `app/`/`src/`/`config.json`。
- 发布工程按 ADR-012 延期；默认安装路径、安装范围、Beta 版本号、模型许可仍未决。

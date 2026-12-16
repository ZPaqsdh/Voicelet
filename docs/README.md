# Voicelet 文档索引

> 这里只做导航与归属，不复制正文。项目根的五件套仍是唯一真源。

## 当前有效文档

| 文档 | 管什么 | 入口 |
|---|---|---|
| `README.md`（项目根） | 是什么 / 怎么装 / 怎么用 / 目录结构 | [`../README.md`](../README.md) |
| `项目跟踪.md`（项目根） | 里程碑、任务、风险、下一步 | [`../项目跟踪.md`](../项目跟踪.md) |
| `BUG记录表.md`（项目根） | 缺陷台账，一 bug 一条 | [`../BUG记录表.md`](../BUG记录表.md) |
| `操作规范.md`（项目根） | 目录归属、提交/版本、验收、红线 | [`../操作规范.md`](../操作规范.md) |
| `CHANGELOG.md`（项目根） | 对使用者的版本变更 | [`../CHANGELOG.md`](../CHANGELOG.md) |
| `AGENTS.md`（项目根） | Agent 入口指针 | [`../AGENTS.md`](../AGENTS.md) |
| `开发目标.md` | 产品/工程目标单源 | [`开发目标.md`](开发目标.md) |
| `架构/发布结构` | 目标态：仓库、流水线、发布物、运行时 | [`architecture/voicelet-shipping/README.md`](architecture/voicelet-shipping/README.md) |
| `延期发布设计` | 安装器/三产物/默认路径/三根的用户环境输入（设计输入，不是进度/计划） | [`architecture/voicelet-shipping/installer-deferred-design.md`](architecture/voicelet-shipping/installer-deferred-design.md) |
| `ADR` | 决策记录（不可改不可删） | [`adr/`](adr/) |
| `品牌` | 命名评估、图标实验 | [`brand/`](brand/) |
| `桌面浮层记录` | 语音条/预览框的需求与落地结果 | [`桌面浮层-语音条与打字窗-待改记录.md`](桌面浮层-语音条与打字窗-待改记录.md) |
| `GPU 草案` | CUDA 后续方案（未实现） | [`GPU方案-draft.md`](GPU方案-draft.md) |
| `AI 纠错研究` | 路线/数据/评估/交互，研究不实现 | [`research/ai-correction.md`](research/ai-correction.md) |
| `已知问题与根因` | 已修/未决问题的根因、修复与防回归索引；不是第二本 BUG 表 | [`03-研究/已知问题与根因.md`](03-研究/已知问题与根因.md) |
| `P8 Gate 4 清单` | 发布前实机/VM/UAC/签名逐项签字 | [`release/p8-gate4-checklist.md`](release/p8-gate4-checklist.md) |
| `发布规范与模板` | 发版口径、tag/标题、固定 6 件资产、发布步骤与校验；Release notes 模板 | [`release/release-process.md`](release/release-process.md) · [`模板`](../packaging/release-notes-template.md) |
| `证据` | 截图/日志/录屏与复跑记录 | [`evidence/README.md`](evidence/README.md) |
| `历史/归档` | 已终止或不再维护的材料 | [`archive/README.md`](archive/README.md) |

## 归属规则

- 进度只写 `项目跟踪.md`；缺陷只写 `BUG记录表.md`；规矩只写 `操作规范.md`；变更只写 `CHANGELOG.md`。延期设计输入只写架构文档，不算进度。
- 结构图/架构说明写 `docs/architecture/`；决策写 `docs/adr/`；证据写 `docs/evidence/<日期>-<slug>/`；一次性调试图写 `_tmp/`。
- 历史材料不删除，统一在 `docs/archive/README.md` 登记，原路径尽量保持不变，避免旧链接断掉。
- 文档里引用证据一律写项目内相对路径，不写公共中转目录或绝对路径。

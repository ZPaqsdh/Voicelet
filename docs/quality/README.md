# 质量闭环（可持续好用，而不是时好时坏）

> 2026-12-21 建立。把「用户说好用」拆成每次发版都能复算的门，不靠记忆。

## 发版五关（缺一关不发）

1. **G0**：`powershell -ExecutionPolicy Bypass -File verify/run-all.ps1` → `RUN_ALL_PASS`（cargo fmt/test、doc-check、app-integrity、version-consistency、`clippy --all-targets -- -D warnings`）。
2. **GUI 回归**（`run-all.ps1 -Gui`）：`settings-layout-check`（switch-row 中轴≤1.1px、320px 无横滚）、`ui-copy-budget`（说明字≤500，基线 1139）、`regression/blur-threshold`（模糊阈值/停字清）。
3. **模型动作跑基线**：`verify/model-bench.ps1` 打印 final 延迟、首字、stop→paste；有模型改动另跑验收夹具（当前日志基线非 WER）。
4. **真实录屏验收**：像用户一样本机操作并全程录屏，存 `docs/evidence/录屏实测/<日期>-<主题>/`，写 `操作记录.md`。没有录屏不算通过。
5. **记录**：`CHANGELOG.md`、`项目跟踪.md`、`BUG记录表.md`（未处理/已处理）、`docs/evidence/README.md` 同步。

## 每个用户反馈的固定闭环

`登记 BUG` → `复现证据`（日志/截图/录屏）→ `定位根因` → `修复` → `同场景复验` → `把复验写成 verify/regression/ 常驻脚本并接入门禁`。
**同一个问题第二次没根治：停止打补丁，先做根因复盘**；禁止第三次同法硬试。

## 每天/发版前可复算指标

`powershell -ExecutionPolicy Bypass -File verify/quality-report.ps1`（读本次进程启动后的日志）：

- 首字 p50/p90、stop→paste p50/p90
- delivered ok/err、松开确认到期次数、假 UP 保护次数、纠错总量、词包来源命中数
- utterance error 数

连续两版指标变差（首字 p90 或 stop→paste p90 上升 >20% 或失败数上升）→ 不得发布，先查回归。

## 回归脚本清单（每次改动都跑）

| 脚本 | 护住的行为 |
|---|---|
| `verify/regression/blur-threshold.js` | BUG-121：只数字母/数字/汉字（标点不算），>5 字才模糊，≤5 不糊，停字 500ms 清模糊，终稿无模糊 |
| `verify/settings-layout-check.js` | 5 个 switch-row：label/track/说明中线差 ≤1.1px；320px 无横向滚动 |
| `verify/ui-copy-budget.js` | 设置页可见解释字数 ≤500（原 1139）；只留必要标签 |

## 约定

- 新修一个 BUG → 视为新增一条回归义务：把它写进 `verify/regression/`（可复跑、无外网、不依赖手工）。
- 无证据不写「已修」；未验证项必须在交付里列出来。
- 文字处理与纠错策略的规则改动另开专题评审，不在本流程里顺手改。

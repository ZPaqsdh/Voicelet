### 保留 WebView2 界面，停止原生 UI 复刻

Status: accepted (supersedes ADR-004)

Date: 2026-11-22

Context: ADR-004 选择了原生 Direct2D/DirectWrite 复刻，并按 B1–B6 推进。B1 原生地基与 B2 文本/输入通过了自测，但 B3 组件画廊被用户否决；随后尝试按原版设置页做纯原生 1:1，发现 DWrite 与 WebView/Skia 的字形光栅、1px 基线和大量布局细节无法在可接受时间内做到真正 1:1。用户明确表示：「不用复刻了，还是用原来的方案把那个问题给我修好。复刻出来的啥也不是。」因此终止原生 UI 迁移。

Decision:
1. 产品界面继续使用现有 WebView2 + 本地 HTML/CSS/JS（`app/ui/index.html`）；Rust 仍是独立 exe、托盘、热键、录音/识别/上屏后端。
2. 停止原生 UI 的 B4/B5/B6 与 1:1 复刻；B1/B2 原生代码保留为历史实验，不作为交付路径，不再新增功能。
3. 原 WebView 主窗去掉 24px 透明边距、12px 圆角与外阴影：`body padding:0`、`.app 100vh`、`box-shadow:none`，修复“全屏不是全屏/空一段/阴影太浓”（BUG-041）。WebView 版保持 1180×820；最大化铺满屏幕，任务栏按 Windows 规则保留。
4. `verify/build-app.js` 的布局 override 同步，后续重建不会回退。

Consequences: 交付回到已验证的 UI，视觉与交互保持原版；不再承担原生自绘的字体/控件/无障碍/多屏长期成本。代价：仍依赖 WebView2 Runtime（安装器/回退策略保留）；原生 UI 实验代码会留在仓库中但不受支持。证据与决策更新在 `项目跟踪.md`、`BUG记录表.md` BUG-041、`docs/evidence/2026-11-22-webview-fullwindow/`。

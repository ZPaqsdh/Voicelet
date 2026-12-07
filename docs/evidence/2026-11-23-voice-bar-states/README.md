# MiniVoco 语音条完整状态网页样板（2026-11-23）

用户确认的流程：

1. 正常录音：150×30 胶囊，实时波形 + 计时；
2. 停止录音、准备处理：胶囊缩成 30×30 圆圈；
3. 圆圈转圈，覆盖识别 + 文字输入全过程；
4. 输入完成：转圈变勾（Face ID 风格），停留；
5. 勾淡出/缩小，语音条消失；
6. 旧的 busy/ok 文字胶囊不显示；
7. 错误态：红色圆圈 + 错误图标，不显示文字；
8. 本轮只做语音条，不包含打字窗/文字预览/两者互斥；互斥规则仍在 `docs/桌面浮层-语音条与打字窗-待改记录.md`。

## 打开

```text
F:\MiniVoco\prototype-html\voice-bar-states.html
```

单文件、内联 CSS/JS/SVG、无依赖、无外链，直接 Chrome/Edge `file://` 打开。旧实验台 `desktop-surfaces-lab.html` 未改。

## 状态机

`hidden → rec → processing → success/error → exiting → hidden`

- processing 用 deadline rAF，覆盖 ASR + 打字整段；不是逐字 timeout。
- 所有触发共享 epoch 守卫；快速点击/重置/失败会取消旧 rAF/定时器。
- 成功和失败都可以直接触发；处理中失败在 600ms 后进入错误。
- 错误场景：无声音 2000 / 设备错误 2600 / 没听清 2800ms；勾默认停留 1000ms；退出默认 180ms。
- 退出后窗口隐藏；点击语音条停止录音也会直接进入 processing。

## 默认参数

| 项 | 默认 |
|---|---:|
| 窗口 / 胶囊 | 158×38 / 150×30 |
| 胶囊底距任务栏 | 8px |
| 圆 | 30×30 |
| 形变 / 曲线 | 200ms / spring |
| Spinner | 16px / stroke 2.4 / 1s linear |
| 实时采样 | **17（粗柱）**；34 细柱可一键切换 |
| 条带高 / 静态柱 / 间距 | 24 / 14 / 2.5 |
| 计时字号 / 圆角 | 9.5 / 999 |
| 勾 | 15px / #16a34a / 180ms draw |
| 勾停留 / 退出 | 1000ms / 180ms fade+scale |
| 错误 | 实心 #dc2626 + 叉叉 X / 2000ms |
| ASR / 打字 / 停顿 | 700ms / 18ms / 240·90ms |
| 文本 | 这是测试，MiniVoco 2.0 已就绪。 |

- **24px 条带不裁切**：胶囊 30px − 2px 边框 = 内高 28px，24px 实时 canvas 上下各约 2px 余量，实测 `clip=0`。此前按 padding content 22px 估算的“裁 1px”已修正。
- **静态柱在新流程中不可见**（非录音态都是圆圈）；右侧“静态参考”只作参数对照。14 根 / 2.5 gap / 87px 区域实测第一根 **3.89px**。
- **实时 17 粗柱**实测画出的柱宽 **3.92px**；切 34 细柱为 **1.36px**。匹配静态柱宽约需 17 根。
- 用户浏览器原实时采样是 34；样板按用户选择提供 34/17 两档，默认 17 粗柱。
- **2026-11-23 已按用户要求改默认**：错误图标默认 **叉叉（X）**，不用感叹号；感叹号保留为可选对比项。等用户看效果确认定稿。

## 实测

`measurements.json` + `timings.json`（Chrome CDP，100% 浏览器缩放）：

- rec：窗口 158×38、形态 150×30、gap 8.0、中心漂移 0。
- processing/success/error：形态 30×30、gap 8.0、中心漂移 0。
- 1x/2x：158×38 / 150×30 / gap 8 / baseline PASS 一致。
- 时间线：ASR 742 + 输入 393 + 停顿 570 = **1705ms**；clip = 802ms；手动 = 1600ms。
- 成功流程：processing 1723ms、hold 1008ms、exit 192ms、total 2923ms（与配置差 ≤50ms）。
- 错误流程：hold 2018ms、exit 174ms、total 2191ms。
- 完整成功/失败流程最终 hidden；10 次混合快速触发最终 hidden，无残留 spinner。
- 减少动态：spinner `animation:none`、shell transition `0s`、流程仍完成。
- 初始隐藏 localStorage：开启后刷新 hidden；清除后刷新 rec。
- 控件验证：圆角 20px、录音底 `rgb(255,228,230)`、错误场景没听清 2800ms、成功淡绿底勾选均生效。
- 1440 页面无横向溢出，舞台 1x 无横向滚动；320 页面 305/305 无溢出，舞台内部滚动。
- `performance` 资源 0，console 无错误；旧实验台/生产文件未改。

## 截图

- `rec.png` / `processing.png` / `success.png` / `error.png` / `midpoint.png` / `hidden.png`：1x 全舞台；
- `clean-rec/processing/success/error.png`：关闭测量线的实际视觉；
- `processing-2x.png` / `success-2x.png` / `bar-2x.png`：2x 局部；
- `error-soft-x.png`：浅红底 + 叉；
- `reduced.png`；
- `viewport-1440.png` / `viewport-320.png` / `viewport-320-inspector.png`；
- `capsule-controls.png`：胶囊/波形参数、静态参考、颜色、实时 17/34。

## Rare UI 查证

- Rare UI 注册表**没有独立 spinner/loader 组件**。
- 最接近：`ai-status` 的 loader spin/check、`toast` 的 promise loader→check、`delete-button` 的图标变勾。
- loader 路径 `M21 12a9 9 0 1 1-6.219-8.56`，check `M20 6 9 17l-5-5`，`.spin` 1s linear。
- MiniVoco 不是 React + Tailwind + shadcn，不能直接引用组件源码；样板按同款视觉手绘，未换库。

## 边界

- 浏览器不能验证 `WS_EX_NOACTIVATE`、置顶、跳过任务栏/Alt+Tab、真实不抢焦点、DWM 阴影、WebView2 透明合成、每显示器 DPI。
- 窗口固定 158×38；圆最大 30px 才保持 4px 阴影 gutter。32–34px 会压缩阴影留白并给警告。
- 固定窗口缩成 30px 圆后，左右各约 64px 是透明点击死区；生产 1:1 需要 `WS_EX_TRANSPARENT`/`WM_NCHITTEST → HTTRANSPARENT`，样板只画命中区提示。
- 静态柱在新流程中不可见；静态参考仅用于对照。
- 本轮不包含打字窗、文字预览、两者互斥；不修改 `src/bar.rs`、`src/main.rs`、`app/` 或生产 exe。
- 样板是后续 1:1 的唯一视觉/时序基准；定稿后按导出的 JSON 改软件。

## 文件

- 样板：`F:\MiniVoco\prototype-html\voice-bar-states.html`
- SHA-256：`1ca4279a9d0350cacae120ba181f6248ec1d06135e8f47793f21f2b2f3a00c48`
- 旧实验台：`F:\MiniVoco\prototype-html\desktop-surfaces-lab.html`（未改）
- 需求记录：`F:\MiniVoco\docs\桌面浮层-语音条与打字窗-待改记录.md`

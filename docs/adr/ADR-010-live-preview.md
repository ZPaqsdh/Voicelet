# ADR-010 · 剪贴板模式的实时流式预览框（第一版）

- 日期：2026-11-24
- 状态：proposed / 第一版实装（生产默认关闭）
- 相关：BUG-066、BUG-071、ADR-006
- 取代：ADR-006 决策 4「预览在粘贴后展示全文、不伪造逐字」在**启用流式预览时**不再适用；旧 ADR 原文不修改。

## 背景

用户要求把文字预览框做成“进化版语音条 / 可预览的输入法”：热键触发即弹，没说话闪点，说话中实时出字，停录后纠错高亮，最后动画发送并真正复制粘贴。现有 SenseVoice/Qwen/FireRed 都是离线整段识别，无法边说边出字；旧预览窗在 ASR 后才出现，固定 480×108，瞬时全显，无录音态/纠错/发送动画。

## 决策

1. **预览专用流式模型**：`sherpa-onnx-streaming-zipformer-small-bilingual-zh-en-2023-02-16`（包 458MB，保留 int8 三件套+tokens，安装约 60MB）。它只服务预览；最终上屏仍用用户选择的 SenseVoice/Qwen/FireRed 离线模型 + 热词/拼音纠错。
2. **C API 在线识别**：libloading 加载 `runtime/sherpa-onnx-c-api.dll`，长驻 worker；录音回调通过 tap 提供 mono f32，`AcceptWaveform` 内部重采样；Armed 先弹框，worker 预加载/预热。
3. **状态机**：`Hidden → Armed → Listening → Finalizing → Correcting → Sending → Done/Error → Hidden`；预览窗独立 `app/ui/preview.html`，宽 520、高 74–240 动态，Rust 经 IPC 收高度。
4. **位置**：任务栏上方（默认）或跟随 caret；Win32 `GetGUIThreadInfo` 优先，UIA TextPattern 120ms 兜底，仍失败回退底部。不抢焦点；不切 `WS_EX_TRANSPARENT`。
5. **纠错**：流式中途精确热词替换；最终离线文本与预览做字符级 LCS，热词强高亮、模型差异弱提示（最多 40 span）。
6. **发送**：3 种动画实装（收拢发光/上浮模糊/延迟粘贴）；最终默认采用**旧版上浮模糊淡出**（绿勾 + 700ms，动画开始即粘贴；2026-11-25 用户定稿）。纸飞机动画已于 2026-11-26 按用户要求移除；v2 的圆点跳跃/下坠仅作已否决原型。粘贴前校验前台窗口；切走只复制不粘贴。
7. **默认关闭**：预览需要显式开启并下载模型；生产默认 `desktop_preview=false`、`out=type`，避免未验收的粘贴/caret 行为影响主功能。预览模型下载已支持断点续传、自动换源与直连。

## 后果

- 真实链路已验证：Armed/Listening/partial/Finalizing/Correcting/Sending/Done 全部出现；TTL 首 partial 相对人声 604–709ms，RTF 0.025–0.027。
- 4 种动画已渲染并截图；用户于 2026-11-25 选定旧版上浮模糊淡出（float）为默认。
- 预览模型 458MB 真实下载已从 22.6MB 断点续传到完成并校验 SHA，直连 dead-proxy 问题已修复；模型已安装到生产。取消/手动换源 UI 仍未做，自动换源已验证代码路径。
- **未闭环**：真实文档光标下的粘贴落点、Chrome/Office 的 UIA caret。生产保持关闭，待验收后再启用。
- 预览模型占用约 60MB 安装空间；首次下载约 458MB；模型许可/来源需在关于页标注。
- 旧 ADR-006 的“预览不伪造逐字”在流式预览关闭时仍成立；启用流式预览时由本 ADR 取代。

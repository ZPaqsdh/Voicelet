# ADR-006 · 桌面浮层模式：语音条 / 文字预览框

- 日期：2026-11-23
- 状态：accepted
- 相关：BUG-066、BUG-065、ADR-005

## 背景

MiniVoco 原先无条件显示桌面语音条，同时 `process_utterance` 无条件驱动桌面 Stream 文字浮层；两者在停录/识别/输出时会同时出现。用户明确要求：

- 设置放在 **文字输出** 分类；
- 用两个开关选择 `语音条` 与 `文字预览框`，两者不能同时存在；
- 文字预览只适用于剪贴板输出；
- 同时修复语音条与文字预览的动效卡顿。

## 决策

1. **配置用两个 bool**：`desktop_bar`（默认 true）与 `desktop_preview`（默认 false）。`normalize()` 中 preview 优先：若 `desktop_preview=true`，强制 `desktop_bar=false`、`out="clip"`。
2. **UI 两个独立 switch，强制互斥**：打开一个自动关闭另一个；两个都关合法（桌面无浮层）。预览开时禁用直输与打字速度。
3. **命令层门控**：新增 `overlay_mode()` 与 `show_bar/show_preview_text/finish_preview` 等 helper；Bar 模式不显示 Stream，Preview 模式不显示 Bar，None 两者都隐藏；主窗“最近一次识别”卡不受影响。
4. **预览语义**：录音/ASR 不显示；文本开始输出时显示 Stream 卡；剪贴板是原子粘贴，预览在粘贴后展示全文并整卡轻量出现，**不伪造逐字输入进度**；完成 5 秒隐藏；错误使用同一窗口的红色错误卡。
5. **性能**：Bar 的 canvas 尺寸/DPR 缓存、30fps 限帧、按秒计时、隐藏暂停、电平仅可见时推；主窗流式卡 filter 只存在于动画中的 token，缓存 spans，进度 rAF 合并，去掉逐字 query/scroll；Rust 进度 33ms 合并并强制末帧。
6. **两个 WebView2 浮层仍预创建**，只允许一个可见；隐藏侧暂停动画/电平，不做懒创建/销毁。

## 后果

- 用户得到明确的二选一设置，错误在预览模式有桌面反馈，且不会出现两个浮层。
- 预览不是逐字动画；如果未来要求逐字，需要把剪贴板粘贴延后到显影结束，会增加可感知延迟，届时另立 ADR。
- 配置由 `normalize` 兜底，旧 config 缺字段默认语音条开；部署时必须同时更新 exe 与 `app/ui/index.html`，否则旧 UI 不会发送新字段。
- 性能优化不改变语音条视觉规格、点击穿透和启动焦点还原；隐藏侧动画暂停是互斥之外的主要性能收益。
- 验证证据：`docs/evidence/2026-11-23-desktop-overlay-modes/`；生产 exe `fc4a425512425d0dd64d4215b5d66dc3c6a11eaa371dd46e591997ac7b0bb1e9`。

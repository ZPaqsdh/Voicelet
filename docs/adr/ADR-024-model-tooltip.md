# ADR-024：模型说明浮层（静态 / 逐词流式）

- 日期：2026-12-12
- 状态：accepted
- 相关：T69、`app/ui/index.html`、`verify/model-tip-check.js`

## 背景

模型列表只显示名称、快/准评价和下载状态，用户不知道每个模型适合什么、强项和弱项。用户先确认了两版独立 Demo：静态说明和“逐词出现 + 小光标”的流式说明；并要求整合进应用时不改原模型列表，不新增“模型说明动画”开关。

用户明确限定：本条只适用于模型说明浮层，不改变预览听写的 T56，也不推广到其他组件或动效。

## 决策

1. 浮层是 body 级 `position: fixed` 叠加层，`z-index: 75`，不进入 `.mpick/.mlist/.content`，不改变原模型列表的名称、快/准点、已下载按钮、行高和间距。
2. 数据留在前端 `MODEL_TIP_INFO`，按 `ENGINES` 键给三行“用途 / 强项 / 弱项”；只存词组，静态文案由词组拼接，避免两套文案漂移。
3. 是否播放逐词动效复用现有“关于 → 减小动效”设置；不新增开关：
   - 减小动效开启，或系统 `prefers-reduced-motion: reduce`：静态直出，不创建 token、不显示光标、不做位移；
   - 减小动效关闭（默认）：首次悬停逐词流式，模型行之间连续非线性移动，切换模型快速重放。
4. 无三点加载阶段：鼠标悬停去抖后直接开始，避免多余等待。
5. 浮层用 `role="tooltip"`、`aria-describedby`、`aria-hidden`/`aria-busy`；键盘聚焦模型行同样显示，Esc 仍走原有“关闭模型列表”路径。
6. 预览 `preview.html`、`STREAM`、T56 与其他动效不在本 ADR 范围；本 ADR 不建立全局动效规则。

## 后果

- 模型列表视觉与交互不变；浮层是唯一新增可见元素。
- 不新增 Rust `Settings` 字段，不改 `SaveConfig`/`push_cfg`。
- 浮层在短窗口会向上翻转，可能覆盖部分模型行；`pointer-events:none` 保证不影响继续操作列表。
- 验证：`verify/model-tip-check.js` 覆盖正常流式、减少动效静态、行间移动、键盘/Esc、搜索/滚动、模型行坐标不变；证据见 `docs/evidence/2026-12-12-model-tooltip/`。

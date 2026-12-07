# ADR-007 · 语音条录音态：固定层过渡与实时波形

- 日期：2026-11-24
- 状态：accepted
- 相关：BUG-068、BUG-065、BUG-066

## 背景

用户反馈语音条录音态存在四个问题：胶囊转圆圈卡顿；波形不实时；松键后波形仍留在缩小的胶囊/圆里继续动；开始触发/波形迟迟不出现。根因是 `.vn` 用 `width/height` 每帧过渡、`.cap` 只做透明度淡出、`__st()` 先换 class 再停绘制，以及电平链路取 33ms 窗口、20Hz 推送、30fps 绘制，且每个事件循环 tick 对所有窗口（含隐藏窗口）`evaluate_script`，形成消息风暴后把电平回调排到松键之后。

## 决策

1. **过渡改为固定尺寸两层**：`.capsule`（150×30）与 `.disc`（30×30）都保持固定尺寸，只动 `opacity/transform`；胶囊 0.94→1/140ms，圆 0.72→1/160ms。**不再动画 width/height**，窗口保持 158×38。
2. **非录音态先停再切**：`__st()` 在切 class 之前 `cancelAnimationFrame`、清历史、`clearRect`；`.cap` 通过 `visibility:hidden` 同步隐藏，不做 opacity 过渡。这样不会出现红柱残留在缩圆/圆层里。
3. **电平窗口约 10ms**：`audio::recent_level()` 按设备采样率取最近 10ms 的 RMS（48k 下 480 点），语音一停电平立即归零。
4. **推送 30Hz、绘制 60fps**：录音中事件循环 33ms tick；`level_next` 限频 30Hz；只推真正可见的 WebView；语音条可见时不再同时驱动主窗点阵；bar 的 `draw()` 16ms 上限，快速起振、较慢回落。
5. **触发/停止顺序**：`StartRec` 先去重并显示语音条，再初始化声卡；`StopRec` 先切 busy/隐藏录音层/收 orb，再锁 rec 复制样本。
6. **不做假加速**：ASR 耗时保持原样；busy 圆立即出现，识别速度另议引擎。

## 后果

- 录音中波形以 30Hz 目标 + 60fps 绘制跟随，松键后 0ms 隐藏录音层、停画，不再出现“还在说”的假象。
- 60fps 重绘在 158×38 画布上开销可控（实测 p95 16.8ms）；高刷屏由 16ms 上限约束，不会无上限重绘。
- 固定层交叉过渡会短暂看到胶囊与圆重叠（约 160ms），这是用户确认的方案；如果未来追求“胶囊形状连续收缩”，需要重新引入布局动画并接受相应抖动，届时另立 ADR。
- 电平推送限频依赖事件循环 tick；若未来把热键钩子移到独立线程，需要重新确认 `level_next` 的时钟与可见性门控。
- 真实音频验证需要 VB-Cable（`CABLE In` → `CABLE Output`）；测试工具 `verify/tone-to-cable.ps1` 与 `verify/bar-ux-check.ps1 -Dev cable -Tone` 仅用于自测，不进入生产依赖。
- 验证证据：`docs/evidence/2026-11-23-bar-ux/`；生产 exe `aa4ef85704ece397aa88d8272af9ae1a38e13346ea9b53c267d654d562836bed`，UI 未改 `39c287a7f0e539ba00f3eb6f5288dd7b89d65df622f4020025bf907d86f9cf55`。

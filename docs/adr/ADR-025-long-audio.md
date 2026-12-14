# ADR-025：长音频先保预览，再做能力表分块

- 日期：2026-12-12
- 状态：accepted
- 相关：BUG-099、T70、`src/asr.rs`、`src/vad.rs`、`src/download.rs`、`src/main.rs`

## 背景

Qwen3-ASR 实测约 30 秒上限：20s 正常、35s 截断、50s 只输出 `language`。用户 38.76s/59.71s 的两条真实记录中，预览窗已有 166/170 字，最终却上屏 `Language.`。SenseVoice/FireRed 50s 可正常识别；X-ASR 预览可流式出长文。

## 决策

1. **能力表进 `ModelSpec`**：`segment_target_ms` / `segment_max_ms`。Qwen 15/20s，SenseVoice/FireRed 40/48s，preview 0（不分块）。不新增 UI/配置开关，也不建第四份引擎名单。
2. **先保预览**：`asr::degenerate` 识别 `Language.` 等标签；Qwen 音频 ≥28s 且预览可用时，直接保留预览全文，不等待 Qwen。
3. **无预览才分块**：按能力表在 ≥300ms 非浊音停顿处切块；块间做文本/tokens/ts 拼接；任何块退化都不进入最终上屏。
4. **干净失败**：预览和备用模型都不可用时提示“没听清”，移除“请拆短再试”；不把 `Language.` 写历史/上屏。
5. **分块顺序**：P0/P1/P2（预览兜底、能力表、停止后分块）已落；P3 录音期后台 LongSession 已接入非预览模式，预览模式保持快速路径；不改当前已发布 beta.2 的配置/协议。

## 后果

- 预览模式长语音零等待、无 `Language.`；代价是长语音使用预览文本而不是 Qwen 重识别。
- 非预览长语音 P3 在录音期后台识别已闭合块，松手只等尾巴；预览模式仍直接使用预览全文。实际热键长录音仍需人工验收。
- 模型能力变化只改 `download.rs` 表；`caps` 单测防止漏填。
- 不改 `QueuedUtterance`/`HistEntry`/`config.json`；长语音在历史仍是一条记录。
- 证据：`docs/evidence/2026-12-12-long-audio/`；验证：`cargo test --release` 与真实 exe `--long-asr-test`。

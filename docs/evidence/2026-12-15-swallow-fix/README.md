# 2026-12-15 偶尔吞字修复（BUG-104）

## 现象

2026-12-15 18:47:50–18:47:54 一段约 4 秒语音（seq=9），流式预览已经出 12 字，最终只上屏 4 字：

```text
[18:47:50] [hotkey] DOWN vk=0xA5 hold=true modifier_only=true[18:47:50] trigger StartRec
[18:47:54] [hotkey] UP vk=0xA5 was_down=true other=false hold=true[18:47:54] trigger StopRec
[18:47:54] [preview] finished seq=9 12字 partial=hit
[18:47:54] [preview] draft seq=9 12字
[18:47:54] [gate] peak=0.0492 floor=0.0086 active=140ms voiced=140ms accepted=true preview=12字
[18:47:54] [asr] final engine=qwen inproc=ok ms=325 wait=325ms audio=660ms chars=4 stream_ref=true
[18:47:54] [ime] committed 4字 12ms
[18:47:54] [quick] stop→paste 399ms
```

## 根因

- `vad::Gate::trim` 只按“浊音帧”（自相关 > 0.45）首尾各 ±200ms 裁音频。
- 这次电平偏低/底噪偏高（`floor=0.0086`，`voiced=140ms`），4 秒录音被裁到只剩 660ms；“短促旁路”（浊音 ≥60ms、峰值 ≥0.03、活动 ≥80ms）又放行了它。
- 离线 Qwen 只拿到 660ms 音频所以仅出 4 字，并被当作合法定稿（非空、未退化），覆盖了预览里的 12 字。

## 修复（`src/main.rs`）

1. **`should_trim_offline`**：流式预览已出 ≥2 字时不再裁剪，整段送离线；没有预览时，只有长录音（>12 秒）且 VAD 有 ≥1 秒明确浊音才裁剪；短录音、短促旁路或几百毫秒“假浊音”一律整段送。
2. **`offline_result_too_short`**：离线定稿比预览少 3 字及以上（`preview>=4 && final+2<preview`）时拒绝覆盖，日志 `[asr] final ... rejected-short ... -> fallback`，回退流式/预览。
3. 新增单测 `offline_trim_never_cuts_when_preview_has_words`、`offline_short_result_rejected`。

## 修复后真机日志

同一类“低 voiced”场景不再裁音频（19:08:20 seq=7，旧逻辑会裁到约 620ms）：

```text
[19:08:20] [hotkey] DOWN vk=0xA5 hold=true modifier_only=true[19:08:20] trigger StartRec
[19:08:25] [hotkey] UP vk=0xA5 was_down=true other=false hold=true[19:08:25] trigger StopRec
[19:08:25] [preview] finished seq=7 17字 partial=hit
[19:08:25] [gate] peak=0.0348 floor=0.0069 active=220ms voiced=220ms accepted=true preview=17字
[19:08:26] [asr] final engine=qwen inproc=ok ms=792 wait=792ms audio=5060ms chars=19 stream_ref=true
[19:08:26] [ime] committed 19字 12ms
```

之后多条 5–16 秒语音均正常（19:23–19:29）：
- seq=15：预览 40 字 → 离线 46 字 → committed 46 字（audio=11310ms）
- seq=16：预览 65 字 → Qwen 超时（budget 2200ms）→ 回退流式 → committed 66 字
- seq=17：预览 23 字 → 离线 25 字 → committed 25 字
- seq=18：预览 46 字 → 离线 52 字 → committed 52 字（audio=15890ms）
- seq=19：预览 25 字 → 离线 27 字 → committed 27 字

## 验证

- `cargo test --release`：140 通过（含新增门槛用例 `voiced=220/preview=0/full=20s → 不裁`、`voiced=1500 → 裁`）
- `verify/run-all.ps1`：RUN_ALL_PASS
- 发布版额外观测：流式预览始终即时出字，最慢离线定稿超过 2200ms 预算时走流式回退，上屏字数不缩水

## 边界

- 这修的是“音频被门禁裁短后离线定稿缩水并覆盖预览”的吞字；声卡首帧延迟另由录音器预热处理（StartRec ready≈19ms、第一帧音频 20–35ms）。
- 无预览模式（关闭流式预览框）下没有预览字数可对照，保护依赖整段送离线这条规则；长录音若 VAD 只报几百毫秒假浊音也不再裁。

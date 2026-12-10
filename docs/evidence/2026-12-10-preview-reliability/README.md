# 2026-12-10 · 预览“只有正在听…”可靠性修复

## 结论

- 这不是单一前端问题：日志有 7 次 `accepted=true preview=0字` 且离线定稿非空，流式模型确实没吐 token。
- 应用侧另有 3 条竞态：WebView arm 丢失、旧 hide 定时器覆盖新句、快速连说时新音频被喂给旧流。
- 已换低延迟中英预览模型 X-ASR 160ms int8（134MB，Apache-2.0），旧 Zipformer 保留回退。
- 真实 E2E：2 秒中英文 4/4 有字；1 秒样本 8/9 有字，剩 1/9 为随机 0 字。
- 快速连说队列 ok=true；arm 竞态检查 ok=true；cargo 108+3+6 全过。

## 真实 WAV 样本

样本由 SenseVoice / 旧预览模型自带 `test_wavs` 截取最高能量 1s / 2s：

- `zh1s.wav`、`en1s.wav`、`zh2s.wav`、`en2s.wav`
- 测试方式：`verify/play-wav-cable.ps1` 播放进 VB-Cable，右 Alt 按住/松开；`verify/preview-short-check.ps1` 解析日志。
- 注意：PlayWav 进程启动约 1.8s，E2E 的 `first_ms` 含这段播放延迟；准确首字以 `--live-asr-test` spike 为准。

## 模型对比（同一批 1 秒样本，9 条）

| 模型 | 体积（安装） | 有字 | 0 字 | 备注 |
|---|---:|---:|---:|---|
| 旧 Zipformer small bilingual | 158MB | 3/9 | 6/9 | 英文 3 条、短中文 3 条全 0 |
| 大 Zipformer bilingual 2023-02-20 | 531MB | 8/9 | 1/9 | 2 秒英文仍 0/2；体积大 |
| X-ASR 160ms int8 | 163MB | 8/9 | 1/9 | 2 秒中英文 4/4；选中 |
| X-ASR 960ms int8 | 163MB | 8/9 | 1/9 | 1 秒首条 0 |
| X-ASR 1920ms int8 | 163MB | 0/9 | 9/9 | chunk 1920ms，1 秒音频结束仍未出首块 |

X-ASR 160ms spike（`--live-asr-test`，chunk 100ms）：

| 样本 | 首 partial | RTF | final |
|---|---:|---:|---|
| zh1s | 1020ms | 0.106 | 外 |
| en1s | 820ms | 0.107 | AND |
| zh2s | 1021ms | 0.117 | 外放时间 |
| en2s | 822ms | 0.116 | AND PRESENTED HIM |

## 应用侧 E2E

- `verify/preview-short-check.ps1`（final-stage，X-ASR）：
  - 1 秒 9 条：`accepted=9`，`previewZero=2`，`invisibleSeqs=[8]`；其余 first partial + draft 可见。
  - 2 秒 4 条：`previewZero=0`、`partialMiss=0`、`invisibleSeqs=[]`（英文 2/2、中文 2/2）。
- `verify/continuous-queue-check.ps1`：`ok=true`，`firstPartials`/`drafts` 均出现，`queueHold=3`、`queuePaste=3`、`startRejectedBusy=0`；第二段在第一段 ASR 未完成时已出 1 字预览。
- `verify/preview-arm-race-check.js`：`ok=true`，6 个场景（旧 hide、立即 arm、hidden partial、录音阶段 draft、等待首字光标、finalizing 等待光标）全过；s5/s6 的 `#txt .scaret` 动画均为 `pvblink`。
- `verify/preview-draft-check.js`：`ok=true`，含“无 partial 直接草稿”。
- `cargo test --workspace --release`：108 + 3 + 6 全过。

## 复跑命令

```powershell
node verify/preview-arm-race-check.js
node verify/preview-draft-check.js
node verify/preview-partial-stats.js
powershell -NoProfile -ExecutionPolicy Bypass -File verify/preview-short-check.ps1 `
  -Stage D:\AAA\APP\Voicelet\_tmp\final-stage `
  -OutDir D:\AAA\APP\Voicelet\_tmp\preview-reliability\final-xasr
powershell -NoProfile -ExecutionPolicy Bypass -File verify/continuous-queue-check.ps1 `
  -Stage D:\AAA\APP\Voicelet\_tmp\queue-stage `
  -OutDir D:\AAA\APP\Voicelet\_tmp\preview-reliability\final-queue-clean2
```

## 未闭环 / 如实说明

- 1 秒样本仍有 1/9 随机 0 字；不伪造 partial，继续用 `verify/preview-partial-stats.js` 观察。
- `[eco] ... ok=false`：本机 `SetProcessInformation(ProcessPowerThrottling)` 返回失败，EcoQoS 实际未生效；已把“录音/识别期间不主动降速”写进状态机，降频能力另查。
- 真实麦克风、Word/Office、多 DPI 尚未在本次自动测试覆盖。
- 原始 `result-short.json`、浏览器 profile、日志留在 `_tmp/`，不入库；本 README 是提炼后的可追溯证据。

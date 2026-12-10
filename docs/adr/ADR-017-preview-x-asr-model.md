# ADR-017：预览流式模型改为 X-ASR 160ms int8

- 日期：2026-12-10
- 状态：accepted
- 相关：ADR-010、BUG-092

## 背景

ADR-010 选用的 `sherpa-onnx-streaming-zipformer-small-bilingual-zh-en-2023-02-16` 在 1 秒短句和英文上经常 0 token，预览窗只能显示“正在听…”。真实 E2E 中 9 条 1 秒样本有 6 条 0 字，离线定稿却正常。

## 决策

预览模型改为 `sherpa-onnx-x-asr-160ms-streaming-zipformer-transducer-zh-en-int8-2026-06-05`（Apache-2.0，下载 134,370,008 字节，安装约 163MB）。它是中英双语流式 transducer，160ms chunk，适合边说边出字；最终上屏仍走用户选择的 SenseVoice/Qwen/FireRed 离线模型，不变。

旧 Zipformer 模型不删除，`find_preview_model` 优先新模型、找不到时回退旧模型；设置页检测旧模型时提示下载新版。这样 beta.1 用户升级后可以直接用旧模型，也可以一键换新。

## 取舍

- 更大/更慢的候选（531MB bilingual zipformer）在 1 秒中文上 8/9，但 2 秒英文 0/2，体积大 3 倍，不选。
- X-ASR 960ms 与 160ms 命中率接近；1920ms 对 1 秒音频全 0（chunk 太长），不选。
- X-ASR 160ms 实测首 partial 0.82–1.02 秒、RTF 0.106–0.117；1 秒样本仍有 1/9 随机 0 字，属模型波动，继续观察，不伪造 partial。

## 后果

- 预览模型下载体积从 458MB 降到 134MB。
- `src/live_asr.rs` 同时识别新/旧文件名；`src/download.rs` 的 `PREVIEW_SPEC` 指新模型。
- 证据：`docs/evidence/2026-12-10-preview-reliability/`。

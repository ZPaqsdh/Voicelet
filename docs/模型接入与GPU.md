# 模型接入与 GPU（第一批底座）

> 2026-12-21 | 先固化能力表与验收口径；未通过门槛的新模型不进入安装包。

## 当前能力（唯一真源）

模型规格在 `src/download.rs` 的 `ModelSpec`（`engine/name/gpu/url/bytes/sha256/required/marker/segment_*`）。
GPU 路由 `src/compute.rs::use_gpu/gpu_allowed` 读 `download::supports_gpu(engine)`，不再在路由里写 `engine=="qwen"`。

| 模型 | 引擎 | GPU | 现状 |
|---|---|---|---|
| SenseVoice-Small | sensevoice | 否（CPU） | ~166MB，固定切块 40–48s |
| Qwen3-ASR-0.6B | qwen | **是（自研 wgpu/DX12）** | ~878MB，GPU 失败当前句自动回 CPU；NVIDIA RTX3060 已验证 |
| FireRedASR2-CTC | firered | 否（CPU） | ~520MB，固定切块 40–48s |
| X-ASR 流式预览 | preview | 否（CPU） | 只做预览，不进主模型选择器 |

## 新模型/新 GPU 的准入门槛（过门槛才写进 ModelSpec）

1. 固定 30 条 WAV 夹具（中/英/数字/噪声各覆盖），同机同设置跑：字错率 CER/WER、首字 p50、整句 p50、内存峰值，全部留表；`verify/model-bench.ps1` 仅提供运行日志基线，不替代 WER 夹具。
2. GPU 新路径（优先 DirectML 的 onnxruntime 对 SenseVoice/FireRed 做 PoC）：CER 不得劣于 CPU +1%，首字不慢于 CPU，失败/超时当前句回 CPU；不过门槛不接入、不在 UI 假标「加速」。
3. 新增模型只改 `ModelSpec` 一处及 `download::spec` 分发表；`asr`/`offline_worker` 方案参数化，UI 模型表由同一规格生成，禁止再维护第二套名字/大小。
4. 选型候选（**未获批，先 PoC 后定**）：Whisper-large-v3-turbo（多语种）、Paraformer-zh（中文流式/非流式）。未完成夹具与许可证审查前不得宣称支持。

## 第一批已完成 / 未完成

- 已完成：`ModelSpec.gpu` 能力位；`compute::use_gpu/gpu_allowed` 不再硬写 Qwen（由 `download::supports_gpu` 读）；`verify/model-bench.ps1` 日志基线。
- 未完成：UI 的 `ENGINES` 还未由 ModelSpec 生成（仍三处名字/大小重复）；智能卡与引擎卡仍用 `engine=='qwen'` 作为 GPU 可用判断，需下一批接口改成 `supports_gpu`；DirectML PoC 与新模型尚未接入。

### 识别只走 CPU / 可选 CUDA，绝不碰 ggml-Vulkan

Status: accepted

Context: VocoType 开 GPU（Vulkan）推理触发 RTX 3060 驱动 TDR 超时（LiveKernelEvent 117），DWM 两次崩溃致黑屏闪烁（2026-11-19 日志实锤，WHEA=0 排除硬件）。用户要求自研替代品彻底避开该路线。

Decision: MiniVoco 识别默认 CPU（ONNX Runtime / sherpa-onnx）；GPU 仅后续可选 CUDA，且失败自动降级 CPU；任何情况下不引入 ggml-Vulkan。

Consequences: 好处=彻底消除 Vulkan TDR 黑闪根因、跨显卡稳定；代价=放弃 Vulkan 加速路径，CPU 识别速度略低于理想 GPU，大模型需 CUDA 才实用（故默认 SenseVoice-Small int8）。

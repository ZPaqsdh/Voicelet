# GPU(CUDA) 接入方案（草案，未实现）

> 前提：ADR-001 已定「绝不碰 ggml-Vulkan」（VocoType 在你机器上触发过驱动 TDR 黑屏）。
> 本方案只走 ONNX Runtime CUDA EP，失败自动回落 CPU。

## 一、现状

- 识别靠子进程 `runtime/sherpa-onnx-offline.exe`（CLI），CPU 推理。
- 实测单句 1.4–2.2s，其中约 1.2–1.6s 是**每次重开进程 + 加载 237MB 模型**，真正推理只占小头。
- 所以「上 GPU」之前，先把进程常驻做掉，收益比换 GPU 更大。

## 二、两种接入方式

| 方案 | 做法 | 优点 | 缺点 |
|---|---|---|---|
| A. CLI 换包（推荐先做） | 下载 `sherpa-onnx-v1.x-windows-x64-cuda` 版 exe + `onnxruntime_providers_cuda.dll`，启动时加 `--provider=cuda`，失败回落 `--provider=cpu` | 改动小，只换运行时文件；不动业务代码 | 需要 CUDA 12 + cuDNN 运行库；包体积 +1.5GB |
| B. 进程内绑定 | 用 sherpa-onnx Rust crate 链进主程序，直接选 provider | 无子进程、可常驻 | ADR-002 明确否决过（MSVC/GNU ABI 不匹配），风险高 |

先用 A。

## 三、A 方案的落地步骤

1. **能力探测**（启动时，仅一次）
   - `nvidia-smi --query-gpu=name,driver_version --format=csv` 判断有无 NVIDIA 卡；
   - 查 `C:\Program Files\NVIDIA GPU Computing Toolkit\CUDA\v12.*` 与 `cudnn64_*.dll`；
   - 结果写进 config 的 `gpu.available / gpu.reason`。
2. **运行时选择**
   - `settings.compute = cpu | cuda | auto`；
   - `auto`：能用 CUDA 就 CUDA，首次推理失败（非 0 退出 / 无输出 / 超时）→ 记 `gpu.failed=true`，本进程内永久回落 CPU，并 toast 一次。
3. **兜底**
   - CUDA 版 exe 单独放 `runtime/cuda/`，CPU 版留 `runtime/`；CUDA 不可用时不加载那套 DLL，避免拖慢启动。
   - 任何 CUDA 崩溃只影响子进程，主程序不受影响（这是 CLI 方案的最大好处）。
4. **UI**
   - 「计算设备」恢复三分段：CPU / GPU (CUDA) / 自动；
   - 选中但不可用时，灰掉并在 hover 里写明原因（没卡 / 驱动太旧 / 缺 cuDNN）。
5. **验收**
   - `--selftest --provider=cuda` 与 CPU 对同一段 wav 输出一致；
   - 连续 20 句不崩、不黑屏；
   - 拔掉显卡驱动场景下 `auto` 能回落。

## 四、预期收益（要实测，不吹）

CPU 现在 1.4–2.2s/句；常驻进程后预计 0.4–0.8s；CUDA 再降到 0.2–0.4s。
**先做常驻，再看 GPU**——否则 GPU 省下的时间会被进程启动吃掉。

## 五、风险

| 风险 | 应对 |
|---|---|
| CUDA DLL 与驱动版本不匹配 | 启动探测版本，不匹配直接不给选 |
| 首次推理初始化 3–8s | 预热一次（空音频）后再置「就绪」 |
| 笔记本双显卡（核显+独显） | 用 `nvidia-smi` 判断，不靠枚举 |
| 体积膨胀 | CUDA 包做成可选下载，不塞进主包 |

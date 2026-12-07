### 用 sherpa-onnx CLI 子进程而非 Rust crate 链接

Status: accepted

Context: 本机为 Rust GNU 工具链（gcc，无 MSVC）。sherpa-onnx 官方 Windows 预编译库为 MSVC 构建，Rust crate（sherpa-onnx-sys）在 GNU 目标下链接存在 ABI 风险；安装 MSVC Build Tools 体积大且非必需。

Decision: 不链接 sherpa-onnx Rust crate，改为调用官方 `sherpa-onnx-offline.exe` CLI 子进程做识别（加 CREATE_NO_WINDOW 隐藏控制台），解析 stdout JSON 取文本；录音/热键/上屏用 cpal/global-hotkey/windows-rs。

Consequences: 好处=绕开 MSVC/GNU ABI 链接问题、复用官方已验证二进制、工具链轻量；代价=每次识别 spawn 进程有约 1~2s 冷启动开销（模型加载），后续可优化为常驻进程或 C-API FFI。

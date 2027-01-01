<div align="center">

<img src="assets/icon/png/voicelet-256.png" width="96" alt="Voicelet">

# Voicelet

**按住说话，松开上屏。** Windows 本地离线语音输入。

![language](https://img.shields.io/badge/language-Rust-dea584?style=flat-square)
![platform](https://img.shields.io/badge/platform-Windows%2010%2F11-0078D4?style=flat-square)
![version](https://img.shields.io/badge/version-0.2.3--beta.8-fe7d37?style=flat-square)
![offline](https://img.shields.io/badge/本机%20CPU-离线识别-2ea44f?style=flat-square)
![size](https://img.shields.io/badge/本体-约%2032%20MB-8250df?style=flat-square)
![license](https://img.shields.io/badge/license-Apache--2.0-007ec6?style=flat-square)

[功能](#功能) · [本地词库](https://github.com/ZPaqsdh/Voicelet-packs) · [DLC 增强包](https://github.com/ZPaqsdh/Voicelet-dlc) · [界面预览](#界面预览) · [下载](#下载) · [数据与隐私](#数据与隐私)

</div>

![流式预览框](docs/assets/readme-hero.svg)
<!-- 以后的试用动效占位：用代码模拟界面，不是录屏 -->

Voicelet 是 Windows 上的本地语音输入工具。按住右 Alt 说话，松开后文字直接进入当前窗口。识别、标点、纠错都在本机跑，不用联网，也不上传音频。

扩展下载：[本地词库](https://github.com/ZPaqsdh/Voicelet-packs) · [DLC 增强包](https://github.com/ZPaqsdh/Voicelet-dlc)。

## 词库与扩展

[![本地词库](https://img.shields.io/badge/本地词库-进入下载-2ea44f?style=for-the-badge)](https://github.com/ZPaqsdh/Voicelet-packs)
[![DLC 增强包](https://img.shields.io/badge/DLC%20增强包-进入下载-8250df?style=for-the-badge)](https://github.com/ZPaqsdh/Voicelet-dlc)

- **本地词库**：内置基础词包、示例词包和后续分类词库都在独立仓库，点按钮进去直接下载 `.vpack` 导入。
- **DLC 增强包**：独立显卡 / RTX 加速、AI 润色、外设适配等后续增强包的入口；目前先建好骨架，后续补充下载。

## 功能

- **流式预览框**：说话时边识别边出字，热词和拼音纠错会跟着改。松手后定稿写进当前窗口，预览框打勾时字已经落进去了。
- **输入法式上屏**：通过 Windows TSF 提交文字，不模拟键盘，也不用 Ctrl+V。目标窗口不支持时自动改用剪贴板。
- **三个本地模型**：SenseVoice、FireRed、Qwen3-ASR，在设置里切换，用到哪个下哪个（166 MB 起）。
- **体积**：程序本体约 32 MB，不含模型；运行时占内存约 0.30–1.50 GB（看选哪个模型）。
- **CPU、GPU 都能跑**：Qwen3-ASR 0.6B 既可用 CPU，也可用 DX12 显卡加速（设置 → 计算设备：自动 / CPU / GPU）。GPU 热态约 0.12–0.18 秒/句（CPU 约 0.34–0.41 秒）；失败、超时或异常时当前句自动回 CPU。加载约占 1.3 GB 显存。
- **热词和纠错**：支持精确替换、拼音模糊匹配。在识别历史里改字会生成候选，点头才写进词库；也能导入本地词包。
- **热键**：默认右 Alt，按住说话、松开上屏；也可以改成按一次开、再按一次关。
- **SayAll 模式**：配合 SayAll 虚拟麦克风使用时，开启后自动跟随 SayAll 语音流：有声自动起录、带 0.5 秒预录，停顿时不切段，说完后 CABLE 归零约 1.8 秒自动定稿上屏，不占用 Voicelet 自己的热键；关闭后恢复原热键。
- **其他**：语音条、悬浮球、开机自启都能在设置里开关，关掉窗口会收进托盘。

## 界面预览

下面这些图先用占位符。后面会换成用代码模拟的试用动效，按真实界面 1:1 做，不是录屏。

| 流式预览框 | 语音条 | 模型说明浮层 |
|:---:|:---:|:---:|
| ![流式预览框](docs/assets/demo-preview.svg) | ![语音条](docs/assets/demo-bar.svg) | ![模型说明浮层](docs/assets/demo-model-tip.svg) |
| **热词与纠错** | **悬浮球** | **输入法式上屏 / 托盘** |
| ![热词与纠错](docs/assets/demo-hotword.svg) | ![悬浮球](docs/assets/demo-orb.svg) | ![输入法式上屏](docs/assets/demo-ime.svg) |

## 下载

当前版本 **0.2.3-beta.8**，测试版，没有代码签名。在线安装器、完整安装器、便携 ZIP 三选一，都不含模型，第一次打开会引导下载。下载后对一下 `SHA256SUMS.txt`。

也可以用 Scoop（自建桶）安装：

```powershell
scoop bucket add voicelet https://github.com/ZPaqsdh/scoop-voicelet
scoop install voicelet
```

扩展下载：[本地词库](https://github.com/ZPaqsdh/Voicelet-packs)（`.vpack` 词包） · [DLC 增强包](https://github.com/ZPaqsdh/Voicelet-dlc)（后续增强包入口）。

## 从源码构建

需要 Rust 工具链、Git，以及 Windows 上的 VS Build Tools（打包完整安装器还需要 WebView2 离线安装器）。主仓库只放源码，不含运行时二进制与词库：

```powershell
git clone --recurse-submodules https://github.com/ZPaqsdh/Voicelet.git
cd Voicelet
powershell -ExecutionPolicy Bypass -File packaging\fetch-runtime.ps1
powershell -ExecutionPolicy Bypass -File packaging\build.ps1
```

说明见 [`packaging/README.md`](packaging/README.md)，发布流程见 [`docs/release/release-process.md`](docs/release/release-process.md)。

## 数据与隐私

识别、标点和纠错都在本机做。音频、热词、历史不上传，也不用注册账号。便携版数据放在程序目录，安装版放在 `%LOCALAPPDATA%\Voicelet`。

## 许可证

代码使用 [Apache-2.0](LICENSE)。第三方组件和模型见 [THIRD_PARTY_NOTICES.txt](THIRD_PARTY_NOTICES.txt)。

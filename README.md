# Voicelet

<img src="assets/icon/png/voicelet-128.png" width="96" height="96" alt="Voicelet icon" align="right">

> 说完，字就到了。Say it. It's written.

Windows 本地离线语音输入：按住热键说话，松开后文字直接上屏，像打字一样进入当前输入框。Rust 原生 + WebView2 界面 + sherpa-onnx 本地识别——**不联网、音频不出机、数据都在本机**。

## 特性

- **离线私密**：识别全部在本机 CPU 完成（ONNX Runtime），音频、热词、历史都不上传，不建立账号。
- **快**：说话过程中流式识别随说随出；松开后约 0.4 秒内上屏，不再等“整段重识别”。
- **长话无感**：连续说几分钟也不切段、不弹“处理中”，松开时一次性整段输出。
- **三个本地引擎**：SenseVoice-Small / Qwen3-ASR-0.6B / FireRedASR2-CTC，设置页随时切换。
- **纠错与学习**：热词 `wrong → word` 精确替换 + 拼音模糊（同音/近音/多音）；在识别历史里手动改字会生成候选，采纳后进入词库；支持导入导出与内置词包。
- **文字打磨**：自动标点断句、中文数字转阿拉伯、英文首字母大写。
- **桌面体验**：语音条或文字预览框二选一，悬浮球、托盘常驻、开机自启，支持“按住说话/按一次开再按关”两种触发。

## 快速开始

> 当前为 **0.2.1 测试版（beta 2）**：无代码签名，Windows 可能提示“未知发布者”。

- **下载安装**：从 [Releases](https://github.com/ZPaqsdh/Voicelet/releases) 拿在线安装器、完整安装器或便携 ZIP（三选一，均不含模型，首次打开引导下载）。下载后先对 `SHA256SUMS.txt` 校验。
- **便携版**：解压即用、不写注册表；数据放在程序目录。不要只拷 `voicelet.exe`，同目录的 `runtime\`、`ui\`、`WebView2Loader.dll` 都要在；移动程序请复制整个 `app` 目录。
- **从源码构建**：

```sh
cargo build --release   # 产物 target/release/voicelet.exe，拷入 app/ 并补齐 runtime/ 与 ui/
```

首次打开是全窗向导：选输入设备 → 下载模型 → 录热键 → 试说一句。同一 Windows 会话只允许一个实例，重复启动会激活已有窗口后退出。

## 使用

- **热键**：默认右 Alt，按住说话、松开上屏；设置页可录任意单键/组合键，也可改成“按一次开/再按关”。
- **识别引擎**：设置 → 识别引擎三选一；鼠标悬停模型名可看用途/强项/弱项。
- **桌面浮层**：设置 → 文字输出，语音条 / 文字预览框互斥二选一（都关则只用主窗）。两个浮层都不抢焦点。
- **文字后处理**：自动标点断句、数字转阿拉伯、英文首字母，均可单独开关；说出的“逗号/句号/换行”按原文保留，不是语音口令。
- **纠错与学习**：
  - 热词：`wrong → word` 精确替换；拼音模糊支持同音/近音/多音（2 字以上纯汉字热词，可关）。
  - 学习闭环：只在“识别历史”页手动修改文本时提取差异候选，点“采纳进词库”才写入热词；只使用本机历史，不上传、不训练模型。
  - 预览框：热词替换强高亮，模型差异弱提示；最终定稿与预览同源，弱提示会相应减少。
- **文字输出**：剪贴板模式整段一次粘贴；直输模式先整段粘贴、失败才逐字注入；粘贴前校验前台窗口，切走时只复制不粘贴。
- **悬浮球 / 开机自启**：关于页开关；自启登录后静默到托盘，不抢焦点。

## 模型与隐私

| 模型 | 体积（下载 / 安装） | 说明 |
|---|---|---|
| SenseVoice-Small int8 | 约 166MB / 240MB | 通用，最快 |
| Qwen3-ASR-0.6B int8 | 约 878MB / 1.9GB | 中英最稳 |
| FireRedASR2-CTC int8 | 约 520MB / 740MB | 方言强 |
| 流式预览模型 X-ASR 160ms | 约 134MB | 说话中实时出字；约 458MB 的旧预览模型可回退 |

- 模型下载支持断点续传、自动换源、取消与重试，完成后按必需文件校验才可用。
- 便携版数据在程序目录（`config.json`、`data\`、`models\`）；安装版在 `%LOCALAPPDATA%\Voicelet`。
- 识别与文本处理全部在本机完成；音频、热词、历史不上传。

## 背景与边界

- 同类工具开启 GPU（Vulkan）推理时，本机曾出现 RTX 3060 驱动 TDR 超时与 DWM 黑闪（2026-11-19，见 `docs/evidence/`）。Voicelet 只走 CPU（ONNX Runtime），仅避开本机这条路径，不代表其他项目有同样问题。
- 音频链路沿用现有硬件：SayAll 无线麦 → VB-Cable 虚拟声卡 → 本程序从 CABLE Output 取声。
- 界面以定稿设计稿为视觉规范独立实现（四页：设置/历史/热词与纠错/关于），首启为独立全窗配置向导。设计稿与演进见 `docs/完整对话记录.md` 与 `prototype-html/`。

## 项目结构

```text
Voicelet/
├── app/               # 研发交付目录：exe + runtime/ + ui/ + models
├── src/               # Rust 源码（main/audio/asr/correct/output/config）
├── Cargo.toml
├── verify/            # 构建/自检脚本
├── docs/              # 文档索引、架构、ADR、证据、历史归档
├── prototype-html/    # 设计稿（视觉规范来源，非交付物）
└── models/            # 模型原件（app/models 为其 junction）
```

正式发布结构（安装器/便携 ZIP/运行时边界）见 [`docs/architecture/voicelet-shipping/README.md`](docs/architecture/voicelet-shipping/README.md)。

## 文档导航

| 想看什么 | 去哪 |
|---|---|
| 现在做到哪、下一步 | [`项目跟踪.md`](项目跟踪.md) |
| 缺陷台账 | [`BUG记录表.md`](BUG记录表.md) |
| 作业规范（目录/提交/版本/验收） | [`操作规范.md`](操作规范.md) |
| 变更记录 | [`CHANGELOG.md`](CHANGELOG.md) |
| 文档总索引 | [`docs/README.md`](docs/README.md) |
| 历史与归档 | [`docs/archive/README.md`](docs/archive/README.md) |

## 路线图

- **当前：0.2.1-beta.2 公开预发布**（安装/便携三资产已发布）。Gate 4 的真人上屏、托盘退出、DPI 与干净 VM 待签字后转正式版。
- 未做：GPU（CUDA）推理、AI 润色（仅研究）、代码签名。

<details>
<summary>开发者：构建依赖与自检命令</summary>

- Windows 10/11 + WebView2 Runtime（通常已自带）。
- 识别运行时：sherpa-onnx v2.0.2（win-x64-shared）DLL 与 `sherpa-onnx-offline.exe`，置于 `app/runtime/`。
- 模型置于 `app/models/` 各自子目录（设置页可切换）。

```sh
cargo test --release                 # 全部单测
app\voicelet.exe --selftest          # 识别链路自检
app\voicelet.exe --selftest-pipeline # 重采样→识别→纠错
app\voicelet.exe --bar-wav-test=<wav> # 真实 WAV 端到端自检
app\voicelet.exe --gate-selftest     # 人声门禁只读自检
app\voicelet.exe --textnorm-selftest # 文字后处理自检
```

提交前读 `操作规范.md`（提交信息格式、版本规则、验收流程）。

</details>

## 维护者

用户（产品负责人）— 通过 AI 助理会话协作；AI 负责实现与自测。

## 参与贡献

- 提问与报 bug：记入 `BUG记录表.md`（一 bug 一条），或走 [Issues](https://github.com/ZPaqsdh/Voicelet/issues)。
- 是否接受 PR：公开前不接受外部 PR；公开后按 `操作规范.md` §十执行。

## 许可证

本项目采用 [Apache License 2.0](LICENSE)。

- 项目代码：Apache-2.0。
- 第三方组件与模型：各自保留原许可证；发布包附第三方声明（`THIRD_PARTY_NOTICES.txt`）。
- 名称与图标：Apache-2.0 不授予商标许可；Voicelet 名称与图标的使用需另行确认。

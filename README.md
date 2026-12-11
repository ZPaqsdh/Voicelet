# Voicelet

<img src="assets/icon/png/voicelet-64.png" width="64" height="64" alt="Voicelet icon" align="right">

**Local voice typing for Windows. Offline. Private. Fast.**

> Say it. It's written. / 说完，字就到了。

本地离线语音输入工具：按住热键说话，识别结果像打字一样直接上屏；Rust 原生 + WebView2 界面 + sherpa-onnx 本地识别，不联网、不占 C 盘。

## 目录

- [背景](#背景)
- [安装](#安装)
- [使用](#使用)
- [项目结构](#项目结构)
- [文档导航](#文档导航)
- [路线图](#路线图)
- [维护者](#维护者)
- [参与贡献](#参与贡献)
- [许可证](#许可证)

## 背景

现有同类语音输入工具开启 GPU（Vulkan）推理时，在我这台机器上出现过 RTX 3060 驱动 TDR 超时（LiveKernelEvent 117），导致 DWM 崩溃、屏幕黑闪（2026-11-19 两次，见 `docs/evidence/`）。

这里只记录本机现象，不针对任何具体项目：同类工具可能已经修复，也可能是我本机驱动/设置/硬件组合的问题。Voicelet 选择只走 CPU（ONNX Runtime，后续可选 CUDA 且失败自动降级），只是避开本机这条 Vulkan 路径，不表示其他项目有同样问题。

音频链路沿用现有硬件：SayAll 无线麦 → VB-Cable 虚拟声卡 → 本程序从 CABLE Output 取声，SayAll 与 VB-Cable 保持不动。模型与下载默认存软件根目录（不写 C 盘），可自定义路径。

界面以定稿设计稿为视觉规范独立实现（四页：通用设置/识别历史/热词与纠错/关于），首启为独立全窗配置向导。设计稿与演进记录见 `docs/完整对话记录.md` 与 `prototype-html/`。

## 安装

便携版，无需安装器：把 `app/` 目录整体拷到目标机器（含 voicelet.exe、WebView2Loader.dll 及 runtime、ui、models 三个子目录），双击 `voicelet.exe` 即可。安装器已实现原生 UI + 离线/在线安装核心 + 卸载器，并可用 `packaging/build.ps1` 在本地构建三资产；签名、真实 GitHub Release 与干净 VM 验收仍待 M11/M12/Gate 4，正式安装器尚未发布。

> 当前 `app/` 是**研发交付目录**，不是正式发布形态。目标发布物是 3 个资产：在线安装器、完整离线安装器、便携 ZIP（主载荷约 32.4MB，不含模型；模型按需下载），仓库/流水线/安装目录/运行时边界见 [`docs/architecture/voicelet-shipping/README.md`](docs/architecture/voicelet-shipping/README.md)。

```sh
# 从源码构建（需 Rust GNU 工具链 + gcc）
cargo build --release
# 产物 target/release/voicelet.exe，拷入 app/ 并补齐 runtime/ 与 ui/
```

### 依赖

- Windows 10/11 + WebView2 Runtime（Win10/11 通常已自带）。
- 识别运行时：sherpa-onnx v2.0.2（win-x64-shared）DLL 与 `sherpa-onnx-offline.exe`，置于 `app/runtime/`。
- 模型（三选一或并存，置于 `app/models/` 各自子目录，设置页可切换）：
  - SenseVoice-Small int8：约 166MB 下载 / 240MB 安装，`model.int8.onnx` + `tokens.txt`；
  - Qwen3-ASR-0.6B int8：约 878MB 下载 / 1.9GB 安装，含 conv_frontend/encoder/decoder/tokenizer；
  - FireRedASR2-CTC int8：约 520MB 下载 / 740MB 安装，`model.int8.onnx` + `tokens.txt`。
- VB-Cable 虚拟声卡（沿用 SayAll 链路时需要）。

## 使用

双击 `app/voicelet.exe`。**不要只复制 exe**：程序依赖同目录的 `WebView2Loader.dll`、`ui/`、`runtime/` 和 `models/`；移动程序必须复制整个 `app` 目录。只拿 exe 启动会弹“找不到 WebView2Loader.dll”的系统错误（Windows 加载器在程序主逻辑之前就失败），不是单实例或多开问题。同一 Windows 登录会话只允许一个 Voicelet 实例（不同目录副本也不行）：重复启动会在创建窗口/WebView/热键钩子之前发现已有实例，激活已有主窗（含托盘隐藏）后退出，不会出现两个托盘/两个热键钩子。没有测试豁免。首次打开进入全窗配置向导（下载模型→录热键→选设备→试说一句），完成后进入主界面。三款模型都支持在设置/首启中先确认模型名、体积和目标路径，再从官方 GitHub release 真实下载；下载模态框显示两位小数百分比、已下载/总量、实时速度，支持取消、换源与重试；同一源断线后可从 `.part` 续传，6 秒无数据提示“等待数据…”，30 秒低速或 40 秒无增长自动换源；不支持断点续传的源会保留断点并跳过，错误态可二次确认后“从头下载”；下载源提供 GitHub 官方 + gh-proxy.com + ghproxy.net 三个源，可手动选择、失败自动回退、下载中可换源，代理包按官方 sha256 校验，完成后按各自的必需文件校验（Qwen 校验 tokenizer 三件套，FireRed/SenseVoice 校验 onnx + tokens），下载成功才显示「已下载」并可切换。Qwen 官方一键包为 0.6B（1.7B 只有 ModelScope 多文件，未纳入一键下载）；FireRed 采用更快的 FireRedASR2-CTC（AED-L 版体积 1.5GB，未纳入）。配置写入使用 `config.json.tmp` + 原子替换，上一份保留为 `config.json.bak`；启动时主配置损坏会自动从备份恢复，避免热词/历史再次因半截文件丢失。之后按住全局热键（默认右Alt）说话，松开即识别并上屏。桌面浮层在 **设置 → 文字输出** 里用两个互斥开关选择：`语音条`（默认开）与 `文字预览框`（默认关），打开一个会自动关掉另一个；两个都关闭则桌面不显示浮层，主窗“最近一次识别”卡仍在。

- **语音条**：录音态是 150×30 胶囊，17 根实时电平柱 + 计时；按住后语音条先出现，波形约 30Hz 更新、60fps 绘制（先说后到的时间不再堆积在松键之后）。停录后录音层立即停画并隐藏，固定尺寸胶囊淡出、30×30 圆淡入（不再改 width/height），识别和实际打字全程转圈，**最后一个字投递完成**后才变成绿勾，停留 1 秒再淡出；失败是红色圆 + 白色 X（无文字），按没收到/设备错误/没听清分别停留 2.0/2.6/2.8 秒。没有检测到持续人声（静音/底噪/键盘敲击/嗡声）时不会送识别、不写历史，只显示“没收到声音 · 说话时间太短”，不会再上屏「嗯」；真实说“嗯，好的”等包含其它内容的句子不受影响。非录音态的透明区域不接管鼠标（点击直接落到桌面），录音时点胶囊可停止。
- **流式预览框（第一版，默认关闭）**：只允许剪贴板输出；热键触发即弹出，未说话时闪烁点，说话中由专用中英双语流式模型实时出字，并按停顿/语义即时补逗号、顿号；停录后离线模型定稿，热词强高亮、模型差异弱提示，默认用旧版“上浮模糊淡出”发送动画（绿勾 + 700ms，动画开始即粘贴；可切收拢发光/延迟粘贴，纸飞机已移除）写剪贴板+粘贴。位置可选任务栏上方或跟随光标（Win32 caret + UIA 兜底，取不到回退底部）。需要先下载约 458MB 预览模型（安装后约 475MB）；未下载时前后端硬拦截并引导下载；下载支持断点续传、自动换源、取消与重试，失败保留可读原因。最终上屏仍用主识别引擎+热词。当前生产默认关闭，粘贴落点/光标兜底仍需实机验收；预览模式下不会出现语音条。
- **文字后处理**：只有「自动标点/断句」一个开关：开=按停顿和语义补逗号、句末标点和长停顿换行；关=保留识别原文，不添加也不删除标点。汉语数字默认转阿拉伯（时间/数量/日期/电话/纯数字串；成语保留）；英文全大写 `HELLO→Hello`，API/CPU/URL 等常用缩写保留。说出的“逗号/句号/空格/换行”按原文保留，**不是语音口令**。设置 → 文字输出可关闭“自动标点/断句”“数字转阿拉伯”“英文首字母”。旧的「句尾标点」开关已移除，旧配置 `punc` 不再生效。
- **打字速度**：快/标准/慢约 80/22/7 字/秒（12/45/140ms/字，标点停顿同步缩放）；只对“模拟打字（直输）”生效。剪贴板粘贴是原子上屏，速度下拉会禁用并显示“打字速度（剪贴板不使用）”；预览模式同样禁用。
- 两个浮层都不抢输入焦点；隐藏侧会暂停波形/光标动画。

设置页“音频输入”提供手动“输入检测”：点击后才按所选设备严格打开一次输入流并立即释放，成功显示绿色“设备已连接”，失败显示红色“设备未连接”；不在后台自动监测或常驻占用麦克风，切页/换设备只复位为“点击检测”。


### 热词、纠错、输出与自启动

- **流式显影**：主窗“最近一次识别”卡按 Rare UI streaming-response 的逐词 blur→清晰、光标跟随；桌面文字预览框只展示剪贴板原子粘贴的结果（不伪造逐字输入）。只影响 Voicelet 自己的回显，外部软件里实际打进去的字无法加高斯模糊。

- **热词**：`wrong → word` 精确替换；拼音模糊支持同音、近音、多音字（仅 2 字以上纯汉字热词，`fuzzy` 可关）。SenseVoice 不支持解码期热词，UI 有明示。
- **学习闭环**：只在“识别历史”页手动修改文本时提取差异候选；点“采纳进词库”才写入热词。只使用本机历史，不上传、不训练模型；在别的软件里改字不会被学习。
- **文字输出**：直输失败且开启“失败回退”时，只把未输入的后缀改用剪贴板粘贴；粘贴失败会报错，不再假装成功。速度只在直输生效；剪贴板下为一次性粘贴，速度控件禁用。流式预览模式下最终粘贴由预览发送动画触发，粘贴前校验前台窗口，切走时只复制不粘贴。正常日志会记录 `上屏 N字 mode=… speed=… 用时…ms`。
- **英文首字母**：全小写词首字母大写；全大写词转 Title Case（HELLO→Hello、DON'T→Don't），API/CPU/URL/PDF 等常用缩写保留；URL、邮箱、代码/路径、数字/下划线/连字符和 GitHub/iPhone 等混合大小写词跳过，中文不动；默认开启，可在设置关闭。
- **悬浮球**：默认关闭；设置里开启/关闭、右键隐藏都会写入配置，重启保持状态。
- **开机自启动**：关于页开关，写 HKCU Run；登录后 `--autostart` 静默到托盘，不抢焦点。移动 app 后需重新开关刷新路径。

```sh
# 无 GUI 自检（识别链路 / 重采样管线 / 桌面语音条）
app\voicelet.exe --selftest
app\voicelet.exe --selftest-pipeline
app\voicelet.exe --bar-test   # 只弹语音条 6 秒；MINIVOCO_BAR_TEST_STATE=rec|busy|ok|err 可指定状态
app\voicelet.exe --bar-flow-test  # rec→busy→ok→err→hide 状态流转自检
app\voicelet.exe --bar-wav-test=<wav>  # 无主窗真实 WAV→ASR→打字→勾 自检
app\voicelet.exe --bar-wav-test=<wav> --overlay-test=preview|none  # 强制预览/无浮层做模式自检
```

自检/测试入口**不创建托盘图标、不安装全局键盘钩子**（`--bar-test/--bar-flow-test/--bar-wav-test/--type-test/--overlay-test`），避免测试脚本强杀后 Explorer 留下 ghost tray；需要真实热键的普通窗口测试用 `--no-tray` 只跳过托盘。

### 命令行（如有 CLI 才保留）

```sh
voicelet.exe                 # 启动图形界面（无控制台窗口）
voicelet.exe --selftest      # 识别+设备枚举自检
voicelet.exe --selftest-pipeline  # 48k→16k 重采样→识别→纠错 自检
voicelet.exe --bar-test      # 只显示桌面语音条，验证位置与波形
voicelet.exe --bar-flow-test # 语音条四态流转自检
voicelet.exe --bar-wav-test=F:\path\test.wav  # 真实 WAV 端到端自检（不建主窗）
voicelet.exe --overlay-test=bar|preview|none  # 测试时覆盖桌面浮层模式（生产按设置）
voicelet.exe --autostart     # 开机登录静默到托盘（由关于页开关写入注册表）
voicelet.exe --gate-selftest --gate-out=F:	mp\gate-selftest.txt  # 人声门禁只读自检（不建窗/托盘）
voicelet.exe --gate-test=F:\path	est.wav --gate-out=F:	mp\gate.json  # 只读查看 WAV 门禁特征
voicelet.exe --textnorm-selftest --textnorm-out=F:	mp	extnorm.txt  # 文字后处理纯文本自检
voicelet.exe --textnorm-test=F:\path	est.wav --textnorm-out=F:	mp	extnorm.json  # 只读查看识别+后处理结果
```

语音条录音的触发/波形/过渡/松键停止可复跑：先退出生产实例，再运行
`verifyar-ux-check.ps1 -OutDir <证据目录>`。它会启动隔离副本（`--no-tray`，保留全局热键钩子）、通过 CDP 在页面内采样并用 `keybd_event` 注入 AltLeft；输出 `ux-before.json` 与 60fps 录屏。真实音频轮需要机器已装 VB-Audio Virtual Cable，并传 `-Dev cable -Tone`：测试会把 880Hz 正弦播到 `CABLE In`、让副本录 `CABLE Output`，测完自动恢复测试副本配置。不要在生产运行时跑（脚本会拒绝，避免热键互相触发）。

## 项目结构

> 项目已于 2026-11-27 迁至 `D:\AAA\APP\Voicelet`，目录名与产品名统一为 Voicelet（原 MiniVoco）；exe 名为 `voicelet.exe`，`app/models` 已重建联接点指向项目内 `models`。

```text
Voicelet/
├── app/               # 当前研发交付目录：exe + loader + runtime/ + ui/ + models junction
├── src/               # 交付物源码：Rust 后端（main/audio/asr/correct/output/config）
├── Cargo.toml         # 依赖清单
├── prototype-html/    # 设计稿（视觉规范来源，非交付物）
├── verify/            # 构建/自检脚本（含 alignment、shipping-structure 检查）
├── docs/              # 文档索引、架构、ADR、证据、历史归档
├── reference/         # 第三方源码/包研读（非交付物）
├── models/            # 模型原件（app/models 为其 junction）
└── _tmp/              # 草稿纸，随时可删
```

明细与四类归属见 `操作规范.md` §一；正式发布结构见 [`docs/architecture/voicelet-shipping/`](docs/architecture/voicelet-shipping/)。

## 文档导航

| 想看什么 | 去哪 |
|---|---|
| 现在做到哪、下一步 | [`项目跟踪.md`](项目跟踪.md) |
| 缺陷台账 | [`BUG记录表.md`](BUG记录表.md) |
| 作业规范（目录/提交/版本/验收） | [`操作规范.md`](操作规范.md) |
| 变更记录 | [`CHANGELOG.md`](CHANGELOG.md) |
| 文档总索引 | [`docs/README.md`](docs/README.md) |
| 发布结构（目标态） | [`docs/architecture/voicelet-shipping/README.md`](docs/architecture/voicelet-shipping/README.md) |
| 历史与归档 | [`docs/archive/README.md`](docs/archive/README.md) |

## 路线图

- **当前：0.2.1-beta.2 公开预发布**：首启、预览可靠性、连续听写、拼音搜索、本地词库、模型说明浮层已落地；[Release v0.2.1-beta.2](https://github.com/ZPaqsdh/Voicelet/releases/tag/v0.2.1-beta.2) 已发布安装/便携三资产。Gate 4 的真人上屏、托盘退出、任务栏图标、DPI 与干净 VM 仍需签字，正式版不抢跑。进度表见 [`项目跟踪.md` §三](项目跟踪.md#三里程碑)。
- **M7 原生 UI 实验（已终止）**：B1/B2 原生地基与文本/输入曾通过自测，但 1:1 复刻无法在可接受时间内达到原版视觉；用户 2026-11-22 决定停止复刻，保留 WebView2 界面（ADR-005）。WebView 主窗已改为满窗无外边距/外阴影（BUG-041）；原生代码仅作历史实验，不再作为交付路径。

## 维护者

用户（产品负责人）— 通过千问工作助理会话协作；AI 负责实现与自测。

## 参与贡献

- 提问与报 bug：记入 `BUG记录表.md`（一 bug 一条），或在会话中直接提出。
- 是否接受 PR：公开前不接受外部 PR；公开后按 `操作规范.md` §十（发布后反馈与 PR 循环，未启用）执行。
- 提交前请读 `操作规范.md`（提交信息格式、版本规则、验收流程）。

## 许可证

本项目采用 [Apache License 2.0](LICENSE)。

- 项目代码：Apache-2.0。
- 第三方组件与模型：各自保留原许可证；发布包会附第三方声明与模型许可信息。
- 名称与图标：Apache-2.0 不授予商标许可；Voicelet 名称与图标的使用需另行确认。
- 界面视觉参考 Rare UI（MIT + Commons Clause + 署名），仅借鉴动效参数，未移植源码。

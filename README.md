# Voicelet

说话，字就出来。

Voicelet 是 Windows 上的本地语音输入工具。按住热键说话，松开后文字直接落到当前窗口；音频不出本机，识别只走 CPU，不碰显卡。

## 为什么做这个

我之前用过一个同类语音输入工具。2026-11-19 有两次，在我这台机器上，它开着 GPU（Vulkan）推理时出现了 RTX 3060 驱动 TDR 超时、屏幕黑闪、DWM 崩溃。

这里只记录我遇到的现象，不针对任何具体项目：同类工具可能已经修复了，也可能是我本机的驱动、设置或硬件组合问题。我没有说它们不能用，也没有把问题怪到作者头上；只是在我这台机器上，我不想再赌 Vulkan 这条路，所以自己做一个只走 CPU 的版本：识别用 ONNX Runtime，显卡完全不参与。

现在这套东西还在测试阶段。能用的部分已经能日常打字，不能用的部分我在下面写清楚，不藏着。

## 现在能做什么

- 按住右 Alt 说话，松开就上屏；也可以改热键。
- 三款离线模型可切换：SenseVoice-Small、Qwen3-ASR-0.6B、FireRedASR2-CTC。
- 模型在设置里下载，支持断点续传、换源、取消和重试。
- 桌面语音条、文字预览框二选一；预览框默认关闭，只走剪贴板。预览正文 1 行起步、最多 3 行，超出后向上滚动。
- 热词精确替换、拼音同音/近音纠正，识别历史里改过的词可以手动采纳进词库；专名/缩写按整词提取，纯大小写差异按不敏感学习。
- 自动标点/断句、中文数字转阿拉伯数字、英文首字母大写，都能单独关；千问、百度、千米这类词不会被误转成数字；ppt、api、html 这类缩写会恢复成 PPT、API、HTML。
- 纯数字、纯符号、过短内容不再单独拦确认，识别结果直接按正常流程上屏。
- 预览停录后先显示流式快速结果，再平滑换成离线定稿；短句也会立即补出草稿。
- 连续听写：上一段还在识别时可以继续下一段，结果按顺序补上，不丢前文。
- 关于页可以检查新版本；发现更新时给出下载入口，不自动安装。“减小动效”只停空闲呼吸点/光标闪烁，保留流式显影与发送动画。
- 窗口隐藏时 WebView 和动画不后台空转；预览引擎保留预加载，空闲用 Windows EcoQoS 降频。
- 便携版不写注册表；安装版有卸载器，卸载时可以选择保留或删除用户数据。

## 现在还不能做什么

- GPU（CUDA）和“自动”档还没做，目前只有 CPU。
- AI 润色只有研究文档，没有接进产品。
- 流式预览框还是第一版，默认关闭；粘贴落点和光标跟随还需要更多实机验证。长句后接短句偶尔会被 VAD 误判，已有预览结果兜底，仍需继续观察。
- 当前测试版没有代码签名，Windows SmartScreen 可能弹提示。
- 只在 Windows 10/11 x64 上验证过，别的系统没测。

## 下载

当前测试版：**v0.2.1-beta.1**

- [在线安装器](https://github.com/ZPaqsdh/Voicelet/releases/download/v0.2.1-beta.1/Voicelet-0.2.1-win-x64-setup-online.exe)：安装时下载程序主体，需要联网。
- [完整安装器](https://github.com/ZPaqsdh/Voicelet/releases/download/v0.2.1-beta.1/Voicelet-0.2.1-win-x64-setup-full.exe)：内置 WebView2，离线也能装，不含模型。
- [便携 ZIP](https://github.com/ZPaqsdh/Voicelet/releases/download/v0.2.1-beta.1/Voicelet-0.2.1-win-x64-portable.zip)：解压即用，不写注册表，不含模型。

安装版和便携版都不带模型。第一次打开会引导你选麦克风、下载模型、录热键，最后试说一句。模型下载会访问 GitHub 官方 release 或镜像，识别和历史都在本机。

校验文件在同一个 Release 里：`SHA256SUMS.txt`。下载后对一下，别只看文件名。

## 系统要求

- Windows 10 1803+ 或 Windows 11，x64。
- WebView2 Runtime。Win10/11 大多数机器已经自带；完整安装器会带离线安装包。
- 磁盘空间：程序约 32MB，模型另算（SenseVoice 约 240MB，Qwen 约 1.9GB，FireRed 约 740MB）。
- 想沿用 SayAll 无线麦链路的话，需要 VB-Cable；不用 SayAll 也可以直接用系统麦克风。

## 第一次打开

1. 先选麦克风来源：SayAll + CABLE，或者系统麦克风。
2. 选一个模型下载，或者指向已经下好的模型目录。
3. 录一个热键。默认右 Alt；如果另一个语音输入工具也占用右 Alt，两个软件会抢同一个键，先换键或退出其中一个。这不是谁的问题，就是热键冲突。
4. 在测试框里说一句话，确认文字真的进去了，再进主界面。

## 数据放在哪

便携版默认都把东西放在程序目录：

```text
Voicelet\
├─ Voicelet.exe
├─ runtime\       识别运行时
├─ ui\            界面
├─ models\        模型（首次下载后出现）
├─ config.json    配置
└─ data\          历史、日志、最后一次录音、WebView2 缓存
```

安装版会把程序目录和用户数据分开：程序在安装目录，配置/历史/日志/模型在 `%LOCALAPPDATA%\Voicelet`。移动便携版时，整个文件夹一起移动，不要只拿 exe。

## 从源码构建

需要 Rust GNU 工具链、gcc 和 WebView2 开发环境。

```sh
cargo build --release -p voicelet
cargo test --workspace
```

构建出来的 exe 不是完整运行目录。运行前要把 `app\ui`、`app\runtime`、`WebView2Loader.dll` 放到 exe 同级；打包脚本会处理这些：

```powershell
.\packaging\build.ps1 -Repo ZPaqsdh/Voicelet -Tag v0.2.1-beta.1 -Channel beta
```

## 反馈

- 用出问题：开一个 Issue，写清系统版本、Voicelet 版本、复现步骤、实际结果。不要贴个人音频或带隐私的截图。
- 想提功能：也开 Issue，先说清楚使用场景，不用先写代码。
- 安全问题：不要开公开 Issue，走 [SECURITY.md](SECURITY.md) 里的私密报告。

测试版肯定有毛病。能稳定复现的、影响上屏的、崩溃的，优先修。

## 许可证

代码 Apache-2.0。第三方组件、运行时和模型的许可证见 [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md)。Voicelet 名称和图标不随 Apache-2.0 授予商标许可，见 [TRADEMARK.md](TRADEMARK.md)。

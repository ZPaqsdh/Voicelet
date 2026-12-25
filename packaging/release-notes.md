# Voicelet 0.2.3 beta 5

0.2.3 的第五个测试版。**预览框换行更稳，SayAll 自动听不再把一句话切成两段或误弹“没听清”，内置基础词库升级到 v2**。仍然没有代码签名。

## 下载哪个

- [在线安装器](https://github.com/ZPaqsdh/Voicelet/releases/download/v0.2.3-beta.5/Voicelet-0.2.3-win-x64-setup-online.exe)：安装时下载程序主体，需要联网。
- [完整安装器](https://github.com/ZPaqsdh/Voicelet/releases/download/v0.2.3-beta.5/Voicelet-0.2.3-win-x64-setup-full.exe)：内置 WebView2，离线也能装，不含模型。
- [便携 ZIP](https://github.com/ZPaqsdh/Voicelet/releases/download/v0.2.3-beta.5/Voicelet-0.2.3-win-x64-portable.zip)：解压即用，不写注册表，不含模型。

三个包都不带模型，第一次打开会引导下载。

## 这次改了什么

- **预览框换行不再跳**：说话时预览文字从 1 行变 2 行、2 行变 3 行或回退时，旧字不再整块上下移动；超过 3 行仍在框内滚动。为保持旧字不动，单行时预览卡片的位置会比旧版略高。
- **SayAll 自动听收尾更稳**：自然停顿约 1 秒不会再把一句话切成两段，也不会刚定稿完又立刻弹出第二段预览；CABLE 真正归零后等约 1.8 秒定稿上屏（比上一版多等约 0.8 秒）。
- **极低电平不再弹报错**：只是轻微气声或误触时，直接静默忽略，不再弹出“没听清 · 再说一遍”。
- **内置词库 v2**：随包的两套基础词库升级为 AI/内容平台和办公常用专名各 20 条，并开启拼音模糊纠错，和本地已使用的版本一致。
- **版本**：0.2.3 beta 5。

## 这次能用什么

- 按住右 Alt 说话，松开上屏；也可以改成按一次开、再按一次关。
- 配合 SayAll 使用时打开设置 → 音频输入 → SayAll 模式；开启后自动跟随 SayAll 的语音流说话、停顿不切段，说完自动定稿上屏，不占用 Voicelet 自己的快捷键；关闭后恢复原热键。
- CPU、GPU 都能跑：Qwen3-ASR 0.6B 支持 DX12 显卡本地加速（热态约 0.12–0.18 秒/句，CPU 约 0.34–0.43 秒），GPU 出问题当前句自动回 CPU；设置 → 识别引擎 → 计算设备可选「自动 / CPU / GPU（DX12）」。
- SenseVoice-Small / Qwen3-ASR-0.6B / FireRedASR2-CTC 三选一；模型下载支持断点续传、换源、取消与重试。
- 语音条 / 流式预览框二选一；预览框默认关闭。
- 输入法式上屏为主通道，失败时回退剪贴板。
- 热词精确替换、拼音模糊匹配、历史修正学习、本地词库。
- 自动标点、数字转阿拉伯、英文句首大小写。

## 还没做好的

- 离线 Qwen 偶尔输出为空或偏短时仍会自动回退到流式终稿；自研 GPU 引擎与 CPU 在个别近音字上仍有差异，属已知量化容差观察项。
- AI 润色还没做。
- GPU 加速目前只支持 Qwen3-ASR 0.6B，其它模型与流式预览仍走 CPU；NVIDIA 已验证，AMD / Intel 未验证；拔驱动、设备丢失与长时间挂机仍待实机确认。
- 约 1 秒以内的极短句，流式模型偶尔 0 字，只能等离线定稿。
- 预览粘贴落点、UIA caret 的 Word/Office、多 DPI 尚未逐项签字。
- 干净 VM 无 WebView2 的场景还在补测。
- 当前包没有代码签名，Windows 可能提示“未知发布者”。

## 安装提醒

- 不要只拿 exe；同目录的 `runtime\`、`ui\`、`WebView2Loader.dll` 都要在。
- 如果另一个语音输入工具也占用右 Alt，两个软件会抢键，换一个键或退出其中一个即可。
- 安装版把配置/历史/模型放在 `%LOCALAPPDATA%\Voicelet`；便携版放在程序目录。

## 校验

Release 里有 `SHA256SUMS.txt`，下载后先对一下再安装。

## 反馈

问题、功能都走 [Issues](https://github.com/ZPaqsdh/Voicelet/issues)。

## 许可证

代码 Apache-2.0；第三方运行时/模型许可见 `THIRD_PARTY_NOTICES.txt`。名称和图标不随 Apache-2.0 授予商标许可。

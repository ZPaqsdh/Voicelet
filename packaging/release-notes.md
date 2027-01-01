# Voicelet 0.2.3 beta 7

0.2.3 的第七个测试版。**修复应用内更新提示把新版本显示成基础版本号的问题：现在会正确显示“发现新版本 v0.2.3-beta.7”**。应用内更新界面、红色更新提醒点、预览框抖动修复、音频不落盘、SayAll 触发修复等与 beta 6 相同。仍然没有代码签名。

## 下载哪个

- [在线安装器](https://github.com/ZPaqsdh/Voicelet/releases/download/v0.2.3-beta.7/Voicelet-0.2.3-win-x64-setup-online.exe)：安装时下载程序主体，需要联网。
- [完整安装器](https://github.com/ZPaqsdh/Voicelet/releases/download/v0.2.3-beta.7/Voicelet-0.2.3-win-x64-setup-full.exe)：内置 WebView2，离线也能装，不含模型。
- [便携 ZIP](https://github.com/ZPaqsdh/Voicelet/releases/download/v0.2.3-beta.7/Voicelet-0.2.3-win-x64-portable.zip)：解压即用，不写注册表，不含模型。

三个包都不带模型，第一次打开会引导下载。

## 这次改了什么

- **更新提示正确显示测试版版本号**：应用内检查更新发现新版本时会显示完整版本号（例如 v0.2.3-beta.7），不再只显示基础版本号 0.2.3；下载的更新包仍是完整安装器，校验方式不变。
- **本版同时用于验证真实上线源更新检查**：beta 6 的应用内更新可以从 GitHub 真实 Release 查到本版本，并带上更新说明、包大小与 SHA-256。
- **其余同 beta 6**：应用内更新界面（检查更新、更新说明卡片、应用内下载进度与网速、取消、SHA-256 校验、退出 Voicelet 并安装）、关于右上角红色更新提醒点、预览框不再整排抖动、说话音频不再落盘、SayAll 自动听触发更稳、关闭 SayAll 后顶栏显示立即恢复。
- **版本**：0.2.3 beta 7。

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

- **更新与安装的收尾还没完全做完**：安装器里的“安全升级”（自动检测并处理运行中的 Voicelet、备份旧版、失败回滚、写入真实校验值）还没做完；便携目录版通过应用内更新会走安装程序装成安装版，不会原地替换便携目录；更新清单的 Ed25519 签名校验也还没做；在线安装器目前仍需指定清单地址才能安装。
- **扩展窗口/页面接口还没做**；大版本更新要等这些功能都做好之后再做。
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

# Voicelet 0.2.3 beta 2

0.2.3 的第二个测试版。**按住说话不再被提前打断**：还没出声、句中停顿、按键抖动都不会再被自动停录或误弹「没收到声音」；松手稍等确认后才开始识别上屏。仍然没有代码签名。

## 下载哪个

- [在线安装器](https://github.com/ZPaqsdh/Voicelet/releases/download/v0.2.3-beta.2/Voicelet-0.2.3-win-x64-setup-online.exe)：安装时下载程序主体，需要联网。
- [完整安装器](https://github.com/ZPaqsdh/Voicelet/releases/download/v0.2.3-beta.2/Voicelet-0.2.3-win-x64-setup-full.exe)：内置 WebView2，离线也能装，不含模型。
- [便携 ZIP](https://github.com/ZPaqsdh/Voicelet/releases/download/v0.2.3-beta.2/Voicelet-0.2.3-win-x64-portable.zip)：解压即用，不写注册表，不含模型。

三个包都不带模型，第一次打开会引导下载。

## 这次改了什么

- **按住期间一直听**：之前无线麦 SayAll 模式下，按住约 2 秒没出声、或说到一半停顿 2 秒，会被当成「松开丢失」提前停录并弹「没收到声音 · 说话时间太短」；现在只要还按着就一直保持录音，按住几秒没开口、句中停顿、按键抖动都不停。
- **松手确认后才处理**：松手后等约 0.12 秒确认；期间又按下就当抖动/续按，继续同一段。彻底松开才开始识别上屏。
- **提示不再串台**：空按/短按的「没收到声音 · 说话时间太短」只会在这一句真正结束后提示一次，不会在下一句说话时冒出来。
- **两种用法一致**：无线麦 SayAll 与「键盘热键 + 系统麦克风」同样按上面的规则工作。
- **版本**：0.2.3 beta 2。

## 这次能用什么

- 按住右 Alt 说话，松开上屏；也可以改成按一次开、再按一次关。
- 配合 SayAll 使用时打开设置 → 音频输入 → SayAll 模式，自动接好 CABLE Output 与右 Alt。
- CPU、GPU 都能跑：Qwen3-ASR 0.6B 支持 DX12 显卡本地加速（热态约 0.12–0.18 秒/句，CPU 约 0.34–0.43 秒），GPU 出问题当前句自动回 CPU；设置 → 识别引擎 → 计算设备可选「自动 / CPU / GPU（DX12）」。
- SenseVoice-Small / Qwen3-ASR-0.6B / FireRedASR2-CTC 三选一；模型下载支持断点续传、换源、取消与重试。
- 语音条 / 流式预览框二选一；预览框默认关闭。
- 输入法式上屏为主通道，失败时回退剪贴板。
- 热词精确替换、拼音模糊匹配、历史修正学习、本地词库。
- 自动标点、数字转阿拉伯、英文句首大小写。

## 还没做好的

- 松手后多约 0.12 秒确认时间才开始处理（为了不把抖动/续按切断）。
- 按住期间完全没有任何声音且持续约 15 秒，会按“松开事件丢失”兜底停录（正常说话和短暂停顿不受影响）。
- GPU 加速目前只支持 Qwen3-ASR 0.6B，其它模型与流式预览仍走 CPU；NVIDIA 已验证，AMD / Intel 未验证；拔驱动、设备丢失与长时间挂机仍待实机确认。
- AI 润色还没做。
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

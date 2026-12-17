# Voicelet 0.2.3 beta 1

0.2.3 的第一个测试版。**CPU 和 GPU 都能跑，而且效果不错**：Qwen3-ASR 0.6B 新增 DX12 显卡本地加速，热态约 0.12–0.18 秒/句（CPU 约 0.34–0.43 秒，快 2–3 倍）；GPU 出问题自动回到 CPU，两条路都能用。仍然没有代码签名。

## 下载哪个

- [在线安装器](https://github.com/ZPaqsdh/Voicelet/releases/download/v0.2.3-beta.1/Voicelet-0.2.3-win-x64-setup-online.exe)：安装时下载程序主体，需要联网。
- [完整安装器](https://github.com/ZPaqsdh/Voicelet/releases/download/v0.2.3-beta.1/Voicelet-0.2.3-win-x64-setup-full.exe)：内置 WebView2，离线也能装，不含模型。
- [便携 ZIP](https://github.com/ZPaqsdh/Voicelet/releases/download/v0.2.3-beta.1/Voicelet-0.2.3-win-x64-portable.zip)：解压即用，不写注册表，不含模型。

三个包都不带模型，第一次打开会引导下载。

## 这次改了什么

- **CPU、GPU 都能跑**：Qwen3-ASR 0.6B 现在有两条本地管线——CPU（原有路径，没动）和 DX12 显卡加速（新），效果都不错：GPU 热态约 0.12–0.18 秒/句，比 CPU（约 0.34–0.43 秒）快 2–3 倍；连续 300 句压测 300/300 成功、结果一致。设置 → 识别引擎 → 计算设备 新增「自动（推荐）/ CPU / GPU（DX12）」三选一；首次加载约 3 秒、占显存约 1.3 GB，不额外下载模型或运行时，主程序反而比上版小一点。
- **GPU 出问题自动回 CPU**：GPU 没就绪、报错、超时或异常退出时，当前句自动改用 CPU 识别，识别不停。设置页显示 CPU / GPU 双管线状态（GPU 可用 / 预热中 / 异常已切 CPU / 不可用），异常时有「重试 GPU」；标题栏和关于页也能看到当前用 CPU 还是 GPU。
- **范围**：只有 Qwen3-ASR 走 GPU；SenseVoice、FireRed 与流式预览仍走 CPU。旧配置里的计算设备保持原值，要到 设置 → 计算设备 选「自动」或「GPU（DX12）」才会启用（新装默认自动）。
- **版本**：0.2.3 beta 1。

## 这次能用什么

- 按住右 Alt 说话，松开上屏；也可以改成按一次开、再按一次关。
- 配合 SayAll 使用时打开设置 → 音频输入 → SayAll 模式，自动接好 CABLE Output 与右 Alt。
- SenseVoice-Small / Qwen3-ASR-0.6B / FireRedASR2-CTC 三选一；模型下载支持断点续传、换源、取消与重试。
- Qwen3-ASR 可在 设置 → 计算设备 切「自动 / CPU / GPU（DX12）」，GPU 异常自动回 CPU。
- 语音条 / 流式预览框二选一；预览框默认关闭。
- 输入法式上屏为主通道，失败时回退剪贴板。
- 热词精确替换、拼音模糊匹配、历史修正学习、本地词库。
- 自动标点、数字转阿拉伯、英文句首大小写。

## 还没做好的

- GPU 加速目前只支持 Qwen3-ASR 0.6B，其它模型与流式预览仍是 CPU。
- GPU 需要支持 DX12 的显卡；NVIDIA 已验证，AMD / Intel 未验证；没有可用显卡时自动显示不可用并继续用 CPU。
- GPU 结果没有逐词时间戳，自动标点用纯文本规则（模型自带标点不受影响）。
- GPU 热路径做过 300 句连续压测（300/300 成功、无驱动重置）和两轮真机热键验证；拔驱动/设备丢失回 CPU 的极端场景、长时间挂机仍待实机确认。
- AI 润色没做。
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

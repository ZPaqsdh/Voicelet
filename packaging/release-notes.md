# Voicelet 0.2.3 beta 4

0.2.3 的第四个测试版。**无线麦（SayAll）自动跟随更省心，中文数字、断句和纠错大幅补齐，按住说话也更稳**。仍然没有代码签名。

## 下载哪个

- [在线安装器](https://github.com/ZPaqsdh/Voicelet/releases/download/v0.2.3-beta.4/Voicelet-0.2.3-win-x64-setup-online.exe)：安装时下载程序主体，需要联网。
- [完整安装器](https://github.com/ZPaqsdh/Voicelet/releases/download/v0.2.3-beta.4/Voicelet-0.2.3-win-x64-setup-full.exe)：内置 WebView2，离线也能装，不含模型。
- [便携 ZIP](https://github.com/ZPaqsdh/Voicelet/releases/download/v0.2.3-beta.4/Voicelet-0.2.3-win-x64-portable.zip)：解压即用，不写注册表，不含模型。

三个包都不带模型，第一次打开会引导下载。

## 这次改了什么

- **无线麦（SayAll）自动跟随**：打开设置里的 SayAll 模式后，自动跟随 SayAll 的语音流开始和结束，不用另选触发模式，也不占用 Voicelet 自己的快捷键；句中停顿不再被提前切段，SayAll 真正停流约 1 秒后定稿上屏。
- **按住说话更稳**：修正按住说话时偶发“假松手”导致提前上屏；预览框 2–3 字短句不再被模糊，超过 5 个可见字才模糊，停字半秒后恢复清楚。
- **中文数字更准**：两三个、两个三个、四十五六岁、一二百套、三五千、三四十万、一百几十次、几十万分之一 保持中文；三分之一→1/3、千分之三→3‰、万分之五→5‱、幺二三零六→12306、幺二七点零点零点幺→127.0.0.1、四S店→4S店、七乘二十四小时→7x24小时。
- **常用词不再被误转**：一个、三明治、五花肉、张三、统一、一贫如洗 等保持原样；十一点→11点、二十一个→21个、第一个→第1个 等数词边界正常转换。
- **断句与大小写**：之所以、理所当然、与此同时 等不再被误切；问句和句末标点更自然；GitHub、Skill、Agent、DeepSeek Harness 等按词库统一正确大小写，DSH 等英文热词按整词替换。
- **词库自动学习**：在识别历史里改字产生的纠错候选会自动并入热词库（设置里的“学习闭环”可关）。
- **版本**：0.2.3 beta 4。

## 这次能用什么

- 按住右 Alt 说话，松开上屏；也可以改成按一次开、再按一次关。
- 配合 SayAll 使用时打开设置 → 音频输入 → SayAll 模式；开启后自动跟随 SayAll 的语音流，不再占用 Voicelet 热键，关闭后恢复原热键。
- CPU、GPU 都能跑：Qwen3-ASR 0.6B 支持 DX12 显卡本地加速（热态约 0.12–0.18 秒/句，CPU 约 0.34–0.43 秒），GPU 出问题当前句自动回 CPU；设置 → 识别引擎 → 计算设备可选「自动 / CPU / GPU（DX12）」。
- SenseVoice-Small / Qwen3-ASR-0.6B / FireRedASR2-CTC 三选一；模型下载支持断点续传、换源、取消与重试。
- 语音条 / 流式预览框二选一；预览框默认关闭。
- 输入法式上屏为主通道，失败时回退剪贴板。
- 热词精确替换、拼音模糊匹配、历史修正学习、本地词库。
- 自动标点、数字转阿拉伯、英文句首大小写。

## 还没做好的

- SayAll 模式下 Voicelet 自己的热键会停用，只跟随 SayAll 的语音流；关闭 SayAll 模式恢复原热键。
- 预览框从 1→2、2→3 行换行时旧字会整体上移约 10–19px（已知，待修）。
- 离线 Qwen 偶发空/偏短时会自动回退到流式终稿；约 1 秒以内的极短句，流式模型偶尔 0 字，只能等离线定稿。
- GPU 加速目前只支持 Qwen3-ASR 0.6B，其它模型与流式预览仍走 CPU；NVIDIA 已验证，AMD / Intel 未验证；拔驱动、设备丢失与长时间挂机仍待实机确认。
- AI 润色还没做。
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

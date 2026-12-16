# Voicelet <基础版本> beta <N>

<基础版本> 的第 <N> 个测试版。<一句话概括本版主要变化（用户能感知的 1–2 件事）>。仍然没有代码签名。

## 下载哪个

- [在线安装器](https://github.com/ZPaqsdh/Voicelet/releases/download/v<基础版本>-beta.<N>/Voicelet-<基础版本>-win-x64-setup-online.exe)：安装时下载程序主体，需要联网。
- [完整安装器](https://github.com/ZPaqsdh/Voicelet/releases/download/v<基础版本>-beta.<N>/Voicelet-<基础版本>-win-x64-setup-full.exe)：内置 WebView2，离线也能装，不含模型。
- [便携 ZIP](https://github.com/ZPaqsdh/Voicelet/releases/download/v<基础版本>-beta.<N>/Voicelet-<基础版本>-win-x64-portable.zip)：解压即用，不写注册表，不含模型。

三个包都不带模型，第一次打开会引导下载。

## 这次改了什么

- **<改动标题>**：<用户能感知的变化，1–3 句；技术细节留给 CHANGELOG>。
- **<改动标题>**：<同上>。
- **版本**：<基础版本> beta <N>。

## 这次能用什么

- 按住右 Alt 说话，松开上屏；也可以改成按一次开、再按一次关。
- SenseVoice-Small / Qwen3-ASR-0.6B / FireRedASR2-CTC 三选一；模型下载支持断点续传、换源、取消与重试。
- 语音条 / 流式预览框二选一；预览框默认关闭。
- 输入法式上屏为主通道，失败时回退剪贴板。
- 热词精确替换、拼音模糊匹配、历史修正学习、本地词库。
- 自动标点、数字转阿拉伯、英文句首大小写。

## 还没做好的

- <本版特有的已知限制；没有就删掉本行>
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

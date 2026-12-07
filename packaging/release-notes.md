# Voicelet 0.2.0 beta 3

这是第三个测试版，按反馈把“纯数字待确认”整套流程去掉了。能日常打字，但还没到“闭眼推荐给所有人”的程度，先把已知问题写在前面。

## 下载哪个

- [在线安装器](https://github.com/ZPaqsdh/Voicelet/releases/download/v0.2.0-beta.3/Voicelet-0.2.0-win-x64-setup-online.exe)：安装时下载程序主体，需要联网。
- [完整安装器](https://github.com/ZPaqsdh/Voicelet/releases/download/v0.2.0-beta.3/Voicelet-0.2.0-win-x64-setup-full.exe)：内置 WebView2，离线也能装，不含模型。
- [便携 ZIP](https://github.com/ZPaqsdh/Voicelet/releases/download/v0.2.0-beta.3/Voicelet-0.2.0-win-x64-portable.zip)：解压即用，不写注册表，不含模型。

三个包都不带模型。第一次打开会引导下载。

## beta 3 改了什么

- 去掉纯数字/符号/过短内容的“待确认”：识别结果直接上屏，不再弹确认、不再拦。
- 移除设置页的“纯数字/符号”和“过短内容”两项。
- 移除预览框的确认/复制/丢弃按钮、主窗待确认横幅和历史“待确认”标记。
- 保留 beta 2 的数字单位词修复：千问、百度、千米、千克、十字、百姓、万能不再被误转。
- 保留长句后短句的预览结果兜底。

## 这次能用什么

- 按住热键说话，松开上屏；默认右 Alt。
- SenseVoice-Small / Qwen3-ASR-0.6B / FireRedASR2-CTC 三选一。
- 模型下载支持断点续传、换源、取消、重试。
- 语音条 / 文字预览框二选一；预览框默认关闭。
- 热词、拼音同音/近音、历史学习候选。
- 自动标点、中文数字转阿拉伯、英文首字母大写。
- 纯数字/符号/过短内容先“待确认”，不直接上屏。
- 安装器、卸载器、便携版；卸载可选保留或删除数据。

## 还没做好的

- GPU（CUDA）和自动档没做，目前只有 CPU。
- AI 润色没做，只有研究。
- 预览框还是第一版，默认关闭；粘贴落点和光标跟随还要更多实机验证。
- 干净 VM 无 WebView2 的场景还在补测。
- 当前包没有代码签名，Windows 可能提示“未知发布者”。

## 安装提醒

- 不要只拿 exe；同目录的 `runtime\`、`ui\`、`WebView2Loader.dll` 都要在。
- 如果另一个语音输入工具也占用右 Alt，两个软件会抢键，先换键或退出其中一个；这是热键冲突，不是哪一方的问题。
- 安装版把配置/历史/模型放在 `%LOCALAPPDATA%\Voicelet`；便携版放在程序目录。

## 校验

Release 里有 `SHA256SUMS.txt`。下载后先对哈希，再安装。

## 反馈

问题、功能都走 [Issues](https://github.com/ZPaqsdh/Voicelet/issues)。安全问题看 [SECURITY.md](https://github.com/ZPaqsdh/Voicelet/blob/main/SECURITY.md)，不要开公开 Issue。

## 许可证

代码 Apache-2.0；第三方运行时/模型许可见 `THIRD_PARTY_NOTICES.txt`。名称和图标不随 Apache-2.0 授予商标许可。

# Voicelet 0.2.1 beta 2

0.2.1 的第二个测试版。这次补齐预览可靠性、拼音搜索、本地词库和模型说明浮层；仍然没有代码签名。

## 下载哪个

- [在线安装器](https://github.com/ZPaqsdh/Voicelet/releases/download/v0.2.1-beta.2/Voicelet-0.2.1-win-x64-setup-online.exe)：安装时下载程序主体，需要联网。
- [完整安装器](https://github.com/ZPaqsdh/Voicelet/releases/download/v0.2.1-beta.2/Voicelet-0.2.1-win-x64-setup-full.exe)：内置 WebView2，离线也能装，不含模型。
- [便携 ZIP](https://github.com/ZPaqsdh/Voicelet/releases/download/v0.2.1-beta.2/Voicelet-0.2.1-win-x64-portable.zip)：解压即用，不写注册表，不含模型。

三个包都不带模型。第一次打开会引导下载。

## 这次改了什么

- **模型说明浮层**：鼠标停在识别引擎的模型上，显示用途/强项/弱项；原模型列表名称、快/准点、已下载按钮和行高间距不变。默认逐词出现 + 小光标 + 行间连续移动；开启“关于 → 减小动效”或系统减少动效时静态直出，不新增开关。
- **预览可靠性**：修 WebView 未就绪时 arm 丢失、旧隐藏定时器覆盖新句、0 partial 不回填草稿；预览模型升级为 X-ASR 160ms 中英流式 int8（约 134MB，旧模型可回退）。
- **连续听写 / 快速结果**：上一段还在识别时可以继续下一段；停录先显示“快速结果”，离线定稿平滑替换；短句 live final 也会补草稿。
- **拼音搜索**：热词支持全拼/首字母查询（qianwen/qw → 千问）；热词表显示自动拼音，导出带拼音列，旧导入格式兼容。
- **本地词库**：词包独立成对象，内置基础聊天/办公包；可启停、查看词条、删除、导入；手动热词优先。
- **文本规则**：数字只转数字，单位保留中文（五公里→5公里、五两→5两、千米/千克不拆）；单字“两”保留；英文改句首大小写；取消长停顿自动换行。
- **热词页说明**：正确词填汉字、拼音自动生成；新增“模型支持情况”（三家上屏模型支持精确替换和拼音模糊，不支持解码期热词；流式预览 X-ASR 只做精确替换）。

## 这次能用什么

- 按住热键说话，松开上屏；默认右 Alt。
- SenseVoice-Small / Qwen3-ASR-0.6B / FireRedASR2-CTC 三选一。
- 模型下载支持断点续传、换源、取消、重试。
- 语音条 / 文字预览框二选一；预览框默认关闭。
- 热词、拼音同音/近音、历史学习候选、本地词库。
- 自动标点、中文数字转阿拉伯、英文首字母大写。
- 安装器、卸载器、便携版；卸载可选保留或删除数据。

## 还没做好的

- GPU（CUDA）和自动档没做，目前只有 CPU。
- AI 润色没做，只有研究。
- 英文实时预览 partial 较弱，离线英文识别正常。
- 约 1 秒以内的极短句，流式模型可能 live final=0，只能等离线定稿。
- 预览粘贴落点、UIA caret 的 Word/Office、多 DPI 还没逐项签字。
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

# Voicelet 0.2.2 beta 2

0.2.2 的第二个测试版。这次把上屏方式换成了输入法直输，重做了设置界面，并把托盘和任务栏的点击逻辑补齐。仍然没有代码签名。

## 下载哪个

- [在线安装器](https://github.com/ZPaqsdh/Voicelet/releases/download/v0.2.2-beta.2/Voicelet-0.2.2-win-x64-setup-online.exe)：安装时下载程序主体，需要联网。
- [完整安装器](https://github.com/ZPaqsdh/Voicelet/releases/download/v0.2.2-beta.2/Voicelet-0.2.2-win-x64-setup-full.exe)：内置 WebView2，离线也能装，不含模型。
- [便携 ZIP](https://github.com/ZPaqsdh/Voicelet/releases/download/v0.2.2-beta.2/Voicelet-0.2.2-win-x64-portable.zip)：解压即用，不写注册表，不含模型。

三个包都不带模型，第一次打开会引导下载。

## 这次改了什么

- **输入法式上屏**：定稿优先通过 Windows TSF（自研最小输入法服务）提交文字，不模拟键盘，也不依赖 Ctrl+V；提交后还原原来的输入法，目标窗口不支持时回退剪贴板。
- **流式预览框**：说话时边识别边出字，预览阶段也走拼音模糊纠错；松手后用所选识别引擎在进程内定稿，预览框的勾和真正上屏同步。
- **界面重做**：按钮、开关、分段控件换成非线性弹簧动效，支持“减小动效”；原生下拉换成自绘下拉（输入设备、预览位置、发送动画、下载源、首启设备）；文字输出改为“语音条 / 流式预览框”两张互斥卡片，发送动画新增“保留动画”；识别引擎模型说明增加“占用”（内存/显存、下载/安装体积）。
- **托盘与任务栏**：左键点托盘图标切换主窗口显示/隐藏，快速双击只切一次，右键打开菜单；点任务栏按钮可以最小化/恢复。
- **启动更快**：录音器启动时预热，录音开始就绪约 20ms，第一帧音频约 22ms；离线模型在预览引擎就绪后再加载，不拖慢首字。
- **版本**：0.2.2 beta 2。

## 这次能用什么

- 按住右 Alt 说话，松开上屏；也可以改成按一次开、再按一次关。
- SenseVoice-Small / Qwen3-ASR-0.6B / FireRedASR2-CTC 三选一；模型下载支持断点续传、换源、取消与重试。
- 语音条 / 流式预览框二选一；预览框默认关闭。
- 热词精确替换、拼音模糊匹配、历史修正学习、本地词库。
- 自动标点、数字转阿拉伯、英文句首大小写。

## 还没做好的

- GPU（CUDA）和自动档没做，目前只有 CPU。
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

问题、功能都走 [Issues](https://github.com/ZPaqsdh/Voicelet/issues)。安全问题看 [SECURITY.md](https://github.com/ZPaqsdh/Voicelet/blob/main/SECURITY.md)，不要开公开 Issue。

## 许可证

代码 Apache-2.0；第三方运行时/模型许可见 `THIRD_PARTY_NOTICES.txt`。名称和图标不随 Apache-2.0 授予商标许可。

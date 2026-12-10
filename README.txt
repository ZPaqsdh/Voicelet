Voicelet 0.2.1 测试版（beta 2）
================================

这是一个 Windows x64 的本地语音输入测试版。

第一次使用
----------
1. 双击 Voicelet.exe。
2. 按向导选麦克风、下载模型、录热键。
3. 在测试框里说一句话，确认文字进入，再进主界面。
4. 按住热键说话，松开后文字上屏。

注意
----
- 不要只复制 Voicelet.exe；同目录的 runtime\、ui\、WebView2Loader.dll 都要在。
- 模型不在安装包里，第一次打开时下载。
- 流式预览模型为低延迟中英模型（约 134MB）；旧版模型仍可回退，设置页会提示升级。
- 便携版不写注册表；安装版可以在设置里卸载。
- 当前版本没有代码签名，Windows 可能提示“未知发布者”。
- 数据和日志都在本机，不上传音频。

数据位置
--------
便携版：程序目录下的 config.json、data\、models\。
安装版：%LOCALAPPDATA%\Voicelet。

反馈
----
https://github.com/ZPaqsdh/Voicelet/issues

许可证
------
Apache-2.0。第三方组件与模型见 THIRD_PARTY_NOTICES.txt。

# Security Policy

## Supported versions

| Version | Support |
|---|---|
| 0.2.x beta | 尽力修，测试期不承诺 SLA |
| 0.1.x and older | 不再支持 |

## Reporting a vulnerability

请不要开公开 Issue。

优先用 GitHub 的私密漏洞报告：

1. 打开仓库的 **Security** 标签。
2. 选择 **Report a vulnerability**，或新建一个 draft security advisory。
3. 写清：Voicelet 版本、Windows 版本、复现步骤、影响、必要日志。

如果 GitHub 的私密报告不可用，可以在仓库 Issue 里只写“有安全问题，请私聊”，不要贴细节。

## What to include

- 能稳定复现的步骤。
- 出问题的 exe 哈希（如果有）。
- 相关日志片段，去掉个人路径、用户名、音频内容。
- 你希望怎么修，或者你已经验证过的绕行办法。

## What to expect

测试期由维护者个人处理，通常 7 天内会先确认收到。修好之前，请不要公开细节。第三方运行时（WebView2、sherpa-onnx、ONNX Runtime）的问题，也欢迎先告诉我们，必要时一起转上游。

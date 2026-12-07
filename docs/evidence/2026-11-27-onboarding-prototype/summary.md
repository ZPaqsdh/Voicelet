# Voicelet 首启引导 · 网页样板 v1

> 日期：2026-11-27 ｜ 性质：**交互样板，非生产版本** ｜ 不改产品代码、不接真实模型/麦克风/SayAll。
>
> 样板文件：[`prototype-html/onboarding-v1.html`](../../../prototype-html/onboarding-v1.html)

## 表现

- 四页顺序：**欢迎 → 麦克风 → 模型 → 测试**；通过测试后进入完成状态。
- 欢迎页：隐私三句、环境检查（WebView2/系统/目录/磁盘）、无跳过。
- 麦克风页：SayAll 无线麦（第三方链路）与系统麦克风两条路径；设备检测/波形/失败态；检测通过后波形为**单一红色**；不复制 SayAll 遥控器配对。
- 模型页：只留一句“支持 SenseVoice / Qwen3 / FireRed；默认只安装 SenseVoice-Small”，不再列三行模型表；主路径是**打开本机模型文件夹**（实际文件夹选择已用夹具验证），自动识别模型类型并校验；**默认模型下载区块首屏直接可见**，选中本机模型后隐藏、清除后恢复；失败/重试/换源保留。
- 测试页：当前热键（默认右 Alt，可演示换键）、输出方式、测试按钮、**测试结果对话框**。
  - 只有模拟输出把文字真的写进文本框才显示“已通过”，并允许“完成并进入”。
  - 复选框可演示“只识别成功、未写入测试框”的失败态。
- 完成状态：显示使用提示（按住说话、关闭到托盘、可重跑向导）和样板识别结果。
- 明暗主题、关闭/重置样板、日志目录占位、键盘焦点/只读测试框。
- 图标已统一到 app/Lucide sprite：checkline 未通过为空圆、通过为对勾圆；按钮图标不会被动态文本覆盖。

## 交互门禁

| 门禁 | 通过条件 | 失败表现 |
|---|---|---|
| 欢迎 | 环境无阻断 | 模拟 WebView2 缺失时禁用“开始配置” |
| 麦克风 | 当前路径检测通过 | 显示可读原因，继续禁用 |
| 模型 | 校验通过 | 失败卡，重试/换源/导入，继续禁用 |
| 测试 | 文字真的出现在测试对话框 | 只显示识别结果、文本框为空时不允许完成 |
| 跳过 | **无跳过** | 关闭页面重开仍在首启 |
| 重跑 | 设置页入口（占位） | 不影响已完成状态 |

## 验证

无头 Edge 检查：**18/18 通过，0 失败，0 页面控制台错误**。其中模型首屏断言：无三行模型表、下载区块可见、下载按钮在视口内可操作；麦克风断言：检测后 24 根波形为同一红色、页面不再出现“电平”。

覆盖：

1. 欢迎初始门禁
2. 环境阻断/恢复
3. 明暗主题
4. 麦克风初始门禁
5. SayAll 失败门禁
6. SayAll 检测通过
7. 系统麦克风路径
8. 模型初始门禁
9. **本机模型文件夹选择（真实文件夹夹具）**
10. 模型模拟下载
11. 模型失败与重试
12. 热键演示换键
13. 测试失败门禁
14. 测试成功门禁
15. 完成状态
16. 760 宽无横向溢出
17. 520 宽无横向溢出
18. 控制台零错误

图标/文字对齐：**49 组，0 失败**；45 组小图标最大偏差 0.59px（≤0.75），4 组大图标最大偏差 0.91px（≤2）。  
S7 静态自测：**PASS-WITH-RISK，0 P0/P1，0 suspected，pass_line=true**；静态通道未覆盖读屏、320px/200%、键盘全路径与并发。

## 证据

- [`verify.json`](verify.json)：结构化结果
- [`verify-run.txt`](verify-run.txt)：原始检查输出
- 截图：
  - `01-welcome-light.png`
  - `02-welcome-blocked.png`
  - `03-welcome-dark.png`
  - `04-mic-sayall.png`
  - `05-mic-sayall-ready.png`
  - `06-mic-system-ready.png`
  - `07-model-idle.png`
  - `07b-model-local.png`
  - `08-model-downloading.png`
  - `09-model-ready.png`
  - `09b-model-error.png`
  - `09c-model-retry-ready.png`
  - `10-test-fail.png`
  - `11-test-success.png`
  - `12-done.png`
  - `13-welcome-760.png`
  - `14-welcome-520.png`
  - `icon-alignment/`：49 组对齐 JSON、S7 results.json、图标重绘说明

## 未覆盖 / 边界

- 所有下载、识别、设备、波形、热键都是**演示数据**；不连接真实服务。
- 未实现真实 SayAll 启动/状态读取、真实 macOS/Windows 设备枚举、真实全局热键、真实 SendInput/剪贴板写入。
- 未在 760/520 下逐页截图全部状态；已覆盖欢迎页和整体无横向溢出。
- 真实文件夹选择只用 SenseVoice 夹具验证；Qwen 的 tokenizer 子目录、FireRed 的分类未用真实夹具复测。
- 未改 `app/ui/index.html`、`src/`、`config.json`、`models/`、`data/`。
- 用户肉眼验收通过后，才决定是否落 `app/ui`；真实测试需新增“输出完成”信号和测试对话框焦点保护。

## 复跑

```powershell
node F:\MiniVoco\verify\onboarding-prototype-check.js
```

或直接打开 `prototype-html/onboarding-v1.html`，按“开始配置”点击走查。

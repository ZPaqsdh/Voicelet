# 证据索引

> 证据只记“能复现的事实”，不替代 `项目跟踪.md` 的进度或 `BUG记录表.md` 的缺陷描述。
> 命名：`docs/evidence/<YYYY-MM-DD>-<slug>/`；文件用 `01-状态.png`、`02-结果.json` 这类能看出步骤的名字。
>
> **2026-12-08 证据瘦身**：完整证据（1,267 个文件、91MB）已归档到
> `D:\AAA\APP\_archive\voicelet-20261208\evidence-full`；仓库只保留被文档引用的 104 个文件。
> 需要查旧截图/日志时从该归档取，不再把测试过程产物提交到 Git。

## 保留的证据目录

以下目录是被当前文档实际引用的最小集合：

- [`2026-11-21-bar/`](2026-11-21-bar/)：150×30 语音条基线
- [`2026-11-21-ui-audit/`](2026-11-21-ui-audit/)：首轮 UI 审计截图
- [`2026-11-21-voicetype-probe/`](2026-11-21-voicetype-probe/)：VocoType 探测事实
- [`2026-11-23-adversarial-fix/`](2026-11-23-adversarial-fix/)：对抗测试修复截图
- [`2026-11-23-config-singleton/`](2026-11-23-config-singleton/)：单实例/配置证据
- [`2026-11-23-feature-audit/`](2026-11-23-feature-audit/)：功能审计日志
- [`2026-11-23-single-instance-verify/`](2026-11-23-single-instance-verify/)：单实例验证报告
- [`2026-11-23-voice-bar-states/`](2026-11-23-voice-bar-states/)：语音条状态说明
- [`2026-11-25-final-float-preview-download/`](2026-11-25-final-float-preview-download/)：浮层/预览下载最终验证
- [`2026-11-25-long-audio-hang/`](2026-11-25-long-audio-hang/)：长音频卡死日志摘录
- [`2026-11-25-preview-stream-lab-v2/`](2026-11-25-preview-stream-lab-v2/)：预览实验台 v2
- [`2026-11-26-doc-cleanup/`](2026-11-26-doc-cleanup/)：证据根部整理记录
- [`2026-11-26-icon-directions/`](2026-11-26-icon-directions/)：图标方向
- [`2026-11-26-long-audio-timeout/`](2026-11-26-long-audio-timeout/)：长语音超时看门狗
- [`2026-11-26-preview-punctuation/`](2026-11-26-preview-punctuation/)：预览实时标点
- [`2026-11-26-preview-square-recording/`](2026-11-26-preview-square-recording/)：预览录制标
- [`2026-11-26-rebrand-final/`](2026-11-26-rebrand-final/)：品牌迁移最终证据
- [`2026-11-26-remove-plane/`](2026-11-26-remove-plane/)：纸飞机动画移除
- [`2026-11-26-shipping-structure/`](2026-11-26-shipping-structure/)：发布结构图
- [`2026-11-26-visual-alignment/`](2026-11-26-visual-alignment/)：视觉对齐
- [`2026-11-27-doc-realignment/`](2026-11-27-doc-realignment/)：开发版优先顺序与文档检查
- [`2026-11-27-m11-bugfix/`](2026-11-27-m11-bugfix/)：M11 缺陷收口
- [`2026-11-27-onboarding-prototype/`](2026-11-27-onboarding-prototype/)：首启交互样板
- [`2026-11-27-onboarding-v1/`](2026-11-27-onboarding-v1/)：首启 v1 落 app
- [`2026-12-04-installer-ui-prototype/`](2026-12-04-installer-ui-prototype/)：安装器 UI 原型
- [`2026-12-08-beta2/`](2026-12-08-beta2/)：beta 2 数字单位词、预览待确认按钮、VAD 兜底
- [`2026-12-08-preview-3line/`](2026-12-08-preview-3line/)：预览正文固定 3 行、状态行独立、无滚动条
- [`2026-12-08-preview-prewarm/`](2026-12-08-preview-prewarm/)：启动预加载预览引擎，首键前引擎就绪
- [`2026-12-08-update-check/`](2026-12-08-update-check/)：更新检查纯函数、fixture 节流与关于页提示
- [`2026-12-10-preview-reliability/`](2026-12-10-preview-reliability/)：预览 0 字/arm 竞态/连续听写音频 seq；X-ASR 模型对比与 E2E
- [`2026-12-10-liang-word/`](2026-12-10-liang-word/)：单字“两”保留中文，未转 2
- [`2026-12-10-text-rules/`](2026-12-10-text-rules/)：数字/单位/英文三层规则与关键输出
- [`2026-12-11-pinyin-p0/`](2026-12-11-pinyin-p0/)：拼音模糊匹配 P0 提速与输出回归
- [`2026-12-11-pinyin-p1/`](2026-12-11-pinyin-p1/)：设置页全拼/首字母拼音搜索
- [`2026-12-11-pack-v1/`](2026-12-11-pack-v1/)：词包 v1 初版（已被本地词库取代）
- [`2026-12-11-local-lexicon/`](2026-12-11-local-lexicon/)：本地词库独立页、包对象化与内置基础包
- [`2026-12-12-model-tooltip/`](2026-12-12-model-tooltip/)：模型说明浮层、逐词/静态与行坐标回归
- [`2026-12-12-long-audio/`](2026-12-12-long-audio/)：Qwen 长音频 `Language.`、能力表分块与 20/35/50/113.5s 自检
- [`2026-12-14-toggle-mode/`](2026-12-14-toggle-mode/)：触发模式切换不重注册热键的日志与修复验证
- [`2026-12-14-quick-stream/`](2026-12-14-quick-stream/)：流式主识别提速、>60s 无感、去除 Alt/Esc 注入
- [`2026-12-15-ime-delivery/`](2026-12-15-ime-delivery/)：TSF 输入法式上屏接入（切换→提交→还原 HKL、超时回退、回归）
- [`2026-12-15-final-inproc/`](2026-12-15-final-inproc/)：进程内离线定稿 + 正式 UI 改版 + 预览勾与 TSF 上屏同步
- [`2026-12-15-tray-toggle/`](2026-12-15-tray-toggle/)：托盘左键切换显示/隐藏、双击合并、任务栏按钮最小化/恢复
- [`2026-12-15-release-0.2.2-beta.2/`](2026-12-15-release-0.2.2-beta.2/)：0.2.2-beta.2 预发布（三资产、校验、manifest）
- [`2026-12-15-hotkey-safety/`](2026-12-15-hotkey-safety/)：热键抬起补偿与修饰键清理（BUG-102 / BUG-103）
- [`2026-12-15-swallow-fix/`](2026-12-15-swallow-fix/)：偶尔吞字修复（BUG-104：VAD 裁剪、预览对照、修复后真机日志）
- [`2026-12-15-preload-ui/`](2026-12-15-preload-ui/)：模型预启动开关、预览字符级动效与纠错常亮、冷启动预热转场、热键按次评估
- [`2026-12-16-release-0.2.2-beta.3/`](2026-12-16-release-0.2.2-beta.3/)：0.2.2-beta.3 预发布（三资产、SHA256、manifest、包内校验）
- [`2026-12-16-sayall-mode/`](2026-12-16-sayall-mode/)：SayAll 模式（右 Alt 热键为主 + 500ms 预录 + 静音兜底；含 v1 失败根因、真实日志/录音证据、E2E、UI/首启）
- [`2026-12-16-release-0.2.2-beta.4/`](2026-12-16-release-0.2.2-beta.4/)：0.2.2-beta.4 预发布（SayAll 模式 + 模型并行预启动；三资产、SHA256、manifest、包内校验）

## 已归档（不在仓库）

以下目录只保留在 `evidence-full` 归档中，仓库内不再有对应文件：

- 2026-11-22 原生 UI B1/B2、WebView 窗口修复、模型/热词等
- 2026-11-23 其他浮层/托盘/下载过程证据
- 2026-11-24 流式预览/静音幻觉/文字后处理/标点速度
- 2026-11-27 项目迁移、来源记录
- 2026-11-28 Gate 4 自动项、Qwen/FireRed 真实推理
- 2026-12-07 三根分离、安装核心、三资产、版本一致性、签名、卸载、在线安装、取消、窗口图标

## 规则

1. 新证据只在**需要被文档引用**时进仓库；否则放 `_tmp/<日期>-<主题>/` 或归档，不提交。
2. 文档引用写项目内相对路径，例如 `docs/evidence/2026-11-26-shipping-structure/overview-light.png`。
3. 截图/录屏/日志属于测试产物，默认不入 Git；要留下必须在 `docs/evidence/README.md` 登记并说明引用它的文档。
4. 旧证据不跨项目引用；本项目自包含。完整旧证据从 `D:\AAA\APP\_archive\voicelet-20261208\evidence-full` 取。

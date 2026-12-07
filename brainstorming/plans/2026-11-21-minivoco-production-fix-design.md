# MiniVoco 生产版修复设计（2026-11-21）

## 背景
用户批评上一版交付物四个问题：①运行时带命令行窗口；②首启引导纯白；③把原型模板脚手架（原型验证页/横幅/脚注/模拟数据）直接做进软件；④大量控件不互通。要求按已定稿 UI 做真实软件，写完自测自修。

## 已确认决策（沿用，不再追问）
- UI 视觉/四页/首启向导/悬浮语音条/托盘 沿用定稿样板A；真实版只四页。
- 识别 sherpa-onnx SenseVoice(int8) CLI 子进程；录音 cpal WASAPI(CABLE Output)；热键 global-hotkey；上屏 SendInput Unicode + 剪贴板回退。
- 没有的功能先不做（LLM 润色/GPU/检查更新 隐藏；qwen/firered 下载诚实提示未开放）。

## 修复方案
1. 无控制台：交付 release 构建（windows_subsystem=windows）；识别子进程加 CREATE_NO_WINDOW。
2. 纯白引导：派生脚本补回 `let S=seed();` 声明（此前被 cut 吞掉导致整页脚本 ReferenceError）。
3. 去脚手架：pagehead/legend 保留为隐藏占位（托盘 handler 依赖），原型验证入口/演示页隐藏，标题改 MiniVoco，种子数据清空。
4. 控件互通：real_override.js 覆盖顶层全局函数（save/log/startRec/stopRec/outputText/copyText/addHotword/adoptCandidate/resetAll/exportHistory/switchEngine/downloadEngine/vnSim/refreshChips/托盘/电平/浏览），全部走真实 IPC；bridge.js 负责后端→前端（配置合并/设备列表/电平/内存/日志/结果）。
5. 真实 OS 托盘（tray-icon+muda）：打开主窗/开始停止/历史/退出；真实内存(GetProcessMemoryInfo)、真实日志写盘(data/logs/minivoco.log)。

## 验证
release 编译 → --selftest / --selftest-pipeline → 无头检查生产 UI 零报错+四页+向导弹出 → 启动截屏目检 → 交付。

---

内容由 AI 生成

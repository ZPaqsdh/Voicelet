# ADR-011：品牌重塑为 Voicelet

- 日期：2026-11-26
- 状态：已选定工作名；商标正式检索待办
- 相关：`docs/brand/naming-evaluation.md`、`docs/evidence/2026-11-26-icon-directions/`

## 背景

MiniVoco 没有 exe 图标、窗口图标；任务栏/Alt-Tab 是系统空白图标，托盘是代码画的 32px 麦克风，顶栏是通用麦克风 SVG。产品要面向全球市场、开源，现有名字与视觉不足以承担品牌识别。

用户约束：

- 不要动物，不要墨/笔/写（这是用嘴说，不是用手写），不要几何拼贴。
- 名字主体用英文；中文只做副标题/音译。
- 命名路线：短造词 + 功能副标题，参考社区与大厂。
- “重名”按**同类产品不重名**执行；无关行业同名、0 星 GitHub 仓库不构成一票否决；正式商标检索在发布前完成。

## 决策

### 名字

- 显示名：**Voicelet**
- slug：`voicelet`（exe/crate/注册表/日志）
- 副标题：`Voicelet — Local voice typing for Windows`
- 中文副标题：`Voicelet · 本地离线语音输入`
- 标语：`Say it. It's written.` / `说完，字就到了。`

理由：

- `voice + -let`：a little voice；直接对应“用嘴说”，不是写。
- 8 字母、2 音节，英语可读可拼；中文不需要另造品牌。
- 同类听写/语音输入/TTS/语音助手产品无同名；GitHub `@voicelet` 空闲；npm/PyPI 无包。
- Oracle 旧版 Portal Server 有 “Voicelet” 邮件语音功能，但不是听写产品；按已确认口径进入法务复核，不直接淘汰。
- 风险：voice 前缀常见；正式商标检索未做；若法务否决，按同一口径换名，图标不绑死名字。

### 图标

- 方向：**D2 Speech Bubble 话泡角色**。
- 造型：墨黑圆角方块 + 纸白话泡 + 两只眼睛 + 微笑 + 右侧声波；话泡尾巴是“说出来的字”。
- 尺寸：16/20/24/32 用简化版（无微笑/无侧波），40/48/64/128 用中间版（微笑 + 一道侧波），256 用完整版（微笑 + 两道侧波）。
- 16px 自测：话泡 + 尾巴 + 双点眼可读；D0 麦克风、D1 对讲机也通过；D3 耳朵 16px 像逗号/问号，已淘汰。
- 资产：`assets/icon/voicelet-icon.svg`、`voicelet-glyph.svg`、`voicelet-icon-small.svg`、`voicelet-glyph-small.svg`、`voicelet-icon-mid.svg`、`voicelet-glyph-mid.svg`、`voicelet.ico`、`png/`、`tray/`。
- 红色 `#dc2626` 只做录音态，不做品牌色；静态 app 图标不带红点。

### 身份迁移

- 包名/exe：`minivoco` → `voicelet`，产物 `target/release/voicelet.exe`。
- 主窗标题：`Voicelet`；bar/orb/preview 标题同步。
- 单实例：新 exe 同时持有新互斥量 `Local\Voicelet-singleton` 和旧互斥量 `Local\MiniVoco-singleton` 一个版本周期；旧 exe 在新 exe 运行时无法起第二个实例。
- 自启动：旧 HKCU Run 值 `MiniVoco` 只在指向 `minivoco.exe` 时迁移到 `Voicelet`；陌生路径不覆盖；快照写 `data/rebrand-migration.json`。
- 日志：新 `data/logs/voicelet.log`；首次启动复制旧 `minivoco.log`，旧文件保留。
- 数据：`config.json`、`data/`、`models/` 目录名和字段名不变；`app/models` junction 不动。
- 安装目录 `F:\MiniVoco` 本阶段不重命名；避免 junction/自启动/任务栏固定项断裂。
- 图标：exe 资源 ID 1 内嵌多尺寸 ICO；主窗用 `WM_SETICON` 设 16/32；托盘用 `tray_icon::Icon::from_resource(1, (32,32))`。

## 未决事项

1. USPTO/EUIPO/CNIPA 类 9/42 正式商标检索；Oracle 同名是否构成风险需法务判断。
2. 若法务否决 Voicelet，按同一口径换名；图标可复用，字标/顶栏/EXE 名再改。
3. 代码许可证（建议 MIT OR Apache-2.0）与品牌资产许可/商标政策。
4. 安装目录是否迁移到 `F:\Voicelet`（另立任务，需处理 junction）。
5. 是否做英文 UI 本地化；本轮只做品牌与图标。

## 回滚

- 代码/UI：`_tmp/rebrand-backup-2026-11-26/`（exe/UI/config/Cargo.toml/src）。
- 旧 exe：`app/minivoco.exe` 保留；Gate 4 通过后才改名 `.legacy`。
- 自启动：`data/rebrand-migration.json` 快照或 UI 重新开关。
- 数据：从未改动。

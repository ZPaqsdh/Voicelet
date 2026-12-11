# verify 脚本目录

> 默认集只做静态/单测/只读检查；任何会启动 GUI 的脚本必须指向 `_tmp\verify-stage` 隔离副本，不碰生产 `app\config.json` 与用户历史。

## 分组

### G0 纯文件 / 默认集（不启动 GUI）

| 脚本 | 用途 |
|---|---|
| `app-integrity-check.ps1` | 校验 app 目录、版本信息、UI 品牌（只读） |
| `version-consistency.ps1` | Cargo/workspace/rc/关于页与三个 exe 的版本一致性（只读） |
| `doc-check.js` | 文档索引/路径/占位符检查 |
| `run-all.ps1` | 默认串跑 G0；`-Gui` 追加隔离副本回归 |

### G1 隔离副本

| 脚本 | 用途 |
|---|---|
| `_stage-voicelet.ps1` | 建 `_tmp\verify-stage`：复制 exe/ui/loader，runtime/models 用 junction |
| `single-instance-check.ps1` | 单实例/异根副本/隐藏窗恢复；测副本时传 `-ExePath _tmp\verify-stage\voicelet.exe` |
| `bar-states-shot.ps1` | 语音条 rec/busy/ok/err 四态截图 |
| `bar-click-through-check.ps1` | 透明 gutter 点击穿透、焦点、region |
| `bar-sync-wav.ps1` | WAV→ASR→打字→勾，输出 mp4/文本 |
| `preview-prod-check.js` | 生产预览框录制标与实时标点（CDP） |
| `preview-multiline-check.js` | 生产预览框 1/2/6 行文字不压状态行、六行内部滚动（CDP） |
| `preview-model-gate-check.js` | 无预览模型 stage：开关禁用、录音被拒、日志 rejected（CDP） |
| `numeric-gate-check.js` | 纯数字/符号待确认卡：确认/丢弃、设置项、不自动上屏（CDP） |
| `uninstall-ui-check.ps1` | 真实卸载器 MessageBox：保留/删除数据、程序根/卸载键清理（G1） |
| `textnorm-e2e.ps1`、`textnorm-speed-e2e.ps1` | 文字后处理/速度端到端（需 WAV + 记事本） |
| `asr-real-check.js` | Qwen/FireRed 真实推理对照（stage 副本 + `--textnorm-test` + transcript CER） |
| `bar-ux-check.ps1`、`preview-wav-sync.ps1` | 语音条/预览动效与 WAV 同步（需 ffmpeg） |

### G2 运行中 GUI（只读）

| 脚本 | 用途 |
|---|---|
| `ui-size-check.ps1` | 主窗 client 与 WRY_WEBVIEW 尺寸一致 |
| `window-icon-check.ps1` | 主窗图标句柄、APPWINDOW/非 TOOLWINDOW；任务栏/Alt+Tab 自动检查 |
| `tray-buttons.ps1`、`tray-hygiene-check.ps1` | 托盘按钮文本/数量/进程清单（读不到“点击退出”） |
| `voicelet-exit-cdp.js` | 通过 CDP 发 `exit` 命令，不是托盘菜单点击 |

### 按需无头 UI 检查（file:// + CDP，不启动 GUI）

| 脚本 | 用途 |
|---|---|
| `pack-page-check.js` | 本地词库页对象/启停/词条/文案 |
| `pinyin-search-check.js` | 热词全拼/首字母搜索 |
| `model-tip-check.js` | 模型说明浮层：默认逐词、减少动效静态、行间移动、键盘/Esc、搜索/滚动、原行坐标不变 |

这些脚本不属于 `run-all.ps1` 默认集，按需运行；每个脚本用独立 Edge profile，避免旧页面缓存。

### G3 需 WAV / 麦克风 / ffmpeg

`bar-sync-wav.ps1`、`bar-ux-check.ps1`、`preview-wav-sync.ps1`、`textnorm-e2e.ps1`、`textnorm-speed-e2e.ps1`、`voice-gate-check.ps1`。运行前先确认 VB-Cable / 测试 WAV / ffmpeg 可用。

### G4 历史/一次性（已移出仓库）

以下材料已于 2026-12-08 移到项目外归档 `D:\AAA\APP\_archive\voicelet-20261208\verify-historical\`，不再随仓库分发：

`build-app.js`、`build-prod.js`、`native-ui/*`、`A-*.html`、`RU-*`、`dom*`、`preview-lab-*`、`live-asr-spike.ps1`、`backup-deploy-punct-speed.ps1`、`cdp-*.js`、`*.png` 截图。需要查旧实验时从该归档取；不要把它们重新提交到 Git。

### 负向断言（保留旧名）

`app-integrity-check.ps1`、`voicelet-brand-cdp.js`、`voicelet-single-instance-test.ps1` 故意引用 `MiniVoco/minivoco` 验证“新版不含旧品牌/旧实例被拒”，不要改名。

## 常用命令

```powershell
# 默认安全集
powershell -ExecutionPolicy Bypass -File verify\run-all.ps1

# 默认集 + 隔离副本 GUI 回归
powershell -ExecutionPolicy Bypass -File verify\run-all.ps1 -Gui

# 单独建副本
powershell -ExecutionPolicy Bypass -File verify\_stage-voicelet.ps1

# 指定引擎的准备副本（Qwen/FireRed 真推理用）
powershell -ExecutionPolicy Bypass -File verify\_stage-voicelet.ps1 -Engine qwen
```

## Gate 4 人工项

以下无法由脚本代替，必须实机签字：托盘菜单“退出 Voicelet”点击、任务栏/Alt+Tab 图标、125/150/200% DPI、真人热键说话上屏、真实 SayAll 遥控器→CABLE 链路、真无 WebView2 干净 VM。

## 证据

- 正式证据：`docs/evidence/<日期>-<slug>/`
- 一次性调试：`_tmp/<日期>-<主题>/`
- 脚本测试输出：`_tmp/run-all/`
- `MINIVOCO_BAR_TEST_*` 环境变量是产品代码契约，不是旧名残留。

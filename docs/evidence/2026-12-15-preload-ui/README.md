# 2026-12-15 模型预启动开关 + 预览动效 + 冷启动预热转场（T81）

本轮把 Demo v7（`prototype-html/模型预启动与动效-Demo-v1.html`）落进正式代码，要求所有动效由真实状态/事件驱动，不写死假加载时长。

## 改动范围

- 关于页新增「模型预启动」开关（`#sw-preload`，`settings.preload_models` 默认 `true`）。
- `app/ui/preview.html`：字符级 partial diff（`.ch/.tx/.fresh/.lead/.j/.fix`）；同一个 `.card` 的冷启动预热编排（`__pvWarm` / `__pvWarmReady` / `stopWarm`）。
- 后端：`src/config.rs`、`src/offline_worker.rs`（`Cmd::Unload`）、`src/stream.rs`（`ArmCfg.warm`、`warm_ready`、`warm_failed`、`last_partial_hot`）、`src/textnorm.rs`（`format_preview_live_with_changes`）、`src/preview_diff.rs`（`hot_spans_for`）、`src/main.rs`（预启动开关、热键按次评估/再次按下停止、预览热词范围）。
- `verify/preview-demo-capture.js`、`verify/preview-prod-check.js`：部分结果节点查询 `.sw` 兼容 `.ch`。

## 关于页开关（真实 app CDP，`_tmp/ui-demo/cdp-about-shot.mjs`）

```text
ABOUT {"rowH":22,"lblW":110,"gap":12,"labelBox":19,"checked":true}
```

行高 22、标签宽 110、标签到开关间距 12，与「减小动效」行一致。

## 预启动开关真实行为（`_tmp/ui-demo/cdp-formal-test.mjs`）

真实 exe + WebView CDP（开关真实点击，配置真实落盘）：

```text
switchFound=true initCfg=true
关：offCfg=false  [preload] 模型预启动已关闭：已释放模型
   [asr] offline unload ok
冷启动 StartRec → preview card data-state=warming 54×54 radius=27px
   [preview] 流式引擎就绪 … → card data-state=listening 504×74 radius=14px
开：onCfg=true   [preload] 模型预启动已开启：后台预加载
热态 StartRec → card data-state=armed 504×74（不播预热开场）
```

测试结束把 `app/config.json` 的 `preload_models` 还原为 `true`。

## 预览动效（正式 `app/ui/preview.html` 无头 CDP，`_tmp/ui-demo/ego-preview-check.mjs`）

- `__pvWarm`：`state=warming`，54×54，radius 27px，spinner 可见。
- `__pvWarmReady`：约 260ms 时 `warm-expanded` 展开中（505×74）；逐字打出状态行（`mi` 进度 `1100`）；结束 `state=listening` 504×74 radius 14px，`.scaret` 回到行内起点（x=44）。
- partial 字符 diff：先 `"这个语音书入的预览框"`，再 `"这个语音输入的预览框，以后只让最新的一组词"` + hot `[[4,5]]`：
  - 原首字符节点仍是同一 DOM 节点（`sameFirst=true`）；
  - `.fix` 只落在「输」，背景 `rgb(254,243,199)`、文字 `rgb(180,83,9)`（常亮）；
  - `.lead` 只覆盖末尾「的一组词」，内部 `.j` 动画 `leadJitter`；旧字无动画（已播过 `chIn` 的节点 computed animationName 仍为 `chIn`，不会重播）。
- `__pvFinalizing`：`lead=0`，`fix=1` 保留；`__pvPartial` 在预热途中到达：`stopWarm` 取消编排并直接落到 `listening` 显示真实文字；`__pvReduceMotion(true)` 下 `__pvWarmReady` 直接终态 `listening`。

## 回归脚本

`verify/run-all.ps1`：RUN_ALL_PASS（cargo-fmt、cargo-test 143 全过、doc-check、app-integrity、version-consistency）。

无头预览回归（均 exit 0，`ok=true`）：

- `verify/preview-arm-race-check.js`
- `verify/preview-draft-check.js`
- `verify/preview-final-swap-check.js`
- `verify/preview-3line-check.js`

说明：`verify/preview-prod-check.js` / `verify/preview-multiline-check.js` 是 staged 真机脚本，依赖 `--bar-wav-test` 的 wav 自检时间窗。本机实测 CDP 注入时 overlay 仍处于 hidden（`html.reduce-motion`，窗口未显示，CSS 过渡不推进），marker 读到隐藏基线 7px/50%，且隐藏 WebView 的 `Page.captureScreenshot` 不返回；属于该脚本在本机的时序环境问题，本轮未改其断言，不做通过声明。功能以无头正式页与生产实例 CDP 结果为准。

## 回归修复：预览 `[object Object]`

现象：真实说话时预热结束后预览框显示 `[object Object]`。根因：`StreamOverlay::partial/draft` 把 `{text, hot}` 作为单个 JSON 对象传给 `__pvPartial(text, hot)`，前端 `String(text)` 得到 `[object Object]`。修复：改为 `__pvPartial(text, hot)`、`__pvDraft(text, [])` 两参数（`__pvFinal` 仍传对象，接口未变）。

真实 exe E2E（staged exe + 真实 CABLE WAV 录音 + CDP 读预览页）：

```text
before: state=hidden
states: warming → listening（首次 partial 到达即取消预热编排）
texts: "1234567我操 What the" → "…fucking" → "…death"
withText: state=listening, ch=32, fix=0, lead=4, meta="正在听…"
objObj=false
```

（该 WAV 电平未被 VAD 门禁接受，停录后为“没收到声音”；本次只验预览链路与 payload 形状。）

## 热键（代码 + 单测）

- 去掉 `WATCHDOG_OK` 永久禁用，改为每次录音 `rec_phys_seen` 评估；`hotkey_physically_down` 覆盖 Alt/Ctrl/Shift 通用 VK；录音中再次按下记录 `[hotkey] 录音中再次按下 → 停止`；钩子回调只写 `HK_OTHER_CANCEL_MS` 截止时间。
- 真实按键场景待用户实机复验（自动注入环境 `GetAsyncKeyState` 读不到物理键时只记 `[hotkey] 松开补偿本次不可用…`，不会误停）。

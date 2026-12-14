# 2026-12-15 进程内离线定稿 + 录音预热 + 拾音延迟

## 结果

- 最终上屏恢复使用所选引擎（进程内常驻，避免每次启动 `sherpa-onnx-offline.exe` 的冷加载）：`app/runtime/sherpa-onnx-c-api.dll`（v2.0.2 布局，重布局单测断言 504/624/64 字节与偏移 96/400/408/528 对齐）。
- 预览/长音频仍由流式 X-ASR 实时出字；松手后进程内离线定稿，与流式终稿 250ms 等待并行；默认预算 2200ms（`VOICELET_FINAL_BUDGET_MS` 可调/设 0 关闭），超时/失败/超长音频自动回退流式终稿。
- 热词/拼音纠错在最终定稿文本上照常执行（预览草稿 T77 已同步 fuzzy）。

## 实测（本机）

- `--selftest-offline-inproc=_tmp/quick-e2e/hotword-test2.wav --engine=qwen`（5.69s）：
  `warm_engine_ms=809`；`text=这个智能体可以帮我写技能，也可以整理开源项目。` → `final=这个 Agent 可以帮我写 Skill，也可以整理 GitHub。`；`changes=[词库]开源项目=>GitHub [词库]技能=>Skill [词库]智能体=>Agent`。
- `hotword-test.wav --engine=sensevoice`（3.38s）：`warm_engine_ms=66`，`fix=2`（技能/智能体）。
- 真实口述日志（部署后）：
  - `[rec] seq=1 started ready=21ms built=false dev=CABLE Output (VB-Audio Virtual Cable)`
  - `[stream] seq=2 第一帧音频 22ms（声卡到流）`（预热后稳态；重启后与模型加载并发时曾出现 377ms）
  - `[asr] final engine=qwen inproc=ok ms=1358 wait=1358ms audio=8660ms chars=37 stream_ref=true`
  - `[asr] final engine=qwen inproc=ok ms=609 wait=609ms audio=2850ms chars=16 stream_ref=true`
  - `[quick] stop→paste 666–852ms`（5s 内短句，含离线定稿与 IME 冷却回退）
- 日志 `[asr] offline preload ok engine=qwen threads=8 ms=3384`；启动后先预热流式预览、就绪后再预加载离线模型，避免两者抢 CPU（源码已延迟到 `PreviewEngine ok`/StartRec；运行中进程需下次重启生效）。

## 边界

- 离线定稿只在录音时长不超过所选引擎上限内启用（Qwen 20s / FireRed 48s；SenseVoice 无上限）；超长走流式终稿/原分段兜底，仍无时长限制。
- 进程内 Qwen 常驻内存约 1.5–1.9GB（实测工作集）；SenseVoice 约 0.1–0.3GB。
- 动效/自绘下拉 Demo v9 在 `prototype-html/文字输出-改版Demo-v1.html`（已浏览器校验），正式 UI 待用户看 Demo 后落盘。

## T79 正式 UI + 预览勾同步复核（04:40–04:46）

- 真实 app（pid 27476，CDP 9444）直接操作真实配置/设备/模型：
  - VSelect：设备=麦克风(USB Condenser Microphone)/CABLE Output（真实 devices 列表）；预览位置/发送动画（含新增 keep）；选项文字 scrollWidth==clientWidth（不留截断）；选 keep 后 config.json `preview_anim=keep`，回选 float 落盘；键盘 Home/Enter 生效。
  - 卡片互斥：点语音条 → config `desktop_bar=true, desktop_preview=false`、卡片 on/off 与开关同步；点回流式预览 → 还原 `bar=false, preview=true`。
  - 减小动效：真实 `#sw-reduce-motion` → `html.reduce-motion`、预览 CSS 过渡 0s、config `reduce_motion=true`，回切 false。
  - 模型介绍占用行：Qwen `运行需要占用内存/显存 1.50 GB · 空间：下载 0.88 GB / 安装 1.9 GB`（逐字显影 17 tokens）。
  - 文字处理三行：标签宽 110、间距 12、行高 23、开关左边界同列；浏览器 0 异常。
- 热词 WAV 真机 E2E（Notepad + CABLE + 右Alt，tsf 新进程加载 voicelet_ime3.dll）：
  - 热词纠错 3 处；最终文本 `这个 Agent 可以帮我写 Skill，也可以整理 GitHub。`
  - `[rec] seq=1 started ready=22ms built=false`、`第一帧音频 26ms`
  - `[ime] committed 34字 23ms`（t=9660）→ `[preview] delivered ok=true ms=57`（t=9692，+32ms）→ `anim done float` + `[preview] ui done ok=true`（t=10064，+372ms）
  - 预览 DOM 轮询：sending 全程 `check=none`；只在 t=10064 同时出现 `state=done, check=block`；此后 180ms 才收起。
  - 此前“勾先出、字晚 1–2s”的路径已消除（收不到 TSF 时也等真实回退落字后才打勾）。
- 备注：`app/data/last.wav` 被本次 E2E 实测音频覆盖（真实录音产物，未伪造）；`verify/preview-prod-check.js` 旧脚本在隐藏窗口截图耗时下与 bar-wav 自检竞争，需用长 delay 或更新脚本；`verify/reduce-motion-check.js` 已按新双版本契约更新（减动效下 nav transition=0s）。

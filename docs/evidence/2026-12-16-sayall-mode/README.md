# 2026-12-16 SayAll 模式（T82 重做：热键为主 + 预录补开头 + 静音兜底）

## 背景

用户用小米蓝牙遥控器 + SayAll（Windows 版，MIT）当麦克风输入。上一版「无线麦模式 v1」把链路做成了：Voicelet 吞掉 SayAll 的右 Alt、靠 CABLE Output 声音能量自动起停、并要求 SayAll 设「只传声音」。用户实测反馈：

- 开了这个模式后，按遥控器反而用不了了；
- 名字不能叫「无线麦」，软件英文名是 **SayAll**；
- 整个链路的逻辑没有搞对，要重新理清。

本版废弃 v1，按 SayAll 的真实行为重做，界面/配置/日志统一叫 **SayAll**。

## 根因（实测证据）

**SayAll 实际链路（本机 SayAll 1.9.19 + rc003-helper）**

```text
遥控器语音键（按住）
  → SayAll 虚拟键盘：右 Alt DOWN（flags=0x21，Virtual HID，不带 LLKHF_INJECTED）
  → 约 80~140ms 后：SayAll 音频写入 CABLE In 16ch → CABLE Output → Voicelet 采集
  ← 松开：音频先结束 → 约 140ms 后右 Alt UP
```

1. **生产日志** `app/data/logs/voicelet.log`：
   - 14:55:30–14:56:05 无线麦模式开启，用户按遥控器 5 次；钩子记录 `[hotkey] 无线麦模式接管：忽略热键 vk=0xA5 flags=0x21`，但 **0 次 `[wireless] 起录`**，也没有「音频流无帧」告警（说明监听帧在流，只是判定没触发）。
   - 14:56:11 用户关掉无线麦模式 → 14:56:13–14:56:43 同一遥控器、同样 SayAll 默认设置，右 Alt 热键路径立刻恢复正常（55 / 13 / 8 字上屏）。
2. **SayAll 诊断日志** `%LOCALAPPDATA%\SayAll\Logs\sayall-diagnostic.log`（UTC 06:55–06:56）：
   - 无线麦模式期间的每次按压都真实开了 `audio_stream phase=started endpoint_kind=virtual_cable`（session 87/92/101/103/104，时长 0.2~3.0s）；`voice_attempt tool=other path=report_layer` 同时模拟右 Alt。
   - 14:55 那几次 SayAll 量到的电平 rms -23.9 ~ -28.8 dBFS，比 14:56 正常说话（-14.7 / -15.4 dBFS）低约 10 dB（短按测试、声音更轻）。
   - 正常模式 session 105/106：`audio_session finish` 06:56:27.115 / 34.166，`synth:frame release` 27.253 / 34.302 → **右 Alt 松开比音频结束晚约 140ms**，按下比音频开始早约 80ms；热键信号天然包住整段语音。
3. **真实录音分析** `app/data/last.wav`（14:56 CABLE Output 实录，16k 单声道 2.91s）：
   - 整体 RMS **0.00749（-42.5 dBFS）**，峰值 0.0659；30ms 帧 RMS 中位数 0.0026、最大 0.0233；只有 33/97 帧超过 0.006，最长连续 10 帧。
   - 旧 `Detector` 要求连续 5 帧（150ms）超过 `max(floor×2.2, 0.006)`、静音 700ms 才收尾；合成 WAV 测试音（响、整段）能过，真实遥控器轻声说话够不到 → 当时的 E2E 通过是假象。

**结论**：SayAll 已经给出精确的按住/松开信号（右 Alt），v1 却把它吞掉、改靠能量猜按钮，还加了 150ms 起说确认 + 700ms 静音收尾，短按和轻声必丢；「只传声音」不是 SayAll 的实际状态，不该要求用户改 SayAll；界面叫「无线麦」也不对。

## 新链路（SayAll 模式）

```text
遥控器按住/松开 → SayAll 右 Alt DOWN/UP（系统钩子照常收到）
                → SayAll 音频（约 80ms 后开始）→ CABLE In 16ch → CABLE Output → Voicelet 常开采集

Voicelet（sayall_mode=true 且输入是 CABLE Output）：
  · 常驻监听线程：只维护最近 1s 环形缓冲（取 500ms 预录）、静音兜底、无帧看门狗；不再靠声音触发起录
  · 右 Alt DOWN → 原有 StartRec（热键路径原样保留）
        └─ 取环里最近 ≤500ms 作为 seed，喂 Recorder / LivePreview / 长音频（复用 start_with_preroll）
  · 右 Alt UP → 原有 StopRec（不加延迟；松键比音频结束晚约 140ms）
  · 兜底：录音中且持续静音 2000ms（有帧到达才计时，阈值 max(floor×1.3, 0.001)）→ 自动 StopRec
  · 无帧 3s（设备睡眠/断开）→ 空闲时重建录音器（5s 退避）
```

SayAll 保持默认设置（其他工具 → 右 Alt），不改它、不需要「只传声音」。

## 改动

- `src/config.rs`：`wireless_mode` → `sayall_mode`（`#[serde(default, alias = "wireless_mode")]`，旧配置键可读，保存写新键）；单测含旧键迁移。
- `src/wireless.rs` → `src/sayall.rs`（旧文件删除）：删除 `Detector` 自动起停状态机；新增 `SayallRing`、`SilenceTracker`、`reconcile`/`attach_to_recorder`/`take_preroll`、`monitor_loop`（预录环 + 静音兜底 + 无帧看门狗）；日志 `[sayall]`。
- `src/audio.rs` / `src/live_asr.rs`：复用已有 `MonitorFrame`/`set_monitor`/`start_with_preroll`，仅改注释。
- `src/main.rs`：
  - 删除 `Cmd::WirelessStart/Stop/Cancel/Rebuild`、`PendingWireless`、`WIRELESS_*` 与 `kbd_proc` 里的吞热键分支；恢复原热键路径（SayAll 虚拟 HID 的 `vk=0xA5 flags=0x21` 照常触发 DOWN/UP）。
  - 新增 `Cmd::SayallSilenceStop{gen,token}`、`Cmd::SayallRebuild{gen}`；`SAYALL_MODE/GEN/REC_TOKEN` 原子；`Shared.sayall_ring`。
  - `StartRec`：`sayall_mode && 设备名含 CABLE Output` 时取 500ms 预录 seed（日志 `[sayall] 预录 {}ms peak=..`），非空则 `start_with_preroll` 同时喂 Recorder/LivePreview/长音频；成功后写 `SAYALL_REC_TOKEN = rec_seq`；`StopRec`/`CancelRec` 清零。其他录音路径不变。
  - `SaveConfig`/`Reset`/启动/`prewarm_recorder` 改为 `sayall::reconcile` / `sayall::attach_to_recorder`；切配置不再强制停当前录音（只摘监听）。
  - 模型并行预启动（T82 后半）保持不变。
- `app/ui/index.html`：全页清除「无线麦」，统一 SayAll：
  - 设置「音频输入」改为「SayAll 模式」`#sw-sayall`：开启时找 CABLE Output（无则拒绝 + toast）→ 输入设备设为 CABLE Output、热键设为右 Alt、模式设为按住、`sayall_mode=true`；切到非 CABLE 设备自动关；手动把热键改离右 Alt 自动关并提示。
  - 首启保持 2 张 `.ob2-src-card`：SayAll 卡标题 `SayAll`，检测后 `dev=cable / 热键=右Alt / mode=hold / sayall_mode=true`；系统麦克风卡 `sayall_mode=false` 并优先非 CABLE 设备；文案改为「SayAll 保持默认（其他工具 → 右 Alt）即可」。

## 验证

- `cargo fmt --check` 通过；`cargo test --release` **150 passed / 0 failed**（含 sayall 5 项单测：环裁剪与 500ms 预录、rate 不匹配、2s 静音才触发、轻声说话不误停、断帧清零）。
- `verify/run-all.ps1` → **RUN_ALL_PASS**（cargo-fmt / cargo-test / doc-check / app-integrity / version-consistency）。
- staged 新 exe + VB-CABLE 回放 E2E（`_tmp/ui-demo/e2e-sayall.mjs`，配置 `sayall_mode=true, dev=CABLE Output, hotkey=AltRight`，右 Alt 用与 SayAll 同款 scancode SendInput 注入）：
  - 启动 `[sayall] 已启用` + `[sayall] 监听已挂到录音器`；空闲无起录。
  - 基本：`[hotkey] DOWN` → `trigger StartRec` → `[sayall] 预录 500ms peak=0.000` → `[rec] seq=1 started ready=17ms built=false dev=CABLE Output (...) sayall=true preroll=500ms` → `[hotkey] UP` → `trigger StopRec` → `识别完成 98ms 输出10字`，历史 `开放时间：早上9点。`；全程无 `无线麦模式接管`、无 `wireless=true`。
  - 预录：先开始播放 WAV，`TimeFile` 确认音频已真正开始后 350ms 再注入右 Alt DOWN → `[sayall] 预录 500ms peak=0.054`（环里确实有音频），结果仍为完整的 `开放时间：早上9点。`（首字在热键之前，靠 seed 补回）。
  - 静音兜底：只发右 Alt DOWN 不发 UP，WAV 播完静音 → `[sayall] 静音兜底停录 seq=3 silent=2000ms floor=0.0001` → `[sayall] 静音兜底 → StopRec token=3` → `trigger StopRec` → 识别 10 字；随后补发 UP 时 `was_down=false`，不二次停止。
  - 关闭回归：`sayall_mode=false` 启动 `[sayall] 已关闭`；热键照常 `[hotkey] DOWN/UP` 起停，`[rec] ... sayall=false preroll=0ms`，无 `[sayall] 预录`。
- UI CDP（`_tmp/ui-demo/ui-sayall-check.mjs`，staged）：
  - 页面无「无线麦」；`#sw-sayall` 开 → `sayall_mode=true, dev=CABLE Output (VB-Audio Virtual Cable), hotkey=右Alt, mode=hold` 且落盘一致；切非 CABLE 设备自动关；无 CABLE Output 拒绝且配置 false；开着时改热键 Ctrl+A → 自动关 `sayall_mode=false`。
  - 首启 4 步、仍 2 张卡（`SayAll` / `系统麦克风`），无「无线麦」；先把热键改成 Ctrl+A，SayAll 卡检测后自动对齐 `dev=cable, hotkey=右Alt, mode=hold, sayall_mode=true`；系统麦克风卡检测后 `sayall_mode=false, dev=麦克风 (USB Condenser Microphone)`。
- `verify/onboarding-prod-check.js`：`failed=0, consoleErrors=0`（脚本会覆盖 `docs/evidence/2026-11-27-onboarding-v1/`，跑完已还原）。
- 模型并行预启动未改；staged 启动等到了 `流式引擎就绪` + `preload ok`。

## 待人工验收

真机小米遥控器 + SayAll 默认设置（其他工具 → 右 Alt），在设置里打开「SayAll 模式」后分别短按、正常说一句、长句中途停顿测试：确认能起录/上屏/首字完整/松手能停；日志看 `[sayall]` 行。此步需用户实体遥控器，自动化无法替代。

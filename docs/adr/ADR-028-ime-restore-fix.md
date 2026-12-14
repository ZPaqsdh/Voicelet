# ADR-028：输入法还原修正（用户启用 TIP）+ 无 TSF 目标冷却 + 短句门禁放宽

- 日期：2026-12-15
- 状态：accepted
- 相关：ADR-027、T75、`crates/voicelet-ime`、`src/ime_delivery.rs`、`src/vad.rs`

## 背景

真实使用后用户报三件事：

1. 语音结束后输入法被切到「豆包输入法」，而他一直用英文（美式）键盘；
2. 在 Qoder CN 里每次上屏都多等 ~0.9s（`[ime] timeout ... pid=… -> fallback`）；
3. 偶尔“明明有语音”却弹「没收到声音 · 说话时间太短」。

## 原因

1. 会话被测试残留成 zh-CN；ADR-027 对 zh-CN 用 `GetDefaultLanguageProfile(0x0804)` 还原，
   而这台机器该“默认”被豆包输入法占用；用户平时是英文美式键盘（hkl 0x4090409），
   状态被污染后 `prev_hkl` 记成 0x8040804 → 还原到豆包。
2. Qoder CN 进程里还加载着最早的 POC 版 `voicelet_ime.dll`（旧协议 / 旧管道名），
   新 TIP（`voicelet_ime3.dll`）在它重启前不会被加载 → 每次 `wait_client` 白等 900ms 才回退。
3. VAD 门禁 `voiced_ms >= 160`：短促的一句（“好/对”）常只有 60–150ms 浊音，
   但 peak 0.06+（确实有声）→ 被误拒，报「没收到声音 · 说话时间太短」。

## 决策

1. zh-CN 还原不再信 `GetDefaultLanguageProfile`：优先读
   `HKCU\Control Panel\International\User Profile\<lang>` 里该语言启用的第一个 TIP
   （值名 `0804:{CLSID}{GUID}`）来 `ActivateProfile`；没有才退回默认 profile。
   （英文键盘场景不走 zh 分支；按 HKL 的键盘布局还原路径本身正确。）
2. `ime_delivery` 增加同一 pid 超时冷却（120s）：一次 timeout 后 2 分钟内同 pid 直接跳过 IME 回退。
3. VAD 门禁放行加旁路：`voiced_ms >= 160 || (voiced_ms >= 60 && peak >= 0.03 && active_ms >= 80)`；
   白噪（peak 0.02）/ 敲击（浊音≈0）/ 嗡声仍被拒（`--gate-selftest` PASS、135 单测全过）。
4. 注册描述带结尾 NUL（修掉 TIP 描述末尾乱码）。
5. 测试残留已清理：所有可见窗口线程输入法恢复为英文美式键盘（0x4090409）。

## 后果

- 英文键盘场景：用完回英文键盘（E2E：committed 22ms → restore ok hkl=0x4090409 → 之后仍 0x4090409）。
- Qoder 重启前首次会 timeout 一次（之后冷却跳过，不再每次白等）；重启 Qoder 后加载新 DLL 即可走通。
- 短促有声的句子不再被门禁误杀；静音 / 噪声 / 敲击仍被拒。

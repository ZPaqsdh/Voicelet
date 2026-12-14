# 2026-12-14 触发模式切换不生效

## 症状

设置页把“触发模式”从“按住说话”改成“按一次开/再按关”，保存后行为仍是按住说话：按一下开始，松开立即结束。

`app/data/logs/voicelet.log`：

```text
[01:20:48] trigger StartRec
[01:20:49] trigger StopRec
```

## 根因

前端 `saveConfig` 已把 `settings.mode` 写成 `toggle`（`app/config.json`），但后端 `SaveConfig` 只在**热键字符串变化**时发送 `ReregisterHotkey`：

```rust
let hk_changed = config::hotkey_string(&g.settings.hotkey)
    != config::hotkey_string(&nc.settings.hotkey);
```

`HK_HOLD` 只在 `apply_hotkey()` 时更新。只换模式不会重新注册，钩子继续按进程启动时读到的 `hold` 运行，必须重启软件才生效。

时间线佐证：生产进程启动于 `2026-12-13 17:21:33`，模式保存于 `2026-12-14 01:21`，期间没有重启。

## 修复

- `hotkey_binding_changed(old_mode, old_hk, new_mode, new_hk)`：热键字符串或模式任一变化都返回 true。
- `SaveConfig` 用该函数决定是否 `ReregisterHotkey`。
- 新增单测 `mode_change_requires_hotkey_reapply`。

## 验证

`cargo test --release`：132 全过。

替换生产 exe 并重启后，用系统级 `keybd_event` 注入两次右 Alt 轻点（每次按下 60ms 即松开）：

```text
[01:27:14] trigger StartRec
[01:27:16] trigger StopRec
```

第一次按下开始录音，第一次松开不停止；第二次按下才停止，证明钩子已按 `toggle` 运行。测试音频为空，因此随后提示“没收到声音 · 说话时间太短”，与模式无关。

## 复跑要点

- 本项依赖全局键盘钩子，无法在无头页面里代替；需要真实 exe + 真实按键。
- 验证模式切换是否需要重启时，先看日志是否出现新的 `热键注册` 行。

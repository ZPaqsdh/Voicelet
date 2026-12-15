# 2026-12-15 热键安全：抬起补偿与修饰键清理（BUG-102 / BUG-103）

真机运行日志摘录（`app/data/logs/voicelet.log`，0.2.2-beta.2 运行实例，热键右 Alt）：

```text
[16:12:46] [hotkey] DOWN vk=0xA5 hold=true modifier_only=true
[16:12:46] trigger StartRec
[16:12:54] 识别完成 770ms 纠错0处 输出20字
[16:12:54] [ime] committed 20字 12ms
[16:12:54] [ime] restore ok hkl=0x4090409
[16:12:54] [quick] stop→paste 833ms
[16:13:09] 识别完成 1130ms 纠错0处 输出32字
[16:13:09] [ime] committed 32字 11ms
[16:13:09] [ime] restore ok hkl=0x4090409
[16:13:09] [quick] stop→paste 1196ms
```

## BUG-102（纯修饰键热键抬起事件丢失，录音不结束）

- 处置：`src/main.rs` 的 `about_to_wait` 每 tick 用 `GetAsyncKeyState` 校验物理键，录音满 800ms 后连续 15 次读到已松开即补发 `StopRec`；启动门禁 `WATCHDOG_OK` 在注入/虚拟键盘环境禁用补偿，避免误停。
- 已核：`cargo test --release` 137 全过、`verify/run-all.ps1` RUN_ALL_PASS；真实日志热键 DOWN/UP 成对、正常收尾；注入 E2E 中补偿没有误停（见 `docs/evidence/2026-12-15-final-inproc/`）。
- 待人工：按住热键期间再按其它键导致抬起事件丢失的真实场景复现。

## BUG-103（热键修饰键残留，上屏注入变 Alt+Enter / Ctrl+W）

- 处置：`output::release_modifiers()` 在粘贴前后、逐字注入前清掉物理已松开的 Ctrl/Shift/Alt/Win/Menu；0.2.2 起主通道改为 TSF 提交（`[ime] committed`），正常路径不再发送 Ctrl+V。
- 已核：真实日志显示 TSF 提交 11–12ms 并 `restore ok`；回退剪贴板路径仍先清修饰键；`cargo test --release` 全过。
- 待人工：不支持 TSF 的窗口走回退时“不再关窗口”的实机确认。

## 2026-12-15 晚更新（T81）

- 去掉 `WATCHDOG_OK` 永久禁用：改为每次录音按 `rec_phys_seen` 评估，`GetAsyncKeyState` 覆盖 Alt/Ctrl/Shift 通用 VK；录音中再次按下热键立即停止；钩子回调不再起线程。后续以新逻辑为准，见 `docs/evidence/2026-12-15-preload-ui/`。

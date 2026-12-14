# 2026-12-15 托盘 / 任务栏点击修复（T80）

现象：关闭到托盘后，左键点托盘图标没有正常的开关逻辑；点任务栏按钮在当前前景窗口上无法最小化。

根因：
- `tray-icon 0.26` 默认 `menu_on_left_click = true`，左键先弹菜单，不触发显示主窗；原代码还把 `Click`/`DoubleClick` 都直接 `show_window()`，没有开关语义。
- `frameless_guard` / `strip_window_styles` 把 `WS_MINIMIZEBOX` 一并剥掉，任务栏按钮点击无法最小化。

修复（`src/main.rs`）：
- `TrayIconBuilder::with_menu_on_left_click(false)`；左键抬起 260ms 去抖排队，`DoubleClick` 取消排队并只切换一次（之后 450ms 忽略多余抬起）；右键仍由 tray-icon 弹原菜单。
- 新增 `hide_window()` / `toggle_window()`：可见且未最小化 → 收进托盘；隐藏或最小化 → `show_window()`（恢复并前置）。
- `frameless_guard` 与 `strip_window_styles` 保留 `WS_MINIMIZEBOX`（其余 `WS_CAPTION/WS_THICKFRAME/WS_SYSMENU/WS_MAXIMIZEBOX` 照旧剥掉），任务栏按钮恢复最小化/恢复切换。

实测（app/voicelet.exe，PID 9548，`verify/run-all.ps1` RUN_ALL_PASS）：

| 操作 | 结果 | 日志 |
|---|---|---|
| 主窗显示中，托盘左键单击 | 隐藏（visible true→false） | `[tray] 单击 → 隐藏主窗（visible true → false）` |
| 隐藏时托盘左键单击 | 显示并前置（visible false→true） | `[tray] 单击 → 显示主窗（visible false → true）` |
| 最小化时托盘左键单击 | 恢复（min=true→false） | `[tray] 单击 → 显示主窗（visible true → true）` |
| 隐藏时快速双击图标 | 只显示一次，无单击排队日志 | `[tray] 双击 → 显示主窗（visible false → true）` |
| 显示时快速双击图标 | 只隐藏一次 | `[tray] 双击 → 隐藏主窗（visible true → false）` |
| 托盘右键 | 菜单窗口 `#32768` 出现，Esc 可关闭 | — |
| 任务栏按钮（前台时点击） | 最小化 min=false→true | — |
| 任务栏按钮（最小化时点击） | 恢复 min=true→false，前台回到主窗 | — |

无边框守卫：`verify/frameless-guard-check.ps1` → PASS（Voicelet style=0x16020000，含 WS_MINIMIZEBOX，无 WS_CAPTION/WS_THICKFRAME；Orb PASS）。

边界：托盘左键按可见状态切换（在后台但仍可见时点击也会收起），这是按“点击图标打开/点击图标关闭”的交互要求实现。

# ADR-029：TSF 上屏跨机通用化与故障兜底

- 日期：2026-12-15
- 状态：accepted
- 相关：ADR-027、ADR-028、T76、`crates/voicelet-ime/src/lib.rs`、`src/ime_delivery.rs`

## 背景

Voicelet 要开源给其他用户用，TSF 上屏不能只适配本机（简体中文 + 英文美式键盘 + 已装豆包）。
按“跨机器 + 各种突发事件”逐项复查后，补了以下通用性与兜底：

## 决策

1. **多语言 profile**：注册时同时 `AddLanguageProfile` zh-CN（0x0804）与 en-US（0x0409）两个 profile；
   `activate_voicelet_ime()` 依次尝试两个 langid，任一成功即算激活（非中文系统也有可用入口）。
2. **还原“用户原来的 TIP”全语言通用**：`enabled_tip_for_langid(langid)` 遍历
   `HKCU\Control Panel\International\User Profile` 的所有语言子键，找值名以 `{langid:04x}:` 开头的
   `{CLSID}{GUID}`；任何语言的 hkl 都先试它 → 再试 `GetDefaultLanguageProfile` → 最后键盘布局。
   （修了 GUID 解析：`{8-4-4-4-12}` 第三段 4 hex 之前漏算导致解析恒 None。）
3. **全部顶层窗口快照 + 逐窗还原**：FORSESSION 激活会改掉会话里所有窗口线程的输入语言；
   激活前 `EnumWindows` 拍 (hwnd, hkl) 快照，还原时逐个 `WM_INPUTLANGCHANGEREQUEST` 改回。
4. **崩溃/卡死兜底**：
   - 激活前把 `hkl` + 快照写入 `data/ime-restore.txt`；正常还原后删除；
   - 下次启动 `start_server` 发现残留文件 → 自动补一次还原（实测：`[ime] recover from crash: restore ok`）；
   - 进程内看门狗线程：`PENDING` 挂起超 5s 未还原 → 兜底还原（卡死但进程还活着时）。
5. **串行化**：`try_ime_deliver` 加 `DELIVER_LOCK`（可能来自事件循环或识别 worker 线程）。
6. 之前已有的：同 pid 超时冷却 120s、VAD 短句放宽、描述 NUL 修复（ADR-028）。

## 后果 / 已知边界

- 正常路径：英文键盘 / 任意中文 TIP（读用户启用列表）/ 其它语言 TIP 都能还原；
  无 TSF 的窗口（控制台等）→ hkl=0 跳过或超时回退（有冷却）。
- 已知限制（接受）：32 位应用加载不了 x64 TSF DLL → 超时回退；多行文本走剪贴板旧路径；
  注册 DLL 需管理员一次（`ime-register.exe --dll app\voicelet_ime3.dll`）；安装器集成待发布阶段。
- 证据：`docs/evidence/2026-12-15-ime-delivery/`。

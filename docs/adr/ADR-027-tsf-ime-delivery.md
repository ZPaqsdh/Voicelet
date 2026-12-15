# ADR-027：TSF 输入法式上屏（切到 Voicelet IME → 提交 → 切回原输入法）

- 日期：2026-12-15
- 状态（Status）：accepted
- 相关：T74、`crates/voicelet-ime/`、`src/ime_delivery.rs`、`src/main.rs`

## Context（背景）

- 预览模式上屏走「写剪贴板 + SendInput Ctrl+V」；部分软件里 Ctrl+V 会被当别的功能或组合成
  危险快捷键（误关窗口），且会覆盖用户剪贴板。
- 用户要求：输入时切到我们的输入法（像输入法一样提交文字），输入完立刻切回原来的输入法。
- 竞品 say-it 用「TSF 输入法 DLL + 命名管道」实现（GPL-3.0，只借鉴思路，代码自研）。

## Decision（决策）

1. **自研最小 TSF 文本服务**（Apache-2.0，`crates/voicelet-ime`，产物 `voicelet_ime.dll`）：
   - COM in-proc：`DllGetClassObject` / `DllRegisterServer` / `DllUnregisterServer`；
     注册 CLSID `{A0C488B8-6AFB-493D-9541-B8F64E57B5F7}` + CTF\TIP + zh-CN profile
     `{7C350EBB-8FBC-4B4C-A7FB-928090D2288C}` + GUID_TFCAT_TIP_KEYBOARD。
   - `ITfTextInputProcessor::Activate`：在激活线程建隐藏窗口（`HWND_MESSAGE`）+ 管道读线程；
     帧到达 → `PostMessage` 回激活线程 → `ITfContext::RequestEditSession` +
     `ITfInsertAtSelection::InsertTextAtSelection` 提交文字。
   - 只提交“前台窗口属于本进程”的帧（多实例广播时只有正确的进程落字）。
2. **命名管道 `\\.\pipe\VoiceletIme2`，双向协议**：
   - 客户端连接后写 4 字节 pid（hello）→ 服务端发 `[u32 LE len][utf8]` → 客户端回 1 字节 ack。
   - 服务端（`src/server.rs`）：每连接一个线程只做 connect+读 hello 就退出；
     `deliver_to_pid` 自己顺序“写帧 → Flush → PeekNamedPipe 轮询 → 读 ack”。
     **踩坑**：同步管道句柄上同时挂阻塞 ReadFile + WriteFile 会互相等死锁（已实测）。
   - 管道带版本号避免旧进程里已加载的旧 DLL 抢占实例（实测遇到 `ERROR_PIPE_BUSY 231`）。
3. **切换/还原（`src/ime_delivery.rs::try_ime_deliver`）**：
   - 记 `GetKeyboardLayout(前台线程)` 的 HKL 作为“用户原来的输入法”；这是唯一可靠来源
     （实测 `ITfInputProcessorProfileMgr::GetActiveProfile` 是调用线程本地的，非前台状态）。
   - `ActivateProfile(FORSESSION|DONTCARECURRENTINPUTLANGUAGE, 我们的 profile)` 切过去；
   - 等目标 pid 客户端（≤900ms）→ 发帧 → 等 ack（≤1200ms）；
   - Drop guard 无条件还原：中文 HKL（0x0804 系）→ `GetDefaultLanguageProfile(0x0804)` 的
     TIP；其它键盘布局 → 给前台窗口 `WM_INPUTLANGCHANGEREQUEST(hkl)`
     （实测 `ActivateProfile(KEYBOARDLAYOUT)` 返回 Ok 但不改变布局）。
4. **兜底**：换行文本 / 无 HKL（如 cmd 控制台）/ 无 TSF 客户端 / 超时 → 返回 false，
   调用方走原剪贴板或字符注入路径。三个投递入口（`preview_paste`、
   `try_drain_pending_pastes`、`deliver_text_ordered` 的 paste 闭包）都先试 IME。
5. 不做用户开关：TSF 未注册/不可用自动回退；`app/ui/` 动效零改动。

## Consequences（后果）

- 好：支持 TSF 的窗口（Chromium/Electron、记事本等）上屏走输入法通道——不碰剪贴板、
  不发 Ctrl+V；实测提交 12–187ms，中文/英文场景还原后 HKL 均正确。
- 代价：`FORSESSION` 激活是全局的，切换窗口约几十~几百 ms；
  不支持 TSF 的窗口（cmd 控制台等）多等一次超时再回退（或 hkl=0 时直接跳过）；
  多行文本暂走旧路径；DLL 注册（`ime-register.exe --dll app\voicelet_ime3.dll`）需管理员一次。
- 证据：`docs/evidence/2026-12-15-ime-delivery/`。

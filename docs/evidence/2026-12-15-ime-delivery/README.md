# 2026-12-15 TSF 输入法式上屏接入（Voicelet IME 通道）

## 链路

热键 → 流式定稿 → `preview_paste` → `try_ime_deliver`：
取前台 HKL → `ActivateProfile(ours, FORSESSION|DONTCARE)` → 等目标 pid 客户端（≤900ms）
→ 管道发帧 → 等 ack（≤1200ms）→ Drop guard 按 HKL 还原。

真机手法：CABLE 播 `_tmp/quick-e2e/hotword-test2.wav`（5.69s，"这个智能体可以帮我写技能，也可以整理开源项目"）
+ 右 Alt 注入；目标为 Edge 测试页 textarea（`_tmp/quick-e2e/tsf-test.html`，内容写进窗口标题）。

## 真机结果

英文键盘场景（前台线程 hkl=0x4090409）：

```text
[02:30:20] 预览定稿 34字 纠错3处（等待发送动画/粘贴）
[02:30:20] [ime] committed 34字 12ms
[02:30:20] [ime] restore ok hkl=0x4090409
after: fg hkl 0x4090409
```

中文场景（hkl=0x8040804）：

```text
[02:30:39] 预览定稿 34字 纠错3处（等待发送动画/粘贴）
[02:30:39] [ime] committed 34字 187ms
[02:30:39] [ime] restore ok hkl=0x8040804
after: fg hkl 0x8040804
```

落字示例（Edge title）：`VLT:"这个 Agent 可以帮我写 Skill 也可以整理 GitHub。"`
（热词纠错 3 处照常：开源项目=>GitHub、技能=>Skill、智能体=>Agent）

其它窗口：

- 记事本（Win10）：`[ime] committed 34字 21ms`，文字进入 Edit 控件（也加载了 TSF TIP）。
- cmd 控制台（ConsoleWindowClass，无 HKL）：`[ime] skip: no foreground hkl -> fallback`，
  58ms 经剪贴板回退落字。

## 途中修掉的坑（都经实测）

1. **同步管道死锁**：同一句柄上一线程阻塞 `ReadFile(ack)` + 另一线程 `WriteFile(帧)` 互相等死；
   改为连接线程只读 hello 即退出、`deliver_to_pid` 单线程顺序写帧 + `PeekNamedPipe` 轮询 + 读 ack。
   隔离测试 `ime-pipe-test`：`deliver ok=true elapsed=10ms`。
2. **旧 DLL 抢占管道**：改管道名带版本 `\\.\pipe\VoiceletIme2`，服务端并发多个监听实例（上限 32）。
3. **GetActiveProfile 是调用线程本地的**：从 voicelet 进程调用永远返回 en-US 键盘（0x4090409），
   不能当“用户原输入法”；改记录 `GetKeyboardLayout(前台线程)` 的 HKL。
4. **ActivateProfile(KEYBOARDLAYOUT) 不生效**（返回 Ok 但 hkl 不变）；
   英文键盘还原改为向前台窗口 `PostMessage(WM_INPUTLANGCHANGEREQUEST, hkl)`（实测 hkl 立即变）。
5. 中文还原：`GetDefaultLanguageProfile(0x0804)` 拿默认 TIP 再 `ActivateProfile(FORSESSION)`，实测 hkl 回到 0x8040804。

## 回归

- `cargo test --release`：135 全过（target-ime 与默认 target 各跑一次）。
- `git diff d8fc098 -- app/ui/` = 0 行（动效零改动）。
- 部署：`app/voicelet.exe`（新）、`app/voicelet_ime3.dll`（注册指向它，InprocServer32）。

## 使用反馈后的修正（02:47 复验）

- 用户真实使用反馈：被切到豆包输入法（状态被测试污染成 zh-CN + GetDefaultLanguageProfile=豆包）、Qoder 每次 timeout 0.9s、短促语音被拒。
- 修正后 E2E（英文美式键盘，hkl 0x4090409）：
  - `预览定稿 34字 纠错3处`
  - `识别完成 20ms 纠错3处 输出34字 | [词库]开源项目=>GitHub [词库]技能=>Skill [词库]智能体=>Agent`
  - `[ime] committed 34字 22ms` → `[ime] restore ok hkl=0x4090409` → after hkl 0x4090409
  - Edge title：`这个 Agent 可以帮我写 Skill 也可以整理 GitHub。`（纠错真实进入最终文本）
- `--gate-selftest` PASS；`cargo test --release` 135 全过。
- 本机输入法状态已恢复为英文美式键盘（所有可见窗口线程 hkl 0x4090409）。

### 补充：全部窗口一起还原（02:52）

`ActivateProfile(FORSESSION)` 会把会话里**所有**窗口线程的输入语言改掉；只还原前台窗口会留下其它窗口变中文。
现在 `try_ime_deliver` 在激活前对所有顶层窗口拍 HKL 快照，Drop 时逐窗 `WM_INPUTLANGCHANGEREQUEST` 还原。
复验：E2E 后所有可见窗口线程 hkl 均回到 0x4090409（Qoder CN / Edge 等 7 个；仅 Voicelet 自身隐藏窗口线程为中文，启动时即为英文、不影响使用）。

## 跨机通用化复查（03:06）

- 复查项与处理见 ADR-029 / ADR-028：多语言 profile（zh-CN + en-US 均注册成功，EnumProfiles 两个 lang 都列出 OURS）、
  `enabled_tip_for_langid(0x0804)` → 豆包（修了 GUID 解析 bug 后正确）、0x0409 → None（走键盘布局）。
- 崩溃恢复：放 `data/ime-restore.txt`(hkl=4090409) 重启 → `[ime] recover from crash: restore ok hkl=0x4090409`，文件被删。
- 最终 E2E：before 0x4090409 → `识别完成 20ms 纠错3处 ... | [词库]开源项目=>GitHub 技能=>Skill 智能体=>Agent`
  → `[ime] committed 34字 32ms` → `restore ok hkl=0x4090409`；窗口分布 7 en-US（仅 Voicelet 自身窗口线程手动改回后全对）。

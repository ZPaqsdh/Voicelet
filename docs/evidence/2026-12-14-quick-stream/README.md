# 2026-12-14 流式主识别：提速、>60s 无感、去除 Alt/Esc 注入

## 背景

- 用户反馈三件事：①识别完文字后处理非常慢（5s 音频松开后还要 4–6s 才上屏，因为离线 Qwen 整段重识别；长文逐字注入更慢）；②超过 60 秒的长话有“段落感”，非预览路径按能力表切块识别再拼接，且有“识别中/正在处理”阶段；③发送消息时偶尔会把某些软件关掉（根因：热键为 Alt 时停止录音与粘贴前都会注入 Esc，低层钩子又不吞热键，Alt 落到前台软件）。
- 用户要求：识别快 20–30 倍、>60s 完全无感（不切段、不显示处理中、最后一次性整体输出）、传送链路不用快捷键。

## 决策与改动

1. **流式主识别**：流式引擎（X-ASR 160ms）常驻并总启动；识别终稿写入共享槽（`live_asr::StreamFinal`，`final_slot`），`process_utterance` 松手后最多等 250ms 取终稿（text/tokens/ts），非空且非退化即作为最终结果（`[asr] fast stream`），离线 Qwen/分块只作兜底。
   - 日志 `[quick]`/`[asr] fast stream` 记录实测耗时。
2. **无长度上限**：流式本无分段；`long_asr`（录音期后台分块）只在流式模型缺失时启动。
3. **去“处理中”UI**：流式路径松手后不进入 busy/“识别中…”/“正在发送…”；预览浮层 90ms 内完成发送动画；“已定稿 · 正在发送…”文案改为“已定稿”。
4. **整段一起输出**：`output::deliver_text_ordered` 整段粘贴优先，失败才逐字注入（原逐字长文 10s+，现约一次粘贴）。
5. **键盘注入去风险**：`kbd_proc` 吞掉热键自身按键（触发瞬间及持有期间 `return LRESULT(1)`），Alt 不再落到前台软件；删除 `output::dismiss_alt_menu` 及所有 Esc 注入点。

## 已验证（自动）

- `cargo test --release`：135 全过（新增 `stream_usable` 路径单测、`deliver_text_ordered` 三个单测）。
- `run-all.ps1`：`RUN_ALL_PASS`（cargo-fmt / cargo-test / doc-check / app-integrity / version-consistency）。
- 生产 exe 已替换并重启（PID 41488），流式引擎预热正常；热键触发/取消日志正常（`trigger StartRec / CancelRec (modifier-only + other key)`，无 Esc 相关调用）。

## 待人工验收（需要真实说话）

1. 短句：按热键说 5 秒，松开→上屏 ≤400ms（日志 `[asr] fast stream` + paste 时间差）。
2. 长话：连说 70–120 秒，全程无“识别中/正在处理”，无分段，最后一次性整体输出；日志无 `[long] seg`、无 `[asr] start engine` 整段重识别。
3. Chrome/Edge 松开 Alt 后焦点不再跳到“设置及更多”，普通软件不再被关掉。

## 复跑要点

- 热键、麦克风依赖真实环境，无法在无头页面替代；自动部分用 `run-all.ps1`。
- 回滚点：`final_slot` 不传（`process_utterance` 参数为 `None`）即回落旧离线链。
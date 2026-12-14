# 2026-12-12 长音频：Qwen `Language.` 与分块兜底

## 用户现场

- `2026-12-12 02:15:01`：音频 38.76s，预览 167 字，Qwen 定稿 `Language.`（9 字），`fix=0`
- `2026-12-12 02:16:47`：音频 59.71s，预览 170 字，Qwen 定稿 `Language.`（9 字）
- 同期 20.27s、13.95s、10.07s、2.93s 正常

## 复现

- Qwen3-ASR：20s 正常；35s 截断；50s 仅 `language`
- 同一段 50s：SenseVoice / FireRed 正常
- 根因是 Qwen 约 30 秒输入上限，不是热词/标点层

## 已改

- `asr::degenerate` / `asr::long_audio_degenerate`：拦截 `Language.`、过短或明显短于预览的结果
- Qwen ≥28s 且预览可用：直接保留预览全文，不再等 Qwen（用户现场路径）
- 无预览：按 `ModelSpec` 能力表分块（Qwen 15/20s，SenseVoice/FireRed 40/48s），停顿处切块并 `stitch`
- 移除“请拆短再试”
- `cargo test --release`：129 全过（新增 degenerate、caps、find_cut、stitch 单测）

## 真实 exe 自检（本目录）

`--long-asr-test` 是**无预览文本**的 CLI 自检，因此走“分块”路径，不是“预览全文兜底”路径：

| 文件 | 音频 | 结果 | Language |
|---|---|---|---|
| `20s-qwen.json` | 20.03s | 82 字，`degenerate=false` | 无 |
| `35s-qwen.json` | 35.01s | 141 字，`degenerate=false` | 无 |
| `50s-qwen.json` | 50.05s | 204 字，`degenerate=false` | 无 |
| `113s-qwen.json` | 113.50s | 398 字，`degenerate=false` | 无 |

### P3 录音期后台 LongSession

`--long-session-test` 直接把整段 WAV 喂给后台 worker（不经过热键录音），验证 worker 分块、Done 与拼接：

| 文件 | 音频 | parts | done | 结果 | Language |
|---|---|---|---|---|---|
| `p3-session-50s.json` | 50.05s | 4 | true | 206 字，`degenerate=false` | 无 |
| `p3-session-113s.json` | 113.50s | 8 | true | 398 字，`degenerate=false` | 无 |

注意：`elapsed_ms` 是把整段音频快速喂入后的总处理时间，不是真实“松手→上屏”时延；实际热键非预览录音仍需人工验收。合成 TTS 没有自然长停顿，强制切块处可能出现少量标点/边界瑕疵；真实语音优先按 300ms 静音切。预览模式在 Qwen ≥28s 时直接使用预览全文，不启动后台 worker。

## 复跑

```powershell
cd D:\AAA\APP\Voicelet\app
.\voicelet.exe --long-asr-test="D:/AAA/APP/Voicelet/_tmp/2026-12-12-qwen-long/50s.wav" --long-engine=qwen
```

## 边界

- 录音期后台分块（P3）尚未实现；当前“预览快路径”用于日常预览模式，“无预览分块”用于兜底。
- 未改 `QueuedUtterance`/`HistEntry`/config；长语音历史仍是一条。
- 测试 WAV 在 `_tmp/`，不入库；本目录只存 JSON 结果。

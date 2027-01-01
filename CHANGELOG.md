# Changelog

本项目的所有重要变更都记在这里。

格式遵循 [Keep a Changelog 1.1.0](https://keepachangelog.com/en/1.1.0/)，
版本号遵循 [Semantic Versioning 2.0.0](https://semver.org/)。

## [Unreleased]

### Added

- **包管理器收录（2027-01-01）**：创建 Scoop 桶 `ZPaqsdh/scoop-voicelet`（`bucket/voicelet.json`，0.2.3-beta.8；安装/卸载流程在隔离 Scoop 中用同字节安装器实测通过）。向 microsoft/winget-pkgs 提交 `Voicelet.Voicelet` 0.2.3-beta.8 清单（PR #524313；1.28 schema，`winget validate --manifest` 通过；等待账号所有者签署 Microsoft CLA 后进入验证与审核）。
- **未注册的渠道**：PyPI / npm / crates.io / Homebrew 不适用于当前 Windows 桌面程序或没有可用令牌，未创建占位包；Chocolatey 需要账号与 API key，未提交；Scoop 官方 Extras 桶不满足收录门槛（要求 100 star / 50 fork、英文文档、最新稳定版）。

## [0.2.3-beta.8] - 2027-01-01

### Added

- **安装器静默安装/静默卸载（为 winget、Scoop 收录做准备）**：`crates/voicelet-installer/src/main.rs` 的 `--install-silent` 在未传 `--path` 时默认装到 `%LOCALAPPDATA%\Programs\Voicelet`（数据默认 `%LOCALAPPDATA%\Voicelet`），不再强制要求 `--path`；`crates/voicelet-uninstaller/src/main.rs` 新增 `--silent`（保留用户数据，删除程序/快捷方式/卸载登记，清掉残留程序目录）；`crates/voicelet-install-core/src/lib.rs` 注册表新增 `QuietUninstallString`（`uninstall.exe --silent`）。
- **安装登记写完整发布版本号**：安装器与交互安装窗口的 `version` 优先取 `VOICELET_RELEASE_TAG`（去前缀 v），安装信息与 ARP `DisplayVersion` 显示完整测试版号（如 `0.2.3-beta.8`），便于包管理器识别已安装版本；未设置环境变量时回退基础版本 `0.2.3`。

### Changed

- 文档与版本标识同步 beta 8（README、docs/README.txt、packaging/release-notes.md、packaging/README.md）。
- 本版用于 winget / Scoop 清单收录与真实包管理器安装验证；应用功能与 beta 7 相同。

## [0.2.3-beta.7] - 2027-01-01

### Fixed

- **应用内更新把测试版显示成基础版本号**：`packaging/build.ps1` 生成的 `manifest.json` 里 `version` 原为 Cargo 基础版本（`0.2.3`），应用内检查更新会提示“发现新版本 v0.2.3”，连 `v0.2.3-beta.7` 也会被显示成 `0.2.3`。现改为写入完整发布版本（`-Tag` 去掉前缀 `v`，如 `0.2.3-beta.7`）；三件包文件名与资产 URL 仍按基础版本 `0.2.3`。`packaging/verify-release.ps1` 改为从 `Cargo.toml` 读取基础版本校验三件包文件名，不再依赖 `manifest.version`。验证：`cargo test --release` 186 passed；`verify-release` → `VERIFY_RELEASE_OK version=0.2.3-beta.7 assets=2`；G0 `RUN_ALL_PASS`。

### Changed

- **更新检查验证版**：相对 beta 6 界面与功能无改动；在真实上线仓库（GitHub Release `v0.2.3-beta.7`）验证 beta 6 应用内更新可以查到本版本，并返回版本号、更新说明、资产地址/大小与 SHA-256。

## [0.2.3-beta.6] - 2027-01-01

### Changed

- **架构（S1 依赖解耦，行为不变）**：`src/main.rs` 拆分为入口+6 个模块（`hotkey`、`recording`、`app_preview`、`app_window`、`app_commands`、`cli_selftest`），`Cmd` 分发与 `ActiveEventLoop` 解耦为可测的 `App::dispatch`，`Shared`/`App` 结构体迁入 `app_commands.rs`（字段 `pub(crate)`）；新增 16 条无窗口 App 级黑盒表征测试（`cargo test --release` 166 → 182 passed）；`main.rs` 非测试非空行 7177 → 1067、模块 fan_out 25 → 18，模块依赖复扫 32 模块、循环 0、越层 0；`cargo fmt --check`、clippy `-D warnings`、G0 `verify/run-all.ps1`（含 `no-audio-disk`）全过。未升版本、未改 `app/`、未发布；真实操作录屏已补做通过（隔离副本，2026-12-31：主窗应用级录制 + 语音预览上屏多窗口全屏录制，147 字上屏，录屏无问题；证据 `docs/evidence/录屏实测/2026-12-31-s1-refactor-verify/操作记录.md`），待 G1 复核。证据 `docs/evidence/2026-12-31-s1-decoupling/操作记录.md`（本地留档）。
- **应用内更新（S2 阶段，已合入正式界面）**：关于页更新区重做——自动检查更新开关（`settings.auto_update` 默认开、每天最多一次）、手动「检查更新」、更新状态（检查中 / 已是最新版本 / 今天已检查过 / 发现新版本 vX / 下载中 / 已校验 / 正在退出并启动安装程序 / 失败原因）；发现新版本卡片显示版本、通道、大小、包名与更新说明（可展开/收起，带阻尼动效）；应用内下载（进度条、百分比、已下载/总量、实时网速、可取消、失败可重试）；下载完成做大小 + SHA-256 校验；校验通过后「退出 Voicelet 并安装」：Voicelet 先退出，约 1 秒后由系统启动下载好的安装程序（`cmd ping` 延时 + `start`），避免安装器提示“Voicelet 正在运行”；「稍后提醒」本会话收起、「跳过此版本」持久化（自动检查生效、手动检查仍显示，`data/update-check.json`）。后端支持 `manifest.json` v2（资产 `url/bytes/sha256/kind`、`release_notes`、通道过滤、可选 Release 附件回退）；`packaging/build.ps1` 生成的 `manifest.json` 新增 `kind:"update"` 资产（指向完整安装器）与 `release_notes`（取 `release-notes.md` 的“这次改了什么”要点）。发现新版本时左侧「关于」导航右上角显示红色提醒小圆点（`#fa5151` 8px 圆点、白边 + 轻微脉冲，减少动效时停动画），点开「关于」即消失（本次会话记已读，新版本会重新提示）。旧版“打开下载页”按钮与跳浏览器逻辑已移除。`cargo test --release` 186 passed（新增 schedule_installer 校验 1 条），clippy 0。未包含：清单 Ed25519 签名校验、安装器安全升级（运行期检测后自动处理 / 备份 / 回滚 / 写真实 payload_sha256）、便携版自替换更新、在线安装器免参数启动。

### Fixed

- **BUG-130 预览框整排字一起抖（旧字上下跳 1px）**：不是末尾抖动层加错；是 `app/ui/preview.html` 的 `reportHeight()` 用 `scrollTop = scrollHeight` 滚到底，行高 22.275px 是小数 + 末尾 3 字抖动 `transform` 把可滚动区域临时撑大 ~1px，`scrollHeight/scrollTop` 在 22/23、0/1 间来回跳，导致整段文字（含旧字、非加粗字）跟着上下抖，触发看 50ms 计时器恰好撞上抖动相位所以时有时无。改为 `syncTextScroll()`：只按行号定位滚动（`total>3 ? (total-3)*lineH : 0`）、永不读 `scrollHeight`，`#txtWindow` 末尾加 6px 不可见 `.txt-slack` 缓冲，`.txt-window` 加 `overflow-anchor:none`；末尾 2 字模糊 / 3 字轻抖 / 5 字加粗与 Rare UI 显影其余不变。新增回归 `verify/preview-scroll-stability-check.js`（DSF 1/1.25/1.5；旧版失败 165 项、新版 0 失败）；既有 headless 5 项 + 真机 Wry 3 项全过。**录屏实测通过**：`docs/evidence/录屏实测/2027-01-01-bug128-preview-scroll-jitter/01-预览框整排字抖动修复-真机录屏.mp4`（2560×1440@24fps 46s，合成语音经 VB-Cable，正式 `app/voicelet.exe` PID 2040，只换 `preview.html`，exe/版本号未变；抽 180 帧量测旧字首行顶行恒 y=38，尾部变化 147–323 像素/帧）。状态 FIXED（待用户复验）。**2027-01-01 追加自整脚本**：`verify/preview-jitter-self-heal.js`（接入 `verify/run-all.ps1` G0，每次测试必跑，规矩写进 `操作规范.md` §十四 9 / `AGENTS.md`）——不抖直接过；抖了自动修 `preview.html` 并复测，仍不过回滚报失败列具体项；演练（换回修复前版本）2919 项失败 → 自动修 6 处 → 复测 50.5s 通过；修复版再跑直接通过且零改动。自整脚本是回归守卫不是验收。
- **SayAll 自动监测触发慢/漏触发**：复查发现 SayAll 在 2026-12-30 16:46 升到 1.9.95 后改用二进制 `.rmlog` 会话日志，旧文本诊断日志 `%LOCALAPPDATA%\SayAll\Logs\sayall-diagnostic.log` 停在 16:46:59，Voicelet `sayall-monitor` 最后一次事件触发停在 16:46:28，之后只能等 CABLE 音量达到 `AUTO_SPEECH_LEVEL=0.02` 才起录，声音轻/开口晚就表现为慢或不触发。`src/sayall.rs` 改为 **CABLE 音频流出现即起录**：连续 2 帧非零（`AUTO_ONSET_FRAMES=2`，约 20–40ms，防单帧毛刺）即触发，不再等响度过阈值；`loud` 阈值仍保留为即时兜底；日志改为 `自动听音频流触发 start level=... frames=... loud=...`。`sayall_monitor.rs` 旧日志通道保留兼容旧版 SayAll。验证：隔离副本 `sayall_mode=true` + `sensevoice`，经 CABLE 播放 -22dB 衰减合成语音（mean -47.1dB、peak -27.0dB，低于 0.02 阈值），日志 `自动听音频流触发 start level=0.000 frames=2 loud=false` → 12ms 起录 → 流归零 1800ms 后 `StopRec`（`docs/evidence/2026-12-30-sayall-trigger-fix/summary.md`）；`cargo test --release` 166 passed、clippy 0、fmt 通过。
- **关闭 SayAll 模式后顶栏仍显示“SayAll 自动监测”**：`app/ui/index.html` 的 `#sw-sayall` 关闭分支只改配置没刷新胶囊；补 `refreshChips()`。CDP 实测：初始 `SayAll 自动监测`；关掉后 `on=false, chip=右Alt 按住`；再开恢复 `SayAll 自动监测`。

- **本机部署 / 发布（0.2.3-beta.6，2027-01-01，含应用内更新界面 + 红色更新提醒点）**：已发布 GitHub 预发布 v0.2.3-beta.6（tag `v0.2.3-beta.6`，6 件资产）；`app/voicelet.exe` 换装最终构建 SHA256 `e698fe88cad8ae407f9b777c354c4ab6fb7f5872b54fb92d40f6759da22d45c1`（9,442,816 B，PID 23016，14:56:23 启动）；旧便携版备份 `app/backup/voicelet-before-beta6-20270101.exe`（`ec17ac64…`），首版 beta.6 备份 `app/backup/voicelet-before-beta6-update-ui-20270101.exe`（`e06cf8ee…`）；配置/模型/数据未动。隔离副本端到端实测（本地模拟更新源 0.9.0 + 假安装程序）：关于页手动检查不跳浏览器、卡片展开、稍后提醒、下载进度与实时网速、取消下载、校验通过显示「退出 Voicelet 并安装」→ 点击后 Voicelet 先退出、约 3s 后系统启动下载的安装程序；默认页有新版本时「关于」右上角显示 8px 红色小圆点（位置在按钮右上内缩 4/8px，白边脉冲），点开「关于」后消失且来回切页不复现；关于页显示 `v0.2.3-beta.6 · Rust 原生 · 便携版`。

### Security

- **用户音频不再落盘（纯内存识别）**：删除全部将麦克风/识别音频写入本地文件的代码与调试留样。`process_utterance` 不再写 `data/last.wav`、`rejected-<seq>.wav` 或 `rejected-<seq>.json`；`asr.rs` 删除外部 CLI 执行与 `write_wav`，回退识别、超长分段统一改走 `offline_worker` 的 sherpa-onnx C API 内存采样；`long_asr.rs` 长音频分段同样改走内存 C API，不再写 `data/long-*.wav` 或系统临时 WAV；`--selftest*`/`--textnorm-test`/`--long-asr-test` 等调试入口只读输入 WAV，不再产生 `pipeline.wav` 或临时 WAV（`--long-session-test`/`--long-asr-test` 读入输入 WAV 仍保留，用于回归测试）。`voicelet-shared::paths::migrate_from_program_root` 不再复制 `last.wav`。旧版本已留存的 `last.wav`/`pipeline.wav`/`rejected-*.wav|json`/`seg-*.wav`/`long-*.wav` 及旧临时 WAV 在启动时自动清理（只匹配自家固定命名）。新增 `verify/no-audio-disk-check.js`（G0 门禁）：禁止生产代码出现 `write_wav`/除模型自带 `zh.wav` 外的 `.wav` 路径，并检查 `app/data`、项目 `data/` 与系统临时目录无音频残留；`verify/bug110-replay.js` 改为必须显式传入外部测试/合成 WAV 目录；`bar-sync-wav.ps1`、`preview-wav-sync.ps1`、`model-dir-check.js`、`voice-gate-check.ps1` 不再依赖运行时 `last.wav`。验证：`cargo test --release` 166 passed、clippy 0、fmt 通过；G0 `verify/run-all.ps1` RUN_ALL_PASS；隔离副本真实 CABLE SayAll + Qwen GPU + 记事本实测 15 字正确粘贴，`_tmp/verify-stage/data` 与系统临时目录 0 个 WAV；`--long-session-test` / `--long-asr-test` / `--textnorm-test` / `--selftest-pipeline` 内存路径通过。本机回收站已清理 `app/data` 17 个 WAV + 7 个拒稿 JSON，再加项目根 `data/pipeline.wav`（共 25 件；合成语音证据与模型自带测试 WAV 未动）。本机 `app/voicelet.exe` 换装 SHA256 `785d22e89d0b5d26c3f5fa2cd9ab19c4da343a472950a3055d2fd4f125c37f43`（部署后 PID 26692，23:44:33 重启后 PID 32520；内嵌 v0.2.3-beta.5，备份 `app/backup/voicelet-before-no-audio-20261230.exe` `5243a65c…`）；未升版本、未发布。正式实例也实跑一轮真实 CABLE SayAll（Qwen GPU 内存 15 字、记事本正确粘贴），随后检查 `app/data` 与临时目录 0 个 WAV；测试用配置改动已还原。

## [0.2.3-beta.5] - 2026-12-25

### Fixed

- **BUG-117 预览换行时旧字整体上移**：预览窗改为固定 520×120，不再随行数通过 `pvH/PreviewHeight` 改高；`.card` 顶部固定向下生长（`align-content:start`、min-height 74px），换行后滚动改到高度更新之后执行，并用 `ResizeObserver` 同时监听 `txt`，避免 React 晚一帧提交时量到旧行数。实测 30→33 / 63→66 / 66→33 字首行 y 恒 21.00px（maxDrift=0），`preview-wrap-stability-check.js`、`preview-wrap-wry-check.js` 通过；录屏实测见 `docs/evidence/录屏实测/2026-12-23-bug117-preview-wrap-stable/`（25.27s 语音、1→2→3 行及滚动、147 字上屏）。代价：单行卡片比旧版整体高约 30px。
- **BUG-127 SayAll 自动听切句 / 刚定稿又弹第二段 / 低电平“没听清”**：`AUTO_STREAM_END_GRACE_MS` 1000→1800ms，约 1 秒 CABLE 流间隙不再切断成两段或刚定稿后立刻二次起录；新增 `low_level_blip`（gate 未放行、peak<0.02、voiced<400ms、active≤600ms）静默忽略，极低电平轻碰不再弹“没听清 · 再说一遍”。`cargo test --release` 173 passed；修复后 2026-12-23 23:36–12-25 16:16 真机日志 218 次自动收尾 0 次“没听清/模型无输出”、0 次电平兜底重启（未录屏，待录屏复验）。

### Changed

- **BUG-110 诊断能力（未修）**：拒稿时新增本机 `data/rejected-<seq>.json` 旁证（预览/离线原文与字数、source/engine、audio/elapsed、gate；不与已存在样本相互覆盖）；新增 `verify/bug110-replay.js` 对全部留样做 GPU/CPU 离线复跑。专项证实 GPU 离线存在同音/近形误识与短句质量差异（如 `附用/复用`、`d c h/D S H`，CABLE 实测曾输出“选择键换成思求。”）；尝试“格式化后比字数/前缀拒稿”会放行错误短句，已撤回并恢复原 `offline_result_too_short` 保守拒稿。证据 `docs/evidence/2026-12-23-bug110-diagnosis/`。BUG-110 保持 CONFIRMED，待 GPU 引擎专项或产品策略决定。
- **内置词库 v2 同步进发布包**：此前本地 `app/packs` 已是 v2（base-chat/base-office 各 20 条、fuzzy 1），但 `packs` 子模块停在 v1，beta.4 包内实际仍发 v1；本次将 v2 提交到 `Voicelet-packs`（`b41448b`）并更新主仓子模块指针，发布包与本地一致（944B / 939B）。
- **验证脚本**：`preview-prod-check.js` 不再依赖会被用户使用改写的 `app/data/last.wav`（避免真实音频定稿覆盖测试注入样本）；`preview-prod-check.js`/`preview-multiline-check.js` 的隐藏 WebView2 截图加 1.5s 超时跳过并可靠清理子进程树；`preview-3line-check.js` 断言窗口固定 120 且无 `pvH`；新增 `preview-wrap-stability-check.js`、`preview-wrap-wry-check.js` 接入 `run-all.ps1 -Gui`。

## [0.2.3-beta.4] - 2026-12-23

### Changed

- **设置页对齐与文案瘦身**：`app/ui/index.html` 5 个 `.row.switch-row` 去掉 `flex-start` 覆盖、统一回到中线（label/22px track/说明首行中轴差 ≤1.1px）；可见说明文字（`.sub/.note/.sw-label`）1139→169 字，文字处理 3 条长解释移除（只留开关名，原句保留语义在控件 `title/aria`）；新增 `verify/settings-layout-check.js`、`verify/ui-copy-budget.js` 进 GUI 门禁。二轮修正：删除 5 个只剩 ⓘ 图标的空 `.note` 壳并 `.note:empty{display:none}`；文字处理 3 组标签/开关无说明后改为同一行并排，标签宽度自适应，5 个可见间距统一 20px（≤820px 回退单列），`settings-layout-check` 实测 20/20/20/20/20px 通过。
- **代码减负**：清零 `cargo check` 20 条警告（删除/归档死代码 `ProgressGate`、旧输出 `Delivery/deliver_text*/speed_profile` 标记测试用、`brand` 未用常量、audio monitor 死字段等）；`voicelet-ime` COM 导出入口补显式 `allow` 后 `cargo clippy --all-targets -- -D warnings` 零告警并接入 `verify/run-all.ps1`；删除无引用旧配置字段 `settings.punc`。
- **本地词库 v2**：内置 `base-chat/base-office` 重生为各 20 条真实品牌/产品同音错例并开启拼音模糊（`# fuzzy 1`）；`Change` 增 `src` 来源（手动/自动学习/词包:名@版）、日志与 summary 带来源；`PackMeta.hits` 统计词包命中并在本地词库页显示，新增「试词」框走 `textTry` 立即回显命中。
- **本地词库自动学习（仅后端，前端不变）**：保存配置时后端 `Config::auto_adopt_candidates` 自动把学习候选并入“我的热词”（来源 `自动学习`，默认参与拼音模糊；仅大小写差异标 `ci`），清空候选并回推配置，日志记 `[learn] 自动采纳：错写→正确`；不再需要用户在候选条点“采纳”，`settings.learn=false` 时不学习。单测 160 通过；隔离副本真实保存路径 E2E 验证通过（证据 `docs/evidence/2026-12-21-lexicon-auto-learn/summary.md`）。
- **模型/GPU 能力底座**：`ModelSpec` 增 `gpu` 能力位，`compute::use_gpu/gpu_allowed` 改为读 `download::supports_gpu(engine)`（不再在路由里写死 `engine=="qwen"`）；新增 `verify/model-bench.ps1` 日志基线（仅计时，不是 WER 夹具）；接入与 GPU PoC 门槛记在 `docs/模型接入与GPU.md`。
- **质量闭环**：`verify/quality-report.ps1` 汇总首字/stop→paste p50·p90、失败数、假 UP 保护、纠错数与词包命中；BUG-121 模糊阈值回归脚本常驻 `verify/regression/blur-threshold.js`；流程见 `docs/quality/README.md`。

### Fixed

- **中文后处理统一覆盖收口（BUG-126）**：把上轮核实列出的全部缺口一次补齐——① WeTextProcessing 中文白名单 **82/82**：65 直接 `PROTECTED` + 13 由“十分/几”等等效规则 + 4 条复合词在 `arabic_numbers` 入口规范化（`四S店→4S店`、`四s店→4s店`、`七乘二十四小时→7x24小时`、`七乘二十四个小时→7x24个小时`；`normalize_spacing` 对 `4S/4s` 后接“店”不插空格）；新增 `unified_all_previous_points_coverage` 测试将 82 条白名单和前面所有数字/保护词/断句断言并入统一回归。② 中文分数：数字后处理转 `3分之1` 后再换为 `1/3`，支持负数与小数（`三分之一→1/3`、`十二分之七→7/12`、`十六分之三→3/16`、`二分之三→3/2`、`负三分之二→-2/3`），并让 `分之` 后的单字分子正常转换（`十二分之七的观众→7/12的观众`）。③ “幺”读数字：仅当与数字/点/幺相邻时按 1（`幺二三零六→12306`、`幺幺零→110`、`幺二七点零点零点幺→127.0.0.1`；`幺妹/幺儿/幺鸡` 不动）；新增多点数字转 IP/版本形式（尾段为空不转）。④ 问句判定收口（`question_like`）：`我不知道为什么`、`这没什么`、`这不算什么`、`这么/那么/多么` 结尾不再误打问号，`你叫什么`/`这是为什么` 仍问号。验证：`cargo test --release` **171 passed / 0 failed**、clippy 0、fmt 通过；正式 23:02:10 换 exe SHA `05647D8E0D56DB7CDB53F3E9CC47B45C9E7BFEE06F87999E7152D33E88FBD532`（PID 34560，`mode=hold + sayall_mode=true` 未改），备份 `_tmp\voicelet-before-unified-cn-coverage-20261222.exe`；TTS E2E 验证 `电话号码是幺二三零六。网址是幺二七点零点零点幺。商店是四s店。工作时长是七乘二十四个小时。→ 电话号码是12306，网址是127.0.0.1，商店是4S店，工作时长是7x24个小时。`；证据 `docs/evidence/2026-12-22-itn-cn-lexicon/unified-coverage.md`。FIXED（待人工复验）。
- **中文 ITN 规则与词表补全（BUG-125）**：调研并适配公开规则/词表——① WeTextProcessing（Apache-2.0）中文 ITN whitelist 词条（一个/一会/二维码/统一/星期X/成语/地名/规划名等）并入 `PROTECTED` 并注明来源；Chinese-ITN 未复制其实现代码，但其 `idioms.json` 中 30 个通用成语/规划名（25 个不在 WeTextProcessing、5 个同时在 WeTextProcessing）经参考后纳入保护词库；WeTextProcessing whitelist 82 条中 65 直接进入 PROTECTED、13 由其他规则等效覆盖、4 未采用（四S店/四s店/七乘二十四小时/七乘二十四个小时）；公开中文数字规范（相邻数字概数用汉字、带“几”约数用汉字）落地：四十五六岁、一百二三十、一二百套、三五千、三五万、四十五六万、七百三四十、一万六七、三万四五、三四十万、五六十万、三四十亿、一千六七、二千七八、三五十、七八十 等保持中文；`十几/十几天/几十年/一百几十次/几十万分之一` 保持中文。② 量词/单位表新增 71 个（现共 123 个）（人/家/户/项/种/类/份/批/群/双/对/副/幅/首/篇/段/句/章/节/行/列/排/组/队/班/级/款/遍/回/趟/番/倍/站/路/吨/辆/架/艘/匹/头/口/尾/枝/朵/棵/株/颗/粒/滴/杯/碗/盘/瓶/罐/盒/箱/包/袋/桶/间/座/栋/幢/所/院/亩/顷/丈/尺/寸/里）；`两三家/两三种/两三口人/三四人` 保留且不被拼成数字。③ 单字数字防误转：`single_digit_allowed` 只在后接数字/单位/量词或标点空白边界（且前文为边界/第/数词量词）时转换，解决 `三明治/五花肉/张三/统一/一贫如洗` 等被误转；保护词“一个/一点”等前接数字或“第”不再挡更大数词（十一点→11点、二十一个→21个、一百零一个→101个、第一个→第1个）；新增一百八→180/一千八→1800/一万二→12000 等省略尾数单位用例。④ `千分之三→3‰`、`千分之三点五→3.5‰`、`千分之零点七→0.7‰`、`千分之二百五十→250‰`、`万分之五→5‱`，修掉“千分之三→1000分之3”。⑤ 断句连词扩充并加误切保护：换句话说/也就是说/总的来说/与此同时/在此之前/在此之后/另一方面/然而/因此/于是/接下来；之所以/所以然/理所当然/名副其实/其实力/与此同时不拆。⑥ 词库 whitelist 追加常见非数字词/成语/地名/节日/品牌（腊八粥、八一建军节、一带一路、一国两制、两个一百年、四个意识/自信/全面、五位一体、三个代表、十八大/十九大/二十大、三国演义、三体、四大名著/发明/美女/天王/金刚、五岳/五经/六艺、八达岭/九华山、十三香、一千零一夜、七十二变、一亩三分地、一汽/二汽/一加、一半/一块儿/一丁点/再三/一而再等）合计 300+ 个保护词。行为变化：依公共 whitelist **“一个”保留中文**（不再转“1个”）。`cargo test --release` **170 passed**（核实阶段补测试）、clippy 0、fmt 通过；正式 21:40:53 换 exe SHA `991BD221…F8864`（PID 35088）；证据 `docs/evidence/2026-12-22-itn-cn-lexicon/summary.md`。FIXED（待人工复验）。
- **中文后处理加固（BUG-124）**：① 概数规则扩展：任意不同小数字+量词（两三、三五）、两位小数字+十（三五十/七八十）、同量词并列（两个三个/一个两个/三两个/三两个月）保留中文，不再拼成 23/3510/23 个；`一两次` 因“两”被扫描器当量词的特判；精确数字 `二十三个→23个` 不变。② 专名大小写：`canonical_names` 从热词取 GitHub/Skill/Agent/DeepSeek Harness 并加内置安全专名 GitHub/DeepSeek/Voicelet/SayAll/iPhone/macOS/OpenAI/ChatGPT 等，`capitalize_english_words_for/with` 不区分输入大小写还原（GITHUB→GitHub、SKILL→Skill、AGENT→Agent、DEEPSEEK HARNESS→DeepSeek Harness），跳过 URL/域名/代码/复数边界；缩写表补 MCP。③ 纠正逻辑：ASCII 热词 `replace_exact` 改整词边界（DSH 不误改 DSHX/xDSH）。④ 断句标点：`semantic_punct`/`text_fallback` 保护“之所以/原因”里的“所以/因为”不被误断；`auto_punctuate` 在“吗/呢/嘛+长停顿”处断句打问号；`ensure_final_punct` 去掉行尾悬空逗号/顿号等再收句末标点。`cargo test --release` **168 passed**、clippy 0、fmt 通过；正式 20:15:49 换 exe SHA `97F157B9…ED0106`（PID 17548）；证据 `docs/evidence/2026-12-22-chinese-postprocess/summary.md`。FIXED（待人工复验）。
- **BUG-123 概数“两三个”被数字归一化转成“23个”**：`textnorm::arabic_numbers` 将连续汉字数字“两三”当普通数字串转成 23。新增 `is_approximate_digit_pair`：纯两位小数字后紧跟量词/单位且为相邻数字（一两/两三/三四…、三五）时保留中文原样；特判“一两次/一两个/一两天”因扫描器把“两”当量词断开的情况。TTS 实测旧版 `raw=两三个 → final=23个`，新版 `final=两三个`；回归覆盖两三个/两三天/两三年/一两次/一两个/三四个/三五个/七八个/两三个人/两三个小时；全量 163 tests、clippy 0、fmt 通过。正式 20:01:56 已换 exe SHA `5B0C768E…F4906B`（PID 44688）；证据 `docs/evidence/2026-12-22-approx-numeral/summary.md`。FIXED（待人工复验）。
- **BUG-122 无线麦 SayAll 按住停顿被提前 STOP 切段上屏**：遥控器在现场停顿点发 ATVV `AUDIO_STOP [00 02]`（公共协议 reason=HTT 按钮释放），SayAll 随之释放右 Alt；原 1 秒松开窗到期 → StopRec → 上屏，单句被切成多段。Voicelet 在 `sayall_mode` 下将松开确认/续听宽限改为 8 秒（覆盖实测 3–7.5 秒停顿；其他模式仍 1 秒），宽限内再按右 Alt 取消停止继续同一条录音，到期才 StopRec 一次。`cargo test --release` 160 passed、clippy 0、fmt 通过；隔离副本模拟 7 秒停顿再按 → `松开确认期内再次按下 → 取消停止`、末次抬起后 8.01 秒才 StopRec；真实 CABLE 双段 WAV 一次录音连续，证据 `docs/evidence/2026-12-22-sayall-continuation/summary.md`。代价：真松手后需等 8 秒才上屏；真机复验待用户。FIXED（待真机复验）。
- **SayAll「不按键」自动听模式（BUG-122 终版路径）**：SayAll 选「不按键」后不再替 Voicelet 按右 Alt，新增触发模式 `mode=auto` + 设置页「自动听（不按键）」单选项；Voicelet 直接监听 CABLE Output 电平自动起录（500ms 预录）；**停顿看底噪、结束看归零：CABLE 纯零持续 1 秒即 StopRec/定稿**（不再等 8 秒），停顿不切段；无音频帧 8 秒 watchdog 兜底。`mode=auto` 自动带 `sayall_mode=true`，不绑定键盘热键。`cargo test --release` 162 passed、clippy 0、fmt 通过；隔离副本无热键播“语音+3 秒 -62dB 底噪+语音”6 秒合成 WAV：自动起录 1 次、停顿不断、播完后 0.85 秒 CABLE 归零 1010ms 才 StopRec、旧静音 8 秒 0 次、热键事件 0 次，`active=2720ms voiced=2130ms accepted=true preview=0字`（gate 值正常，preview 为0系杀进程前未等后续）。正式已切 `mode=auto`（SayAll 保持不按键，exe `9DF4503C…7BD1F44B4` / PID 33492）；证据 `docs/evidence/2026-12-22-sayall-auto-listen/summary.md`。FIXED（待真机复验）。
- **SayAll 唤醒改由对方语音流事件触发（BUG-122 唤醒延迟修复）**：新增 `sayall_monitor.rs`，**只读** SayAll 诊断日志（跳过历史、25ms 轮询、轮转重置），遇到 `AUDIO_START`（`direction=C ... preview=[04 `）或 `voice_attempt` 立即 `auto_request_start → StartRec`；不再等 CABLE 电平阈值（16:49 实测曾漏掉短会话、起录慢）。日志不可用仍保留电平兜底；两路共用 1.5s 全局起录冷却，录音 active 上升沿统一重置“CABLE 归零 1 秒”结束计时。`cargo test --release` 163 passed、clippy 0、fmt 通过；隔离副本 fake 日志追加开始行到 `trigger StartRec` **27ms**，无热键/无电平兜底，无音频时归零 1s 后静音 StopRec。正式 16:53:59 已换 exe SHA `F4A0576FC950010F9D58D123B09CCD05C5DA0542B330A4273A6EBBB30A2FA8AC`（PID 35136，`mode=auto`，SayAll 保持不按键）；证据 `docs/evidence/2026-12-22-sayall-auto-listen/summary.md`。FIXED（待真机复验）。
- **自动监测收口到 SayAll 模式（删除独立触发模式选项）**：`app/ui/index.html` 删除第三个「自动听（不按键）」单选项；`apply_hotkey_mode(hk, mode, sayall_mode)` 改为 `AUTO_MODE=sayall_mode`——打开「按 SayAll 默认设置工作」即自动监测 SayAll（不绑定键盘热键、不占右 Alt），关闭后恢复原 `hold/toggle`；SayAll 开关不再改热键/触发模式；`mode=auto` 旧配置 `normalize` 自动迁回 `hold` 并保留 `sayall_mode=true`；`SaveConfig` 在 `sayall_mode` 变化时重新安装热键状态。163 tests/clippy 0/fmt 通过；隔离副本 `mode=hold + sayall_mode=true` 下 fake SayAll 日志追加到 `StartRec` **38ms**、无热键/无电平兜底、CABLE 归零 1009ms 后 StopRec；正式 18:56:36 exe SHA `1EAAFCD5…1FBC78`、PID 43792、配置 `mode=hold` + `sayall_mode=true`；证据 `docs/evidence/2026-12-22-sayall-auto-listen/summary.md`。FIXED（待真机复验）。
- **BUG-120 按住右 Alt 说话时假 UP 提前发送**：低层键盘钩子收到假 UP（`was_down=true`）→ 松开确认 1000ms 到期 → StopRec 提前定稿上屏（02:41–02:45 五条日志）；而 `GetAsyncKeyState` 物理键校验本机恒 0。修复：松开确认窗内每 tick 读 `Recorder::level()`，窗口内听到说话声（≥0.01）→ 判假 UP、恢复 `HK_DOWN` 并续期 1000ms 继续录音；UP 日志加 flags/scan。验证 `docs/evidence/2026-12-21-fake-up-guard/`。FIXED（待人工复验）。
- **BUG-121 预览框短句被模糊看不清**：`tail.blur=2` 原来对任何字数都套，2–3 字全被糊；改为可见字数 >5 才模糊（`BLUR_MIN_VISIBLE_CHARS=5`）、最后一次出字 500ms 后 blur 清零（`BLUR_SETTLE_MS=500`，停字不糊，新字再来）。证据 `docs/evidence/2026-12-21-blur-threshold/`。FIXED（待人工复验）。 复测追加：字数只数字母/数字/汉字（标点不算）——`1两，2两。` 4字+2标点不再误触发模糊，tail 排名也排除标点。

## [0.2.3-beta.3] - 2026-12-21

### Changed

- **预览框流式文字改用 Rare UI 原版 `streaming-response` 原组件源码**：`.rare-ui/preview-build`（Vite + React 19 + Tailwind v4 + Motion）打包后内联进 `app/ui/preview.html`，只做必要修改（纯文本逐字流式、实时同步、末尾分层等，差异见 `.rare-ui/preview-build/patches/streaming-response.patch`），保留原组件 LICENSE/ATTRIBUTION 并在“关于”页与 `THIRD_PARTY_NOTICES.txt` 署名。末尾最新 **2 字高斯模糊**、最新 **3 字轻微抖动**、最新 **5 字加粗**（描边不改字宽、不重排），更早旧字完全静止；3 行滚动、纠错高亮、减少动效、终稿交叉过渡、发送动画与 TSF/IME 上屏链路保持。录屏实测通过（2026-12-20）：`docs/evidence/录屏实测/2026-12-20-preview-rare-ui-layers/`。

### Fixed

- **BUG-118 无线麦（SayAll）按住时被静音兜底自动断录**：`src/sayall.rs` 的 15 秒「长静音孤儿兜底」把连续 15 秒没声音当作右 Alt 抬起事件丢失，按着键想事情 15 秒就会自动停录（听到过人声→提前定稿上屏；没听过→静默放弃）。**彻底删除**全部「没声音就停止」逻辑（`SilenceTracker`/`LONG_SILENCE_MS`/`SAYALL_REC_TOKEN` 全删）——按住就录、松开才结束；并按用户拍板把「松开确认」窗口 **120ms→3000ms**：松开后 3 秒内再按同一（可自定义）热键 → 取消停止、同一段继续说，到期没有再接才定稿上屏（`RELEASE_CONFIRM_MS`；同时修物理键 watchdog 会提前 0.5s 打断窗口的闸）。同时修正设置页旧“2 秒静音兜底”文案。录屏实测：`docs/evidence/录屏实测/2026-12-21-release-window/`（终版 exe 83e4…）。
- **BUG-119 松开确认窗口与「词语纠正/热词纠正」融合**：上一版 3 秒窗是纯空等、松手预纠错还把热词高亮洗掉（last_preview 已实时纠正 → changes=0 → hot=[]）→ `Cmd::ReleaseRec` 立刻 `preview_release_correction`（textnorm::normalize + preview_diff::build + show_final）显示纠错后文字与强/弱高亮；3 秒内再按 `resume_after_release` 回同一段流式；新增 `last_preview_hot` 沿用原 hot span。录屏 `docs/evidence/录屏实测/2026-12-21-release-correction-fuse/`。
- **BUG-119 追加（00:57 用户再调）**：3 秒→**1 秒**；撤回“松手即预纠错定格”的硬切画面（太生硬），松手后保持原流式动画/实时热词高亮，1 秒到期才定稿；无新增提示词。录屏 `docs/evidence/录屏实测/2026-12-21-soft-release-window/`。

- **BUG-107 长句上屏慢**：10–20 秒长句松手后要等 1.0–1.6 秒（最长 3.8 秒）才上屏 → 现在 ≥8 秒且预览可用的 Qwen 长句直接用流式终稿，松手到上屏约 0.1 秒；<8 秒仍走离线定稿。
- **BUG-108 弹幕停顿**：流式预览首字偏慢、中途停顿 1–2 秒 → 提升预览线程优先级并给流式 partial 限流（≤14 次/秒）。
- **BUG-109/112 极短误触误弹**：≤600ms 的误触/轻触会弹「没收到声音 · 说话时间太短」→ 改为静默忽略，不弹红字、不空跑 CPU。
- **BUG-111 录音中按到其他键整段丢字**：改为只在热键按下后 220ms 组合键窗口内才算取消，窗口外按其他键不影响录音。
- **BUG-113/114/115 流式弹幕抖动**：旧字整屏重抖、末尾无限抖、连续说话叠批 → 旧字原位复用、只让最新一批新字做一次 0.16s 短暂入场；随后由 BUG-116 Rare UI 原版重做统一。

## [0.2.3-beta.2] - 2026-12-18

### Fixed

- **BUG-105 按住还没出声被提前停录**：SayAll 的 2 秒静音兜底会把「没出声 / 句中停顿」误判为右 Alt 抬起丢失 → 提前 `StopRec` 并弹「没收到声音 · 说话时间太短」。改为 15 秒长静音孤儿兜底（`ORPHAN_SILENCE_MS`，记录是否听到人声；无声静默放弃、不提示）；按住期间不再提前停，松键由右 Alt UP 结束。
- **BUG-106 说话中弹「没收到声音」但文字仍正常出**：内部停录清掉 `HK_DOWN` 后，仍按着的右 Alt 自动重复 DOWN 被当新一次按下（幽灵重录）产生空录音报错；且识别队列报错 toast 不检查句序号。内部停录保留热键状态；新增 120ms 松开确认（窗口内再按下继续同一段）；错误统一走 `Cmd::UtteranceError`，只对当前句且未在录音时展示，旧句只记 `error suppressed`。证据 `docs/evidence/2026-12-18-hold-talk-fix/`。

## [0.2.3-beta.1] - 2026-12-17

### Added

- **自研 Rust GPU 引擎（`crates/voicelet-gpu`，Qwen3-ASR 0.6B）**：wgpu 31 仅 DX12 后端（无 Vulkan/CUDA/DirectML、无新增运行时 DLL），原地解析 `models/sherpa-onnx-qwen3-asr-0.6B-int8-*`（无 `.vgpu` 权重副本）；自写 WGSL 内核（int8 反量化 GEMM、u8 动态激活量化、RMSNorm/LayerNorm、RoPE、Attention+KV cache、SiLU/GELU、Embedding、conv im2col）与整链 conv→encoder→decoder 贪心解码。四夹具热态 p50 122.5–183.7ms（CPU 基线 342–430ms）、显存 ~1.38GB、文本与 CPU/真值一致或更优（zh2s「开放时间」与音频真值一致）。release exe 9.23MB（`lto="thin"`，略小于 beta.4 的 9.31MB）。证据 `docs/evidence/2026-12-17-gpu-rust-engine/`。
- **版本**：基础版本 0.2.3（首个 beta，GPU 里程碑），标签 v0.2.3-beta.1；`THIRD_PARTY_NOTICES.txt` 的 Rust crates 表按新依赖图重建（417→449 行，补 wgpu/naga 等）。
- **计算设备（CPU / GPU 双管线）接入**：`voicelet-gpu` 独立线程（`service.rs`：Disabled/Standby/Warming/Ready/Degraded/Unavailable，panic 隔离）+ `src/compute.rs` 路由（`settings.compute` auto/cpu/gpu，默认 auto；只有 Qwen3-ASR 走 GPU）；GPU 未就绪本句走 CPU，GPU 失败/超时/断连当前句自动改派 CPU；`offline_worker`/`live_asr` 等 CPU 管线未改。日志 `[gpu]`；设置页「识别引擎」内新增「计算设备」分段（自动·推荐 / CPU / GPU（DX12），就绪才可选）、CPU/GPU 双管线状态卡、说明与「重试 GPU」；标题栏计算设备胶囊（GPU 加速 / GPU 预热中 / GPU→CPU / CPU）；关于页「计算设备」「GPU 状态」两行；新增无头自检 `--selftest-gpu=<wav>`。证据 `docs/evidence/2026-12-17-gpu-rust-engine/`。

### Changed

- `[profile.release]` 的 LTO 由关闭改为 `lto = "thin"`（加入 wgpu 后直编 exe 曾涨 5.8MiB，thin LTO 后总大小 9.23MB，比改前 9.31MB 还小）。

## [0.2.2-beta.4] - 2026-12-16

### Added

- **SayAll 模式（T82，原「无线麦模式」重做）**：命名统一用 SayAll（软件英文名）。设置「音频输入」新增「SayAll 模式」开关 `#sw-sayall`：开启自动选 CABLE Output、热键对齐右 Alt、模式设为按住（无 CABLE Output 拒绝；切非 CABLE 设备或手改热键自动关）；首启 SayAll 卡同步设置，系统麦克风卡关闭并优先非 CABLE 设备（仍 2 张卡）。链路：以 SayAll 的右 Alt 热键为唯一触发（不再吞热键、不再靠声音自动起录），`src/sayall.rs` 常驻维护 CABLE Output 1s 环形缓冲，起录时取最近 500ms 预录 seed 同时喂 Recorder/LivePreview/长音频（复用 `start_with_preroll`），首字不丢；录音中持续静音 2000ms 自动停录作右 Alt 松开丢失兜底；无帧 3s 看门狗重建录音器。`settings.sayall_mode` 默认关（兼容旧键 `wireless_mode`）。证据 `docs/evidence/2026-12-16-sayall-mode/`。
- **版本**：0.2.2 beta 4，标签 v0.2.2-beta.4（基础版本仍为 0.2.2）。

### Fixed

- **模型预启动开机太慢（T82）**：启动时预览引擎/离线模型改为**进程启动即并行加载**（此前要等建完窗口才起预览引擎，离线模型又要等预览引擎就绪后才串行加载，冷启动约 14s 才全就绪）；实测 staged 冷启动并行 4.9s 双就绪（离线 Qwen 3.3s、预览引擎 4s）。证据 `docs/evidence/2026-12-16-sayall-mode/`。

## [0.2.2-beta.3] - 2026-12-16

### Added

- **模型预启动开关（关于页，T81）**：`settings.preload_models`（默认开）；关于页「减小动效」下方新增「模型预启动」行 `#sw-preload`。关闭空闲时释放预览引擎与离线模型（日志 `[asr] offline unload ok`），首次说话才加载；重新打开立即后台预加载；录音/识别中切换则下次启动生效。证据 `docs/evidence/2026-12-15-preload-ui/`。
- **冷启动预热转场（同一预览卡形变，T81）**：预览引擎尚未就绪时预览卡先显示 54×54 圆形 spinner；真实 `PreviewEngine ok` 到达后同一 `.card` 弹簧展开成预览卡、光标依次打出「正在听…」再回到输入起点闪烁；不写死加载延迟，真实 partial/finalizing/final/hide/error 立即取消编排；引擎已热时直接普通预览不播开场；减小动效直达终态。证据 `docs/evidence/2026-12-15-preload-ui/`。
- **预览文字动效改版（T81）**：流式部分结果改字符级 DOM diff（`.ch/.tx/.fresh`），旧字不动、只新增字模糊渐清；仅末尾最新一组词加粗+轻微抖动（`.lead/.j`）；热词纠错高亮常亮（`.fix`，后端 `hot_spans_for` 传字符范围），定稿 `.sw.hw` 仍常亮。
- **版本**：0.2.2 beta 3，标签 v0.2.2-beta.3（基础版本仍为 0.2.2）。

### Fixed

- **预览框显示 `[object Object]`（T81 回归）**：`src/stream.rs` 把 partial/draft 内容改成 JSON 对象单参数传给 `__pvPartial(text, hot)` / `__pvDraft(text, hot)`，真实说话时预览框显示 `[object Object]`；已改回两参数调用。真实 exe E2E：CABLE WAV 录音时预览正常更新 32 字（`.ch` 32、`.lead` 4、无 `[object Object]`）。证据 `docs/evidence/2026-12-15-preload-ui/`。
- **热键不灵敏 / 松开仍录音（T81）**：去掉 `WATCHDOG_OK` 一次读不到就永久禁用，改为每次录音单独判断物理键（`rec_phys_seen`），并能识别 Alt/Ctrl/Shift 的通用 VK；录音中再次按下热键立即停止（`[hotkey] 录音中再次按下 → 停止`）；钩子回调不再起线程（只写取消截止时间）；补偿不可用时记诊断日志。证据 `docs/evidence/2026-12-15-preload-ui/`。
- **偶尔吞字（BUG-104）**：流式预览已出字时不再按 VAD 浊音帧裁音频，整段送离线；离线定稿比预览少 3 字及以上拒绝覆盖并回退（日志 `rejected-short`）。新增单测；真机日志 19:08 低 voiced 场景整段 5060ms 送 Qwen，19 字正常上屏；证据 `docs/evidence/2026-12-15-swallow-fix/`。

## [0.2.2-beta.2] - 2026-12-15

### Added

- **输入法式上屏（T74–T76，ADR-027/028/029）**：自研最小 TSF 输入法服务 `crates/voicelet-ime` 和 `src/ime_delivery.rs`；定稿经系统 TSF 提交文字，不模拟键盘、不依赖 Ctrl+V，目标窗口不支持时回退剪贴板。跨机注册 zh-CN/en-US 双语言 profile，按 langid 找用户启用的 TIP 还原，所有顶层窗口 HKL 逐窗还原，激活前落盘崩溃恢复，5s 看门狗兜底。真机 E2E：committed 22–32ms、纠错 3 处、restore ok。
- **进程内离线定稿 + 启动预热（T78）**：新增 `src/offline_worker.rs`，用 `sherpa-onnx-c-api.dll` 常驻识别 Qwen / SenseVoice / FireRed；流式 X-ASR 只做预览，松手后在进程内用所选引擎定稿（默认 2200ms 预算，超时/失败回退流式），热词精确与拼音模糊照常生效。录音器启动即预热，开始录音就绪 18–21ms、第一帧音频 22ms；离线模型等预览引擎就绪后再加载，不拖慢首字。Qwen 暖态约 0.8s，热词纠错 3 处。
- **正式 UI 改版（T79）**：`app/ui/index.html` 落地满动画/减小动效两套弹簧令牌；自绘 VSelect 下拉（输入设备、预览位置、发送动画、下载源、首启设备）；文字输出改为 TSF 主通道 + 语音条/流式预览框互斥卡片，发送动画新增“保留动画”，文字处理独立框；模型说明新增占用行（0.30 / 1.50 / 0.81 GB 与下载/安装体积）。`preview.html` 与 `main.rs`：勾只在真实上屏成功且发送动画结束后出现。
- **托盘与任务栏交互（T80）**：托盘左键切换主窗口显示/隐藏（单击 260ms 去抖，双击合并为一次切换），右键子菜单保留；`frameless_guard` 保留 `WS_MINIMIZEBOX`，任务栏按钮可正常最小化/恢复。
- **README 重写**：按 GitHub 项目格式重排，顶部 Rust / Windows 10/11 / 版本 / 本机 CPU 离线 / 本体约 32 MB / Apache-2.0 徽章；简化口语化文案，新增 `docs/assets/` 7 张动效占位 SVG。
- **版本**：基础版本升到 0.2.2，标签 0.2.2-beta.2。

### Fixed

- **预览阶段拼音模糊纠错时有时无（T77）**：`format_preview_live` / `format_preview` 改为跟随 `settings.fuzzy` 执行拼音模糊，与定稿一致；新增单测 `live_preview_applies_pinyin_fuzzy_with_setting`。
- `verify/reduce-motion-check.js` 适配双版本动效契约（减小动效 = 过渡 0s，原断言要求保留过渡）。

## [0.2.1-beta.2] - 2026-12-12

### Added

- 模型说明浮层（T69）：模型列表悬停显示用途/强项/弱项，原列表名称、快/准点、已下载按钮和行高间距不变；默认逐词出现 + 小光标 + 行间连续非线性移动，开启“减小动效”或系统 `prefers-reduced-motion` 时静态直出。新增 `verify/model-tip-check.js`；证据 `docs/evidence/2026-12-12-model-tooltip/`。仅此组件，不改预览 T56。
- 预览模型升级为 X-ASR 160ms 中英流式 int8（下载约 134MB，比旧模型更小）；旧的 Zipformer 模型保留回退，设置页可提示下载新版。
- 预览首字时延与命中统计：日志新增 `first_ms`、`partial=hit/miss`；新增 `verify/preview-partial-stats.js`。
- 拼音模糊匹配 P0：字符拼音缓存、热词拼音预计算、惰性替换；输出不变，100 热词 p50 7.1→4.1ms。新增 `--selftest-perf`。
- 设置页拼音搜索：热词支持全拼/首字母查询（qianwen/qw → 千问）；热词表显示拼音，导出带 py 列，旧导入格式兼容。
- 本地词库独立页：词包是独立对象（基础/自定义），内置基础聊天/办公包，支持启停、查看词条、删除、导入；手动热词优先于词包；旧版平铺词包实现作废。v1 支持 `fuzzy=0` 精确包与 `fuzzy=1` 拼音包。
- 等待首字/离线校对期间，预览窗显示闪烁光标，用户知道它还在听/还在识别。
- 新增 `verify/preview-short-check.ps1`（1 秒/2 秒中英文真实 WAV E2E）与 `verify/preview-arm-race-check.js`（WebView arm 竞态）。

### Changed

- 热词页补齐使用说明：正确词填汉字、拼音由程序自动生成；表头标注“拼音（自动）”；新增“模型支持情况”（SenseVoice/Qwen/FireRed 支持精确替换和拼音模糊，不支持解码期热词；流式预览 X-ASR 只做精确替换）。不改变列表结构。
- 文本规则拆成三层：数字转换、单位保留、英文大小写。数字只转数字；单位保留中文（五公里→5公里、五两→5两、千米/千克不拆）；英文改为句首大小写（hello world→Hello world），不再每个词都 Title Case。

### Fixed

- 预览窗有时只有“正在听…”没有文字：修复 WebView 未就绪时 arm 丢失、旧隐藏定时器覆盖新句、0 partial 时 live final 不回填草稿。
- 快速连续说话时，新句开头音频被旧流吃掉：音频块带 seq、worker 先处理 Start/Stop 再喂音频，队列不再静默丢弃。
- 录音/识别期间不再主动用 EcoQoS 降速；本机 `SetProcessInformation` 返回 false 已写入 `[eco]` 日志，实际降频能力另查。
- 预览短句/英文：X-ASR 2 秒中英文样本 4/4 有字；1 秒样本 8/9 有字（剩余 1/9 为随机 0 字，继续观察）。
- “两”不再被数字归一化转成 2：两个/两次/两点保留中文；两百三十→230、两万→20000 仍正常。
- “五两”不再变成 52；单位与数字分离，百公里→100公里、百米→100米、千米/千克作为单位词保留。
- 英文大小写改为句首规则：HELLO MAER ARE YOU→Hello maer are you；API/CPU 等缩写仍保留。
- 取消长停顿自动换行：停顿只补句号/逗号，用户思考时不再被强行断行。

## [0.2.1-beta.1] - 2026-12-08

### Added

- 关于页真实版本号、内置更新检查、下载页入口。
- 关于页“减小动效”开关：只停空闲呼吸点/光标闪烁，保留流式显影与发送动画。
- 历史修正学习：专名/缩写整词提取，纯大小写差异按不敏感学习。
- 连续听写队列：上一段识别时可开始下一段，结果按序补粘。
- 预览快速结果与离线定稿交叉淡入；短句 live final 草稿即时显示。
- 流式预览引擎保留预加载；窗口隐藏/空闲用 EcoQoS 降频，热键/显示立即恢复。

### Fixed

- 预览正文 1→3 行、到顶滚动；启动预热；英文缩写大小写。
- 打开下载页/更新检查不再弹 CMD 黑窗。
- Chrome/Edge 右 Alt 菜单焦点、粘贴落空、UIA caret 取不到。
- 隐藏 WebView 仍渲染、隐藏动画和悬浮球 tick 造成的后台 CPU。
- 极短句/短句预览停在 1–2 字；live final 现即时显示。

## [Unreleased]

### Added

- **TSF 上屏跨机通用化与故障兜底（T76，ADR-029）**：注册 zh-CN + en-US 双语言 profile、激活依次尝试；还原改用按 langid 遍历 HKCU User Profile 全部语言子键找「用户启用的 TIP」（修了 GUID 解析 bug）；所有顶层窗口 HKL 快照逐窗还原；激活前落盘 `data/ime-restore.txt` 崩溃后下次启动自动补还原（实测 recover ok）；5s 看门狗兜底 + DELIVER_LOCK 串行化。真机 E2E 复验：committed 32ms、纠错 3 处、restore ok hkl=0x4090409。
- **输入法还原修正 + IME 超时冷却 + 短句门禁放宽（T75，ADR-028）**：zh-CN 还原改用「用户输入法列表里启用的 TIP」（HKCU User Profile），不再用被豆包占用的默认 profile；同一 pid IME 超时后 120s 内直接回退（Qoder 在重启加载新 DLL 前不再每次多等 900ms）；VAD 门禁放宽为 `voiced_ms>=160 || (voiced_ms>=60 && peak>=0.03 && active_ms>=80)`，短促有声不再误报“没收到声音”；注册描述带 NUL 修乱码。真机：英文键盘 E2E committed 22ms、纠错 3 处、restore ok hkl=0x4090409。
- **TSF 输入法式上屏（T74，ADR-027）**：自研最小 TSF 文本服务 `crates/voicelet-ime`（`voicelet_ime.dll`：CLSID/TIP 注册 + 激活线程隐藏窗口 + 命名管道 `\\.\pipe\VoiceletIme2` 双向 hello/ack + `ITfInsertAtSelection` 提交）。`src/ime_delivery.rs`：定稿上屏时记录前台 `GetKeyboardLayout` 的 HKL → `ActivateProfile(FORSESSION)` 临时切到 Voicelet IME → 等目标 pid 客户端并发帧 → 等 ack → 按 HKL 还原（中文回 `GetDefaultLanguageProfile(0x0804)` TIP；英文键盘用 `WM_INPUTLANGCHANGEREQUEST`）。换行/无 HKL/无 TSF 客户端/超时自动回退原剪贴板路径。真机：Edge 提交 34 字 12–187ms（中/英还原均正确）、记事本 21ms、cmd 回退 58ms；`cargo test --release` 135 全过；`app/ui/` 零改动；证据 `docs/evidence/2026-12-15-ime-delivery/`。
- **还原后重做（2026-12-15）**：上一轮（12-14）动效/纠错回归被否，master 还原到 `v0.2.1-beta.2`（`d8fc098`）后以 beta.2 为基线重做流式主识别与长语音，并重新真机验证（原改动存档于 `wip/2026-12-14-quick-stream-archive`）。真机 E2E：短句 5.06s → 34 字、热词纠错 3 处、`stop→paste 56ms`；50.26s → 191 字 133ms；112.6s → 421 字 122ms；无 Qwen 重跑、无 `Language.`、无分段。动效零改动（`app/ui/` 与 beta.2 零差异）。
- **热键抬起补偿（BUG-102）**：`about_to_wait` 每 33ms 用 `GetAsyncKeyState` 校验物理键状态；录音满 800ms 后连续 15 次（约 500ms）读到已松开即补发 `StopRec`，并写 `[hotkey] 抬起事件丢失（物理键已松开 495ms），补发 StopRec`。**自检门禁**：按下初期就读不到异步键状态时永久禁用补偿并留日志，注入/虚拟键盘/远程桌面环境不会误停。悬浮球/托盘启动的录音不参与。
- **热键与流式取证日志**：`[hotkey] DOWN/UP vk=… was_down=… other=…`（独立线程写盘，钩子回调不碰 IO）；`[stream] … 第一帧音频 Xms（声卡到流）`、`[stream] … 首字 Yms（声卡 A + 模型 B）`、每秒 `[stream] heartbeat seq audio last_text`。
- **取消留痕与预览收起**：`stream::cancel()` 清空预览状态并延迟 600ms 收起（2026-12-15 重做时保持 beta.2 的 `preview.html` 原样，不带“已取消”文案）；`CancelRec` 无论是否在录音都留痕。

### Fixed
- **发送动效还原**：`app/ui/preview.html` 上浮模糊淡出恢复 420ms（曾被压到 120ms）、`float/delayed` 时长恢复 420/320、文案恢复“已校正 N 处 · 正在发送…”/“已定稿 · 正在发送…”。提速只在识别链路，动画不参与。真机 E2E 实测上屏 `stop→paste` 68–79ms 与动画时长无关。
- **修饰键残留导致误关窗口（BUG-103）**：新增 `output::release_modifiers()`，在 `paste_text` 前后、`type_text_animated` 之前清掉 Ctrl/Shift/Alt/Win/Menu 的按下状态（只清物理已松开的）。此前 Alt 残留会让注入换行变成 Alt+Enter、注入 V 变成 Ctrl+W，在浏览器/资源管理器里等于关窗口。
- **流式主识别（ADR-026）**：流式 X-ASR 常驻并总启动，识别终稿写入共享槽，松手后最多 250ms 取终稿直接上屏（`[asr] fast stream`）；离线 Qwen/分块只作流式缺失或退化时的兜底。识别速度从松开后 4–6s 降到 ≤400ms（短句 ≥12 倍，长文整段粘贴 ≥30 倍）；>60s 长话连续无分段、无“识别中/正在处理”阶段。证据 `docs/evidence/2026-12-14-quick-stream/`。

- **AI 纠错研究轨（R1）**：新增 `docs/research/ai-correction.md` 与 ADR-016 草案；明确解码期偏置/本地小模型/云 LLM 三路线、数据不出机、diff 预览+人工采纳、金标集评估与超时回退。仅研究，不实现。
- **版本一致性（P7）**：安装器/卸载器通过 `build-support/winres.rs` 生成版本资源（OriginalFilename 分别为 voicelet-setup.exe/uninstall.exe）；主窗关于页版本由 `__appVersion` 推送；新增 `verify/version-consistency.ps1` 并纳入 run-all。证据 `docs/evidence/2026-12-07-version-consistency/`。
- **三资产本地 dry-run（P6）**：`packaging/build.ps1` 构建在线安装器、完整安装包（含 WebView2 x64 离线安装器）与便携 ZIP；`fetch-webview2.ps1` 拉取 294MB 离线安装器；`verify-release.ps1` 校验 manifest/SHA256/包内结构。在线安装器内置卸载器，完整包为 setup-full.zip（解压运行）；签名/真实 Release 上传待 P8。证据 `docs/evidence/2026-12-07-release-assets/`。
- **安装核心 / 安装器 / 卸载器（P5）**：`voicelet-install-core` 实现载荷复制、install.json、IShellLink 快捷方式、HKCU/HKLM 卸载项、HKCU 自启、保留/删数据卸载；在线模式下载 manifest/payload、SHA256、tar 解压。安装器 UI 接真实进度，卸载器默认保留用户数据。证据 `docs/evidence/2026-12-07-install-core/`。全机 UAC、WebView2 内置安装器与三资产打包仍待 P6/P8。
- **三根分离（P4）**：`voicelet-shared::paths` 解析程序根/数据根/模型根；安装版以 `install.json` 标记，数据根 `%LOCALAPPDATA%\Voicelet`，便携版保持单根；WebView2 UDF 固定数据根；安装版首次启动复制旧 config/data 到数据根。`preflight` 报告增加 data_root/model_root/installed；UI/stream/runtime 用程序根，config/data/logs/models 用数据根。证据 `docs/evidence/2026-12-07-three-root/`。真实 GUI stage 待生产实例关闭后补跑。
- **纯数字/符号/过短待确认门禁**：识别结果归一化后先过 `voicelet_shared::gate`；纯数字、纯符号、语义字符少于阈值时不自动上屏，写入历史 `held/reason`，主窗“待确认”横幅提供确认上屏/复制/丢弃；预览模式用 `__pvHold` 显示“待确认 · 未上屏”，不自动发送。设置页新增“纯数字/符号”开关与“过短内容”阈值（默认 2，可关）。证据：`gate` 单测 6/6、UI 无头断言、`verify/numeric-gate-check.js`。
- **安装器 UI 原型（ADR-013）**：原生 Rust 单文件/单窗口七页（欢迎/许可/位置/选项/环境/进度/完成），真实环境探测、用户/全机切换、交互 Demo；不执行真实安装。证据 `docs/evidence/2026-12-04-installer-ui-prototype/`。安装核心/三根分离/卸载器/UAC/在线离线打包仍未开始。
- **首启 v1 落 app**：欢迎→麦克风→模型→测试，无跳过；环境/麦克风/模型/输出落框四道门禁；右侧准备栏；真实 CABLE WAV 识别 15 字进入测试框。证据 `docs/evidence/2026-11-27-onboarding-v1/`。
- **原生环境预检**：`src/preflight.rs` 检查 WebView2/Windows/runtime/ui/目录可写/磁盘/音频；`--preflight-json`；缺失时原生提示并退出 2；WebView2 UDF 显式到 `data/cache/webview2`。
- **本地模型导入校验**：`download::validate_dir` + `PickModelDir`；Qwen 按 tokenizer、SenseVoice/FireRed 按目录 marker 区分；设置页“浏览”与首启共用。
- **投递结果回传**：`deliver_text` 返回 `{mode,chars}`，首启测试框只有文字真的进入才通过。
- **热键保留组合拒绝**：Win+*、Alt+Tab/Esc/F4、Ctrl+Esc、Shift+F10 等不再允许。
- **开发版优先顺序与延期发布记录**：新增 ADR-012（开发版/首启优先，发布工程延期）、`docs/architecture/voicelet-shipping/installer-deferred-design.md`（三产物、原生安装器 UI、默认路径未决、三根/UDF、版本模块、快捷方式/自启、用户环境清单）。`项目跟踪.md` 新增唯一推进表。
- **首启四页样板**：`prototype-html/onboarding-v1.html` 完成欢迎→麦克风→模型→测试；18/18 无头交互、49/49 图标对齐、S7 PASS-WITH-RISK。生产已按此落 `app/ui`（见上条），样板保留作视觉对照。证据 `docs/evidence/2026-11-27-onboarding-prototype/`。
- **发布结构目标态与结构图**：新增 `docs/architecture/voicelet-shipping/`，覆盖公开仓库、构建/签名流水线、便携发布物、运行时四层边界；附可交互 HTML、证据索引与 9/9 无头检查。说明目标态，不代表发布工程已完成。
- **文档总索引/证据索引/归档索引**：新增 `docs/README.md`、`docs/evidence/README.md`、`docs/archive/README.md`，把“去哪找”与“什么已归档”从 README 里拆出来。

### Fixed

- **BUG-101 传送链路注入 Esc 误关软件**：删除 `dismiss_alt_menu` 及全部 Esc/Alt 注入点；低层钩子吞掉热键自身按键，Alt 不再落到前台软件（Chromium 菜单从根上不再弹出）。上屏只剩整段粘贴 + 逐字回退。ADR-026。
- **BUG-100 切换触发模式不生效**：设置里从“按住说话”改成“按一次开/再按关”后，热键钩子仍按旧模式运行，必须重启才生效。`SaveConfig` 现在在热键字符串或模式任一变化时重注册钩子；新增单测 `mode_change_requires_hotkey_reapply`。验证：`cargo test --release` 132 全过；真实钩子两次右 Alt 轻点，第一次开始、松开不停止、第二次才停止。证据 `docs/evidence/2026-12-14-toggle-mode/`。
- **BUG-099 长音频最终只出 `Language.`/截断**：Qwen3-ASR 约 30 秒上限；用户 38.76s/59.71s 记录预览 166/170 字、最终 9 字 `Language.`。新增 `asr::degenerate` 与长音频守卫：Qwen 超过 28s 且预览可用时直接保留预览全文；无预览时按模型能力表分块（Qwen 15/20s，SenseVoice/FireRed 40/48s）并在停顿处切块；非预览模式仅在流式模型缺失时启动录音期后台 LongSession 兜底；移除“请拆短再试”。证据 `docs/evidence/2026-12-12-long-audio/`。
- **0.2.0-beta.2**：数字后处理不再把单字 `千/百/万/亿` 直接转阿拉伯数字（`千问/百度/千米/千克/十字/百姓/万能` 保持原样）；纯数字待确认在预览框直接提供“确认上屏/复制/丢弃”；长句后短句预览已出字但 VAD 误判时，用预览结果兜底再识别。BUG-084/085/086。
- **BUG-083**：流式预览框多行文字压住“正在听…”状态行。`.card` 栅格首行由固定 `var(--preview-line)` 改为 `minmax(var(--preview-line), auto)`，文字增长时状态行正常下移；超过 6 行仍在预览框内部滚动。Edge/WebView2 同内核 520×330 矩形断言：1/2/6 行均不重叠，六行内部滚动 160>134；`verify/preview-prod-check.js` 增加两行/六行回归断言。证据 `docs/evidence/2026-12-07-preview-multiline-overlap/`。
- **BUG-019 / BUG-076 / BUG-077 / BUG-078**：本机模型浏览校验、首启可跳过、输出假通过、“进度自动保存”文案；见 `BUG记录表.md` 与首启证据。
- **BUG-018（残余）**：设置页“下载至”注释补文件夹图标与“改路径后下载与加载都跟随新路径”说明；计算设备 GPU 档仍随 BUG-016/M6。
- **BUG-080**：热键拒绝 Win、Esc、Alt/Ctrl+Tab、Alt+F4、Shift+F10、Alt/Ctrl/Shift+Space、Ctrl+Alt+Delete、裸多修饰键；前端校验与后端 `SaveConfig`/`normalize` 双层兜底。
- **BUG-019**：手输模型目录统一走后端 `validate_dir`；失败提示并恢复已生效路径，成功才保存，下一次识别立即使用新目录。
- **BUG-015**：模型缺失时启动/录音前即拦截；未就绪禁用录音按钮，缺口说完才报。每次识别重开 CLI 子进程按 ADR-002 保留。
- **BUG-074**：生产预览框 listening 录制标复验为 11px 红方块（radius 3px、recpulse、无波形），证据 `docs/evidence/2026-11-27-m11-bugfix/BUG-074/`。
- **BUG-075**：生产预览框 listening 态复验实时标点（真实 live 样本显示逗号/顿号），live tokens 与单测同轮复跑；真人长听写并入 Gate 4。
- **BUG-081 / BUG-082**：首启全窗覆盖标题栏导致窗口无法拖动；麦克风来源分段按钮样式不统一、选中态不清。已改说明卡+顶部拖动区。
- **BUG-079 / BUG-080**：环境预检与热键保留组合拒绝已实装；WebView2 缺失 VM 与热键逐组合复测仍待办。

### Changed

- **0.2.0-beta.3**：按用户要求移除“纯数字/符号/过短内容待确认”整套门禁与 UI；识别结果直接按正常流程上屏，不再弹确认按钮、不再写待确认历史标记。
- **仓库治理（2026-12-08）**：仓库重建为干净历史，旧 `.git` 已打包留档；`verify/` 的 Edge profile、截图、一次性实验页移出，保留门禁脚本与最小夹具；`docs/evidence` 只保留被文档引用的 104 个文件，完整证据归档到项目外；`对抗测试/`、`app/backup/`、重复根 `runtime/` 移出仓库。新增 `docs/03-研究/已知问题与根因.md`（内部资料，不在公开仓库），把已修/未决问题按根因与防回归整理成可查询索引。
- **主窗图标/Alt+Tab 自动检查**：`window-icon-check.ps1` 验证主窗图标句柄、APPWINDOW、非 TOOLWINDOW；检查后恢复隐藏。图标图形仍人工看。证据 `docs/evidence/2026-12-07-window-icon/`。
- **安装器取消 UI 验证**：190MB 假载荷复制中按左箭头取消，程序根清理、未写卸载键；`--no-desktop/--no-startmenu` 测试参数已接。证据 `docs/evidence/2026-12-07-install-cancel/`。
- **安装器取消**：Progress 页新增“取消安装”，取消标志贯穿离线复制与在线 curl 下载；取消后未完成的程序根清理。`InstallJob` 单测覆盖立即取消。三资产已重打包。
- **在线安装负向验证**：SHA256 不匹配与 manifest 404 均明确失败、未创建程序根/未写注册表。证据 `docs/evidence/2026-12-07-online-negative/`。
- **在线安装 HTTP 路径验证**：本地 HTTP manifest → 下载 portable zip → SHA256 → 安装成功；`file://` 之外的网络路径已覆盖。证据 `docs/evidence/2026-12-07-online-http/`。
- **卸载器确认框实机测试**：`uninstall-ui-check.ps1` 真实点击两次 MessageBox，保留/删除数据两条路径均通过；程序根/卸载键清理，临时卸载器自删。证据 `docs/evidence/2026-12-07-uninstall-ui/`。
- **签名链路自测**：`packaging/sign.ps1` 增加无 signtool 时的 `Set-AuthenticodeSignature` 回退；自签名证书端到端签名成功，证书清理完整。真实 CA 签名仍待 P8。证据 `docs/evidence/2026-12-07-signing-pipeline/`。
- **最终 GUI 套件复跑**：`run-all -Gui` 14 项全 PASS（含 bar-click 修复后）；证据 `docs/evidence/2026-12-07-final-gui-suite/`。生产实例已重启。
- **P8 签字清单与签名校验**：新增 `docs/release/p8-gate4-checklist.md`（主程序/安装卸载/干净 VM/签名 Release）与 `packaging/check-signatures.ps1`；当前资产未签名，按预期 FAIL。
- **全机安装 UAC 提权**：安装器选“全机安装”时用 `ShellExecuteExW runas` 重启自身，提权实例直接进 Env 页继续；卸载器检测 `install.json.scope=all-users` 时同样以管理员身份重启临时卸载器。真实 UAC 弹窗/取消回退仍待实机签字。
- **P8 发布脚手架**：新增 `.github/workflows/release.yml`（测试→抓 WebView2→构建→可选签名→校验→artifact/draft release）、`packaging/sign.ps1`、`packaging/release-notes.md` 与打包说明；仍未配置证书/真实 Release，P8 继续等 Gate 4。
- **完整安装器改单文件 SFX**：`setup-full.exe` 尾部携带 payload+WebView2 bundle，运行时自解压；不再发 setup-full.zip。`verify-release.ps1` 校验尾部 magic/length 并解出 payload。证据已刷新。
- **真实 stage 门禁复验**：预览多行拆为独立 `preview-multiline-check.js`；`preview-prod-check.js` 标记断言按 DPI 容差；缺预览模型/纯数字 UI 检查改为可拦截 IPC 的确定性断言。真实 Wry stage 全部通过；生产 exe 已部署并重启。证据 `docs/evidence/2026-12-07-real-stage-gates/`。
- **发布工程计划（P0）**：新增 ADR-014（安装器/卸载器拆为 Cargo workspace 独立 crate、共享 UI/路径/版本薄层）与 ADR-015（三根分离 + install.json、安装版程序根 2 个 exe、便携版 1 个 exe、WebView2 UDF 到数据根）；发布矩阵定为 3 资产（在线安装器/完整安装器/便携 ZIP）；完整安装器内置 WebView2、不带模型。仅决策与文档，代码未动；执行顺序见 `项目跟踪.md` 2026-12-07 计划与批准计划文件。
- **Logo 全链路统一**：exe/任务栏/托盘/主窗标题栏/首启/安装器全部改用同一张完整 D2 话泡角色，只缩放不改样式；16–256 PNG 与 ICO 全部从完整图形重建，旧 small/mid 简化稿废弃。主窗为 `with_html` 注入，图标改为内嵌 data URI，修复标题栏空框。证据 `docs/evidence/2026-12-04-logo-unification/`。
- **项目迁移与改名**：整库从 `F:\MiniVoco` 迁至 `D:\AAA\APP\MiniVoco`（43,655 文件 / 12.846GB，0 失败），随后目录改名为 **`D:\AAA\APP\Voicelet`**，与产品同名；`app/models` 联接点重建，脚本/文档路径更新 103 个文件；大项目白名单与入口文档已登记。旧 F: 副本已按用户要求全部清理（moved/backups 送回收站，test 永久删除），不保留原始备份。证据 `docs/evidence/2026-11-27-project-move/`。
- **首启交互**：麦克风来源改为“SayAll 无线麦 / 系统麦克风”两张说明卡，默认按 SayAll+CABLE 状态选择；首启顶部标题条可拖动窗口（实测位移 100×100）。
- **开发版优先**：安装器/三产物/CI/签名/版本模块/三根分离全部延期到 M11/M12 之后；当前先做新首启、环境预检、麦克风/模型门禁、输出落框与 Gate 4 实机验收（ADR-012）。
- **程序根**：移除 `F:\MiniVoco` 回退，缺 `runtime/`/`ui/` 时明确报错；历史条目改用当前引擎/设备。
- **生产 app**：`app/voicelet.exe` 更新为预检/首启 v1 构建；主界面冒烟通过，`onboarded` 仍按用户配置。
- **许可证**：项目改为 Apache-2.0，新增 `LICENSE`，`Cargo.toml`/README/项目跟踪同步；第三方声明与模型许可仍待补。
- README 增加“文档导航”，并明确 `app/` 当前只是研发交付目录、正式发布物是 portable ZIP（主包不含模型）。
- 项目跟踪/操作规范/AGENTS 同步：当前版本 0.2.0（内部）、Voicelet 品牌、当前 UI 入口 `app/ui/index.html`、发布前阻断项与归档状态。

## [0.2.0] - 2026-11-26

### Added

- **实时流式预览框（第一版，生产默认关闭）**：接入 sherpa-onnx C API 在线识别（专用中英双语流式模型，包 458MB / 安装约 60MB）；热键触发即弹出，未说话闪点，说话中实时 partial；停录后离线模型定稿、热词强高亮/模型差异弱提示；4 种发送动画（收拢发光/上浮模糊/纸飞机/延迟粘贴）；支持任务栏上方与 Win32+UIA caret 跟随（失败回退底部）。设置页新增预览模型下载/位置/动画；生产保持 `desktop_preview=false`、`out=type`，待真机验收粘贴落点、UIA caret 与下载 UI 后再启用。证据 `docs/evidence/2026-11-24-live-preview/`。
- **“文字输出”双开关：语音条 / 文字预览框（BUG-066）**：设置页文字输出新增两个互斥开关；打开预览自动切到剪贴板并禁用直输/速度，两个都关=桌面无浮层。预览仅在文本开始输出时出现、完成后 5 秒隐藏；错误用同一 Stream 窗口显示红色错误卡，不再弹 Bar。命令层强制互斥，Bar 模式 Stream 不显示、Preview 模式 Bar 不显示；手改 `preview+type` 由 normalize 纠正。真实 WAV 三模式验证：bar=69/stream=0、preview=0/103、none=0/0，均 both=0；生产 exe `fc4a4255…b1e9`。证据 `docs/evidence/2026-11-23-desktop-overlay-modes/`。
- **语音条 Face ID 状态流（BUG-065）**：停录后 150×30 胶囊在 200ms 内缩成 30×30 圆，识别 + 实际打字全程显示 spinner；`deliver_text` 返回（最后一个字/粘贴完成）后立即变成绿勾，停留 1000ms 再 180ms 淡出/缩小。错误改为红色实心圆 + 白色 X，无文字；停留按“没收到 2000 / 设备 2600 / 没听清 2800ms”。录音态保留 17 根实时柱、24px 条带、9.5px 计时；无静态柱、无旧 busy/ok 文字。非录音态用窗口 region（40×40）让透明 gutter 点击穿透；录音态用 `WH_MOUSE_LL`（只在录音时安装）点击胶囊停止。新增 `--bar-flow-test`、`--bar-wav-test=<wav>` 自检入口与 `verify/bar-*.ps1`；`cargo test --release` 42/42。证据 `docs/evidence/2026-11-23-voice-bar-prod/`，生产 exe SHA-256 `d2e30645f966dffa2b060fed0219145701d90aa9c71e0e921ec92cf629257570`。
- **英文单词首字母大写（BUG-063）**：识别后在热词/拼音纠错之后、句尾标点之前做 Title Case；每个全小写英文单词首字母大写，URL/邮箱/代码/路径/数字/下划线/连字符和已有大小写混用词（GitHub/iPhone/API）保持原样；中文不动。设置-文字输出新增“英文首字母”开关，默认开启，旧 config 缺字段也按开启处理。历史、流式显影、直输、剪贴板使用同一份结果；`cargo test` 38/38。证据 `docs/evidence/2026-11-23-english-capitalization/`。
- **Rare UI streaming-response 流式显影（BUG-062）**：主窗识别历史顶部新增“最近一次识别”卡，桌面新增任务栏上方 Mock 流式浮层；按实际 SendInput 进度逐词显影，使用官方真值 blur(4px)+translateY(4px)+.35s spring、2px 光标 1.05s 闪烁、中文 1–3 字/标点/英文词切分；完成后主卡保留可复制/按组件节奏重播，浮层 5 秒自动隐藏且不抢焦点。外部微信/Word 的文字无法由 MiniVoco 加模糊，本轮仅做软件自身两处回显。证据 `docs/evidence/2026-11-23-streaming-response/`。
- **模型下载确认/进度模态框**：模型选择器与首启下载入口改为先确认模型名、体积、目标路径；下载中显示百分比、已下载/总量、速度、状态，支持取消与失败重试；成功显示校验路径并可切换模型。后端补 `done/total` 进度、取消信号、Job Object 清理；风格按 Rare UI/shadcn 特征自绘（项目非 React+Tailwind，未直接引用组件源码）；下载源支持 GitHub 官方 + gh-proxy.com + ghproxy.net，手动选择/自动回退/下载中换源，并对代理包做官方 sha256 校验。首启与设置页共用。证据 `docs/evidence/2026-11-23-adversarial-fix/download-confirm.png`、`download-modal.png`。
- **三款模型真实下载与切换**：SenseVoice-Small、Qwen3-ASR-0.6B、FireRedASR2-CTC 全部改为官方 GitHub release 真下载（curl 进度 + Rust 原生 bz2/tar 解压 + 各自必需文件校验），下载完成才写 `downloaded` 并刷新状态；模型选择器/首启不再显示「未开放」，任意已下载模型可切换并进入识别参数（Qwen 用 conv_frontend/encoder/decoder/tokenizer，FireRed 用 CTC + tokens）。新增 `--download-model=DIR --download-engine=qwen|firered` 自测/修复入口。Qwen 官方一键包为 0.6B，FireRed 采用更快的 FireRedASR2-CTC。
- **热词真实纠错**：正确词转拼音做同音/近音窗口匹配，易错写法优先精确替换；`fuzzy` 开关控制模糊层，SenseVoice 不支持解码期热词已在 UI 明示。单元测试 5/5 + 真实 ASR 端到端 `放时间→上班时间` 证据。
- **原生 UI B2：文本/输入**：DirectWrite 中文（Microsoft YaHei UI）+ 系统字体回退；单/多行输入框、光标/选区、水平/垂直滚动、`Ctrl+A/C/X/V`、剪贴板换行归一化；Win32 `WM_IME_*` 接入微软拼音——内联组合串（蓝色下划线）、候选窗贴光标、空格提交、焦点丢失取消组合。新增 `verify/native-ui/b2-check.ps1`（42 项断言：含真实鼠标拖选、多行上下/Home/End、Emoji 代理对、IME Esc 取消、125%/150%/200% DPI、滚动收敛）与 `docs/evidence/2026-11-22-native-ui-b2/`；B2 自测 PASS，待 G-B2，B3 未开始。
- **桌面语音条**（voice-note 形态）：150×30 胶囊（按钮 22 / 柱宽 1.5 / 时间 9.5px），独立置顶窗口、任务栏上方居中、不抢焦点、不进任务栏与 Alt+Tab；录音态红底、柱高由真实 RMS 驱动并从右往左流逝，识别/完成/失败只换图标与颜色。
- **全局热键改用 `WH_KEYBOARD_LL` 低级键盘钩子**：支持右 Alt 这类纯修饰键按住说话，主窗关闭/后台照样触发，不再吞掉普通键；按住/切换两种模式。
- **模型状态推送**：后端按磁盘实际状态推送真实模型目录与 `model.int8.onnx` / `tokens.txt` 是否存在，「已下载」不再写死；自定义路径等于默认路径时仍按空串存，保持跟随软件根目录。
- **本地检索**：搜索框同时检索热词库、学习记录、识别历史，显示「已检索 N 处本地来源」+ 三张命中卡片 + 前 6 条命中。
- **组件库实装**：主题选择器真实迷你预览（浅/深/跟随系统）、删除按钮桶盖旋开 + 面板滑出 + 确认变勾、提示扇形堆叠 + 悬停展开 + 关闭、点阵球接真实电平、导航滑动指示条 + 指针邻近位移、数字滚轮缓出 + 边缘渐隐。
- 语音条自检 `--bar-test`（`MINIVOCO_BAR_TEST_SECS` 可调时长）、打字自检 `--type-test`。
- **模拟打字补完整**：逐字注入 + 0.8–1.2 确定性节拍抖动 + 标点停顿（句末 240ms / 句内 90ms）+ 每 5 字回传进度；状态胶囊变「上屏中 N/M」并带微光扫过；连续注入失败 5 次回退剪贴板。
- **自绘无边框标题栏**：去掉系统标题栏，改为可拖拽标题栏 + 自绘最小化/最大化/关闭（关闭 = 收进托盘）。
- **图标补齐**：左侧导航 4 个、卡片标题 8 个，均按原型 Lucide 路径；滚动条改 8px 细样式。
- **主窗圆角与外阴影**：软件本体整体 12px 圆角（不是内部组件），窗口四周留 24px 透明边用于投射淡阴影 `0 12px 32px -8px rgba(0,0,0,.16)` + 1px 描边，暗色单独一套更深阴影；窗口与 WebView **双层都设透明**，圆角外真正透出桌面。
- **关于页真实路径**：程序目录 / 模型目录 / 配置文件 / 日志文件 / 模型下载源，全部由后端按磁盘实测推送；去掉与「程序位置」重复的一行。
- 启动参数 `--page=p-xxx`：直接打开指定页面，便于自检与截图。

### Changed

- **品牌重塑：MiniVoco → Voicelet**。产品名、窗口标题、托盘菜单/tooltip、顶栏字标、关于页、首启标题、日志路径全部改为 Voicelet；中文副标题保留“本地离线语音输入”，中文不另造品牌。命名依据与撞名初筛见 `docs/brand/naming-evaluation.md`，决策见 `docs/adr/ADR-011-rebrand.md`。
- **视觉对齐收口**：所有图标改为固定图标盒 + flex，移除 `.ic` 的 `vertical-align` 假修复；顶栏状态胶囊改真实 6px 圆点；多行开关行标签对齐第一行；下载弹窗图标/标题、首启混排标题、导航/卡片/按钮/日志标题统一光学偏移；预览浮层改首行 grid，圆点/方块/环/勾/X 同心，error/done 文字同排，修正 `--ease` 未定义和 text/meta 裁切。DOM 几何审计 20/20 主窗 + 6/6 预览状态通过，证据 `docs/evidence/2026-11-26-visual-alignment/`。
- **新应用图标**：D2 话泡角色（墨黑圆角方块 + 纸白话泡 + 眼睛/微笑 + 声波），新增 16/20/24/32/40/48/64/128/256 多尺寸 PNG 与 `voicelet.ico`；exe 资源 ID 1 内嵌图标与 VERSIONINFO，主窗 `WM_SETICON` 设置 16/32，托盘 `Icon::from_resource(1, (32,32))`。图标方向 16px 自测见 `docs/evidence/2026-11-26-icon-directions/`。
- **单实例升级兼容**：新 exe 同时持有 `Local\Voicelet-singleton` 和旧 `Local\MiniVoco-singleton` 一个版本周期；旧 exe 在新 exe 运行时无法起第二个托盘/热键钩子。
- **自启动迁移**：旧 HKCU Run 值 `MiniVoco` 只在指向 `minivoco.exe` 时迁移到 `Voicelet`，先写新值回读成功再删旧值，快照写 `data/rebrand-migration.json`；陌生路径不覆盖。
- **日志迁移**：新日志 `data/logs/voicelet.log`；首次启动复制旧 `minivoco.log`，旧文件保留。
- **数据零改动**：`config.json`、`data/`、`models/` 目录名与字段不变；`app/models` junction 不动；安装目录 `F:\MiniVoco` 本阶段不重命名。
- 包名/产物改为 `voicelet` / `voicelet.exe`；版本 0.1.0 → 0.2.0；`build.rs` 使用 embed-resource 嵌入图标与版本信息。
- 旧 exe `app/minivoco.exe` 保留，Gate 4 验收通过后才改名 `.legacy` 作为回滚。

- **预览框录制标改回红色方块（BUG-074）**：生产 `app/ui/preview.html` 原先仍沿用旧 `.dot + .bars` 四柱波形；现在删除波形/闪烁点，改为原型同款 `.rec-shape`：armed 呼吸圆点、listening 11px 红色圆角方块（r=3px，脉冲）、correcting 琥珀方块、finalizing 旋转环。v1 Lab 52/52，截图见 `docs/evidence/2026-11-26-preview-square-recording/`；待重启生产加载。
- **移除纸飞机发送动画（2026-11-26）**：预览发送动画删除 `plane` 选项/代码/SVG 与配置白名单；旧配置 `preview_anim="plane"` 会回落 `float`。最终保留 `float`（默认）、`collapse`、`delayed` 三种。生产 UI 与预览卡同步移除，无纸飞机残留。
- **发送动画定稿旧版“上浮模糊淡出”（2026-11-25）**：用户决定停止迭代新发送动画，预览默认改为 `float`：发送时绿勾、动画开始即粘贴、结束后停留 700ms；`config.preview_anim`、Rust 默认/兜底、设置页下拉同步为 float。v2 的圆点跳跃/下坠仅保留为已否决原型，不进入生产。生产 exe `0b4152c7…de890`、UI `3acdab93…e7dd`，配置已写 `preview_anim=float`。
- **标点合并为单一开关、打字速度档位拉开（BUG-071）**：删除独立的「句尾标点」开关，只保留「自动标点/断句」：开=按停顿和语义补句中逗号、句末标点和断行；关=保留识别原文，不添加也不删除标点。旧配置 `punc` 字段保留但不再生效。打字速度改为 fast/normal/slow = 12/45/140ms/字（约 80/22/7 字/秒），标点停顿同步缩放（120/40、240/90、360/140ms），并用高精度 waitable timer 避免 Windows 15.6ms 粒度抹平档位。速度只在「模拟打字（直输）」生效；剪贴板/预览下禁用并显示原因，不再出现“可选但无效”。正常日志新增 `上屏 N字 mode=… speed=… 用时…ms`。生产 exe `87bacdb2…d2a3`、UI `9b403757…a1bf`；证据 `docs/evidence/2026-11-24-punctuation-speed/`。
- **设置页输入检测改为手动设备连接测试（BUG-064）**：删除常驻“输入电平”条、百分比和 `levelTest`；改为“点击检测”按钮，按所选设备严格打开一次并立即释放，成功显示绿色“设备已连接”，失败红色“设备未连接”。不再在设置页后台自动占用麦克风；切页/换设备只复位。`cargo test` 40/40。证据 `docs/evidence/2026-11-23-mic-status/`。
- **UI 生成入口切换**：`app/ui/index.html` 作为唯一实际交付源；历史 `verify/build-app.js` 模板与当前壳层已不同步，直接运行会覆盖下载/窗口修复，因此加了防误覆盖保护（无 `--force` 拒写，先备份）。后续界面修改直接改 `app/ui/index.html`。
- **主窗改为满窗、无外边距/外阴影**：`app/ui/index.html` 去掉 24px 透明边距、12px 圆角与 `.app` 外阴影（body padding 0、100vh、box-shadow none），修复用户反馈的“全屏不是全屏、空一段、阴影太浓”（BUG-041）；`verify/build-app.js` 同步，重建不回退。
- **原生 UI 迁移终止**：用户 2026-11-22 决定停止 B4/B5/B6 与 1:1 复刻，继续交付 WebView2 界面（ADR-005，取代 ADR-004）；B1/B2 原生代码与证据仅作历史实验，不再作为交付路径。
- 热键实现由 `RegisterHotKey` 换为 `WH_KEYBOARD_LL`：裸右 Alt 原先注册成功但永不触发，且普通键会被全局吞掉。
- 语音条形态由 480×76 深色大胶囊返工为 150×30 voice-note（BUG-011 返工）。
- 热力图由 12 周 × 11px 固定格改为 52 周 × 1fr 正方形格，横向铺满卡片（BUG-024）。
- 模型下拉宽度 330 → 420，评分列固定 140px、右侧动作槽固定 56px（BUG-025）。
- 页内语音条停止显示，录音提示只保留桌面浮条（BUG-023）。
- 暗色主题补全 `html.dark` 令牌与按钮 hover，切主题时点阵球同步换色。
- 空识别结果由「已上屏 0 字」改为提示「没听清」，且不写入历史。

### Deprecated

- 原生 Direct2D 主界面迁移（ADR-004）与 `minivoco-native.exe` / `--page=p-set` 实验路径；保留代码但不支持、不再开发。

### Removed

- 「句尾标点」开关及其“删除末尾标点”行为（BUG-071）；由「自动标点/断句」单一开关统一控制补标点与断句，关闭时不再删除识别原文标点。
- 主窗左下角页内语音条（`.floatpill`，保留 DOM 仅隐藏，避免打断既有 JS 引用）。

### Fixed

- **长语音识别一直转圈、无输出（BUG-073）**：根因不是 ASR，而是 `textnorm::semantic_punct` 插入 3 字节中文逗号后只前进 1 字节，长文本连词（但是/不过/所以…）触发 `out[search..]` 的 UTF-8 边界 panic；worker 不返回，`rec_busy` 永不释放。修复搜索偏移为 `"，".len()`，新增 UTF-8 边界单测；同时加 ASR 子进程 30s 硬超时、剪贴板 3s 超时、整段识别 45s 看门狗，超时清 busy、报错、允许再次录音并丢弃晚到结果。同一个 15.9s 卡死 WAV 修复后 1505ms 输出 52 字；短 WAV 仍正常；`cargo test` 80/80；生产 exe `4fd9cb87…65a1`，PID 29648。证据 `docs/evidence/2026-11-26-long-audio-timeout/`。
- **live/流式预览模型下载不下来（BUG-072）**：预览下载原先每个源只尝试一次、不续传；curl 继承已死的系统代理 `127.0.0.1:59371`，三源全部 curl 7；失败后 UI 又立即 `getPreviewModel` 把错误覆盖成“未下载”。现在预览与 `--download-model` 共用同一重试 helper：同源断点续传最多 64 次、无新增才换源、`__NORANGE__/__STALL__` 换源、错误前缀清理；curl 统一直连（`--noproxy *`）；进度按消息变化推进；失败保留详细原因且按钮可重试。真实回归从 22,670,720 字节断点续传到 458,187,351 字节，SHA256 `2b7c6332…d9553d7` 校验通过并安装四件套；另做 4MB 首包断流故障注入，curl 18 后自动从 `Range: bytes=4194304-` 续传完成。生产已安装同一模型。顺带修复 `[hidden]` 被 `.mini/.note` 覆盖导致“已下载”后按钮/空进度条仍显示。证据 `docs/evidence/2026-11-25-final-float-preview-download/`。
- **剪贴板模式下打字速度三档全部无效、体感无区别（BUG-071）**：生产 `out=clip` 时 `deliver_text` 直接粘贴，`type_text_animated` 不执行；旧 UI 只在预览开启时禁用速度。现在纯剪贴板也禁用速度并标注「打字速度（剪贴板不使用）」，切回直输立即恢复；直输三档实测 20 字 fast 470ms / normal 1396ms / slow 3556ms，文本一致，normal/fast=2.97、slow/normal=2.55。UI CDP、320px、生产只读检查均通过；单实例 7/7，托盘 1 live 无 ghost。
- **文字后处理：英文 Title Case、自动断句/标点/换行、汉语数字转阿拉伯（BUG-070）**：英文全大写改为 Title Case（HELLO→Hello、DON'T→Don't），API/CPU/URL/PDF 等缩写保留；SenseVoice 改 `use-itn=0` 并新增 tokens/timestamps 解析；本地后处理按停顿 + 语义（问候、连接词、时间标签、问句）自动补逗号/句号/换行，**不执行“逗号/句号”语音口令**（用户明确不要）；汉语数字上下文转阿拉伯（计数串、位值、日期/时间/百分比/电话/小数、成语保护）；`\n` 改 VK_RETURN 真实换行，历史 pre-wrap；设置→文字输出新增“自动标点/数字转阿拉伯”开关。实测：TTS natural `你好，世界，今天天气不错，我们出去玩吧。`；numbers `2026年11月24日，早上9点至下午5点，50%。`；2s 停顿两行 `第1行内容/第2行内容。`；`五六七八九十十一十二十三十四→567891011121314`。`cargo test` 69/69；生产 exe `dab9a533…b0d1`，UI `185b6d30…cdf4`；证据 `docs/evidence/2026-11-24-text-normalization/`。
- **没说话却上屏「嗯」（BUG-069）**：录音不再用单一峰值门限，新增本地人声门禁（自适应噪声底 + 过零率 + 60–400Hz 自相关浊音）：`voiced_ms < 160` 时不调用 ASR、不写历史、不上屏，只显示「没收到声音 · 说话时间太短」；通过后按首/末浊音帧 ±200ms 裁剪再送识别。ASR 后增加窄兜底：只含「嗯/呃/啊…」且浊音 <400ms 的文本也不上屏。生产历史中 3 条 0.6/1.12/1.9s 的 `U+55EF`「嗯」确认为底噪/敲击被送模型所致。实测全零/白噪/点击/100Hz 嗡声 0.6–4.2s 全部拒绝（voiced 0–20ms），`zh.wav` voiced 3120ms、生产 `last.wav` voiced 1360ms 通过；隔离副本 `white-1.2s` 历史 13→13，`zh.wav` 历史 13→14（识别 1401ms/12字）。`cargo test --release` 53/53；生产 exe `1adbeb2f…5b4c04`，UI 未改 `39c287a7…cf55`；证据 `docs/evidence/2026-11-24-silent-hallucination/`。
- **语音条录音态体验（BUG-068）**：停录缩圆改为固定尺寸 `.capsule`/`.disc` 两层交叉淡入淡出，只动 opacity/transform；切 busy 前先停绘制、清 canvas、同步隐藏录音层，松键后不再有红柱残留在圆里。电平窗口 1600→约 10ms（按采样率换算），事件循环录音中 33ms tick、电平限 30Hz、只推可见 WebView，语音条可见时不再驱动主窗点阵；bar 绘制 60fps、快速起振/较慢回落。StartRec 先亮语音条再初始化声卡，StopRec 先切 busy/收波形再复制样本。隔离副本实测（b837→aa4e）：recLatency 118.3→22.5ms，stopLatency 411.1→6.6ms，capHidden 89.6→0ms，busy+80ms 的 `.cap` 从 visible/0.114 变为 hidden，录音中电平回调 0→10/78 次（30Hz），合成阶跃 10.1ms，draw 60.0fps（p95 16.8ms）；真实 VB-Cable 880Hz 音频 maxLevel/maxCur=1、结束后 233.4ms 回落。`cargo test --release` 48/48；四态/点击穿透 7/7/预览与无浮层/错误卡/生产单实例 7/7/托盘 1 live 均回归。生产 exe `aa4ef857…6bed`，UI 未改 `39c287a7…cf55`；证据 `docs/evidence/2026-11-23-bar-ux/`。
- **测试模式 ghost 托盘图标（BUG-067）**：测试模式（`--bar-test/--bar-flow-test/--bar-wav-test/--type-test/--overlay-test`）不再创建托盘、不装全局键盘钩子；需要真实热键的普通窗口测试用 `--no-tray` 只跳托盘。测试脚本只处理指定副本，不再误杀生产。Windows 通知区溢出的 37 个 MiniVoco ghost 已通过重启 Explorer 清理，清理前 1 个实际进程 / 37 个按钮，清理后 1 个进程 / 8–9 个按钮（仅 1 个 MiniVoco tray）；`cargo test` 47/47。证据 `docs/evidence/2026-11-23-tray-hygiene/`。
- **两个桌面浮层同时存在（BUG-066）**：不再让 StopRec 的 Bar busy 与 process_utterance 的 StreamStart 同时显示；`overlay_mode()` + `show_bar/show_preview_text/finish_preview` 统一门控，StartRec/StopRec/SaveConfig/Reset 主动隐藏被禁用侧。主窗“最近一次识别”卡不受影响。
- **语音条与文字预览动效卡顿（BUG-066）**：bar `fit()` 缓存 canvas 尺寸/DPR、draw 限 30fps、计时按秒、隐藏暂停、电平仅可见时推；主窗流式卡 filter 只保留在动画 token 上、缓存 spans、rAF 合并进度、去掉逐字 query/scroll。实测 bar canvas width 重设 470→0、draw 470→79；主窗 querySw 131→0、filterMax 50→10、filterEnd 50→0。
- **预览错误无桌面反馈（BUG-066）**：预览模式错误改用 Stream 红色错误卡（红边/红点/详细文案），5 秒隐藏；托盘状态下也可见；不再需要显示 Bar。

- **悬浮窗建窗抢焦点导致文字上错窗口（BUG-065）**：winit 创建语音条/流式窗时，即使 `with_active(false)` + `WS_EX_NOACTIVATE`，前台仍会在 0.34s/0.44s 被短暂抢走；真实 WAV 端到端测试里文字因此没进 Notepad。现在 `resumed` 建窗前记录前台，建完后若被自家窗口抢占：普通启动还原主窗，自启动/自检还原原前台；若前台已属于其他应用则不碰。实测 Alt 录音前后前台始终 Notepad，文字落在 Notepad。
- **语音条透明 gutter 抢点击 / 切透明样式导致 WebView2 空白（BUG-065）**：不再对宿主/子窗口切 `WS_EX_TRANSPARENT`（实测会让 WebView2 整页停止绘制），改用 `SetWindowRgn` 把非录音态窗口裁成中间 40×40；morph 200ms 后再裁。录音态用低级鼠标钩子识别胶囊点击并发送 StopRec。实测 gutter 20/20 点击穿透，录音中心点击停止，前台不变。
- **成功勾晚于实际文字投递（BUG-065）**：`Cmd::Bar ok` 从 StopRec worker 移到 `process_utterance` 中 `StreamEnd` 且 `deliver_text` 成功之后、保存历史之前；`Cmd::Bar` 去掉调用方 `hide_ms`，停留时间统一由 `hold_ms` 决定。真实 WAV 录屏 5.2s（8 字）仍转圈，5.3s（9 字）勾出现。
- **拼音模糊匹配升级为同音/近音/多音字（BUG-057）**：原先只做整词拼音完全相同的同音替换，且藏有 3 组全局硬编码。现在启用 `pinyin` heteronym、逐字比较多读音与声母/韵母近似/编辑距离 1，按词长限制总代价；删除硬编码，纠错只由用户热词决定。UI 改为“同音/近音、多音字自动纠正（仅汉字热词）”。新增 10 项拼音单测。
- **学习闭环候选提取修正（BUG-061）**：`diffCandidate` 原先只扩一个汉字，把“放时间→上班时间”截成“放时→上班时”。改为左侧取 1 个、右侧最多取 2 个相同汉字上下文；CDP 实测生成完整候选，采纳后重启仍生效。学习仍然只来自历史页手动修改，不做模型训练。
- **文字输出失败回退与句尾处理（BUG-058）**：`type_text_animated` 现在返回已输入字数，失败立即停止；`deliver_text` 在 fallback 时只粘贴未输入后缀，粘贴/Ctrl+V 失败不再吞；`Cmd::Output` 复用同一策略。关闭“句尾标点”只删末尾中英文标点，不再删全文；UI 标签同步。新增 6 项输出策略单测。
- **悬浮球默认关闭并持久化（BUG-059）**：Rust 默认 `orb=false`，UI 初始不勾选且按真实布尔值绑定；开启/关闭/右键隐藏都写配置。实测默认隐藏、开启后重启仍显示、关闭后重启仍隐藏。
- **关于页开机自启动（BUG-060）**：新增 `src/autostart.rs`（HKCU Run，reg.exe 隐藏调用）和关于页开关；`--autostart` 静默到托盘，第二 autostart 不抢焦点，普通二次启动激活主窗。注册表单测 + UI 集成测试通过。
- **残缺测试副本缺 WebView2Loader.dll 弹系统错误（BUG-056）**：正式 `app` 目录 DLL 完整，报错来自单实例排查时遗留的 `_tmp/min-test`、`min-test2` 副本（只有 exe）。GNU 工具链下 DLL 是静态导入，缺失会在 `main` 前弹 Windows 加载器错误。已删除全部残留副本；新增 `verify/app-integrity-check.ps1` 检查主程序/WebView2Loader/ui/runtime/config，`verify/single-instance-check.ps1` 启动副本前强制完整性门禁；README 明示只能启动 `app/minivoco.exe`，移动需复制整个 app 目录。证据 `docs/evidence/2026-11-23-app-integrity/`。
- **热词删除确认面板展开时移位（BUG-055）**：`.dpanel` 原是表格流内元素，0→62px 展开会改列宽，导致“操作”表头和删除键移动。改为绝对定位到删除键左侧的浮层（宽 65px、自带边框/阴影），`.delb` 固定宽度，不再参与表格布局；补 `aria-expanded/aria-controls`、同屏只开一行、确认/取消/超时同步状态。CDP 实测展开前后表头/单元格/按钮/表格宽度完全一致，320px 无横向溢出。证据 `docs/evidence/2026-11-23-delete-popover/`。
- **热词/候选重启丢失与配置保存加固（BUG-053）**：本次热词消失的直接原因是 00:44–00:56 测试时把生产 `config.json` 换成空模板；同时保存链路存在直接覆盖写、无备份、解析失败静默回默认、坏条目拖垮整份保存、失败无日志等问题。现在 `Config::save` 使用 tmp + fsync + `.bak` + rename 原子写；`load_with_report` 主配置损坏回退备份并补回；`Hotword/HistEntry/Candidate` 逐字段容错，`normalize` 丢弃空/坏条目并按 `{word,wrong}` 去重；`SaveConfig` 失败写日志并 toast、恢复旧内存配置；前端改成最小合法 payload + `cfgReady` 门闩。已从日志恢复 7 个唯一热词（错误写法映射无法恢复），证据 `docs/evidence/2026-11-23-config-singleton/`。
- **全局单实例（BUG-054）**：原互斥量按安装目录 root 命名，不同目录副本可并行；现改为会话级 `Local\MiniVoco-singleton`，第二次启动在创建窗口/WebView/钩子前发现实例，激活已有主窗（含托盘隐藏）后退出。已移除 `MINIVOCO_ALLOW_MULTI` 测试豁免：不同目录副本、带旧环境变量启动都会在创建窗口前退出，不再允许任何第二个 GUI。证据 `docs/evidence/2026-11-23-single-instance-verify/`（可复跑 `verify/single-instance-check.ps1`，7/7 PASS）。
- **模型下载“有速度但百分比不动”（BUG-052）**：后端原先只在整数百分比/文案变化时推进度，Qwen 1%≈8.8MB，前几十秒 `pct=0` 导致字节、速度、进度条全部冻结。现在 `pct` 为两位小数，有新增字节每 250ms 推送一次，换源立即推送；UI 增加 `<1%` 两位小数与 6 秒“等待数据…”提示。同时修复源不支持 Range 时删 `.part` 从头下（生产日志 24.2MB→1.4MB）、curl `--retry` 截断文件、无卡死超时等问题：33/36 保留断点跳过该源，同源有新增最多续传 64 次，无新增/28/40 秒无增长直接换源，错误态新增“从头下载”二次确认。夹具 `0.00→0.11%`、真实 Qwen `0.07→0.58%`、连续 6 次断连续传到完成、无 Range 保留 500KB、卡死 30 秒停止均实测；`cargo test --release` 17/17。证据 `docs/evidence/2026-11-23-download-fixed/`。
- **对抗测试第 1 轮 16 项 + 单实例（BUG-050）**：A-01 组合热键 `modifierOnly/modifier_only` 错位与 label `+ :`；A-02/C-01 热键录制器无 code/引导页不复位；A-04 2000 条热词 O(n²) 冻结；A-05 热力图 UTC 与本地日期错位；B-01 重名候选删除却提示成功；B-02 同 root 双开（改为 root 互斥量+激活首实例）；B-03 强杀后 curl 残留/无续传（Job Object + `--continue-at` + 日志）；C-02 日志弹窗焦点逃逸；C-03/C-04 深浅主题对比度；C-06 小命中区；C-07 模型下拉 Esc；C-08 导航键盘；C-09 320/420 窄窗裁切；C-10 长历史折叠。证据 `docs/evidence/2026-11-23-adversarial-fix/`。
- **球/悬浮胶囊触发状态机（BUG-049）**：热键同时被全局钩子和页面 keydown/keyup 触发、录音停止后识别期可再起一段导致旧结果覆盖新状态、胶囊停止按钮没有 IPC、球/胶囊延迟 Stop 会反向开始、纯左 Alt 被 Alt+Tab/菜单误触。现在热键只走全局钩子；新增 `rec_busy` 与启动拒绝；球点击携带 stop 意图、胶囊只发 StopRec；胶囊隐藏加独立定时器 + 显示代次；纯修饰键 220ms 内出现其它键 Cancel，快速 Alt+Tab 在 keyup Cancel。验证序列 `docs/evidence/2026-11-22-trigger-audit/`。
- **悬浮球方形红光（BUG-048）**：56px 球只留 8px 窗口余量，22px 红色 box-shadow 被 72×72 矩形 WebView 裁成方形光边；窗口也没有圆形区域。现在红色光晕改为窗口内圆形 radial-gradient（到边缘前衰减为 0），并 `CreateEllipticRgn + SetWindowRgn` 把整个悬浮球窗口裁成椭圆，显示/定位后重新套用；错误态红光 1.8 秒自动回 idle。GetWindowRgn 返回 COMPLEXREGION，box 0,0,71,71；证据 `docs/evidence/2026-11-22-orb-round/`。
- **模型下载链路闭环（BUG-046）**：此前「已下载」来自配置/默认值，模型文件不存在也会显示已下载；换模型目录不刷新；GNU tar 把 `F:\` 当远端主机导致真实下载 100% 后解压失败。现在前端状态以 `__realModel` 磁盘校验为准并即时重渲染，`mdir` 变更/浏览后重新 `getModel`，`config.downloaded` 由后端按磁盘纠正；解压改为 Rust `bzip2` + `tar` 原生完成，不再依赖 Git GNU tar / 7-Zip；下载前要求 `model.int8.onnx + tokens.txt`，原子锁防重复，失败回滚不假「已下载」；首启第 1 步接真实进度并在完成后解锁下一步。验证：夹具 UI 成功/失败/首启三条路径 + 真实公网 165,783,878 字节下载与识别；证据 `docs/evidence/2026-11-22-download-chain/`。
- **空闲时屏幕中部露出白色语音胶囊（BUG-045）**：语音条隐藏时只移到 -10000 但仍是 `WS_VISIBLE`，被窗口枚举/外部移动后露出。改为 `SW_HIDE`，显示时先定位再 `SW_SHOWNOACTIVATE`；重启验证 `MiniVoco Status vis=False`，桌面不再有 0:00 胶囊。
- **使用热力图展开面板穿模（BUG-044）**：日期统计面板由 `position:absolute` 浮层改为文档流 `display:block`，展开后把搜索/历史列表下推，不再遮住 52×7 网格；`verify/build-app.js` 同步。
- **满窗后标题栏拖不动、窗口按钮无反馈（BUG-042）**：移除 `.titlebar` 的 `-webkit-app-region:drag`，统一走 JS 指针拖动；最大化时拖动先还原再移动；窗口按钮补 #e4e4e7 hover、#d4d4d8 active + scale、关闭键红底 hover、focus-visible 与 tooltip。真实鼠标拖动 `(400,200)→(574,287)`，最大化拖动还原到 1180×820 并移动；`verify/build-app.js` 同步。
- **WebView 主窗仍留 24px 透明缝、外阴影过浓（BUG-041）**：`body` 由 padding 24 改为 0，`.app` 由 `calc(100vh - 48px)` + radius 12 + box-shadow 改为 `100vh` + radius 0 + 无阴影；普通 1180×820 与最大化 2560×1440 均四边贴满，设置页数据/交互正常。证据 `docs/evidence/2026-11-22-webview-fullwindow/`。
- **最大化仍留 24px 透明缝、外阴影过浓（BUG-040）**：最大化时固定 `MARGIN=24` 让卡片四周透出桌面，看起来不是全屏；外阴影 10 层 0.01–0.10 偏黑。现在 `IsZoomed` 时 margin=0、圆角/描边/阴影全部归零，卡片铺满工作区；正常态阴影改为 8 层 0.004–0.025；多行框高度取消 240px 上限，随窗口伸展。新增四角像素回归断言，42/42 PASS。
- **文本变短后多行滚动不回弹，首行被卷出视野（BUG-039）**：多行框滚到末尾后替换成短文本，`scroll_y` 仍停在旧值，只保证光标行可见而没按内容高度收敛；单行横向同理。现在 `GetMetrics` 后先按内容宽/高 clamp 再调整光标可见性，新增三项滚动回归断言（42/42 PASS）。
- **输入后光标闪烁相位不重置（BUG-038）**：`reset_blink` 只置 `caret_on=true` 未重启 530ms 计时器，刚输入后光标可能立即被下一次 `WM_TIMER` 关掉，B2 首次截图出现「有字无光标」。现在输入/移动/鼠标定位/IME 组合/提交后都 `KillTimer + SetTimer` 重置相位；B2 最终 42 项断言与截图复测 PASS。
- **顶部系统标题栏长条反复出现（BUG-037）**：winit 每次 show/最小化/最大化都会重新套回 `WS_CAPTION`（winit 的顶层窗口样式总是带它），Windows 在切换瞬间重画一条 22px 非客户区标题栏并残留在窗口 DC 顶部。现在主窗/悬浮球/语音条统一安装 `WM_STYLECHANGING` 子类守卫（样式永不生效）、拦截 `WM_NCPAINT` 等 NC 绘制消息、关闭 DWM NC 渲染，并在首次 show 后做一帧 hide/show 清掉首帧；新增 `verify/frameless-guard-check.ps1` 回归脚本。
- 热键设为右 Alt 后完全不触发、关掉主窗无入口（BUG-020）。
- 设置里更换输入设备后仍用旧设备采集（BUG-009）。
- 静音录音仍送识别并输出「我/嗯」幻觉（BUG-010）。
- 语音条只存在于主窗内、桌面不可见（BUG-011）。
- 模型目录与「下载至」显示错误、mdir 为空时被刷成空白（BUG-012）。
- 模型下拉「快/准」评分丢失、三行不对齐、已下载行缺占位（BUG-025）。
- 热力图不铺满、卡中卡、展开面板字形异常（BUG-024）。
- 原型交互组件未实装：提示互相覆盖、删除无确认、数字跳变、暗色无令牌、点阵球缺失（BUG-026）。
- 组件实装过程中误删 `runtime` / `VN` 变量导致设备下拉空白（同会话内已修复）。
- 关于页「程序目录」永远显示"读取中…"：路径推送的键列表漏了 `root`，且 `refreshChips()` 仍在用空 `mdir` 覆盖该行；两处均已修（BUG-027）。
- 圆角外出现白色方块：窗口设了 transparent 但主 WebView 没设，WebView2 自身画了不透明白底铺满窗口（BUG-028）。
- 拖动标题栏卡死「未响应」：winit `drag_window()` 发 WM_NCLBUTTONDOWN 进入系统模态移动循环，占住消息泵、WebView2 收不到消息；改为 JS 指针跟踪 + 主线程 SetWindowPos 增量移动（BUG-029）。
- **UI 日志写放大**：`Cmd::Log` 每次页面日志都整写一遍 config.json（含 200 条历史日志），连续操作时磁盘写入量成倍放大；改为只追加日志文件，`logs` 仅在内存里滚动（BUG-030）。
- **运行状态内存改为真实总量**：原来只统计主进程（21MB），把占大头的 WebView2 子进程全漏了；改为 ToolHelp 遍历进程树，统计主进程 + 全部子孙进程的工作集合（实测 8 进程合计 ~495MB），每 2 秒刷新，点击可立即重测（BUG-031）。
- **桌面悬浮状态球（matrix-orb）**：独立置顶窗口 + WebView 渲染，56px 圆球 + 5×5 点阵；常驻桌面右下角、不进任务栏/Alt+Tab、不抢焦点；**左键开始/停止录音、右键原生菜单（打开主界面/录音/隐藏/退出）、可拖动**；录音时点阵按真实电平绽放，识别中/出错换色。设置页新增「悬浮状态球」开关（BUG-032）。
  - 实现踩坑：先用了 GDI 分层窗口（`WS_EX_LAYERED` + `UpdateLayeredWindow`），像素透明没问题，但实测窗口收不到任何 `WM_*` 鼠标消息（`WindowFromPoint` 命中正确、消息就是不进队列，独立线程 + 自带消息循环也无效），点击/拖拽全部失效。改用 WebView 后 pointer 事件可靠。
- **移除主窗内语音条与麦克风按钮**：避免与桌面浮层重复；`#tray` 整块删除。
- **彻底去掉系统标题栏与边框**：除了 `DWMWA_BORDER_COLOR=NONE` / `CORNER_PREFERENCE=DONOTROUND`，还剥离窗口样式位 `WS_CAPTION / WS_THICKFRAME / WS_SYSMENU / WS_MAXIMIZEBOX / WS_MINIMIZEBOX` 并触发 `SWP_FRAMECHANGED`。只调 DWM 属性不够——样式位还在时系统仍按"有边框窗口"处理，透明窗口上会补画标题栏残影（BUG-033）。
- **导航选中态加强**：底色加深 + 内高光 + 图标放大变主色 + 左侧 3px 主色条（高度 0→22px 弹入），悬停淡底、按压 0.985 缩放（BUG-034）。
- **悬浮球外的正方形白框（BUG-036）**：orb 以带框状态建窗/显示，DWM 在圆形球外合成 72×72 白底方框（录音时被红光染红），窗口还被标题栏最小宽度撑到 170×72；改为隐藏建窗 + 复用主窗的无框剥离 + 每次显示后重剥、强制 72×72 并回位；主窗在首次显示/托盘打开/最大化后也补剥一次。新增 `verify/orb-frame-check.ps1` 回归脚本。
- **启动界面全白（BUG-035）**：悬浮球建窗触发的 `Resized(72×72)` 被主窗处理器接走，把主 WebView 缩成球大小，页面只剩左上角一块。改为按 `WindowId` 路由窗口事件、主 WebView 显式铺满、最小化 0×0 护栏，并先隐藏建窗、剥完样式再首次显示，顺带消除透明边距上的系统标题栏残影；悬浮球右键隐藏时同步关闭设置页开关。
- 清理 7 处死代码（`push_paths`/`InjectReal`/`keep_alive`/`current_device_name`/`is_modifier_code`/`diff_candidate`/`send_unicode`）与 3 处未读字段，`cargo build` 从 13 条告警降到 0。

### Security

- 无。

## [0.1.0-dev] - 2026-11-21

### Added

- 真实后端：WASAPI 录音（CABLE Output）→ sherpa-onnx SenseVoice 识别 → 热词/拼音纠错 → SendInput 上屏 + 剪贴板回退。
- 全局自定义热键（默认右Alt，改键自动重注册）。
- 配置/热词/历史/候选/日志持久化到本机 config.json 与 data/。
- 独立应用界面（满窗四页：设置/历史/热词/关于），模板仅作视觉规范。
- 独立全窗首启配置向导（下载模型→录热键→选设备→试说），完成前不进主界面。
- 真实系统托盘（打开/录音/历史/退出）、真实内存/日志/设备枚举/文件夹选择。
- 识别历史统计、每日上屏热力图、学习候选闭环、热词导入导出。
- 无 GUI 自检：--selftest / --selftest-pipeline。

### Changed

- 界面从"设计稿套壳"重做为独立应用实现（ADR-003）。
- 首启从设置页内演示动画改为独立全窗真实流程（ADR-003）。

### Removed

- 原型验证页、稿样横幅/脚注、模拟示例数据（不再随软件交付）。

### Fixed

- 运行/识别弹命令行黑窗（release 子系统 + CREATE_NO_WINDOW）。
- 首启纯白整页崩溃（补回 S 声明）。
- 已配置仍闪首启（默认可见性修正）。
- 控件不互通（全控件接真实 IPC 落盘）。

### Security

- 音频/历史仅存本机 data/，不外传；密钥不进代码/文档/版本库。

# Voicelet 后续计划表（2026-12-31 用户拍板）

> 依据：2026-12-31 00:08 用户指示——**2027-01-01（明天）开始**处理依赖解耦分析出的 `src/main.rs` 入口热点；然后做两个功能（更新功能完善、扩展窗口/页面接口）；之后做大版本更新。
> 推进规则按 `操作规范.md` 的 S/G 阶段门：每个 S 交付可运行增量 + 自测结果 + 证据路径 + 会话报告，用户 G 审查通过后才进下一阶段。**参考工期只是估算，不作日期承诺。**
> 基线：本机 `0.2.3-beta.5` 加 2026-12-30 未发版本地修复（无录音落盘、SayAll 触发、顶栏胶囊）；`cargo test --release` 166 passed、G0 `RUN_ALL_PASS`。开工前把当前工作树锁成基线（是否先提交成 commit 由用户定）。

## 一、总览

| 阶段 | 暂定开始 | 参考工期 | 主题 | 交付物（过 G 才进下一步） | 状态 |
|---|---|---|---|---|---|
| S1 | 2026-12-31 提前开工 | 2–3 天 | 依赖解耦：拆 `src/main.rs` | main.rs 只余组装/入口；App 级黑盒表征测试；依赖复扫无环、无越层 | ✅ 已过 G1（2026-12-31 用户确认） |
| S2 | S1 过 G 后 | 3–4 天 | 更新功能完善 | 手动/自动检查、更新说明、跳过版本、manifest 校验、应用内下载/交给安装器、安装器安全升级 | 🟡 调研 + UI/后端 Demo 已出（2026-12-31），S2 其余待做 |
| S3 | S2 过 G 后 | 3–5 天（含接口契约 G） | 扩展窗口/页面接口 | 接口契约（先审）、扩展管理/宿主、API 桥、示例扩展与文档 | ⬜ 待开始 |
| S4 | S3 过 G 后 | 2–3 天 | 大版本发布收尾 | 版本号拍板、CI 绿、全量回归/录屏验收、6 件资产与发布 | ⬜ 待开始 |

## 二、S1 依赖解耦（2026-12-31 提前开工，🟡 已交付待 G1）

**目标**：把 `src/main.rs` 从约 7,366 行、fan-out 25 的入口热点，拆成组装入口 + 小模块，**行为不变**；底层 `asr/audio/textnorm/...` 不动。

- **S1.1 补 App 级黑盒表征测试**：事件循环、命令分发、托盘、主窗；至少覆盖启动、热键/SayAll 起停、命令往返、退出。现有 166 个测试为底线。
- **S1.2 按解耦方案卡分步搬模块**：`hotkey.rs` → `recording.rs` → `app_preview.rs` → `app_window.rs` → `app_commands.rs`；每步只移动现有代码、不改行为，`main.rs` 最后只留模块声明、App 组装和事件循环入口。
- **S1.3 每步验证**：`cargo fmt --check`、`cargo test --release`、`cargo clippy --all-targets -- -D warnings`、G0 `verify/run-all.ps1`（含 no-audio-disk）；全部通过再做下一步；完成后重扫模块依赖。
- **验收**：循环依赖 0、向上越层 0；`main.rs` 行数与 fan-out 明显下降；既有功能行为不变；用户 G1 通过。
- **主要风险**：7k 行入口牵动热键、预览、投递，拆坏不易察觉。应对：先测后拆、一步一测、每步可回退；拆前保留当前 exe 备份。
- **参考文件**：[依赖分析卡](../../_tmp/dependency-decoupling/dep-analysis-card.md)、[解耦方案卡](../../_tmp/dependency-decoupling/decoupling-plan-card.md)。
- **执行结果（2026-12-31）**：拆分完成（commit `7a57644` → `6bb1159`）：新增 `hotkey.rs` / `recording.rs` / `app_preview.rs` / `app_window.rs` / `app_commands.rs` / `cli_selftest.rs`，`Shared`/`App` 结构体迁入 `app_commands.rs`；`cargo test --release` 166 → **182 passed**、clippy 0、G0 `RUN_ALL_PASS`；依赖复扫 32 模块、循环 0、越层 0；`main.rs` 非测试非空行 7177 → **1067**、fan_out 25 → **18**。证据：`docs/evidence/2026-12-31-s1-decoupling/操作记录.md`（本地留档，G0/测试/扫描 json 同目录）。真实操作录屏已补做通过（2026-12-31，隔离副本 `_tmp/verify-stage`，主窗应用级录制 + 语音预览上屏多窗口全屏录制，147 字上屏成功，录屏本身无问题；证据 `docs/evidence/录屏实测/2026-12-31-s1-refactor-verify/操作记录.md`），待用户 G1 复核签字；`app/voicelet.exe` 未重新构建部署、版本未升。

## 三、S2 更新功能完善

**目标**：应用内能发现新版本、看更新说明、校验并下载/交给安装器；安装器能安全覆盖升级。

> **S2 第 1 步调研（2026-12-31 完成，不改代码）**：报告 [`docs/research/2026-12-31-s2-update-features-research.md`](../research/2026-12-31-s2-update-features-research.md)（本地留档，`docs/research/` 不入 Git）。覆盖 Chrome/Firefox/VS Code/Electron/Squirrel/Velopack/Tauri updater/Sparkle/WinSparkle/electron-updater/MSIX/App Installer/MSI 实践，含清单字段、签名与校验、安装器安全升级、失败案例与 Voicelet 现状差距。推荐方向：保留 GitHub Release 静态 `manifest.json` 为唯一源并升级到签名清单（Ed25519 + 大小 + SHA256），应用内只做检查/展示/下载/校验/交给安装器，安装器负责检测运行中、备份、替换、写 `install.json`、失败回滚；便携版 v1 不做运行中自覆盖。
>
> **S2 第 2 步 Demo（2026-12-31）**：UI + 后端已落代码并在隔离副本实测：关于页自动检查开关/手动检查、新版本提示卡片（版本/说明/立即更新/稍后提醒/跳过此版本）、应用内下载进度/取消/重试、大小+SHA-256 校验、校验后「立即安装」启动安装程序（不再跳仓库页）。`cargo test --release` 185 passed、clippy 0、G0 RUN_ALL_PASS。证据 `docs/evidence/2026-12-31-s2-update-demo/`（本地留档，截图 + 操作记录）。**未做**：清单 Ed25519 签名校验、安装器安全升级（运行中检测/备份/回滚/写真实 install.json）、便携版更新、录屏验收与 G2。

- **S2.1 检查与提示**：
  - 关于页加“手动检查更新”按钮；自动检查开关（默认开、每天最多一次；首启引导期间不弹；关掉后只保留手动检查）。
  - 显示当前版本与更新通道；发现新版本显示版本号和更新说明（release notes）；支持“稍后提醒”“跳过此版本”。
  - 手动检查失败给明确提示；更新检查仍是 Voicelet 唯一的出站请求，隐私说明同步更新。
- **S2.2 清单校验与下载**：
  - 读取并校验 Release 的 `manifest.json`：版本、通道、资产 URL、大小、SHA256、release notes、最低 WebView2；最低 WebView2 不满足时明确阻止并说明。
  - 应用内下载更新包到数据根（进度、取消、重试）；下载完校验文件大小 + SHA256；不匹配拒绝安装。
  - 校验通过后**交给安装器**（下载新包/启动安装器），不自行替换正在运行的 `voicelet.exe`。
- **S2.3 安装器安全升级**：
  - 安装前检测正在运行的 Voicelet（同一用户/其他用户/安装版/便携版），提示关闭或等待；
  - 升级前备份旧程序/配置，升级失败或中途失败可回滚；保留用户数据与模型；
  - 修正 `install.json`：`channel` 不再硬编码 `stable`，`payload_sha256` 写入真实校验值；
  - 在线安装器读取同一份 `manifest.json`；联网安装与下载复用同一套校验。
- **验收**：用手动/自动检查分别发现测试新版本；跳过版本/稍后提醒生效；下载进度/取消/重试可用；SHA256 错误被拒；从当前版升级到测试新版成功（安装版与便携版）；运行中升级被拦；失败能回滚恢复旧版；`install.json` 字段正确；录屏实测 + G2 通过。
- **设计依据**：[`docs/architecture/voicelet-shipping/installer-deferred-design.md`](../architecture/voicelet-shipping/installer-deferred-design.md)（更新方向）；实现细节在 S2 开工方案里先定后做。

## 四、S3 扩展窗口/页面接口

- **S3.1 接口契约（先过 G 再写实现）**：
  - 扩展如何安装/发现/启用：目录、manifest、权限声明、与词库/DLC 仓库的关系；
  - 扩展窗口/页面的形态：独立扩展窗口还是主窗页面，宿主与入口；
  - 开放给扩展的 JS API 白名单与权限边界：不得读写用户录音、不得越权访问用户数据、网络权限是否允许及如何声明；
  - 启停/更新/卸载、崩溃隔离、与主程序状态（热键、识别、词库等）的接口。
  - 产出接口契约文档与一个示例扩展范围，用户 G 审通过后再实现。
- **S3.2 实现**：扩展注册与开关、窗口/页面宿主（Rare UI 有对应组件的直接用原组件源码）、API 桥接、示例扩展与扩展开发说明。
- **验收**：安装并启用一个示例扩展，能打开其窗口/页面并调用约定 API；禁用/卸载后无残留、不影响主程序；扩展异常不拖垮主程序；权限边界按契约执行；录屏实测 + G3 通过。
- **主要风险**：接口范围未定就开工容易返工。应对：S3.1 先出契约和最小 Demo，G 通过再实现。

## 五、S4 大版本发布收尾

- **版本号由用户拍板**（例如 0.3.0 或 1.0；不擅自定）；同步 Cargo、关于页、README、CHANGELOG、release notes、版本一致性检查。
- **发布前硬门**：
  - 修掉 CI 现有干净克隆缺 `app/packs` 导致 Test 失败的问题，保证 CI 绿；
  - 全量 G0、GUI 回归、真实操作录屏验收；把 20+ 条 FIXED 但待人工/录屏复验的条目逐项过一遍；
  - BUG-110、BUG-079 的放行或修复决定；
  - 代码签名方案拍板（当前无签名，Windows 会提示未知发布者；不做签名就接受并写进发布说明）；
  - 按 `docs/release/release-process.md` 更新大版本规则后打包 6 件资产，核对 SHA256/manifest，发布 GitHub Release（正式版或预发布按拍板）。
- **验收**：6 件资产齐全且 digest 一致；安装/升级路径实测；主流程录屏验收；无未决 Blocker/Critical；用户签字。
- **参考工期**：2–3 天，不含签名证书办理等外部等待。

## 六、挂账（不占本轮主线）

- **BUG-079**（缺 WebView2 预检，等社区反馈/干净 VM 复测）继续挂账；
- **BUG-110**（GPU 离线 Qwen 偶发短/空；CPU 复核试验无效已回退）保持 CONFIRMED；大版本前需要决定“做 GPU 引擎专项”还是“写明已知问题放行”；
- **20 条 FIXED 待人工/录屏复验项**：S4 前统一过一遍，未过的按项目规则只能标注待验证，不当作已验收。

## 七、执行约定

- S1 已于 2026-12-31 提前开工并交付（待 G1 审查）；每个 S 结束先交报告与证据，经用户 G 审查通过再进下一个 S。
- 每步保留现有门禁：`cargo fmt --check`、`cargo test --release`、`cargo clippy --all-targets -- -D warnings`、`verify/run-all.ps1`（含 `no-audio-disk`）、真实操作录屏。
- 工作树目前含 2026-12-30 的未提交修复（无录音落盘、SayAll 触发、顶栏胶囊），作为 S1 基线；是否先提交成 commit 由用户拍板。
- 计划有变更随时改回本文件和 `项目跟踪.md`。

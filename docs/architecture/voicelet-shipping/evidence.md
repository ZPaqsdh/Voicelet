# Voicelet 发布结构 · 证据索引

> 采集日期：2026-11-26 ｜ 仓库：`F:\MiniVoco` ｜ 版本：`0.2.0` ｜ 采集方式：只读代码/目录/构建产物；未改生产配置、未启动生产实例。
>
> 2026-11-27 补记：项目已迁至 `D:\AAA\APP\Voicelet`。本文件保留 2026-11-26 采集快照，`F:\MiniVoco` 为当时路径。
>
> 2026-11-27 补记：许可证已定 **Apache-2.0**，`LICENSE` 已落；公开 GitHub 仓库已定。本文件保留 2026-11-26 采集快照，旧“UNLICENSED / 待拍板”字样以现行 `README.md` 与 `项目跟踪.md` 为准。

## 1. 证据等级

| 等级 | 含义 | 本文件用法 |
|---|---|---|
| 高 | 代码、配置、目录实测、构建产物直接证明 | 当前态节点 |
| 中 | 多份间接信号一致，但没有单一直接来源 | 结构性推断 |
| 低 | 按命名/惯例推断 | 需后续验证 |
| 目标 | 尚未实施的设计建议 | 图中虚线/琥珀标签，不作为现状 |

## 2. 当前态证据

### 2.1 交付物与体积

| 项 | 实测 | 来源 |
|---|---:|---|
| `app/voicelet.exe` | 8,487,936 B（8.1MB） | `ls -lh app/voicelet.exe` |
| `app/runtime/` | 24MB | `du -sh app/runtime` |
| `runtime/onnxruntime.dll` | 17,799,168 B | `Get-ChildItem app/runtime` |
| `runtime/sherpa-onnx-offline.exe` | 2,868,224 B | 同上 |
| `runtime/sherpa-onnx-c-api.dll` | 4,193,280 B | 同上 |
| `app/ui/` | 164KB | `du -sh app/ui` |
| `app/WebView2Loader.dll` | 160,880 B | `ls -lh app` |
| 程序载荷合计 | **约 32.4MB**（exe+runtime+ui+loader） | 上述四项相加 |
| `models/` 总占用 | 1.7GB | `du -sh models` |
| SenseVoice 安装后 | 233MB | `du -sh models/sherpa-onnx-sense-voice-...` |
| Qwen3-ASR-0.6B 安装后 | 954MB | `du -sh models/sherpa-onnx-qwen3-asr-...` |
| 流式预览模型安装后 | 475MB | `du -sh models/sherpa-onnx-streaming-zipformer-...` |
| FireRedASR2-CTC | 未安装（仅 `.download-firered` 临时目录） | `ls models` |
| `app/backup/` | 96MB | `du -sh app/backup` |
| `app/voicelet.exe.WebView2/` | 31MB（旧 `minivoco.exe.WebView2` 57MB，合计 88MB） | `du -sh app/*.WebView2` |
| `app/data/` | 733KB | `du -sh app/data` |

结论：程序载荷约 32.4MB；模型 1.7GB 是内容，不是程序；`backup/`、WebView2 缓存、`data/` 不应进入发布包。

### 2.2 入口与根目录

| 事实 | 证据 |
|---|---|
| 包名 `voicelet`、版本 `0.2.0` | `Cargo.toml:1-5` |
| 主程序入口、单实例、托盘、热键 | `src/main.rs:2909` 起 `main()`；`:2601` `install_hotkey_hook`；`:3518` `build_tray` |
| 根目录判定：exe 同级有 `runtime/` 则用 exe 目录，否则回退 `F:\MiniVoco` | `src/main.rs:2910-2917`；`src/brand.rs:27` |
| 主窗读取 `ui/index.html` 并通过 WebView2 IPC | `src/main.rs:2006`；`:2019` `with_ipc_handler` |
| 预览窗读取 `ui/preview.html` | `src/stream.rs:50` |
| 语音条预创建 WebView2 预热 | `src/bar.rs:74` |

**发布风险（高）**：`FALLBACK_ROOT = F:\MiniVoco` 是研发机绝对路径，公开版必须移除；否则用户在缺少同级 `runtime/` 时会落到不存在目录。

### 2.3 运行时与识别

| 事实 | 证据 |
|---|---|
| 离线识别通过子进程 `runtime/sherpa-onnx-offline.exe` | `src/asr.rs:41-44`；`:118` `Command::new` |
| 子进程 `CREATE_NO_WINDOW`，带超时 | `src/asr.rs:118-153` |
| 流式预览通过 `runtime/sherpa-onnx-c-api.dll` 进程内加载 | `src/live_asr.rs:158-160` |
| 音频采集 `cpal`，设备枚举与重采样 | `src/audio.rs`；`src/asr.rs:297` `resample_to_16k` |
| 人声门禁 | `src/vad.rs:35` `analyze`；`:198` `filler_only` |
| 上屏：SendInput Unicode + 剪贴板回退 | `src/output.rs:154` `type_text_animated`；`:211` `deliver_text`；`:267` `paste_to_control` |
| 配置原子写 + `.bak` 回退 | `src/config.rs:332-354` |
| 模型目录：`mdir` 为空则 `<root>/models` | `src/config.rs:355-363` |
| 模型下载：`curl.exe` + `.part` + sha256 + tar.bz2 | `src/download.rs:36-90`；`:385` |
| 单实例：新+旧双互斥量，激活已有窗口 | `src/main.rs:2741-2819`；`src/brand.rs:17-18` |

### 2.4 数据与缓存现状

| 事实 | 证据 |
|---|---|
| `config.json`、`config.json.bak`、`config.json.tmp` 在根目录 | `src/config.rs:332-354`；`app/` 实测 |
| 历史导出到 `<root>/data/history.jsonl` | `src/main.rs:1448-1452` |
| 日志 `<root>/data/logs/voicelet.log` | `src/main.rs:3691`；`src/brand.rs:13` |
| 最近 WAV `<root>/data/last.wav` | `src/main.rs:3866-3867` |
| WebView2 缓存目录 `voicelet.exe.WebView2` 在 exe 同级 | `app/` 实测；代码未见显式 `with_data_directory` |
| `.gitignore` 已排除 `models/`、`data/`、`*.WebView2/`、`config.json`、`_tmp/`、`target/`、`reference/` | `.gitignore` 全文 |

**发布风险（高）**：只读安装目录下，`config.json` 和 WebView2 缓存会写失败。目标态必须把“程序根”和“数据根”拆开，并显式设置 WebView2 数据目录。

### 2.5 品牌与 UI

| 事实 | 证据 |
|---|---|
| `brand.rs` 统一品牌常量：标题、托盘、互斥量、自启动、日志名 | `src/brand.rs` |
| D2 气泡图标与多尺寸资产 | `assets/icon/`；`build.rs` 嵌入 `.rc` |
| UI 四页 + 首启 + 下载弹窗 | `app/ui/index.html` |
| 桌面预览卡 | `app/ui/preview.html` |
| 图标/文字对齐验证 | `verify/alignment-audit.js`、`verify/alignment-preview.js`；证据 `docs/evidence/2026-11-26-visual-alignment/` |
| 当前版本显示 v0.2.0 | `app/ui/index.html:768` |

### 2.6 构建与测试现状

| 事实 | 证据 |
|---|---|
| GNU 工具链 + `windres` 嵌入图标 | `build.rs`；历史构建记录 |
| 没有 `.github/`，没有 CI/release workflow | 仓库根实测 |
| 没有 `LICENSE` / `NOTICE` / `THIRD_PARTY_NOTICES` | 仓库根实测 |
| README 仍写 `UNLICENSED` | `README.md:139-141` |
| 没有安装器/打包脚本；`verify/build-prod.js` 是旧 UI 派生脚本 | `verify/build-prod.js` |
| 本地完整性检查存在 | `verify/app-integrity-check.ps1` |
| 最近单测 87/87 | 2026-11-26 会话记录；`docs/evidence/2026-11-26-visual-alignment/cargo-test.txt` |

## 3. 目标态（设计建议，不是现状）

| 节点 | 建议 | 依据/理由 |
|---|---|---|
| 公开仓库 | `src/ ui/ assets/ packaging/ tests/ docs/ .github/`；私有工作台不进公开库 | 开源复现与隐私边界 |
| UI 源 | `app/ui/index.html` → 目标 `ui/`；`app/` 只作 staging | 当前 UI 源与交付目录耦合 |
| 程序载荷 | `Voicelet.exe + WebView2Loader.dll + runtime/ + ui/` | 实测 32.4MB |
| 数据根 | 便携版 = 包目录；安装版 = 用户可选；WebView2 缓存入 `data/cache/webview2` | 只读目录/零 C 盘要求 |
| 模型 | 不进入主包；清单 + sha256 + 按需下载；可选离线包 | 1.7GB 实测 |
| 运行时 | 主进程 + WebView2 + 离线识别子进程 + 可选流式 DLL | 代码结构 |
| 发布 | tag → CI → build → smoke → sign → SHA256/SBOM → GitHub Release | 当前全缺 |
| 安装器 | P1，签名后再发；先 portable | 当前无安装器/无签名 |
| 许可证 | `MIT OR Apache-2.0` + `TRADEMARK.md`（建议） | Rust 生态惯例；需用户拍板 |
| 自动更新 | v1 不做；后续签名 manifest | 当前无更新器；离线/隐私优先 |

## 4. 未验证 / 未知

| 项 | 状态 | 说明 |
|---|---|---|
| 125%/150%/200% DPI 下的发布结构图 | 未测 | 结构图本身在 100% 下验证；产品 UI 的 DPI 另有验收项 |
| 真实用户机器无 F: 盘 | 未实测 | 由代码路径推断，属于高置信风险 |
| 代码签名证书 | 无 | 发布前需申请/购买 |
| 安装器行为 | 未实现 | 程序根/数据根分离尚未做 |
| FireRed 安装体积 | 未实测 | 当前未安装；README 标称约 740MB |
| WebView2 Evergreen 缺失场景 | 未实测 | 需安装器/启动提示补 Runtime |
| GitHub/gh-proxy 长期可用性 | 未评估 | 下载器已有三源回退，但外部依赖仍在 |
| 公开仓库许可证兼容性 | 未逐项核对 | sherpa-onnx/onnxruntime/WebView2Loader 需法律核对 |

## 5. 复跑命令

```powershell
# 体积
Get-ChildItem F:\MiniVoco\app\runtime | Select-Object Name,Length
du -sh F:\MiniVoco\app\runtime F:\MiniVoco\app\ui F:\MiniVoco\models

# 关键代码位置
rg -n "FALLBACK_ROOT|sherpa-onnx-offline|sherpa-onnx-c-api|with_data_directory|config.json" F:\MiniVoco\src

# 完整性（本地，不启动生产）
powershell -ExecutionPolicy Bypass -File F:\MiniVoco\verify\app-integrity-check.ps1
```

> 本文件只记录结构证据，不替代 `docs/evidence/` 下的运行截图与测试日志。

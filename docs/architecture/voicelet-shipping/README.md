# Voicelet 发布结构（目标态）

> 结论先行：**未来真正发出去的 Voicelet，不是现在这个 `D:\AAA\APP\Voicelet` 研发目录，而是四个边界清楚的部分：公开源码仓库 → 可复现构建/签名流水线 → 便携发布物 → 用户机器上的单进程桌面运行时。**
>
> 这份文档回答“发出去长什么样”，不是“现在有哪些文件”。图中**实线/绿色 = 当前已具备**，**虚线/琥珀 = 目标或待落地**，**红色 = 发布阻断**。所有结论都能在 `evidence.md` 找到代码或实测出处。
>
> **2026-11-27 状态：暂缓执行。** 按 [ADR-012](../../adr/ADR-012-dev-version-before-release-engineering.md) 先完成开发版收口与全功能测试；安装器/三产物/三根/CI/签名在 M11/M12 之后。延期输入见 [`installer-deferred-design.md`](installer-deferred-design.md)。

## 1. 推荐发布形态

**2026-12-07 更新：发布矩阵定为 3 个资产，用户先选安装版/便携版；安装版内再选在线或完整。** 这是目标态，实施按 [ADR-014](../../adr/ADR-014-workspace-split.md)/[ADR-015](../../adr/ADR-015-three-root-install-json.md) 与执行计划推进；M11/M12/Gate 4 前不公开 Release。便携版仍是当前 `app/` 的天然形态，安装版必须先完成三根分离。

| 发布物 | 何时 | 说明 |
|---|---|---|
| `Voicelet-<version>-win-x64-portable.zip` | v1 必发 | 程序载荷约 **32.4MB**（exe 8.1 + runtime 24 + ui 0.16 + loader 0.16），不含模型；解压即用 |
| `Voicelet-<version>-win-x64-setup-online.exe` | v1 必发 | 原生安装器 + 清单客户端；从 GitHub Release 拉应用主体并校验 SHA256；缺 WebView2 拉引导器 |
| `Voicelet-<version>-win-x64-setup-full.exe` | v1 必发 | 安装器 + 应用主体 + WebView2 独立安装包；**不带模型**；离线可装 |
| `Voicelet-<version>-models-sensevoice.zip` | 可选 | 离线模型包；SenseVoice 安装后实测 **233MB** |
| `SHA256SUMS.txt` / `*.sbom.json` / `THIRD_PARTY_NOTICES.txt` | 每次发布 | 校验、依赖清单、第三方许可证 |

模型不塞进主包：首次启动按需下载；没有网络的环境用离线模型包。这样主包小、模型可独立更新、开源仓库不被 1.7GB 二进制污染。

## 2. 四层边界

```text
公开源码仓库                构建/发布流水线                 用户拿到的发布物              用户机器上的运行时
voicelet/                   tag → CI → build → sign         portable zip / setup           Voicelet.exe
  src/ ui/ assets/            → stage → smoke → package       exe + runtime + ui             + WebView2
  tests/ docs/ packaging/     → SHA256 + SBOM + Release       models/ data/ (空)             + 离线识别子进程
```

### 2.1 公开源码仓库（目标）

只放“别人能复现构建”的东西：

```text
voicelet/
├─ src/                         # Rust 应用；现有模块保持，main.rs 可后续再拆
│  ├─ main.rs                   # 组合根：窗口/托盘/热键/命令
│  ├─ audio.rs  vad.rs          # 采集、重采样、人声门禁
│  ├─ asr.rs                    # 离线识别 CLI 适配
│  ├─ live_asr.rs               # 流式识别 DLL 适配（可选）
│  ├─ textnorm.rs  correct.rs   # 标点/数字/英文/热词/纠错
│  ├─ preview_diff.rs           # 预览与定稿差异
│  ├─ output.rs  caret.rs       # 上屏、光标定位
│  ├─ download.rs               # 模型下载/校验/解压
│  ├─ config.rs  autostart.rs   # 配置、自启动
│  ├─ bar.rs  stream.rs  orb.rs # 桌面浮层
│  └─ brand.rs
├─ ui/                          # ★ 唯一 UI 源：index.html、preview.html
├─ assets/icon/                 # 多尺寸图标与生成脚本
├─ packaging/                   # portable.ps1、installer.iss、models.manifest.json
├─ tests/                       # 单测 + 集成 + WAV fixtures + e2e 子集
├─ docs/                        # ADR、架构、隐私、用户指南
├─ .github/workflows/           # ci.yml、release.yml
├─ Cargo.toml  Cargo.lock  build.rs
├─ LICENSE  NOTICE  THIRD_PARTY_NOTICES.md  TRADEMARK.md
├─ README.md  CHANGELOG.md  CONTRIBUTING.md  SECURITY.md  PRIVACY.md
└─ .gitignore  .gitattributes
```

**不进公开仓库 / 不进发布包**：`models/`、`data/`、`app/backup/`、`app/*.WebView2/`、`reference/`、`prototype-html/`、`selftest-out/`、`_tmp/`、`BUG记录表.md`、`项目跟踪.md`、`操作规范.md`、`docs/evidence/`（除精选公开证据）。`src/ui/` 与 `src/bin/voicelet-native.rs` 是已终止的原生 UI 实验（ADR-005），目标是从发布构建中移出或放进 `experiments/`，不随主程序发布。

### 2.2 用户拿到的便携包（目标）

```text
Voicelet/
├─ Voicelet.exe                  # 8.1MB
├─ WebView2Loader.dll            # 0.16MB
├─ runtime/
│  ├─ onnxruntime.dll            # 17MB
│  ├─ onnxruntime_providers_shared.dll
│  ├─ sherpa-onnx-c-api.dll      # 4.0MB
│  └─ sherpa-onnx-offline.exe    # 2.8MB
├─ ui/
│  ├─ index.html
│  └─ preview.html
├─ models/                       # 首次启动后出现；模型按需下载
├─ data/                         # 首次启动后出现；用户数据与缓存
│  ├─ config.json
│  ├─ history.jsonl
│  ├─ logs/voicelet.log
│  ├─ last.wav
│  └─ cache/webview2/
├─ THIRD_PARTY_NOTICES.txt
└─ README.txt
```

**便携版默认零 C 盘**：程序、模型、配置、历史、日志、WebView2 缓存都落在包目录内。这里的“零 C 盘”指 Voicelet 自己的程序数据与模型；WebView2 Runtime 是系统组件，安装在系统盘不由本程序控制。安装版才把“程序目录”和“数据根”拆开；当前代码还没有拆，属于发布前改造项。

### 2.3 安装版（P1，待签名）

```text
<install-root>/                  # 只读程序目录
  Voicelet.exe
  runtime/  ui/
<data-root>/                     # 用户可选（默认待拍板）
  data/  models/
```

没有安装版时，`Program Files` 只读会让 WebView2 缓存和 `config.json` 写失败；所以安装版必须先完成“程序根 / 数据根 / 模型根”三根分离，并显式设置 WebView2 数据目录。这一条不做，安装器不能发。

## 3. 运行时长什么样

**一句话：一个 GUI 主进程 + 一组 WebView2 渲染进程 + 一个按需启动的离线识别子进程 + 一个可选的进程内流式识别 DLL。**

- `Voicelet.exe`：winit 事件循环、单实例互斥量、托盘、全局键盘钩子、主窗/语音条/预览/悬浮球四个 WebView2 表面、音频采集、状态机、命令总线、下载器、输出注入。
- `msedgewebview2.exe`：系统 WebView2 运行时子进程；只加载本地 HTML，不加载远程页面。主窗、语音条、预览、球共用 WebView2 运行时。
- `sherpa-onnx-offline.exe`：松键后的**定稿识别**子进程，`CREATE_NO_WINDOW`，30 秒超时；通过 WAV 文件和 stdout JSON 交互，隔离 ABI 与崩溃。
- `sherpa-onnx-c-api.dll`：仅在开启流式预览时加载到主进程，跑专用中英流式模型；不参与最终上屏。
- 外部只连模型下载源（GitHub release / gh-proxy.com / ghproxy.net）；识别、历史、音频都不出本机。

一次说话的主链路：

```text
热键按下 → cpal 采集 → VAD 人声门禁 → 16k 重采样 → 松键写 WAV
        → sherpa-onnx-offline.exe → JSON
        → 自动标点/数字/英文 → 热词/模糊纠错
        → SendInput Unicode 直输（失败回退剪贴板粘贴）
```

流式预览是旁路：音频 tap → 进程内 `sherpa-onnx-c-api.dll` → partial → 预览卡 → 定稿后走剪贴板原子粘贴；不伪造逐字输入。

## 4. 构建与发布流水线（目标）

```text
git tag v<version>
  → CI（windows-latest）
      fmt / clippy / cargo test
      cargo build --release（GNU 工具链 + windres 图标资源）
      stage dist/Voicelet/（exe + loader + runtime + ui；不带 data/models）
      smoke：--selftest / --selftest-pipeline（有模型缓存时）
      Authenticode 签名
      SHA256SUMS + SBOM + THIRD_PARTY_NOTICES
  → 打包 portable zip
  → GitHub Release（draft → 人工检查 → publish）
```

现状是**手工构建 + 手工拷贝**：`verify/app-integrity-check.ps1` 能做交付目录完整性检查，但没有 CI、没有签名、没有发布脚本。发布前必须补齐 `packaging/` 和 `.github/workflows/`。

## 5. 发布前阻断项

| 阻断项 | 现状 | 为什么阻断 |
|---|---|---|
| 许可证 | 已定 **Apache-2.0**，`LICENSE`/`Cargo.toml`/README 已落 | 代码许可已解决；第三方声明与模型许可仍需补齐 |
| 硬编码回退根 | 已移除（T42）；原为 `brand.rs` 的 `FALLBACK_ROOT = F:\MiniVoco` | 用户机器没有 F: 时，缺 `runtime/` 的启动路径曾落到不存在目录；现已改为明确报错 |
| 数据根/缓存 | 配置在 exe 根，WebView2 缓存默认在 `voicelet.exe.WebView2` | 只读安装目录会写失败；模型/配置/缓存边界不清 |
| 发布工程 | 无 CI、无签名、无 portable/installer 脚本、无 SBOM | 无法复现、无法校验、SmartScreen 会拦 |
| 仓库卫生 | `models/` 1.7GB、`app/backup/` 96MB、WebView2 缓存合计 88MB、私有记录都在工作区 | 不能把研发工作台原样推到公开仓库 |
| 第三方合规 | 无 `THIRD_PARTY_NOTICES`；sherpa-onnx/onnxruntime/WebView2Loader 需逐项核对 | 再分发二进制必须有许可证与来源说明 |
| 公开文档 | 无安装/隐私/安全/贡献指南；README 写“不接受外部 PR” | 与“面向世面开源”冲突，需要明确社区策略 |
| 实机验收 | 真实语音上屏、托盘退出、任务栏图标、125/150/200% DPI 尚未全部签字 | 静态全绿不等于可发布 |

## 6. 发布决策与现状

1. **发布形态**：v1 只发 portable，还是 portable + 安装器？当前按“联网安装器 / 完整安装包 / 完整解压包”三产物设计，待定稿。
2. **代码许可证**：**已拍板 Apache-2.0**（2026-11-27）。`LICENSE` 已落；品牌名/图标另用 `TRADEMARK.md` 管；第三方声明与模型许可仍需补齐。
3. **公开范围**：**公开 GitHub 仓库已拍板**；具体公开 `src/ ui/ assets/ packaging/ docs/` 哪些、私有保留 `BUG记录表/项目跟踪/操作规范/evidence/verify` 哪些仍待定。建议 `verify` 精选成 `tests/e2e` 公开可复跑子集。

## 7. 这份结构与“现在”的关系

- **没有移动任何文件，没有改代码**。当前 `app/ui/index.html` 仍是唯一 UI 源，`app/voicelet.exe` 仍是当前交付物。
- 图中目标态是“发出去应该长这样”，不是“已经完成”。尤其是 `ui/` 迁移、三根分离、CI/签名/安装器，都还没做。
- 结构图的交互版：`voicelet-structure.html`；证据索引：`evidence.md`；截图与验证记录：`docs/evidence/2026-11-26-shipping-structure/`。

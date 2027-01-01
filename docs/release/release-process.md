# Voicelet 发布规范与模板（GitHub Release）

> 以后每次往仓库发版都照这份执行；Release notes 文案模板见 [`packaging/release-notes-template.md`](../../packaging/release-notes-template.md)。只记规则，进度看 `项目跟踪.md`。

## 1. 固定口径

| 项 | 固定规则 | 例子 |
|---|---|---|
| 基础版本 | `X.Y.Z`，只由产品负责人决定是否进；只进贝塔号时**不动** | `0.2.2` |
| 预发布标签 | `v<基础版本>-beta.<N>`，轻量 tag，打在 release 提交上 | `v0.2.2-beta.4` |
| Release 标题 | `Voicelet <基础版本> beta <N>`（不带 v，空格，不用连字符） | `Voicelet 0.2.2 beta 4` |
| Release 状态 | beta 一律 pre-release；不保留 draft；不发 stable（等 Gate 4/签名/干净 VM） | `prerelease=true` |
| 资产文件名 | 包名用**基础版本**；只有 tag/URL 带 beta 后缀 | `Voicelet-0.2.2-win-x64-portable.zip` |
| 发布出口 | 只有一个：本地 `packaging/build.ps1` + `verify-release.ps1` + `gh release create`；CI 只验证不发布 | 见 §3 |
| Notes 模板 | 固定 `packaging/release-notes-template.md` → 填成 `packaging/release-notes.md` | 见模板 |
| 版本引用同步 | `Cargo.toml`（根/workspace）、`assets/icon/voicelet.rc`、`app/ui/index.html` 关于页只在改基础版本时改；每次发版同步 `README.md` 徽章/当前版本、`docs/README.txt`、`packaging/release-notes.md`、`CHANGELOG.md`、`项目跟踪.md` | `verify/version-consistency.ps1` |

**只进贝塔号**：基础版本保持 `0.2.2` 不动，只把 beta 序号 +1（`beta.3 → beta.4`），不改成 `0.2.3-beta.1`。

## 2. 固定 6 件资产

发布时**逐件列出**，不用 `dist/*` 通配：

| 资产 | 来源 |
|---|---|
| `Voicelet-<基础版本>-win-x64-setup-online.exe` | `dist/`（`packaging/build.ps1` 生成） |
| `Voicelet-<基础版本>-win-x64-setup-full.exe` | `dist/` |
| `Voicelet-<基础版本>-win-x64-portable.zip` | `dist/` |
| `SHA256SUMS.txt` | `dist/` |
| `manifest.json` | `dist/`（URL 指向本 tag） |
| `THIRD_PARTY_NOTICES.txt` | 仓库根 |

不上传：`manifest.local.json`、`dist/stage/`、模型、任何日志/截图/测试产物。

## 3. 发布步骤

1. **定稿文档**：按模板写 `packaging/release-notes.md`；更新 `README.md` 徽章与当前版本、`docs/README.txt` 标题与说明、`CHANGELOG.md` 新版本段、`项目跟踪.md` 页首版本；若改基础版本，再改 `Cargo.toml` / `assets/icon/voicelet.rc` / `app/ui/index.html`。
2. **G0 验证**（必须 `RUN_ALL_PASS`）：
   ```powershell
   powershell -ExecutionPolicy Bypass -File verify\run-all.ps1
   ```
3. **本地构建**（不写 `SkipAppBuild`，确保 exe 内嵌新 tag；干净 clone 先 `git submodule update --init --recursive` 并跑 `packaging\fetch-runtime.ps1`，本地已有 `app/runtime` 可跳过）：
   ```powershell
   powershell -ExecutionPolicy Bypass -File packaging\build.ps1 -Repo ZPaqsdh/Voicelet -Tag v<基础版本>-beta.<N> -Channel beta
   ```
   期望输出 `dist/` 里 3 个包 + `SHA256SUMS.txt` + `manifest.json`（`manifest.local.json` 和 `stage/` 留着，不上传）。
4. **本地校验**：
   ```powershell
   powershell -ExecutionPolicy Bypass -File packaging\verify-release.ps1
   ```
   期望 `VERIFY_RELEASE_OK version=<完整发布版本，如 0.2.3-beta.7> assets=2`（便携 payload + 应用内更新用完整安装器；`manifest.json.version` 写完整版本，三件包文件名仍按基础版本）；再确认便携 zip 内 `Voicelet.exe` 内嵌目标 tag、UI 含本版标记、`README.txt` 标题为 `beta <N>`。
5. **提交源码与文档**：提交信息 `release: <基础版本>-beta.<N> — <摘要>`；推送 `main`；创建并推送 tag：
   ```bash
   git push origin HEAD:main
   git tag v<基础版本>-beta.<N>
   git push origin v<基础版本>-beta.<N>
   ```
   CI 的 `release.yml` 会跑测试/打包/校验并上传 artifact，**不会**创建 Release 或 draft。
6. **发布 GitHub Release（唯一发布动作）**：
   ```bash
   gh release create v<基础版本>-beta.<N> \
     dist/Voicelet-<基础版本>-win-x64-setup-online.exe \
     dist/Voicelet-<基础版本>-win-x64-setup-full.exe \
     dist/Voicelet-<基础版本>-win-x64-portable.zip \
     dist/SHA256SUMS.txt dist/manifest.json THIRD_PARTY_NOTICES.txt \
     --title "Voicelet <基础版本> beta <N>" \
     --notes-file packaging/release-notes.md \
     --prerelease --verify-tag
   ```
7. **远端核实**：
   - `gh release view <tag> --json tagName,isDraft,isPrerelease,url,assets`：`isDraft=false`、`isPrerelease=true`、assets 恰好 6 件；
   - `gh api "repos/ZPaqsdh/Voicelet/releases?per_page=100"`：**0 个 draft**，每个 tag 恰好 1 个已发布 Release；
   - 下载 `SHA256SUMS.txt`、`manifest.json` 与本地 `cmp` 逐字节一致；tag 指向的 SHA = release 提交。
8. **本地生产更新**：备份旧 exe 到 `app/backup/voicelet-before-beta<N>-<日期>.exe`；按 PID 停旧进程（不要按名称强杀）；把 `target/release/voicelet.exe` 复制到 `app/voicelet.exe`；重启并看日志（`[single] pid=`、`[preload]`、`[sayall]`、预览就绪）。
9. **发布记录**：写 `docs/evidence/<日期>-release-v<基础版本>-beta.<N>/summary.txt`（固定字段：发布、Release URL、源码 SHA、版本、内容、构建/校验、资产 6 件大小+SHA256、核实、本地 PID/备份、未纳入说明）；在 `docs/evidence/README.md` 加一行；更新 `项目跟踪.md` 发布条目；提交 `docs(release): record <基础版本>-beta.<N> publication` 并推送；清理 `_tmp` 临时文件。

## 4. 红线

- 不双轨：CI 不再自动建 Release/draft，禁止用 `dist/*` 上传；不得出现同 tag 的第二个 Release。
- 已发布的 tag / 资产不改不重传；有问题就发下一个 beta 号。
- 发版前必须过 `run-all.ps1` 与 `verify-release.ps1`；验证失败不发。
- Notes 只写用户能感知的话，严格按模板章节；内部任务号/长篇技术细节放 `CHANGELOG.md`。
- Release 资产固定 6 件；模型、测试证据、日志、备份不进 Release、不进 Git。
- beta 只发 pre-release；stable 必须等 Gate 4 人工签字、真实签名、干净 VM 验收。

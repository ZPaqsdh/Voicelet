# 发布打包

## 发布规范（GitHub Release）

**每次发版固定看两处**：流程与红线见 [`docs/release/release-process.md`](../docs/release/release-process.md)，Release notes 文案模板见 [`packaging/release-notes-template.md`](release-notes-template.md)。

- 标题固定 `Voicelet <基础版本> beta <N>`；tag 固定 `v<基础版本>-beta.<N>`；只进贝塔号时不改基础版本。
- 资产固定 6 件且逐件列出：3 个包 + `SHA256SUMS.txt` + `manifest.json` + `THIRD_PARTY_NOTICES.txt`；不要用 `dist/*` 通配，不传 `manifest.local.json`、`dist/stage`。
- 唯一发布出口：本地 `build.ps1` → `verify-release.ps1` → `gh release create ... --prerelease --verify-tag`；CI 只做测试/构建/校验/artifact，不建 Release 或 draft。

## 从源码构建

主仓库只放源码，运行时二进制不在 Git 里；词库从 `packs` 子模块读取。干净 clone 后先执行：

```powershell
git submodule update --init --recursive
powershell -ExecutionPolicy Bypass -File packaging\fetch-runtime.ps1
```

`fetch-runtime.ps1` 会下载固定版本的 portable zip（校验 SHA256），把 `runtime/`、`WebView2Loader.dll` 放进 `app/`，并把 `packs/builtin/*.vpack` 同步到 `app/packs/`。本地已有 `app/runtime` 时会直接跳过。

## 本地 dry-run

```powershell
powershell -ExecutionPolicy Bypass -File packaging\build.ps1
powershell -ExecutionPolicy Bypass -File packaging\verify-release.ps1
```

`build.ps1` 生成 `dist/`：

- `Voicelet-<v>-win-x64-setup-online.exe`：小安装器，内置卸载器；读 manifest 下载便携 zip 作为 payload。
- `Voicelet-<v>-win-x64-setup-full.exe`：单文件 SFX；尾部 `VLSETUP1` trailer + payload/WebView2 bundle，运行时自解压。
- `Voicelet-<v>-win-x64-portable.zip`：单 exe + runtime/ui/loader，不含 models/data。
- `manifest.json` / `manifest.local.json` / `SHA256SUMS.txt`。`manifest.json` 的 `version` 写完整发布版本（如 `0.2.3-beta.8`，应用内更新检查用它比较新旧），两项资产为 `kind:"payload"`（便携 ZIP，给在线安装器）和 `kind:"update"`（完整安装器，给应用内更新下载后启动，资产文件名按基础版本 `0.2.3`）；`release_notes` 取 `release-notes.md`「这次改了什么」小节要点，供应用内更新卡片显示。

安装器静默开关（给包管理器用）：`Voicelet-<v>-win-x64-setup-full.exe --install-silent [--path=<目录>] [--data=<目录>] [--no-desktop] [--no-startmenu]`；不传 `--path` 时默认装到 `%LOCALAPPDATA%\Programs\Voicelet`，不传 `--data` 时数据放 `%LOCALAPPDATA%\Voicelet`。`uninstall.exe --silent` 静默卸载并保留用户数据；安装时写入注册表 `QuietUninstallString`。

完整包需要 WebView2 离线安装器：

```powershell
powershell -ExecutionPolicy Bypass -File packaging\fetch-webview2.ps1
```

产物在 `dist/`，已被 `.gitignore` 忽略；WebView2 大件在 `packaging/vendor/`，同样不入库。

## 签名（P8）

```powershell
powershell -ExecutionPolicy Bypass -File packaging\sign.ps1 -PfxBase64 <base64> -Password <pwd> -Targets "target\release\voicelet.exe","target\release\voicelet-uninstall.exe"
powershell -ExecutionPolicy Bypass -File packaging\sign.ps1 -PfxBase64 <base64> -Password <pwd>
```

签名顺序应先在打包前签 `voicelet.exe`/`uninstall.exe`，再签 `dist` 的在线/完整安装器；签名证书和私钥不进仓库。CI 模板见 `.github/workflows/release.yml`：tag 推送只跑测试、打包、校验和 artifact 上传，不创建 Release 或 draft；正式发布统一用本地命令（见 `docs/release/release-process.md`）。

## 签名后校验

```powershell
powershell -ExecutionPolicy Bypass -File packaging\check-signatures.ps1
```

只对真实 CA 证书签名后的 `dist/*.exe` 返回 `SIGNATURES_OK`；自签名/未签会 FAIL。无 `signtool` 时 `sign.ps1` 回退到 `Set-AuthenticodeSignature`，仅用于本地链路自测。

## 未完成门禁

- Gate 4 人工签字、M11/M12 全功能测试。
- 干净 VM 无 WebView2 首次安装、全机 UAC 真机。
- 真实 GitHub 仓库 `OWNER/REPO` 与签名 Secrets。

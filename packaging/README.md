# 发布打包

## 本地 dry-run

```powershell
powershell -ExecutionPolicy Bypass -File packaging\build.ps1
powershell -ExecutionPolicy Bypass -File packaging\verify-release.ps1
```

`build.ps1` 生成 `dist/`：

- `Voicelet-<v>-win-x64-setup-online.exe`：小安装器，内置卸载器；读 manifest 下载便携 zip 作为 payload。
- `Voicelet-<v>-win-x64-setup-full.exe`：单文件 SFX；尾部 `VLSETUP1` trailer + payload/WebView2 bundle，运行时自解压。
- `Voicelet-<v>-win-x64-portable.zip`：单 exe + runtime/ui/loader，不含 models/data。
- `manifest.json` / `manifest.local.json` / `SHA256SUMS.txt`。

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

签名顺序应先在打包前签 `voicelet.exe`/`uninstall.exe`，再签 `dist` 的在线/完整安装器；签名证书和私钥不进仓库。CI 模板见 `.github/workflows/release.yml`，当前只上传 artifact 和 draft release，不自动 publish。

## 签名后校验

```powershell
powershell -ExecutionPolicy Bypass -File packaging\check-signatures.ps1
```

只对真实 CA 证书签名后的 `dist/*.exe` 返回 `SIGNATURES_OK`；自签名/未签会 FAIL。无 `signtool` 时 `sign.ps1` 回退到 `Set-AuthenticodeSignature`，仅用于本地链路自测。

## 未完成门禁

- Gate 4 人工签字、M11/M12 全功能测试。
- 干净 VM 无 WebView2 首次安装、全机 UAC 真机。
- 真实 GitHub 仓库 `OWNER/REPO` 与签名 Secrets。

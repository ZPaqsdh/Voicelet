param([string]$Out = "packaging\vendor\MicrosoftEdgeWebView2RuntimeInstallerX64.exe")
$ErrorActionPreference = "Stop"
$root = Split-Path $PSScriptRoot -Parent
Set-Location $root
$dst = Join-Path $root $Out
$dir = Split-Path $dst -Parent
New-Item -ItemType Directory -Force -Path $dir | Out-Null
if (Test-Path $dst) {
  Write-Host "already present: $dst"
  exit 0
}
Write-Host "downloading WebView2 Evergreen Standalone Installer x64…"
& curl.exe -L --fail --retry 3 --connect-timeout 30 -o $dst "https://go.microsoft.com/fwlink/?linkid=2124701"
if ($LASTEXITCODE -ne 0) { throw "download failed" }
$h = (Get-FileHash $dst -Algorithm SHA256).Hash.ToLower()
Write-Host "WEBVIEW2_INSTALLER $((Get-Item $dst).Length) $h"

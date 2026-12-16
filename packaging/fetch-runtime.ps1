param(
  [string]$Zip = "",
  [string]$Url = "https://github.com/ZPaqsdh/Voicelet/releases/download/v0.2.2-beta.4/Voicelet-0.2.2-win-x64-portable.zip",
  [string]$Sha256 = "9a3dfdca2a3c35bef66a8ebd1ef2087f1b189e1d34620d504798b8b9508d02d9",
  [switch]$Force
)
$ErrorActionPreference = "Stop"
$root = Split-Path $PSScriptRoot -Parent
Set-Location $root
$need = @(
  "app\WebView2Loader.dll",
  "app\runtime\onnxruntime.dll",
  "app\runtime\onnxruntime_providers_shared.dll",
  "app\runtime\sherpa-onnx-c-api.dll",
  "app\runtime\sherpa-onnx-offline.exe"
)
$missing = @($need | Where-Object { -not (Test-Path (Join-Path $root $_)) })
if (-not $Force -and $missing.Count -eq 0) {
  Write-Host "RUNTIME_ALREADY_PRESENT"
  exit 0
}
$cache = Join-Path $root "_tmp\cache\voicelet-runtime.zip"
New-Item -ItemType Directory -Force -Path (Split-Path $cache -Parent) | Out-Null
if ($Zip) {
  $src = (Resolve-Path $Zip).Path
  $got = (Get-FileHash $src -Algorithm SHA256).Hash.ToLower()
  if ($got -ne $Sha256.ToLower()) { throw "runtime zip sha256 mismatch: $got" }
  Copy-Item $src $cache -Force
} else {
  if (-not (Test-Path $cache)) {
    Write-Host "downloading runtime zip..."
    & curl.exe -L --fail --retry 3 --connect-timeout 30 -o $cache $Url
    if ($LASTEXITCODE -ne 0) { throw "download failed" }
  }
  $got = (Get-FileHash $cache -Algorithm SHA256).Hash.ToLower()
  if ($got -ne $Sha256.ToLower()) {
    Remove-Item $cache -Force -ErrorAction SilentlyContinue
    throw "runtime zip sha256 mismatch: $got"
  }
}
$ext = Join-Path $root "_tmp\runtime-extract"
if (Test-Path $ext) { Remove-Item $ext -Recurse -Force }
Expand-Archive -Path $cache -DestinationPath $ext -Force
$rt = Join-Path $root "app\runtime"
New-Item -ItemType Directory -Force -Path $rt | Out-Null
Copy-Item (Join-Path $ext "runtime\*") $rt -Recurse -Force
Copy-Item (Join-Path $ext "WebView2Loader.dll") (Join-Path $root "app\WebView2Loader.dll") -Force
if (Test-Path (Join-Path $root "packs\builtin")) {
  $ap = Join-Path $root "app\packs"
  New-Item -ItemType Directory -Force -Path $ap | Out-Null
  Copy-Item (Join-Path $root "packs\builtin\*.vpack") $ap -Force
}
Remove-Item $ext -Recurse -Force
Write-Host "RUNTIME_OK"

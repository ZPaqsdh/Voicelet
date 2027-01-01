param([string]$Dist = "dist")

$ErrorActionPreference = "Stop"
$root = Split-Path $PSScriptRoot -Parent
Set-Location $root
$dist = Join-Path $root $Dist
$manifestPath = Join-Path $dist "manifest.json"
if (-not (Test-Path $manifestPath)) { throw "missing manifest: $manifestPath" }
$manifest = Get-Content $manifestPath -Raw -Encoding UTF8 | ConvertFrom-Json
$fail = @()
$toml = Get-Content (Join-Path $root "Cargo.toml") -Raw -Encoding UTF8
$baseVersion = [regex]::Match($toml, '(?ms)^\[package\].*?^version\s*=\s*"([^"]+)"').Groups[1].Value
if (-not $baseVersion) { $fail += "cannot read base version from Cargo.toml" }
foreach ($a in $manifest.assets) {
  $p = Join-Path $dist $a.name
  if (-not (Test-Path $p)) { $fail += "missing asset: $($a.name)"; continue }
  $len = (Get-Item $p).Length
  if ($a.bytes -and $len -ne $a.bytes) { $fail += "size mismatch: $($a.name)" }
  $hash = (Get-FileHash $p -Algorithm SHA256).Hash.ToLower()
  if ($a.sha256 -and $hash -ne $a.sha256) { $fail += "sha256 mismatch: $($a.name)" }
}
$online = Join-Path $dist ("Voicelet-" + $baseVersion + "-win-x64-setup-online.exe")
$full = Join-Path $dist ("Voicelet-" + $baseVersion + "-win-x64-setup-full.exe")
$portable = Join-Path $dist ("Voicelet-" + $baseVersion + "-win-x64-portable.zip")
foreach ($p in @($online, $full, $portable)) {
  if (-not (Test-Path $p)) { $fail += "missing release asset: $p" }
}
$tmp = Join-Path $root "_tmp\verify-release"
if (Test-Path $tmp) { Remove-Item $tmp -Recurse -Force }
New-Item -ItemType Directory -Force -Path $tmp | Out-Null
if (Test-Path $portable) {
  Expand-Archive $portable -DestinationPath (Join-Path $tmp "portable") -Force
  $required = @("Voicelet.exe", "WebView2Loader.dll", "runtime\sherpa-onnx-offline.exe", "ui\index.html")
  foreach ($r in $required) {
    if (-not (Test-Path (Join-Path $tmp "portable\$r"))) { $fail += "portable missing: $r" }
  }
  foreach ($forbidden in @("install.json", "models", "config.json", "data")) {
    if (Test-Path (Join-Path $tmp "portable\$forbidden")) { $fail += "portable contains: $forbidden" }
  }
}
if (Test-Path $full) {
  $fs = [IO.File]::Open($full, [IO.FileMode]::Open, [IO.FileAccess]::Read)
  $len = $fs.Length
  $fs.Seek($len - 16, [IO.SeekOrigin]::Begin) | Out-Null
  $tail = New-Object byte[] 16
  $fs.Read($tail, 0, 16) | Out-Null
  $magic = [Text.Encoding]::ASCII.GetString($tail, 0, 8)
  $zipLen = [BitConverter]::ToUInt64($tail, 8)
  if ($magic -ne "VLSETUP1" -or $zipLen -eq 0 -or $zipLen + 16 -gt $len) {
    $fail += "full SFX trailer invalid"
  } else {
    $fs.Seek($len - 16 - $zipLen, [IO.SeekOrigin]::Begin) | Out-Null
    $zip = New-Object byte[] $zipLen
    $fs.Read($zip, 0, $zipLen) | Out-Null
    $bundle = Join-Path $tmp "full-bundle.zip"
    [IO.File]::WriteAllBytes($bundle, $zip)
    Expand-Archive $bundle -DestinationPath (Join-Path $tmp "full") -Force
    foreach ($r in @("payload/Voicelet.exe", "payload/uninstall.exe")) {
      if (-not (Test-Path (Join-Path $tmp "full/$r"))) { $fail += "full missing: $r" }
    }
  }
  $fs.Close()
}
if ($fail.Count -gt 0) {
  $fail | ForEach-Object { Write-Host "FAIL $_" }
  exit 1
}
Write-Host "VERIFY_RELEASE_OK version=$($manifest.version) assets=$($manifest.assets.Count)"

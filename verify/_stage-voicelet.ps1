param(
  [string]$Stage = "D:\AAA\APP\Voicelet\_tmp\verify-stage",
  [string]$SourceExe = "D:\AAA\APP\Voicelet\app\voicelet.exe",
  [ValidateSet("", "sensevoice", "qwen", "firered")]
  [string]$Engine = ""
)
$ErrorActionPreference = "Stop"
$root = "D:\AAA\APP\Voicelet"
$stageFull = [System.IO.Path]::GetFullPath($Stage)
$tmpRoot = [System.IO.Path]::GetFullPath((Join-Path $root "_tmp"))
if (-not $stageFull.StartsWith($tmpRoot, [System.StringComparison]::OrdinalIgnoreCase)) {
  throw "Stage must live under $tmpRoot"
}
$required = @(
  $SourceExe,
  (Join-Path $root "app\WebView2Loader.dll"),
  (Join-Path $root "app\ui"),
  (Join-Path $root "app\packs"),
  (Join-Path $root "app\runtime"),
  (Join-Path $root "models"),
  (Join-Path $root "app\config.json")
)
foreach ($p in $required) {
  if (-not (Test-Path -LiteralPath $p)) { throw "Missing required path: $p" }
}
$running = @(Get-Process voicelet -ErrorAction SilentlyContinue | Where-Object {
  $_.Path -and $_.Path.StartsWith($stageFull, [System.StringComparison]::OrdinalIgnoreCase)
})
if ($running.Count -gt 0) {
  throw "Stage app is running (pid $($running.Id -join ',')); close it before restaging"
}
if (Test-Path -LiteralPath $stageFull) {
  # Remove junctions first; Remove-Item -Recurse can follow them and delete app/runtime or models.
  foreach ($name in @("runtime", "models")) {
    $jp = Join-Path $stageFull $name
    if (Test-Path -LiteralPath $jp) { (Get-Item -LiteralPath $jp).Delete() }
  }
  Remove-Item -LiteralPath $stageFull -Recurse -Force
}
New-Item -ItemType Directory -Force -Path $stageFull | Out-Null
New-Item -ItemType Directory -Force -Path (Join-Path $stageFull "data") | Out-Null
Copy-Item -LiteralPath $SourceExe -Destination (Join-Path $stageFull "voicelet.exe") -Force
Copy-Item -LiteralPath (Join-Path $root "app\WebView2Loader.dll") -Destination $stageFull -Force
Copy-Item -LiteralPath (Join-Path $root "app\ui") -Destination (Join-Path $stageFull "ui") -Recurse -Force
Copy-Item -LiteralPath (Join-Path $root "app\packs") -Destination (Join-Path $stageFull "packs") -Recurse -Force
New-Item -ItemType Junction -Path (Join-Path $stageFull "runtime") -Target (Join-Path $root "app\runtime") | Out-Null
New-Item -ItemType Junction -Path (Join-Path $stageFull "models") -Target (Join-Path $root "models") | Out-Null
$cfg = Get-Content -LiteralPath (Join-Path $root "app\config.json") -Raw -Encoding UTF8 | ConvertFrom-Json
$cfg.onboarded = $true
if (-not $cfg.settings) {
  $cfg | Add-Member -NotePropertyName settings -NotePropertyValue ([pscustomobject]@{}) -Force
}
$cfg.settings.desktop_bar = $false
$cfg.settings.desktop_preview = $false
$cfg.settings.out = "type"
if ($Engine) {
  $cfg.settings.engine = $Engine
  $cfg.settings.mdir = ""
}
$json = $cfg | ConvertTo-Json -Depth 20
[System.IO.File]::WriteAllText((Join-Path $stageFull "config.json"), $json, (New-Object System.Text.UTF8Encoding($false)))
$ready = @(
  (Join-Path $stageFull "voicelet.exe"),
  (Join-Path $stageFull "WebView2Loader.dll"),
  (Join-Path $stageFull "ui\index.html"),
  (Join-Path $stageFull "packs\base-chat.vpack"),
  (Join-Path $stageFull "runtime\sherpa-onnx-c-api.dll"),
  (Join-Path $stageFull "models"),
  (Join-Path $stageFull "config.json")
)
$missing = @($ready | Where-Object { -not (Test-Path -LiteralPath $_) })
if ($missing.Count -gt 0) { throw "Stage incomplete: $($missing -join ', ')" }
Write-Output ("STAGE_READY " + $stageFull)

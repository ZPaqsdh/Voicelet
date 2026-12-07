param(
  [string]$ExePath = "D:\AAA\APP\Voicelet\_tmp\verify-stage\voicelet.exe",
  [int]$Port = 9260,
  [string]$OutDir = "D:\AAA\APP\Voicelet\docs\evidence\2026-11-24-punctuation-speed"
)
$ErrorActionPreference = "Stop"
$ExePath = [System.IO.Path]::GetFullPath($ExePath)
$work = [System.IO.Path]::GetDirectoryName($ExePath)
$configPath = Join-Path $work "config.json"
if ($ExePath -notmatch '\\_tmp\\verify-stage\\') { throw "refuse to run outside _tmp\verify-stage: $ExePath" }
$other = @(Get-Process voicelet -ErrorAction SilentlyContinue | Where-Object { $_.Path -ne $ExePath })
if ($other.Count -gt 0) {
  throw "another Voicelet is running ($(($other | ForEach-Object Id) -join ',')); stop production before UI check"
}
Get-Process voicelet -ErrorAction SilentlyContinue | Where-Object { $_.Path -eq $ExePath } | Stop-Process -Force
New-Item -ItemType Directory -Force -Path $OutDir | Out-Null

$env:WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS = "--remote-debugging-port=$Port"
$app = Start-Process -FilePath $ExePath -WorkingDirectory $work -ArgumentList "--no-tray" -PassThru
Start-Sleep -Seconds 5

$env:CDP_PORT = "$Port"
$env:UX_CONFIG = $configPath
$env:UX_OUT = $OutDir
node "D:\AAA\APP\Voicelet\verify\textnorm-ui-check.js" 2>&1 | Tee-Object -FilePath (Join-Path $OutDir "ui-check-console.txt")
$nodeExit = $LASTEXITCODE

$app.Refresh()
if (-not $app.HasExited) { Stop-Process -Id $app.Id -Force }
Remove-Item Env:WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS -ErrorAction SilentlyContinue
Remove-Item Env:CDP_PORT -ErrorAction SilentlyContinue
Remove-Item Env:UX_CONFIG -ErrorAction SilentlyContinue
Remove-Item Env:UX_OUT -ErrorAction SilentlyContinue
if ($nodeExit -ne 0) { throw "UI check failed with exit $nodeExit" }
Write-Output ("UI saved " + $OutDir)

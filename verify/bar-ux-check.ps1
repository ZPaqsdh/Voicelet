param(
  [string]$ExePath = "D:\AAA\APP\Voicelet\_tmp\verify-stage\voicelet.exe",
  [string]$OutDir = "D:\AAA\APP\Voicelet\docs\evidence\2026-11-23-bar-ux",
  [int]$Port = 9250,
  [string]$Dev = "",
  [switch]$Tone
)
$ErrorActionPreference = "Stop"
$ExePath = [System.IO.Path]::GetFullPath($ExePath)
$work = [System.IO.Path]::GetDirectoryName($ExePath)
New-Item -ItemType Directory -Force -Path $OutDir | Out-Null
$prefix = if ($Tone) { "ux-tone" } else { "ux-before" }
$otherMini = @(Get-Process voicelet -ErrorAction SilentlyContinue | Where-Object { $_.Path -ne $ExePath })
if ($otherMini.Count -gt 0) {
  throw "another Voicelet is running ($(($otherMini | ForEach-Object Id) -join ',')); stop production before UX probe"
}
Get-Process voicelet -ErrorAction SilentlyContinue | Where-Object { $_.Path -eq $ExePath } | Stop-Process -Force
Get-Process ffmpeg -ErrorAction SilentlyContinue | Stop-Process -Force

# 测试副本强制语音条/type，避免预览模式干扰（用 Python 写，避免 PowerShell JSON 的 BOM）
$cfgPath = Join-Path $work "config.json"
$cfgBackup = Join-Path $work "config.ux-backup.json"
if ($Tone -and (Test-Path $cfgPath)) {
  Copy-Item $cfgPath $cfgBackup -Force
}
if (Test-Path $cfgPath) {
  & python "D:/AAA/APP/Voicelet/verify/bar-ux-config.py" $cfgPath $Dev
}

$env:WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS = "--remote-debugging-port=$Port"
$app = Start-Process -FilePath $ExePath -WorkingDirectory $work -ArgumentList "--no-tray" -PassThru
Start-Sleep -Seconds 4

$mp4 = Join-Path $OutDir "$prefix.mp4"
$ff = Start-Process -FilePath "ffmpeg" -ArgumentList @(
  "-hide_banner","-loglevel","error","-f","gdigrab","-framerate","60",
  "-offset_x","1080","-offset_y","1300","-video_size","400x140","-draw_mouse","0",
  "-i","desktop","-t","7","-c:v","libx264","-preset","ultrafast","-pix_fmt","yuv420p","-y",$mp4
) -PassThru -WindowStyle Hidden
Start-Sleep -Milliseconds 400

$env:CDP_PORT = "$Port"
$env:UX_OUT = $OutDir
$env:UX_PREFIX = $prefix
if ($Tone) { $env:UX_TONE = "1"; $env:UX_HOLD_MS = "2600" } else { Remove-Item Env:UX_TONE -ErrorAction SilentlyContinue; Remove-Item Env:UX_HOLD_MS -ErrorAction SilentlyContinue }
node "D:\AAA\APP\Voicelet\verify\bar-ux-check.js" 2>&1 | Tee-Object -FilePath (Join-Path $OutDir "$prefix-console.txt")
$nodeExit = $LASTEXITCODE

$ffDeadline = (Get-Date).AddSeconds(10)
while (-not $ff.HasExited -and (Get-Date) -lt $ffDeadline) { Start-Sleep -Milliseconds 200; $ff.Refresh() }
if (-not $ff.HasExited) { Stop-Process -Id $ff.Id -Force }
$app.Refresh()
if (-not $app.HasExited) { Stop-Process -Id $app.Id -Force }
Remove-Item Env:WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS -ErrorAction SilentlyContinue
Remove-Item Env:UX_TONE -ErrorAction SilentlyContinue
Remove-Item Env:UX_PREFIX -ErrorAction SilentlyContinue
Remove-Item Env:UX_HOLD_MS -ErrorAction SilentlyContinue
if ($Tone -and (Test-Path $cfgBackup)) {
  Copy-Item $cfgBackup $cfgPath -Force
  Remove-Item $cfgBackup -Force
}
if ($nodeExit -ne 0) { throw "bar UX probe failed with exit $nodeExit" }
Write-Output ("saved " + $OutDir)

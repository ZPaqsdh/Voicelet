param(
  [string]$ExePath = "D:\AAA\APP\Voicelet\_tmp\verify-stage\voicelet.exe",
  [string]$WavPath = "D:\AAA\APP\Voicelet\docs\evidence\2026-11-24-text-normalization\tts-natural.wav",
  [string]$OutDir = "D:\AAA\APP\Voicelet\docs\evidence\2026-11-24-punctuation-speed",
  [string[]]$Speeds = @("fast", "normal", "slow")
)
$ErrorActionPreference = "Stop"
$ExePath = [System.IO.Path]::GetFullPath($ExePath)
$WavPath = [System.IO.Path]::GetFullPath($WavPath)
$work = [System.IO.Path]::GetDirectoryName($ExePath)
$configPath = Join-Path $work "config.json"
$log = Join-Path $work "data\logs\voicelet.log"
New-Item -ItemType Directory -Force -Path $OutDir | Out-Null
if ($ExePath -notmatch '\\_tmp\\verify-stage\\') { throw "refuse to run outside _tmp\verify-stage: $ExePath" }

Add-Type -AssemblyName System.Windows.Forms
Add-Type -AssemblyName Microsoft.VisualBasic
Add-Type @"
using System;
using System.Runtime.InteropServices;
public class SpeedWin {
  [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h);
  [DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr h, int cmd);
  [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
}
"@

function Set-ConfigSpeed([string]$speed) {
  $j = Get-Content -Raw -LiteralPath $configPath -Encoding UTF8 | ConvertFrom-Json
  $j.settings.out = "type"
  $j.settings.speed = $speed
  $j.settings.auto_punc = $true
  $j.settings.punc = $true
  $j.settings.desktop_preview = $false
  $j.settings.desktop_bar = $false
  $j.settings.fallback = $true
  $json = $j | ConvertTo-Json -Depth 8
  [System.IO.File]::WriteAllText($configPath, $json, (New-Object System.Text.UTF8Encoding($false)))
}

function Read-NewLog([long]$start) {
  if (-not (Test-Path $log)) { return "" }
  $fs = [System.IO.File]::Open($log, 'Open', 'Read', 'ReadWrite')
  try {
    if ($start -gt $fs.Length) { $start = 0 }
    $fs.Seek($start, 'Begin') | Out-Null
    $sr = New-Object System.IO.StreamReader($fs, [System.Text.Encoding]::UTF8)
    $t = $sr.ReadToEnd(); $sr.Close(); return $t
  } finally { $fs.Close() }
}

$other = @(Get-Process voicelet -ErrorAction SilentlyContinue | Where-Object { $_.Path -ne $ExePath })
if ($other.Count -gt 0) {
  throw "another Voicelet is running ($(($other | ForEach-Object { $_.Id.ToString() + ':' + $_.Path }) -join ',')); stop production before e2e"
}
Get-Process voicelet -ErrorAction SilentlyContinue | Where-Object { $_.Path -eq $ExePath } | Stop-Process -Force

$results = @()
foreach ($speed in $Speeds) {
  Set-ConfigSpeed $speed
  $logStart = if (Test-Path $log) { (Get-Item $log).Length } else { 0 }

  $np = Start-Process notepad.exe -PassThru
  Start-Sleep -Seconds 1
  $np.Refresh()
  [Microsoft.VisualBasic.Interaction]::AppActivate($np.Id) | Out-Null
  [SpeedWin]::ShowWindow([IntPtr]$np.MainWindowHandle, 3) | Out-Null
  [SpeedWin]::SetForegroundWindow([IntPtr]$np.MainWindowHandle) | Out-Null
  Start-Sleep -Milliseconds 400
  [System.Windows.Forms.SendKeys]::SendWait("^a{DEL}") | Out-Null
  Start-Sleep -Milliseconds 200
  $npHwnd = [IntPtr]$np.MainWindowHandle

  $env:MINIVOCO_BAR_TEST_DELAY_MS = "400"
  $env:MINIVOCO_BAR_TEST_SECS = "30"
  $env:MINIVOCO_BAR_TEST_MIC = "0"
  $app = Start-Process -FilePath $ExePath -WorkingDirectory $work -ArgumentList ("--bar-wav-test=" + $WavPath) -PassThru

  $tailLog = ""
  $done = $false
  $retyped = $false
  $deadline = (Get-Date).AddSeconds(25)
  while ((Get-Date) -lt $deadline) {
    Start-Sleep -Milliseconds 100
    $tailLog = Read-NewLog $logStart
    if (-not $retyped -and $tailLog -match 'mode=type') {
      # 上屏日志出现即停止抢焦点，避免影响后续复制。
      $retyped = $true
    }
    if (-not $retyped) {
      [Microsoft.VisualBasic.Interaction]::AppActivate($np.Id) | Out-Null
    }
    if ($tailLog -match '\[bar-wav-test\]') { $done = $true; break }
    $app.Refresh()
    if ($app.HasExited) { break }
  }
  Start-Sleep -Milliseconds 500

  [Microsoft.VisualBasic.Interaction]::AppActivate($np.Id) | Out-Null
  [SpeedWin]::SetForegroundWindow($npHwnd) | Out-Null
  Start-Sleep -Milliseconds 400
  [System.Windows.Forms.Clipboard]::Clear()
  [System.Windows.Forms.SendKeys]::SendWait("^a^c") | Out-Null
  Start-Sleep -Milliseconds 500
  $clipText = ""
  try { $clipText = [System.Windows.Forms.Clipboard]::GetText() } catch {}

  $tailLog = Read-NewLog $logStart
  $app.Refresh()
  if (-not $app.HasExited) { Stop-Process -Id $app.Id -Force }
  Stop-Process -Id $np.Id -Force -ErrorAction SilentlyContinue
  Remove-Item Env:MINIVOCO_BAR_TEST_DELAY_MS -ErrorAction SilentlyContinue
  Remove-Item Env:MINIVOCO_BAR_TEST_SECS -ErrorAction SilentlyContinue
  Remove-Item Env:MINIVOCO_BAR_TEST_MIC -ErrorAction SilentlyContinue

  $chars = $clipText.TrimEnd("`r", "`n").Length
  $logFile = Join-Path $OutDir ("speed-" + $speed + ".log.txt")
  Set-Content -LiteralPath $logFile -Value $tailLog -Encoding UTF8
  $cfgAfter = Get-Content -Raw -LiteralPath $configPath -Encoding UTF8 | ConvertFrom-Json
  $histText = if ($cfgAfter.history -and $cfgAfter.history.Count -gt 0) { [string]$cfgAfter.history[0].text } else { "" }

  $rec = [pscustomobject]@{
    speed = $speed
    done = $done
    clipboardChars = $clipText.Length
    clipboardText = $clipText
    historyText = $histText
    log = $tailLog
  }
  $results += $rec
  Set-Content -LiteralPath (Join-Path $OutDir ("speed-" + $speed + ".txt")) -Value $clipText -Encoding UTF8
  Write-Output ("speed=" + $speed + " done=" + $done + " chars=" + $chars + " clip=" + $clipText.Length + " hist=" + $histText.Length)
  Start-Sleep -Milliseconds 500
}

$json = $results | ConvertTo-Json -Depth 4
Set-Content -LiteralPath (Join-Path $OutDir "speed-e2e.json") -Value $json -Encoding UTF8
node "D:\AAA\APP\Voicelet\verify\textnorm-speed-assert.js" $OutDir
if ($LASTEXITCODE -ne 0) { throw "SPEED_ASSERT_FAILED" }
Write-Output $json

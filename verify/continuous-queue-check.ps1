param(
  [string]$Stage = "D:\AAA\APP\Voicelet\_tmp\verify-stage",
  [string]$Wav1 = "D:\AAA\APP\Voicelet\app\models\sherpa-onnx-sense-voice-zh-en-ja-ko-yue-int8-2025-09-09\test_wavs\zh.wav",
  [string]$Wav2 = "D:\AAA\APP\Voicelet\app\models\sherpa-onnx-sense-voice-zh-en-ja-ko-yue-int8-2025-09-09\test_wavs\en.wav",
  [string]$OutDir = "D:\AAA\APP\Voicelet\docs\evidence\2026-12-08-continuous-queue"
)
$ErrorActionPreference = "Stop"
New-Item -ItemType Directory -Force -Path $OutDir | Out-Null
Add-Type -AssemblyName System.Windows.Forms
Add-Type -AssemblyName Microsoft.VisualBasic
Add-Type @"
using System;
using System.Runtime.InteropServices;
public class QWin {
  [StructLayout(LayoutKind.Sequential)] public struct RECT { public int L,T,R,B; }
  [DllImport("user32.dll")] public static extern bool SetWindowPos(IntPtr h, IntPtr a, int x, int y, int cx, int cy, uint f);
  [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h);
  [DllImport("user32.dll")] public static extern void keybd_event(byte vk, byte scan, uint flags, UIntPtr extra);
  [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
  [DllImport("user32.dll")] public static extern void mouse_event(uint f, uint dx, uint dy, uint d, UIntPtr e);
}
"@
$stageExe = Join-Path $Stage "voicelet.exe"
$other = @(Get-Process voicelet -ErrorAction SilentlyContinue | Where-Object { $_.Path -ne $stageExe })
if ($other.Count -gt 0) {
  throw "another Voicelet is running ($(($other | ForEach-Object Id) -join ',')); stop it before tests"
}
Get-Process voicelet -ErrorAction SilentlyContinue | Where-Object { $_.Path -eq $stageExe } | Stop-Process -Force
Start-Sleep -Milliseconds 600

$np = Start-Process notepad.exe -PassThru
Start-Sleep -Milliseconds 900
[QWin]::SetWindowPos($np.MainWindowHandle, [IntPtr]::Zero, 300, 200, 900, 600, 0x0040) | Out-Null
[Microsoft.VisualBasic.Interaction]::AppActivate($np.Id) | Out-Null
Start-Sleep -Milliseconds 400
[System.Windows.Forms.SendKeys]::SendWait("QUEUE_TEST_")
Start-Sleep -Milliseconds 300

$app = Start-Process -FilePath $stageExe -WorkingDirectory $Stage -ArgumentList "--no-tray" -PassThru
Start-Sleep -Seconds 4
[Microsoft.VisualBasic.Interaction]::AppActivate($np.Id) | Out-Null
Start-Sleep -Milliseconds 500

$plays = @()
function Speak([string]$wav, [int]$holdMs) {
  [QWin]::keybd_event(0xA5, 0, 0, [UIntPtr]::Zero)
  $play = Start-Process -FilePath "powershell.exe" -ArgumentList @(
    "-NoProfile", "-ExecutionPolicy", "Bypass", "-File",
    "D:\AAA\APP\Voicelet\verify\play-wav-cable.ps1", "-Wav", $wav
  ) -WindowStyle Hidden -PassThru
  $script:plays += $play
  Start-Sleep -Milliseconds $holdMs
  [QWin]::keybd_event(0xA5, 0, 2, [UIntPtr]::Zero)
}

Speak $Wav1 5800
Start-Sleep -Milliseconds 120
Speak $Wav2 7400
Start-Sleep -Seconds 15
foreach ($p in $plays) { if (-not $p.HasExited) { Stop-Process -Id $p.Id -Force -ErrorAction SilentlyContinue } }

[Microsoft.VisualBasic.Interaction]::AppActivate($np.Id) | Out-Null
Start-Sleep -Milliseconds 400
[System.Windows.Forms.Clipboard]::Clear()
[System.Windows.Forms.SendKeys]::SendWait("^a^c")
Start-Sleep -Milliseconds 700
$typed = [System.Windows.Forms.Clipboard]::GetText()

$stageCfg = Join-Path $Stage "config.json"
$histPath = Join-Path $OutDir "history.json"
node -e "const fs=require('fs');const c=JSON.parse(fs.readFileSync(process.argv[1],'utf8'));const h=c.history||[];fs.writeFileSync(process.argv[2],JSON.stringify({count:h.length,first:h[1]?h[1].text:'',second:h[0]?h[0].text:''}),'utf8')" $stageCfg $histPath
$histRaw = Get-Content $histPath -Raw -Encoding UTF8
$hist = $histRaw | ConvertFrom-Json

$log = Join-Path $Stage "data\logs\voicelet.log"
$tail = if (Test-Path $log) { (Get-Content $log -Tail 200) -join "`n" } else { "" }
$rejected = ([regex]::Matches($tail, "StartRec rejected \(busy\)")).Count
$queueHold = ([regex]::Matches($tail, "\[queue\] hold")).Count
$queuePaste = ([regex]::Matches($tail, "\[queue\] paste")).Count
$firstPartials = ([regex]::Matches($tail, "\[preview\] first partial seq=")).Count
$drafts = ([regex]::Matches($tail, "\[preview\] draft seq=")).Count

$first = $hist.first
$second = $hist.second
$norm = { param($s) if ($null -eq $s) { "" } else { (($s -replace "\s+", " ").Trim().ToLower()) } }
$typedN = & $norm $typed
$firstN = & $norm $first
$secondN = & $norm $second
$i1 = if ($firstN) { $typedN.IndexOf($firstN) } else { -1 }
$i2 = if ($secondN) { $typedN.IndexOf($secondN) } else { -1 }
$prefixOk = $typed.StartsWith("QUEUE_TEST_")
$bothOk = $first.Length -gt 0 -and $second.Length -gt 0
$orderOk = $i1 -ge 0 -and $i2 -gt $i1
$previewOk = $firstPartials -ge 2 -or $drafts -ge 2
$result = [pscustomobject]@{
  ok = $prefixOk -and $bothOk -and $orderOk -and $rejected -eq 0 -and $queueHold -ge 1 -and $queuePaste -ge 1 -and $previewOk
  typed = $typed
  first = $first
  second = $second
  firstIndex = $i1
  secondIndex = $i2
  prefixOk = $prefixOk
  bothOk = $bothOk
  orderOk = $orderOk
  previewOk = $previewOk
  firstPartials = $firstPartials
  drafts = $drafts
  startRejectedBusy = $rejected
  queueHold = $queueHold
  queuePaste = $queuePaste
  historyCount = $hist.count
  logTail = $tail
}
$result | ConvertTo-Json -Depth 6 | Set-Content -LiteralPath (Join-Path $OutDir "result.json") -Encoding UTF8
$result | ConvertTo-Json -Depth 6

$app.Refresh(); if (-not $app.HasExited) { Stop-Process -Id $app.Id -Force }
Stop-Process -Id $np.Id -Force -ErrorAction SilentlyContinue

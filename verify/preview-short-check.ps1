param(
  [string]$Stage = "D:\AAA\APP\Voicelet\_tmp\verify-stage",
  [string[]]$Wavs = @(
    "D:\AAA\APP\Voicelet\_tmp\preview-reliability\zh1s.wav",
    "D:\AAA\APP\Voicelet\_tmp\preview-reliability\en1s.wav",
    "D:\AAA\APP\Voicelet\_tmp\preview-reliability\zh21s.wav"
  ),
  [int]$Repeat = 3,
  [int]$HoldMs = 3200,
  [string]$OutDir = "D:\AAA\APP\Voicelet\_tmp\preview-reliability"
)
$ErrorActionPreference = "Stop"
New-Item -ItemType Directory -Force -Path $OutDir | Out-Null
Add-Type -AssemblyName System.Windows.Forms
Add-Type -AssemblyName Microsoft.VisualBasic
Add-Type @"
using System;
using System.Runtime.InteropServices;
public class PWin {
  [StructLayout(LayoutKind.Sequential)] public struct RECT { public int L,T,R,B; }
  [DllImport("user32.dll")] public static extern bool SetWindowPos(IntPtr h, IntPtr a, int x, int y, int cx, int cy, uint f);
  [DllImport("user32.dll")] public static extern void keybd_event(byte vk, byte scan, uint flags, UIntPtr extra);
}
"@
$stageExe = Join-Path $Stage "voicelet.exe"
$other = @(Get-Process voicelet -ErrorAction SilentlyContinue | Where-Object { $_.Path -ne $stageExe })
if ($other.Count -gt 0) {
  throw "another Voicelet is running ($(($other | ForEach-Object Id) -join ',')); stop it before tests"
}
Get-Process voicelet -ErrorAction SilentlyContinue | Where-Object { $_.Path -eq $stageExe } | Stop-Process -Force
Start-Sleep -Milliseconds 600
$log = Join-Path $Stage "data\logs\voicelet.log"
if (Test-Path $log) {
  $prev = Join-Path $Stage ("data\logs\voicelet.prev-" + (Get-Date -Format "yyyyMMddHHmmss") + ".log")
  Move-Item $log $prev -Force
}

$np = Start-Process notepad.exe -PassThru
Start-Sleep -Milliseconds 900
[PWin]::SetWindowPos($np.MainWindowHandle, [IntPtr]::Zero, 300, 200, 900, 600, 0x0040) | Out-Null
[Microsoft.VisualBasic.Interaction]::AppActivate($np.Id) | Out-Null
Start-Sleep -Milliseconds 400
[System.Windows.Forms.SendKeys]::SendWait("SHORT_TEST_")
Start-Sleep -Milliseconds 300

$app = Start-Process -FilePath $stageExe -WorkingDirectory $Stage -ArgumentList "--no-tray" -PassThru
Start-Sleep -Seconds 4
[Microsoft.VisualBasic.Interaction]::AppActivate($np.Id) | Out-Null
Start-Sleep -Milliseconds 500

$plays = @()
foreach ($wav in $Wavs) {
  for ($i = 0; $i -lt $Repeat; $i++) {
    [Microsoft.VisualBasic.Interaction]::AppActivate($np.Id) | Out-Null
    Start-Sleep -Milliseconds 200
    [PWin]::keybd_event(0xA5, 0, 0, [UIntPtr]::Zero)
    $play = Start-Process -FilePath "powershell.exe" -ArgumentList @(
      "-NoProfile", "-ExecutionPolicy", "Bypass", "-File",
      "D:\AAA\APP\Voicelet\verify\play-wav-cable.ps1", "-Wav", $wav
    ) -WindowStyle Hidden -PassThru
    $plays += $play
    Start-Sleep -Milliseconds $HoldMs
    [PWin]::keybd_event(0xA5, 0, 2, [UIntPtr]::Zero)
    Start-Sleep -Seconds 5
  }
}
foreach ($p in $plays) { if (-not $p.HasExited) { Stop-Process -Id $p.Id -Force -ErrorAction SilentlyContinue } }
Start-Sleep -Seconds 3

$tail = if (Test-Path $log) { (Get-Content $log -Tail 800) -join "`n" } else { "" }
$seqs = [regex]::Matches($tail, "\[preview\] tap start seq=(\d+)") | ForEach-Object { [int]$_.Groups[1].Value } | Sort-Object -Unique
$rows = @()
foreach ($s in $seqs) {
  $hasFirst = [regex]::IsMatch($tail, "\[preview\] first partial seq=$s\b")
  $hasDraft = [regex]::IsMatch($tail, "\[preview\] draft seq=$s\b")
  $hasBackfill = [regex]::IsMatch($tail, "\[preview\] partial backfill seq=$s\b")
  $finished = [regex]::Match($tail, "\[preview\] finished seq=$s (\d+)[^\d]*partial=(hit|miss)")
  $rows += [pscustomobject]@{
    seq = $s
    firstPartial = $hasFirst
    draft = $hasDraft
    backfill = $hasBackfill
    finishedChars = if ($finished.Success) { [int]$finished.Groups[1].Value } else { -1 }
    partial = if ($finished.Success) { $finished.Groups[2].Value } else { "" }
    visible = $hasFirst -or $hasDraft -or $hasBackfill
  }
}
$accepted = [regex]::Matches($tail, "\[gate\].*accepted=true").Count
$zero = [regex]::Matches($tail, "\[gate\].*accepted=true.*preview=0").Count
$miss = [regex]::Matches($tail, "\[preview\] finished seq=\d+ \d+[^\d]*partial=miss").Count
$firstMs = [regex]::Matches($tail, "\[preview\] first partial seq=\d+ \d+[^\d]*first_ms=(\d+)") | ForEach-Object { [int]$_.Groups[1].Value }
$p50 = if ($firstMs.Count) { ($firstMs | Sort-Object)[[Math]::Floor(($firstMs.Count - 1) * 0.5)] } else { $null }
$p90 = if ($firstMs.Count) { ($firstMs | Sort-Object)[[Math]::Floor(($firstMs.Count - 1) * 0.9)] } else { $null }
$result = [pscustomobject]@{
  ok = ($rows.Count -ge 1) -and (@($rows | Where-Object { -not $_.visible }).Count -eq 0)
  utterances = $rows.Count
  accepted = $accepted
  previewZero = $zero
  partialMiss = $miss
  firstMsP50 = $p50
  firstMsP90 = $p90
  invisibleSeqs = @($rows | Where-Object { -not $_.visible } | ForEach-Object { $_.seq })
  rows = $rows
  logTail = $tail
}
$result | ConvertTo-Json -Depth 6 | Set-Content -LiteralPath (Join-Path $OutDir "result-short.json") -Encoding UTF8
$result | ConvertTo-Json -Depth 4

$app.Refresh(); if (-not $app.HasExited) { Stop-Process -Id $app.Id -Force }
Stop-Process -Id $np.Id -Force -ErrorAction SilentlyContinue

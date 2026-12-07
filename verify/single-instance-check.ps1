param(
  [switch]$Rapid,
  [switch]$NoTray,
  [string]$ExePath = "D:\AAA\APP\Voicelet\app\voicelet.exe",
  [string]$OutDir = "D:\AAA\APP\Voicelet\docs\evidence\2026-11-23-single-instance-verify"
)
$ErrorActionPreference = "Stop"
$ExePath = [System.IO.Path]::GetFullPath($ExePath)
$srcDir = [System.IO.Path]::GetDirectoryName($ExePath)
$trayArg = if ($NoTray) { @('--no-tray') } else { @() }
New-Item -ItemType Directory -Force -Path $OutDir | Out-Null
$results = @()

function AppPids {
  @(Get-Process voicelet -ErrorAction SilentlyContinue | Sort-Object Id | Select-Object -ExpandProperty Id)
}
function PidText { param($pids) if ($pids.Count -eq 0) { "none" } else { ($pids -join ",") } }
function AddResult {
  param([string]$Name, [bool]$Pass, [string]$Detail)
  $script:results += [pscustomobject]@{ name = $Name; pass = $Pass; detail = $Detail }
  Write-Output ("{0} {1} :: {2}" -f ($(if ($Pass) { "PASS" } else { "FAIL" })), $Name, $Detail)
}
function WaitExit {
  param([System.Diagnostics.Process]$Proc, [int]$Seconds = 8)
  $deadline = (Get-Date).AddSeconds($Seconds)
  while (-not $Proc.HasExited -and (Get-Date) -lt $deadline) {
    Start-Sleep -Milliseconds 100
    $Proc.Refresh()
  }
  if ($Proc.HasExited) { return $Proc.ExitCode }
  return "RUNNING"
}
function LastMatches {
  param([string]$File, [string]$Pattern, [int]$Count = 2)
  if (-not (Test-Path $File)) { return @() }
  @(Get-Content -LiteralPath $File -Tail 80 -Encoding UTF8 | Where-Object { $_ -match $Pattern } | Select-Object -Last $Count)
}

Add-Type @"
using System;
using System.Runtime.InteropServices;
public class MVWin {
  [DllImport("user32.dll", CharSet=CharSet.Unicode, SetLastError=true)]
  public static extern IntPtr FindWindow(IntPtr cls, string title);
  [DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr h, int cmd);
  [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr h);
}
"@

$log = Join-Path (Split-Path $ExePath) "data\logs\voicelet.log"

# 先检查正式目录完整性。缺 WebView2Loader.dll 会死在 Windows 加载器，
# 根本到不了 main/单实例互斥量，所以测试前必须先拦住。
& (Join-Path $PSScriptRoot "app-integrity-check.ps1") -AppDir $srcDir
if ($LASTEXITCODE -ne 0) {
  AddResult "app-integrity" $false "app directory incomplete; abort before launching"
  exit 1
}

# 0. Ensure one production instance exists.
$base = AppPids
if ($base.Count -eq 0) {
  Start-Process -FilePath $ExePath -WorkingDirectory (Split-Path $ExePath) -ArgumentList $trayArg | Out-Null
  Start-Sleep -Seconds 3
  $base = AppPids
}
AddResult "baseline-one-instance" ($base.Count -eq 1) ("pids=" + (PidText $base))

# 1. Same path second launch.
$p = Start-Process -FilePath $ExePath -WorkingDirectory (Split-Path $ExePath) -PassThru
$code = WaitExit $p
$after = AppPids
$logLine = (LastMatches $log "\[single\]" 1)
AddResult "same-path-second-blocked" ($after.Count -eq 1 -and $code -ne "RUNNING") ("exit=$code pids=" + (PidText $after))
AddResult "same-path-log" ($logLine.Count -ge 1) ("logHasSingle=" + $logLine.Count)

# 2. Different-root copy: must still be blocked.
$testRoot = "D:\AAA\APP\Voicelet\_tmp\single-instance-check"
if (Test-Path $testRoot) {
  # Remove junctions first; Remove-Item -Recurse can follow them into app/runtime or models.
  foreach ($name in @("runtime", "models")) {
    $jp = Join-Path $testRoot $name
    if (Test-Path -LiteralPath $jp) { (Get-Item -LiteralPath $jp).Delete() }
  }
  Remove-Item -LiteralPath $testRoot -Recurse -Force
}
New-Item -ItemType Directory -Force -Path $testRoot | Out-Null
$testExe = Join-Path $testRoot "voicelet.exe"
Copy-Item -LiteralPath $ExePath -Destination $testExe -Force
# 必须复制完整运行文件，否则缺 WebView2Loader.dll 会卡在系统加载器，
# preflight 也会在空 runtime 上弹阻塞提示，根本走不到单实例检查。
Copy-Item -LiteralPath (Join-Path $srcDir "WebView2Loader.dll") -Destination $testRoot -Force
Copy-Item -LiteralPath (Join-Path $srcDir "ui") -Destination $testRoot -Recurse -Force
Copy-Item -LiteralPath (Join-Path $srcDir "config.json") -Destination $testRoot -Force
New-Item -ItemType Junction -Path (Join-Path $testRoot "runtime") -Target (Join-Path $srcDir "runtime") | Out-Null
$modelsTarget = Join-Path $srcDir "models"
if (-not (Test-Path -LiteralPath $modelsTarget)) { $modelsTarget = Join-Path (Split-Path $srcDir) "models" }
New-Item -ItemType Junction -Path (Join-Path $testRoot "models") -Target $modelsTarget | Out-Null
$copyMissing = @()
foreach ($rel in @("voicelet.exe","WebView2Loader.dll","ui\index.html","config.json","runtime\sherpa-onnx-offline.exe","runtime\onnxruntime.dll")) {
  if (-not (Test-Path -LiteralPath (Join-Path $testRoot $rel) -PathType Leaf)) { $copyMissing += $rel }
}
if (-not (Test-Path -LiteralPath (Join-Path $testRoot "models"))) { $copyMissing += "models" }
if ($copyMissing.Count -gt 0) {
  AddResult "different-root-test-copy-complete" $false ("missing=" + ($copyMissing -join ","))
  exit 1
}
AddResult "different-root-test-copy-complete" $true "exe + loader + ui + config + runtime + models present"
$p2 = Start-Process -FilePath $testExe -WorkingDirectory $testRoot -ArgumentList $trayArg -PassThru
$code2 = WaitExit $p2
$after2 = AppPids
$testLog = Join-Path $testRoot "data\logs\voicelet.log"
$testLine = (LastMatches $testLog "\[single\]" 1)
AddResult "different-root-env-blocked" ($after2.Count -eq 1 -and $code2 -ne "RUNNING") ("exit=$code2 pids=" + (PidText $after2))
AddResult "different-root-log" ($testLine.Count -ge 1) ("logHasSingle=" + $testLine.Count)
if ($code2 -eq "RUNNING") { Stop-Process -Id $p2.Id -Force }

# 3. Hide main window, launch second; existing window must be shown again.
$h = [MVWin]::FindWindow([IntPtr]::Zero, "Voicelet")
$hideOk = $false
if ($h -ne [IntPtr]::Zero) {
  [MVWin]::ShowWindow($h, 0) | Out-Null
  Start-Sleep -Milliseconds 300
  $hideOk = -not [MVWin]::IsWindowVisible($h)
}
$p3 = Start-Process -FilePath $ExePath -WorkingDirectory (Split-Path $ExePath) -PassThru
$code3 = WaitExit $p3
Start-Sleep -Milliseconds 500
$vis = if ($h -ne [IntPtr]::Zero) { [MVWin]::IsWindowVisible($h) } else { $false }
$after3 = AppPids
AddResult "hidden-window-restored" ($hideOk -and $vis -and $after3.Count -eq 1) ("hidden=$hideOk visibleAfter=$vis exit=$code3 pids=" + (PidText $after3))

# 4. Optional destructive rapid first-launch race.
if ($Rapid) {
  Get-Process voicelet -ErrorAction SilentlyContinue | Stop-Process -Force
  Start-Sleep -Milliseconds 600
  Start-Process -FilePath $ExePath -WorkingDirectory (Split-Path $ExePath) -ArgumentList "--page=p-hot" | Out-Null
  Start-Process -FilePath $ExePath -WorkingDirectory (Split-Path $ExePath) -ArgumentList "--page=p-hot" | Out-Null
  Start-Sleep -Seconds 4
  $after4 = AppPids
  AddResult "rapid-double-launch-one-survivor" ($after4.Count -eq 1) ("pids=" + (PidText $after4))
  if ($after4.Count -eq 0) { Start-Process -FilePath $ExePath -WorkingDirectory (Split-Path $ExePath) | Out-Null }
  if ($after4.Count -gt 1) {
    $keep = ($after4 | Sort-Object)[0]
    $after4 | Where-Object { $_ -ne $keep } | ForEach-Object { Stop-Process -Id $_ -Force }
  }
}

$failed = @($results | Where-Object { -not $_.pass }).Count
$report = [pscustomobject]@{
  timestamp = (Get-Date).ToString("yyyy-MM-dd HH:mm:ss")
  exe = $ExePath
  rapid = [bool]$Rapid
  allPass = ($failed -eq 0)
  failed = $failed
  pids = (AppPids)
  tests = $results
}
$report | ConvertTo-Json -Depth 6 | Set-Content -LiteralPath (Join-Path $OutDir "report.json") -Encoding UTF8
$results | Format-Table -AutoSize | Out-String | Set-Content -LiteralPath (Join-Path $OutDir "report.txt") -Encoding UTF8
Write-Output ("SUMMARY failed={0} pids={1}" -f $failed, (PidText (AppPids)))
if ($failed -ne 0) { exit 1 }

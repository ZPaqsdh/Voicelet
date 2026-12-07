param(
  [string]$ExePath = "D:\AAA\APP\Voicelet\_tmp\verify-stage\voicelet.exe",
  [string]$OutDir = "D:\AAA\APP\Voicelet\docs\evidence\2026-11-23-voice-bar-prod",
  [string]$States = "rec,busy,ok,err",
  [int]$TestSecs = 8
)
$ErrorActionPreference = "Stop"
$ExePath = [System.IO.Path]::GetFullPath($ExePath)
$work = Split-Path $ExePath
New-Item -ItemType Directory -Force -Path $OutDir | Out-Null

Add-Type -AssemblyName System.Drawing
Add-Type @"
using System;
using System.Text;
using System.Runtime.InteropServices;
public class MVShot {
  [StructLayout(LayoutKind.Sequential)] public struct RECT { public int Left, Top, Right, Bottom; }
  [DllImport("user32.dll", CharSet=CharSet.Unicode)] public static extern IntPtr FindWindow(string cls, string title);
  [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr h);
  [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h, out RECT r);
  [DllImport("user32.dll")] public static extern IntPtr GetWindowLongPtr(IntPtr h, int idx);
  [DllImport("user32.dll")] public static extern uint GetDpiForWindow(IntPtr h);
  [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
  public delegate bool EnumProc(IntPtr h, IntPtr l);
  [DllImport("user32.dll")] public static extern bool EnumWindows(EnumProc cb, IntPtr l);
  [DllImport("user32.dll", CharSet=CharSet.Unicode)] public static extern int GetWindowText(IntPtr h, StringBuilder s, int n);
  [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr h, out uint pid);
  public static IntPtr FindByTitle(int pid, string title) {
    IntPtr found = IntPtr.Zero;
    EnumWindows(delegate(IntPtr h, IntPtr l) {
      uint p; GetWindowThreadProcessId(h, out p);
      if (p != (uint)pid) return true;
      var sb = new StringBuilder(256); GetWindowText(h, sb, 256);
      if (sb.ToString() == title) { found = h; return false; }
      return true;
    }, IntPtr.Zero);
    return found;
  }
}
"@
[MVShot]::SetProcessDPIAware() | Out-Null

$existing = @(Get-Process voicelet -ErrorAction SilentlyContinue)
if ($existing.Count -gt 0) {
  throw "another voicelet is running (pid " + (($existing | ForEach-Object Id) -join ",") + "); stop it before screenshots"
}

$results = @()
$logPath = Join-Path $work "data\logs\voicelet.log"
$logStart = if (Test-Path $logPath) { (Get-Item $logPath).Length } else { 0 }

function Wait-Bar($Proc, [int]$TimeoutMs = 9000) {
  $sw = [System.Diagnostics.Stopwatch]::StartNew()
  while ($sw.ElapsedMilliseconds -lt $TimeoutMs) {
    $h = [MVShot]::FindByTitle([int]$Proc.Id, "Voicelet Status")
    if ($h -ne [IntPtr]::Zero -and [MVShot]::IsWindowVisible($h)) { return $h }
    Start-Sleep -Milliseconds 40
  }
  return [IntPtr]::Zero
}

function Capture-Window([IntPtr]$Hwnd, [string]$Path, [int]$Pad = 6) {
  $r = New-Object MVShot+RECT
  if (-not [MVShot]::GetWindowRect($Hwnd, [ref]$r)) { throw "GetWindowRect failed" }
  $x = $r.Left - $Pad; $y = $r.Top - $Pad
  $w = ($r.Right - $r.Left) + 2 * $Pad; $h = ($r.Bottom - $r.Top) + 2 * $Pad
  $bmp = New-Object System.Drawing.Bitmap $w, $h
  $g = [System.Drawing.Graphics]::FromImage($bmp)
  $g.CopyFromScreen($x, $y, 0, 0, (New-Object System.Drawing.Size $w, $h))
  $g.Dispose()
  $bmp.Save($Path, [System.Drawing.Imaging.ImageFormat]::Png)
  $big = New-Object System.Drawing.Bitmap ($w * 3), ($h * 3)
  $g2 = [System.Drawing.Graphics]::FromImage($big)
  $g2.InterpolationMode = [System.Drawing.Drawing2D.InterpolationMode]::NearestNeighbor
  $g2.PixelOffsetMode = [System.Drawing.Drawing2D.PixelOffsetMode]::Half
  $g2.DrawImage($bmp, 0, 0, $w * 3, $h * 3)
  $g2.Dispose()
  $big.Save(($Path -replace '\.png$', '-3x.png'), [System.Drawing.Imaging.ImageFormat]::Png)
  $big.Dispose()
  $bmp.Dispose()
  return [pscustomobject]@{ x = $x; y = $y; w = $w; h = $h }
}

foreach ($state in ($States -split ",")) {
  $state = $state.Trim()
  if (-not $state) { continue }
  $msg = if ($state -eq "err") { "没听清 · 再说一遍" } else { "语音条自检" }
  $env:MINIVOCO_BAR_TEST_STATE = $state
  $env:MINIVOCO_BAR_TEST_MSG = $msg
  $env:MINIVOCO_BAR_TEST_DELAY_MS = "1500"
  $env:MINIVOCO_BAR_TEST_SECS = "$TestSecs"
  $env:MINIVOCO_BAR_TEST_FLOW = ""

  $p = Start-Process -FilePath $ExePath -WorkingDirectory $work -ArgumentList "--bar-test" -PassThru
  try {
    $h = Wait-Bar $p 9000
    if ($h -eq [IntPtr]::Zero) { throw "bar window not visible for state=$state" }
    $sw = [System.Diagnostics.Stopwatch]::StartNew()
    $wait = if ($state -eq "rec") { 900 } else { 320 }
    Start-Sleep -Milliseconds $wait
    $dpi = [MVShot]::GetDpiForWindow($h)
    $ex = [MVShot]::GetWindowLongPtr($h, -20).ToInt64()
    $file = Join-Path $OutDir ("prod-$state.png")
    $rect = Capture-Window $h $file
    $visibleNow = [MVShot]::IsWindowVisible($h)
    $hidden = $null
    if ($state -eq "ok" -or $state -eq "err") {
      $sw2 = [System.Diagnostics.Stopwatch]::StartNew()
      while ($sw2.ElapsedMilliseconds -lt 6000) {
        if (-not [MVShot]::IsWindowVisible($h)) { $hidden = $sw2.ElapsedMilliseconds; break }
        Start-Sleep -Milliseconds 25
      }
    }
    $results += [pscustomobject]@{
      state = $state
      dpi = $dpi
      exstyle = ("0x{0:X}" -f $ex)
      visible_at_capture = $visibleNow
      hidden_after_ms = $hidden
      rect = $rect
      file = $file
    }
    Write-Output ("{0} dpi={1} ex=0x{2:X} hiddenAfterMs={3}" -f $state, $dpi, $ex, $hidden)
  }
  finally {
    $p.Refresh()
    if (-not $p.HasExited) { $p.Kill(); $p.WaitForExit(3000) | Out-Null }
    Start-Sleep -Milliseconds 400
  }
}

$json = $results | ConvertTo-Json -Depth 5
Set-Content -LiteralPath (Join-Path $OutDir "prod-bar-measurements.json") -Value $json -Encoding UTF8
Write-Output ("saved " + (Join-Path $OutDir "prod-bar-measurements.json"))

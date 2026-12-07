param(
  [string]$ExePath = "D:\AAA\APP\Voicelet\_tmp\verify-stage\voicelet.exe",
  [string]$OutDir = "D:\AAA\APP\Voicelet\docs\evidence\2026-11-23-desktop-overlay-modes\error"
)
$ErrorActionPreference = "Stop"
$ExePath = [System.IO.Path]::GetFullPath($ExePath)
$work = Split-Path $ExePath
New-Item -ItemType Directory -Force -Path $OutDir | Out-Null
Add-Type -AssemblyName System.Drawing
Add-Type @"
using System; using System.Text; using System.Runtime.InteropServices;
public class ErrWin {
  [StructLayout(LayoutKind.Sequential)] public struct RECT { public int L,T,R,B; }
  [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h, out RECT r);
  [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr h);
  [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
  public delegate bool EP(IntPtr h, IntPtr l);
  [DllImport("user32.dll")] public static extern bool EnumWindows(EP cb, IntPtr l);
  [DllImport("user32.dll", CharSet=CharSet.Unicode)] public static extern int GetWindowText(IntPtr h, StringBuilder s, int n);
  [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr h, out uint pid);
  public static IntPtr Find(int pid, string title) {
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
[ErrWin]::SetProcessDPIAware() | Out-Null
$otherMini = @(Get-Process voicelet -ErrorAction SilentlyContinue | Where-Object { $_.Path -ne $ExePath })
if ($otherMini.Count -gt 0) {
  throw "another Voicelet is running ($(($otherMini | ForEach-Object Id) -join ',')); stop it before tests"
}
Get-Process voicelet -ErrorAction SilentlyContinue | Where-Object { $_.Path -eq $ExePath } | Stop-Process -Force
$env:MINIVOCO_BAR_TEST_STATE = "err"
$env:MINIVOCO_BAR_TEST_MSG = "没听清 · 再说一遍"
$env:MINIVOCO_BAR_TEST_DELAY_MS = "1200"
$env:MINIVOCO_BAR_TEST_SECS = "7"
$env:MINIVOCO_BAR_TEST_MIC = "0"
$app = Start-Process -FilePath $ExePath -WorkingDirectory $work -ArgumentList "--bar-test","--overlay-test=preview" -PassThru
$barCount = 0; $streamCount = 0; $bothCount = 0; $shot = $false; $shownAt = $null; $hiddenAt = $null
$sw = [System.Diagnostics.Stopwatch]::StartNew()
while ($sw.ElapsedMilliseconds -lt 8000) {
  Start-Sleep -Milliseconds 40
  $bar = [ErrWin]::Find($app.Id, "Voicelet Status")
  $stream = [ErrWin]::Find($app.Id, "Voicelet Preview")
  $bv = $bar -ne [IntPtr]::Zero -and [ErrWin]::IsWindowVisible($bar)
  $sv = $stream -ne [IntPtr]::Zero -and [ErrWin]::IsWindowVisible($stream)
  if ($bv) { $barCount++ }
  if ($sv) {
    $streamCount++
    if ($null -eq $shownAt) { $shownAt = $sw.ElapsedMilliseconds }
  } elseif ($null -ne $shownAt -and $null -eq $hiddenAt) { $hiddenAt = $sw.ElapsedMilliseconds }
  if ($bv -and $sv) { $bothCount++ }
  if ($sv -and -not $shot) {
    $r = New-Object ErrWin+RECT
    [ErrWin]::GetWindowRect($stream, [ref]$r) | Out-Null
    $x = $r.L - 10; $y = $r.T - 10; $w = ($r.R - $r.L) + 20; $h = ($r.B - $r.T) + 20
    $bmp = New-Object System.Drawing.Bitmap $w, $h
    $g = [System.Drawing.Graphics]::FromImage($bmp)
    $g.CopyFromScreen($x, $y, 0, 0, (New-Object System.Drawing.Size $w, $h)); $g.Dispose()
    $bmp.Save((Join-Path $OutDir "overlay-error-card.png"), [System.Drawing.Imaging.ImageFormat]::Png); $bmp.Dispose()
    $shot = $true
  }
}
$app.Refresh(); if (-not $app.HasExited) { Stop-Process -Id $app.Id -Force }
$result = [pscustomobject]@{
  state = "err"
  barVisibleSamples = $barCount
  streamVisibleSamples = $streamCount
  bothVisibleSamples = $bothCount
  shownAtMs = $shownAt
  hiddenAtMs = $hiddenAt
}
$result | ConvertTo-Json | Set-Content -LiteralPath (Join-Path $OutDir "overlay-error-result.json") -Encoding UTF8
Write-Output ("RESULT bar={0} stream={1} both={2} shown={3} hidden={4}" -f $barCount, $streamCount, $bothCount, $shownAt, $hiddenAt)

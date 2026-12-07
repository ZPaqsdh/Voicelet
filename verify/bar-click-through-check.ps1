param(
  [string]$ExePath = "D:\AAA\APP\Voicelet\_tmp\verify-stage\voicelet.exe",
  [string]$OutDir = "D:\AAA\APP\Voicelet\docs\evidence\2026-11-23-voice-bar-prod",
  [int]$GutterClicks = 20,
  [int]$TestSecs = 14
)
$ErrorActionPreference = "Stop"
$ExePath = [System.IO.Path]::GetFullPath($ExePath)
$work = Split-Path $ExePath
New-Item -ItemType Directory -Force -Path $OutDir | Out-Null
Add-Type -AssemblyName System.Windows.Forms
Add-Type -AssemblyName System.Drawing
Add-Type @"
using System;
using System.Text;
using System.Runtime.InteropServices;
public class MVProbe {
  [StructLayout(LayoutKind.Sequential)] public struct RECT { public int Left, Top, Right, Bottom; }
  [DllImport("user32.dll", CharSet=CharSet.Unicode)] public static extern IntPtr FindWindow(string cls, string title);
  [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr h);
  [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h, out RECT r);
  [DllImport("user32.dll")] public static extern int GetWindowRgnBox(IntPtr h, out RECT r);
  [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
  [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h);
  [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
  [DllImport("user32.dll")] public static extern IntPtr GetWindowLongPtr(IntPtr h, int idx);
  [DllImport("user32.dll")] public static extern uint GetDpiForWindow(IntPtr h);
  [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
  [DllImport("user32.dll")] public static extern void mouse_event(uint flags, uint dx, uint dy, uint data, UIntPtr extra);
  public const uint LEFTDOWN = 0x0002;
  public const uint LEFTUP = 0x0004;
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
  public static void ClickAt(int x, int y) {
    SetCursorPos(x, y);
    System.Threading.Thread.Sleep(25);
    mouse_event(LEFTDOWN, 0, 0, 0, UIntPtr.Zero);
    System.Threading.Thread.Sleep(25);
    mouse_event(LEFTUP, 0, 0, 0, UIntPtr.Zero);
  }
}
"@
[MVProbe]::SetProcessDPIAware() | Out-Null

$existing = @(Get-Process voicelet -ErrorAction SilentlyContinue)
if ($existing.Count -gt 0) {
  throw "another voicelet is running (pid " + (($existing | ForEach-Object Id) -join ",") + "); stop it before click-through test"
}

$results = @()
$logPath = Join-Path $work "data\logs\voicelet.log"

function Wait-Bar($Proc, [int]$TimeoutMs = 9000) {
  $sw = [System.Diagnostics.Stopwatch]::StartNew()
  while ($sw.ElapsedMilliseconds -lt $TimeoutMs) {
    $h = [MVProbe]::FindByTitle([int]$Proc.Id, "Voicelet Status")
    if ($h -ne [IntPtr]::Zero -and [MVProbe]::IsWindowVisible($h)) { return $h }
    Start-Sleep -Milliseconds 40
  }
  return [IntPtr]::Zero
}

function Add-Result([string]$Name, [bool]$Pass, [string]$Detail) {
  $script:results += [pscustomobject]@{ name = $Name; pass = $Pass; detail = $Detail }
  Write-Output ("{0} {1} :: {2}" -f ($(if ($Pass) { "PASS" } else { "FAIL" })), $Name, $Detail)
}

function New-ProbeForm([System.Drawing.Rectangle]$R) {
  $f = New-Object System.Windows.Forms.Form
  $f.Text = "Voicelet Click Probe"
  $f.FormBorderStyle = [System.Windows.Forms.FormBorderStyle]::FixedToolWindow
  $f.StartPosition = [System.Windows.Forms.FormStartPosition]::Manual
  $f.ClientSize = New-Object System.Drawing.Size 520, 220
  $f.BackColor = [System.Drawing.Color]::FromArgb(246, 246, 250)
  $x = [int]($R.Left + $R.Width / 2 - 260)
  $y = [int]($R.Top - 110)
  $f.Location = New-Object System.Drawing.Point $x, $y
  $script:probeClicks = 0
  $f.Add_MouseDown({ $script:probeClicks++ })
  $f.Show()
  [System.Windows.Forms.Application]::DoEvents()
  [MVProbe]::SetForegroundWindow([IntPtr]$f.Handle) | Out-Null
  Start-Sleep -Milliseconds 200
  return $f
}

# ---------- 1. busy: gutters must pass clicks to the probe below ----------
$env:MINIVOCO_BAR_TEST_STATE = "busy"
$env:MINIVOCO_BAR_TEST_MSG = ""
$env:MINIVOCO_BAR_TEST_DELAY_MS = "1500"
$env:MINIVOCO_BAR_TEST_SECS = "$TestSecs"
$p = Start-Process -FilePath $ExePath -WorkingDirectory $work -ArgumentList "--bar-test" -PassThru
$form = $null
try {
  $h = Wait-Bar $p 9000
  if ($h -eq [IntPtr]::Zero) { throw "bar not visible (busy)" }
  Start-Sleep -Milliseconds 450
  $r = New-Object MVProbe+RECT
  [MVProbe]::GetWindowRect($h, [ref]$r) | Out-Null
  $rect = New-Object System.Drawing.Rectangle $r.Left, $r.Top, ($r.Right - $r.Left), ($r.Bottom - $r.Top)
  $dpi = [MVProbe]::GetDpiForWindow($h)
  $ex = [MVProbe]::GetWindowLongPtr($h, -20).ToInt64()
  $form = New-ProbeForm $rect
  [System.Windows.Forms.Application]::DoEvents()
  $fg0 = [MVProbe]::GetForegroundWindow()
  $orig = [System.Windows.Forms.Cursor]::Position
  $half = [int]($rect.Width / 2)
  $cx = $rect.Left + $half
  $cy = $rect.Top + [int]($rect.Height / 2)
  $start = [int]($half * 0.36)
  $end = [int]($half * 0.92)
  $offsets = @()
  for ($i = 0; $i -lt 10; $i++) {
    $offsets += [int]($start + ($end - $start) * $i / 9)
  }
  $points = @()
  foreach ($o in $offsets) { $points += ,@(($cx - $o), $cy) }
  foreach ($o in $offsets) { $points += ,@(($cx + $o), $cy) }
  $points = $points | Select-Object -First $GutterClicks
  foreach ($pt in $points) {
    [MVProbe]::ClickAt([int]$pt[0], [int]$pt[1])
    Start-Sleep -Milliseconds 55
    [System.Windows.Forms.Application]::DoEvents()
  }
  Start-Sleep -Milliseconds 300
  [System.Windows.Forms.Application]::DoEvents()
  [System.Windows.Forms.Cursor]::Position = $orig
  $fg1 = [MVProbe]::GetForegroundWindow()
  $clickCount = [int]$script:probeClicks
  Add-Result "busy-gutter-clicks-pass-through" ($clickCount -eq $points.Count) ("probeClicks=$clickCount/$($points.Count) rect=$($rect.Width)x$($rect.Height) dpi=$dpi")
  Add-Result "busy-foreground-not-stolen" ($fg0 -eq $fg1) ("fg0=$fg0 fg1=$fg1 bar=$h")
  $hasNoActivate = (($ex -band 0x08000000) -ne 0)
  $hasToolWindow = (($ex -band 0x80) -ne 0)
  $hasTopMost = (($ex -band 0x8) -ne 0)
  $rg = New-Object MVProbe+RECT
  $rgnType = [MVProbe]::GetWindowRgnBox($h, [ref]$rg)
  $rgnW = $rg.Right - $rg.Left; $rgnH = $rg.Bottom - $rg.Top
  $expectSide = [int](40 * $dpi / 96)
  Add-Result "busy-exstyle" ($hasNoActivate -and $hasToolWindow -and $hasTopMost) ("ex=0x{0:X} noactivate={1} toolwindow={2} topmost={3}" -f $ex, $hasNoActivate, $hasToolWindow, $hasTopMost)
  Add-Result "busy-region-shrunk" ($rgnType -gt 0 -and [Math]::Abs($rgnW - $expectSide) -le 2 -and [Math]::Abs($rgnH - $expectSide) -le 2) ("rgnType=$rgnType box=$rgnW x $rgnH expect~$expectSide")
}
finally {
  if ($form) { $form.Close(); $form.Dispose() }
  $p.Refresh()
  if (-not $p.HasExited) { $p.Kill(); $p.WaitForExit(3000) | Out-Null }
  Start-Sleep -Milliseconds 500
}

# ---------- 2. rec: capsule center must be clickable and stop recording ----------
$logStart = if (Test-Path $logPath) { (Get-Item $logPath).Length } else { 0 }
$env:MINIVOCO_BAR_TEST_STATE = "rec"
$env:MINIVOCO_BAR_TEST_MSG = "语音条自检"
$env:MINIVOCO_BAR_TEST_DELAY_MS = "1500"
$env:MINIVOCO_BAR_TEST_SECS = "$TestSecs"
$p2 = Start-Process -FilePath $ExePath -WorkingDirectory $work -ArgumentList "--bar-test" -PassThru
$form2 = $null
try {
  $h2 = Wait-Bar $p2 9000
  if ($h2 -eq [IntPtr]::Zero) { throw "bar not visible (rec)" }
  Start-Sleep -Milliseconds 500
  $r2 = New-Object MVProbe+RECT
  [MVProbe]::GetWindowRect($h2, [ref]$r2) | Out-Null
  $rect2 = New-Object System.Drawing.Rectangle $r2.Left, $r2.Top, ($r2.Right - $r2.Left), ($r2.Bottom - $r2.Top)
  $ex2 = [MVProbe]::GetWindowLongPtr($h2, -20).ToInt64()
  $rg2 = New-Object MVProbe+RECT
  $rgnType2 = [MVProbe]::GetWindowRgnBox($h2, [ref]$rg2)
  $rgnW2 = $rg2.Right - $rg2.Left; $rgnH2 = $rg2.Bottom - $rg2.Top
  $form2 = New-ProbeForm $rect2
  [System.Windows.Forms.Application]::DoEvents()
  $fg2a = [MVProbe]::GetForegroundWindow()
  $orig2 = [System.Windows.Forms.Cursor]::Position
  $cx2 = $rect2.Left + [int]($rect2.Width / 2)
  $cy2 = $rect2.Top + [int]($rect2.Height / 2)
  [MVProbe]::ClickAt($cx2, $cy2)
  Start-Sleep -Milliseconds 900
  [System.Windows.Forms.Application]::DoEvents()
  [System.Windows.Forms.Cursor]::Position = $orig2
  $fg2b = [MVProbe]::GetForegroundWindow()
  $tail = if (Test-Path $logPath) {
    $fs = [System.IO.File]::Open($logPath, 'Open', 'Read', 'ReadWrite')
    $fs.Seek($logStart, 'Begin') | Out-Null
    $sr = New-Object System.IO.StreamReader($fs, [System.Text.Encoding]::UTF8)
    $text = $sr.ReadToEnd(); $sr.Close(); $fs.Close(); $text
  } else { "" }
  $sawStop = ($tail -match "barStop|trigger StopRec")
  Add-Result "rec-center-click-stops" ($sawStop -and (($ex2 -band 0x20) -eq 0)) ("sawStop=$sawStop transparent=$((($ex2 -band 0x20) -ne 0))")
  Add-Result "rec-region-full" ($rgnType2 -gt 0 -and $rgnW2 -ge ($rect2.Width - 2) -and $rgnH2 -ge ($rect2.Height - 2)) ("rgnType=$rgnType2 box=$rgnW2 x $rgnH2 window=$($rect2.Width) x $($rect2.Height)")
  Add-Result "rec-foreground-not-stolen" ($fg2a -eq $fg2b) ("fg0=$fg2a fg1=$fg2b bar=$h2")
}
finally {
  if ($form2) { $form2.Close(); $form2.Dispose() }
  $p2.Refresh()
  if (-not $p2.HasExited) { $p2.Kill(); $p2.WaitForExit(3000) | Out-Null }
}

$json = $results | ConvertTo-Json -Depth 5
Set-Content -LiteralPath (Join-Path $OutDir "prod-bar-clickthrough.json") -Value $json -Encoding UTF8
Write-Output ("saved " + (Join-Path $OutDir "prod-bar-clickthrough.json"))
if (($results | Where-Object { -not $_.pass }).Count -gt 0) { exit 1 } else { exit 0 }

param(
  [string]$ExePath = "D:\AAA\APP\Voicelet\_tmp\verify-stage\voicelet.exe",
  [string]$WavPath = "D:\AAA\APP\Voicelet\docs\evidence\录屏实测\2026-12-20-preview-rare-ui-layers\说话音频-合成语音.wav",
  [ValidateSet("preview","none","bar")][string]$Mode = "preview",
  [string]$OutDir = "D:\AAA\APP\Voicelet\docs\evidence\2026-11-23-desktop-overlay-modes\preview"
)
$ErrorActionPreference = "Stop"
$ExePath = [System.IO.Path]::GetFullPath($ExePath)
$WavPath = [System.IO.Path]::GetFullPath($WavPath)
$work = Split-Path $ExePath
$log = Join-Path $work "data\logs\voicelet.log"
New-Item -ItemType Directory -Force -Path $OutDir | Out-Null
Add-Type -AssemblyName System.Drawing
Add-Type -AssemblyName System.Windows.Forms
Add-Type -AssemblyName Microsoft.VisualBasic
Add-Type @"
using System; using System.Text; using System.Runtime.InteropServices;
public class OverlayWin {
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
[OverlayWin]::SetProcessDPIAware() | Out-Null

$otherMini = @(Get-Process voicelet -ErrorAction SilentlyContinue | Where-Object { $_.Path -ne $ExePath })
if ($otherMini.Count -gt 0) {
  throw "another Voicelet is running ($(($otherMini | ForEach-Object Id) -join ',')); stop it before tests"
}
Get-Process voicelet -ErrorAction SilentlyContinue | Where-Object { $_.Path -eq $ExePath } | Stop-Process -Force
Get-Process ffmpeg -ErrorAction SilentlyContinue | Stop-Process -Force
$np = Start-Process notepad.exe -PassThru
Start-Sleep -Seconds 1
[Microsoft.VisualBasic.Interaction]::AppActivate($np.Id) | Out-Null
Start-Sleep -Milliseconds 400

$mp4 = Join-Path $OutDir ("overlay-$Mode-wav.mp4")
$ff = Start-Process -FilePath "ffmpeg" -ArgumentList @(
  "-hide_banner","-loglevel","error","-f","gdigrab","-framerate","30","-draw_mouse","0",
  "-i","desktop","-t","12","-c:v","libx264","-preset","ultrafast","-pix_fmt","yuv420p","-y",$mp4
) -PassThru -WindowStyle Hidden
Start-Sleep -Milliseconds 800
$logStart = if (Test-Path $log) { (Get-Item $log).Length } else { 0 }
$app = Start-Process -FilePath $ExePath -WorkingDirectory $work -ArgumentList "--bar-wav-test=$WavPath","--overlay-test=$Mode" -PassThru

$samples = @()
$barCount = 0; $streamCount = 0; $bothCount = 0; $shot = $false
$sw = [System.Diagnostics.Stopwatch]::StartNew()
$lastBar = $false; $lastStream = $false
while ($sw.ElapsedMilliseconds -lt 11000) {
  Start-Sleep -Milliseconds 40
  $bar = [OverlayWin]::Find($app.Id, "Voicelet Status")
  $stream = [OverlayWin]::Find($app.Id, "Voicelet Preview")
  $bv = $bar -ne [IntPtr]::Zero -and [OverlayWin]::IsWindowVisible($bar)
  $sv = $stream -ne [IntPtr]::Zero -and [OverlayWin]::IsWindowVisible($stream)
  if ($bv) { $barCount++ }
  if ($sv) {
    $streamCount++
    if (-not $shot) {
      $r = New-Object OverlayWin+RECT
      [OverlayWin]::GetWindowRect($stream, [ref]$r) | Out-Null
      $x = $r.L - 10; $y = $r.T - 10; $w = ($r.R - $r.L) + 20; $h = ($r.B - $r.T) + 20
      $bmp = New-Object System.Drawing.Bitmap $w, $h
      $g = [System.Drawing.Graphics]::FromImage($bmp)
      $g.CopyFromScreen($x, $y, 0, 0, (New-Object System.Drawing.Size $w, $h)); $g.Dispose()
      $bmp.Save((Join-Path $OutDir ("overlay-$Mode-card.png")), [System.Drawing.Imaging.ImageFormat]::Png); $bmp.Dispose()
      $shot = $true
    }
  }
  if ($bv -and $sv) { $bothCount++ }
  if ($bv -ne $lastBar -or $sv -ne $lastStream) {
    $samples += [pscustomobject]@{ ms = $sw.ElapsedMilliseconds; bar = $bv; stream = $sv }
    $lastBar = $bv; $lastStream = $sv
  }
}
$app.Refresh()
if (-not $app.HasExited) { Stop-Process -Id $app.Id -Force }
# 等 ffmpeg 自然收尾，避免 mp4 moov 未写完
$ffDeadline = (Get-Date).AddSeconds(16)
while (-not $ff.HasExited -and (Get-Date) -lt $ffDeadline) {
  Start-Sleep -Milliseconds 250
  $ff.Refresh()
}
if (-not $ff.HasExited) { Stop-Process -Id $ff.Id -Force }
Start-Sleep -Milliseconds 300

[Microsoft.VisualBasic.Interaction]::AppActivate($np.Id) | Out-Null
Start-Sleep -Milliseconds 300
[System.Windows.Forms.Clipboard]::Clear()
[System.Windows.Forms.SendKeys]::SendWait("^a^c")
Start-Sleep -Milliseconds 500
$typed = [System.Windows.Forms.Clipboard]::GetText()
Set-Content -LiteralPath (Join-Path $OutDir "overlay-$Mode-typed.txt") -Value $typed -Encoding UTF8

$tailLog = ""
if (Test-Path $log) {
  $fs = [System.IO.File]::Open($log, 'Open', 'Read', 'ReadWrite')
  $fs.Seek($logStart, 'Begin') | Out-Null
  $sr = New-Object System.IO.StreamReader($fs, [System.Text.Encoding]::UTF8)
  $tailLog = $sr.ReadToEnd(); $sr.Close(); $fs.Close()
}
$result = [pscustomobject]@{
  mode = $Mode
  barVisibleSamples = $barCount
  streamVisibleSamples = $streamCount
  bothVisibleSamples = $bothCount
  transitions = $samples
  typed = $typed
  typedLen = ($typed -replace "\s", "").Length
  screenshot = (Join-Path $OutDir ("overlay-$Mode-card.png"))
}
$result | ConvertTo-Json -Depth 5 | Set-Content -LiteralPath (Join-Path $OutDir "overlay-$Mode-result.json") -Encoding UTF8
Set-Content -LiteralPath (Join-Path $OutDir "overlay-$Mode.log.txt") -Value $tailLog -Encoding UTF8
Write-Output ("RESULT mode={0} bar={1} stream={2} both={3} typedLen={4}" -f $Mode, $barCount, $streamCount, $bothCount, $result.typedLen)
Write-Output $tailLog
Stop-Process -Id $np.Id -Force -ErrorAction SilentlyContinue

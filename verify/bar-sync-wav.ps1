param(
  [string]$ExePath = "D:\AAA\APP\Voicelet\_tmp\verify-stage\voicelet.exe",
  [string]$WavPath = "D:\AAA\APP\Voicelet\docs\evidence\录屏实测\2026-12-20-preview-rare-ui-layers\说话音频-合成语音.wav",
  [string]$OutDir = "D:\AAA\APP\Voicelet\docs\evidence\2026-11-23-voice-bar-prod"
)
$ErrorActionPreference = "Stop"
$ExePath = [System.IO.Path]::GetFullPath($ExePath)
$WavPath = [System.IO.Path]::GetFullPath($WavPath)
$work = Split-Path $ExePath
$log = Join-Path $work "data\logs\voicelet.log"
New-Item -ItemType Directory -Force -Path $OutDir | Out-Null
Add-Type -AssemblyName System.Windows.Forms
Add-Type -AssemblyName Microsoft.VisualBasic
Add-Type -AssemblyName UIAutomationClient
Add-Type -AssemblyName UIAutomationTypes
Add-Type @"
using System;
using System.Text;
using System.Runtime.InteropServices;
public class SyncWin {
  [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h);
  [DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr h, int cmd);
  [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
  [DllImport("user32.dll", CharSet=CharSet.Unicode)] public static extern IntPtr FindWindowEx(IntPtr parent, IntPtr after, string cls, string title);
  [DllImport("user32.dll", CharSet=CharSet.Unicode)] public static extern int GetWindowText(IntPtr h, StringBuilder s, int n);
  public static string ReadEdit(IntPtr parent) {
    IntPtr edit = FindWindowEx(parent, IntPtr.Zero, "Edit", null);
    if (edit == IntPtr.Zero) return "";
    var sb = new StringBuilder(8192);
    GetWindowText(edit, sb, 8192);
    return sb.ToString();
  }
  public static string WindowTitle(IntPtr h) {
    var sb = new StringBuilder(512);
    GetWindowText(h, sb, 512);
    return sb.ToString();
  }
}
"@
function Get-NotepadText([IntPtr]$Hwnd) {
  try {
    $root = [System.Windows.Automation.AutomationElement]::FromHandle($Hwnd)
    $cond = New-Object System.Windows.Automation.PropertyCondition(
      [System.Windows.Automation.AutomationElement]::ControlTypeProperty,
      [System.Windows.Automation.ControlType]::Document)
    $doc = $root.FindFirst([System.Windows.Automation.TreeScope]::Descendants, $cond)
    if ($doc) {
      $pat = $doc.GetCurrentPattern([System.Windows.Automation.TextPattern]::Pattern)
      return $pat.DocumentRange.GetText(-1)
    }
  } catch {}
  return ""
}

$env:MINIVOCO_BAR_TEST_DELAY_MS = "2000"
$env:MINIVOCO_BAR_TEST_SECS = "30"
$env:MINIVOCO_BAR_TEST_MIC = "0"

$otherMini = @(Get-Process voicelet -ErrorAction SilentlyContinue | Where-Object { $_.Path -ne $ExePath })
if ($otherMini.Count -gt 0) {
  throw "another Voicelet is running ($(($otherMini | ForEach-Object Id) -join ',')); stop it before tests"
}
Get-Process voicelet -ErrorAction SilentlyContinue | Where-Object { $_.Path -eq $ExePath } | Stop-Process -Force
Get-Process ffmpeg -ErrorAction SilentlyContinue | Stop-Process -Force
$np = Start-Process notepad.exe -PassThru
Start-Sleep -Seconds 1
$np.Refresh()
if ($np.MainWindowHandle -ne 0) {
  [Microsoft.VisualBasic.Interaction]::AppActivate($np.Id) | Out-Null
  [SyncWin]::ShowWindow([IntPtr]$np.MainWindowHandle, 3) | Out-Null
  [SyncWin]::SetForegroundWindow([IntPtr]$np.MainWindowHandle) | Out-Null
}
Start-Sleep -Milliseconds 500
$fg = [SyncWin]::GetForegroundWindow()
Write-Output ("notepad=" + $np.Id + " fg=" + $fg + " notepadHwnd=" + $np.MainWindowHandle)

$mp4 = Join-Path $OutDir "prod-bar-sync-wav.mp4"
$ff = Start-Process -FilePath "ffmpeg" -ArgumentList @(
  "-hide_banner","-loglevel","error","-f","gdigrab","-framerate","30","-draw_mouse","0",
  "-i","desktop","-t","12","-c:v","libx264","-preset","ultrafast","-pix_fmt","yuv420p","-y",$mp4
) -PassThru -WindowStyle Hidden
Start-Sleep -Milliseconds 800
$logStart = if (Test-Path $log) { (Get-Item $log).Length } else { 0 }
$app = Start-Process -FilePath $ExePath -WorkingDirectory $work -ArgumentList ("--bar-wav-test=" + $WavPath) -PassThru
$deadline = (Get-Date).AddSeconds(24)
$done = $false
while ((Get-Date) -lt $deadline) {
  Start-Sleep -Milliseconds 300
  if (Test-Path $log) {
    $tail = Get-Content -LiteralPath $log -Tail 6 -Encoding UTF8
    if ($tail -match "bar-wav-test") { $done = $true; break }
  }
  $app.Refresh()
  if ($app.HasExited) { break }
}
Start-Sleep -Seconds 1
# 等 ffmpeg 自然收尾（moov 必须写完，否则 mp4 损坏）
$ffDeadline = (Get-Date).AddSeconds(16)
while (-not $ff.HasExited -and (Get-Date) -lt $ffDeadline) {
  Start-Sleep -Milliseconds 250
  $ff.Refresh()
}
if (-not $ff.HasExited) { Stop-Process -Id $ff.Id -Force }
Start-Sleep -Milliseconds 400

# 直接读 Notepad 文档文本（UIAutomation + Edit 兜底）
$typed = Get-NotepadText([IntPtr]$np.MainWindowHandle)
if ([string]::IsNullOrEmpty($typed)) { $typed = [SyncWin]::ReadEdit([IntPtr]$np.MainWindowHandle) }
$npTitle = [SyncWin]::WindowTitle([IntPtr]$np.MainWindowHandle)
$fgEnd = [SyncWin]::GetForegroundWindow()
$app.Refresh()
if (-not $app.HasExited) { Stop-Process -Id $app.Id -Force }
Start-Sleep -Milliseconds 300
[Microsoft.VisualBasic.Interaction]::AppActivate($np.Id) | Out-Null
Start-Sleep -Milliseconds 300
[System.Windows.Forms.Clipboard]::Clear()
[System.Windows.Forms.SendKeys]::SendWait("^a^c")
Start-Sleep -Milliseconds 500
$clip = [System.Windows.Forms.Clipboard]::GetText()
Set-Content -LiteralPath (Join-Path $OutDir "prod-sync-wav-clipboard.txt") -Value $clip -Encoding UTF8
Set-Content -LiteralPath (Join-Path $OutDir "prod-sync-wav-typed.txt") -Value $typed -Encoding UTF8
$tailLog = ""
if (Test-Path $log) {
  $fs = [System.IO.File]::Open($log, 'Open', 'Read', 'ReadWrite')
  $fs.Seek($logStart, 'Begin') | Out-Null
  $sr = New-Object System.IO.StreamReader($fs, [System.Text.Encoding]::UTF8)
  $tailLog = $sr.ReadToEnd(); $sr.Close(); $fs.Close()
}
Set-Content -LiteralPath (Join-Path $OutDir "prod-sync-wav.log.txt") -Value $tailLog -Encoding UTF8
Stop-Process -Id $np.Id -Force -ErrorAction SilentlyContinue
Write-Output ("done=" + $done + " typed=[" + $typed + "] clip=[" + $clip + "] fgEnd=" + $fgEnd + " npTitle=[" + $npTitle + "]")
Write-Output "---log---"
Write-Output $tailLog

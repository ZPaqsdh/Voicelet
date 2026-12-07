param(
  [string]$ExePath = "D:\AAA\APP\Voicelet\_tmp\verify-stage\voicelet.exe",
  [string]$OutDir = "D:\AAA\APP\Voicelet\docs\evidence\2026-11-23-voice-bar-prod"
)
$ErrorActionPreference = "Stop"
$ExePath = [System.IO.Path]::GetFullPath($ExePath)
New-Item -ItemType Directory -Force -Path $OutDir | Out-Null
Add-Type -AssemblyName System.Drawing
Add-Type -AssemblyName System.Speech
Add-Type -AssemblyName Microsoft.VisualBasic
Add-Type @"
using System; using System.Text; using System.Runtime.InteropServices;
public class Live {
  [StructLayout(LayoutKind.Sequential)] public struct RECT { public int L,T,R,B; }
  [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h, out RECT r);
  [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
  [DllImport("user32.dll")] public static extern void keybd_event(byte vk, byte scan, uint flags, UIntPtr extra);
  public delegate bool EP(IntPtr h, IntPtr l);
  [DllImport("user32.dll")] public static extern bool EnumWindows(EP cb, IntPtr l);
  [DllImport("user32.dll", CharSet=CharSet.Unicode)] public static extern int GetWindowText(IntPtr h, StringBuilder s, int n);
  [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr h, out uint pid);
}
"@
[Live]::SetProcessDPIAware() | Out-Null

$otherMini = @(Get-Process voicelet -ErrorAction SilentlyContinue | Where-Object { $_.Path -ne $ExePath })
if ($otherMini.Count -gt 0) {
  throw "another Voicelet is running ($(($otherMini | ForEach-Object Id) -join ',')); stop it before tests"
}
Get-Process voicelet -ErrorAction SilentlyContinue | Where-Object { $_.Path -eq $ExePath } | Stop-Process -Force
$np = Start-Process notepad.exe -PassThru
Start-Sleep -Seconds 1
[Microsoft.VisualBasic.Interaction]::AppActivate($np.Id) | Out-Null
Start-Sleep -Milliseconds 400
$app = Start-Process -FilePath $ExePath -WorkingDirectory (Split-Path $ExePath) -ArgumentList "--no-tray" -PassThru
Start-Sleep -Seconds 4
[Microsoft.VisualBasic.Interaction]::AppActivate($np.Id) | Out-Null
Start-Sleep -Milliseconds 400

# Alt down starts rec in hold mode
[Live]::keybd_event(0xA4, 0, 0, [UIntPtr]::Zero)
Start-Sleep -Milliseconds 500
$sp = New-Object System.Speech.Synthesis.SpeechSynthesizer
try { $sp.SelectVoice("Microsoft Huihui Desktop") } catch {}
$sp.Volume = 100
$sp.Rate = 0
$sp.SpeakAsync("一二三四五六七八九十，测试麦克风实时电平。") | Out-Null

for ($i = 0; $i -lt 8; $i++) {
  Start-Sleep -Milliseconds 300
  $script:bar = [IntPtr]::Zero
  [Live]::EnumWindows({
    param($h, $l)
    $q = 0
    [Live]::GetWindowThreadProcessId($h, [ref]$q) | Out-Null
    if ($q -eq $app.Id) {
      $sb = New-Object Text.StringBuilder 128
      [Live]::GetWindowText($h, $sb, 128) | Out-Null
      if ($sb.ToString() -eq "Voicelet Status") { $script:bar = $h }
    }
    return $true
  }, [IntPtr]::Zero) | Out-Null
  $bar = $script:bar
  if ($bar -ne [IntPtr]::Zero) {
    $r = New-Object Live+RECT
    [Live]::GetWindowRect($bar, [ref]$r) | Out-Null
    $x = $r.L - 10; $y = $r.T - 10
    $w = ($r.R - $r.L) + 20; $h2 = ($r.B - $r.T) + 20
    $bmp = New-Object System.Drawing.Bitmap $w, $h2
    $g = [System.Drawing.Graphics]::FromImage($bmp)
    $g.CopyFromScreen($x, $y, 0, 0, (New-Object System.Drawing.Size $w, $h2))
    $g.Dispose()
    $bmp.Save((Join-Path $OutDir ("prod-rec-live-$i.png")), [System.Drawing.Imaging.ImageFormat]::Png)
    $bmp.Dispose()
  }
}

[Live]::keybd_event(0xA4, 0, 2, [UIntPtr]::Zero)
Start-Sleep -Seconds 1
$sp.Dispose()
$app.Refresh()
if (-not $app.HasExited) { Stop-Process -Id $app.Id -Force }
Stop-Process -Id $np.Id -Force -ErrorAction SilentlyContinue
Write-Output "live rec shots done"

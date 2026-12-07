$ErrorActionPreference = "Stop"
Add-Type @"
using System;
using System.Text;
using System.Runtime.InteropServices;
public class VoiceletWin {
  public delegate bool EnumProc(IntPtr h, IntPtr l);
  [DllImport("user32.dll")] public static extern bool EnumWindows(EnumProc cb, IntPtr l);
  [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr h, out uint pid);
  [DllImport("user32.dll", CharSet=CharSet.Unicode)] public static extern int GetWindowText(IntPtr h, StringBuilder s, int n);
  [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr h);
  [DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr h, int cmd);
  [DllImport("user32.dll")] public static extern IntPtr GetWindowLongPtr(IntPtr h, int idx);
  [DllImport("user32.dll")] public static extern IntPtr GetClassLongPtr(IntPtr h, int idx);
  [DllImport("user32.dll")] public static extern IntPtr SendMessage(IntPtr h, uint msg, IntPtr w, IntPtr l);
}
"@
$proc = Get-Process voicelet -ErrorAction Stop | Select-Object -First 1
$script:found = [IntPtr]::Zero
[VoiceletWin]::EnumWindows({ param($h,$l)
  $p=0; [VoiceletWin]::GetWindowThreadProcessId($h,[ref]$p) | Out-Null
  if ($p -eq $proc.Id) {
    $t=New-Object Text.StringBuilder 256; [VoiceletWin]::GetWindowText($h,$t,256) | Out-Null
    if ($t.ToString() -eq "Voicelet") { $script:found = $h; return $false }
  }
  return $true
}, [IntPtr]::Zero) | Out-Null
$h = $script:found
if ($h -eq [IntPtr]::Zero) { throw "Voicelet main window not found" }
$wasVisible = [VoiceletWin]::IsWindowVisible($h)
if (-not $wasVisible) {
  [VoiceletWin]::ShowWindow($h, 5) | Out-Null
  Start-Sleep -Milliseconds 250
}
$visible = [VoiceletWin]::IsWindowVisible($h)
$ex = [VoiceletWin]::GetWindowLongPtr($h, -20).ToInt64()
$big = [VoiceletWin]::SendMessage($h, 0x007F, [IntPtr]1, [IntPtr]::Zero)
$small = [VoiceletWin]::SendMessage($h, 0x007F, [IntPtr]0, [IntPtr]::Zero)
$clsBig = [VoiceletWin]::GetClassLongPtr($h, -14)
$clsSmall = [VoiceletWin]::GetClassLongPtr($h, -34)
$tool = (($ex -band 0x80) -ne 0)
$app = (($ex -band 0x40000) -ne 0)
$hasIcon = ($big -ne [IntPtr]::Zero) -or ($small -ne [IntPtr]::Zero) -or ($clsBig -ne [IntPtr]::Zero) -or ($clsSmall -ne [IntPtr]::Zero)
$altTab = $visible -and -not $tool
Write-Output ("window=0x{0:X} wasVisible={1} visible={2} icon={3} toolwindow={4} appwindow={5} altTab={6}" -f $h.ToInt64(), $wasVisible, $visible, $hasIcon, $tool, $app, $altTab)
if (-not $wasVisible) { [VoiceletWin]::ShowWindow($h, 0) | Out-Null }
if (-not ($visible -and $hasIcon -and $altTab)) { exit 1 } else { exit 0 }

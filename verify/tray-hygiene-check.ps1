param(
  [string]$OutFile = ""
)
$ErrorActionPreference = "Stop"
Add-Type @"
using System;
using System.Text;
using System.Collections.Generic;
using System.Runtime.InteropServices;
public class TrayHygiene {
  [DllImport("user32.dll", CharSet=CharSet.Unicode)] public static extern IntPtr FindWindow(string cls, string title);
  [DllImport("user32.dll", CharSet=CharSet.Unicode)] public static extern IntPtr FindWindowEx(IntPtr parent, IntPtr after, string cls, string title);
  [DllImport("user32.dll")] public static extern IntPtr SendMessage(IntPtr h, uint msg, IntPtr w, IntPtr l);
  [DllImport("user32.dll")] public static extern bool EnumWindows(EP cb, IntPtr l);
  [DllImport("user32.dll")] public static extern bool EnumChildWindows(IntPtr p, EP cb, IntPtr l);
  [DllImport("user32.dll", CharSet=CharSet.Unicode)] public static extern int GetWindowText(IntPtr h, StringBuilder s, int n);
  [DllImport("user32.dll", CharSet=CharSet.Unicode)] public static extern int GetClassName(IntPtr h, StringBuilder s, int n);
  [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr h, out uint pid);
  [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr h);
  [DllImport("user32.dll")] public static extern IntPtr GetWindowLongPtr(IntPtr h, int idx);
  public delegate bool EP(IntPtr h, IntPtr l);
  public const uint TB_BUTTONCOUNT = 0x0418;
  public static int CountToolbar(IntPtr h) { return h == IntPtr.Zero ? -1 : (int)SendMessage(h, TB_BUTTONCOUNT, IntPtr.Zero, IntPtr.Zero); }
  public static string Info(IntPtr h) {
    var c = new StringBuilder(256); GetClassName(h, c, 256);
    var t = new StringBuilder(256); GetWindowText(h, t, 256);
    uint p; GetWindowThreadProcessId(h, out p);
    long ex = GetWindowLongPtr(h, -20).ToInt64();
    return h + "|" + p + "|" + c + "|" + t + "|" + (IsWindowVisible(h) ? 1 : 0) + "|0x" + ex.ToString("X");
  }
  public static string[] WindowsOf(uint pid) {
    var list = new List<string>();
    EnumWindows(delegate(IntPtr h, IntPtr l) {
      uint p; GetWindowThreadProcessId(h, out p);
      if (p == pid) list.Add(Info(h));
      return true;
    }, IntPtr.Zero);
    return list.ToArray();
  }
  public static IntPtr FindChildClass(IntPtr parent, string cls) {
    return FindWindowEx(parent, IntPtr.Zero, cls, null);
  }
}
"@

$overflow = [TrayHygiene]::FindWindow("NotifyIconOverflowWindow", $null)
$overflowToolbar = if ($overflow -ne [IntPtr]::Zero) { [TrayHygiene]::FindChildClass($overflow, "ToolbarWindow32") } else { [IntPtr]::Zero }
$shell = [TrayHygiene]::FindWindow("Shell_TrayWnd", $null)
$trayNotify = if ($shell -ne [IntPtr]::Zero) { [TrayHygiene]::FindChildClass($shell, "TrayNotifyWnd") } else { [IntPtr]::Zero }
$sysPager = if ($trayNotify -ne [IntPtr]::Zero) { [TrayHygiene]::FindChildClass($trayNotify, "SysPager") } else { [IntPtr]::Zero }
$normalToolbar = if ($sysPager -ne [IntPtr]::Zero) { [TrayHygiene]::FindChildClass($sysPager, "ToolbarWindow32") } else { [IntPtr]::Zero }

$procs = @()
foreach ($p in @(Get-Process voicelet -ErrorAction SilentlyContinue | Sort-Object Id)) {
  $wins = @([TrayHygiene]::WindowsOf([uint32]$p.Id))
  $procs += [pscustomobject]@{
    pid = $p.Id
    path = $p.Path
    title = $p.MainWindowTitle
    windows = $wins
  }
}

$out = [pscustomobject]@{
  time = (Get-Date).ToString("s")
  voiceletProcessCount = $procs.Count
  processes = $procs
  normalTrayButtons = [TrayHygiene]::CountToolbar($normalToolbar)
  overflowButtons = [TrayHygiene]::CountToolbar($overflowToolbar)
  overflowHandle = "$overflow"
  overflowToolbarHandle = "$overflowToolbar"
  shellHandle = "$shell"
}
$json = $out | ConvertTo-Json -Depth 6
if ($OutFile) {
  New-Item -ItemType Directory -Force -Path (Split-Path $OutFile) | Out-Null
  Set-Content -LiteralPath $OutFile -Value $json -Encoding UTF8
}
Write-Output $json

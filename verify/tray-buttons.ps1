param(
  [string]$OutFile = "D:\AAA\APP\Voicelet\docs\evidence\2026-11-23-bar-ux\regression\tray-buttons.json"
)
$ErrorActionPreference = "Stop"
Add-Type @"
using System;
using System.Text;
using System.Collections.Generic;
using System.Runtime.InteropServices;
public class TrayButtons {
  [DllImport("user32.dll", CharSet=CharSet.Unicode)] public static extern IntPtr FindWindow(string cls, string title);
  [DllImport("user32.dll", CharSet=CharSet.Unicode)] public static extern IntPtr FindWindowEx(IntPtr parent, IntPtr after, string cls, string title);
  [DllImport("user32.dll")] public static extern IntPtr SendMessage(IntPtr h, uint msg, IntPtr w, IntPtr l);
  [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr h, out uint pid);
  [DllImport("kernel32.dll")] public static extern IntPtr OpenProcess(uint access, bool inherit, uint pid);
  [DllImport("kernel32.dll")] public static extern IntPtr VirtualAllocEx(IntPtr h, IntPtr addr, IntPtr size, uint type, uint protect);
  [DllImport("kernel32.dll")] public static extern bool VirtualFreeEx(IntPtr h, IntPtr addr, IntPtr size, uint type);
  [DllImport("kernel32.dll")] public static extern bool ReadProcessMemory(IntPtr h, IntPtr addr, byte[] buf, IntPtr size, out IntPtr read);
  [DllImport("kernel32.dll")] public static extern bool CloseHandle(IntPtr h);
  public const uint TB_BUTTONCOUNT = 0x0418;
  public const uint TB_GETBUTTON = 0x0417;
  public const uint TB_GETBUTTONTEXTW = 0x044B;
  public static IntPtr Child(IntPtr parent, string cls) { return FindWindowEx(parent, IntPtr.Zero, cls, null); }

  public static string[] Info(IntPtr toolbar) {
    var list = new List<string>();
    if (toolbar == IntPtr.Zero) return new string[] { "NO_TOOLBAR" };
    uint expid; GetWindowThreadProcessId(toolbar, out expid);
    IntPtr proc = OpenProcess(0x0438, false, expid);
    if (proc == IntPtr.Zero) return new string[] { "OPEN_FAIL" };
    IntPtr remote = VirtualAllocEx(proc, IntPtr.Zero, (IntPtr)2048, 0x3000, 0x04);
    if (remote == IntPtr.Zero) { CloseHandle(proc); return new string[] { "ALLOC_FAIL" }; }
    int n = (int)SendMessage(toolbar, TB_BUTTONCOUNT, IntPtr.Zero, IntPtr.Zero);
    for (int i = 0; i < n; i++) {
      IntPtr ok = SendMessage(toolbar, TB_GETBUTTON, (IntPtr)i, remote);
      string text = "";
      IntPtr len = SendMessage(toolbar, TB_GETBUTTONTEXTW, (IntPtr)i, IntPtr.Add(remote, 1024));
      if (len.ToInt64() > 0 && len.ToInt64() < 400) {
        byte[] tb = new byte[800];
        IntPtr rd;
        if (ReadProcessMemory(proc, IntPtr.Add(remote, 1024), tb, (IntPtr)800, out rd)) {
          text = Encoding.Unicode.GetString(tb, 0, (int)Math.Min(len.ToInt64() * 2, 800)).TrimEnd('\0');
        }
      }
      long hwnd = 0; uint pid = 0; string pname = "";
      byte[] buf = new byte[32];
      IntPtr read;
      if (ReadProcessMemory(proc, remote, buf, (IntPtr)32, out read)) {
        long data = BitConverter.ToInt64(buf, 16);
        if (data != 0) {
          byte[] hb = new byte[8];
          if (ReadProcessMemory(proc, new IntPtr(data), hb, (IntPtr)8, out read)) {
            hwnd = BitConverter.ToInt64(hb, 0);
            if (hwnd != 0) {
              GetWindowThreadProcessId(new IntPtr(hwnd), out pid);
              if (pid != 0) {
                try { pname = System.Diagnostics.Process.GetProcessById((int)pid).ProcessName; } catch { pname = "DEAD"; }
              }
            }
          }
        }
      }
      list.Add(i + "|" + text.Replace("\r", " ").Replace("\n", " ") + "|hwnd=" + hwnd + "|pid=" + pid + "|proc=" + pname);
    }
    VirtualFreeEx(proc, remote, IntPtr.Zero, 0x8000);
    CloseHandle(proc);
    return list.ToArray();
  }
}
"@
$overflow = [TrayButtons]::FindWindow("NotifyIconOverflowWindow", $null)
$overflowToolbar = if ($overflow -ne [IntPtr]::Zero) { [TrayButtons]::Child($overflow, "ToolbarWindow32") } else { [IntPtr]::Zero }
$shell = [TrayButtons]::FindWindow("Shell_TrayWnd", $null)
$trayNotify = if ($shell -ne [IntPtr]::Zero) { [TrayButtons]::Child($shell, "TrayNotifyWnd") } else { [IntPtr]::Zero }
$sysPager = if ($trayNotify -ne [IntPtr]::Zero) { [TrayButtons]::Child($trayNotify, "SysPager") } else { [IntPtr]::Zero }
$normalToolbar = if ($sysPager -ne [IntPtr]::Zero) { [TrayButtons]::Child($sysPager, "ToolbarWindow32") } else { [IntPtr]::Zero }
$out = [pscustomobject]@{
  time = (Get-Date).ToString("s")
  normalHandle = "$normalToolbar"
  overflowHandle = "$overflowToolbar"
  normal = @([TrayButtons]::Info($normalToolbar))
  overflow = @([TrayButtons]::Info($overflowToolbar))
}
$json = $out | ConvertTo-Json -Depth 4
New-Item -ItemType Directory -Force -Path (Split-Path $OutFile) | Out-Null
Set-Content -LiteralPath $OutFile -Value $json -Encoding UTF8
Write-Output $json

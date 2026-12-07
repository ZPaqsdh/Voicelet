param(
  [int]$Index = -1,
  [string]$Match = "Voicelet"
)
$ErrorActionPreference = "Stop"
Add-Type @"
using System;
using System.Text;
using System.Collections.Generic;
using System.Runtime.InteropServices;
public class TrayDel {
  public delegate bool EP(IntPtr h, IntPtr l);
  [DllImport("user32.dll", CharSet=CharSet.Unicode)] public static extern IntPtr FindWindow(string cls, string title);
  [DllImport("user32.dll")] public static extern bool EnumChildWindows(IntPtr p, EP cb, IntPtr l);
  [DllImport("user32.dll", CharSet=CharSet.Unicode)] public static extern int GetClassName(IntPtr h, StringBuilder s, int n);
  [DllImport("user32.dll")] public static extern IntPtr SendMessage(IntPtr h, uint msg, IntPtr w, IntPtr l);
  public const uint TB_DELETEBUTTON = 0x0416;
  public const uint TB_BUTTONCOUNT = 0x0418;
  public static IntPtr FindToolbar(IntPtr parent) {
    IntPtr found = IntPtr.Zero;
    EnumChildWindows(parent, delegate(IntPtr h, IntPtr l) {
      var sb = new StringBuilder(256); GetClassName(h, sb, 256);
      if (sb.ToString() == "ToolbarWindow32") { found = h; return false; }
      return true;
    }, IntPtr.Zero);
    return found;
  }
  public static int Count(IntPtr h) { return h == IntPtr.Zero ? -1 : (int)SendMessage(h, TB_BUTTONCOUNT, IntPtr.Zero, IntPtr.Zero); }
  public static bool Delete(IntPtr h, int i) { return SendMessage(h, TB_DELETEBUTTON, (IntPtr)i, IntPtr.Zero) != IntPtr.Zero; }
}
"@
if ($Index -lt 0) { throw "index required (use tray-buttons.ps1 to locate ghost)" }
$overflow = [TrayDel]::FindWindow("NotifyIconOverflowWindow", $null)
if ($overflow -eq [IntPtr]::Zero) { throw "overflow window not found" }
$toolbar = [TrayDel]::FindToolbar($overflow)
if ($toolbar -eq [IntPtr]::Zero) { throw "overflow toolbar not found" }
$before = [TrayDel]::Count($toolbar)
if ($Index -ge $before) { throw "index $Index out of range (count=$before)" }
$ok = [TrayDel]::Delete($toolbar, $Index)
Start-Sleep -Milliseconds 300
$after = [TrayDel]::Count($toolbar)
Write-Output ("delete index=$Index ok=$ok before=$before after=$after match=$Match toolbar=$toolbar")
if (-not $ok) { exit 1 }

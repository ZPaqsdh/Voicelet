param([int]$ProcessId = 0)
$ErrorActionPreference = 'Stop'

# BUG-035 regression loop: the main WRY_WEBVIEW child must match the main
# window client size. Before the fix this printed FAIL with webview=72x72
# (the orb window size leaking into the main webview via WindowEvent::Resized).

Add-Type -TypeDefinition @'
using System;
using System.Collections.Generic;
using System.Runtime.InteropServices;
using System.Text;
public class UiSizeCheck {
  [DllImport("user32.dll")] static extern bool EnumWindows(EnumProc cb, IntPtr l);
  [DllImport("user32.dll")] static extern bool EnumChildWindows(IntPtr h, EnumProc cb, IntPtr l);
  delegate bool EnumProc(IntPtr h, IntPtr l);
  [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr h, out uint pid);
  [DllImport("user32.dll", CharSet=CharSet.Unicode)] static extern int GetWindowText(IntPtr h, StringBuilder s, int n);
  [DllImport("user32.dll", CharSet=CharSet.Unicode)] static extern int GetClassName(IntPtr h, StringBuilder s, int n);
  [DllImport("user32.dll")] static extern bool GetClientRect(IntPtr h, out RECT r);
  [DllImport("user32.dll")] static extern bool GetWindowRect(IntPtr h, out RECT r);
  struct RECT { public int L, T, R, B; }

  public static string Run(uint targetPid) {
    IntPtr main = IntPtr.Zero;
    EnumWindows(delegate(IntPtr h, IntPtr l) {
      uint p; GetWindowThreadProcessId(h, out p);
      if (targetPid != 0 && p != targetPid) return true;
      var t = new StringBuilder(256); GetWindowText(h, t, 256);
      if (t.ToString() == "Voicelet") { main = h; return false; }
      return true;
    }, IntPtr.Zero);
    if (main == IntPtr.Zero) return "FAIL | main window not found";

    uint pid; GetWindowThreadProcessId(main, out pid);
    RECT c; GetClientRect(main, out c);
    int cw = c.R - c.L, ch = c.B - c.T;

    var found = new List<string>();
    EnumChildWindows(main, delegate(IntPtr h, IntPtr l) {
      var cn = new StringBuilder(256); GetClassName(h, cn, 256);
      if (cn.ToString() == "WRY_WEBVIEW") {
        RECT r; GetWindowRect(h, out r);
        found.Add((r.R - r.L) + "x" + (r.B - r.T));
      }
      return true;
    }, IntPtr.Zero);

    string expect = cw + "x" + ch;
    bool ok = found.Count > 0 && found.TrueForAll(x => x == expect);
    return (ok ? "PASS" : "FAIL") + " | pid=" + pid + " hwnd=" + main +
      " client=" + expect + " webview=" + (found.Count == 0 ? "none" : string.Join(",", found.ToArray()));
  }
}
'@

$procId = if ($ProcessId -ne 0) { $ProcessId } else { (Get-Process voicelet -ErrorAction SilentlyContinue | Select-Object -First 1).Id }
if (-not $procId) { Write-Output "FAIL | voicelet not running"; exit 1 }

$line = [UiSizeCheck]::Run([uint32]$procId)
Write-Output $line
if ($line.StartsWith("PASS")) { exit 0 } else { exit 1 }

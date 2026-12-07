$ErrorActionPreference = 'Stop'

# BUG-036 regression loop: the floating orb window must be frameless.
# Before the fix the orb window kept WS_CAPTION + WS_EX_WINDOWEDGE, so DWM
# composited an opaque white 72x72 square behind the circular ball.
# Expected: PASS | size=72x72 style=0x16000000 ex=0x08040018

Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;
using System.Text;
public class OrbFrameCheck {
  [DllImport("user32.dll")] static extern bool EnumWindows(EnumProc cb, IntPtr l);
  delegate bool EnumProc(IntPtr h, IntPtr l);
  [DllImport("user32.dll", CharSet=CharSet.Unicode)] static extern int GetWindowText(IntPtr h, StringBuilder s, int n);
  [DllImport("user32.dll")] static extern bool GetWindowRect(IntPtr h, out RECT r);
  [DllImport("user32.dll")] static extern IntPtr GetWindowLongPtrW(IntPtr h, int i);
  public struct RECT { public int L, T, R, B; }

  public static string Run() {
    IntPtr found = IntPtr.Zero;
    EnumWindows(delegate(IntPtr h, IntPtr l) {
      var t = new StringBuilder(256); GetWindowText(h, t, 256);
      if (t.ToString() == "Voicelet Orb") { found = h; return false; }
      return true;
    }, IntPtr.Zero);
    if (found == IntPtr.Zero) return "FAIL | orb window not found";

    RECT r; GetWindowRect(found, out r);
    long style = GetWindowLongPtrW(found, -16).ToInt64();
    long ex = GetWindowLongPtrW(found, -20).ToInt64();
    bool ok = (r.R - r.L) == 72 && (r.B - r.T) == 72
      && (style & 0x00C00000L) == 0   // WS_CAPTION / WS_BORDER / WS_DLGFRAME
      && (ex & 0x00000300L) == 0;     // WS_EX_WINDOWEDGE / WS_EX_CLIENTEDGE
    return (ok ? "PASS" : "FAIL") + string.Format(
      " | hwnd={0} size={1}x{2} style=0x{3:X8} ex=0x{4:X8}",
      found, r.R - r.L, r.B - r.T, style, ex);
  }
}
'@

$line = [OrbFrameCheck]::Run()
Write-Output $line
if ($line.StartsWith("PASS")) { exit 0 } else { exit 1 }

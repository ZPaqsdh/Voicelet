$ErrorActionPreference = 'Stop'

# BUG-037 regression loop: simulate winit re-applying WS_OVERLAPPEDWINDOW
# (which it does on every show/minimize/maximize/DPI change). The
# WM_STYLECHANGING guard inside the app must refuse the frame bits, so the
# window stays frameless. Before the guard the style flips to 0x16CF0000.

Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;
using System.Text;
public class FramelessGuardCheck {
  [DllImport("user32.dll")] static extern bool EnumWindows(EnumProc cb, IntPtr l);
  delegate bool EnumProc(IntPtr h, IntPtr l);
  [DllImport("user32.dll", CharSet=CharSet.Unicode)] static extern int GetWindowText(IntPtr h, StringBuilder s, int n);
  [DllImport("user32.dll")] static extern IntPtr GetWindowLongPtrW(IntPtr h, int i);
  [DllImport("user32.dll")] static extern IntPtr SetWindowLongPtrW(IntPtr h, int i, IntPtr v);
  [DllImport("user32.dll")] static extern bool SetWindowPos(IntPtr h, IntPtr a, int x, int y, int w, int ht, uint f);

  const long CAPTION = 0x00C00000L;
  const long OVERLAPPED = 0x00CF0000L;
  const long EX_EDGE = 0x00000300L;
  const long ORB_EX = 0x08000080L; // NOACTIVATE | TOOLWINDOW

  public static IntPtr Find(string title) {
    IntPtr found = IntPtr.Zero;
    EnumWindows(delegate(IntPtr h, IntPtr l) {
      var t = new StringBuilder(256); GetWindowText(h, t, 256);
      if (t.ToString() == title) { found = h; return false; }
      return true;
    }, IntPtr.Zero);
    return found;
  }

  public static string Check(string title, bool orb) {
    IntPtr h = Find(title);
    if (h == IntPtr.Zero) return "FAIL | " + title + " not found";
    long st0 = GetWindowLongPtrW(h, -16).ToInt64();
    long ex0 = GetWindowLongPtrW(h, -20).ToInt64();

    // same full style winit's to_window_styles() would apply, keeping the
    // window's own visible/clip bits so the probe doesn't flicker the UI
    SetWindowLongPtrW(h, -16, new IntPtr(st0 | OVERLAPPED));
    SetWindowLongPtrW(h, -20, new IntPtr(ex0 | EX_EDGE));
    SetWindowPos(h, IntPtr.Zero, 0, 0, 0, 0, 0x0020 | 0x0001 | 0x0002 | 0x0004 | 0x0010);
    System.Threading.Thread.Sleep(150);

    long st1 = GetWindowLongPtrW(h, -16).ToInt64();
    long ex1 = GetWindowLongPtrW(h, -20).ToInt64();
    bool ok = (st1 & CAPTION) == 0 && (ex1 & EX_EDGE) == 0;
    if (orb) ok = ok && (ex1 & ORB_EX) == ORB_EX;

    // restore the pre-test styles if the guard refused nothing
    SetWindowLongPtrW(h, -16, new IntPtr(st0));
    SetWindowLongPtrW(h, -20, new IntPtr(ex0));
    SetWindowPos(h, IntPtr.Zero, 0, 0, 0, 0, 0x0020 | 0x0001 | 0x0002 | 0x0004 | 0x0010);

    return (ok ? "PASS" : "FAIL") + string.Format(
      " | {0} style=0x{1:X8} ex=0x{2:X8}", title, st1, ex1);
  }
}
'@

$mainLine = [FramelessGuardCheck]::Check("Voicelet", $false)
$orbLine = [FramelessGuardCheck]::Check("Voicelet Orb", $true)
Write-Output $mainLine
Write-Output $orbLine
if ($mainLine.StartsWith("PASS") -and $orbLine.StartsWith("PASS")) { exit 0 } else { exit 1 }

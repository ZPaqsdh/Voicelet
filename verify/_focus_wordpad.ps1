Add-Type -AssemblyName System.Windows.Forms
Add-Type -AssemblyName Microsoft.VisualBasic
Add-Type @"
using System; using System.Runtime.InteropServices; using System.Text;
public class WP {
 [StructLayout(LayoutKind.Sequential)] public struct RECT { public int l,t,r,b; }
 [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h, out RECT r);
 [DllImport("user32.dll")] public static extern bool SetCursorPos(int x,int y);
 [DllImport("user32.dll")] public static extern void mouse_event(uint f,uint dx,uint dy,uint d,UIntPtr e);
 [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
 [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr h, IntPtr p);
 public static void Click(IntPtr h){ RECT r; GetWindowRect(h,out r); int x=(r.l+r.r)/2, y=r.t+220; SetCursorPos(x,y); mouse_event(2,0,0,0,UIntPtr.Zero); mouse_event(4,0,0,0,UIntPtr.Zero); }
}
"@
$wp=Start-Process "C:\Program Files\Windows NT\Accessories\wordpad.exe" -PassThru; Start-Sleep -Seconds 2; $wp.Refresh(); [Microsoft.VisualBasic.Interaction]::AppActivate($wp.Id) | Out-Null; Start-Sleep -Milliseconds 500
[WP]::Click($wp.MainWindowHandle); Start-Sleep -Milliseconds 400
Write-Output ("fg="+[WP]::GetForegroundWindow()+" wp="+$wp.MainWindowHandle)
Stop-Process -Id $wp.Id -Force

Add-Type -AssemblyName System.Windows.Forms
Add-Type -AssemblyName Microsoft.VisualBasic
Add-Type @"
using System; using System.Text; using System.Runtime.InteropServices;
public class PV {
 [DllImport("user32.dll", CharSet=CharSet.Unicode)] public static extern IntPtr FindWindowEx(IntPtr p, IntPtr a, string c, string t);
 [DllImport("user32.dll", CharSet=CharSet.Unicode)] public static extern IntPtr SendMessage(IntPtr h, uint m, IntPtr w, IntPtr l);
 [DllImport("user32.dll", CharSet=CharSet.Unicode)] public static extern int GetWindowText(IntPtr h, StringBuilder s, int n);
 [DllImport("user32.dll", CharSet=CharSet.Unicode)] public static extern int GetClassName(IntPtr h, StringBuilder s, int n);
}
"@
$np=Start-Process notepad.exe -PassThru; Start-Sleep -Seconds 1; $np.Refresh(); [Microsoft.VisualBasic.Interaction]::AppActivate($np.Id) | Out-Null; Start-Sleep -Milliseconds 400
$edit=[PV]::FindWindowEx($np.MainWindowHandle,[IntPtr]::Zero,"Edit",$null)
$cls=New-Object System.Text.StringBuilder 128; [PV]::GetClassName($np.MainWindowHandle,$cls,128)|Out-Null
Write-Output ("hwnd="+$np.MainWindowHandle+" class="+$cls+" edit="+$edit)
[System.Windows.Forms.Clipboard]::SetText("HELLO123")
$r=[PV]::SendMessage($edit,0x0302,[IntPtr]::Zero,[IntPtr]::Zero)
Start-Sleep -Milliseconds 300
$sb=New-Object System.Text.StringBuilder 8192; [PV]::GetWindowText($edit,$sb,8192)|Out-Null
Write-Output ("wm_paste_ret="+$r+" edit_text="+$sb.ToString())
Stop-Process -Id $np.Id -Force

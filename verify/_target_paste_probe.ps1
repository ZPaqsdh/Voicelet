Add-Type -AssemblyName System.Windows.Forms
Add-Type -AssemblyName Microsoft.VisualBasic
Add-Type @"
using System; using System.Text; using System.Runtime.InteropServices;
public class TP {
 [DllImport("user32.dll", CharSet=CharSet.Unicode)] public static extern IntPtr FindWindow(string c,string t);
 [DllImport("user32.dll", CharSet=CharSet.Unicode)] public static extern IntPtr FindWindowEx(IntPtr p,IntPtr a,string c,string t);
 [DllImport("user32.dll")] public static extern IntPtr SendMessage(IntPtr h,uint m,IntPtr w,IntPtr l);
 [DllImport("user32.dll", CharSet=CharSet.Unicode)] public static extern int GetWindowText(IntPtr h,StringBuilder s,int n);
 [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h);
}
"@
$h=[TP]::FindWindow($null,"Voicelet Target"); Write-Output ("form="+$h)
[TP]::SetForegroundWindow($h)|Out-Null; Start-Sleep -Milliseconds 300
$e=[TP]::FindWindowEx($h,[IntPtr]::Zero,"Edit",$null); Write-Output ("edit="+$e)
[System.Windows.Forms.Clipboard]::SetText("HELLO123")
$r=[TP]::SendMessage($e,0x0302,[IntPtr]::Zero,[IntPtr]::Zero)
Start-Sleep -Milliseconds 300
$sb=New-Object System.Text.StringBuilder 8192; [TP]::GetWindowText($e,$sb,8192)|Out-Null
Write-Output ("ret="+$r+" text="+$sb.ToString())

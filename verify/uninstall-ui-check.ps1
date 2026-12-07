param(
  [ValidateSet("keep","delete")][string]$Mode = "keep",
  [string]$Root = "D:\AAA\APP\Voicelet\_tmp\uninstall-ui-check"
)
$ErrorActionPreference = "Stop"
$repo = Split-Path $PSScriptRoot -Parent
Set-Location $repo
Add-Type @"
using System;
using System.Runtime.InteropServices;
public class VoiceletDlg {
  [DllImport("user32.dll", CharSet = CharSet.Unicode)]
  public static extern IntPtr FindWindow(string cls, string title);
  [DllImport("user32.dll")]
  public static extern IntPtr SendMessage(IntPtr h, uint msg, IntPtr w, IntPtr l);
}
"@
if (Test-Path $Root) { Remove-Item $Root -Recurse -Force }
$program = Join-Path $Root "program"
$data = Join-Path $Root "data"
& "$repo\target\release\voicelet-setup.exe" "--install-silent" "--payload=$repo\app" "--path=$program" "--data=$data" "--no-desktop" "--no-startmenu" "--uninstaller=$repo\target\release\voicelet-uninstall.exe" | Out-Null
if (-not (Test-Path (Join-Path $program "uninstall.exe"))) { throw "install failed" }
$exe = Join-Path $program "uninstall.exe"
$proc = Start-Process -FilePath $exe -PassThru
$ok1 = $false; $ok2 = $false
for ($i = 0; $i -lt 80; $i++) {
  $h = [VoiceletDlg]::FindWindow("#32770", "Voicelet 卸载")
  if ($h -ne [IntPtr]::Zero) {
    [VoiceletDlg]::SendMessage($h, 0x0111, [IntPtr]6, [IntPtr]::Zero) | Out-Null
    $ok1 = $true
    break
  }
  Start-Sleep -Milliseconds 100
}
Start-Sleep -Milliseconds 300
for ($i = 0; $i -lt 80; $i++) {
  $h = [VoiceletDlg]::FindWindow("#32770", "Voicelet 卸载")
  if ($h -ne [IntPtr]::Zero) {
    $answer = if ($Mode -eq "keep") { 6 } else { 7 }
    [VoiceletDlg]::SendMessage($h, 0x0111, [IntPtr]$answer, [IntPtr]::Zero) | Out-Null
    $ok2 = $true
    break
  }
  Start-Sleep -Milliseconds 100
}
$programGone = $false; $keyGone = $false
for ($i = 0; $i -lt 200; $i++) {
  $programGone = -not (Test-Path $program)
  $keyGone = -not (Test-Path "HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\Voicelet")
  if ($programGone -and $keyGone) { break }
  Start-Sleep -Milliseconds 100
}
$dataOk = if ($Mode -eq "keep") { Test-Path $data } else { -not (Test-Path $data) }
Write-Output ("ok1={0} ok2={1} programGone={2} keyGone={3} dataOk={4} mode={5}" -f $ok1, $ok2, $programGone, $keyGone, $dataOk, $Mode)
if (-not ($ok1 -and $ok2 -and $programGone -and $keyGone -and $dataOk)) { exit 1 }
exit 0

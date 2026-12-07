param(
  [Parameter(Mandatory=$true)][string]$DownFile,
  [Parameter(Mandatory=$true)][string]$UpFile,
  [int]$HoldMs = 850,
  [string]$ReadyFile = "",
  [string]$GoFile = ""
)
$ErrorActionPreference = "Stop"
Add-Type @"
using System;
using System.Runtime.InteropServices;
public class KeySender {
  [DllImport("user32.dll")] public static extern void keybd_event(byte vk, byte scan, uint flags, UIntPtr extra);
}
"@
if ($ReadyFile) { [System.IO.File]::WriteAllText($ReadyFile, "ready") }
if ($GoFile) {
  $deadline = (Get-Date).AddSeconds(20)
  while (-not (Test-Path $GoFile) -and (Get-Date) -lt $deadline) { Start-Sleep -Milliseconds 10 }
}
# AltLeft：按下；时间戳以 Unix ms 写入，供 Node 与性能时间对齐
[System.IO.File]::WriteAllText($DownFile, [DateTimeOffset]::UtcNow.ToUnixTimeMilliseconds().ToString())
[KeySender]::keybd_event(0xA4, 0, 0, [UIntPtr]::Zero)
Start-Sleep -Milliseconds $HoldMs
[KeySender]::keybd_event(0xA4, 0, 2, [UIntPtr]::Zero)
[System.IO.File]::WriteAllText($UpFile, [DateTimeOffset]::UtcNow.ToUnixTimeMilliseconds().ToString())

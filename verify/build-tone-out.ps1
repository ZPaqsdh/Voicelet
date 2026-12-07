param(
  [string]$Dll = "D:\AAA\APP\Voicelet\verify\ToneOut.dll"
)
$ErrorActionPreference = "Stop"
$src = Get-Content -Raw -Path "D:\AAA\APP\Voicelet\verify\tone-out.cs"
if (Test-Path $Dll) { Remove-Item $Dll -Force }
Add-Type -TypeDefinition $src -Language CSharp -OutputAssembly $Dll -OutputType Library
Add-Type -Path $Dll
Write-Output ("devices: " + [ToneOut]::ListDevices())
Write-Output ("cable index: " + [ToneOut]::FindDevice("CABLE In"))

param(
  [string]$Match = "CABLE In",
  [int]$Freq = 880,
  [int]$Ms = 900,
  [string]$TimeFile = "D:\AAA\APP\Voicelet-test\tone-wall.txt",
  [string]$Dll = "D:\AAA\APP\Voicelet\verify\ToneOut.dll",
  [string]$ReadyFile = "",
  [string]$GoFile = ""
)
$ErrorActionPreference = "Stop"
Add-Type -Path $Dll
if ($ReadyFile) { [System.IO.File]::WriteAllText($ReadyFile, "ready") }
if ($GoFile) {
  $deadline = (Get-Date).AddSeconds(20)
  while (-not (Test-Path $GoFile) -and (Get-Date) -lt $deadline) { Start-Sleep -Milliseconds 10 }
}
$rc = [ToneOut]::Play($Match, $Freq, $Ms, $TimeFile)
if ($rc -ne 0) { throw "tone play failed rc=$rc devices=$([ToneOut]::ListDevices())" }

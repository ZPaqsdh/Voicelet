param(
  [Parameter(Mandatory=$true)][string]$Wav,
  [string]$Match = "CABLE In",
  [string]$TimeFile = ""
)
$ErrorActionPreference = "Stop"
Add-Type -Path "D:\AAA\APP\Voicelet\verify\ToneOut.dll"
if ($TimeFile) { [System.IO.File]::WriteAllText($TimeFile, "start") }
$rc = [ToneOut]::PlayWav($Match, $Wav, $TimeFile)
if ($rc -ne 0) { throw "PlayWav failed rc=$rc devices=$([ToneOut]::ListDevices())" }
Write-Output ("played " + $Wav)

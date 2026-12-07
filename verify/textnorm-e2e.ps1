param(
  [Parameter(Mandatory=$true)][string]$WavPath,
  [Parameter(Mandatory=$true)][string]$Name,
  [string]$ExePath = "D:\AAA\APP\Voicelet\_tmp\verify-stage\voicelet.exe",
  [string]$OutDir = "D:\AAA\APP\Voicelet\docs\evidence\2026-11-24-text-normalization\e2e"
)
$ErrorActionPreference = "Stop"
$ExePath = [System.IO.Path]::GetFullPath($ExePath)
$WavPath = [System.IO.Path]::GetFullPath($WavPath)
$work = [System.IO.Path]::GetDirectoryName($ExePath)
$log = Join-Path $work "data\logs\voicelet.log"
New-Item -ItemType Directory -Force -Path $OutDir | Out-Null

function Read-NewLog([long]$start) {
  if (-not (Test-Path $log)) { return "" }
  $fs = [System.IO.File]::Open($log, 'Open', 'Read', 'ReadWrite')
  try {
    if ($start -gt $fs.Length) { $start = 0 }
    $fs.Seek($start, 'Begin') | Out-Null
    $sr = New-Object System.IO.StreamReader($fs, [System.Text.Encoding]::UTF8)
    $t = $sr.ReadToEnd(); $sr.Close(); return $t
  } finally { $fs.Close() }
}

$otherMini = @(Get-Process voicelet -ErrorAction SilentlyContinue | Where-Object { $_.Path -ne $ExePath })
if ($otherMini.Count -gt 0) {
  throw "another Voicelet is running ($(($otherMini | ForEach-Object Id) -join ',')); stop production before e2e"
}
Get-Process voicelet -ErrorAction SilentlyContinue | Where-Object { $_.Path -eq $ExePath } | Stop-Process -Force

Add-Type -AssemblyName System.Windows.Forms
Add-Type -AssemblyName Microsoft.VisualBasic
$np = Start-Process notepad.exe -PassThru
Start-Sleep -Seconds 1
[Microsoft.VisualBasic.Interaction]::AppActivate($np.Id) | Out-Null
Start-Sleep -Milliseconds 400
[System.Windows.Forms.SendKeys]::SendWait("^a{DEL}") | Out-Null

$logStart = if (Test-Path $log) { (Get-Item $log).Length } else { 0 }
$env:MINIVOCO_BAR_TEST_DELAY_MS = "600"
$env:MINIVOCO_BAR_TEST_SECS = "20"
$app = Start-Process -FilePath $ExePath -WorkingDirectory $work -ArgumentList ("--bar-wav-test=" + $WavPath) -PassThru
$deadline = (Get-Date).AddSeconds(20)
$done = $false
while ((Get-Date) -lt $deadline) {
  Start-Sleep -Milliseconds 250
  $app.Refresh()
  if ($app.HasExited) { break }
  $newLog = Read-NewLog $logStart
  if ($newLog -match "\[bar-wav-test\]") { $done = $true; break }
}
Start-Sleep -Milliseconds 700
[Microsoft.VisualBasic.Interaction]::AppActivate($np.Id) | Out-Null
Start-Sleep -Milliseconds 400
[System.Windows.Forms.Clipboard]::Clear()
[System.Windows.Forms.SendKeys]::SendWait("^a^c") | Out-Null
Start-Sleep -Milliseconds 500
$text = ""
try { $text = [System.Windows.Forms.Clipboard]::GetText() } catch {}
$tailLog = Read-NewLog $logStart
$app.Refresh()
if (-not $app.HasExited) { Stop-Process -Id $app.Id -Force }
Stop-Process -Id $np.Id -Force -ErrorAction SilentlyContinue
Remove-Item Env:MINIVOCO_BAR_TEST_DELAY_MS -ErrorAction SilentlyContinue
Remove-Item Env:MINIVOCO_BAR_TEST_SECS -ErrorAction SilentlyContinue

Set-Content -LiteralPath (Join-Path $OutDir ($Name + ".txt")) -Value $text -Encoding UTF8
Set-Content -LiteralPath (Join-Path $OutDir ($Name + ".log.txt")) -Value $tailLog -Encoding UTF8
Write-Output ("done=" + $done + " chars=" + $text.Length + " file=" + (Join-Path $OutDir ($Name + ".txt")))

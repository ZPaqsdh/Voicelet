$ErrorActionPreference = "Stop"
$dir = "D:\AAA\APP\Voicelet\_tmp\single-test"
$out = "D:\AAA\APP\Voicelet\docs\evidence\2026-11-26-rebrand-final\single-instance.txt"
$rows = @()

if (Get-Process minivoco,voicelet -ErrorAction SilentlyContinue) {
  throw "production/test instance already running; abort"
}

function Start-Test([string]$exe) {
  return Start-Process -FilePath (Join-Path $dir $exe) -ArgumentList "--no-tray" -WorkingDirectory $dir -PassThru
}
function Alive([int]$id) {
  return [bool](Get-Process -Id $id -ErrorAction SilentlyContinue)
}
function Stop-Test($p) {
  if ($p -and (Alive $p.Id)) {
    try { $p.CloseMainWindow() | Out-Null } catch {}
    Start-Sleep -Seconds 2
    if (Alive $p.Id) { Stop-Process -Id $p.Id -Force }
  }
}
function Check([string]$name, [bool]$pass, [string]$detail) {
  $script:rows += [pscustomobject]@{ case = $name; pass = $pass; detail = $detail }
  Write-Output ("{0} {1} :: {2}" -f $(if ($pass) { "PASS" } else { "FAIL" }), $name, $detail)
}

# A: old running, then new -> new must exit, old stays
$old = Start-Test "minivoco.exe"; Start-Sleep -Seconds 5
$new = Start-Test "voicelet.exe"; Start-Sleep -Seconds 5
Check "old-then-new" ((-not (Alive $new.Id)) -and (Alive $old.Id)) "oldAlive=$(Alive $old.Id) newAlive=$(Alive $new.Id)"
Stop-Test $new; Stop-Test $old; Start-Sleep -Seconds 1

# B: new running, then old -> old must exit, new stays
$new = Start-Test "voicelet.exe"; Start-Sleep -Seconds 5
$old = Start-Test "minivoco.exe"; Start-Sleep -Seconds 5
Check "new-then-old" ((Alive $new.Id) -and (-not (Alive $old.Id))) "newAlive=$(Alive $new.Id) oldAlive=$(Alive $old.Id)"
Stop-Test $old; Stop-Test $new; Start-Sleep -Seconds 1

# C: new running, then new -> second must exit, first stays
$first = Start-Test "voicelet.exe"; Start-Sleep -Seconds 5
$second = Start-Test "voicelet.exe"; Start-Sleep -Seconds 5
Check "new-then-new" ((Alive $first.Id) -and (-not (Alive $second.Id))) "firstAlive=$(Alive $first.Id) secondAlive=$(Alive $second.Id)"
Stop-Test $second; Stop-Test $first

$failed = @($rows | Where-Object { -not $_.pass }).Count
$rows | Format-Table -AutoSize | Out-String | Write-Output
if ($failed -ne 0) { exit 1 }
Write-Output "SINGLE_INSTANCE_OK"
exit 0

param(
  [string]$Log = "",
  [string]$Out = ""
)
$ErrorActionPreference = "Stop"
$root = Split-Path $PSScriptRoot -Parent
if (-not $Log) { $Log = Join-Path $root "app\data\logs\voicelet.log" }
if (-not (Test-Path -LiteralPath $Log)) { Write-Host "MISSING_LOG $Log"; exit 2 }
$lines = Get-Content -LiteralPath $Log -Encoding UTF8
$start = 0
for ($i = $lines.Count - 1; $i -ge 0; $i--) { if ($lines[$i] -match '\[single\].*pid=') { $start = $i; break } }
$ws = New-Object System.Collections.Generic.List[string]
$ws.Add("== Voicelet quality report ==")
$ws.Add("time=" + (Get-Date -Format 'yyyy-MM-dd HH:mm:ss') + " log=" + $Log)
$ws.Add("session_start_line=" + ($start + 1) + " session_lines=" + ($lines.Count - $start))
$slice = @($lines[$start..($lines.Count - 1)])
function CountMatch([string]$pat) { @($slice | Where-Object { $_ -match $pat }).Count }
function Pct([double[]]$a, [double]$p) {
  if (-not $a -or $a.Count -eq 0) { return "n/a" }
  $s = @($a | Sort-Object)
  $i = [Math]::Min($s.Count - 1, [Math]::Max(0, [int][Math]::Ceiling($p * $s.Count) - 1))
  return [string][Math]::Round($s[$i], 0) + "ms"
}
$first = @(); $quick = @()
foreach ($l in $slice) {
  if ($l -match '\[preview\] first partial .* first_ms=(\d+)') { $first += [double]$Matches[1] }
  if ($l -match '\[quick\] stop.paste (\d+)ms') { $quick += [double]$Matches[1] }
}
$delivOk = CountMatch '\[preview\] delivered .*ok=true'; $delivErr = CountMatch '\[preview\] delivered .*ok=false'
$corr = 0
foreach ($l in $slice) { if ($l -match '识别完成 .*? 纠错(\d+)处') { $corr += [int]$Matches[1] } }
$fakeUpGuard = CountMatch '判假 UP'
$packHits = @($slice | Where-Object { $_ -match '\[词库:词包:' }).Count
$ws.Add("delivered_ok=$delivOk delivered_err=$delivErr")
$ws.Add("stop_events=" + (CountMatch '\[hotkey\] 松开确认到期（') + " fake_up_guards=$fakeUpGuard")
$ws.Add("corrections=$corr pack_source_hits=$packHits")
$ws.Add("first_partial p50=" + (Pct ([double[]]$first) 0.5) + " p90=" + (Pct ([double[]]$first) 0.9) + " n=" + $first.Count)
$ws.Add("stop_to_paste p50=" + (Pct ([double[]]$quick) 0.5) + " p90=" + (Pct ([double[]]$quick) 0.9) + " n=" + $quick.Count)
$ws.Add("utterance_errors=" + (CountMatch '\[utterance\] error:'))
$text = ($ws -join [Environment]::NewLine)
Write-Host $text
if ($Out) { [System.IO.File]::WriteAllText($Out, $text + [Environment]::NewLine, [System.Text.UTF8Encoding]::new($false)) }

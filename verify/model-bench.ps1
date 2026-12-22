param(
  [string]$Log = ""
)
$ErrorActionPreference = "Stop"
$root = Split-Path $PSScriptRoot -Parent
if (-not $Log) { $Log = Join-Path $root "app\data\logs\voicelet.log" }
if (-not (Test-Path -LiteralPath $Log)) { Write-Host "MISSING_LOG $Log"; exit 2 }

function Pct([double[]]$a, [double]$p) {
  if (-not $a -or $a.Count -eq 0) { return $null }
  $s = @($a | Sort-Object)
  $i = [Math]::Min($s.Count - 1, [Math]::Max(0, [int][Math]::Ceiling($p * $s.Count) - 1))
  return [Math]::Round($s[$i], 1)
}
$lines = Get-Content -LiteralPath $Log -Encoding UTF8
$final = @{}; $first = @(); $stop = @()
foreach ($line in $lines) {
  if ($line -match '\[asr\] final engine=([A-Za-z0-9_-]+).*? ms=(\d+)') {
    $e = $Matches[1]; $ms = [double]$Matches[2]
    if (-not $final.ContainsKey($e)) { $final[$e] = [System.Collections.Generic.List[double]]::new() }
    $final[$e].Add($ms)
  }
  if ($line -match '\[preview\] first partial .* first_ms=(\d+)') { $first += [double]$Matches[1] }
  if ($line -match '\[quick\] stop.paste (\d+)ms') { $stop += [double]$Matches[1] }
}
Write-Host "== model-bench (runtime log baseline, not a WER fixture) =="
Write-Host "log=$Log lines=$($lines.Count)"
foreach ($k in @($final.Keys | Sort-Object)) {
  $a = [double[]]$final[$k]
  Write-Host ("final engine={0} n={1} p50={2}ms p90={3}ms" -f $k, $a.Count, (Pct $a 0.5), (Pct $a 0.9))
}
Write-Host ("first partial n={0} p50={1}ms p90={2}ms" -f $first.Count, (Pct ([double[]]$first) 0.5), (Pct ([double[]]$first) 0.9))
Write-Host ("stop->paste n={0} p50={1}ms p90={2}ms" -f $stop.Count, (Pct ([double[]]$stop) 0.5), (Pct ([double[]]$stop) 0.9))
Write-Host "NOTE: WER comparison requires a fixed 30-clip fixture; not included in this script."

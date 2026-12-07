param(
  [string]$ExePath = "D:\AAA\APP\Voicelet\app\voicelet.exe",
  [string]$OutDir = "D:\AAA\APP\Voicelet\docs\evidence\2026-11-24-silent-hallucination"
)
$ErrorActionPreference = "Stop"
$ExePath = [System.IO.Path]::GetFullPath($ExePath)
$OutDir = [System.IO.Path]::GetFullPath($OutDir)
$gateDir = Join-Path $OutDir "gate"
New-Item -ItemType Directory -Force -Path $gateDir | Out-Null
Get-ChildItem -LiteralPath $gateDir -Filter "*.json" -ErrorAction SilentlyContinue | Remove-Item -Force

& python "D:\AAA\APP\Voicelet\verify\gate-synth.py" $OutDir
if ($LASTEXITCODE -ne 0) { throw "gate synth failed" }

$failed = 0
function AddResult {
  param([string]$Name, [bool]$Pass, [string]$Detail)
  $script:failed += if ($Pass) { 0 } else { 1 }
  $label = if ($Pass) { "PASS" } else { "FAIL" }
  Write-Output ("{0} {1} :: {2}" -f $label, $Name, $Detail)
}

function Run-Gate {
  param([string]$Wav, [string]$Name)
  $out = Join-Path $gateDir ($Name + ".json")
  $p = Start-Process -FilePath $ExePath -ArgumentList "--gate-test=$Wav", "--gate-out=$out" -PassThru -Wait -WindowStyle Hidden
  if ($p.ExitCode -ne 0 -or -not (Test-Path $out)) { return $null }
  $raw = Get-Content -LiteralPath $out -Raw -Encoding UTF8
  $m = [regex]::Match($raw, 'GATE\s+(\{[\s\S]*\})')
  if (-not $m.Success) { return $null }
  return ($m.Groups[1].Value | ConvertFrom-Json)
}

# 0. selftest
$selftestOut = Join-Path $gateDir "selftest.txt"
$p = Start-Process -FilePath $ExePath -ArgumentList "--gate-selftest", "--gate-out=$selftestOut" -PassThru -Wait -WindowStyle Hidden
$selfText = if (Test-Path $selftestOut) { Get-Content -LiteralPath $selftestOut -Raw -Encoding UTF8 } else { "" }
AddResult "gate-selftest" ($p.ExitCode -eq 0 -and $selfText -match "GATE_SELFTEST PASS") ("exit=" + $p.ExitCode)

# 1. negatives
$negatives = @()
$negatives += Get-ChildItem -LiteralPath $OutDir -Filter "silence-*.wav"
$negatives += Get-ChildItem -LiteralPath $OutDir -Filter "white-*.wav"
$negatives += Get-ChildItem -LiteralPath $OutDir -Filter "clicks-*.wav"
$negatives += Get-ChildItem -LiteralPath $OutDir -Filter "hum-*.wav"
foreach ($f in $negatives) {
  $name = [System.IO.Path]::GetFileNameWithoutExtension($f.Name)
  $j = Run-Gate $f.FullName $name
  if ($null -eq $j) { AddResult $name $false "gate output missing/unparsable"; continue }
  $pass = (-not $j.accepted) -and ([int]$j.voiced_ms -lt 160)
  AddResult $name $pass ("accepted=" + $j.accepted + " voiced=" + $j.voiced_ms + "ms active=" + $j.active_ms + "ms")
}

# 2. positive: model test WAV (public, deterministic)
$zh = "D:\AAA\APP\Voicelet\models\sherpa-onnx-sense-voice-zh-en-ja-ko-yue-int8-2025-09-09\test_wavs\zh.wav"
$j = Run-Gate $zh "zh"
if ($null -eq $j) { AddResult "zh-speech" $false "gate output missing/unparsable" }
else { AddResult "zh-speech" ($j.accepted -and [int]$j.voiced_ms -ge 160) ("accepted=" + $j.accepted + " voiced=" + $j.voiced_ms + "ms") }

# 3. production last.wav: read-only, informational if user changed it
$last = "D:\AAA\APP\Voicelet\app\data\last.wav"
if (Test-Path $last) {
  $j = Run-Gate $last "prod-last"
  if ($null -eq $j) { AddResult "prod-last" $false "gate output missing/unparsable" }
  else {
    # 用户可能刚好又在录音，只要求不是崩溃；通过时记录特征
    $accepted = [bool]$j.accepted
    $voiced = [int]$j.voiced_ms
    $ok = $true
    if ($accepted -and $voiced -lt 160) { $ok = $false }
    AddResult "prod-last" $ok ("accepted=" + $accepted + " voiced=" + $voiced + "ms (informational)")
  }
}

if ($failed -gt 0) {
  Write-Output ("SUMMARY failed=" + $failed)
  exit 1
}
Write-Output "SUMMARY failed=0"

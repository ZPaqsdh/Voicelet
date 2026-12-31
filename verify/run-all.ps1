param(
  [switch]$Gui
)
$ErrorActionPreference = "Stop"
$root = Split-Path $PSScriptRoot -Parent
Push-Location $root
$script:fail = 0
$script:results = @()

function Check([string]$name, [bool]$ok, [string]$detail = "") {
  if ($ok) {
    Write-Host ("PASS {0}" -f $name) -ForegroundColor Green
  } else {
    Write-Host ("FAIL {0} {1}" -f $name, $detail) -ForegroundColor Red
    $script:fail++
  }
  $script:results += [pscustomobject]@{ name = $name; pass = $ok; detail = $detail }
}

function RunNative([string]$name, [string]$cmd, [string[]]$cmdArgs) {
  & $cmd @cmdArgs
  Check $name ($LASTEXITCODE -eq 0) ("exit=" + $LASTEXITCODE)
}

try {
  Write-Host "== G0 safe checks =="
  RunNative "cargo-fmt" "cargo" @("fmt", "--check")
  RunNative "cargo-test" "cargo" @("test", "--release")
  RunNative "cargo-clippy" "cargo" @("clippy", "--all-targets", "--message-format=short", "--", "-D", "warnings")
  & node "verify/doc-check.js"
  Check "doc-check" ($LASTEXITCODE -eq 0) ("exit=" + $LASTEXITCODE)
  & node "verify/no-audio-disk-check.js"
  Check "no-audio-disk" ($LASTEXITCODE -eq 0) ("exit=" + $LASTEXITCODE)
  & "$PSScriptRoot\app-integrity-check.ps1" -AppDir "app"
  Check "app-integrity" ($LASTEXITCODE -eq 0) ("exit=" + $LASTEXITCODE)

  & (Join-Path $PSScriptRoot "version-consistency.ps1") -AppDir "app"
  Check "version-consistency" ($LASTEXITCODE -eq 0) ("exit=" + $LASTEXITCODE)

  if ($Gui) {
    if (@(Get-Process voicelet -ErrorAction SilentlyContinue).Count -gt 0) {
      throw "Stop Voicelet before run-all -Gui (no production instance allowed)"
    }
    Write-Host "== G1 staged GUI checks =="
    & "$PSScriptRoot\_stage-voicelet.ps1"
    $stage = Join-Path $root "_tmp\verify-stage"
    Check "stage" (Test-Path -LiteralPath (Join-Path $stage "voicelet.exe"))
    $out = Join-Path $root "_tmp\run-all"
    if (Test-Path $out) { Remove-Item -LiteralPath $out -Recurse -Force }
    New-Item -ItemType Directory -Force -Path $out | Out-Null

    & "$PSScriptRoot\bar-states-shot.ps1" -States "rec,busy,ok,err" -OutDir (Join-Path $out "bar-states")
    Check "bar-states" ($LASTEXITCODE -eq 0) ("exit=" + $LASTEXITCODE)

    $clickOk = $false
    for ($i = 1; $i -le 2; $i++) {
      & "$PSScriptRoot\bar-click-through-check.ps1" -OutDir (Join-Path $out ("bar-click-" + $i))
      if ($LASTEXITCODE -eq 0) { $clickOk = $true; break }
      Write-Host ("bar-click attempt {0} failed; retrying" -f $i)
    }
    Check "bar-click" $clickOk

    $env:PREVIEW_OUT = (Join-Path $out "preview")
    node "verify/preview-prod-check.js"
    Check "preview-marker-punct" ($LASTEXITCODE -eq 0) ("exit=" + $LASTEXITCODE)
    Remove-Item Env:PREVIEW_OUT -ErrorAction SilentlyContinue

    $env:PREVIEW_MULTILINE_OUT = (Join-Path $out "preview-multiline")
    node "verify/preview-multiline-check.js"
    Check "preview-multiline" ($LASTEXITCODE -eq 0) ("exit=" + $LASTEXITCODE)
    Remove-Item Env:PREVIEW_MULTILINE_OUT -ErrorAction SilentlyContinue

    $env:PREVIEW_WRAP_OUT = (Join-Path $out "preview-wrap-stability")
    node "verify/preview-wrap-stability-check.js"
    Check "preview-wrap-stability" ($LASTEXITCODE -eq 0) ("exit=" + $LASTEXITCODE)
    Remove-Item Env:PREVIEW_WRAP_OUT -ErrorAction SilentlyContinue

    $env:PREVIEW_SCROLL_OUT = (Join-Path $out "preview-scroll-stability")
    node "verify/preview-scroll-stability-check.js"
    Check "preview-scroll-stability" ($LASTEXITCODE -eq 0) ("exit=" + $LASTEXITCODE)
    Remove-Item Env:PREVIEW_SCROLL_OUT -ErrorAction SilentlyContinue

    $env:PREVIEW_WRAP_WRY_OUT = (Join-Path $out "preview-wrap-wry")
    node "verify/preview-wrap-wry-check.js"
    Check "preview-wrap-wry" ($LASTEXITCODE -eq 0) ("exit=" + $LASTEXITCODE)
    Remove-Item Env:PREVIEW_WRAP_WRY_OUT -ErrorAction SilentlyContinue

    node "verify/preview-model-gate-check.js"
    Check "preview-model-gate" ($LASTEXITCODE -eq 0) ("exit=" + $LASTEXITCODE)

    node "verify/numeric-gate-check.js"
    Check "numeric-gate" ($LASTEXITCODE -eq 0) ("exit=" + $LASTEXITCODE)

    node "verify/settings-layout-check.js"
    Check "settings-layout" ($LASTEXITCODE -eq 0) ("exit=" + $LASTEXITCODE)
    node "verify/ui-copy-budget.js"
    Check "ui-copy-budget" ($LASTEXITCODE -eq 0) ("exit=" + $LASTEXITCODE)
    node "verify/regression/blur-threshold.js"
    Check "regression-blur-threshold" ($LASTEXITCODE -eq 0) ("exit=" + $LASTEXITCODE)

    & "$PSScriptRoot\single-instance-check.ps1" -NoTray -ExePath (Join-Path $stage "voicelet.exe") -OutDir (Join-Path $out "single-instance")
    Check "single-instance" ($LASTEXITCODE -eq 0) ("exit=" + $LASTEXITCODE)

    & "$PSScriptRoot\ui-size-check.ps1"
    Check "ui-size" ($LASTEXITCODE -eq 0) ("exit=" + $LASTEXITCODE)

    Get-Process voicelet -ErrorAction SilentlyContinue |
      Where-Object { $_.Path -and $_.Path.StartsWith($stage, [System.StringComparison]::OrdinalIgnoreCase) } |
      Stop-Process -Force
  }
} finally {
  Pop-Location
}

Write-Host ""
$script:results | Format-Table -AutoSize | Out-String | Write-Host
if ($script:fail -ne 0) { exit 1 }
Write-Host "RUN_ALL_PASS" -ForegroundColor Green

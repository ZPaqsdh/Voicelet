param([string]$Dist = "dist")
$ErrorActionPreference = "Stop"
$root = Split-Path $PSScriptRoot -Parent
Set-Location $root
$dist = Join-Path $root $Dist
$files = Get-ChildItem $dist -Filter "*.exe" | Sort-Object Name
if ($files.Count -eq 0) { throw "no exe in $dist" }
$bad = 0
foreach ($f in $files) {
  $sig = Get-AuthenticodeSignature $f.FullName
  $ok = $sig.Status -eq "Valid"
  if (-not $ok) { $bad++ }
  Write-Host ("{0} {1} status={2} signer={3}" -f ($(if ($ok) { "PASS" } else { "FAIL" })), $f.Name, $sig.Status, $sig.SignerCertificate.Subject)
}
if ($bad -gt 0) { exit 1 } else { Write-Host "SIGNATURES_OK"; exit 0 }

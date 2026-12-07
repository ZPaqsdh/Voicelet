param(
  [Parameter(Mandatory = $true)][string]$PfxBase64,
  [Parameter(Mandatory = $true)][string]$Password,
  [string]$Dist = "dist",
  [string[]]$Targets = @()
)
$ErrorActionPreference = "Stop"
$root = Split-Path $PSScriptRoot -Parent
Set-Location $root
$dist = Join-Path $root $Dist
$exes = if ($Targets.Count -gt 0) {
  $Targets | Where-Object { Test-Path $_ }
} else {
  Get-ChildItem $dist -Filter "*.exe" | Select-Object -ExpandProperty FullName
}
$exes = $exes | Sort-Object -Unique
if ($exes.Count -eq 0) { throw "no setup exe to sign in $dist" }
$signtool = (Get-Command signtool.exe -ErrorAction SilentlyContinue).Source
if (-not $signtool) {
  $candidates = Get-ChildItem "${env:ProgramFiles(x86)}\Windows Kits\10\bin" -Recurse -Filter signtool.exe -ErrorAction SilentlyContinue |
    Where-Object { $_.FullName -match "x64" } | Sort-Object FullName -Descending
  if ($candidates) { $signtool = $candidates[0].FullName }
}
$pfx = Join-Path ([IO.Path]::GetTempPath()) ("voicelet-sign-" + [guid]::NewGuid().ToString("N") + ".pfx")
[IO.File]::WriteAllBytes($pfx, [Convert]::FromBase64String($PfxBase64))
if ($signtool) {
  try {
    foreach ($exe in $exes) {
      & $signtool sign /fd SHA256 /td SHA256 /tr http://timestamp.digicert.com /f $pfx /p $Password $exe
      if ($LASTEXITCODE -ne 0) { throw "signtool failed: $exe" }
      Write-Host "SIGNED $exe"
    }
  } finally {
    Remove-Item $pfx -Force -ErrorAction SilentlyContinue
  }
} else {
  Write-Host "signtool.exe not found; falling back to Set-AuthenticodeSignature"
  $secure = ConvertTo-SecureString $Password -AsPlainText -Force
  $cert = Import-PfxCertificate -FilePath $pfx -CertStoreLocation Cert:\CurrentUser\My -Password $secure
  try {
    foreach ($exe in $exes) {
      try {
        $sig = Set-AuthenticodeSignature -FilePath $exe -Certificate $cert -TimestampServer http://timestamp.digicert.com
      } catch {
        $sig = Set-AuthenticodeSignature -FilePath $exe -Certificate $cert
      }
      if (-not $sig.SignerCertificate) { throw "sign failed: $exe" }
      Write-Host ("SIGNED {0} status={1}" -f $exe, $sig.Status)
    }
  } finally {
    Remove-Item ("Cert:\CurrentUser\My\" + $cert.Thumbprint) -Force -ErrorAction SilentlyContinue
    Remove-Item $pfx -Force -ErrorAction SilentlyContinue
  }
}

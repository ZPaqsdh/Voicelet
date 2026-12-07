param([string]$AppDir = "")
$ErrorActionPreference = "Stop"
$root = Split-Path $PSScriptRoot -Parent
Set-Location $root
$toml = Get-Content Cargo.toml -Raw
$m = [regex]::Match($toml, '(?ms)^\[package\].*?^version\s*=\s*"([^"]+)"')
$version = $m.Groups[1].Value
if (-not $version) { throw "cannot read package version" }
$wm = [regex]::Match($toml, '(?ms)^\[workspace.package\].*?^version\s*=\s*"([^"]+)"')
if ($wm.Success -and $wm.Groups[1].Value -ne $version) { throw "workspace version != package version" }
$rc = Get-Content assets/icon/voicelet.rc -Raw
if ($rc -notmatch ('"FileVersion",\s*"' + [regex]::Escape($version) + '"')) { throw "voicelet.rc FileVersion mismatch" }
if ($rc -notmatch ('"ProductVersion",\s*"' + [regex]::Escape($version) + '"')) { throw "voicelet.rc ProductVersion mismatch" }
$html = Get-Content app/ui/index.html -Raw
if ($html -notmatch ('v' + [regex]::Escape($version))) { throw "about page version mismatch" }
$checks = @()
$app = if ($AppDir) { $AppDir } else { "app" }
$targets = @{
  "voicelet.exe" = (Join-Path $app "voicelet.exe")
  "voicelet-setup.exe" = "target\release\voicelet-setup.exe"
  "voicelet-uninstall.exe" = "target\release\voicelet-uninstall.exe"
}
foreach ($k in $targets.Keys) {
  $p = $targets[$k]
  if (-not (Test-Path $p)) { $checks += "SKIP $k (missing $p)"; continue }
  $vi = (Get-Item $p).VersionInfo
  if ($vi.FileVersion -ne $version) { throw "$k FileVersion=$($vi.FileVersion) != $version" }
  if ([string]::IsNullOrEmpty($vi.ProductName)) { throw "$k has no ProductName" }
  $checks += "PASS $k FileVersion=$($vi.FileVersion) Product=$($vi.ProductName) Original=$($vi.OriginalFilename)"
}
$checks | ForEach-Object { Write-Host $_ }
Write-Host "VERSION_OK $version"

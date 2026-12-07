# Read-only provenance baseline for the dev-freeze.
# Writes docs/evidence/2026-11-27-provenance/ and does not modify source/config.
$ErrorActionPreference = 'Stop'

$root = Split-Path -Parent $PSScriptRoot
Set-Location $root

$out = Join-Path $root 'docs/evidence/2026-11-27-provenance'
New-Item -ItemType Directory -Force -Path $out | Out-Null

$head = (git rev-parse HEAD).Trim()
$tag = (git describe --tags --always).Trim()
$status = @(git status --porcelain)

$files = @()
foreach ($rel in @('app/voicelet.exe', 'app/ui/index.html', 'app/ui/preview.html', 'target/release/voicelet.exe')) {
    $abs = Join-Path $root $rel
    if (Test-Path -LiteralPath $abs) {
        $item = Get-Item -LiteralPath $abs
        $files += [ordered]@{
            path   = $rel
            bytes  = $item.Length
            sha256 = (Get-FileHash -LiteralPath $abs -Algorithm SHA256).Hash.ToLowerInvariant()
        }
    }
}

$info = [ordered]@{
    generatedAt = (Get-Date).ToString('o')
    root        = $root
    head        = $head
    tag         = $tag
    statusCount = $status.Count
    files       = $files
    os          = [System.Environment]::OSVersion.VersionString
    user        = $env:USERNAME
    machine     = $env:COMPUTERNAME
}

$info | ConvertTo-Json -Depth 5 | Set-Content -LiteralPath (Join-Path $out 'build-info.json') -Encoding UTF8
$status | Set-Content -LiteralPath (Join-Path $out 'git-status.txt') -Encoding UTF8
(git log -1 --format='%H%n%ci%n%s') | Set-Content -LiteralPath (Join-Path $out 'head.txt') -Encoding UTF8

Write-Output ("BUILD_INFO_OK head={0} tag={1} status={2} files={3} out={4}" -f $head, $tag, $status.Count, $files.Count, $out)

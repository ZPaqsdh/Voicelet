param(
  [string]$Configuration = "Release",
  [string]$Out = "dist",
  [string]$Repo = "OWNER/REPO",
  [string]$Tag = "",
  [string]$Channel = "stable",
  [switch]$SkipAppBuild
)

$ErrorActionPreference = "Stop"
$root = Split-Path $PSScriptRoot -Parent
Set-Location $root
$version = (& cargo metadata --no-deps --format-version 1 | ConvertFrom-Json).packages |
  Where-Object { $_.name -eq "voicelet" } |
  Select-Object -First 1 -ExpandProperty version
if (-not $version) { throw "cannot read voicelet version" }
if (-not $Tag) { $Tag = "v$version" }
$env:VOICELET_RELEASE_TAG = $Tag
$env:VOICELET_CHANNEL = $Channel
$env:VOICELET_REPO = $Repo
$bin = Join-Path $root ("target\" + $Configuration.ToLower())
$dist = Join-Path $root $Out
$stage = Join-Path $dist "stage"

Write-Host "== build $version =="
if (-not $SkipAppBuild) {
  & cargo build --release -p voicelet -p voicelet-uninstaller
  if ($LASTEXITCODE -ne 0) { throw "build failed" }
}

$uninstaller = Join-Path $bin "voicelet-uninstall.exe"
if (-not (Test-Path $uninstaller)) { throw "missing $uninstaller" }
$env:VOICELET_UNINSTALLER = $uninstaller
& cargo build --release -p voicelet-installer
$code = $LASTEXITCODE
Remove-Item Env:VOICELET_UNINSTALLER -ErrorAction SilentlyContinue
if ($code -ne 0) { throw "installer build failed" }

if (Test-Path $dist) { Remove-Item $dist -Recurse -Force }
New-Item -ItemType Directory -Force -Path $stage | Out-Null
$payload = Join-Path $stage "payload"
$portable = Join-Path $stage "portable"
$full = Join-Path $stage "full"
New-Item -ItemType Directory -Force -Path $payload, $portable, (Join-Path $full "payload") | Out-Null

function Copy-App([string]$dst, [switch]$WithUninstaller) {
  Copy-Item (Join-Path $bin "voicelet.exe") (Join-Path $dst "Voicelet.exe")
  Copy-Item (Join-Path $root "app\WebView2Loader.dll") $dst
  Copy-Item (Join-Path $root "app\runtime") $dst -Recurse
  Copy-Item (Join-Path $root "app\ui") $dst -Recurse
  $packsSrc = Join-Path $root "packs\builtin"
  if (-not (Test-Path $packsSrc)) { throw "missing $packsSrc (run git submodule update --init --recursive)" }
  Copy-Item $packsSrc (Join-Path $dst "packs") -Recurse
  if ($WithUninstaller) { Copy-Item $uninstaller (Join-Path $dst "uninstall.exe") }
  foreach ($n in @("LICENSE", "THIRD_PARTY_NOTICES.txt", "README.txt")) {
    $p = if ($n -eq "README.txt") { Join-Path $root "docs\README.txt" } else { Join-Path $root $n }
    if (Test-Path $p) { Copy-Item $p $dst }
  }
}

Copy-App $payload -WithUninstaller
Copy-App $portable
Copy-App (Join-Path $full "payload") -WithUninstaller
$wv = Join-Path $root "packaging/vendor/MicrosoftEdgeWebView2RuntimeInstallerX64.exe"
if (Test-Path $wv) {
  Copy-Item $wv (Join-Path $full "MicrosoftEdgeWebView2RuntimeInstallerX64.exe")
} else {
  Write-Host "WARN WebView2 offline installer missing; run packaging/fetch-webview2.ps1 for a true offline full package"
}
Copy-Item (Join-Path $bin "voicelet-setup.exe") (Join-Path $dist "Voicelet-$version-win-x64-setup-online.exe")

$portableZip = Join-Path $dist "Voicelet-$version-win-x64-portable.zip"
Compress-Archive -Path (Join-Path $portable "*") -DestinationPath $portableZip -CompressionLevel Optimal
$bundle = Join-Path $stage "full-bundle.zip"
Compress-Archive -Path (Join-Path $full "*") -DestinationPath $bundle -CompressionLevel Optimal
$fullExe = Join-Path $dist "Voicelet-$version-win-x64-setup-full.exe"
Copy-Item (Join-Path $bin "voicelet-setup.exe") $fullExe
$bytes = [IO.File]::ReadAllBytes($bundle)
$fs = [IO.File]::Open($fullExe, [IO.FileMode]::Append, [IO.FileAccess]::Write)
$fs.Write($bytes, 0, $bytes.Length)
$magic = [Text.Encoding]::ASCII.GetBytes("VLSETUP1")
$fs.Write($magic, 0, 8)
$len = [BitConverter]::GetBytes([UInt64]$bytes.Length)
$fs.Write($len, 0, 8)
$fs.Close()
Remove-Item $bundle -Force

$files = @(
  (Join-Path $dist "Voicelet-$version-win-x64-setup-online.exe"),
  $fullExe,
  $portableZip
)
$shaLines = foreach ($f in $files) {
  $h = (Get-FileHash $f -Algorithm SHA256).Hash
  "{0}  {1}" -f $h.ToLower(), (Split-Path $f -Leaf)
}
$shaLines | Set-Content -LiteralPath (Join-Path $dist "SHA256SUMS.txt") -Encoding ascii

$portableHash = (Get-FileHash $portableZip -Algorithm SHA256).Hash.ToLower()
$portableSize = (Get-Item $portableZip).Length
$fullHash = (Get-FileHash $fullExe -Algorithm SHA256).Hash.ToLower()
$fullSize = (Get-Item $fullExe).Length
$releaseNotes = ""
$notesPath = Join-Path $root "packaging\release-notes.md"
if (Test-Path -LiteralPath $notesPath) {
  $md = Get-Content -LiteralPath $notesPath -Raw -Encoding UTF8
  # 只写 ASCII（用 \u 转义中文），避免 Windows PowerShell 5.1 按 ANSI 读脚本时匹配不到
  $m = [regex]::Match($md, '(?s)## \u8fd9\u6b21\u6539\u4e86\u4ec0\u4e48\s*\r?\n(.*?)(?:\r?\n## |\z)')
  if ($m.Success) {
    $bullets = $m.Groups[1].Value -split "\r?\n" | Where-Object { $_ -match '^\s*- ' } | ForEach-Object {
      ([string][char]0x2022) + ' ' + ($_ -replace '^\s*- ', '' -replace '\*\*', '').Trim()
    }
    $releaseNotes = ($bullets -join "`n")
  }
}
$manifest = [ordered]@{
  schema_version = 1
  # manifest version = full release version (e.g. 0.2.3-beta.7); asset filenames still use base $version.
  version = $Tag.TrimStart('v', 'V')
  channel = $Channel
  min_webview2 = "100.0.0"
  assets = @(
    [ordered]@{
      name = "Voicelet-$version-win-x64-portable.zip"
      kind = "payload"
      url = "https://github.com/$Repo/releases/download/$Tag/Voicelet-$version-win-x64-portable.zip"
      bytes = $portableSize
      sha256 = $portableHash
    },
    [ordered]@{
      name = "Voicelet-$version-win-x64-setup-full.exe"
      kind = "update"
      url = "https://github.com/$Repo/releases/download/$Tag/Voicelet-$version-win-x64-setup-full.exe"
      bytes = $fullSize
      sha256 = $fullHash
    }
  )
  release_notes = $releaseNotes
  notes = "Payload is the portable zip. The online installer carries the uninstaller; models are downloaded on first run."
}
[IO.File]::WriteAllText((Join-Path $dist "manifest.json"), ($manifest | ConvertTo-Json -Depth 6), [Text.UTF8Encoding]::new($false))
$local = $manifest
$local.assets[0].url = ([Uri](Resolve-Path $portableZip).Path).AbsoluteUri
$local.assets[1].url = ([Uri](Resolve-Path $fullExe).Path).AbsoluteUri
[IO.File]::WriteAllText((Join-Path $dist "manifest.local.json"), ($local | ConvertTo-Json -Depth 6), [Text.UTF8Encoding]::new($false))

Write-Host "== dist =="
Get-ChildItem $dist -File | Select-Object Name, Length | Format-Table -AutoSize

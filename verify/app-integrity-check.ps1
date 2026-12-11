param(
  [string]$AppDir = "D:\AAA\APP\Voicelet\app"
)
$ErrorActionPreference = "Stop"
$AppDir = [System.IO.Path]::GetFullPath($AppDir)
$rows = @()

function Add-Row {
  param([string]$Item, [bool]$Pass, [string]$Detail)
  $label = if ($Pass) { "PASS" } else { "FAIL" }
  $script:rows += [pscustomobject]@{ item = $Item; pass = $Pass; detail = $Detail }
  Write-Output ("{0} {1} :: {2}" -f $label, $Item, $Detail)
}

$required = @(
  @{ path = "voicelet.exe"; desc = "主程序" },
  @{ path = "WebView2Loader.dll"; desc = "WebView2 加载器（缺它会在 main 前弹系统错误）" },
  @{ path = "ui\index.html"; desc = "界面唯一交付源" },
  @{ path = "ui\preview.html"; desc = "流式预览浮层" },
  @{ path = "packs\base-chat.vpack"; desc = "内置基础聊天词包" },
  @{ path = "packs\base-office.vpack"; desc = "内置办公词包" },
  @{ path = "runtime\sherpa-onnx-offline.exe"; desc = "识别 CLI" },
  @{ path = "runtime\onnxruntime.dll"; desc = "ONNX Runtime" }
)
foreach ($r in $required) {
  $p = Join-Path $AppDir $r.path
  if (-not (Test-Path -LiteralPath $p -PathType Leaf)) {
    Add-Row $r.path $false ("missing; " + $r.desc)
    continue
  }
  $f = Get-Item -LiteralPath $p
  if ($f.Length -le 0) {
    Add-Row $r.path $false "zero bytes"
    continue
  }
  if ($r.path -in @("voicelet.exe", "WebView2Loader.dll", "ui\index.html", "ui\preview.html")) {
    $h = (Get-FileHash -LiteralPath $p -Algorithm SHA256).Hash.ToLower()
    Add-Row $r.path $true ("bytes=" + $f.Length + " sha256=" + $h)
  } else {
    Add-Row $r.path $true ("bytes=" + $f.Length)
  }
}

$cfg = Join-Path $AppDir "config.json"
if (Test-Path -LiteralPath $cfg -PathType Leaf) {
  try {
    Get-Content -LiteralPath $cfg -Raw -Encoding UTF8 | ConvertFrom-Json | Out-Null
    Add-Row "config.json" $true "valid JSON"
  } catch {
    Add-Row "config.json" $false ("invalid JSON: " + $_.Exception.Message)
  }
} else {
  Add-Row "config.json" $true "absent (will use defaults)"
}

if (Test-Path -LiteralPath (Join-Path $AppDir "models")) {
  Add-Row "models" $true "present"
} else {
  Add-Row "models" $true "absent (app can create)"
}


$exePath = Join-Path $AppDir "voicelet.exe"
if (Test-Path -LiteralPath $exePath -PathType Leaf) {
  $vi = (Get-Item -LiteralPath $exePath).VersionInfo
  $ok = ($vi.ProductName -eq "Voicelet") -and ($vi.OriginalFilename -eq "voicelet.exe")
  Add-Row "voicelet version info" $ok ("ProductName=" + $vi.ProductName + " OriginalFilename=" + $vi.OriginalFilename + " FileVersion=" + $vi.FileVersion)
}
$uiPath = Join-Path $AppDir "ui\index.html"
if (Test-Path -LiteralPath $uiPath -PathType Leaf) {
  $ui = Get-Content -LiteralPath $uiPath -Raw -Encoding UTF8
  $ok = $ui.Contains("Voicelet") -and (-not ($ui.Contains("MiniVoco") -or $ui.Contains("minivoco")))
  Add-Row "UI brand" $ok "contains Voicelet and no old brand"
}

$failed = @($rows | Where-Object { -not $_.pass }).Count
$rows | Format-Table -AutoSize | Out-String | Write-Output
if ($failed -ne 0) {
  Write-Output ""
  Write-Output "不完整：只能启动 app\voicelet.exe；移动程序必须复制整个 app 目录，不能只复制 exe。"
  exit 1
}
Write-Output "INTEGRITY_OK app=$AppDir"
exit 0

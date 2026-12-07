Add-Type -AssemblyName System.Drawing
$dir = 'D:\AAA\APP\Voicelet\docs\evidence\2026-11-23-voice-bar-prod'
$items = @(
  @{t='5.0'; label='5.0s  0 chars  spinner'},
  @{t='5.1'; label='5.1s  3 chars  spinner'},
  @{t='5.2'; label='5.2s  8 chars  spinner'},
  @{t='5.3'; label='5.3s  9 chars  check appearing'},
  @{t='5.4'; label='5.4s  9 chars  check drawn'}
)
$textRect = New-Object System.Drawing.Rectangle 0,40,760,90
$barRect = New-Object System.Drawing.Rectangle 1080,1320,400,110
$rowH = 220
$bmp = New-Object System.Drawing.Bitmap 820,(40+5*$rowH)
$g = [System.Drawing.Graphics]::FromImage($bmp)
$g.Clear([System.Drawing.Color]::FromArgb(24,24,32))
$g.TextRenderingHint = [System.Drawing.Text.TextRenderingHint]::AntiAliasGridFit
$font = New-Object System.Drawing.Font 'Segoe UI',14
$brush = [System.Drawing.Brushes]::White
$y = 10
foreach ($it in $items) {
  $src = [System.Drawing.Image]::FromFile((Join-Path $dir ('prod-sync-typing-' + $it.t + '.png')))
  $g.DrawString($it.label, $font, $brush, 10, $y)
  $g.DrawImage($src, (New-Object System.Drawing.Rectangle 10,($y+24),760,90), $textRect, [System.Drawing.GraphicsUnit]::Pixel)
  $g.DrawImage($src, (New-Object System.Drawing.Rectangle 10,($y+120),400,110), $barRect, [System.Drawing.GraphicsUnit]::Pixel)
  $src.Dispose()
  $y += $rowH
}
$g.Dispose()
$bmp.Save((Join-Path $dir 'prod-sync-typing-evidence.png'), [System.Drawing.Imaging.ImageFormat]::Png)
$bmp.Dispose()
Write-Output 'composite saved'

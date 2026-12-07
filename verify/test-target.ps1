Add-Type -AssemblyName System.Windows.Forms
Add-Type -AssemblyName System.Drawing
$form = New-Object System.Windows.Forms.Form
$form.Text = "Voicelet Target"
$form.Width = 900
$form.Height = 320
$form.StartPosition = 'CenterScreen'
$tb = New-Object System.Windows.Forms.TextBox
$tb.Multiline = $true
$tb.AcceptsReturn = $true
$tb.ScrollBars = 'Vertical'
$tb.Dock = 'Fill'
$tb.Font = New-Object System.Drawing.Font("Microsoft YaHei UI", 14)
$form.Controls.Add($tb)
$form.Add_Shown({ $tb.Focus() })
[System.Windows.Forms.Application]::Run($form)

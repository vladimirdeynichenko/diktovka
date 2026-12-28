# Окно с полем ввода для проверки вставки: всё, что появилось в поле, пишет в файл.
param([string]$Out)
Add-Type -AssemblyName System.Windows.Forms
$f = New-Object Windows.Forms.Form
$f.TopMost = $true
$t = New-Object Windows.Forms.TextBox
$f.Controls.Add($t)
$t.Add_TextChanged({ [IO.File]::WriteAllText($Out, $t.Text) })
$f.Add_Shown({ $f.Activate(); [void]$t.Focus(); [IO.File]::WriteAllText($Out, '') })
[void]$f.ShowDialog()

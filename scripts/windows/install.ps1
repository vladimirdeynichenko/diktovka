# Установка Диктовки для текущего пользователя (без прав администратора).
$ErrorActionPreference = 'Stop'
$Dir = Join-Path $env:LOCALAPPDATA 'Programs\Diktovka'
$Exe = Join-Path $Dir 'Diktovka.exe'
$Root = Resolve-Path "$PSScriptRoot\..\.."
$Source = @("$PSScriptRoot\Diktovka.exe", "$Root\target\release\diktovka.exe") | Where-Object { Test-Path $_ } | Select-Object -First 1
$Models = @("$PSScriptRoot\models", "$Root\models") | Where-Object { Test-Path "$_\en-ru-uk.tzf" } | Select-Object -First 1
if (-not $Source -or -not $Models) { throw 'Не найдены программа или модель распознавания' }

Get-Process -Name 'Diktovka' -ErrorAction SilentlyContinue | Where-Object { $_.Path -eq $Exe } |
    ForEach-Object { $_.Kill(); $_.WaitForExit(5000) | Out-Null }
New-Item -ItemType Directory -Force "$Dir\models" | Out-Null
Copy-Item $Source $Exe -Force
Copy-Item "$Models\*" "$Dir\models" -Recurse -Force
Copy-Item "$PSScriptRoot\uninstall.ps1" $Dir -Force
Get-ChildItem $Dir -File -Recurse | Unblock-File

$un = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\Diktovka'
New-Item -Path $un -Force | Out-Null
$values = @{
    DisplayName = 'Диктовка'; DisplayIcon = "`"$Exe`",0"; Publisher = 'Vladimir Deynichenko'
    DisplayVersion = (Get-Item $Exe).VersionInfo.ProductVersion; InstallLocation = $Dir
    UninstallString = "powershell.exe -NoProfile -ExecutionPolicy Bypass -File `"$Dir\uninstall.ps1`""
}
foreach ($k in $values.Keys) { Set-ItemProperty -Path $un -Name $k -Value $values[$k] }
foreach ($k in 'NoModify', 'NoRepair') { Set-ItemProperty -Path $un -Name $k -Value 1 -Type DWord }

$s = (New-Object -ComObject WScript.Shell).CreateShortcut((Join-Path ([Environment]::GetFolderPath('Programs')) 'Диктовка.lnk'))
$s.TargetPath = $Exe; $s.WorkingDirectory = $Dir; $s.IconLocation = "$Exe,0"; $s.Description = 'Голос в текст'; $s.Save()

Write-Host "Установлено: $Exe"
Start-Process $Exe

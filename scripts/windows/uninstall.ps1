# Удаление Диктовки. Настройки и тексты остаются в %APPDATA%\Diktovka; ключ -Data удаляет и их.
param([switch]$Data)
$ErrorActionPreference = 'SilentlyContinue'
$Dir = Join-Path $env:LOCALAPPDATA 'Programs\Diktovka'
Get-Process -Name 'Diktovka' | Where-Object { $_.Path -eq (Join-Path $Dir 'Diktovka.exe') } | Stop-Process -Force
Remove-ItemProperty -Path 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run' -Name 'Diktovka'
Remove-Item 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\Diktovka' -Recurse -Force
foreach ($n in 'Диктовка', 'Diktovka') { Remove-Item (Join-Path ([Environment]::GetFolderPath('Programs')) "$n.lnk") -Force }
Remove-Item (Join-Path $env:LOCALAPPDATA 'Diktovka\translate') -Recurse -Force  # скачанные языки
if ($Data) { Remove-Item (Join-Path $env:APPDATA 'Diktovka') -Recurse -Force }
Start-Process cmd.exe -ArgumentList "/c timeout /t 2 >nul & rmdir /s /q `"$Dir`"" -WindowStyle Hidden
Write-Host $(if ((Get-UICulture).Name -like 'ru*') { 'Диктовка удалена.' } else { 'Diktovka removed.' })

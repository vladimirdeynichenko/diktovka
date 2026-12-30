# Установка Диктовки для текущего пользователя (без прав администратора).
# -Update — обновление из самой программы: дождаться, пока закроется её окно, и заменить файлы.
param([switch]$Update)
$ErrorActionPreference = 'Stop'
$Ru = (Get-UICulture).Name -like 'ru*'
$Name = if ($Ru) { 'Диктовка' } else { 'Diktovka' }
$Dir = Join-Path $env:LOCALAPPDATA 'Programs\Diktovka'
$Exe = Join-Path $Dir 'Diktovka.exe'
$Root = Resolve-Path "$PSScriptRoot\..\.."
$Source = @("$PSScriptRoot\Diktovka.exe", "$Root\target\release\diktovka.exe") | Where-Object { Test-Path $_ } | Select-Object -First 1
$Models = @("$PSScriptRoot\models", "$Root\models") | Where-Object { Test-Path "$_\en-ru-uk.tzf" } | Select-Object -First 1
trap {
    if (-not $Update) { break }
    # Консоли у обновления нет: об ошибке говорим окном и возвращаем прежнюю версию.
    $text = if ($Ru) { "Не получилось обновить Диктовку: $_`n`nСкачайте новую версию на странице" } else { "Diktovka was not updated: $_`n`nDownload the new version from" }
    if (-not $env:CI) { (New-Object -ComObject WScript.Shell).Popup("$text github.com/vladimirdeynichenko/diktovka", 0, $Name, 16) | Out-Null }
    if (Test-Path $Exe) { Start-Process $Exe }
    exit 1
}
if (-not $Source -or -not $Models) { throw $(if ($Ru) { 'Не найдены программа или модель распознавания. Распакуйте архив целиком.' } else { 'The app or the speech model is missing. Extract the whole archive.' }) }

$running = @(Get-Process -Name 'Diktovka' -ErrorAction SilentlyContinue | Where-Object { $_.Path -eq $Exe })
if ($Update -and $running) {
    & $Exe --quit
    $running | ForEach-Object { $_.WaitForExit(5000) | Out-Null }
}
$running | Where-Object { -not $_.HasExited } |
    ForEach-Object { $_.Kill(); $_.WaitForExit(5000) | Out-Null }
New-Item -ItemType Directory -Force "$Dir\models" | Out-Null
# Сначала копия рядом: если места не хватит, прежняя программа останется целой.
Copy-Item $Source "$Exe.new" -Force
Move-Item "$Exe.new" $Exe -Force
Copy-Item "$Models\*" "$Dir\models" -Recurse -Force
Copy-Item "$PSScriptRoot\uninstall.ps1" $Dir -Force
@("$PSScriptRoot\LICENSE", "$Root\LICENSE") | Where-Object { Test-Path $_ } | Select-Object -First 1 | Copy-Item -Destination $Dir -Force
if (Test-Path "$PSScriptRoot\THIRD-PARTY-LICENSES.txt") { Copy-Item "$PSScriptRoot\THIRD-PARTY-LICENSES.txt" $Dir -Force }
Get-ChildItem $Dir -File -Recurse | Unblock-File

$un = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\Diktovka'
New-Item -Path $un -Force | Out-Null
$values = @{
    DisplayName = $Name; DisplayIcon = "`"$Exe`",0"; Publisher = 'Vladimir Deynichenko'
    DisplayVersion = (Get-Item $Exe).VersionInfo.ProductVersion; InstallLocation = $Dir
    UninstallString = "powershell.exe -NoProfile -ExecutionPolicy Bypass -File `"$Dir\uninstall.ps1`""
}
foreach ($k in $values.Keys) { Set-ItemProperty -Path $un -Name $k -Value $values[$k] }
foreach ($k in 'NoModify', 'NoRepair') { Set-ItemProperty -Path $un -Name $k -Value 1 -Type DWord }

$s = (New-Object -ComObject WScript.Shell).CreateShortcut((Join-Path ([Environment]::GetFolderPath('Programs')) "$Name.lnk"))
$s.TargetPath = $Exe; $s.WorkingDirectory = $Dir; $s.IconLocation = "$Exe,0"; $s.Description = $(if ($Ru) { 'Голос в текст' } else { 'Voice to text' }); $s.Save()

Write-Host $(if ($Ru) { "Установлено: $Exe" } else { "Installed: $Exe" })
Start-Process $Exe

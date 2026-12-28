# Собирает dist\Diktovka-<версия>-windows-x86_64.zip. Нужны models\ (scripts/models.sh) и Python.
# Внутри: программа, модели и install.cmd / uninstall.cmd для запуска двойным щелчком.
$ErrorActionPreference = 'Stop'
$Root = Resolve-Path "$PSScriptRoot\..\.."
Set-Location $Root
$Target = 'x86_64-pc-windows-gnu'
if (-not (Test-Path models\en-ru-uk.tzf)) { throw 'Нет моделей: сначала bash scripts/models.sh' }
$version = (Select-String -Path Cargo.toml -Pattern '^version\s*=\s*"(.+)"').Matches[0].Groups[1].Value
cargo build --release --target $Target
if ($LASTEXITCODE -ne 0) { throw 'Сборка не удалась' }

$name = "Diktovka-$version-windows-x86_64"
$stage = "dist\$name"
if (Test-Path $stage) { Remove-Item $stage -Recurse -Force }
New-Item -ItemType Directory -Force $stage | Out-Null
Copy-Item "target\$Target\release\diktovka.exe" "$stage\Diktovka.exe"
Copy-Item models, LICENSE, scripts\windows\install.ps1, scripts\windows\uninstall.ps1 $stage -Recurse
python scripts/licenses.py $Target "$stage\THIRD-PARTY-LICENSES.txt"
if ($LASTEXITCODE -ne 0) { throw 'Не собраны лицензии' }

foreach ($s in 'install', 'uninstall') {
    $cmd = "@echo off`r`npowershell.exe -NoProfile -ExecutionPolicy Bypass -File `"%~dp0$s.ps1`"`r`npause`r`n"
    [IO.File]::WriteAllText("$Root\$stage\$s.cmd", $cmd, [Text.Encoding]::ASCII)
}
$readme = @"
Диктовка $version — голос в текст без интернета

Установка: распакуйте весь архив и запустите install.cmd. Права администратора не нужны.
Если Windows покажет «Система Windows защитила ваш компьютер», нажмите
«Подробнее» -> «Выполнить в любом случае»: программа не подписана.
Удаление: «Параметры -> Приложения -> Установленные приложения -> Диктовка».

----------------------------------------------------------------------

Diktovka $version — offline voice to text

To install, extract the whole archive and run install.cmd. No administrator rights needed.
If Windows shows "Windows protected your PC", click More info -> Run anyway:
the app is not signed.
To uninstall: Settings -> Apps -> Installed apps -> Diktovka.
"@ -replace "`r?`n", "`r`n"
[IO.File]::WriteAllText("$Root\$stage\README.txt", $readme, (New-Object Text.UTF8Encoding $true))

$zip = "dist\$name.zip"
if (Test-Path $zip) { Remove-Item $zip }
Compress-Archive -Path $stage -DestinationPath $zip
Write-Host $zip

# Удержание клавиши в Windows на отдельном профиле: клавиша Pause, буфер обмена и чужие окна не затрагиваются.
param([string]$Exe = "$PSScriptRoot\..\target\release\diktovka.exe")
$Exe = (Resolve-Path $Exe).Path
Add-Type -Namespace K -Name U -MemberDefinition '[DllImport("user32.dll")] public static extern void keybd_event(byte k, byte s, uint f, UIntPtr e);'
$d = Join-Path ([IO.Path]::GetTempPath()) 'diktovka-hold'; [void](New-Item -ItemType Directory -Force $d)
[IO.File]::WriteAllText("$d\settings.ini", "lang=ru`nui=ru`ncopy=0`nhold=1`nhotkey=Pause`nhotkey_translate=Ctrl+F9`n")
$env:DIKTOVKA_CONFIG_DIR = $d; $env:DIKTOVKA_WAV = "$PSScriptRoot\simple.wav"
$script:bad = 0
function Rec { @(Get-CimInstance Win32_Process -Filter "Name='diktovka.exe'" | Where-Object { $_.CommandLine -like '*--record*' -and $_.ExecutablePath -eq $Exe }).Count }
function Ok($t, $v) { if ($v) { "+ $t" } else { "- $t"; $script:bad = 1 } }
function Down { [K.U]::keybd_event(0x13, 0, 0, [UIntPtr]::Zero) }
function Up { [K.U]::keybd_event(0x13, 0, 2, [UIntPtr]::Zero) }
$tray = Start-Process $Exe '--tray' -PassThru; Start-Sleep 2
try {
    Down; Start-Sleep 4; Ok 'recording while held' ((Rec) -eq 1)
    Up; Start-Sleep 4; Ok 'released, stopped' ((Rec) -eq 0)
    Down; Start-Sleep -Milliseconds 80; Up; Start-Sleep 3; Ok 'a tap keeps recording' ((Rec) -eq 1)
    Down; Start-Sleep -Milliseconds 80; Up; Start-Sleep 4; Ok 'second tap stops' ((Rec) -eq 0)
    $n = ([regex]::Matches([IO.File]::ReadAllText("$d\history.json"), '"id"')).Count; Ok "texts: $n" ($n -eq 2)
} finally { Up; & $Exe --quit; Start-Sleep 1; if (-not $tray.HasExited) { $tray.Kill() }; Remove-Item $d -Recurse -Force }
exit $script:bad

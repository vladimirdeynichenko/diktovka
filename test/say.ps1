Add-Type -AssemblyName System.Speech
$dir = Split-Path $MyInvocation.MyCommand.Path
$s = New-Object System.Speech.Synthesis.SpeechSynthesizer
$s.SelectVoice('Microsoft Irina Desktop')
$f = New-Object System.Speech.AudioFormat.SpeechAudioFormatInfo(44100,[System.Speech.AudioFormat.AudioBitsPerSample]::Sixteen,[System.Speech.AudioFormat.AudioChannel]::Mono)
Get-ChildItem "$dir\*.txt" | ForEach-Object {
  $s.SetOutputToWaveFile("$dir\$($_.BaseName).wav", $f)
  $s.Speak([IO.File]::ReadAllText($_.FullName, [Text.Encoding]::UTF8))
}
$s.Dispose()

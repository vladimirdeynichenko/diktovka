$p = Get-Process diktovka | Where-Object { $_.Path -like '*Diktovka\target\release\diktovka.exe' } | Sort-Object StartTime | Select-Object -Last 1
function Snap { $p.Refresh(); $h=@{}; foreach($t in $p.Threads){ $h[$t.Id]=@($t.UserProcessorTime.TotalSeconds,$t.PrivilegedProcessorTime.TotalSeconds) }; $h }
$a = Snap; Start-Sleep 3; $b = Snap
"startup+total: " + [math]::Round($p.CPU,2)
$b.Keys | ForEach-Object { $o = if($a[$_]){$a[$_]}else{@(0,0)}; [pscustomobject]@{id=$_;user=[math]::Round(($b[$_][0]-$o[0])/3,2);kernel=[math]::Round(($b[$_][1]-$o[1])/3,2)} } | Where-Object { $_.user+$_.kernel -gt 0.01 } | Sort-Object user -Descending | Format-Table -Auto

Add-Type -Namespace F -Name U -MemberDefinition '[DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();[DllImport("user32.dll")] public static extern int GetWindowThreadProcessId(IntPtr h, out int p);'
$p=0; [void][F.U]::GetWindowThreadProcessId([F.U]::GetForegroundWindow(),[ref]$p)
$d = Get-Process diktovka -ErrorAction SilentlyContinue | Where-Object { $_.Id -eq $p }
"focus taken by diktovka: " + [bool]$d
Get-Process diktovka -ErrorAction SilentlyContinue | ForEach-Object { "pid $($_.Id) mem $([math]::Round($_.WorkingSet64/1MB)) MB cpu $([math]::Round($_.CPU,1)) s" }

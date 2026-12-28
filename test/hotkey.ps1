Add-Type -Namespace W -Name U -MemberDefinition '[DllImport("user32.dll",SetLastError=true)] public static extern bool RegisterHotKey(IntPtr h,int id,uint m,uint k);[DllImport("user32.dll")] public static extern bool UnregisterHotKey(IntPtr h,int id);'
$ok = [W.U]::RegisterHotKey([IntPtr]::Zero, 1, 2, 0xC0)
"Ctrl+~ free: $ok"
if ($ok) { [void][W.U]::UnregisterHotKey([IntPtr]::Zero, 1) }

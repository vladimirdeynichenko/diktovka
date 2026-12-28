param([switch]$Shift)
Add-Type -Namespace K -Name U -MemberDefinition '[DllImport("user32.dll")] public static extern void keybd_event(byte k, byte s, uint f, UIntPtr e);'
[K.U]::keybd_event(0x11,0,0,[UIntPtr]::Zero); if ($Shift) { [K.U]::keybd_event(0x10,0,0,[UIntPtr]::Zero) }
[K.U]::keybd_event(0xC0,0,0,[UIntPtr]::Zero); Start-Sleep -Milliseconds 60
[K.U]::keybd_event(0xC0,0,2,[UIntPtr]::Zero); [K.U]::keybd_event(0x11,0,2,[UIntPtr]::Zero)
if ($Shift) { [K.U]::keybd_event(0x10,0,2,[UIntPtr]::Zero) }

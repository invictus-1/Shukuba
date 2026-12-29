# Drives bar-trial in the throwaway Windows. Everything is made up.
if ($env:USERNAME -ne 'WDAGUtilityAccount') { exit 1 }
$x = 'C:\mine\bar-trial.exe'; Add-Type -AssemblyName System.Drawing, System.Windows.Forms
Add-Type 'using System; using System.Runtime.InteropServices; public static class K { [DllImport("user32")] public static extern void keybd_event(byte v, byte s, uint f, UIntPtr e); [DllImport("user32")] public static extern bool SetProcessDPIAware(); }'; [K]::SetProcessDPIAware() | Out-Null
function Shot($n) { $s = [Windows.Forms.Screen]::PrimaryScreen.Bounds; $b = New-Object Drawing.Bitmap $s.Width, $s.Height; $g = [Drawing.Graphics]::FromImage($b); $g.CopyFromScreen(0, 0, 0, 0, $b.Size); $b.Save("C:\out\$n.png"); $g.Dispose(); $b.Dispose() }
function Tap($v) { [K]::keybd_event($v, 0, 0, [UIntPtr]::Zero); Start-Sleep -Milliseconds 40; [K]::keybd_event($v, 0, 2, [UIntPtr]::Zero) }
function At($s) { $d = $s - $w.Elapsed.TotalSeconds; if ($d -gt 0) { Start-Sleep -Milliseconds ($d * 1000) } }
"at first: $(& $x state)"; Start-Process $x 'sample A'; Start-Sleep 2; Shot '1 before'
$w = [Diagnostics.Stopwatch]::StartNew(); $p = Start-Process $x 'watch 32' -PassThru -RedirectStandardOutput C:\out\watch1.txt -WindowStyle Hidden
At 4; Start-Process $x 'sample B'; At 9; Shot '2 ours'; At 13; Tap 0x5b; At 15; Shot '3 with the Start menu'; Tap 0x5b
At 18; "Explorer is ended by force at $([int]$w.Elapsed.TotalSeconds) s"; Get-Process explorer | Stop-Process -Force; At 21; if (!(Get-Process explorer -EA 0)) { 'it did not come back by itself'; Start-Process explorer }; At 28; Shot '4 with a new Explorer'
$p.WaitForExit(15000) | Out-Null; Start-Sleep 1; Shot '5 after'; Get-Content C:\out\watch1.txt; "after: $(& $x state)"
Copy-Item C:\out\bar.log 'C:\out\bar 1.log'
'--- the bar is ended by force'; $p = Start-Process $x 'watch 30' -PassThru -RedirectStandardOutput C:\out\watch2.txt -WindowStyle Hidden; Start-Sleep 4; "while it runs: $(& $x state)"; Get-CimInstance Win32_Process -Filter "Name='bar-trial.exe'" | ? { $_.CommandLine -match ' bar ' } | % { Stop-Process -Id $_.ProcessId -Force }; $p.WaitForExit(8000) | Out-Null; Get-Content C:\out\watch2.txt; Shot '6 after force'
'=== bar 1'; Get-Content 'C:\out\bar 1.log'; '=== kinds'; Get-Content C:\out\kinds.txt; '=== A'; Get-Content 'C:\out\sample A.log'; '=== B'; Get-Content 'C:\out\sample B.log'
Get-Process bar-trial -EA 0 | Stop-Process -Force

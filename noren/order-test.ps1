# Two windows of one program keep their places: after one was out of sight, and after the bar itself was started again. A click on the icon brings the first one. For the version before and this one. Only in the throwaway Windows.
. C:\mine\test-tools.ps1
Add-Type @'
using System; using System.Runtime.InteropServices; public static class O { [DllImport("user32")] public static extern bool ShowWindow(IntPtr h, int n); [DllImport("user32")] public static extern uint GetDpiForSystem(); }
'@
$k = [O]::GetDpiForSystem() / 96; $q = [Windows.Forms.Screen]::PrimaryScreen.Bounds; $env:NOREN_HOME = 'C:\t\homeorder'; md $env:NOREN_HOME -Force | Out-Null; $env:NOREN_LOG = 'C:\t\order.log'; Copy-Item C:\t\plain.exe C:\t\other.exe -EA 0
[IO.File]::WriteAllText("$env:NOREN_HOME\set.txt", "key=0`nbutton=0`nfiles=0`n"); [IO.File]::WriteAllText("$env:NOREN_HOME\bar pinned.txt", "Plain`tC:\t\plain.exe`nOther`tC:\t\other.exe`n")
$ix = $q.Left + [int](86 * $k); $ox = $ix + [int](46 * $k); $ym = $q.Bottom - [int](18 * $k)
function Hit($x) { [K]::SetCursorPos($x, $ym) | Out-Null; Start-Sleep -Milliseconds 250; [K]::mouse_event(2, 0, 0, 0, [UIntPtr]::Zero); Start-Sleep -Milliseconds 30; [K]::mouse_event(4, 0, 0, 0, [UIntPtr]::Zero); Start-Sleep -Milliseconds 700 }
# Away from both to the other program, then one click on their icon: which one comes?
function First { if ([K]::GetForegroundWindow() -ne $o) { Hit $ox }; if ([K]::GetForegroundWindow() -ne $o) { return 'no other program in front' }; Hit $ix; $f = [K]::GetForegroundWindow(); [K]::SetCursorPos(900, 300) | Out-Null; Start-Sleep -Milliseconds 500; if ($f -eq $a) { 'one' } elseif ($f -eq $b) { 'two' } else { 'neither' } }
function Bar { Get-Process Noren -EA 0 | Stop-Process -Force; Start-Sleep 1; Start-Process C:\t\Noren.exe '--bar'; Start-Sleep 5 }
function Open($exe) { $p = Start-Process $exe -PassThru; Until { $p.Refresh(); $p.MainWindowHandle -ne [IntPtr]::Zero } 8 | Out-Null; Start-Sleep -Milliseconds 800; $p.MainWindowHandle }
foreach ($v in 'released', 'noren') {
    Get-Process Noren, plain, other -EA 0 | Stop-Process -Force; Start-Sleep 1; Copy-Item "C:\mine\$v.exe" C:\t\Noren.exe -Force; Bar; $a = Open C:\t\plain.exe; $b = Open C:\t\plain.exe; $o = Open C:\t\other.exe
    function Verdict($got, $t) { if ($v -eq 'noren') { Say ($got -eq 'one') "${v}: $t, first is $got" } else { "     ${v}: $t, first is $got" } }
    Verdict (First) 'just opened'
    [O]::ShowWindow($a, 0) | Out-Null; Start-Sleep 2; [O]::ShowWindow($a, 8) | Out-Null; Start-Sleep 2; Verdict (First) 'the first was out of sight for 2 s'
    foreach ($w in $a, $b) { [O]::ShowWindow($w, 0) | Out-Null }; Start-Sleep 2; foreach ($w in $b, $a) { [O]::ShowWindow($w, 8) | Out-Null }; Start-Sleep 2; Verdict (First) 'both were out of sight'
    foreach ($i in 1..2) { Bar; Verdict (First) "the bar started again, time $i" }; Shot "order $v"
}
Get-Process Noren, plain, other -EA 0 | Stop-Process -Force; "$script:bad bad"

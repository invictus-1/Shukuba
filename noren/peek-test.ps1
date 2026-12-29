# From an icon with two windows to the second picture, as a hand does it: slanting over the icon beside it, and slowly through the gap. For the version before and this one. Only in the throwaway Windows.
. C:\mine\test-tools.ps1
Add-Type @'
using System; using System.Text; using System.Collections.Generic; using System.Runtime.InteropServices; public static class P { delegate bool E(IntPtr h, IntPtr l); [DllImport("user32")] static extern bool EnumWindows(E e, IntPtr l); [DllImport("user32", CharSet = CharSet.Unicode)] static extern int GetClassNameW(IntPtr h, StringBuilder s, int n); [DllImport("user32")] static extern bool IsWindowVisible(IntPtr h); struct R { public int l, t, r, b; } [DllImport("user32")] static extern bool GetWindowRect(IntPtr h, out R r); [DllImport("user32")] public static extern uint GetDpiForSystem(); [DllImport("user32")] public static extern void mouse_event(uint f, int x, int y, uint d, UIntPtr e);
public static List<int[]> All() { var v = new List<int[]>(); EnumWindows((h, l) => { var s = new StringBuilder(100); GetClassNameW(h, s, 100); R r; if (s.ToString().StartsWith("NorenBar-") && IsWindowVisible(h) && GetWindowRect(h, out r)) v.Add(new[] { r.l, r.t, r.r, r.b }); return true; }, IntPtr.Zero); return v; } }
'@
$k = [P]::GetDpiForSystem() / 96; $q = [Windows.Forms.Screen]::PrimaryScreen.Bounds; $env:NOREN_HOME = 'C:\t\homepeek'; md $env:NOREN_HOME -Force | Out-Null; $env:NOREN_LOG = 'C:\t\peek.log'; [IO.File]::WriteAllText("$env:NOREN_HOME\set.txt", "key=0`nbutton=0`nfiles=0`n"); Copy-Item C:\t\plain.exe C:\t\other.exe -EA 0; [IO.File]::WriteAllText("$env:NOREN_HOME\bar pinned.txt", "Plain`tC:\t\plain.exe`nOther`tC:\t\other.exe`n")
Get-Process Noren, plain, other -EA 0 | Stop-Process -Force; Start-Sleep 1; Start-Process C:\t\plain.exe; Start-Sleep 1; Start-Process C:\t\plain.exe; Start-Process C:\t\other.exe; Start-Sleep 2
function Pic { [P]::All() | ? { $_[3] -lt $q.Bottom - 40 } | Select-Object -First 1 }
# In steps of 10 ms, as a mouse reports them.
function Go($x, $y, $ms) { $c = [Windows.Forms.Cursor]::Position; $n = [Math]::Max(1, [int]($ms / 10)); $w = [Diagnostics.Stopwatch]::StartNew(); foreach ($i in 1..$n) { [K]::SetCursorPos([int]($c.X + ($x - $c.X) * $i / $n), [int]($c.Y + ($y - $c.Y) * $i / $n)) | Out-Null; while ($w.ElapsedMilliseconds -lt $i * 10) { [Threading.Thread]::Sleep(1) } } }
function Verdict($v, $ok, $t) { if ($v -eq 'noren') { Say $ok "${v}: $t" } else { "     ${v}: $(if ($ok) { 'good' } else { 'FAULT' }), $t" } }
foreach ($v in 'before', 'noren') {
    Get-Process Noren -EA 0 | Stop-Process -Force; Start-Sleep 1; Copy-Item "C:\mine\$v.exe" C:\t\Noren.exe -Force; Start-Process C:\t\Noren.exe '--bar'; Start-Sleep 5; $ym = $q.Bottom - [int](18 * $k); $ix = $q.Left + [int](86 * $k)
    foreach ($ms in 120, 250, 500, 900, 1500) {
        $good = 0; foreach ($i in 1..4) { [K]::SetCursorPos(900, 300) | Out-Null; Start-Sleep -Milliseconds 700; [K]::SetCursorPos($ix, $ym) | Out-Null; if (!(Until { Pic } 2)) { continue }; $a = Pic; Start-Sleep -Milliseconds 200; Go ([int]($a[0] + ($a[2] - $a[0]) * 0.75)) ([int](($a[1] + $a[3]) / 2)) $ms; Start-Sleep -Milliseconds 500; $b = Pic; if ($b -and "$a" -eq "$b") { $good++ } }
        Verdict $v ($good -eq 4) "slanting to the second picture in $ms ms: still there $good of 4 times"; if ($ms -eq 500) { Shot "peek $v" }
    }
    $good = 0; foreach ($i in 1..4) { [K]::SetCursorPos(900, 300) | Out-Null; Start-Sleep -Milliseconds 700; [K]::SetCursorPos($ix, $ym) | Out-Null; if (!(Until { Pic } 2)) { continue }; $a = Pic; Go $ix ($a[3] + 4) 150; Start-Sleep -Milliseconds 200; Go $ix ($a[3] - 40) 100; Start-Sleep -Milliseconds 300; $b = Pic; if ($b -and "$a" -eq "$b") { $good++ } }; Verdict $v ($good -eq 4) "a stop in the gap: still there $good of 4 times"
    [K]::SetCursorPos(900, 300) | Out-Null; Start-Sleep 1; [K]::SetCursorPos($ix, $ym) | Out-Null; Until { Pic } 2 | Out-Null; $a = Pic; Go ([int]($ix + 46 * $k)) $ym 150; Start-Sleep -Milliseconds 120; $b = Pic; Verdict $v ($b -and "$a" -ne "$b") 'along the taskbar the next program comes at once'
    [K]::SetCursorPos($ix, $ym) | Out-Null; Start-Sleep -Milliseconds 700; [K]::SetCursorPos(1500, 300) | Out-Null; Verdict $v (Until { !(Pic) } 2) "the mouse goes elsewhere: gone after $script:took ms"
}
Get-Process Noren -EA 0 | Stop-Process -Force; "$script:bad bad"

# Clicks on the first and the second picture, by turns. Beginning as in peek-test: from an icon with two windows to the second picture, as a hand does it: slanting over the icon beside it, and slowly through the gap. For the version before and this one. Only in the throwaway Windows.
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
    Get-Process Noren -EA 0 | Stop-Process -Force; Start-Sleep 1; Copy-Item "C:\mine\$v.exe" C:\t\Noren.exe -Force; Start-Process C:\t\Noren.exe '--bar'; Start-Sleep 5; $ym = $q.Bottom - [int](18 * $k); $ix = $q.Left + [int](86 * $k); $got = @()
    foreach ($i in 1..8) { [K]::SetCursorPos(900, 300) | Out-Null; Start-Sleep -Milliseconds 700; [K]::SetCursorPos($ix, $ym) | Out-Null; $up = Until { Pic } 2; $a = Pic; $part = (0.25, 0.75)[($i + 1) % 2]; Start-Sleep -Milliseconds 150
        # Straight up into the pictures first, then beside: so the version before gets there as well.
        Go $ix ($a[3] - 20) 40; Go ([int]($a[0] + ($a[2] - $a[0]) * $part)) ([int](($a[1] + $a[3]) / 2)) 150; Start-Sleep -Milliseconds 60; $there = [bool](Pic); [P]::mouse_event(2, 0, 0, 0, [UIntPtr]::Zero); Start-Sleep -Milliseconds 30; [P]::mouse_event(4, 0, 0, 0, [UIntPtr]::Zero); Start-Sleep -Milliseconds 500; $n = [K]::GetForegroundWindow(); $got += "$n"; "     ${v}: picture $(1 + ($i + 1) % 2), there $up $there, in front $n $([K]::Front()), pictures gone $(!(Pic))" }
    Verdict $v ($got[0] -eq $got[2] -and $got[2] -eq $got[4] -and $got[1] -eq $got[3] -and $got[3] -eq $got[5] -and $got[0] -ne $got[1]) 'each picture brings its own window'
}
Get-Process Noren -EA 0 | Stop-Process -Force; "$script:bad bad"

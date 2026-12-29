# A double click on a small sign in the box. The made-up program shows its menu for one click and opens for two, as many do. For the version before and this one. Only in the throwaway Windows.
. C:\mine\test-tools.ps1
Get-Process Noren, bar-trial, plain -EA 0 | Stop-Process -Force; Start-Sleep 1; $env:NOREN_HOME = 'C:\t\hometwice'; md $env:NOREN_HOME -Force | Out-Null; $env:NOREN_LOG = 'C:\t\twice.log'; [IO.File]::WriteAllText("$env:NOREN_HOME\set.txt", "key=0`nbutton=0`nfiles=0`n"); Copy-Item C:\mine\bar-trial.exe C:\t\bar-trial.exe -Force -EA 0
Add-Type @'
using System; using System.Text; using System.Collections.Generic; using System.Runtime.InteropServices; public static class U { delegate bool E(IntPtr h, IntPtr l); [DllImport("user32")] static extern bool EnumWindows(E e, IntPtr l); [DllImport("user32", CharSet = CharSet.Unicode)] static extern int GetClassNameW(IntPtr h, StringBuilder s, int n); [DllImport("user32")] static extern bool IsWindowVisible(IntPtr h); struct R { public int l, t, r, b; } [DllImport("user32")] static extern bool GetWindowRect(IntPtr h, out R r);
public static List<int[]> All() { var v = new List<int[]>(); EnumWindows((h, l) => { var s = new StringBuilder(100); GetClassNameW(h, s, 100); R r; if (s.ToString().StartsWith("NorenBar-") && IsWindowVisible(h) && GetWindowRect(h, out r)) v.Add(new[] { r.l, r.t, r.r, r.b }); return true; }, IntPtr.Zero); return v; } }
'@
$q = [Windows.Forms.Screen]::PrimaryScreen.Bounds; $ym = $q.Bottom - 30; function Box { [U]::All() | ? { $_[3] -lt $q.Bottom - 40 } | Select-Object -First 1 }; function Tap { [K]::mouse_event(2, 0, 0, 0, [UIntPtr]::Zero); Start-Sleep -Milliseconds 30; [K]::mouse_event(4, 0, 0, 0, [UIntPtr]::Zero) }
$log = 'C:\out\sample T.log'
foreach ($v in 'before', 'noren') {
    Get-Process Noren, bar-trial -EA 0 | Stop-Process -Force; Start-Sleep 1; Copy-Item "C:\mine\$v.exe" C:\t\Noren.exe -Force; Start-Process C:\t\Noren.exe '--bar'; Start-Sleep 5; Start-Process C:\t\bar-trial.exe 'sample T'; Start-Sleep 2; $from = @(Get-Content $log).Count
    $rx = [int](((Get-Content C:\t\twice.log | ? { $_ -match '^arrow' } | Select-Object -Last 1) -split "`t")[1]); [K]::SetCursorPos($rx, $ym) | Out-Null; Start-Sleep -Milliseconds 200; Tap; $ok = Until { Box } 3; $b = Box; "     ${v}: the box is there: $ok, $b"; Shot "twice $v 1 box"
    # Every place in it, until ours answers.
    $n = [Math]::Max(1, [Math]::Round(($b[2] - $b[0]) / 60)); $hit = $false; for ($i = 0; $i -lt $n -and !$hit; $i++) { if (!(Box)) { [K]::SetCursorPos($rx, $ym) | Out-Null; Start-Sleep -Milliseconds 700; Tap; Until { Box } 3 | Out-Null }; [K]::SetCursorPos([int]($b[0] + ($b[2] - $b[0]) * ($i + 0.5) / $n), [int](($b[1] + $b[3]) / 2)) | Out-Null; Start-Sleep -Milliseconds 700; Tap; Start-Sleep -Milliseconds 120; Tap; Start-Sleep -Milliseconds 1300; $new = @(Get-Content $log | Select-Object -Skip $from); $hit = [bool]($new -match 'its sign was clicked: message \w+ \w*20[123]') ; Shot "twice $v 2 after"; Key 0x1b; Start-Sleep -Milliseconds 300 }
    $new | ? { $_ -notmatch ' 200$' } | Select-Object -Last 9 | % { "       $_" }; $good = $hit -and [bool]($new -match 'opened with a double click'); if ($v -eq 'noren') { Say $good 'two clicks open it' } else { "     before: opened $good" }
}
Get-Process Noren, bar-trial -EA 0 | Stop-Process -Force; "$script:bad bad"

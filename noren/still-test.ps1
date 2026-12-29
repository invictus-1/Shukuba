# The glass of the taskbar while maximised windows change: is it alive, and does it stay as it is? With each kind Windows has. Only in the throwaway Windows.
. C:\mine\test-tools.ps1
Add-Type -ReferencedAssemblies System.Drawing @'
using System; using System.Diagnostics; using System.Drawing; using System.Collections.Generic; using System.Runtime.InteropServices; public static class G { [DllImport("user32")] public static extern bool ShowWindow(IntPtr h, int n);
public static int[] Row(int x, int w, int y) { using (var m = new Bitmap(w, 1)) { using (var c = Graphics.FromImage(m)) c.CopyFromScreen(x, y, 0, 0, m.Size); var v = new int[24]; for (int i = 0; i < 24; i++) { var p = m.GetPixel(i * (w - 1) / 23, 0); v[i] = p.R + p.G + p.B; } return v; } }
public static int Spread(int[] v) { int a = 999, b = 0; foreach (var i in v) { a = Math.Min(a, i); b = Math.Max(b, i); } return b - a; }
public static int Far(int[] a, int[] b) { int n = 0; for (int i = 0; i < a.Length; i++) n += Math.Abs(a[i] - b[i]); return n / a.Length; } }
'@
$q = [Windows.Forms.Screen]::PrimaryScreen.Bounds; $y = $q.Bottom - 20; $env:NOREN_HOME = 'C:\t\homestill'; md $env:NOREN_HOME -Force | Out-Null; [IO.File]::WriteAllText("$env:NOREN_HOME\set.txt", "key=0`nbutton=0`nfiles=0`nglass=5`ncolours=Sumi`n"); [IO.File]::WriteAllText("$env:NOREN_HOME\bar pinned.txt", "Plain`tC:\t\plain.exe`n")
Get-Process Noren, plain -EA 0 | Stop-Process -Force; $p = 1..2 | % { Start-Process C:\t\plain.exe -PassThru; Start-Sleep 1 }; $w = $p | % { $_.Refresh(); $_.MainWindowHandle }
function Look { [G]::Row(800, 1300, $y) }
foreach ($kind in 'ours') {
    Get-Process Noren -EA 0 | Stop-Process -Force; Start-Sleep 1; $w | % { [G]::ShowWindow($_, 9) | Out-Null }; Start-Process C:\t\Noren.exe '--bar'; Start-Sleep 4; $a = Look; Say ([G]::Spread($a) -gt 4) "small windows: the glass is alive, spread $([G]::Spread($a)), middle $([int]($a | Measure-Object -Average).Average)"; Shot "still $kind small"
    $w | % { [G]::ShowWindow($_, 3) | Out-Null; Start-Sleep -Milliseconds 700 }; Start-Sleep 1; $b = Look; Say ([G]::Far($a, $b) -lt 3) "maximised: spread $([G]::Spread($b)), middle $([int]($b | Measure-Object -Average).Average), away from before $([G]::Far($a, $b))"; Shot "still $kind max"
    $worst = 0; $n = 0; $odd = 0; foreach ($i in 1..12) { [K]::SetForegroundWindow($w[$i % 2]) | Out-Null; $t = [Diagnostics.Stopwatch]::StartNew(); while ($t.ElapsedMilliseconds -lt 400) { $c = Look; $d = [G]::Far($b, $c); $n++; if ($d -gt 6) { $odd++ }; if ($d -gt $worst) { $worst = $d } } }; Say (!$odd) "changed 12 times: $odd of $n looks differ, at most $worst"
    $worst = 0; $n = 0; $odd = 0; foreach ($i in 1..6) { [K]::keybd_event(0x12, 0, 0, [UIntPtr]::Zero); [K]::keybd_event(9, 0, 0, [UIntPtr]::Zero); [K]::keybd_event(9, 0, 2, [UIntPtr]::Zero); [K]::keybd_event(0x12, 0, 2, [UIntPtr]::Zero); $t = [Diagnostics.Stopwatch]::StartNew(); while ($t.ElapsedMilliseconds -lt 600) { $c = Look; $d = [G]::Far($b, $c); $n++; if ($d -gt 6) { $odd++ }; if ($d -gt $worst) { $worst = $d } } }; Say (!$odd) "Alt + Tab 6 times: $odd of $n looks differ, at most $worst"
}
# Another picture on the desktop: the taskbar follows, and only then.
Add-Type 'using System.Runtime.InteropServices; public static class D { [DllImport("user32", CharSet = CharSet.Unicode)] public static extern int SystemParametersInfoW(uint a, uint b, string c, uint d); }'
$m = New-Object Drawing.Bitmap 640, 360; $c = [Drawing.Graphics]::FromImage($m); $c.Clear([Drawing.Color]::FromArgb(230, 30, 30)); $c.Dispose(); $m.Save('C:\t\red.png'); $m.Dispose(); $a = Look; [D]::SystemParametersInfoW(20, 0, 'C:\t\red.png', 3) | Out-Null; Say (Until { [G]::Far($a, (Look)) -gt 4 } 14) "another desktop picture: the glass follows after $script:took ms"; Shot 'still red'
Get-Process Noren, plain -EA 0 | Stop-Process -Force; "$script:bad bad"

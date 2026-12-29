# The box of the signs stays while a sign in it shows its menu, and goes with a click elsewhere. For the version before and this one. Only in the throwaway Windows.
. C:\mine\test-tools.ps1
Get-Process Noren, traysign -EA 0 | Stop-Process -Force; Start-Sleep 1; $env:NOREN_HOME = 'C:\t\homestay'; md $env:NOREN_HOME -Force | Out-Null; [IO.File]::WriteAllText("$env:NOREN_HOME\set.txt", "key=0`nbutton=0`nfiles=0`nlanguage=en`n")
# A sign whose menu is a visible window that comes to the front.
[IO.File]::WriteAllText('C:\t\traysign.cs', 'using System; using System.Drawing; using System.Windows.Forms; static class P { [STAThread] static void Main() { var n = new NotifyIcon { Icon = SystemIcons.Shield, Text = "Made up sign", Visible = true }; Form f = null; n.MouseUp += (s, e) => { if (e.Button != MouseButtons.Right) return; if (f != null) f.Close(); f = new Form { Text = "Made up menu", FormBorderStyle = FormBorderStyle.None, StartPosition = FormStartPosition.Manual, TopMost = true, ShowInTaskbar = false, BackColor = Color.Gold }; f.Bounds = new Rectangle(Cursor.Position.X - 200, Cursor.Position.Y - 260, 202, 262); f.Deactivate += (a, b) => ((Form)a).Hide(); f.Show(); f.Activate(); }; Application.Run(); } }')
& "$env:WINDIR\Microsoft.NET\Framework64\v4.0.30319\csc.exe" /nologo /target:winexe /out:C:\t\traysign.exe C:\t\traysign.cs | Out-Host
$q = [Windows.Forms.Screen]::PrimaryScreen.Bounds; $z = [UIntPtr]::Zero
function Bars { $A::RootElement.FindAll([Windows.Automation.TreeScope]::Children, [Windows.Automation.Condition]::TrueCondition) | ? { $_.Current.ClassName -like 'NorenBar-*' -and $_.Current.Name -eq 'Taskbar' } }
function Box { Bars | ? { $_.Current.BoundingRectangle.Width -gt 60 -and $_.Current.BoundingRectangle.Width -lt $q.Width / 2 } | Select-Object -First 1 }
function Tap($x, $y, $d, $u, $ms) { [K]::SetCursorPos($x, $y) | Out-Null; Start-Sleep -Milliseconds 200; [K]::mouse_event($d, 0, 0, 0, $z); if ($ms) { Start-Sleep -Milliseconds $ms }; [K]::mouse_event($u, 0, 0, 0, $z) }
function Open { if (Box) { return }; $script:h = [IntPtr](Bars | ? { $_.Current.BoundingRectangle.Width -gt $q.Width / 2 } | Select-Object -First 1).Current.NativeWindowHandle; $r = (Named 'Hidden icons').Current.BoundingRectangle; Tap ([int]($r.X + $r.Width / 2)) ([int]($r.Y + $r.Height / 2)) 2 4 60; Until { Box } 3 | Out-Null; Start-Sleep -Milliseconds 300 }
foreach ($v in 'before', 'noren') { $env:NOREN_LOG = "C:\t\stay $v.log"
    Get-Process Noren, traysign -EA 0 | Stop-Process -Force; Start-Sleep 1; Copy-Item "C:\mine\$v.exe" C:\t\Noren.exe -Force; Start-Process C:\t\Noren.exe '--bar'; Start-Sleep 5; Start-Process C:\t\traysign.exe; Start-Sleep 2; $n = @()
    foreach ($ms in 100, 0, 100) { Tap 300 300 2 4 60; Until { !(Box) } 3 | Out-Null; Open; $b = Box; if (!$b) { Say $false "$v no box"; continue }; $script:h = [IntPtr]$b.Current.NativeWindowHandle; $s = Named 'Made up sign'; $r = $s.Current.BoundingRectangle; Tap ([int]($r.X + $r.Width / 2)) ([int]($r.Y + $r.Height / 2)) 8 16 $ms; Start-Sleep 1; $f = [K]::Front(); Start-Sleep 1; $n += [int][bool](Box); Shot "stay $v $($n.Count)"; if ($v -eq 'noren') { Say ($f -like 'WindowsForms*') "its menu is in front: $f" } }
    if ($v -eq 'before') { "     before: the box was still there $n"; continue }
    Say (($n -join '') -eq '111') "the box stays: $n"; Tap 300 300 2 4 60; Say (Until { !(Box) } 3) "a click elsewhere: it goes after $script:took ms"
    # Without a menu it goes when another window comes to the front, as before.
    Open; Say ([bool](Box)) 'it opens again'; Start-Process charmap.exe; Say (Until { !(Box) } 8) 'another window comes: it goes'; Get-Process charmap -EA 0 | Stop-Process -Force; Start-Sleep 1; Open; Key 0x1b; Say (Until { !(Box) } 3) 'Esc: it goes'
}
Get-Process Noren, traysign -EA 0 | Stop-Process -Force; "$script:bad bad"

# What a screen reader gets from the taskbar and can do there, the volume as a number at the wheel, and a program whose icon changes. Only in the throwaway Windows.
. C:\mine\test-tools.ps1
Get-Process Noren, face -EA 0 | Stop-Process -Force; Start-Sleep 1; $env:NOREN_HOME = 'C:\t\homesmall'; md $env:NOREN_HOME -Force | Out-Null; $env:NOREN_LOG = 'C:\t\small.log'; [IO.File]::WriteAllText("$env:NOREN_HOME\set.txt", "key=0`nbutton=0`nfiles=0`nlanguage=en`n")
# Two programs that differ in nothing but their icon.
foreach ($c in 'Red', 'Blue') { $b = New-Object Drawing.Bitmap 64, 64; $g = [Drawing.Graphics]::FromImage($b); $g.Clear([Drawing.Color]::$c); $g.Dispose(); $s = New-Object IO.MemoryStream; $b.Save($s, [Drawing.Imaging.ImageFormat]::Png); $p = $s.ToArray(); $o = New-Object IO.MemoryStream; $w = New-Object IO.BinaryWriter $o; foreach ($n in 0, 1, 1) { $w.Write([uint16]$n) }; foreach ($n in 64, 64, 0, 0) { $w.Write([byte]$n) }; $w.Write([uint16]1); $w.Write([uint16]32); $w.Write([uint32]$p.Length); $w.Write([uint32]22); $w.Write($p); $w.Flush(); [IO.File]::WriteAllBytes("C:\t\$c.ico", $o.ToArray())
    [IO.File]::WriteAllText('C:\t\face.cs', 'using System.Windows.Forms; static class P { static void Main() { var f = new Form(); f.Text = "Made up face"; f.ShowIcon = false; f.StartPosition = FormStartPosition.Manual; f.Left = 100; f.Top = 100; Application.Run(f); } }'); & "$env:WINDIR\Microsoft.NET\Framework64\v4.0.30319\csc.exe" /nologo /target:winexe "/win32icon:C:\t\$c.ico" "/out:C:\t\face $c.exe" C:\t\face.cs | Out-Host }
Copy-Item 'C:\t\face Red.exe' C:\t\face.exe -Force
Copy-Item C:\mine\noren.exe C:\t\Noren.exe -Force; Start-Process C:\t\Noren.exe --quiet; Start-Sleep 3; Start-Process C:\t\Noren.exe '--bar'; Start-Sleep 5; Start-Process C:\t\face.exe; Start-Sleep 4
$q = [Windows.Forms.Screen]::PrimaryScreen.Bounds; $ym = $q.Bottom - 30; $z = [UIntPtr]::Zero
function Bars { $A::RootElement.FindAll([Windows.Automation.TreeScope]::Children, [Windows.Automation.Condition]::TrueCondition) | ? { $_.Current.ClassName -like 'NorenBar-*' } }
function Bar { Bars | ? { $_.Current.Name -eq 'Taskbar' -and $_.Current.BoundingRectangle.Width -gt $q.Width / 2 } | Select-Object -First 1 }
$b = Bar; Say ([bool]$b) 'the taskbar has a name'; if ($b) { $script:h = [IntPtr]$b.Current.NativeWindowHandle }
$t = [Diagnostics.Stopwatch]::StartNew(); $e = All; "     $($e.Count) things in $($t.ElapsedMilliseconds) ms"; $e | % { "     $($_.Current.ControlType.ProgrammaticName -replace 'ControlType.', ''): $($_.Current.Name) / $($_.Current.HelpText)" }
Say (@($e | ? { !$_.Current.Name }).Count -eq 0) 'everything has a name'; foreach ($n in 'Start', 'Sound and network') { Say ([bool](Named $n)) "there: $n" }; $f = $e | ? { $_.Current.HelpText -eq 'Open windows: 1' } | Select-Object -First 1; Say ([bool]$f) "an open program says so: $($f.Current.Name)"
$r = (Named 'Sound and network').Current.BoundingRectangle; $x = [int]($r.X + $r.Width / 2); $hit = $A::FromPoint((New-Object Windows.Point $x, $ym)); Say ($hit.Current.Name -eq 'Sound and network') "what lies under the mouse: $($hit.Current.Name)"
# The wheel over the sound.
function Loud { [int]((Named 'Sound and network').Current.HelpText -replace ' %.*') }; $was = Loud; [K]::SetCursorPos($x, $ym) | Out-Null; Start-Sleep -Milliseconds 200; $up = $was -lt 50; foreach ($i in 1..5) { [K]::mouse_event(0x800, 0, 0, $(if ($up) { 120 } else { -120 }), $z); Start-Sleep -Milliseconds 60 }; Start-Sleep -Milliseconds 500; $now = Loud; Say ([Math]::Abs($now - $was) -eq 10) "the wheel: $was, then $now"; Shot 'small wheel'
$n = @(Get-Content $env:NOREN_LOG | ? { $_ -match '^peek' }).Count; Say ($n -ge 2) "the number was drawn $n times"
# Its icon is another one now.
[K]::SetCursorPos([int]($q.Width / 2), 300) | Out-Null
function Paint { $m = New-Object Drawing.Bitmap $q.Width, 60; $g = [Drawing.Graphics]::FromImage($m); $g.CopyFromScreen(0, $q.Bottom - 60, 0, 0, $m.Size); $g.Dispose(); $r = 0; $l = 0; for ($x = 0; $x -lt $q.Width; $x += 3) { for ($y = 10; $y -lt 50; $y += 5) { $c = $m.GetPixel($x, $y); if ($c.R -gt 230 -and $c.G -lt 40 -and $c.B -lt 40) { $r++ } elseif ($c.B -gt 230 -and $c.G -lt 40 -and $c.R -lt 40) { $l++ } } }; $m.Dispose(); , @($r, $l) }
$c = Paint; Say ($c[0] -gt 8 -and $c[1] -eq 0) "red at first: $c"; Rename-Item C:\t\face.exe 'face old.exe'; Copy-Item 'C:\t\face Blue.exe' C:\t\face.exe; Start-Sleep 3; $c = Paint; "     exchanged, nobody said so: $c"
Add-Type 'using System; using System.Runtime.InteropServices; public static class SN { [DllImport("shell32")] public static extern void SHChangeNotify(int e, uint f, IntPtr a, IntPtr b); }'; foreach ($i in 1..30) { [SN]::SHChangeNotify(0x08000000, 0, [IntPtr]::Zero, [IntPtr]::Zero) }
Say (Until { $c = Paint; $c[1] -gt 8 -and $c[0] -eq 0 } 12) "blue after $script:took ms: $(Paint)"; Start-Sleep 2; Shot 'small face'; $n = @(Get-Content $env:NOREN_LOG | ? { $_ -match '^faces' }).Count; Say ($n -ge 1 -and $n -le 3) "thirty notices, looked $n times"
# What a screen reader can press.
if (Named 'Hidden icons' 3) { Press 'Hidden icons'; Say (Until { @(Bars | ? { $_.Current.BoundingRectangle.Width -gt 60 -and $_.Current.BoundingRectangle.Width -lt $q.Width / 2 -and !$_.Current.IsOffscreen }).Count } 3) 'the box opens'; Shot 'small box'; Press 'Hidden icons' } else { '     no hidden ones here' }
Press 'Start'; Say (Until { [K]::Front() -like 'Noren-*' } 4) "Start opens Noren: $([K]::Front())"; Key 0x1b
Start-Sleep 1; $e = Named 'face*'; if ($e) { $e.GetCurrentPattern([Windows.Automation.InvokePattern]::Pattern).Invoke(); Start-Sleep 1; "     pressed the program: $([K]::Front())" }
Say (@(Get-Process Noren).Count -ge 2) 'all of it still runs'; foreach ($q in Get-Process Noren) { "     $([int]($q.PrivateMemorySize64 / 1MB)) MB, $([int]$q.TotalProcessorTime.TotalMilliseconds) ms" }
Get-Process Noren, face, 'face old' -EA 0 | Stop-Process -Force; "$script:bad bad"

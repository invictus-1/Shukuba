# The real program in the throwaway Windows, with real keys and a real mouse. Everything is made up.
if ($env:USERNAME -ne 'WDAGUtilityAccount') { "only in the throwaway Windows"; exit 1 }
Add-Type -AssemblyName System.Drawing, System.Windows.Forms
Add-Type @'
using System; using System.Runtime.InteropServices; using System.Text;
public static class W { [DllImport("user32")] public static extern bool SetForegroundWindow(IntPtr h); [DllImport("user32")] public static extern IntPtr GetForegroundWindow(); [DllImport("user32")] public static extern void keybd_event(byte v, byte s, uint f, UIntPtr e);
[DllImport("user32")] public static extern bool SetCursorPos(int x, int y); [DllImport("user32")] public static extern void mouse_event(uint f, int x, int y, int d, UIntPtr e); [DllImport("user32")] public static extern bool GetWindowRect(IntPtr h, out R r); [DllImport("user32")] public static extern bool ClientToScreen(IntPtr h, ref P p); [DllImport("user32")] public static extern bool PostMessageW(IntPtr h, uint m, IntPtr w, IntPtr l);
[DllImport("user32")] public static extern bool SetProcessDPIAware(); [DllImport("user32")] public static extern uint GetDpiForWindow(IntPtr h); public struct R { public int l, t, r, b; } public struct P { public int x, y; } }
'@
[W]::SetProcessDPIAware() | Out-Null
$script:bad = 0; function Say($ok, $s) { if ($ok) { "ok   $s" } else { "BAD  $s"; $script:bad++ } }
function Key($v, [switch]$ctrl, [switch]$shift) { $z = [UIntPtr]::Zero; if ($ctrl) { [W]::keybd_event(17, 0, 0, $z) }; if ($shift) { [W]::keybd_event(16, 0, 0, $z) }; $x = if ($v -in 0x2e, 0x25, 0x26, 0x27, 0x28, 0x24, 0x23) { 1 } else { 0 }; [W]::keybd_event($v, 0, $x, $z); [W]::keybd_event($v, 0, $x -bor 2, $z); if ($shift) { [W]::keybd_event(16, 0, 2, $z) }; if ($ctrl) { [W]::keybd_event(17, 0, 2, $z) }; Start-Sleep -Milliseconds 180 }
function Put-Text($s) { [Windows.Forms.SendKeys]::SendWait($s); Start-Sleep -Milliseconds 250 }
function Click($x, $y) { $f = [W]::GetDpiForWindow($h) / 96; $x = [int]($x * $f); $y = [int](($y + 34) * $f); $p = New-Object W+P; $p.x = $x; $p.y = $y; [W]::ClientToScreen($h, [ref]$p) | Out-Null; [W]::SetCursorPos($p.x, $p.y) | Out-Null; Start-Sleep -Milliseconds 80; [W]::mouse_event(2, 0, 0, 0, [UIntPtr]::Zero); [W]::mouse_event(4, 0, 0, 0, [UIntPtr]::Zero); Start-Sleep -Milliseconds 200 }
function Right-Click($x, $y) { $f = [W]::GetDpiForWindow($h) / 96; $p = New-Object W+P; $p.x = [int]($x * $f); $p.y = [int](($y + 34) * $f); [W]::ClientToScreen($h, [ref]$p) | Out-Null; [W]::SetCursorPos($p.x, $p.y) | Out-Null; Start-Sleep -Milliseconds 80; [W]::mouse_event(8, 0, 0, 0, [UIntPtr]::Zero); [W]::mouse_event(16, 0, 0, 0, [UIntPtr]::Zero); Start-Sleep -Milliseconds 300 }
function Shot($n) { $r = New-Object W+R; [W]::GetWindowRect($h, [ref]$r) | Out-Null; $b = New-Object Drawing.Bitmap ($r.r - $r.l), ($r.b - $r.t); $g = [Drawing.Graphics]::FromImage($b); $g.CopyFromScreen($r.l, $r.t, 0, 0, $b.Size); $b.Save("C:\out\$n.png"); $g.Dispose(); $b.Dispose() }
function Start-It($folder) { $script:p = Start-Process C:\mine\kaido.exe -ArgumentList "`"$folder`"" -PassThru; for ($i = 0; $i -lt 60 -and [int64]$p.MainWindowHandle -eq 0; $i++) { Start-Sleep -Milliseconds 100; $p.Refresh() }; $script:h = $p.MainWindowHandle; [W]::SetForegroundWindow($h) | Out-Null; Start-Sleep -Milliseconds 700 }
function Wait-For($s, $f) { for ($i = 0; $i -lt 100; $i++) { if (& $f) { return $true }; Start-Sleep -Milliseconds 100 }; $false }

# The safety tests again, here with symbolic links.
foreach ($t in 'never_through_a_link', 'never_through_a_link_put_there_meanwhile', 'never_the_wrong_folder', 'back_again') { $env:KAIDO_HOME = "C:\t\$t\home"; md $env:KAIDO_HOME -Force | Out-Null; $o = cmd /c "C:\mine\tests.exe --exact safe_test::$t --nocapture 2>&1"; Say ($LASTEXITCODE -eq 0) "$t  $(($o | Select-String 'symbolic|swapped|panicked|left|right') -join '; ')" }
$env:KAIDO_HOME = $null
# The program, with its real home, and a bin on the same drive.
$g = "$env:USERPROFILE\Desktop\Harbor"; $out = 'C:\t\outside'; md "$g\Old copy\deep", "$g\Keep", "$g\With links", $out -Force | Out-Null; 1..5 | % { "stays" > "$out\$_.txt" }
1..4000 | % { [IO.File]::WriteAllText("$g\Old copy\deep\item $_.png", 'x') }; 1..40 | % { [IO.File]::WriteAllText("$g\Keep\k $_.txt", 'x') }; [IO.File]::WriteAllText("$g\one.txt", 'words')
cmd /c mklink /J "$g\With links\way" $out | Out-Null; cmd /c mklink /D "$g\With links\sym" $out | Out-Null
[IO.File]::WriteAllText("$env:LOCALAPPDATA\Kaido\side.txt", "Kaido side 1`ngroup buttons open`n") # the clicks below need the buttons one below the other
$t = [Diagnostics.Stopwatch]::StartNew(); Start-It $g; Say ([int64]$h -ne 0) "it opens, window there after $($t.ElapsedMilliseconds) ms with the waiting"; Say ([W]::GetForegroundWindow() -eq $h) 'it is in front'; Shot 'a folder'
Say ((Start-Process C:\mine\kaido.exe -PassThru).WaitForExit(5000) -and -not $p.HasExited) 'a second start only shows the first one'; [W]::SetForegroundWindow($h) | Out-Null
Put-Text 'one'; Key 0x0d; Key 0x2e; Say (Wait-For 'x' { -not (Test-Path "$g\one.txt") }) 'typed a name, Enter, Delete: gone'; Key 0x5a -ctrl; Say (Wait-For 'x' { (Get-Content "$g\one.txt") -eq 'words' }) 'Ctrl + Z: back'
Key 0x1b; Put-Text 'old'; Key 0x0d; Key 0x2e; Start-Sleep -Milliseconds 600; Shot 'b question'; Say (Test-Path "$g\Old copy") 'a folder asks first'; Key 0x1b; Say (Test-Path "$g\Old copy") 'Esc keeps it'; Key 0x2e; Start-Sleep -Milliseconds 100; Key 0x0d; Say (Wait-For 'x' { -not (Test-Path "$g\Old copy") }) 'Enter deletes it'; Start-Sleep -Milliseconds 900; Shot 'c gone'
Key 0x5a -ctrl; Say (Wait-For 'x' { @(Get-ChildItem "$g\Old copy\deep" -EA 0).Count -eq 4000 }) 'all 4,000 files are back'
Start-Sleep -Milliseconds 800; Key 0x1b; Key 0x1b; Put-Text 'with'; Key 0x0d; Key 0x2e -shift; Start-Sleep -Milliseconds 400; Shot 'd for good'; Key 0x0d; Say (Test-Path "$g\With links") 'Shift + Delete, then Enter: kept, as Keep it is chosen'; Key 0x2e -shift; Key 0x09; Key 0x0d
$home1 = "$env:LOCALAPPDATA\Kaido"; Say (Wait-For 'x' { -not (Test-Path "$g\With links") -and @(Get-ChildItem "$home1\Bin" -Filter *.going).Count -eq 0 }) 'with Tab and Enter: gone for good'; Say (@(Get-ChildItem $out).Count -eq 5) 'what its links led to is still there'
# Ended by force in the middle of freeing the space: the next start goes on with it.
Start-Sleep -Milliseconds 500; Key 0x1b; Key 0x1b; Put-Text 'old'; Key 0x0d; Key 0x2e -shift; Key 0x09; Key 0x0d; Start-Sleep -Milliseconds 150; Stop-Process -Id $p.Id -Force; Start-Sleep -Milliseconds 300
$left = @(Get-ChildItem "$home1\Bin" -Recurse -File -EA 0).Count; $there = Test-Path "$g\Old copy"; "     ended by force: $left files left in the bin, folder still in its place: $there"
Start-It $g; Shot 'e after a crash'; Say (Wait-For 'x' { @(Get-ChildItem "$home1\Bin").Count -eq 0 }) 'the next start clears the rest'; Say ((Test-Path "$g\Old copy") -eq $there) 'and touches nothing else'
# With the mouse: the bin, a place, the closing cross.
Put-Text 'keep'; Key 0x0d; Key 0x2e; Key 0x0d; Start-Sleep -Milliseconds 700; Click 90 544; Shot 'f bin'; Click 270 132; Say (Wait-For 'x' { Test-Path "$g\Keep\k 1.txt" }) 'Put back with the mouse'
# Names and places, and pictures.
Start-Sleep -Milliseconds 800; Key 0x1b; Key 0x1b; Put-Text 'one'; Key 0x0d; Key 0x71; Put-Text 'two'; Key 0x0d; Say (Wait-For 'x' { (Test-Path "$g\two.txt") -and -not (Test-Path "$g\one.txt") }) 'F2: a new name, the ending stays'
Start-Sleep -Milliseconds 600; Key 0x58 -ctrl; Put-Text 'keep'; Key 0x0d; Key 0x0d; Start-Sleep -Milliseconds 800; Shot 'g there'; Key 0x56 -ctrl; Say (Wait-For 'x' { (Test-Path "$g\Keep\two.txt") -and -not (Test-Path "$g\two.txt") }) 'Ctrl + X, into a folder, Ctrl + V: moved'
Start-Sleep -Milliseconds 600; Key 0x5a -ctrl; Say (Wait-For 'x' { Test-Path "$g\two.txt" }) 'Ctrl + Z: moved back'; Start-Sleep -Milliseconds 600; Key 0x5a -ctrl; Say (Wait-For 'x' { Test-Path "$g\one.txt" }) 'and its old name again'
Start-Sleep -Milliseconds 600; Key 0x4e -ctrl -shift; Start-Sleep -Milliseconds 800; Put-Text 'Maps'; Key 0x0d; Say (Wait-For 'x' { Test-Path "$g\Keep\Maps" }) 'a new folder with a name'
$b = New-Object Drawing.Bitmap 3000, 2000; $q = [Drawing.Graphics]::FromImage($b); $q.Clear([Drawing.Color]::SteelBlue); $q.FillEllipse([Drawing.Brushes]::Gold, 800, 400, 1300, 1200); foreach ($i in 1..30) { $b.Save("$g\Keep\photo $i.jpg", [Drawing.Imaging.ImageFormat]::Jpeg) }; $q.Dispose(); $b.Dispose()
Key 0x74; Start-Sleep -Milliseconds 600; Key 0x32 -ctrl; Put-Text '.jpg'; Start-Sleep -Milliseconds 1500; Shot 'h pictures'; Key 0x1b; Key 0x08; Start-Sleep -Milliseconds 700; Put-Text 'photo'; Key 0x0d -ctrl; Start-Sleep -Milliseconds 1200; Shot 'j below'; Key 0x0d; Start-Sleep -Milliseconds 300; Key 0x2e; Start-Sleep -Milliseconds 400; Say (@(Get-ChildItem "$g\Keep" -Filter *.jpg).Count -eq 30) 'found below, and nothing is deleted from there'; Key 0x1b; Right-Click 420 200; Shot 'i menu'; Key 0x1b
# Properties and the space view: only looking, nothing may change.
function Alt-Enter { $z = [UIntPtr]::Zero; [W]::keybd_event(18, 0, 0, $z); [W]::keybd_event(13, 0, 0, $z); [W]::keybd_event(13, 0, 2, $z); [W]::keybd_event(18, 0, 2, $z); Start-Sleep -Milliseconds 500 }
$before = @(Get-ChildItem $g -Recurse -Force).Count; Key 0x1b; Put-Text 'harbor'; Key 0x0d; Alt-Enter; Shot 'k properties'; Key 0x1b; Click 90 578; Start-Sleep -Milliseconds 900; Shot 'l space'; Key 0x28; Key 0x0d; Start-Sleep -Milliseconds 300; Key 0x28; Key 0x2e; Shot 'm inside'; Key 0x0d; Key 0x1b; Key 0x1b; Key 0x1b; Say (@(Get-ChildItem $g -Recurse -Force).Count -eq $before -and -not $p.HasExited) 'Properties and the space view change nothing'
[W]::PostMessageW($h, 0x10, [IntPtr]::Zero, [IntPtr]::Zero) | Out-Null; Say ($p.WaitForExit(6000)) "it closes (code $($p.ExitCode))"; Say (-not (Test-Path "$home1\Problems\open.txt")) 'and says so in its log'
"--- problem log"; Get-Content -Encoding UTF8 "$home1\Problems\problems.txt" -EA 0
"$script:bad bad"

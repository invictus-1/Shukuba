# The search on all drives in the throwaway Windows, with real keys and a real mouse. Everything is made up.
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


# What the search found is proved on the drive: it goes to the folder of the file and gives the file a new name there.
md C:\t -Force | Out-Null; "create vdisk file=C:\t\d.vhdx maximum=3000 type=expandable`nselect vdisk file=C:\t\d.vhdx`nattach vdisk`ncreate partition primary`nformat fs=ntfs quick label=Harbour`nassign letter=V" | Set-Content C:\t\d.txt; diskpart /s C:\t\d.txt | Out-Null
$n = "$env:LOCALAPPDATA\Kaido\Names\V.names"; $g = "V:\Harbor"; md "$g\a\b\c" -Force | Out-Null; [IO.File]::WriteAllText("$g\a\b\c\zebrafish first.txt", 'x')
function Search-And-Name($word, $new) { Key 0x46 -ctrl -shift; Key 0x08 -ctrl; Put-Text $word; Start-Sleep -Milliseconds 700; Key 0x0d; Shot "found $word"; Key 0x0d -ctrl; Start-Sleep -Milliseconds 900; Key 0x71; Put-Text $new; Key 0x0d; Start-Sleep -Milliseconds 500 }
# On C: in there, merely opening a folder counts as a change, so what is followed is tried on a small drive of its own.
$first = $true
1..3000 | % { md "$g\many\m $_\n" -Force | Out-Null; [IO.File]::WriteAllText("$g\many\m $_\item $_.dll", 'x') }
function Journal { $o = (fsutil usn queryjournal V: 2>&1 | Out-String) -split "`n" | Select-String 'First Usn|Next Usn|Maximum Size|Error'; "     the drive's list of changes: " + (($o | % { "$_".Trim() }) -join ', ') }
Journal; if ($first) { fsutil usn createjournal m=33554432 a=8388608 V: | Out-Null } else { fsutil usn deletejournal /d V: | Out-Null; Start-Sleep 2 }; Journal
function New-List($w) { $r = $false; for ($i = 0; -not $r -and $i -lt 12; $i++) { $r = Wait-For 'x' { (Test-Path $n) -and (Get-Item $n).LastWriteTime -gt $w } }; $r }
$t = [Diagnostics.Stopwatch]::StartNew(); Start-It $g; Key 0x46 -ctrl -shift; Shot 'a first'; $r = Wait-For 'x' { Test-Path $n }; for ($i = 0; -not $r -and $i -lt 9; $i++) { $r = Wait-For 'x' { Test-Path $n } }; Say $r "the first list is there after $([int]$t.Elapsed.TotalSeconds) s, $([int]((Get-Item $n -EA 0).Length / 1MB)) MB"
Start-Sleep 1; Search-And-Name 'zebrafish' 'one'; Say (Test-Path "$g\a\b\c\one.txt") 'finds a file and goes to it'
[IO.File]::WriteAllText("$g\a\b\giraffe new.txt", 'x'); Start-Sleep 3; Search-And-Name 'giraffe' 'two'; Say (Test-Path "$g\a\b\two.txt") 'a file made a moment ago is found'
Rename-Item "$g\a\b" 'called anew'; md "$g\moved" | Out-Null; Move-Item "$g\a\called anew" "$g\moved\"; [IO.File]::WriteAllText("$g\moved\called anew\c\penguin.txt", 'x'); Start-Sleep 3; Search-And-Name 'penguin' 'three'; Say (Test-Path "$g\moved\called anew\c\three.txt") 'in a folder that was renamed and moved'
Key 0x46 -ctrl -shift; Key 0x08 -ctrl; Put-Text '.dll'; Start-Sleep 1; Shot 'b dll'; $p.Refresh(); $c = $p.TotalProcessorTime.TotalMilliseconds; Start-Sleep 5; $p.Refresh(); $c = [int]($p.TotalProcessorTime.TotalMilliseconds - $c); "     five seconds with nothing typed, while C: is still being read: $c ms of processor, $([int]($p.WorkingSet64 / 1MB)) MB, $($p.HandleCount) handles"
$p.CloseMainWindow() | Out-Null; Say ($p.WaitForExit(6000)) 'it closes with the search open'
[IO.File]::WriteAllText("$g\while closed octopus.txt", 'x'); Start-It $g; Search-And-Name 'octopus' 'four'; Say (Test-Path "$g\four.txt") 'made while Kaido was closed: found at once from the kept list'; $p.CloseMainWindow() | Out-Null; $p.WaitForExit(6000) | Out-Null
Journal
Say (-not (Get-ItemProperty HKCU:\Software\Microsoft\Windows\CurrentVersion\Run -EA 0).Kaido -and -not (Test-Path HKCU:\Software\Classes\Folder\shell\open)) 'nothing was entered in Windows'; $p.CloseMainWindow() | Out-Null; $p.WaitForExit(6000) | Out-Null
Get-Content "$env:LOCALAPPDATA\Kaido\Problems\*" -EA 0 | Select-Object -Last 5 | % { "     $_".Substring(0, [Math]::Min(200, "     $_".Length)) }
"$($script:bad) bad"

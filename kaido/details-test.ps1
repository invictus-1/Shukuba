# The box at the mouse, the fuller preview and Properties, with a real window, the real helper and Windows' clipboard. Only in the throwaway Windows.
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


Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes
function Named($s) { foreach ($i in 1..20) { $e = [Windows.Automation.AutomationElement]::FromHandle($h).FindAll('Descendants', [Windows.Automation.Condition]::TrueCondition) | ? { $_.Current.Name -like $s } | Select-Object -First 1; if ($e) { return $e }; Start-Sleep -Milliseconds 100 }; Say $false "no button $s" }
function Press($s) { $e = Named $s; if ($e) { $e.GetCurrentPattern([Windows.Automation.InvokePattern]::Pattern).Invoke(); Start-Sleep -Milliseconds 700 } }
function Words { ([Windows.Automation.AutomationElement]::FromHandle($h).FindAll('Descendants', [Windows.Automation.Condition]::TrueCondition) | % { $_.Current.Name }) -join ' | ' }
md C:\t\Harbour\Boats\Old -Force | Out-Null; foreach ($i in 1..7) { [IO.File]::WriteAllBytes("C:\t\Harbour\Boats\Old\boat $i.bin", (New-Object byte[] ($i * 1000))) }
Copy-Item C:\mine\photo.jpg 'C:\t\Harbour\Evening.jpg'; Copy-Item C:\mine\song.mp3 'C:\t\Harbour\Low tide.mp3'; Copy-Item C:\mine\film.mp4 C:\t\Harbour\Quay.mp4; Copy-Item C:\mine\paper.pdf C:\t\Harbour\Tides.pdf; Copy-Item C:\mine\letter.docx C:\t\Harbour\Letter.docx; Copy-Item "$env:SystemRoot\System32\find.exe" C:\t\Harbour\Pad.exe; Set-Content C:\t\Harbour\Notes.txt 'Low water at six.'
Start-It 'C:\t\Harbour'; $f = [W]::GetDpiForWindow($h) / 96
function Spot($s) { $r = (Named $s).Current.BoundingRectangle; $p = New-Object W+P; [W]::ClientToScreen($h, [ref]$p) | Out-Null; $p.x = [int]$r.Left; $p.y = [int]($r.Top + $r.Height / 2); $p }
function Down($x, $y) { [W]::SetCursorPos($x, $y) | Out-Null; Start-Sleep -Milliseconds 60; [W]::mouse_event(2, 0, 0, 0, [UIntPtr]::Zero) }; function Up { [W]::mouse_event(4, 0, 0, 0, [UIntPtr]::Zero) }
function Tap($x, $y) { Down $x $y; Start-Sleep -Milliseconds 30; Up }
function Box { $r = New-Object W+R; [W]::GetWindowRect($h, [ref]$r) | Out-Null; $b = New-Object Drawing.Bitmap ($r.r - $r.l), ($r.b - $r.t); $g = [Drawing.Graphics]::FromImage($b); $g.CopyFromScreen($r.l, $r.t, 0, 0, $b.Size); $g.Dispose(); $b }
# How much of the picture changed: the box at the mouse is a few thousand points.
function Differs($a, $b) { $n = 0; for ($y = 0; $y -lt $a.Height; $y += 4) { for ($x = 0; $x -lt $a.Width; $x += 4) { if ($a.GetPixel($x, $y) -ne $b.GetPixel($x, $y)) { $n++ } } }; $n }
function Helpers { @(Get-CimInstance Win32_Process -Filter "Name='kaido.exe'" | ? { $_.CommandLine -like '*--pictures*' }).Count }
Start-Sleep -Milliseconds 1500; $n = 0
foreach ($w in 'Evening.jpg', 'Low tide.mp3', 'Quay.mp4', 'Letter.docx', 'Pad.exe', 'Boats') { $n++; $q = Spot "$w*"; $x = [int]($q.x + 60 * $f); [W]::SetCursorPos($x - 9, $q.y) | Out-Null; Start-Sleep -Milliseconds 30; [W]::SetCursorPos($x, $q.y) | Out-Null; Start-Sleep -Milliseconds 260; $a = Box; $t = [Diagnostics.Stopwatch]::StartNew(); $d = 0; while ($t.ElapsedMilliseconds -lt 2500 -and $d -lt 300) { Start-Sleep -Milliseconds 40; $b = Box; $d = Differs $a $b }; $ms = $t.ElapsedMilliseconds + 260; Start-Sleep -Milliseconds 300; Shot "1 box $n"; Say ($d -ge 300) "$w has its box after about $ms ms ($d points)"; [W]::SetCursorPos($x + 30, $q.y) | Out-Null; Start-Sleep -Milliseconds 260; $c = Box; $d = Differs $a $c; Say ($d -lt 300) "and it is gone at once with a movement ($d)" }
Say ((Helpers) -ge 1) 'the files were read by the helper'
# The preview, then Properties.
$q = Spot 'Evening.jpg*'; Tap ([int]($q.x + 300 * $f)) $q.y; Start-Sleep -Milliseconds 300; [W]::keybd_event(18, 0, 0, [UIntPtr]::Zero); Key 0x50; [W]::keybd_event(18, 0, 2, [UIntPtr]::Zero); Start-Sleep -Milliseconds 1500; Shot '2 preview'; $s = Words; Say ($s -like '*Harbour Works HW-5*' -and $s -like '*1/250 s*') 'the preview has the camera and the exposure'
foreach ($w in 'Evening.jpg', 'Pad.exe', 'Quay.mp4', 'Boats') { $q = Spot "$w*"; Tap ([int]($q.x + 300 * $f)) $q.y; Start-Sleep -Milliseconds 200; $t = [Diagnostics.Stopwatch]::StartNew(); [W]::keybd_event(18, 0, 0, [UIntPtr]::Zero); Key 0x0d; [W]::keybd_event(18, 0, 2, [UIntPtr]::Zero); $want = @{ 'Evening.jpg' = '*Harbour Works HW-5*'; 'Pad.exe' = '*Microsoft*it holds*'; 'Quay.mp4' = '*H.264*'; 'Boats' = '*7 files*' }[$w]; $ok = Wait-For 'x' { (Words) -like $want }; Say $ok "Properties of $w after $($t.ElapsedMilliseconds) ms"; Start-Sleep -Milliseconds 300; Shot "3 properties $w"
  if ($w -eq 'Pad.exe') { [Windows.Forms.Clipboard]::SetText("SHA256: $((Get-FileHash C:\t\Harbour\Pad.exe).Hash)"); Press 'Checksums'; Say (Wait-For 'x' { (Words) -like '*It is the one you copied*SHA-256*' }) 'the checksum on the clipboard is recognised'; Shot '4 checksum'; [Windows.Forms.Clipboard]::SetText('0' * 64); Say (Wait-For 'x' { (Words) -like "*isn't the one you copied*" }) 'and another one as well'; Key 0x43 -ctrl; Start-Sleep -Milliseconds 500; $c = [Windows.Forms.Clipboard]::GetText(); Say ($c -like '*BLAKE3: *' -and $c -like '*Microsoft*') 'Ctrl + C copies all of it' }
  Key 0x1b; Start-Sleep -Milliseconds 300 }
# A file that somebody else changes meanwhile can be renamed and deleted: Kaidō holds none of them.
$ok = $true; foreach ($w in 'Evening.jpg', 'Low tide.mp3', 'Quay.mp4', 'Tides.pdf', 'Letter.docx', 'Pad.exe') { try { Move-Item "C:\t\Harbour\$w" "C:\t\$w" -EA Stop } catch { $ok = $false; "     $w $_" } }; Say $ok 'no file is held'
$p.CloseMainWindow() | Out-Null; Say (Wait-For 'x' { $p.HasExited -and (Helpers) -eq 0 }) 'closed, and the helper with it'
Get-Content "$env:LOCALAPPDATA\Kaido\Problems\*" -EA 0 | Select-Object -Last 5 | % { "     $_" }
"$($script:bad) bad"

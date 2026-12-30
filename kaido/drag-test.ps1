# Only in the throwaway Windows.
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

# Dragging with a real mouse: Kaidō on the left, Explorer on the right. Everything is made up.
Add-Type @'
using System; using System.Runtime.InteropServices; using System.Text; public static class M { [DllImport("user32")] public static extern bool MoveWindow(IntPtr h, int x, int y, int w, int g, bool r); [DllImport("user32")] public static extern void mouse_event(uint f, int x, int y, int d, UIntPtr e); [DllImport("user32")] public static extern bool SetCursorPos(int x, int y); [DllImport("user32")] public static extern bool ShowWindow(IntPtr h, int n);
delegate bool Each(IntPtr h, IntPtr l); [DllImport("user32")] static extern bool EnumWindows(Each e, IntPtr l); [DllImport("user32", CharSet = CharSet.Unicode)] static extern int GetClassNameW(IntPtr h, StringBuilder s, int n); [DllImport("user32")] static extern bool IsWindowVisible(IntPtr h);
public static IntPtr Folder() { IntPtr r = IntPtr.Zero; EnumWindows((h, l) => { var a = new StringBuilder(99); GetClassNameW(h, a, 99); if (a.ToString() == "CabinetWClass" && IsWindowVisible(h)) r = h; return true; }, IntPtr.Zero); return r; } }
'@
Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes, WindowsBase
$z = [UIntPtr]::Zero; $wa = [Windows.Forms.Screen]::PrimaryScreen.WorkingArea
function Glide($a, $b, [switch]$ctrl) { [M]::SetCursorPos($a[0], $a[1]) | Out-Null; Start-Sleep -Milliseconds 150; [M]::mouse_event(2, 0, 0, 0, $z); Start-Sleep -Milliseconds 120; if ($ctrl) { [W]::keybd_event(17, 0, 0, $z) }; foreach ($i in 1..16) { [M]::SetCursorPos([int]($a[0] + ($b[0] - $a[0]) * $i / 16), [int]($a[1] + ($b[1] - $a[1]) * $i / 16)) | Out-Null; [M]::mouse_event(1, 1, 0, 0, $z); [M]::mouse_event(1, -1, 0, 0, $z); Start-Sleep -Milliseconds 35 }; Start-Sleep -Milliseconds 350 }
function Let-Go([switch]$ctrl) { [M]::mouse_event(4, 0, 0, 0, $z); Start-Sleep -Milliseconds 150; if ($ctrl) { [W]::keybd_event(17, 0, 2, $z) }; Start-Sleep -Milliseconds 700 }
# The name in a row of Kaidō (beside it a box would begin), counted from 0, and a file in Explorer by its name.
function Row($i) { $f = [W]::GetDpiForWindow($h) / 96; $q = New-Object W+P; $q.x = [int](288 * $f); $q.y = [int]((155 + 32 * $i) * $f); [W]::ClientToScreen($h, [ref]$q) | Out-Null; , @($q.x, $q.y) }
function Theirs($n) { $r = [Windows.Automation.AutomationElement]::FromHandle($e); $c = New-Object Windows.Automation.PropertyCondition ([Windows.Automation.AutomationElement]::NameProperty), $n; for ($i = 0; $i -lt 20; $i++) { $x = $r.FindAll('Descendants', $c) | ? { $_.Current.ControlType.ProgrammaticName -match 'ListItem|Edit' } | Select-Object -First 1; if ($x) { $b = $x.Current.BoundingRectangle; return , @([int]($b.X + [Math]::Min(60, $b.Width / 2)), [int]($b.Y + $b.Height / 2)) }; Start-Sleep -Milliseconds 200 }; "     not found in Explorer: $n" | Out-Host; , @(0, 0) }
function Screen($n) { $b = New-Object Drawing.Bitmap $wa.Width, $wa.Height; $g = [Drawing.Graphics]::FromImage($b); $g.CopyFromScreen(0, 0, 0, 0, $b.Size); $b.Save("C:\out\$n.png"); $g.Dispose(); $b.Dispose() }
$k = 'C:\t\Kai'; $x = 'C:\t\Exp'; md "$k\Boxes", $x, 'C:\t\Desk' -Force | Out-Null; foreach ($n in 'a one', 'b two', 'c three') { Set-Content "$k\$n.txt" $n }; foreach ($n in 'guest', 'visitor') { Set-Content "$x\$n.txt" $n }; md "$env:USERPROFILE\Desktop\Zz harbour" -Force | Out-Null
'--- a folder on the desktop, before'; 
Start-Process explorer.exe $x; for ($i = 0; $i -lt 50 -and [M]::Folder() -eq 0; $i++) { Start-Sleep -Milliseconds 100 }; Start-Sleep 1; $e = [M]::Folder(); $half = [int]($wa.Width / 2); [M]::MoveWindow($e, $half, 0, $half, $wa.Height - 10, $true) | Out-Null
Start-It $k; [M]::MoveWindow($h, 0, 0, $half, $wa.Height - 10, $true) | Out-Null; Start-Sleep -Milliseconds 500; Screen 'a side by side'
'--- inside Kaidō'; Glide (Row 1) (Row 0); Screen 'b over a folder'; Let-Go; Say ((Test-Path "$k\Boxes\a one.txt") -and -not (Test-Path "$k\a one.txt")) 'dragged onto a folder: moved'; Key 0x5A -ctrl; Start-Sleep -Milliseconds 700; Say (Test-Path "$k\a one.txt") 'Ctrl + Z: back'
Glide (Row 1) (Row 0) -ctrl; Screen 'c with Ctrl'; Let-Go -ctrl; Say ((Wait-For 'x' { Test-Path "$k\Boxes\a one.txt" }) -and (Test-Path "$k\a one.txt")) 'with Ctrl: copied'; Start-Sleep -Milliseconds 400
Glide (Row 1) (Row 3); Let-Go; Say (@(Get-ChildItem $k -File).Count -eq 3) 'let go over another file: nothing happens'
'--- from Kaidō to Explorer'; $t = Theirs 'guest'; if ($t[0] -eq 0) { $t = Theirs 'guest.txt' }; $empty = @(($half + [int]($half / 2)), [int]($wa.Height * 0.75)); Glide (Row 2) $empty; Screen 'd over Explorer'; Let-Go; Say ((Wait-For 'x' { Test-Path "$x\b two.txt" }) -and -not (Test-Path "$k\b two.txt")) 'Explorer moved it'
[W]::SetForegroundWindow($h) | Out-Null; Start-Sleep -Milliseconds 600; Glide (Row 1) $empty -ctrl; Let-Go -ctrl; Say ((Wait-For 'x' { Test-Path "$x\a one.txt" }) -and (Test-Path "$k\a one.txt")) 'with Ctrl: Explorer copied it'
'--- from Explorer to Kaidō'; $mine = Row 7; [W]::SetForegroundWindow($e) | Out-Null; Start-Sleep -Milliseconds 600; Glide $t $mine; Screen 'e over Kaido'; Let-Go; Say ((Wait-For 'x' { Test-Path "$k\guest.txt" }) -and -not (Test-Path "$x\guest.txt")) 'moved'; $v = Theirs 'visitor'; if ($v[0] -eq 0) { $v = Theirs 'visitor.txt' }; Glide $v $mine -ctrl; Let-Go -ctrl; Say ((Wait-For 'x' { Test-Path "$k\visitor.txt" }) -and (Test-Path "$x\visitor.txt")) 'with Ctrl: copied'; Start-Sleep -Milliseconds 500; Screen 'f after'
Say ((Get-Content "$k\guest.txt") -eq 'guest' -and (Get-Content "$k\visitor.txt") -eq 'visitor' -and -not $p.HasExited) 'the right files, and Kaidō is still there'
'--- a folder on the desktop, with the switch on'; Start-Process C:\mine\kaido.exe; $p.CloseMainWindow() | Out-Null; $p.WaitForExit(3000) | Out-Null; foreach ($q in 'Directory', 'Drive') { New-Item "HKCU:\Software\Classes\$q\shell\kaido\command" -Force -Value '"C:\mine\kaido.exe" --open "%1"' | Out-Null; Set-Item "HKCU:\Software\Classes\$q\shell" kaido }
Add-Type @"
using System; using System.Runtime.InteropServices; public static class N { [DllImport("shell32")] public static extern void SHChangeNotify(int e, uint f, IntPtr a, IntPtr b); }
"@
function Twice($n) {
    Get-Process kaido -EA 0 | % { $_.CloseMainWindow() | Out-Null }; $x = [M]::Folder(); if ($x -ne 0) { [W]::PostMessageW($x, 0x10, [IntPtr]::Zero, [IntPtr]::Zero) | Out-Null }; Start-Sleep 1; (New-Object -ComObject Shell.Application).MinimizeAll(); Start-Sleep 1
    # The icon's place, asked of the desktop: where it lies differs from Windows to Windows.
    $q = $null; $w = [Windows.Automation.AutomationElement]; for ($i = 0; !$q -and $i -lt 30; $i++) { $k0 = $w::RootElement.FindFirst('Children', (New-Object Windows.Automation.PropertyCondition ($w::ClassNameProperty), 'Progman')); if ($k0) { $q = $k0.FindFirst('Descendants', (New-Object Windows.Automation.PropertyCondition ($w::NameProperty), 'Zz harbour')) }; if (!$q) { Start-Sleep -Milliseconds 200 } }; if (!$q) { return 'the icon is not there' }; $o = $q.Current.BoundingRectangle
    [M]::SetCursorPos([int]($o.X + $o.Width / 2), [int]($o.Y + 30)) | Out-Null; Start-Sleep -Milliseconds 200; foreach ($q in 1, 2) { [M]::mouse_event(2, 0, 0, 0, $z); [M]::mouse_event(4, 0, 0, 0, $z); Start-Sleep -Milliseconds 60 }
    $who = 'nobody'; for ($i = 0; $i -lt 50; $i++) { if (@(Get-Process kaido -EA 0 | ? MainWindowTitle -like 'Zz harbour*').Count) { $who = 'Kaidō'; break }; if ([M]::Folder() -ne 0) { $who = 'Explorer'; break }; Start-Sleep -Milliseconds 100 }; Start-Sleep -Milliseconds 500; Screen "g desktop $n"; "     $n -> $who"
}
Twice 'Windows not told'; [N]::SHChangeNotify(0x08000000, 0, [IntPtr]::Zero, [IntPtr]::Zero); Start-Sleep 2; $r = Twice 'Windows told'; $r
if ($r -notlike '*Kaid*') { Stop-Process -Name explorer -Force; Start-Sleep 4; if (!(Get-Process explorer -EA 0)) { Start-Process explorer.exe; Start-Sleep 4 }; $r2 = Twice 'desktop started anew'; $r2; New-Item 'HKCU:\Software\Classes\Folder\shell\kaido\command' -Force -Value '"C:\mine\kaido.exe" --open "%1"' | Out-Null; Set-Item 'HKCU:\Software\Classes\Folder\shell' kaido; [N]::SHChangeNotify(0x08000000, 0, [IntPtr]::Zero, [IntPtr]::Zero); Start-Sleep 2; Twice 'also for the class Folder' }
Say ($r -like '*Kaid*') 'a double click on the desktop opens it in Kaidō'
"$($script:bad) bad"

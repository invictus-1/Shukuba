# The menu, the box and the path. Only in the throwaway Windows.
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


Add-Type @'
using System; using System.Runtime.InteropServices;
public static class S { delegate bool Each(IntPtr h, IntPtr l); [DllImport("user32")] static extern bool EnumWindows(Each e, IntPtr l); [DllImport("user32", CharSet = CharSet.Unicode)] static extern int GetClassNameW(IntPtr h, System.Text.StringBuilder s, int n); [DllImport("user32", CharSet = CharSet.Unicode)] static extern int InternalGetWindowText(IntPtr h, System.Text.StringBuilder s, int n); [DllImport("user32")] static extern bool IsWindowVisible(IntPtr h);
public static string[] Folders() { var v = new System.Collections.Generic.List<string>(); EnumWindows((h, l) => { var a = new System.Text.StringBuilder(200); GetClassNameW(h, a, 200); if (a.ToString() == "CabinetWClass" && IsWindowVisible(h)) { InternalGetWindowText(h, a, 200); v.Add(h.ToInt64() + "|" + a); } return true; }, IntPtr.Zero); return v.ToArray(); }
 [DllImport("shell32", CharSet = CharSet.Unicode)] static extern int SHParseDisplayName(string n, IntPtr b, out IntPtr p, uint a, out uint o); [DllImport("shell32")] static extern int SHOpenFolderAndSelectItems(IntPtr f, uint n, IntPtr[] v, uint x); [DllImport("ole32")] static extern int CoInitialize(IntPtr p);
public static int Reveal(string f) { int r = 0; var t = new System.Threading.Thread(() => { CoInitialize(IntPtr.Zero); IntPtr p; uint o; SHParseDisplayName(f, IntPtr.Zero, out p, 0, out o); r = SHOpenFolderAndSelectItems(p, 0, null, 0); }); t.SetApartmentState(System.Threading.ApartmentState.STA); t.Start(); t.Join(6000); return r; }
[DllImport("ntdll")] public static extern int NtSuspendProcess(IntPtr h); [DllImport("ntdll")] public static extern int NtResumeProcess(IntPtr h);
[DllImport("advapi32", CharSet = CharSet.Unicode)] static extern int RegCreateKeyExW(IntPtr h, string k, int r, string c, int o, int a, IntPtr s, out IntPtr x, out int d);
public static int Lasting(string k) { IntPtr x; int d; return RegCreateKeyExW((IntPtr)unchecked((int)0x80000001), k, 0, null, 0, 0xf003f, IntPtr.Zero, out x, out d); } }
'@
$c = 'HKCU:\Software\Classes'; $kinds = 'Directory', 'Drive'
function In-Place { @($kinds | Where-Object { (Get-Item "$c\$_\shell" -EA 0) -and (Get-Item "$c\$_\shell").GetValue('') -eq 'kaido' -and (Test-Path "$c\$_\shell\kaido\command") }).Count }; function Leftovers { @($kinds | Where-Object { Test-Path "$c\$_" }).Count }; function Asks { [bool](Get-ItemProperty 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run' -Name Kaido -EA 0) }
$sh = New-Object -ComObject Shell.Application; $ws = New-Object -ComObject WScript.Shell
Add-Type @'
using System; using System.Runtime.InteropServices; public static class O { [DllImport("shell32", CharSet = CharSet.Unicode)] static extern IntPtr ShellExecuteW(IntPtr h, string v, string f, string p, string d, int s); [DllImport("ole32")] static extern int CoInitialize(IntPtr p);
public static void Run(string verb, string f) { var t = new System.Threading.Thread(() => { CoInitialize(IntPtr.Zero); ShellExecuteW(IntPtr.Zero, verb, f, null, null, 1); }); t.IsBackground = true; t.SetApartmentState(System.Threading.ApartmentState.STA); t.Start(); t.Join(4000); } }
'@
function Kaido { Get-Process kaido -EA 0 | Where-Object { $_.MainWindowTitle } | Select-Object -First 1 }
function Ex { [S]::Folders() }
function Fresh { foreach ($w in @(Ex)) { [W]::PostMessageW([IntPtr]([int64]($w -split '\|')[0]), 0x10, [IntPtr]::Zero, [IntPtr]::Zero) | Out-Null }; $k = Kaido; if ($k) { $k.CloseMainWindow() | Out-Null; $k.WaitForExit(4000) | Out-Null }; Start-Sleep -Milliseconds 400 }
# Who shows the folder, and after how long.
function Who($do, $ms = 6000) { $t = [Diagnostics.Stopwatch]::StartNew(); $was = (Kaido).MainWindowTitle; & $do | Out-Null; while ($t.ElapsedMilliseconds -lt $ms) { $e = @(Ex).Count; $k = Kaido; if ($e) { $script:took = $t.ElapsedMilliseconds; Start-Sleep -Milliseconds 300; $x = @(Ex)[0]; return "Explorer: $(($x -split '\|')[1] -replace ' - File Explorer$')" }; if ($k -and $k.MainWindowTitle -ne $was) { $script:took = $t.ElapsedMilliseconds; Start-Sleep -Milliseconds 300; return "Kaido: $((Kaido).MainWindowTitle -replace ' - Kaid.*$')" }; Start-Sleep -Milliseconds 20 }; 'nobody' }
function Check($want, $name, $do, $ms = 6000) { $w = Who $do $ms; Say ($w -like $want) "$name -> $w ($took ms)" }
Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes
# A button by what a screen reader hears, wherever it is drawn.
function Named($s) { foreach ($i in 1..20) { $e = [Windows.Automation.AutomationElement]::FromHandle($h).FindAll('Descendants', [Windows.Automation.Condition]::TrueCondition) | ? { $_.Current.Name -like $s } | Select-Object -First 1; if ($e) { return $e }; Start-Sleep -Milliseconds 100 }; Say $false "no button $s" }
function Press($s) { $e = Named $s; if ($e) { $e.GetCurrentPattern([Windows.Automation.InvokePattern]::Pattern).Invoke(); Start-Sleep -Milliseconds 700 } }
function Speak-It($s) { $e = Named $s; if ($e) { $e.GetCurrentPattern([Windows.Automation.SelectionItemPattern]::Pattern).Select(); Start-Sleep -Milliseconds 500 } }
function Switch-It { Start-It 'C:\t'; Press 'Settings'; Speak-It 'With Windows'; Press "Kaidō in Explorer's place: *" }
function Entry { "$((Get-Item "$c\Directory\shell\kaido" -EA 0).GetValue('')), $((Get-Item "$c\Drive\shell\kaido" -EA 0).GetValue(''))" }
function End-All { Get-Process kaido -EA 0 | Stop-Process -Force; Start-Sleep -Milliseconds 500 }
function Closed-Box { [Windows.Forms.SendKeys]::SendWait('{ESC}'); Start-Sleep -Milliseconds 300 }

$d = 'C:\t\Harbour & 100% [new]'; md $d, 'C:\t\second', 'C:\t\third' -Force | Out-Null; foreach ($i in 1..60) { Set-Content -LiteralPath "$d\b $i.txt" x }; Compress-Archive -LiteralPath "$d\b 1.txt" C:\t\pack.zip
function Win-E { $z = [UIntPtr]::Zero; [W]::keybd_event(0x5B, 0, 0, $z); [W]::keybd_event(0x45, 0, 0, $z); [W]::keybd_event(0x45, 0, 2, $z); [W]::keybd_event(0x5B, 0, 2, $z) }
function Alive { @(Get-Process kaido -EA 0).Count }; function Seen { [bool](Kaido) }
function Away { $k = Kaido; if ($k) { [W]::PostMessageW($k.MainWindowHandle, 0x112, [IntPtr]0xF060, [IntPtr]::Zero) | Out-Null; Start-Sleep -Milliseconds 700 } }
function Shut { foreach ($w in @(Ex)) { [W]::PostMessageW([IntPtr]([int64]($w -split '\|')[0]), 0x10, [IntPtr]::Zero, [IntPtr]::Zero) | Out-Null }; Start-Sleep -Milliseconds 500 }
# Kaidō is in front with that folder and Explorer has no window left. How long both took, and how long Explorer's window could be seen.
function Comes($want, $name, $do) { $t = [Diagnostics.Stopwatch]::StartNew(); & $do | Out-Null; $in = 0; $ex = 0; $gone = 0; while ($t.ElapsedMilliseconds -lt 8000) { $e = @(Ex).Count; if ($e -and !$ex) { $ex = $t.ElapsedMilliseconds }; $k = Kaido; if (!$in -and $k -and $k.MainWindowTitle -like $want -and [W]::GetForegroundWindow() -eq $k.MainWindowHandle) { $in = $t.ElapsedMilliseconds }; if ($in -and !$e -and $t.ElapsedMilliseconds -gt $in + 700) { break }; if ($in -and !$e -and !$gone) { $gone = $t.ElapsedMilliseconds }; Start-Sleep -Milliseconds 10 }; $k = Kaido
    Say ($in -and !@(Ex).Count -and $k -and [W]::GetForegroundWindow() -eq $k.MainWindowHandle) "$name -> $($k.MainWindowTitle); in front after $in ms (Explorer seen after $ex, gone after $gone); Explorer windows: $(@(Ex).Count)" }
function Stays($name, $do) { & $do | Out-Null; for ($i = 0; $i -lt 60 -and !@(Ex).Count; $i++) { Start-Sleep -Milliseconds 100 }; Start-Sleep -Milliseconds 1800; Say (@(Ex).Count -eq 1) "$name stays with Explorer: $(@(Ex))"; Shut }

Add-Type @"
using System; using System.Runtime.InteropServices; public static class V { delegate bool Each(IntPtr h, IntPtr l); [DllImport("user32")] static extern bool EnumWindows(Each e, IntPtr l); [DllImport("user32", CharSet = CharSet.Unicode)] static extern int GetClassNameW(IntPtr h, System.Text.StringBuilder s, int n); [DllImport("user32", CharSet = CharSet.Unicode)] static extern int InternalGetWindowText(IntPtr h, System.Text.StringBuilder s, int n); [DllImport("user32")] static extern bool IsWindowVisible(IntPtr h); [DllImport("dwmapi")] static extern int DwmGetWindowAttribute(IntPtr h, int a, out int v, int n);
public static string[] All() { var v = new System.Collections.Generic.List<string>(); EnumWindows((h, l) => { int c = 0; DwmGetWindowAttribute(h, 14, out c, 4); if (IsWindowVisible(h) && c == 0) { var a = new System.Text.StringBuilder(200); GetClassNameW(h, a, 200); var s = a.ToString(); InternalGetWindowText(h, a, 200); v.Add(s + "|" + a); } return true; }, IntPtr.Zero); return v.ToArray(); } }
"@
function Screen($n) { $b = New-Object Drawing.Bitmap ([Windows.Forms.SystemInformation]::VirtualScreen.Width), ([Windows.Forms.SystemInformation]::VirtualScreen.Height); $g = [Drawing.Graphics]::FromImage($b); $g.CopyFromScreen(0, 0, 0, 0, $b.Size); $b.Save("C:\out\$n.png"); $g.Dispose(); $b.Dispose() }
# As a hand does it: the Windows key, then E, both held for a while.
function Hold-E($e, $w) { $z = [UIntPtr]::Zero; [W]::keybd_event(0x5B, 0x5B, 1, $z); Start-Sleep -Milliseconds 60; [W]::keybd_event(0x45, 0x12, 0, $z); Start-Sleep -Milliseconds $e; [W]::keybd_event(0x45, 0x12, 2, $z); Start-Sleep -Milliseconds $w; [W]::keybd_event(0x5B, 0x5B, 3, $z) }
function Look-At($n, $do) { $was = @([V]::All()); $pw = @(Get-Process | % Id); & $do; $new = @{}; $ps = @{}; $t = [Diagnostics.Stopwatch]::StartNew(); while ($t.ElapsedMilliseconds -lt 2500) { foreach ($x in [V]::All()) { if ($x -notin $was) { $new[$x] = 1 } }; Start-Sleep -Milliseconds 25 }; foreach ($q in Get-Process) { if ($q.Id -notin $pw) { $ps[$q.Name] = 1 } }; Screen $n; "$n : windows $($new.Keys -join '; ') : programs $($ps.Keys -join ', ')" }

Add-Type @"
using System; using System.Collections.Generic; using System.Diagnostics; using System.Runtime.InteropServices; using System.Threading;
public static class Eye { delegate bool Each(IntPtr h, IntPtr l); [DllImport("user32")] static extern bool EnumWindows(Each e, IntPtr l); [DllImport("user32", CharSet = CharSet.Unicode)] static extern int GetClassNameW(IntPtr h, System.Text.StringBuilder s, int n); [DllImport("user32")] static extern bool IsWindowVisible(IntPtr h); [DllImport("user32")] static extern bool GetLayeredWindowAttributes(IntPtr h, out uint k, out byte a, out uint f); [DllImport("user32")] static extern IntPtr GetWindowLongPtrW(IntPtr h, int i); [DllImport("dwmapi")] static extern int DwmGetWindowAttribute(IntPtr h, int a, out int v, int n); [DllImport("user32")] static extern IntPtr GetForegroundWindow(); [DllImport("user32")] static extern bool IsWindow(IntPtr h);
[DllImport("user32")] static extern uint GetWindowThreadProcessId(IntPtr h, out uint p); [DllImport("kernel32")] static extern IntPtr OpenThread(uint a, bool b, uint t); [DllImport("kernel32")] static extern uint SuspendThread(IntPtr t); [DllImport("kernel32")] static extern uint ResumeThread(IntPtr t); static IntPtr held; public static void Hang(IntPtr h) { uint p; held = OpenThread(2, false, GetWindowThreadProcessId(h, out p)); SuspendThread(held); } public static void Back() { ResumeThread(held); }
static string Class(IntPtr h) { var s = new System.Text.StringBuilder(64); GetClassNameW(h, s, 64); return s.ToString(); }
// Explorer's windows: how many there are, how many can be seen, how many are out of sight.
public static int[] Now() { int n = 0, seen = 0; EnumWindows((h, l) => { if (Class(h) == "CabinetWClass" && IsWindowVisible(h)) { n++; int c = 0; DwmGetWindowAttribute(h, 14, out c, 4); uint k, f; byte a; bool lay = (GetWindowLongPtrW(h, -20).ToInt64() & 0x80000) != 0 && GetLayeredWindowAttributes(h, out k, out a, out f) && (f & 2) != 0 && a == 0; if (c == 0 && !lay) seen++; } return true; }, IntPtr.Zero); return new[] { n, seen, n - seen }; }
public static bool Plain() { bool ok = true; EnumWindows((h, l) => { if (Class(h) == "CabinetWClass" && IsWindowVisible(h) && (GetWindowLongPtrW(h, -20).ToInt64() & 0x80000) != 0) ok = false; return true; }, IntPtr.Zero); return ok; }
static Stopwatch T; static volatile bool on; static Thread th; public static long Seen, First, There, Front, Clear, Looks;
public static void Begin() { Seen = Looks = 0; First = There = Front = Clear = -1; on = true; T = Stopwatch.StartNew(); th = new Thread(() => { long last = 0; while (on) { var v = Now(); long t = T.ElapsedMilliseconds; Looks++; if (v[0] > 0 && There < 0) There = t; if (v[1] > 0) { if (First < 0) First = t; Seen += t - last; } if (v[0] == 0 && There >= 0) { if (Clear < 0) Clear = t; } else Clear = -1; if (Front < 0 && Class(GetForegroundWindow()).StartsWith("Kaido-") && (There >= 0)) Front = t; last = t; Thread.Sleep(1); } }); th.Priority = ThreadPriority.Highest; th.Start(); }
public static void End() { on = false; th.Join(); } }
"@
function Unseen($n, $want, $do, $ms = 3000) { [Eye]::Begin(); & $do | Out-Null; $t = [Diagnostics.Stopwatch]::StartNew(); while ($t.ElapsedMilliseconds -lt $ms -and !([Eye]::Clear -ge 0 -and [Eye]::Front -ge 0 -and $t.ElapsedMilliseconds -gt [Eye]::Clear + 500)) { Start-Sleep -Milliseconds 30 }; [Eye]::End(); $k = Kaido; Say ([Eye]::There -ge 0 -and [Eye]::Seen -eq 0 -and [Eye]::Clear -ge 0 -and $k.MainWindowTitle -like $want -and [W]::GetForegroundWindow() -eq $k.MainWindowHandle) "$n -> $($k.MainWindowTitle): Explorer seen for $([Eye]::Seen) ms (there after $([Eye]::There), gone after $([Eye]::Clear)), Kaidō in front after $([Eye]::Front), $([Eye]::Looks) looks" }
function Shown($n, $do) { & $do | Out-Null; $t = [Diagnostics.Stopwatch]::StartNew(); while ($t.ElapsedMilliseconds -lt 8000 -and ![Eye]::Now()[1]) { Start-Sleep -Milliseconds 10 }; $ms = $t.ElapsedMilliseconds; Start-Sleep 2; $v = [Eye]::Now(); Say ($v[1] -eq 1 -and $v[2] -eq 0 -and [Eye]::Plain()) "$n stays with Explorer and can be seen after $ms ms: $v" }
$do = { Hold-E 80 150 }; $dir = { Start-Process explorer.exe 'C:\t\second' }; $by = { [O]::Run('open', 'C:\t\third') }
# The menu of the right button with a real window: how fast, what others add, a program that hangs in it, one that falls, and that nothing stays running.
md C:\t\menu -Force | Out-Null; 1..12 | % { Set-Content "C:\t\menu\Ship $_.txt" 'made up' }; Compress-Archive 'C:\t\menu\Ship 1.txt' C:\t\menu\pack.zip
# Made-up entries of other programs, as they write them down: one line, one with a menu inside.
$k = 'HKCU:\Software\Classes\*\shell'; $m = 'C:\t\marks'; md $m | Out-Null
function Reg($p, $v) { [Microsoft.Win32.Registry]::SetValue("HKEY_CURRENT_USER\Software\Classes\$p", '', $v) }
Reg '*\shell\Paint' '&Paint it'; Reg '*\shell\Paint\command' "cmd.exe /c echo %1> $m\paint.txt"
Reg '*\shell\Zakki' 'Edit in Zakki'; Reg '*\shell\Zakki\command' '"C:\Windows\System32\cmd.exe" /c echo zakki "%1"> C:\t\marks\zakki.txt'
Reg 'MadeUpText' 'Text of a made-up program'; Reg 'MadeUpText\shell\open\command' "cmd.exe /c echo %1> $m\paper.txt"; [Microsoft.Win32.Registry]::SetValue('HKEY_CURRENT_USER\Software\Classes\MadeUpText\Application', 'ApplicationName', 'Paper'); [Microsoft.Win32.Registry]::SetValue('HKEY_CURRENT_USER\Software\Classes\.txt\OpenWithProgids', 'MadeUpText', '')
function Helpers { @(Get-CimInstance Win32_Process -Filter "Name='kaido.exe'" | ? { $_.CommandLine -like '*--others*' }) }
function Lines { @([Windows.Automation.AutomationElement]::FromHandle($h).FindAll('Descendants', (New-Object Windows.Automation.PropertyCondition ([Windows.Automation.AutomationElement]::ControlTypeProperty), ([Windows.Automation.ControlType]::MenuItem))) | % { $_.Current.Name }) }
function Until-Line($s, $ms = 8000) { $t = [Diagnostics.Stopwatch]::StartNew(); while ($t.ElapsedMilliseconds -lt $ms) { if (@(Lines) -like $s) { return $t.ElapsedMilliseconds }; Start-Sleep -Milliseconds 20 }; -1 }
# What other programs add stands behind "Show more".
function More { (Named 'Show more').GetCurrentPattern([Windows.Automation.InvokePattern]::Pattern).Invoke() }
Start-It 'C:\t\menu'; Named 'Ship 1.txt*' | Out-Null
function On-Row($s) { $e = Named $s; $r = $e.Current.BoundingRectangle; [W]::SetCursorPos([int]($r.X + 60), [int]($r.Y + $r.Height / 2)) | Out-Null; Start-Sleep -Milliseconds 80; [W]::mouse_event(8, 0, 0, 0, [UIntPtr]::Zero); Start-Sleep -Milliseconds 60; [W]::mouse_event(16, 0, 0, 0, [UIntPtr]::Zero) }
On-Row 'Ship 2.txt*'; $a = Until-Line 'Quick look*'; Say (!(@(Lines) -like 'Paint it*')) 'nothing of other programs in the first card'; Start-Sleep -Milliseconds 700; Shot '01a menu'; More; $b = Until-Line 'Paint it*'; Shot '01 menu'; Say ($a -ge 0 -and $a -lt 600) "Kaidō's own lines after $a ms"; Say ($b -ge 0) "the line of another program after $b ms more"; $l = Lines; "lines: $($l -join ' | ')"; Say (@($l -like 'Edit in Zakki*').Count -eq 1) 'Zakki is there, and only once'
Press 'Paint it*'; Say (Wait-For x { Test-Path "$m\paint.txt" }) "another program's line does its work: $(Get-Content "$m\paint.txt" -EA 0)"
On-Row 'Ship 3.txt*'; More; $b = Until-Line 'Paint it*'; Say ($b -ge 0 -and $b -lt 700) "the second time after $b ms"; Press 'Edit in Zakki*'; Say (Wait-For x { Test-Path "$m\zakki.txt" }) "Zakki's line: $(Get-Content "$m\zakki.txt" -EA 0)"
On-Row 'Ship 4.txt*'; Until-Line 'Quick look*' | Out-Null; Start-Sleep -Milliseconds 600; Press 'Open with'; $w = Until-Line 'Another program*'; Start-Sleep -Milliseconds 300; $l = Lines; Shot '02 open with'; Say ($w -ge 0 -and $l.Count -gt 12) "open with: $($l[-6..-1] -join ' | ') after $w ms"; Say (@($l -like 'Paper*').Count -eq 1) 'the made-up program is in it'; Press 'Paper'; Say (Wait-For x { Test-Path "$m\paper.txt" }) "it opens the file: $(Get-Content "$m\paper.txt" -EA 0)"
On-Row 'Ship 5.txt*'; Until-Line 'Quick look*' | Out-Null; Start-Sleep -Milliseconds 600; Press 'Create a shortcut'; Say (Wait-For x { @(gci C:\t\menu\*.lnk).Count -eq 1 }) "a shortcut: $((gci C:\t\menu\*.lnk).Name)"
# The folder itself: a new file.
Click 700 560; Right-Click 700 560; $b = Until-Line 'New file*'; Start-Sleep -Milliseconds 500; Press 'New file'; Start-Sleep -Milliseconds 400; Shot '03 new'; $l = Lines; "lines: $($l -join ' | ')"; Press 'Text'; Say (Wait-For x { Test-Path 'C:\t\menu\New Text.txt' }) "a new file: $((gci C:\t\menu\New*).Name)"; Key 0x1B; Key 0x1B
# The helper hangs: the menu stays, and says so in a while. Then it is ended and the next one answers.
$p = @(Helpers); Say ($p.Count -eq 1) "one helper: $($p.Count)"; [S]::NtSuspendProcess((Get-Process -Id $p[0].ProcessId).Handle) | Out-Null; On-Row 'Ship 6.txt*'; $a = Until-Line 'Quick look*'; Say ($a -ge 0 -and $a -lt 600) "with a helper that hangs: Kaidō's lines after $a ms"; Start-Sleep 6; Say (-not (Get-Process -Id $p[0].ProcessId -EA 0)) 'the one that hung is ended'; Key 0x1B
On-Row 'Ship 7.txt*'; More; $b = Until-Line 'Paint it*'; Say ($b -ge 0) "the next one answers after $b ms"; Key 0x1B; Key 0x1B; (Helpers) | % { Stop-Process -Id $_.ProcessId -Force }; Start-Sleep -Milliseconds 300; On-Row 'Ship 8.txt*'; More; $b = Until-Line 'Paint it*'; Say ($b -ge 0) "after one that fell: $b ms"; Key 0x1B; Key 0x1B
# The box.
$e = Named 'Ship 6.txt*'; $r = $e.Current.BoundingRectangle; $q = (Named 'Ship 9.txt*').Current.BoundingRectangle; [W]::SetCursorPos([int]($r.Right - 260), [int]($r.Y + 5)) | Out-Null; Start-Sleep -Milliseconds 80; [W]::mouse_event(2, 0, 0, 0, [UIntPtr]::Zero); foreach ($i in 1..10) { [W]::SetCursorPos([int]($r.Right - 260 - 20 * $i), [int]($r.Y + 5 + ($q.Y + 8 - $r.Y) * $i / 10)) | Out-Null; Start-Sleep -Milliseconds 15 }; Shot '04 box'; [W]::mouse_event(4, 0, 0, 0, [UIntPtr]::Zero); Start-Sleep -Milliseconds 300
$n = @([Windows.Automation.AutomationElement]::FromHandle($h).FindAll('Descendants', [Windows.Automation.Condition]::TrueCondition) | ? { $_.Current.Name -like 'Ship*' } | ? { $x = $null; $_.TryGetCurrentPattern([Windows.Automation.SelectionItemPattern]::Pattern, [ref]$x) -and $x.Current.IsSelected }).Count; Say ($n -eq 4) "a box over four files chooses $n"
# The path as text.
Key 0x4C -ctrl; Shot '05 path'; Put-Text 'C:\t\second{ENTER}'; Start-Sleep -Milliseconds 500; Say ((Kaido).MainWindowTitle -like 'second*') "the path typed: $((Kaido).MainWindowTitle)"
$k = Kaido; $k.CloseMainWindow() | Out-Null; $k.WaitForExit(8000) | Out-Null; Start-Sleep 1; Say (@(Get-Process kaido -EA 0).Count -eq 0) "nothing left running: $(@(Get-Process kaido -EA 0).Count)"
"$bad bad"

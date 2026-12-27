# The logo in the theme's colours: window, taskbar, clock, shortcuts, pinned. Only in the throwaway Windows; everything is made up.
if ($env:USERNAME -ne 'WDAGUtilityAccount') { "only in the throwaway Windows"; exit 1 }
Add-Type -AssemblyName System.Drawing, System.Windows.Forms
Add-Type @'
using System; using System.Runtime.InteropServices; using System.Text;
public static class W { [DllImport("user32")] public static extern bool SetForegroundWindow(IntPtr h); [DllImport("user32")] public static extern IntPtr GetForegroundWindow(); [DllImport("user32")] public static extern void keybd_event(byte v, byte s, uint f, UIntPtr e);
[DllImport("user32")] public static extern bool SetCursorPos(int x, int y); [DllImport("user32")] public static extern void mouse_event(uint f, int x, int y, int d, UIntPtr e); [DllImport("user32")] public static extern bool GetWindowRect(IntPtr h, out R r); [DllImport("user32")] public static extern bool ClientToScreen(IntPtr h, ref P p); [DllImport("user32")] public static extern bool PostMessageW(IntPtr h, uint m, IntPtr w, IntPtr l);
[DllImport("user32")] public static extern bool SetProcessDPIAware(); [DllImport("user32")] public static extern bool ShowWindow(IntPtr h, int n); [DllImport("user32")] public static extern uint GetDpiForWindow(IntPtr h); public struct R { public int l, t, r, b; } public struct P { public int x, y; } }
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
Add-Type @"
using System; using System.Runtime.InteropServices; public static class F { [DllImport("user32", CharSet = CharSet.Unicode)] public static extern IntPtr FindWindowW(string c, string n); [DllImport("user32")] public static extern int SystemParametersInfoW(uint a, uint b, IntPtr c, uint d); }
"@
$pr = "$env:LOCALAPPDATA\Programs\Kaido"; $exe = "$pr\Kaido.exe"; $kh = "$env:LOCALAPPDATA\Kaido"; $un = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\Kaido'; $menu = "$env:APPDATA\Microsoft\Windows\Start Menu\Programs\Kaidō.lnk"; $desk = "$([Environment]::GetFolderPath('Desktop'))\Kaidō.lnk"
md C:\d, C:\t\second -Force | Out-Null; $su = 'C:\d\Kaido Setup.exe'; Copy-Item C:\mine\kaido.exe $su; Set-Content C:\t\tide.txt 'made up'
function Door { for ($i = 0; $i -lt 80; $i++) { $script:h = [F]::FindWindowW('KaidoSetup', [NullString]::Value); if ($h -ne 0) { Start-Sleep -Milliseconds 500; return $true }; Start-Sleep -Milliseconds 50 }; $false }
function Words { ([Windows.Automation.AutomationElement]::FromHandle($h).FindAll('Descendants', [Windows.Automation.Condition]::TrueCondition) | % { $_.Current.Name }) -join ' | ' }
function Wait-Words($s, $sec = 25) { $t = [Diagnostics.Stopwatch]::StartNew(); while ($t.Elapsed.TotalSeconds -lt $sec) { if ((Words) -like $s) { $script:took = $t.ElapsedMilliseconds; return $true }; Start-Sleep -Milliseconds 100 }; $false }
function Quietly($f, $a) { $q = Start-Process $f -ArgumentList $a -PassThru; if (!$q.WaitForExit(20000)) { $q.Kill(); return 'hangs' }; $q.ExitCode }
# The throwaway Windows moves nothing by itself, and then the setup doesn't either.
[F]::SystemParametersInfoW(0x1043, 0, [IntPtr]1, 0) | Out-Null
Add-Type @"
using System; using System.Runtime.InteropServices; public static class I { [DllImport("user32")] static extern IntPtr SendMessageW(IntPtr h, uint m, IntPtr w, IntPtr l); [DllImport("user32")] static extern bool GetIconInfo(IntPtr i, out II o); [DllImport("gdi32")] static extern int GetObjectW(IntPtr h, int n, out BM b); [DllImport("gdi32")] static extern int GetBitmapBits(IntPtr h, int n, byte[] b); [DllImport("gdi32")] static extern bool DeleteObject(IntPtr h); [DllImport("user32")] public static extern uint GetGuiResources(IntPtr p, uint f);
struct II { public int f, x, y; public IntPtr m, c; } struct BM { public int t, w, h, b; public short p, x; public IntPtr d; }
// The size of the window's icon and a point in the middle of its folder, as a colour.
public static string Of(IntPtr h, int which) { var i = SendMessageW(h, 0x7f, (IntPtr)which, IntPtr.Zero); if (i == IntPtr.Zero) return "none"; II o; GetIconInfo(i, out o); BM b; GetObjectW(o.c, Marshal.SizeOf(typeof(BM)), out b); var v = new byte[b.w * b.h * 4]; GetBitmapBits(o.c, v.Length, v); DeleteObject(o.c); DeleteObject(o.m); int at = (b.h * 11 / 16 * b.w + b.w * 5 / 16) * 4; return b.w + " " + v[at + 2].ToString("x2") + v[at + 1].ToString("x2") + v[at].ToString("x2"); } }
"@
function Whole($n) { $s = [Windows.Forms.SystemInformation]::PrimaryMonitorSize; $b = New-Object Drawing.Bitmap $s.Width, $s.Height; $g = [Drawing.Graphics]::FromImage($b); $g.CopyFromScreen(0, 0, 0, 0, $b.Size); $b.Save("C:\out\$n.png"); $g.Dispose(); $b.Dispose() }
$UI = [Windows.Automation.AutomationElement]; $all = [Windows.Automation.Condition]::TrueCondition
# Something of Windows' own by its name: on the taskbar, in a menu.
function Theirs($s, $class, $ms = 4000) { $t = [Diagnostics.Stopwatch]::StartNew(); while ($t.ElapsedMilliseconds -lt $ms) { foreach ($w in $UI::RootElement.FindAll('Children', $all)) { if ($w.Current.ClassName -notlike $class) { continue }; $e = $w.FindAll('Descendants', $all) | ? { $_.Current.Name -like $s } | Select-Object -First 1; if ($e) { return $e } }; Start-Sleep -Milliseconds 150 } }
function At($e, $right) { $r = $e.Current.BoundingRectangle; [W]::SetCursorPos([int]($r.X + $r.Width / 2), [int]($r.Y + $r.Height / 2)) | Out-Null; Start-Sleep -Milliseconds 150; $d, $u = if ($right) { 8, 16 } else { 2, 4 }; [W]::mouse_event($d, 0, 0, 0, [UIntPtr]::Zero); [W]::mouse_event($u, 0, 0, 0, [UIntPtr]::Zero); Start-Sleep -Milliseconds 900 }
function Icon-Of($l) { Copy-Item $l C:\d\a.lnk; $i = $ws.CreateShortcut('C:\d\a.lnk').IconLocation; Remove-Item C:\d\a.lnk; $i = $i -replace ',0$'; if ($i) { Split-Path $i -Leaf } else { 'its own' } }
function Buttons { foreach ($w in $UI::RootElement.FindAll('Children', $all)) { if ($w.Current.ClassName -eq 'Shell_TrayWnd') { $w.FindAll('Descendants', $all) | ? { $_.Current.ClassName -like '*TaskListButton*' -and $_.Current.Name -like 'Kaid*' } } } }
function Hex($c) { $c = ($c -split ' ')[-1]; 0, 2, 4 | % { [Convert]::ToInt32($c.Substring($_, 2), 16) } }
# The colour of the folder on the taskbar, at the same spot of the picture as in the window's icon.
function Bar { $e = @(Buttons)[0]; if (!$e) { return 'none' }; $r = $e.Current.BoundingRectangle; $q = 24 * [W]::GetDpiForWindow([F]::FindWindowW('Shell_TrayWnd', [NullString]::Value)) / 96; $b = New-Object Drawing.Bitmap 1, 1; $g = [Drawing.Graphics]::FromImage($b); $g.CopyFromScreen([int]($r.X + $r.Width / 2 - $q * 3 / 16), [int]($r.Y + $r.Height / 2 + $q * 3 / 16), 0, 0, $b.Size); $c = $b.GetPixel(0, 0); $g.Dispose(); '{0:x2}{1:x2}{2:x2}' -f $c.R, $c.G, $c.B }
function Same($a, $b) { if ($a -eq 'none' -or $b -eq 'none') { return $false }; $a = Hex $a; $b = Hex $b; (0..2 | % { [Math]::Abs($a[$_] - $b[$_]) } | Measure-Object -Maximum).Maximum -le 26 }
function Pin-It { At @(Buttons)[0] $true; [Windows.Forms.SendKeys]::SendWait('{DOWN}'); Start-Sleep -Milliseconds 300; Whole "6 menu $args"; [Windows.Forms.SendKeys]::SendWait('{ENTER}'); Start-Sleep 1 }
function Pins { @(Get-ChildItem "$env:APPDATA\Microsoft\Internet Explorer\Quick Launch\User Pinned\TaskBar" -Filter Kaid*.lnk -EA 0) }
function Dye($n) { Speak-It "Colours: $n"; Start-Sleep -Milliseconds 700 }
function Open-It { $script:p = Start-Process $exe 'C:\t' -PassThru; for ($i = 0; $i -lt 50 -and !(Kaido); $i++) { Start-Sleep -Milliseconds 100 }; $script:h = (Kaido).MainWindowHandle; [W]::SetForegroundWindow($h) | Out-Null; Start-Sleep -Milliseconds 800 }
'--- installing, with violet picked in the setup'; $p = Start-Process $su -PassThru; Say (Door) 'the window opens'; $a = [I]::Of($h, 1); Speak-It 'Colours: Dusk'; Start-Sleep -Milliseconds 300; $b = [I]::Of($h, 1); Say ($a -ne $b) "the setup's icon changes with the colours: $a -> $b"; Shot '1 setup'
(Named 'Install').GetCurrentPattern([Windows.Automation.InvokePattern]::Pattern).Invoke(); Say (Wait-Words '*You have arrived*') "installed ($took ms)"; Say ((Icon-Of $desk) -eq 'Dusk.ico' -and (Icon-Of $menu) -eq 'its own') "violet on the desktop, green in Start: $(Icon-Of $desk), $(Icon-Of $menu)"; Press 'Close'; Start-Sleep 1
$sh.MinimizeAll(); Start-Sleep 2; Whole '2 desktop Dusk'
'--- the window'; Open-It; Say ([I]::Of($h, 1) -ne 'none') "its icons: small $([I]::Of($h, 0)), large $([I]::Of($h, 1))"; Press 'Settings'; Speak-It 'Look'; $seen = @{}; $gdi = [I]::GetGuiResources((Kaido).Handle, 1)
foreach ($n in 'Kaidō', 'Pine', 'Snow', 'Sakura', 'Umi', 'Momiji', 'Sumi', 'Dusk') { Dye $n; $seen["$([I]::Of($h, 0)) $([I]::Of($h, 1))"] = $n; Whole "3 window $n"; $w = if ($n -eq 'Pine') { 'Kaido.exe' } else { "$($n -replace 'ō', '?').ico" }; $i = Icon-Of $desk; $c = Bar; if ($i -ne $w -or !(Same $c ([I]::Of($h, 1)))) { Say $false "$n`: the desktop shows $i, the taskbar $c instead of $([I]::Of($h, 1))" } }
Say ($seen.Count -eq 8) "eight themes, eight icons: $($seen.Keys -join ', ')"; $now = [I]::GetGuiResources((Kaido).Handle, 1); Say ($now -le $gdi + 1) "no icon is left behind: $gdi -> $now"
foreach ($n in 'Umi', 'Snow', 'Pine', 'Sumi', 'Momiji') { $e = Named "Colours: $n"; $e.GetCurrentPattern([Windows.Automation.SelectionItemPattern]::Pattern).Select() }; Start-Sleep 2; Say ((Icon-Of $desk) -eq 'Momiji.ico' -and (Same (Bar) ([I]::Of($h, 1)))) "five quick changes, the last one counts: $(Icon-Of $desk)"
'--- the shortcuts, as Windows shows them'; foreach ($n in 'Umi', 'Sumi') { Dye $n; $sh.MinimizeAll(); Start-Sleep -Milliseconds 1500; Whole "4 desktop $n"; Key 0x5B; Start-Sleep -Milliseconds 1800; Whole "5 start $n"; Key 0x1B; Start-Sleep -Milliseconds 500; $sh.UndoMinimizeALL(); Start-Sleep -Milliseconds 500; [W]::ShowWindow($h, 9) | Out-Null; [W]::SetForegroundWindow($h) | Out-Null; Start-Sleep -Milliseconds 500 }
'--- pinned out of the window'; Dye 'Umi'; Pin-It 1; Say (@(Pins).Count -eq 1) "pinned: $((Pins).Name)"; Say (@(Buttons).Count -eq 1) "one button: $(@(Buttons).Count)"; Dye 'Snow'; Whole '7 pinned, open'; $c = Bar; Say (Same $c 'x 44ca94') "it stays green: $c"; Fresh; Whole '8 pinned, closed'; Say (@(Buttons).Count -eq 1 -and (Same (Bar) 'x 44ca94')) "closed, green: $(Bar)"
At @(Buttons)[0] $false; for ($i = 0; $i -lt 50 -and !(Kaido); $i++) { Start-Sleep -Milliseconds 100 }; Start-Sleep 1; Whole '9 opened by the pin'; Say ((Kaido).Path -eq $exe -and @(Buttons).Count -eq 1) "a click on it opens Kaidō, still one button: $(@(Buttons).Count)"; Say ([I]::Of((Kaido).MainWindowHandle, 1) -like '* 17786f') "the window itself is as the theme: $([I]::Of((Kaido).MainWindowHandle, 1))"
Pin-It 2; Say (@(Pins).Count -eq 0) "unpinned: $(@(Pins).Count)"; Start-Sleep 1; "     right after it: $(Bar)"; $h = (Kaido).MainWindowHandle; [W]::SetForegroundWindow($h) | Out-Null; Press 'Settings'; Dye 'Momiji'; "     after the next change: $(Bar)"; Fresh; Open-It; Start-Sleep 1; Say (Same (Bar) ([I]::Of($h, 1))) "opened again it follows the theme: $(Bar)"; Fresh
'--- pinned through the shortcut'; $sh.MinimizeAll(); Start-Sleep 1; # The fourth sign from the top; Windows doesn't tell others where they lie.
if ($true) { $k = [W]::GetDpiForWindow([F]::FindWindowW('Shell_TrayWnd', [NullString]::Value)) / 144; [W]::SetCursorPos([int](55 * $k), [int](500 * $k)) | Out-Null; Start-Sleep -Milliseconds 200; [W]::mouse_event(2, 0, 0, 0, [UIntPtr]::Zero); [W]::mouse_event(4, 0, 0, 0, [UIntPtr]::Zero); Start-Sleep -Milliseconds 500; [W]::keybd_event(16, 0, 0, [UIntPtr]::Zero); Start-Sleep -Milliseconds 100; [W]::mouse_event(8, 0, 0, 0, [UIntPtr]::Zero); [W]::mouse_event(16, 0, 0, 0, [UIntPtr]::Zero); Start-Sleep -Milliseconds 300; [W]::keybd_event(16, 0, 2, [UIntPtr]::Zero); Start-Sleep 2; Whole '10 menu of the shortcut'; [Windows.Forms.SendKeys]::SendWait('k'); Start-Sleep 2 }; Say (@(Pins).Count -eq 1) "pinned through its shortcut: $((Pins).Name)"
if (@(Pins).Count) { Open-It; Start-Sleep 1; Whole '11 through the shortcut'; Say (@(Buttons).Count -eq 1) "one button here too: $(@(Buttons).Count)"; Fresh }
'--- removing'; Fresh; $r = Quietly $exe '--uninstall --silent'; Start-Sleep 1; Say ($r -eq 0 -and !(Test-Path "$kh\Logo") -and !(Test-Path $desk) -and !(Test-Path $menu)) "removed with its icons: $r"
Get-ChildItem "$kh\Problems" -EA 0 | % { Get-Content $_.FullName -TotalCount 5 }
"$script:bad bad"

# "Show in folder" of other programs: the exact file is marked and in view (known.rs). Only in the throwaway Windows; everything is made up.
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
[DllImport("shell32")] static extern IntPtr ILFindLastID(IntPtr p);
public static int RevealAll(string d, string[] f) { int r = 0; var t = new System.Threading.Thread(() => { CoInitialize(IntPtr.Zero); IntPtr p; uint o; SHParseDisplayName(d, IntPtr.Zero, out p, 0, out o); var v = new IntPtr[f.Length]; for (int i = 0; i < f.Length; i++) { IntPtr q; SHParseDisplayName(f[i], IntPtr.Zero, out q, 0, out o); v[i] = ILFindLastID(q); } r = SHOpenFolderAndSelectItems(p, (uint)v.Length, v, 0); }); t.SetApartmentState(System.Threading.ApartmentState.STA); t.Start(); t.Join(9000); return r; }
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
# The helper that asks other programs for their lines in the menu is the same file, started with --others. It isn't a second Kaidō, but there is never more than one of it.
function Mains { @(Get-CimInstance Win32_Process -Filter "Name='kaido.exe'" | ? { $_.CommandLine -notmatch '--(others|pictures)' } | % { Get-Process -Id $_.ProcessId -EA 0 }) }; function Others { @(Get-CimInstance Win32_Process -Filter "Name='kaido.exe'" | ? { $_.CommandLine -like '*--others*' }).Count }
function Alive { (Mains).Count }; function Seen { [bool](Kaido) }
function Away { $k = Kaido; if ($k) { [W]::PostMessageW($k.MainWindowHandle, 0x112, [IntPtr]0xF060, [IntPtr]::Zero) | Out-Null; Start-Sleep -Milliseconds 700 } }
function Shut { foreach ($w in @(Ex)) { [W]::PostMessageW([IntPtr]([int64]($w -split '\|')[0]), 0x10, [IntPtr]::Zero, [IntPtr]::Zero) | Out-Null }; Start-Sleep -Milliseconds 500 }
# Kaidō is in front with that folder and Explorer has no window left. How long both took, and how long Explorer's window could be seen.
function Comes($want, $name, $do) { $t = [Diagnostics.Stopwatch]::StartNew(); & $do | Out-Null; $in = 0; $ex = 0; $gone = 0; while ($t.ElapsedMilliseconds -lt 8000) { $e = @(Ex).Count; if ($e -and !$ex) { $ex = $t.ElapsedMilliseconds }; $k = Kaido; if (!$in -and $k -and $k.MainWindowTitle -like $want -and [W]::GetForegroundWindow() -eq $k.MainWindowHandle) { $in = $t.ElapsedMilliseconds }; if ($in -and !$e -and $t.ElapsedMilliseconds -gt $in + 700) { break }; if ($in -and !$e -and !$gone) { $gone = $t.ElapsedMilliseconds }; Start-Sleep -Milliseconds 10 }; $k = Kaido
    Say ($in -and !@(Ex).Count -and $k -and [W]::GetForegroundWindow() -eq $k.MainWindowHandle) "$name -> $($k.MainWindowTitle); in front after $in ms (Explorer seen after $ex, gone after $gone); Explorer windows: $(@(Ex).Count)" }
function Stays($name, $do) { & $do | Out-Null; for ($i = 0; $i -lt 60 -and !@(Ex).Count; $i++) { Start-Sleep -Milliseconds 100 }; Start-Sleep -Milliseconds 1800; Say (@(Ex).Count -eq 1) "$name stays with Explorer: $(@(Ex))"; Shut }
$big = 'C:\t\Many'; md $big, 'C:\t\写真 & more' -Force | Out-Null; foreach ($i in 1..3000) { [IO.File]::WriteAllText("$big\page $('{0:0000}' -f $i).txt", 'x') }; foreach ($i in 1..80) { [IO.File]::WriteAllText("C:\t\写真 & more\絵 $i.txt", 'x') }
# Which lines can be seen and are chosen.
function List { (@($sh.Windows()) | % { if ($_) { "[$($_.Name) $($_.HWND) $($_.LocationURL)]" } else { '[dead]' } }) -join ' ' }
function Chosen { $h = (Kaido).MainWindowHandle; @([Windows.Automation.AutomationElement]::FromHandle($h).FindAll('Descendants', [Windows.Automation.Condition]::TrueCondition) | ? { $_.Current.Name -like '*.txt*' } | ? { try { $_.GetCurrentPattern([Windows.Automation.SelectionItemPattern]::Pattern).Current.IsSelected } catch { $false } } | % { ($_.Current.Name -split '\.txt')[0] }) }
function Marks($want, $title, $name, $do) { $t = [Diagnostics.Stopwatch]::StartNew(); $r = & $do; $back = $t.ElapsedMilliseconds; $in = 0; while ($t.ElapsedMilliseconds -lt 7000) { $k = Kaido; if ($k -and $k.MainWindowTitle -like $title) { if (((Chosen) -join '|') -eq $want) { $in = $t.ElapsedMilliseconds; break } }; Start-Sleep -Milliseconds 15 }; $k = Kaido; Start-Sleep -Milliseconds 300
    Say ($in -and !@(Ex).Count -and [W]::GetForegroundWindow() -eq $k.MainWindowHandle) "$name -> $($k.MainWindowTitle), marked: $((Chosen) -join '|') after $in ms (answer $r after $back ms); in front: $([W]::GetForegroundWindow() -eq $k.MainWindowHandle); Explorer windows: $(@(Ex).Count)" }
'--- without the switch'; Start-It 'C:\t\second'; $r = [S]::Reveal("$d\b 7.txt"); Start-Sleep 2; Say (@(Ex).Count -eq 1) "Explorer shows it: $(@(Ex))"; Shut; $r = [S]::RevealAll($d, @("$d\b 20.txt", "$d\b 21.txt")); Start-Sleep 2; Say (@(Ex).Count -eq 1 -and $r -eq 0) "Explorer with two: $r $(List)"; Shut; Start-Sleep 1; "list: $(List)"; End-All
Switch-It; Say ((In-Place) -eq 2) 'switched on'; Start-Sleep 1
'--- Kaidō is open'; Marks 'b 7' 'Harbour*' 'another folder' { [S]::Reveal("$d\b 7.txt") }; $h = (Kaido).MainWindowHandle; Shot '1 marked'
Marks 'b 55' 'Harbour*' 'the folder that is open already' { [S]::Reveal("$d\b 55.txt") }; Marks 'page 2741' 'Many*' 'far down in a big folder' { [S]::Reveal("$big\page 2741.txt") }; Shot '2 far down'; Marks 'page 0003' 'Many*' 'up again, right after the other' { [S]::Reveal("$big\page 0003.txt") }
Marks '絵 61' '写真*' 'other letters' { [S]::Reveal('C:\t\写真 & more\絵 61.txt') }
Marks 'b 20|b 21|b 22' 'Harbour*' 'three files at once' {  [S]::RevealAll($d, @("$d\b 20.txt", "$d\b 21.txt", "$d\b 22.txt")) }; Shot '3 three'
Marks 'b 9' 'Harbour*' 'explorer.exe /select' { Start-Process explorer.exe "/select,`"$d\b 9.txt`"" }
"list: $(List)"; '--- behind another program'; $n = Start-Process charmap.exe -PassThru; Start-Sleep 2; [W]::SetForegroundWindow($n.MainWindowHandle) | Out-Null; Start-Sleep -Milliseconds 500; $n.Refresh(); $f = [W]::GetForegroundWindow(); Say ($f -ne (Kaido).MainWindowHandle) 'another program is in front'; Marks 'b 12' 'Harbour*' 'open already, behind another program' { [S]::Reveal("$d\b 12.txt") }; $n | Stop-Process -EA 0; Get-Process charmap -EA 0 | Stop-Process -Force
'--- beside the clock'; Away; Say (!(Seen)) 'no window'; Marks 'b 33' 'Harbour*' 'from beside the clock' { [S]::Reveal("$d\b 33.txt") }
'--- not running'; End-All; Start-Sleep 1; "list: $(List)"; Marks 'b 44' 'Harbour*' 'Kaidō starts for it' { [S]::Reveal("$d\b 44.txt") }; Shot '4 started'
'--- somebody goes on'; [O]::Run('open', 'C:\t\second'); Start-Sleep 2; $h = (Kaido).MainWindowHandle; Say ((Kaido).MainWindowTitle -like 'second*') "only a folder: $((Kaido).MainWindowTitle)"; Start-Sleep 5; $n = @(Get-CimInstance Win32_Process -Filter "Name='kaido.exe'" | ? { $_.CommandLine -notmatch '--(others|pictures)' }).Count; Say ($n -eq 1) "one Kaidō, and nobody listens any more: $n"
$k = @($sh.Windows()).Count; Away; Start-Sleep 1; Say (@($sh.Windows()).Count -eq 0 -and $k -gt 0) "in Windows' list of folder windows: $k, beside the clock $(@($sh.Windows()).Count)"
foreach ($i in 1..12) { [S]::Reveal("$big\page $('{0:0000}' -f ($i * 200)).txt") | Out-Null }; Marks 'page 1111' 'Many*' 'many quickly' { [S]::Reveal("$big\page 1111.txt") }
"$bad bad"

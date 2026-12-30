# Windows' own menu as the last line of Kaidō's: it opens, does what it says, closes, and nothing stays behind. Only in the throwaway Windows; everything is made up.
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

Add-Type @"
using System; using System.Runtime.InteropServices; public static class T { [DllImport("user32", CharSet = CharSet.Unicode)] public static extern IntPtr FindWindowW(string c, string n); [DllImport("user32")] public static extern bool IsWindowVisible(IntPtr h); [DllImport("user32", CharSet = CharSet.Unicode)] public static extern int GetWindowTextW(IntPtr h, System.Text.StringBuilder s, int n); }
"@
Add-Type @"
using System; using System.Runtime.InteropServices; public static class V { delegate bool Each(IntPtr h, IntPtr l); [DllImport("user32")] static extern bool EnumWindows(Each e, IntPtr l); [DllImport("user32", CharSet = CharSet.Unicode)] static extern int GetClassNameW(IntPtr h, System.Text.StringBuilder s, int n); [DllImport("user32", CharSet = CharSet.Unicode)] static extern int InternalGetWindowText(IntPtr h, System.Text.StringBuilder s, int n); [DllImport("user32")] static extern bool IsWindowVisible(IntPtr h); [DllImport("dwmapi")] static extern int DwmGetWindowAttribute(IntPtr h, int a, out int v, int n);
public static string[] All() { var v = new System.Collections.Generic.List<string>(); EnumWindows((h, l) => { int c = 0; DwmGetWindowAttribute(h, 14, out c, 4); if (IsWindowVisible(h) && c == 0) { var a = new System.Text.StringBuilder(200); GetClassNameW(h, a, 200); var s = a.ToString(); InternalGetWindowText(h, a, 200); v.Add(s + "|" + a); } return true; }, IntPtr.Zero); return v.ToArray(); } }
"@
function Theirs { $m = [T]::FindWindowW('#32768', $null); $m -ne [IntPtr]::Zero -and [T]::IsWindowVisible($m) }
function All-Of($n) { $b = New-Object Drawing.Bitmap ([Windows.Forms.SystemInformation]::VirtualScreen.Width), ([Windows.Forms.SystemInformation]::VirtualScreen.Height); $g = [Drawing.Graphics]::FromImage($b); $g.CopyFromScreen(0, 0, 0, 0, $b.Size); $b.Save("C:\out\$n.png"); $g.Dispose(); $b.Dispose() }
$d = 'C:\t\Town'; md "$d\Boxes" -Force | Out-Null; foreach ($i in 1..8) { Set-Content "$d\note $i.txt" "x$i" }
Start-It $d; $row = { param($i) 155 - 34 + 32 * $i }
function Ask-Windows($y) { $script:took = 0; Right-Click 288 $y; Start-Sleep -Milliseconds 500; Press "Windows' own menu*"; $t = [Diagnostics.Stopwatch]::StartNew(); $r = Wait-For 'x' { Theirs }; $script:took = $t.ElapsedMilliseconds; Start-Sleep -Milliseconds 500; $r }
'--- Windows'' own menu'; Say (Ask-Windows (& $row 1)) "it opens for a file ($took ms after the click)"; All-Of 'a own menu'
[Windows.Forms.SendKeys]::SendWait('{ESC}'); Start-Sleep -Milliseconds 500; Say (-not (Theirs) -and -not $p.HasExited -and [W]::GetForegroundWindow() -eq $h) 'Esc closes it, and Kaidō is in front again'; Shot 'b after Esc'
Set-Clipboard 'nothing'; Say (Ask-Windows (& $row 1)) "a second time ($took ms)"; [Windows.Forms.SendKeys]::SendWait('a'); Start-Sleep -Milliseconds 900; $x = "$(Get-Clipboard)"; Say ($x -like '*C:\t\Town\note 1.txt*') "its Copy as path does what it says: $x"; Say ([W]::GetForegroundWindow() -eq $h) 'and Kaidō is in front again'
Say (Ask-Windows (& $row 1)) 'for its properties'; [Windows.Forms.SendKeys]::SendWait('r'); $r = Wait-For 'x' { @([V]::All() | ? { $_ -like '*note 1*Propert*' }).Count -gt 0 }; Start-Sleep -Milliseconds 500; All-Of 'e properties'; $q = New-Object Text.StringBuilder 200; [T]::GetWindowTextW([W]::GetForegroundWindow(), $q, 200) | Out-Null; Say ($r -and "$q" -like '*Propert*') "they come to the front: $q"; [Windows.Forms.SendKeys]::SendWait('{ESC}'); Start-Sleep -Milliseconds 600; [W]::SetForegroundWindow($h) | Out-Null; Start-Sleep -Milliseconds 300
Say (Ask-Windows (& $row 1)) 'a third time'; [Windows.Forms.SendKeys]::SendWait('c'); Start-Sleep -Milliseconds 900; $f = @(Get-Clipboard -Format FileDropList); Say ($f.Count -eq 1 -and "$($f[0])" -like '*note 1.txt') "its Copy: $("$($f[0])")"
Say (Ask-Windows (& $row 0)) 'for a folder'; All-Of 'c folder'; Click 700 600; Start-Sleep -Milliseconds 600; Say (-not (Theirs) -and -not $p.HasExited) 'a click beside it closes it'
Right-Click 288 (& $row 1); [Windows.Forms.SendKeys]::SendWait('{ESC}'); Right-Click 700 (& $row 11); Start-Sleep -Milliseconds 400; Press "Windows' own menu*"; $r = Wait-For 'x' { Theirs }; Start-Sleep -Milliseconds 400; All-Of 'd empty place'; Say $r 'for the folder one is in'; [Windows.Forms.SendKeys]::SendWait('{ESC}'); Start-Sleep -Milliseconds 400
$p.CloseMainWindow() | Out-Null; $p.WaitForExit(6000) | Out-Null; Say $p.HasExited 'Kaidō ends'; Start-Sleep 1; Say (@(Get-Process kaido -EA 0).Count -eq 0) 'and no helper stays'
Get-Content "$env:LOCALAPPDATA\Kaido\Problems\*" -EA 0 | Select-Object -Last 5 | % { "     $_".Substring(0, [Math]::Min(200, "     $_".Length)) }
"$($script:bad) bad"

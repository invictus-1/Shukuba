# The parts new in 0.9.12, in the real window with real keys. Only in the throwaway Windows.
# The parts new in 0.9.12, in the real window with real keys. Only in the throwaway Windows.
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

$d = 'C:\t\pair'; md "$d\Harbour\Boats", "$d\Market", "$d\Old harbour" -Force | Out-Null; foreach ($i in 1..5) { Set-Content "$d\Harbour\Ship $i.txt" "ship $i`nline two" }; Set-Content "$d\Notes.txt" (1..100 | % { "Line $_ about the harbour" })
function Alt($v) { $z = [UIntPtr]::Zero; [W]::keybd_event(18, 0, 0, $z); [W]::keybd_event($v, 0, 0, $z); [W]::keybd_event($v, 0, 2, $z); [W]::keybd_event(18, 0, 2, $z); Start-Sleep -Milliseconds 500 }
function Title { (Kaido).MainWindowTitle }; function Heard($s) { @([Windows.Automation.AutomationElement]::FromHandle($h).FindAll('Descendants', [Windows.Automation.Condition]::TrueCondition) | ? { $_.Current.Name -like $s }).Count }
Start-It "$d\Harbour"; Named 'Ship 1.txt*' | Out-Null
# The box for everything: a command, a place, a path.
Key 0x50 -ctrl -shift; Start-Sleep -Milliseconds 400; Shot '01 box'; Say ((Heard 'Settings: *') + (Heard 'Rename*') + (Heard 'New folder*') -gt 0) 'the box is open'; Put-Text 'side by'; Shot '02 typed'; [Windows.Forms.SendKeys]::SendWait('{ENTER}'); Start-Sleep -Milliseconds 700; Shot '03 two sides'; Say ((Heard 'The line between the two folders') -eq 1) 'two folders side by side'
# Copy to the other side.
Key 0x75; Key 0x4C -ctrl; Put-Text "$d\Market{ENTER}"; Start-Sleep -Milliseconds 600; Say ((Title) -like 'Market*') "the other side: $(Title)"; Key 0x75; Start-Sleep -Milliseconds 400; Speak-It 'Ship 2.txt*'; Key 0x50 -ctrl; Put-Text 'copy other'; [Windows.Forms.SendKeys]::SendWait('{ENTER}'); Say (Wait-For x { Test-Path "$d\Market\Ship 2.txt" }) 'copied to the other side'; Shot '04 copied'; Key 0x78; Start-Sleep -Milliseconds 400; Say ((Heard 'The line between the two folders') -eq 0) 'F9: one again'
# Many new names, and back.
Key 0x4C -ctrl; Put-Text "$d\Harbour{ENTER}"; Start-Sleep -Milliseconds 500; Key 0x41 -ctrl; Key 0x71; Start-Sleep -Milliseconds 500; Say ((Heard 'New names*') -ge 1 -or (Heard 'Numbers from*') -ge 1) 'F2 with several: the page'; Key 9; Key 9; Key 0x41 -ctrl; Put-Text 'Lantern ??'; Start-Sleep -Milliseconds 300; Shot '05 names'; Press 'Rename 6 things'; Say (Wait-For x { @(gci "$d\Harbour" -Filter 'Lantern *').Count -eq 6 }) "six new names: $((gci "$d\Harbour").Name -join ', ')"; Start-Sleep -Milliseconds 600; Key 0x5A -ctrl; Say (Wait-For x { @(gci "$d\Harbour" -Filter 'Ship *').Count -eq 5 }) "Ctrl + Z: $((gci "$d\Harbour").Name -join ', ')"
# The preview, and how many are in a folder.
Key 0x4C -ctrl; Put-Text "$d{ENTER}"; Start-Sleep -Milliseconds 700; Say ((Heard 'Harbour*6 things*') -ge 1 -or (Heard '*6 things*') -ge 1) 'Harbour holds 6 things'; Alt 0x50; Speak-It 'Notes.txt*'; Start-Sleep -Milliseconds 700; Shot '06 preview'; Alt 0x50; Start-Sleep -Milliseconds 200; Shot '07 without'
# A path as it is typed.
Key 0x4C -ctrl; Put-Text "$d\ha"; Start-Sleep -Milliseconds 400; Shot '08 proposals'; [Windows.Forms.SendKeys]::SendWait('{DOWN}{DOWN}'); Start-Sleep -Milliseconds 100; [Windows.Forms.SendKeys]::SendWait('{ENTER}'); Start-Sleep -Milliseconds 500; Say ((Title) -like 'Old harbour*') "the second proposal: $(Title)"
Key 0x44 -ctrl; Start-Sleep -Milliseconds 300; Shot '09 kept'; Key 0x44 -ctrl
# A cut, and another program that saves the clipboard again and loses the note that it was one.
Set-Content "$d\Market\Barrel.txt" 'b'; Key 0x4C -ctrl; Put-Text "$d\Market{ENTER}"; Start-Sleep -Milliseconds 600; Speak-It 'Barrel.txt*'; Key 0x58 -ctrl; Start-Sleep -Milliseconds 300; $l = New-Object Collections.Specialized.StringCollection; [void]$l.Add("$d\Market\Barrel.txt"); $ok = $false; foreach ($i in 1..40) { try { [Windows.Forms.Clipboard]::SetFileDropList($l); $ok = $true; break } catch { Start-Sleep -Milliseconds 100 } }; Say ($ok -and -not [Windows.Forms.Clipboard]::ContainsData('Preferred DropEffect')) 'the other program saved the clipboard, without the note'; Start-Sleep -Milliseconds 500; Key 0x4C -ctrl; Put-Text "$d\Old harbour{ENTER}"; Start-Sleep -Milliseconds 600; Shot '09b paste'; Say ((Heard 'Paste*Barrel.txt*') -ge 1) 'after a cut it says Paste'; Key 0x56 -ctrl; Say (Wait-For x { (Test-Path "$d\Old harbour\Barrel.txt") -and -not (Test-Path "$d\Market\Barrel.txt") }) 'and it was moved, not copied'
# The page about updates. There is no page of ours on the internet yet, or no internet: either way it says so and stays alive.
Press 'Settings'; Speak-It 'Updates'; Shot '10 updates'; Press 'Check for updates'; Start-Sleep -Seconds 12; Shot '11 asked'; Say (-not (Get-Process kaido).HasExited -and ((Heard 'Check for updates') -eq 1)) 'the question to GitHub is over, and Kaidō is alive'
$k = Kaido; $k.CloseMainWindow() | Out-Null; $k.WaitForExit(8000) | Out-Null; Start-Sleep 1; Say (@(Get-Process kaido -EA 0).Count -eq 0) "nothing left running: $(@(Get-Process kaido -EA 0).Count)"
"$bad bad"

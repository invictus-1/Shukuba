# Logos of the programs that open a kind of file (logos.rs), with made-up programs and kinds. Only in the throwaway Windows.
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
function Mains { @(Get-CimInstance Win32_Process -Filter "Name='kaido.exe'" | ? { $_.CommandLine -notmatch '--(others|pictures)' }) }; function Helpers { @(Get-CimInstance Win32_Process -Filter "Name='kaido.exe'" | ? { $_.CommandLine -like '*--pictures*' }) }
function Answers { $t = [Diagnostics.Stopwatch]::StartNew(); $x = [IntPtr]::Zero; $o = [H]::SendMessageTimeoutW($h, 0, [IntPtr]::Zero, [IntPtr]::Zero, 2, 2000, [ref]$x); if ($o -eq [IntPtr]::Zero) { return 9999 }; $t.ElapsedMilliseconds }
Add-Type 'using System; using System.Runtime.InteropServices; public static class H { [DllImport("user32")] public static extern IntPtr SendMessageTimeoutW(IntPtr h, uint m, IntPtr w, IntPtr l, uint f, uint ms, out IntPtr r); }'
$d = 'C:\t\Kinds'; md $d, 'C:\t\progs' -Force | Out-Null; $c = 'HKCU:\Software\Classes'
# Three made-up programs, each with an icon of one colour, by Windows' own way of writing them down.
Add-Type -ReferencedAssemblies System.Drawing 'using System; using System.IO; using System.Drawing; using System.Drawing.Imaging; public static class Ico { public static void Make(string f, Color c, int s) { using (var b = new Bitmap(s, s)) { using (var g = Graphics.FromImage(b)) g.Clear(c); var m = new MemoryStream(); b.Save(m, ImageFormat.Png); var p = m.ToArray(); using (var w = new BinaryWriter(File.Create(f))) { w.Write((short)0); w.Write((short)1); w.Write((short)1); w.Write((byte)(s > 255 ? 0 : s)); w.Write((byte)(s > 255 ? 0 : s)); w.Write((short)0); w.Write((short)1); w.Write((short)32); w.Write(p.Length); w.Write(22); w.Write(p); } } } }'
[Ico]::Make('C:\t\progs\red.ico', [Drawing.Color]::FromArgb(255, 220, 30, 30), 256); [Ico]::Make('C:\t\progs\blue.ico', [Drawing.Color]::FromArgb(255, 30, 60, 230), 256)
function Kind($ext, $id, $icon, $cmd) { md "$c\.$ext", "$c\$id\shell\open\command" -Force | Out-Null; Set-Item "$c\.$ext" $id; Set-Item "$c\$id\shell\open\command" $cmd; if ($icon) { md "$c\$id\DefaultIcon" -Force | Out-Null; Set-Item "$c\$id\DefaultIcon" $icon } }
Copy-Item C:\Windows\System32\charmap.exe C:\t\progs\opener.exe; Kind 'kaired' 'Kai.Red' '"C:\t\progs\red.ico",0' '"C:\t\progs\opener.exe" "%1"'; Kind 'kaiblue' 'Kai.Blue' '%SystemDrive%\t\progs\blue.ico' '"C:\t\progs\opener.exe" "%1"'; Kind 'kaiexe' 'Kai.Exe' '' '"C:\t\progs\opener.exe" "%1"'; Kind 'kaigone' 'Kai.Gone' 'C:\t\progs\missing.dll,3' '"C:\t\progs\missing.exe" "%1"'
foreach ($e in 'kaired', 'kaiblue', 'kaiexe', 'kaigone', 'kainone', 'txt', 'html', 'wav', 'zip') { Set-Content "$d\a.$e" x }; Copy-Item C:\Windows\System32\charmap.exe "$d\own.exe"; $l = (New-Object -ComObject WScript.Shell).CreateShortcut("$d\link.lnk"); $l.TargetPath = 'C:\Windows\System32\charmap.exe'; $l.Save()
function Look-At($name) { $e = [Windows.Automation.AutomationElement]::FromHandle($h).FindAll('Descendants', [Windows.Automation.Condition]::TrueCondition) | ? { $_.Current.Name -like "$name*" } | Select-Object -First 1; if (!$e) { return $null }; $e.Current.BoundingRectangle }
# How many points of a line's beginning have this colour.
function Points($name, $r, $g, $bl) { $q = Look-At $name; if (!$q) { return -1 }; $w = [Math]::Min([int]$q.Width, 60); $k = [int]$q.Height; $m = New-Object Drawing.Bitmap $w, $k; $x = [Drawing.Graphics]::FromImage($m); $x.CopyFromScreen([int]$q.X, [int]$q.Y, 0, 0, $m.Size); $x.Dispose(); $n = 0; for ($a = 0; $a -lt $w; $a++) { for ($b = 0; $b -lt $k; $b++) { $p = $m.GetPixel($a, $b); if ([Math]::Abs($p.R - $r) + [Math]::Abs($p.G - $g) + [Math]::Abs($p.B - $bl) -lt 40) { $n++ } } }; $m.Dispose(); $n }
function Has($name, $r, $g, $bl, $ms = 5000) { $t = [Diagnostics.Stopwatch]::StartNew(); do { $n = Points $name $r $g $bl; if ($n -ge 150) { return "$n points after $($t.ElapsedMilliseconds) ms" }; Start-Sleep -Milliseconds 40 } while ($t.ElapsedMilliseconds -lt $ms); $null }
'--- details'; Start-It $d; Key 0x36 -ctrl -shift; $s = Has 'a.kaired' 220 30 30; Say $s "an icon with a number: $s"; $s = Has 'a.kaiblue' 30 60 230; Say $s "an icon with a name of Windows in its path: $s"; Shot '1 details'
$n = Points 'a.kainone' 220 30 30; Say ($n -eq 0) 'a kind nobody opens has none of them'
'--- every view'; foreach ($i in 1, 2, 3, 4, 5, 7, 8) { Key (0x30 + $i) -ctrl -shift; Start-Sleep -Milliseconds 700; Shot "2 view $i" }
'--- other programs open them now'; Key 0x36 -ctrl -shift; Start-Sleep -Milliseconds 400; Kind 'kaired' 'Kai.Blue' '%SystemDrive%\t\progs\blue.ico' '"C:\t\progs\opener.exe" "%1"'
Add-Type 'using System; using System.Runtime.InteropServices; public static class T { [DllImport("shell32")] public static extern void SHChangeNotify(int e, uint f, IntPtr a, IntPtr b); }'; [T]::SHChangeNotify(0x08000000, 0, [IntPtr]::Zero, [IntPtr]::Zero); $s = Has 'a.kaired' 30 60 230; Say $s "it follows by itself: $s"
'--- the drawings'; Press 'Settings'; Speak-It 'Look'; Speak-It "Icons of files: Kaid*"; Shot '3 settings'; Key 0x1b; Start-Sleep -Milliseconds 500; $n = Points 'a.kaiblue' 30 60 230; Say ($n -eq 0) "back to Kaidō's own: $n"; Shot '4 drawings'; Press 'Settings'; Speak-It "Icons of files: The program*"; Key 0x1b; $s = Has 'a.kaiblue' 30 60 230; Say $s "and the program's again: $s"
'--- many kinds'; $m = 'C:\t\Odd'; md $m -Force | Out-Null; foreach ($i in 1..1500) { [IO.File]::WriteAllText("$m\f $i.odd$i", 'x') }; Copy-Item "$d\a.kaiblue" $m; Start-Process C:\mine\kaido.exe $m; Start-Sleep 1; $h = (Kaido).MainWindowHandle; [W]::SetForegroundWindow($h) | Out-Null; $s = Has 'a.kaiblue' 30 60 230; Say $s "among 1500 odd endings: $s"; Key 0x23; $w = Answers; Say ($w -lt 200) "the window answers after $w ms"; Start-Sleep 1; Shot '5 odd'
$k = @(Mains)[0].ProcessId; $c0 = (Get-Process -Id $k).CPU; Start-Sleep 3; $c1 = (Get-Process -Id $k).CPU; Say ($c1 - $c0 -lt 0.1) "quiet afterwards: $([Math]::Round($c1 - $c0, 2)) s of work in 3 s"
Say (!(Get-Process opener, charmap -EA 0)) 'no program was started for its logo'
'--- the end'; (Kaido).CloseMainWindow() | Out-Null; Start-Sleep 2; Say (!(Get-Process kaido -EA 0)) 'nothing is left'
"$script:bad bad"

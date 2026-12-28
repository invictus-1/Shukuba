# The helper with the real program, a real mouse and an extra drive. Only in the throwaway Windows; everything is made up.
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
# A button by what a screen reader hears, wherever it is drawn.
function Named($s) { foreach ($i in 1..20) { $e = [Windows.Automation.AutomationElement]::FromHandle($h).FindAll('Descendants', [Windows.Automation.Condition]::TrueCondition) | ? { $_.Current.Name -like $s } | Select-Object -First 1; if ($e) { return $e }; Start-Sleep -Milliseconds 100 }; Say $false "no button $s" }
function Press($s) { $e = Named $s; if ($e) { $e.GetCurrentPattern([Windows.Automation.InvokePattern]::Pattern).Invoke(); Start-Sleep -Milliseconds 700 } }
# What the page says about each thing in the list, and never more than the drive holds.
function Rows { [Windows.Automation.AutomationElement]::FromHandle($h).FindAll('Descendants', [Windows.Automation.Condition]::TrueCondition) | ForEach-Object { $_.Current.Name } | Where-Object { $_ -match 'Ships|large\.bin|Streams|pressed|MFT' } }
function Sane($s) { $v = @(Rows); $v | ForEach-Object { "     $_" }; Say ($v.Count -ge 4 -and -not ($v -match ' [TPE]B')) "${s}: every size can be true" }
function Helpers { @(Get-CimInstance Win32_Process -Filter "Name='kaido.exe'" | Where-Object { $_.CommandLine -match '--read-drives' }).Count }
md C:\t -Force | Out-Null; "create vdisk file=C:\t\d.vhdx maximum=3000 type=expandable`nselect vdisk file=C:\t\d.vhdx`nattach vdisk`ncreate partition primary`nformat fs=ntfs quick label=Harbour`nassign letter=V" | Set-Content C:\t\d.txt; diskpart /s C:\t\d.txt | Out-Null
foreach ($k in 1..30) { md "V:\Ships\set $k" -Force | Out-Null; foreach ($i in 1..100) { [IO.File]::WriteAllBytes("V:\Ships\set $k\item $i.png", [byte[]]::new(9000)) } }; [IO.File]::WriteAllBytes("V:\large.bin", [byte[]]::new(50MB)); md V:\Streams | Out-Null; foreach ($i in 1..40) { [IO.File]::WriteAllText("V:\Streams\note $i.txt", 'boats'); Set-Content -LiteralPath "V:\Streams\note $i.txt" -Stream "second stream $i" -Value ('nets ' * 4000) }; [IO.File]::WriteAllText('V:\pressed.exe', ('boats and nets ' * 600000)); compact /c /exe:lzx V:\pressed.exe | Out-Null; Start-Sleep 4
Start-It 'V:\'; Press 'Space'; Start-Sleep -Milliseconds 1200; Shot 'a walked'; Sane 'walked'; Say ((Helpers) -eq 0) 'no helper without a click'
Press 'Count faster'; Start-Sleep -Milliseconds 3500; Shot 'b direct'; Sane 'read directly'; Say (-not (Get-Content "$env:LOCALAPPDATA\Kaido\Problems\problems.txt" -EA 0)) 'and nothing went wrong'; Say ((Helpers) -eq 1) 'one helper after "Count faster"'
$z = @(Get-CimInstance Win32_Process -Filter "Name='kaido.exe'"); "     programs: $($z.Count), helper uses $([int](($z | Where-Object { $_.CommandLine -match '--read' }).WorkingSetSize / 1MB)) MB"
Key 0x74; Start-Sleep -Milliseconds 1500; Shot 'c again'; Say ((Helpers) -eq 1) 'counted again with the same helper'
Key 0x1b; Start-Sleep -Milliseconds 300; [W]::PostMessageW($h, 0x10, [IntPtr]::Zero, [IntPtr]::Zero) | Out-Null; Say ($p.WaitForExit(6000)) 'it closes'; Start-Sleep -Milliseconds 800; Say ((Helpers) -eq 0) 'the helper ended with it'
# A drive whose table can't be read: the folders instead.
Start-It 'C:\'; Press 'Space'; Start-Sleep -Milliseconds 500; Press 'Count faster'; Start-Sleep 7; Shot 'd refused'; Say (-not $p.HasExited) 'a drive that can not be read directly'; [W]::PostMessageW($h, 0x10, [IntPtr]::Zero, [IntPtr]::Zero) | Out-Null; $p.WaitForExit(6000) | Out-Null
Start-It 'V:\'; Press 'Space'; Start-Sleep -Milliseconds 900; Press 'Count faster'; Start-Sleep -Milliseconds 2500; $n = Helpers; Stop-Process -Id $p.Id -Force; Start-Sleep -Milliseconds 1200; Say ($n -eq 1 -and (Helpers) -eq 0) 'Kaidō ended by force: the helper ends too'
# The helper alone, or with nonsense: it ends at once and does nothing.
foreach ($a in '--read-drives', '--read-drives Kaido-1 1', "--read-drives Kaido-0123456789abcdef0123456789abcdef $PID") { $q = Start-Process C:\mine\kaido.exe -ArgumentList $a -PassThru; Say ($q.WaitForExit(3000)) "ends at once: $a" }
Get-Content -Encoding UTF8 "$env:LOCALAPPDATA\Kaido\Problems\problems.txt" -EA 0 | Select-Object -Last 2; "$($script:bad) bad"

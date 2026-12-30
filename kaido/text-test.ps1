# A name is text: clicked twice slowly it can be changed, marked with the mouse, copied to and pasted from Windows' clipboard. Only in the throwaway Windows.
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
md C:\t\Harbour\blue, 'C:\t\Harbour\old boats' -Force | Out-Null; Start-It 'C:\t\Harbour'
function Spot($s) { $r = (Named $s).Current.BoundingRectangle; $p = New-Object W+P; [W]::ClientToScreen($h, [ref]$p) | Out-Null; $p.x = [int]$r.Left; $p.y = [int]($r.Top + $r.Height / 2); $p }
function Down($x, $y) { [W]::SetCursorPos($x, $y) | Out-Null; Start-Sleep -Milliseconds 60; [W]::mouse_event(2, 0, 0, 0, [UIntPtr]::Zero) }; function Up { [W]::mouse_event(4, 0, 0, 0, [UIntPtr]::Zero) }
function Tap($x, $y) { Down $x $y; Start-Sleep -Milliseconds 30; Up }
$f = [W]::GetDpiForWindow($h) / 96; $q = Spot 'old boats*'; $x = [int]($q.x + 50 * $f); "     the row starts at $($q.x), $($q.y)"
Tap $x $q.y; Start-Sleep -Milliseconds 900; Shot '1 chosen'; Say ((Words) -notlike '*New name*') 'one click only chooses it'; Tap $x $q.y; Start-Sleep -Milliseconds 1100; Shot '2 written in'; Say ((Words) -like '*New name*') 'one more, and its name can be changed'
$b = (Named 'New name').Current.BoundingRectangle; "     the field: $b"; Down ([int]($x - 8 * $f)) $q.y; foreach ($k in 1..12) { [W]::SetCursorPos([int]($x + $k * 8 * $f), $q.y) | Out-Null; Start-Sleep -Milliseconds 15 }; Shot '3 marked'; Up; Start-Sleep -Milliseconds 200; [Windows.Forms.Clipboard]::Clear(); Key 0x43 -ctrl; Start-Sleep -Milliseconds 300; $c = [Windows.Forms.Clipboard]::GetText(); Say ($c.Length -gt 1 -and 'old boats'.EndsWith($c)) "copied what was marked: '$c'"
[Windows.Forms.Clipboard]::SetText('new nets'); Key 0x41 -ctrl; Key 0x56 -ctrl; Shot '4 pasted'; Key 0x0d; Say (Wait-For 'x' { Test-Path 'C:\t\Harbour\new nets' }) 'pasted, and it has that name'; Say (!(Test-Path 'C:\t\Harbour\old boats') -and (Test-Path C:\t\Harbour\blue)) 'and nothing else changed'
Start-Sleep -Milliseconds 600; $q = Spot 'blue*'; Tap $x $q.y; Start-Sleep -Milliseconds 60; Tap $x $q.y; Start-Sleep -Milliseconds 1200; Shot '5 opened'; Say ((Words) -like '*This folder is empty*') 'two quick clicks still open a folder'; $p.CloseMainWindow() | Out-Null; $p.WaitForExit(6000) | Out-Null
Get-Content "$env:LOCALAPPDATA\Kaido\Problems\*" -EA 0 | Select-Object -Last 5 | % { "     $_" }
"$($script:bad) bad"

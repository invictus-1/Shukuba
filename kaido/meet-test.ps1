# Two folders of one name put together, and pasting what is gone, with a real window and clipboard. Only in the throwaway Windows; everything in it is made up.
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
function Pics($d, $names, $c) { md $d -Force | Out-Null; foreach ($n in $names) { $b = New-Object Drawing.Bitmap 900, 600; $g = [Drawing.Graphics]::FromImage($b); $g.Clear($c); $b.Save("$d\$n.png"); $g.Dispose(); $b.Dispose() } }
function Sums($p) { $l = $p.Length; (Get-ChildItem -LiteralPath $p -Recurse -Force | Sort-Object FullName | % { "$($_.FullName.Substring($l)) $(if (!$_.PSIsContainer) { (Get-FileHash -LiteralPath $_.FullName).Hash })" }) -join "`n" }
$t = 'C:\t'; Pics "$t\Phone\Images" (1..40 | % { "phone $_" }) 'Coral'; Pics "$t\Phone\Images\Trip" (1..10 | % { "trip $_" }) 'Teal'; Pics "$t\images" (1..40 | % { "old $_" }) 'Navy'; Pics "$t\images\trip" @('other') 'Gold'; $before = Sums $t
Start-It "$t\Phone"; Start-Sleep 1; Key 0x24; Key 0x58 -ctrl; Start-Sleep -Milliseconds 500; Key 0x08; Start-Sleep 1
Say ((Words) -like '*Paste “Images”*') 'pasting is offered'; Key 0x56 -ctrl; $ok = Wait-For '' { (Get-ChildItem "$t\images" -File).Count -eq 80 }; Start-Sleep 1; Shot 'together'
Say ($ok -and (Get-ChildItem "$t\images\trip").Count -eq 11 -and !(Test-Path "$t\Phone\Images")) 'one folder now, with everything of both'; Say ((Words) -like '*Put together*') 'it says so'
Key 0x5a -ctrl; Wait-For '' { Test-Path "$t\Phone\Images\Trip\trip 10.png" } | Out-Null; Start-Sleep 1; Say ((Sums $t) -eq $before) 'Ctrl + Z: every file is where it was'
# Copied, and deleted by another program while another folder is open.
[IO.File]::WriteAllText("$t\Phone\pack.zip", 'x'); [Windows.Forms.Clipboard]::Clear(); $l = New-Object Collections.Specialized.StringCollection; $l.Add("$t\Phone\pack.zip") | Out-Null; [Windows.Forms.Clipboard]::SetFileDropList($l); Start-Sleep 1; Say ((Words) -like '*Copy “pack.zip” here*') 'a copy from another program is offered'
[IO.File]::Delete("$t\Phone\pack.zip"); Key 0x74; Start-Sleep 1; Shot 'gone'; Say ((Words) -notlike '*pack.zip*here*') 'gone, and not offered any more'
[IO.File]::WriteAllText("$t\Phone\pack.zip", 'x'); Key 0x74; Start-Sleep 1; Say ((Words) -like '*Copy “pack.zip” here*') 'back again, it is'
Stop-Process -Id $p.Id -Force; "$script:bad bad"

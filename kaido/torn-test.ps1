# A drive with a folder that is really damaged: Kaidō has to say so, everywhere. Only in the throwaway Windows; everything is made up.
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



md C:\t, C:\w -Force | Out-Null; "create vdisk file=C:\w\d.vhd maximum=300 type=fixed`nselect vdisk file=C:\w\d.vhd`nattach vdisk`ncreate partition primary`nformat fs=ntfs quick label=Harbour`nassign letter=V" | Set-Content C:\w\d.txt; diskpart /s C:\w\d.txt | Out-Null
fsutil repair set V: 0 | Out-Null; md V:\Harbor\Torn, V:\Harbor\Whole | Out-Null; foreach ($i in 1..500) { [IO.File]::WriteAllText("V:\Harbor\Torn\lantern in the torn folder $i.txt", 'x') }; foreach ($i in 1..40) { [IO.File]::WriteAllText("V:\Harbor\Whole\lantern whole $i.txt", 'x') }
"select vdisk file=C:\w\d.vhd`ndetach vdisk" | Set-Content C:\w\o.txt; diskpart /s C:\w\o.txt | Out-Null; Start-Sleep 1
Add-Type 'using System; using System.IO; using System.Text; public static class T { public static int Tear(string f, string word) { var b = File.ReadAllBytes(f); var w = Encoding.Unicode.GetBytes(word); int n = 0; for (int i = 0; i + 4096 <= b.Length; i += 4096) { if (b[i] != 73 || b[i + 1] != 78 || b[i + 2] != 68 || b[i + 3] != 88) continue; bool has = false; for (int k = i + 64; k + w.Length < i + 4096 && !has; k += 2) { has = true; for (int j = 0; j < w.Length; j++) if (b[k + j] != w[j]) { has = false; break; } } if (has) { n++; for (int j = 0; j < 4096; j++) b[i + j] = 0x58; } } File.WriteAllBytes(f, b); return n; } }'
"     $([T]::Tear('C:\w\d.vhd', 'the torn folder')) pieces of the folder's list torn"
"select vdisk file=C:\w\d.vhd`nattach vdisk" | Set-Content C:\w\i.txt; diskpart /s C:\w\i.txt | Out-Null; for ($i = 0; $i -lt 50 -and !(Test-Path V:\Harbor\Whole); $i++) { Start-Sleep -Milliseconds 200 }; fsutil repair set V: 0 | Out-Null
$e = cmd /c 'dir V:\Harbor\Torn 2>&1' | Out-String; "     Windows says: $(($e.Trim() -split "`n")[-1].Trim())"; Say ($e -match 'corrupt|not found|cannot find|unreadable') 'Windows itself can''t read it'
Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes
function Heard { ([Windows.Automation.AutomationElement]::FromHandle($h).FindAll('Descendants', [Windows.Automation.Condition]::TrueCondition) | % { $_.Current.Name }) -join "`n" }
Start-It 'V:\Harbor\Whole'; $p.Refresh(); $was = $p.MainWindowTitle
Key 0x4c -ctrl; Put-Text 'V:\Harbor\Torn'; Key 0x0d; Start-Sleep 1; $t = Heard; Shot '1 opened'; $p.Refresh(); Say ($t -match 'it is damaged on the drive') "opening it: $((($t -split "`n") -match 'damaged')[0])"; Say ($p.MainWindowTitle -eq $was) "Kaidō stays where it was: $($p.MainWindowTitle)"
Say ($t -notmatch 'This folder is empty') 'and doesn''t call it empty'
Key 0x1b; Key 0x46 -ctrl -shift; Start-Sleep 4; Put-Text 'lantern'; Start-Sleep 2; $t = Heard; Shot '2 search'; Say ($t -match 'Torn” is damaged on the drive') "the search: $((($t -split "`n") -match 'damaged')[0])"; Say ($t -match 'lantern whole') 'and finds the others'
Key 0x1b; Key 0x1b; Start-Sleep -Milliseconds 400; Start-Process C:\mine\kaido.exe -ArgumentList '"V:\Harbor"'; Start-Sleep 1; Key 0x20; Start-Sleep 2; $t = Heard; Shot '3 space'; "     $((($t -split "`n") -match 'damaged')[0])"
$p.Refresh(); Say (!$p.HasExited -and $p.Responding) 'Kaidō is still there and answers'
Get-Content "$env:LOCALAPPDATA\Kaido\Problems\*" -EA 0 | Select-Object -Last 5 | % { "     $_".Substring(0, [Math]::Min(200, "     $_".Length)) }
"$($script:bad) bad"

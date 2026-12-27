# Second part. What happens when Explorer steps aside, and whether it comes back. Only in the throwaway Windows.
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
function Click($x, $y) { $f = [W]::GetDpiForWindow($h) / 96; $x = [int]($x * $f); $y = [int]($y * $f); $p = New-Object W+P; $p.x = $x; $p.y = $y; [W]::ClientToScreen($h, [ref]$p) | Out-Null; [W]::SetCursorPos($p.x, $p.y) | Out-Null; Start-Sleep -Milliseconds 80; [W]::mouse_event(2, 0, 0, 0, [UIntPtr]::Zero); [W]::mouse_event(4, 0, 0, 0, [UIntPtr]::Zero); Start-Sleep -Milliseconds 200 }
function Right-Click($x, $y) { $f = [W]::GetDpiForWindow($h) / 96; $p = New-Object W+P; $p.x = [int]($x * $f); $p.y = [int]($y * $f); [W]::ClientToScreen($h, [ref]$p) | Out-Null; [W]::SetCursorPos($p.x, $p.y) | Out-Null; Start-Sleep -Milliseconds 80; [W]::mouse_event(8, 0, 0, 0, [UIntPtr]::Zero); [W]::mouse_event(16, 0, 0, 0, [UIntPtr]::Zero); Start-Sleep -Milliseconds 300 }
function Shot($n) { $r = New-Object W+R; [W]::GetWindowRect($h, [ref]$r) | Out-Null; $b = New-Object Drawing.Bitmap ($r.r - $r.l), ($r.b - $r.t); $g = [Drawing.Graphics]::FromImage($b); $g.CopyFromScreen($r.l, $r.t, 0, 0, $b.Size); $b.Save("C:\out\$n.png"); $g.Dispose(); $b.Dispose() }
function Start-It($folder) { $script:p = Start-Process C:\mine\kaido.exe -ArgumentList "`"$folder`"" -PassThru; for ($i = 0; $i -lt 60 -and [int64]$p.MainWindowHandle -eq 0; $i++) { Start-Sleep -Milliseconds 100; $p.Refresh() }; $script:h = $p.MainWindowHandle; [W]::SetForegroundWindow($h) | Out-Null; Start-Sleep -Milliseconds 700 }
function Wait-For($s, $f) { for ($i = 0; $i -lt 100; $i++) { if (& $f) { return $true }; Start-Sleep -Milliseconds 100 }; $false }


Add-Type @'
using System; using System.Runtime.InteropServices; using System.Text;
public static class D { [DllImport("user32", CharSet = CharSet.Unicode)] public static extern IntPtr FindWindowW(string c, string t); [DllImport("user32", CharSet = CharSet.Unicode)] public static extern int GetClassNameW(IntPtr h, StringBuilder s, int n); [DllImport("user32", CharSet = CharSet.Unicode)] public static extern int GetWindowTextW(IntPtr h, StringBuilder s, int n); [DllImport("user32")] public static extern IntPtr GetShellWindow(); [DllImport("user32")] public static extern uint GetWindowThreadProcessId(IntPtr h, out uint p);
[DllImport("user32")] public static extern IntPtr GetForegroundWindow(); public static string Front() { var h = GetForegroundWindow(); var a = new StringBuilder(200); var b = new StringBuilder(200); GetClassNameW(h, a, 200); GetWindowTextW(h, b, 200); return a + " / " + b; } }
'@
function Screen($n) { $s = [Windows.Forms.Screen]::PrimaryScreen.Bounds; $b = New-Object Drawing.Bitmap $s.Width, $s.Height; $g = [Drawing.Graphics]::FromImage($b); $g.CopyFromScreen(0, 0, 0, 0, $b.Size); $k = New-Object Drawing.Bitmap $b, ([int]($s.Width / 2)), ([int]($s.Height / 2)); $k.Save("C:\out\$n.png"); $g.Dispose(); $b.Dispose(); $k.Dispose() }
function Tray { [D]::FindWindowW('Shell_TrayWnd', $null) }
function Shells { @(Get-Process explorer -EA 0).Count }
function Press([byte[]]$v) { $z = [UIntPtr]::Zero; foreach ($x in $v) { [W]::keybd_event($x, 0, 0, $z); Start-Sleep -Milliseconds 50 }; [array]::Reverse($v); foreach ($x in $v) { [W]::keybd_event($x, 0, 2, $z) }; Start-Sleep -Milliseconds 1800 }
function Look($name) { foreach ($k in @(@('Windows key', [byte[]](0x5B)), @('Win + E', [byte[]](0x5B, 0x45)), @('Win + V', [byte[]](0x5B, 0x56)), @('Win + .', [byte[]](0x5B, 0xBE)), @('Win + Shift + S', [byte[]](0x5B, 0x10, 0x53)), @('Win + I', [byte[]](0x5B, 0x49)), @('Win + R', [byte[]](0x5B, 0x52)))) { Press $k[1]; "     $($k[0]): $([D]::Front())"; if ($k[0] -in 'Windows key', 'Win + I', 'Win + V') { Screen "$name $($k[0] -replace '\W', '')" }; Key 0x1b; Get-Process kaido, SystemSettings -EA 0 | Stop-Process -Force -EA 0; Start-Sleep -Milliseconds 300 } }

# Which programs and services still work without Explorer, and with Windows' own helper for Store apps (ShellAppRuntime).
Add-Type @"
using System; using System.Runtime.InteropServices;
public static class A { [ComImport, Guid("45BA127D-10A8-46EA-8AB7-56EA9078943C")] class M { } [ComImport, Guid("2e941141-7f97-4756-ba1d-9decde894a3d"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)] interface I { int ActivateApplication([MarshalAs(UnmanagedType.LPWStr)] string a, [MarshalAs(UnmanagedType.LPWStr)] string b, int o, out uint p); }
public static string Go(string id) { try { uint p; int r = ((I)new M()).ActivateApplication(id, null, 0, out p); return r == 0 ? "started, " + p : "0x" + r.ToString("x8"); } catch (Exception e) { return e.Message.Split('\n')[0]; } } }
"@
$set = 'windows.immersivecontrolpanel_cw5n1h2txyewy!microsoft.windows.immersivecontrolpanel'
function Try-All($n) { "--- $n"; "     Settings as a Store app: $([A]::Go($set))"; Start-Sleep 3; "       in front: $([D]::Front())"; Screen "$n settings"; Get-Process SystemSettings -EA 0 | Stop-Process -Force; Start-Sleep -Milliseconds 500
  try { Start-Process 'ms-settings:display'; '     ms-settings: accepted' } catch { "     ms-settings: $($_.Exception.Message)" }; Start-Sleep 3; "       in front: $([D]::Front())"; Get-Process SystemSettings -EA 0 | Stop-Process -Force
  $w = Start-Process cmd '/k title Harbour' -PassThru; Start-Sleep 2; "     an ordinary program: $([D]::Front())"; Stop-Process -Id $w.Id -Force -EA 0
  $q = Start-Process powershell '-NoProfile -STA -Command "Add-Type -AssemblyName System.Windows.Forms; $d = New-Object Windows.Forms.SaveFileDialog; $d.FileName = ''harbour''; [void]$d.ShowDialog()"' -PassThru; Start-Sleep 6; "     Save as: $([D]::Front())"; Screen "$n save"; Stop-Process -Id $q.Id -Force -EA 0; Start-Sleep -Milliseconds 500 }
Try-All 'with Explorer'
[W]::PostMessageW((Tray), 0x5B4, [IntPtr]::Zero, [IntPtr]::Zero) | Out-Null; Start-Sleep 5; Try-All 'without'
Start-Process "$env:SystemRoot\System32\ShellAppRuntime.exe"; Start-Sleep 4; "     ShellAppRuntime runs: $([bool](Get-Process ShellAppRuntime -EA 0)), $([int]((Get-Process ShellAppRuntime -EA 0).WorkingSet64 / 1MB)) MB"; Try-All 'with the helper'
Press ([byte[]](0x5B)); "     Windows key: $([D]::Front())"; Press ([byte[]](0x5B, 0x56)); "     Win + V: $([D]::Front())"; Press ([byte[]](0x5B, 0xBE)); "     Win + .: $([D]::Front())"; Press ([byte[]](0x5B, 0x10, 0x53)); "     Win + Shift + S: $([D]::Front())"
Get-Process ShellAppRuntime -EA 0 | Stop-Process -Force; Start-Sleep 1; Start-Process "$env:SystemRoot\explorer.exe"; Start-Sleep 5; Say ([int64](Tray) -ne 0 -and [int64][D]::GetShellWindow() -ne 0) 'Explorer is back as the desktop'
"$($script:bad) bad"

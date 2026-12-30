# Windows' taskbar hides by itself and Windows keeps no room for it: every look of the menu still stands above it, with Windows' taskbar and with ours. Only in the throwaway Windows.
. C:\mine\test-tools.ps1
Add-Type @'
using System; using System.Text; using System.Runtime.InteropServices;
public static class Z { delegate bool E(IntPtr h, IntPtr l); [DllImport("user32")] static extern bool EnumWindows(E e, IntPtr l); [DllImport("user32", CharSet = CharSet.Unicode)] static extern int GetClassNameW(IntPtr h, StringBuilder s, int n); [DllImport("user32", CharSet = CharSet.Unicode)] static extern int GetWindowTextW(IntPtr h, StringBuilder s, int n); [DllImport("user32")] static extern bool IsWindowVisible(IntPtr h); [DllImport("user32")] static extern uint GetWindowThreadProcessId(IntPtr h, out uint p); [DllImport("dwmapi")] static extern int DwmGetWindowAttribute(IntPtr h, int a, out int v, int n);
[StructLayout(LayoutKind.Sequential)] public struct R { public int l, t, r, b; } [DllImport("user32")] static extern bool GetWindowRect(IntPtr h, out R r);
[StructLayout(LayoutKind.Sequential)] struct AB { public int n; public IntPtr h; public uint m, e; public R r; public IntPtr l; } [DllImport("user32", CharSet = CharSet.Unicode)] static extern IntPtr FindWindowW(string c, string n); [DllImport("shell32")] static extern IntPtr SHAppBarMessage(uint m, ref AB d);
public static void Hides(bool on) { var d = new AB(); d.n = Marshal.SizeOf(d); d.h = FindWindowW("Shell_TrayWnd", null); d.l = (IntPtr)(on ? 1 : 0); SHAppBarMessage(10, ref d); }
static string Of(string start, string title, string exe) { string a = ""; EnumWindows((h, l) => { var s = new StringBuilder(80); GetClassNameW(h, s, 80); var t = new StringBuilder(80); GetWindowTextW(h, t, 80); R r; int c; uint p; GetWindowThreadProcessId(h, out p); if (a == "" && s.ToString().StartsWith(start) && (title == null || t.ToString() == title) && IsWindowVisible(h) && DwmGetWindowAttribute(h, 14, out c, 4) == 0 && c == 0 && GetWindowRect(h, out r) && r.r - r.l > 300) { try { if (System.Diagnostics.Process.GetProcessById((int)p).ProcessName.ToLower() == exe) a = r.l + " " + r.t + " " + r.r + " " + r.b; } catch { } } return true; }, IntPtr.Zero); return a; }
[DllImport("user32")] static extern bool SystemParametersInfoW(uint a, uint b, ref R r, uint f); public static int Down() { var r = new R(); SystemParametersInfoW(0x30, 0, ref r, 0); return r.b; } public static void Free(int w, int h) { var r = new R(); r.r = w; r.b = h; /* Without telling anybody: Explorer would put it right at once. */ SystemParametersInfoW(0x2F, 0, ref r, 0); }
public static string Menu() { return Of("Noren", "Noren", "noren"); } public static string Theirs() { return Of("Shell_TrayWnd", null, "explorer"); } public static string Ours() { return Of("NorenBar-", null, "noren"); } }
'@
if (!('Z' -as [type])) { 'BAD  the helper did not compile'; exit 1 }
$q = [Windows.Forms.Screen]::PrimaryScreen; $b = $q.Bounds; $x = 'C:\t\Noren.exe'; $env:NOREN_HOME = 'C:\t\homeroom'; md $env:NOREN_HOME -Force | Out-Null
function Away { [K]::SetCursorPos([int]($b.Width / 2), 200) | Out-Null }
if ($env:NOREN_WHAT -ne 'stays') { [Z]::Hides($true); Start-Sleep 3; $w = [Z]::Down(); Say ($w -eq $b.Bottom) "it hides by itself: Windows keeps no room ($w of $($b.Bottom))"
foreach ($own in $false, $true) { $who = if ($own) { 'ours' } else { "Windows'" }
  foreach ($look in 'Retro 7', 'Retro 10', 'Classic', 'Curtain', 'Hall') {
    Get-Process Noren -EA 0 | Stop-Process -Force; Start-Sleep 1; Copy-Item C:\mine\noren.exe $x -Force; [IO.File]::WriteAllText("$env:NOREN_HOME\set.txt", "key=1`nbutton=1`nfiles=0`ncolours=Sumi`nlanguage=en`nlook=$look`n"); if ($own) { [IO.File]::WriteAllText("$env:NOREN_HOME\bar on.txt", '1') } elseif (Test-Path "$env:NOREN_HOME\bar on.txt") { [IO.File]::Delete("$env:NOREN_HOME\bar on.txt") }
    Away; Start-Process $x '--quiet'; $null = Until { Get-Process Noren -EA 0 } 5; Start-Sleep -Milliseconds 3000
    # With the mouse at the edge the taskbar comes; the key opens the menu then.
    [K]::SetCursorPos(400, $b.Bottom - 1) | Out-Null; Start-Sleep -Milliseconds 1000; Key 0x5B; $null = Until { [Z]::Menu() } 5; Start-Sleep -Milliseconds 700; $m = [Z]::Menu(); $t = if ($own) { [Z]::Ours() } else { [Z]::Theirs() }; Shot "room $(if ($own) { 'own' } else { 'win' }) $look"
    if (!$m -or !$t) { Say $false "$who, ${look}: menu '$m', taskbar '$t'" } else { $mb = [int]$m.Split()[3]; $tt = [int]$t.Split()[1]; Say ($mb -le $tt) "$who, ${look}: menu $m ends above the taskbar $t" }
    Key 0x1B; Start-Sleep -Milliseconds 400 } } }
# The taskbar stays, but some other program told Windows that the whole screen is free, before Noren began or while it runs.
[Z]::Hides($false); Start-Sleep 3; $kept = [Z]::Down(); Say ($kept -lt $b.Bottom) "it stays now, free down to $kept"
Get-Process Noren -EA 0 | Stop-Process -Force; [IO.File]::Delete("$env:NOREN_HOME\bar on.txt")
foreach ($moves in 1, 0) { [Z]::Free($b.Width, $kept); Get-Process Noren -EA 0 | Stop-Process -Force; Start-Sleep 1; [IO.File]::WriteAllText("$env:NOREN_HOME\set.txt", "key=1`nbutton=1`nfiles=0`ncolours=Sumi`nlanguage=en`nlook=Retro 7`nmoves=$moves`n"); Away; Start-Process $x '--quiet'; Start-Sleep 4
  foreach ($to in $kept, $b.Bottom, $kept, $b.Bottom) { [Z]::Free($b.Width, $to); Start-Sleep -Milliseconds 1200; Key 0x5B; $null = Until { [Z]::Menu() } 5; Start-Sleep -Milliseconds 700; $m = [Z]::Menu(); $t = [Z]::Theirs(); $w = [Z]::Down(); Say ($m -and $t -and [int]$m.Split()[3] -le [int]$t.Split()[1] -and [int]$t.Split()[1] - [int]$m.Split()[3] -lt 30 -and $w -eq $to) "a taskbar that stays, movement $moves, free down to ${w}: menu $m, taskbar $t"; Key 0x1B; Start-Sleep -Milliseconds 400 } }
[Z]::Free($b.Width, $kept); $way = Start-Process cmd '/c ""C:\t\Back to Windows.cmd" quiet"' -WindowStyle Hidden -PassThru; Say ($way.WaitForExit(20000)) 'the way back is done'; [Z]::Hides($false); "$script:bad bad"

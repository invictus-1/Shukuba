# Second try, only in the throwaway Windows: which way does a "Save as" window really take? Can a folder be put into another program's "Save as" and "Open" window from outside, and does the file's name stay?
$ErrorActionPreference = 'Continue'
Add-Type @'
using System; using System.Text; using System.Collections.Generic; using System.Runtime.InteropServices; public static class Q {
delegate bool Each(IntPtr h, IntPtr l); [DllImport("user32")] static extern bool EnumWindows(Each e, IntPtr l); [DllImport("user32")] static extern bool EnumChildWindows(IntPtr p, Each e, IntPtr l); [DllImport("user32", CharSet = CharSet.Unicode)] static extern int GetClassNameW(IntPtr h, StringBuilder s, int n); [DllImport("user32")] public static extern bool IsWindowVisible(IntPtr h); [DllImport("user32")] public static extern int GetDlgCtrlID(IntPtr h); [DllImport("user32")] public static extern IntPtr GetParent(IntPtr h);
[DllImport("user32", CharSet = CharSet.Unicode)] static extern IntPtr SendMessageTimeoutW(IntPtr h, uint m, IntPtr w, StringBuilder l, uint f, uint t, out IntPtr r); [DllImport("user32", CharSet = CharSet.Unicode)] static extern IntPtr SendMessageTimeoutW(IntPtr h, uint m, IntPtr w, string l, uint f, uint t, out IntPtr r); [DllImport("user32")] public static extern bool PostMessageW(IntPtr h, uint m, IntPtr w, IntPtr l); [DllImport("user32")] public static extern void keybd_event(byte k, byte s, uint f, UIntPtr e); [DllImport("user32")] public static extern bool SetForegroundWindow(IntPtr h); [DllImport("user32")] public static extern IntPtr GetForegroundWindow();
public static string Class(IntPtr h) { var s = new StringBuilder(200); GetClassNameW(h, s, 200); return s.ToString(); }
public static string Text(IntPtr h) { var s = new StringBuilder(2000); IntPtr r; SendMessageTimeoutW(h, 0xD, (IntPtr)2000, s, 2, 1000, out r); return s.ToString(); }
[StructLayout(LayoutKind.Sequential)] public struct G { public int size, flags; public IntPtr active, focus, capture, menu, move, caret; public int l, t, r, b; } [DllImport("user32")] static extern bool GetGUIThreadInfo(uint t, ref G g); [DllImport("user32")] static extern uint GetWindowThreadProcessId(IntPtr h, IntPtr p);
public static IntPtr Focus(IntPtr top) { var g = new G(); g.size = Marshal.SizeOf(typeof(G)); GetGUIThreadInfo(GetWindowThreadProcessId(top, IntPtr.Zero), ref g); return g.focus; } [DllImport("user32")] public static extern bool IsWindow(IntPtr h);
public static bool Swap(IntPtr h, string t) { IntPtr r; SendMessageTimeoutW(h, 0xB1, IntPtr.Zero, "", 2, 1000, out r); PostSel(h); return SendMessageTimeoutW(h, 0xC2, (IntPtr)1, t, 2, 1000, out r) != IntPtr.Zero; } [DllImport("user32")] static extern IntPtr SendMessageW(IntPtr h, uint m, IntPtr w, IntPtr l); static void PostSel(IntPtr h) { SendMessageW(h, 0xB1, IntPtr.Zero, (IntPtr)(-1)); }
public static bool Put(IntPtr h, string t) { IntPtr r; return SendMessageTimeoutW(h, 0xC, IntPtr.Zero, t, 2, 1000, out r) != IntPtr.Zero; }
public static List<IntPtr> Tops() { var v = new List<IntPtr>(); EnumWindows((h, l) => { if (IsWindowVisible(h) && Class(h) == "#32770") v.Add(h); return true; }, IntPtr.Zero); return v; }
public static List<IntPtr> Below(IntPtr p) { var v = new List<IntPtr>(); EnumChildWindows(p, (h, l) => { v.Add(h); return true; }, IntPtr.Zero); return v; } }
'@
Add-Type -AssemblyName System.Drawing, System.Windows.Forms
function Shot($n) { $b = New-Object Drawing.Bitmap ([Windows.Forms.Screen]::PrimaryScreen.Bounds.Width), ([Windows.Forms.Screen]::PrimaryScreen.Bounds.Height); $g = [Drawing.Graphics]::FromImage($b); $g.CopyFromScreen(0, 0, 0, 0, $b.Size); $b.Save("C:\out\$n.png"); $g.Dispose(); $b.Dispose() }
function Get-Dialog { for ($i = 0; $i -lt 80; $i++) { $t = [Q]::Tops(); foreach ($h in $t) { if (@([Q]::Below($h) | ? { [Q]::Class($_) -eq 'Edit' }).Count) { Start-Sleep -Milliseconds 700; return $h } }; Start-Sleep -Milliseconds 100 }; [IntPtr]::Zero }
function Edits($h) { [Q]::Below($h) | ? { [Q]::Class($_) -eq 'Edit' } | % { $p = [Q]::GetParent($_); [pscustomobject]@{ h = $_; id = [Q]::GetDlgCtrlID($_); parent = [Q]::Class($p); pid2 = [Q]::GetDlgCtrlID($p); seen = [Q]::IsWindowVisible($_); text = [Q]::Text($_) } } }
function Place($h) { ([Q]::Below($h) | ? { [Q]::Class($_) -eq 'ToolbarWindow32' } | % { [Q]::Text($_) } | ? { $_ -match ':' }) -join ' | ' }

$z = [UIntPtr]::Zero; function Press($k, [int[]]$with = @()) { foreach ($w in $with) { [Q]::keybd_event($w, 0, 0, $z) }; [Q]::keybd_event($k, 0, 0, $z); [Q]::keybd_event($k, 0, 2, $z); foreach ($w in $with) { [Q]::keybd_event($w, 0, 2, $z) } }
$from = 'C:\t\First'; $to = 'C:\t\Harbour 写真 100%'; md $from, $to -Force | Out-Null
$code = @"
Add-Type -AssemblyName System.Windows.Forms; `$d = New-Object System.Windows.Forms.KIND; `$d.InitialDirectory = 'C:\t\First'; `$d.FileName = 'sunset over the bay.png'; `$d.Filter = 'Pictures|*.png|All|*.*'; `$d.CheckFileExists = `$false; `$r = `$d.ShowDialog(); Set-Content C:\t\answer.txt "`$r `$(`$d.FileName)" -Encoding utf8
"@
function Way($way, $kind) {
    "--- $way, $kind"; Set-Content C:\t\answer.txt 'nothing yet'; Set-Content C:\t\ask.ps1 $code.Replace('KIND', $kind) -Encoding utf8; $p = Start-Process powershell -ArgumentList '-NoProfile -STA -ExecutionPolicy Bypass -File C:\t\ask.ps1' -WindowStyle Hidden -PassThru; $h = Get-Dialog; if ($h -eq 0) { 'BAD  no window'; return }
    [Q]::SetForegroundWindow($h) | Out-Null; $x = Edits $h | ? { $_.seen -and $_.id -in 1001, 1148 } | Select-Object -First 1; "  before: $(Place $h), '$($x.text)'"; $s = [Diagnostics.Stopwatch]::StartNew()
    switch ($way) {
        'name line, replaced like typing' { [Q]::Swap($x.h, "$to\") | Out-Null; [Q]::PostMessageW($h, 0x111, [IntPtr]1, [IntPtr]::Zero) | Out-Null }
        'name line, told the box' { [Q]::Put($x.h, "$to\") | Out-Null; $c = [Q]::GetParent($x.h); [Q]::PostMessageW([Q]::GetParent($c), 0x111, [IntPtr](5 * 65536 + [Q]::GetDlgCtrlID($c)), $c) | Out-Null; Start-Sleep -Milliseconds 60; [Q]::PostMessageW($h, 0x111, [IntPtr]1, [IntPtr]::Zero) | Out-Null }
        default {
            if ($way -like '*Alt + D*') { Press 0x44 @(0x12) } else { Press 0x4C @(0x11) }; $f = [IntPtr]::Zero; for ($i = 0; $i -lt 40; $i++) { Start-Sleep -Milliseconds 25; $f = [Q]::Focus($h); if ($f -ne $x.h -and [Q]::Class($f) -eq 'Edit') { break } }
            $chain = @(); $q = $f; while ($q -ne 0 -and $q -ne $h) { $chain += "$([Q]::Class($q)) $([Q]::GetDlgCtrlID($q))"; $q = [Q]::GetParent($q) }; "  the address line after $($s.ElapsedMilliseconds) ms: $($chain -join ' < '), '$([Q]::Text($f))'"; if ([Q]::Class($f) -ne 'Edit' -or $f -eq $x.h) { Shot "$way $kind"; break }
            [Q]::Put($f, $to) | Out-Null; if ($way -like '*posted*') { [Q]::PostMessageW($f, 0x100, [IntPtr]13, [IntPtr]0x1C0001) | Out-Null; [Q]::PostMessageW($f, 0x101, [IntPtr]13, [IntPtr]0xC01C0001L) | Out-Null } else { Press 13 }
        }
    }
    for ($i = 0; $i -lt 60 -and [Q]::IsWindow($h) -and (Place $h) -notlike "*$to*"; $i++) { Start-Sleep -Milliseconds 25 }; "  after $($s.ElapsedMilliseconds) ms: open $([Q]::IsWindow($h)), $(Place $h), name '$([Q]::Text($x.h))'"; Start-Sleep -Milliseconds 300; Shot "$way $kind"
    if ([Q]::IsWindow($h)) { $f = [Q]::Focus($h); "  on: $([Q]::Class($f)) $([Q]::GetDlgCtrlID($f))"; [Q]::PostMessageW($h, 0x111, [IntPtr]1, [IntPtr]::Zero) | Out-Null }; if (!$p.WaitForExit(2500)) { "  still open: $([Q]::Text($h))"; [Q]::PostMessageW($h, 0x111, [IntPtr]2, [IntPtr]::Zero) | Out-Null; if (!$p.WaitForExit(2000)) { $p.Kill() } }; "  answer: $(Get-Content C:\t\answer.txt -Encoding utf8)"
}
foreach ($k in 'SaveFileDialog', 'OpenFileDialog') { foreach ($w in 'address line, posted Enter', 'address line, real Enter', 'address line by Alt + D, posted Enter', 'name line, replaced like typing', 'name line, told the box') { if ($k -eq 'OpenFileDialog' -and $w -like 'name*') { continue }; Way $w $k } }
'done'

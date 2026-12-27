# Tries, only in the throwaway Windows: can a folder be put into another program's "Save as" and "Open" window from outside, and does the file's name stay?
$ErrorActionPreference = 'Continue'
Add-Type @'
using System; using System.Text; using System.Collections.Generic; using System.Runtime.InteropServices; public static class Q {
delegate bool Each(IntPtr h, IntPtr l); [DllImport("user32")] static extern bool EnumWindows(Each e, IntPtr l); [DllImport("user32")] static extern bool EnumChildWindows(IntPtr p, Each e, IntPtr l); [DllImport("user32", CharSet = CharSet.Unicode)] static extern int GetClassNameW(IntPtr h, StringBuilder s, int n); [DllImport("user32")] public static extern bool IsWindowVisible(IntPtr h); [DllImport("user32")] public static extern int GetDlgCtrlID(IntPtr h); [DllImport("user32")] public static extern IntPtr GetParent(IntPtr h);
[DllImport("user32", CharSet = CharSet.Unicode)] static extern IntPtr SendMessageTimeoutW(IntPtr h, uint m, IntPtr w, StringBuilder l, uint f, uint t, out IntPtr r); [DllImport("user32", CharSet = CharSet.Unicode)] static extern IntPtr SendMessageTimeoutW(IntPtr h, uint m, IntPtr w, string l, uint f, uint t, out IntPtr r); [DllImport("user32")] public static extern bool PostMessageW(IntPtr h, uint m, IntPtr w, IntPtr l); [DllImport("user32")] public static extern void keybd_event(byte k, byte s, uint f, UIntPtr e); [DllImport("user32")] public static extern bool SetForegroundWindow(IntPtr h); [DllImport("user32")] public static extern IntPtr GetForegroundWindow();
public static string Class(IntPtr h) { var s = new StringBuilder(200); GetClassNameW(h, s, 200); return s.ToString(); }
public static string Text(IntPtr h) { var s = new StringBuilder(2000); IntPtr r; SendMessageTimeoutW(h, 0xD, (IntPtr)2000, s, 2, 1000, out r); return s.ToString(); }
public static bool Put(IntPtr h, string t) { IntPtr r; return SendMessageTimeoutW(h, 0xC, IntPtr.Zero, t, 2, 1000, out r) != IntPtr.Zero; }
public static List<IntPtr> Tops() { var v = new List<IntPtr>(); EnumWindows((h, l) => { if (IsWindowVisible(h) && Class(h) == "#32770") v.Add(h); return true; }, IntPtr.Zero); return v; }
public static List<IntPtr> Below(IntPtr p) { var v = new List<IntPtr>(); EnumChildWindows(p, (h, l) => { v.Add(h); return true; }, IntPtr.Zero); return v; } }
'@
Add-Type -AssemblyName System.Drawing, System.Windows.Forms
function Shot($n) { $b = New-Object Drawing.Bitmap ([Windows.Forms.Screen]::PrimaryScreen.Bounds.Width), ([Windows.Forms.Screen]::PrimaryScreen.Bounds.Height); $g = [Drawing.Graphics]::FromImage($b); $g.CopyFromScreen(0, 0, 0, 0, $b.Size); $b.Save("C:\out\$n.png"); $g.Dispose(); $b.Dispose() }
function Get-Dialog { for ($i = 0; $i -lt 80; $i++) { $t = [Q]::Tops(); foreach ($h in $t) { if (@([Q]::Below($h) | ? { [Q]::Class($_) -eq 'Edit' }).Count) { Start-Sleep -Milliseconds 700; return $h } }; Start-Sleep -Milliseconds 100 }; [IntPtr]::Zero }
function Edits($h) { [Q]::Below($h) | ? { [Q]::Class($_) -eq 'Edit' } | % { $p = [Q]::GetParent($_); [pscustomobject]@{ h = $_; id = [Q]::GetDlgCtrlID($_); parent = [Q]::Class($p); pid2 = [Q]::GetDlgCtrlID($p); seen = [Q]::IsWindowVisible($_); text = [Q]::Text($_) } } }
function Place($h) { ([Q]::Below($h) | ? { [Q]::Class($_) -eq 'ToolbarWindow32' } | % { [Q]::Text($_) } | ? { $_ -match ':' }) -join ' | ' }
function Try-It($n, $h, $to) {
    "--- $n"; "title $([Q]::Text($h)), in front: $([Q]::GetForegroundWindow() -eq $h)"; $e = @(Edits $h); $e | % { "  edit $($_.id) in $($_.parent) $($_.pid2) seen $($_.seen) '$($_.text)'" }; "  button 1: '$(([Q]::Below($h) | ? { [Q]::GetDlgCtrlID($_) -eq 1 -and [Q]::Class($_) -eq 'Button' } | % { [Q]::Text($_) }) -join ',')'"; "  before: $(Place $h)"; Shot "$n 1"
    $x = $e | ? { $_.seen -and $_.id -in 1001, 1148 } | Select-Object -First 1; if (!$x) { 'BAD  no line for the name'; return }; $old = $x.text; $s = [Diagnostics.Stopwatch]::StartNew(); "  put: $([Q]::Put($x.h, $to))"; [Q]::PostMessageW($h, 0x111, [IntPtr]1, [IntPtr]::Zero) | Out-Null
    for ($i = 0; $i -lt 40 -and (Place $h) -notlike "*$to*"; $i++) { Start-Sleep -Milliseconds 25 }; "  after $($s.ElapsedMilliseconds) ms: $(Place $h), name now '$([Q]::Text($x.h))'"; Start-Sleep -Milliseconds 300; "  a little later: '$([Q]::Text($x.h))'"; if ([Q]::Text($x.h) -ne $old) { [Q]::Put($x.h, $old) | Out-Null; "  put back: '$([Q]::Text($x.h))'" }; Shot "$n 2"
}
md C:\t\First, 'C:\t\Harbour 写真 100%', C:\t\Third -Force | Out-Null; Set-Content C:\t\Third\there.txt x; $to = 'C:\t\Harbour 写真 100%'
$code = @"
Add-Type -AssemblyName System.Windows.Forms; `$d = New-Object System.Windows.Forms.KIND; `$d.InitialDirectory = 'C:\t\First'; `$d.FileName = 'NAME'; `$d.Filter = 'Pictures|*.png|All|*.*'; `$d.CheckFileExists = `$false; `$r = `$d.ShowDialog(); Set-Content C:\t\answer.txt "`$r `$(`$d.FileName)" -Encoding utf8
"@
foreach ($k in @(@('SaveFileDialog', 'sunset over the bay.png'), @('OpenFileDialog', ''), @('SaveFileDialog', 'no ending'))) {
    Set-Content C:\t\ask.ps1 $code.Replace('KIND', $k[0]).Replace('NAME', $k[1]) -Encoding utf8; $p = Start-Process powershell -ArgumentList '-NoProfile -STA -ExecutionPolicy Bypass -File C:\t\ask.ps1' -WindowStyle Hidden -PassThru; $h = Get-Dialog; if ($h -eq 0) { 'BAD  no window'; continue }
    Try-It "$($k[0]) $($k[1].Length)" $h $to; [Q]::PostMessageW($h, 0x111, [IntPtr]1, [IntPtr]::Zero) | Out-Null; if (!$p.WaitForExit(2500)) { "  still open: $([Q]::Text($h))"; [Q]::PostMessageW($h, 0x111, [IntPtr]2, [IntPtr]::Zero) | Out-Null; if (!$p.WaitForExit(2000)) { $p.Kill() } }; "  answer: $(Get-Content C:\t\answer.txt -Encoding utf8)"
}
'--- Edge'; $edge = "${env:ProgramFiles(x86)}\Microsoft\Edge\Application\msedge.exe"; if (Test-Path $edge) {
    Set-Content C:\t\page.html '<title>Made up</title><h1>A made-up page</h1>'; Start-Process $edge '--no-first-run --user-data-dir=C:\t\edge file:///C:/t/page.html'; Start-Sleep 7; $z = [UIntPtr]::Zero; [Q]::keybd_event(17, 0, 0, $z); [Q]::keybd_event(83, 0, 0, $z); [Q]::keybd_event(83, 0, 2, $z); [Q]::keybd_event(17, 0, 2, $z); $h = Get-Dialog; if ($h -eq 0) { 'no window'; Shot 'edge none' } else { Try-It 'Edge' $h $to; [Q]::PostMessageW($h, 0x111, [IntPtr]1, [IntPtr]::Zero) | Out-Null; Start-Sleep 2; "  saved: $((Get-ChildItem $to).Name -join ', ')"; Shot 'Edge 3' }
} else { 'not there' }

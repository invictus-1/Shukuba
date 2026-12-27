# Which calls of other programs an entry of our own as the default reaches, without touching Windows' "open". Only in the throwaway Windows.
if ($env:USERNAME -ne 'WDAGUtilityAccount') { "only in the throwaway Windows"; exit 1 }
Add-Type @'
using System; using System.Runtime.InteropServices; using System.Text; using System.Threading;
public static class S { delegate bool Each(IntPtr h, IntPtr l); [DllImport("user32")] static extern bool EnumWindows(Each e, IntPtr l); [DllImport("user32", CharSet = CharSet.Unicode)] static extern int GetClassNameW(IntPtr h, StringBuilder s, int n); [DllImport("user32")] static extern bool IsWindowVisible(IntPtr h); [DllImport("user32")] static extern bool PostMessageW(IntPtr h, uint m, IntPtr w, IntPtr l); [DllImport("user32")] static extern void keybd_event(byte k, byte s, int f, IntPtr e);
public static int Folders(bool close) { int n = 0; EnumWindows((h, l) => { var a = new StringBuilder(200); GetClassNameW(h, a, 200); if (a.ToString() == "CabinetWClass" && IsWindowVisible(h)) { n++; if (close) PostMessageW(h, 0x10, IntPtr.Zero, IntPtr.Zero); } return true; }, IntPtr.Zero); return n; }
[DllImport("shell32", CharSet = CharSet.Unicode)] static extern IntPtr ShellExecuteW(IntPtr h, string v, string f, string p, string d, int s);
[DllImport("shell32", CharSet = CharSet.Unicode)] static extern int SHParseDisplayName(string n, IntPtr b, out IntPtr p, uint a, out uint o); [DllImport("shell32")] static extern int SHOpenFolderAndSelectItems(IntPtr f, uint n, IntPtr[] v, uint x); [DllImport("ole32")] static extern int CoInitialize(IntPtr p);
static void On(ThreadStart d) { var t = new Thread(() => { CoInitialize(IntPtr.Zero); d(); }); t.IsBackground = true; t.SetApartmentState(ApartmentState.STA); t.Start(); t.Join(4000); }
public static void Run(string verb, string f) { On(() => ShellExecuteW(IntPtr.Zero, verb, f, null, null, 1)); }
public static void Reveal(string f) { On(() => { IntPtr p; uint o; SHParseDisplayName(f, IntPtr.Zero, out p, 0, out o); SHOpenFolderAndSelectItems(p, 0, null, 0); }); }
public static void WinE() { keybd_event(0x5B, 0, 0, IntPtr.Zero); Thread.Sleep(60); keybd_event(0x45, 0, 0, IntPtr.Zero); Thread.Sleep(60); keybd_event(0x45, 0, 2, IntPtr.Zero); keybd_event(0x5B, 0, 2, IntPtr.Zero); } }
'@
$log = 'C:\t\got.txt'; md C:\t\folder -Force | Out-Null; Set-Content C:\t\folder\a.txt x; $c = 'HKCU:\Software\Classes'
Set-Content C:\t\stub.cmd "@echo got %1>>C:\t\got.txt"
function Try-It($name, $do) {
  [S]::Folders($true) | Out-Null; Start-Sleep -Milliseconds 500; Set-Content $log $null; & $do | Out-Null
  for ($i = 0; $i -lt 14; $i++) { Start-Sleep -Milliseconds 250; if ((Get-Item $log).Length -gt 2 -or [S]::Folders($false)) { break } }; Start-Sleep -Milliseconds 300
  $o = if ((Get-Content $log -Raw) -match 'got') { 'OURS' } else { '-' }; "   {0,-34} {1,-5} Explorer windows: {2}" -f $name, $o, [S]::Folders($false)
}
$ws = New-Object -ComObject WScript.Shell; $f = 'C:\t\folder'
function All {
  Try-It 'opened without a word' { [S]::Run($null, $f) }; Try-It 'opened with "open"' { [S]::Run('open', $f) }; Try-It 'opened with "explore"' { [S]::Run('explore', $f) }
  Try-It 'script host' { $ws.Run($f) }; Try-It 'start in a command window' { cmd /c start '""' $f }; Try-It 'show in folder' { [S]::Reveal("$f\a.txt") }; Try-It 'explorer.exe by name' { Start-Process explorer.exe $f }; Try-It 'Win + E' { [S]::WinE() }
}
function Mine($k) { New-Item "$c\$k\shell\kaido\command" -Force -Value 'cmd /c C:\t\stub.cmd "%1"' | Out-Null; Set-Item "$c\$k\shell" kaido }
function Gone($k) { [Microsoft.Win32.Registry]::CurrentUser.DeleteSubKeyTree("Software\Classes\$k\shell", $false) }
'-- nothing changed'; All
'-- our own entry as the default for folders and drives'; Mine 'Directory'; Mine 'Drive'; All; Gone 'Directory'; Gone 'Drive'
'-- our own entry as the default for "Folder"'; Mine 'Folder'; All
'-- both'; Mine 'Directory'; Mine 'Drive'; All; 'Directory', 'Drive', 'Folder' | % { Gone $_ }
'-- taken away again'; All
"0 bad"

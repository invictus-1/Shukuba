# When does Windows' taskbar show a window's new icon? Small made-up programs, each a little different. Only in the throwaway Windows.
if ($env:USERNAME -ne 'WDAGUtilityAccount') { "only in the throwaway Windows"; exit 1 }
Add-Type -AssemblyName System.Drawing, System.Windows.Forms, UIAutomationClient, UIAutomationTypes; md C:\q -Force | Out-Null
Add-Type 'using System; using System.Runtime.InteropServices; public static class M { [DllImport("user32")] public static extern bool SetCursorPos(int x, int y); [DllImport("user32")] public static extern void mouse_event(uint f, int x, int y, int d, UIntPtr e); [DllImport("user32")] public static extern bool SetProcessDPIAware(); }'; [M]::SetProcessDPIAware() | Out-Null
$src = @'
using System; using System.Drawing; using System.Windows.Forms; using System.Runtime.InteropServices;
public class P : Form { string m; [DllImport("user32")] static extern IntPtr SendMessageW(IntPtr h, uint a, IntPtr w, IntPtr l); [DllImport("shell32")] static extern int SHGetPropertyStoreForWindow(IntPtr h, ref Guid g, [MarshalAs(UnmanagedType.Interface)] out IStore s); [DllImport("shell32", CharSet = CharSet.Unicode)] static extern int SetCurrentProcessExplicitAppUserModelID(string s);
[ComImport, Guid("886d8eeb-8cf2-4446-8d02-cdba1dbdcf99"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)] interface IStore { int GetCount(out uint n); int GetAt(uint i, out Key k); int GetValue(ref Key k, out Var v); int SetValue(ref Key k, ref Var v); int Commit(); }
[StructLayout(LayoutKind.Sequential, Pack = 4)] struct Key { public Guid g; public uint id; } [StructLayout(LayoutKind.Sequential)] struct Var { public ushort t, a, b, c; public IntPtr p, q; }
[ComImport, Guid("56FDF342-FD6D-11d0-958A-006097C9A090"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)] interface ITask { int HrInit(); int AddTab(IntPtr h); int DeleteTab(IntPtr h); int ActivateTab(IntPtr h); int SetActiveAlt(IntPtr h); } [ComImport, Guid("56FDF344-FD6D-11d0-958A-006097C9A090")] class TaskC { }
[ComImport, Guid("00021401-0000-0000-C000-000000000046")] class LinkC { }
static void Mark(string f, string id) { var o = new LinkC(); var p = (System.Runtime.InteropServices.ComTypes.IPersistFile)o; p.Load(f, 2); var st = (IStore)o; var k = new Key { g = new Guid("9F4C2855-9F79-4B39-A8D0-E1D42DE1D5F3"), id = 5 }; var v = new Var { t = 31, p = Marshal.StringToCoTaskMemUni(id) }; st.SetValue(ref k, ref v); st.Commit(); p.Save(f, true); }
static IntPtr Dot(Color c) { var b = new Bitmap(48, 48); using (var g = Graphics.FromImage(b)) g.Clear(c); return b.GetHicon(); }
void Wear(Color c) { SendMessageW(Handle, 0x80, (IntPtr)0, Dot(c)); SendMessageW(Handle, 0x80, (IntPtr)1, Dot(c)); }
void Id(string s) { var g = new Guid("886d8eeb-8cf2-4446-8d02-cdba1dbdcf99"); IStore st; SHGetPropertyStoreForWindow(Handle, ref g, out st); var k = new Key { g = new Guid("9F4C2855-9F79-4B39-A8D0-E1D42DE1D5F3"), id = 5 }; var v = new Var { t = 31, p = Marshal.StringToCoTaskMemUni(s) }; st.SetValue(ref k, ref v); if (m.Contains("r")) { k.id = 2; v.p = Marshal.StringToCoTaskMemUni(Application.ExecutablePath + " " + Text + " " + m); st.SetValue(ref k, ref v); k.id = 4; v.p = Marshal.StringToCoTaskMemUni(Text); st.SetValue(ref k, ref v); k.id = 3; v.p = Marshal.StringToCoTaskMemUni("C:\\q\\lime.ico,0"); st.SetValue(ref k, ref v); } st.Commit(); }
protected override void OnHandleCreated(EventArgs e) { base.OnHandleCreated(e); if (m.Contains("a")) Id("Made.Up." + Text); Wear(Color.Red); }
P(string n, string mode) { m = mode; Text = n; ControlBox = !m.Contains("n"); StartPosition = FormStartPosition.Manual; Location = new Point(200, 200); Size = new Size(500, 300);
var t = new Timer { Interval = 1000 }; t.Tick += delegate { t.Stop(); Wear(Color.Blue); if (m.Contains("t")) { var k = (ITask)new TaskC(); k.HrInit(); k.DeleteTab(Handle); k.AddTab(Handle); } if (m.Contains("x")) Text = n + " x"; }; t.Start(); var z = new Timer { Interval = 165000 }; z.Tick += delegate { Close(); }; z.Start(); }
[STAThread] static void Main(string[] a) { if (a[0] == "mark") { Mark(a[1], a[2]); return; } if (a[1].Contains("p")) SetCurrentProcessExplicitAppUserModelID("Made.Up." + a[0]); Application.Run(new P(a[0], a[1])); } }
'@
Add-Type -TypeDefinition $src -ReferencedAssemblies System.Drawing, System.Windows.Forms -OutputAssembly C:\q\p.exe -OutputType WindowsApplication
foreach ($c in 'Lime', 'Magenta', 'Cyan', 'Yellow', 'Red', 'Blue', 'White', 'Gray', 'Maroon', 'Navy', 'Olive', 'Teal', 'Purple', 'Coral', 'Indigo', 'Khaki') { $b = New-Object Drawing.Bitmap 48, 48; $g = [Drawing.Graphics]::FromImage($b); $g.Clear([Drawing.Color]::$c); $f = [IO.File]::Create("C:\q\$c.ico"); [Drawing.Icon]::FromHandle($b.GetHicon()).Save($f); $f.Close() }
Add-Type 'using System; using System.Runtime.InteropServices; public static class N { [DllImport("shell32", CharSet = CharSet.Unicode)] public static extern void SHChangeNotify(int e, uint f, string a, IntPtr b); [DllImport("shell32")] public static extern void SHChangeNotify(int e, uint f, IntPtr a, IntPtr b); }'
$ws = New-Object -ComObject WScript.Shell
function Whole($n) { $s = [Windows.Forms.SystemInformation]::PrimaryMonitorSize; $b = New-Object Drawing.Bitmap $s.Width, $s.Height; $g = [Drawing.Graphics]::FromImage($b); $g.CopyFromScreen(0, 0, 0, 0, $b.Size); $b.Save("C:\out\$n.png"); $script:pic = $b; $g.Dispose() }
$UI = [Windows.Automation.AutomationElement]; $all = [Windows.Automation.Condition]::TrueCondition
function Buttons { foreach ($w in $UI::RootElement.FindAll('Children', $all)) { if ($w.Current.ClassName -eq 'Shell_TrayWnd') { $w.FindAll('Descendants', $all) | ? { $_.Current.ClassName -like '*TaskListButton*' } } } }
function Look($n) { Whole $n; $o = @(); foreach ($e in Buttons) { $r = $e.Current.BoundingRectangle; if ($r.Width -gt 0) { $c = $pic.GetPixel([int]($r.X + $r.Width / 2), [int]($r.Y + $r.Height / 2)); $w = if ($c.R -gt 200 -and $c.G -lt 80) { 'first' } elseif ($c.B -gt 200 -and $c.R -lt 80 -and $c.G -lt 80) { 'NEW' } elseif ($c.G -gt 200 -and $c.R -lt 80) { 'shortcut' } else { "$c" }; $o += "$($e.Current.Name): $w" } }; "$n`: $($o -join '; ')" }
function At($e, $d, $u) { $r = $e.Current.BoundingRectangle; [M]::SetCursorPos([int]($r.X + $r.Width / 2), [int]($r.Y + $r.Height / 2)) | Out-Null; Start-Sleep -Milliseconds 200; [M]::mouse_event($d, 0, 0, 0, [UIntPtr]::Zero); [M]::mouse_event($u, 0, 0, 0, [UIntPtr]::Zero); Start-Sleep -Milliseconds 1200 }

Add-Type 'using System; using System.Runtime.InteropServices; public static class I { [DllImport("shell32", EntryPoint = "SHChangeNotify")] public static extern void Say(int e, uint f, IntPtr a, IntPtr b); [DllImport("shell32", EntryPoint = "SHChangeNotify", CharSet = CharSet.Unicode)] public static extern void At(int e, uint f, string a, IntPtr b); }'
$dir = "$env:APPDATA\Microsoft\Internet Explorer\Quick Launch\User Pinned\TaskBar"; $z = [IntPtr]::Zero
function Colour($n) { Whole 'x'; ($(foreach ($e in Buttons) { $r = $e.Current.BoundingRectangle; if ($e.Current.Name -like "$n*" -and $r.Width -gt 0) { $c = $pic.GetPixel([int]($r.X + $r.Width / 2), [int]($r.Y + $r.Height / 2)); "$($c.R) $($c.G) $($c.B)" } }) -join '; ') }
function Put($at, $c) { $l = $ws.CreateShortcut($at); $l.IconLocation = "C:\q\$c.ico,0"; $l.Save(); [I]::At(0x2000, 0x2005, $at, $z) }
function Kinds { [I]::Say(0x8000000, 0, $z, $z) }
function Item($at) { [I]::At(0x2000, 0x2005, $at, $z) }
function Wait-Ms($n) { Start-Sleep -Milliseconds $n }
Add-Type 'using System; using System.Runtime.InteropServices; public static class V { [DllImport("shell32", CharSet = CharSet.Unicode)] public static extern void SHUpdateImageW(string h, int i, uint f, int n); [DllImport("shell32", CharSet = CharSet.Unicode)] public static extern int Shell_GetCachedImageIndexW(string p, int i, uint f); }'
function Image($c) { $f = "C:\q\$c.ico"; [V]::SHUpdateImageW($f, 0, 0, [V]::Shell_GetCachedImageIndexW($f, 0, 0)) }
$now = { Wait-Ms 500; Put $at $c; foreach ($m in 300, 1200) { Wait-Ms $m; Kinds } }; $too = { Wait-Ms 500; Put $at $c; foreach ($m in 300, 900) { Wait-Ms $m; Kinds; Wait-Ms 300; Image $c } }
$ways = [ordered]@{}; foreach ($i in 1..7) { $ways["as now $i"] = $now; $ways["the picture named too $i"] = $too }
$cs = 'Lime', 'Magenta', 'Cyan', 'Yellow', 'Teal', 'Coral', 'Olive', 'Purple', 'Navy', 'Khaki', 'Indigo', 'Maroon', 'Blue', 'Red', 'Lime'; $nr = 0; $all0 = [Diagnostics.Stopwatch]::StartNew()
foreach ($k in $ways.Keys) {
  if ($all0.ElapsedMilliseconds -gt 125000) { break }
  $c = $cs[$nr]; $nr++; $q = "Q$nr"; Copy-Item C:\q\p.exe "C:\q\$q.exe"; $go = Start-Process "C:\q\$q.exe" $q, 'z' -PassThru; Start-Sleep 2; $at = "$dir\$q.lnk"
  foreach ($try in 2, 1, 2, 1) { if (Test-Path $at) { break }; $e = Buttons | ? { $_.Current.Name -like "$q*" } | Select-Object -First 1; if (!$e) { Start-Sleep 1; continue }; At $e 8 16; Wait-Ms 300; [Windows.Forms.SendKeys]::SendWait('{DOWN}'); Wait-Ms 200; if ($try % 2) { [Windows.Forms.SendKeys]::SendWait('{ENTER}') } else { [Windows.Forms.SendKeys]::SendWait('{DOWN}{ENTER}') }; for ($i = 0; $i -lt 20 -and !(Test-Path $at); $i++) { Wait-Ms 50 } }
  if (!(Test-Path $at)) { "BAD  $k`: never pinned"; try { $go.Kill() } catch {}; continue }
  $w = [Drawing.Color]::FromName($c); $want = "$($w.R) $($w.G) $($w.B)"; & $ways[$k]; $t = [Diagnostics.Stopwatch]::StartNew(); $s = ''; while ($t.ElapsedMilliseconds -lt 1500) { $s = Colour $q; if ($s -like "$want*") { break }; Wait-Ms 200 }
  "$(if ($s -like "$want*") { 'ok  ' } else { 'no  ' }) $k (try $try): wants $want, shows $s, after $($t.ElapsedMilliseconds) ms"; try { $go.Kill() } catch {}; Wait-Ms 300; [IO.File]::Delete($at)
}
'0 bad'

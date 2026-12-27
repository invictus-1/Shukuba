# What both tests with a real window need. Only in the throwaway Windows, everything is made up.
if ($env:USERNAME -ne 'WDAGUtilityAccount') { "only in the throwaway Windows"; exit 1 }
$script:bad = 0; function Say($ok, $t) { if ($ok) { "ok   $t" } else { "BAD  $t"; $script:bad++ } }
Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes, WindowsBase, System.Drawing, System.Windows.Forms
Add-Type @'
using System; using System.Runtime.InteropServices; using System.Text;
public static class K { [DllImport("user32")] public static extern void keybd_event(byte k, byte s, uint f, UIntPtr e); [DllImport("user32")] public static extern IntPtr GetForegroundWindow(); [DllImport("user32", CharSet = CharSet.Unicode)] static extern int GetClassNameW(IntPtr h, StringBuilder s, int n); [DllImport("user32")] static extern uint GetWindowThreadProcessId(IntPtr h, out uint p); [DllImport("user32")] public static extern bool SetProcessDPIAware();
[DllImport("user32", CharSet = CharSet.Unicode)] public static extern IntPtr FindWindowW(string c, string n); [DllImport("user32")] public static extern bool SetForegroundWindow(IntPtr h); [DllImport("user32")] public static extern int SystemParametersInfoW(uint a, uint b, IntPtr c, uint d);
public static string Front() { var s = new StringBuilder(200); GetClassNameW(GetForegroundWindow(), s, 200); return s.ToString(); } [DllImport("user32")] public static extern bool SetCursorPos(int x, int y); [DllImport("user32")] public static extern void mouse_event(uint f, int x, int y, int d, UIntPtr e); public static uint Of() { uint p; GetWindowThreadProcessId(GetForegroundWindow(), out p); return p; } }
'@
[K]::SetProcessDPIAware() | Out-Null; $A = [Windows.Automation.AutomationElement]
function Key($k, [int[]]$with = @()) { $z = [UIntPtr]::Zero; foreach ($w in $with) { [K]::keybd_event($w, 0, 0, $z) }; [K]::keybd_event($k, 0, 0, $z); Start-Sleep -Milliseconds 30; [K]::keybd_event($k, 0, 2, $z); foreach ($w in $with) { [K]::keybd_event($w, 0, 2, $z) }; Start-Sleep -Milliseconds 220 }
function Shot($n) { $q = [Windows.Forms.Screen]::PrimaryScreen.Bounds; $m = New-Object Drawing.Bitmap $q.Width, $q.Height; $c = [Drawing.Graphics]::FromImage($m); $c.CopyFromScreen(0, 0, 0, 0, $m.Size); $m.Save("C:\out\$n.png"); $c.Dispose(); $m.Dispose() }
function All { $A::FromHandle($script:h).FindAll([Windows.Automation.TreeScope]::Descendants, [Windows.Automation.Condition]::TrueCondition) }
function Named($s, $tries = 20) { foreach ($i in 1..$tries) { $e = All | ? { $_.Current.Name -like $s } | Select-Object -First 1; if ($e) { return $e }; Start-Sleep -Milliseconds 100 } }
function Press($s) { $e = Named $s; if ($e) { $e.GetCurrentPattern([Windows.Automation.InvokePattern]::Pattern).Invoke(); Start-Sleep -Milliseconds 400 } else { Say $false "no button $s" } }
# With the real mouse: only then does Windows let the program come to the front.
function Click($s) { $e = Named $s; if ($e) { $r = $e.Current.BoundingRectangle; [K]::SetCursorPos([int]($r.X + $r.Width / 2), [int]($r.Y + $r.Height / 2)) | Out-Null; Start-Sleep -Milliseconds 120; [K]::mouse_event(2, 0, 0, 0, [UIntPtr]::Zero); [K]::mouse_event(4, 0, 0, 0, [UIntPtr]::Zero); Start-Sleep -Milliseconds 400 } else { Say $false "no button $s" } }
function Choose($s) { $e = Named $s; if ($e) { $e.GetCurrentPattern([Windows.Automation.SelectionItemPattern]::Pattern).Select(); Start-Sleep -Milliseconds 400 } else { Say $false "no choice $s" } }
function Toggle($s) { $e = Named $s; if ($e) { $e.GetCurrentPattern([Windows.Automation.TogglePattern]::Pattern).Toggle(); Start-Sleep -Milliseconds 400 } else { Say $false "no switch $s" } }
function Words { (All | % { $_.Current.Name }) -join ' | ' }
function Until($f, $sec = 10) { $t = [Diagnostics.Stopwatch]::StartNew(); while ($t.Elapsed.TotalSeconds -lt $sec) { if (& $f) { $script:took = $t.ElapsedMilliseconds; return $true }; Start-Sleep -Milliseconds 60 }; $false }

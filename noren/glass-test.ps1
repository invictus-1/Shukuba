# Does a window like ours (a popup, no frame, not in the taskbar) get Windows' blurred background, how bright and dark does it get, and how fast is it there after uncloaking? Only in the throwaway Windows.
if ($env:USERNAME -ne 'WDAGUtilityAccount') { "only in the throwaway Windows"; exit 1 }
Add-Type -AssemblyName System.Drawing, System.Windows.Forms
Add-Type -ReferencedAssemblies System.Drawing, System.Windows.Forms @"
using System; using System.Drawing; using System.Runtime.InteropServices; using System.Windows.Forms;
public class Glass : Form { [DllImport("user32")] public static extern bool SetProcessDpiAwarenessContext(IntPtr c); [DllImport("dwmapi")] static extern int DwmSetWindowAttribute(IntPtr h, int k, ref int v, int n); [DllImport("dwmapi")] static extern int DwmExtendFrameIntoClientArea(IntPtr h, int[] m);
bool stay; int alpha, kind, extend; public int said; public Glass(bool dark, int kind, int extend, bool stay, int alpha, string t) { this.stay = stay; this.alpha = alpha; this.kind = kind; this.extend = extend; Text = t; FormBorderStyle = FormBorderStyle.None; ShowInTaskbar = false; TopMost = true; StartPosition = FormStartPosition.Manual; Size = new Size(460, 260); SetStyle(ControlStyles.Opaque | ControlStyles.AllPaintingInWmPaint | ControlStyles.UserPaint, true); var h = Handle; int d = dark ? 1 : 0, r = 2; DwmSetWindowAttribute(h, 20, ref d, 4); DwmSetWindowAttribute(h, 33, ref r, 4); if (extend != 0) DwmExtendFrameIntoClientArea(h, new[] { extend, extend, extend, extend }); said = DwmSetWindowAttribute(h, 38, ref kind, 4); }
protected override CreateParams CreateParams { get { var p = base.CreateParams; p.ExStyle |= 0x80; return p; } }
public void Cloak(bool on) { int v = on ? 1 : 0; DwmSetWindowAttribute(Handle, 13, ref v, 4); }
protected override void WndProc(ref Message m) { if (m.Msg == 0x86 && stay) m.WParam = (IntPtr)1; base.WndProc(ref m); }
protected override void OnPaintBackground(PaintEventArgs e) { } protected override void OnPaint(PaintEventArgs e) { e.Graphics.CompositingMode = System.Drawing.Drawing2D.CompositingMode.SourceCopy; e.Graphics.Clear(Color.FromArgb(alpha, 0, 0, 0)); e.Graphics.FillRectangle(new SolidBrush(Color.FromArgb(255, 200, 40, 40)), 20, 20, 60, 60); } }
public class Wall : Form { public Wall() { FormBorderStyle = FormBorderStyle.None; ShowInTaskbar = false; StartPosition = FormStartPosition.Manual; Bounds = Screen.PrimaryScreen.Bounds; } }
"@
[Glass]::SetProcessDpiAwarenessContext([IntPtr]-4) | Out-Null
Set-ItemProperty 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize' EnableTransparency 1
$w = New-Object Wall; $w.Show(); $v = @(); $i = 0
foreach ($a in @($true, 3, -1, $true, 0, 'dark acrylic'), @($false, 3, -1, $true, 0, 'light acrylic'), @($true, 3, 0, $true, 0, 'dark not extended'), @($true, 3, -1, $false, 0, 'dark may sleep'), @($true, 3, -1, $true, 128, 'dark half'), @($true, 1, -1, $true, 0, 'no blur')) { $g = New-Object Glass $a; $g.Left = 40 + 500 * ($i % 3); $g.Top = 60 + 320 * [Math]::Floor($i / 3); $g.Show(); "$($g.Text): answer $($g.said)"; $v += $g; $i++ }
function Rest($ms) { $t = [Diagnostics.Stopwatch]::StartNew(); while ($t.ElapsedMilliseconds -lt $ms) { [Windows.Forms.Application]::DoEvents(); Start-Sleep -Milliseconds 15 } }
function At($x, $y) { $b = New-Object Drawing.Bitmap 1, 1; $c = [Drawing.Graphics]::FromImage($b); $c.CopyFromScreen($x, $y, 0, 0, $b.Size); $q = $b.GetPixel(0, 0); $c.Dispose(); $b.Dispose(); '{0:x2}{1:x2}{2:x2}' -f $q.R, $q.G, $q.B }
function Shot($n) { $all = New-Object Drawing.Bitmap 1600, 760; $c = [Drawing.Graphics]::FromImage($all); $c.CopyFromScreen(0, 0, 0, 0, $all.Size); $all.Save("C:\out\glass $n.png"); $c.Dispose(); $all.Dispose() }
foreach ($c in 'White', 'Black', 'OrangeRed', 'Lime') { $w.BackColor = [Drawing.Color]::$c; $w.Refresh(); Rest 300; $o = foreach ($g in $v) { $g.Activate(); Rest 300; $f = At ($g.Left + 230) ($g.Top + 150); $n = $v[(([array]::IndexOf($v, $g)) + 1) % $v.Count]; $n.Activate(); Rest 300; "$($g.Text): front $f, behind $(At ($g.Left + 230) ($g.Top + 150)), solid $(At ($g.Left + 50) ($g.Top + 50))" }; "$c  $($o -join ' | ')"; Shot $c }
# Hidden the way Noren hides its menu, then shown: what is seen, at which moment.
$w.BackColor = [Drawing.Color]::Lime; $w.Refresh(); $g = $v[0]; foreach ($n in 1..4) { $g.Cloak($true); Rest 500; $t = [Diagnostics.Stopwatch]::StartNew(); $g.Cloak($false); $g.Activate(); $s = ''; $last = ''; while ($t.ElapsedMilliseconds -lt 500) { $p = At ($g.Left + 230) ($g.Top + 150); if ($p -ne $last) { $s += " $($t.ElapsedMilliseconds) ms $p"; $last = $p } }; "uncloaked:$s" }
Set-ItemProperty 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize' EnableTransparency 0; Rest 1500; "Windows' own switch off: $(($v | % { "$($_.Text) $(At ($_.Left + 230) ($_.Top + 150))" }) -join ', ')"
'done'

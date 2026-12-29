# May programs disturb, and does the red number of a program arrive? With Windows' own taskbar, with the version before, and with this one. Only in the throwaway Windows, everything is made up.
. C:\mine\test-tools.ps1
Get-Process Noren, bar-trial, plain -EA 0 | Stop-Process -Force; Start-Sleep 1; $env:NOREN_HOME = 'C:\t\homenotify'; md $env:NOREN_HOME -Force | Out-Null; [IO.File]::WriteAllText("$env:NOREN_HOME\set.txt", "key=0`nbutton=0`nfiles=0`n")
# A program with a window of its own, as Discord has it: asks Windows whether it may disturb, puts a red number on its icon, and takes it away.
[IO.File]::WriteAllText('C:\t\badge.cs', @'
using System; using System.Drawing; using System.Runtime.InteropServices; using System.Windows.Forms; using System.IO;
[ComImport, Guid("ea1afb91-9e28-4b86-90e9-9e9f8a5eefaf"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)] interface T3 {
 [PreserveSig] int HrInit(); [PreserveSig] int AddTab(IntPtr h); [PreserveSig] int DeleteTab(IntPtr h); [PreserveSig] int ActivateTab(IntPtr h); [PreserveSig] int SetActiveAlt(IntPtr h); [PreserveSig] int MarkFull(IntPtr h, int f);
 [PreserveSig] int SetProgressValue(IntPtr h, ulong a, ulong b); [PreserveSig] int SetProgressState(IntPtr h, int f); [PreserveSig] int RegisterTab(IntPtr a, IntPtr b); [PreserveSig] int UnregisterTab(IntPtr a); [PreserveSig] int SetTabOrder(IntPtr a, IntPtr b); [PreserveSig] int SetTabActive(IntPtr a, IntPtr b, int f);
 [PreserveSig] int AddButtons(IntPtr h, uint n, IntPtr p); [PreserveSig] int UpdateButtons(IntPtr h, uint n, IntPtr p); [PreserveSig] int SetImageList(IntPtr h, IntPtr l); [PreserveSig] int SetOverlayIcon(IntPtr h, IntPtr icon, [MarshalAs(UnmanagedType.LPWStr)] string d); }
[ComImport, Guid("56FDF344-FD6D-11d0-958A-006097C9A090")] class TB { }
static class M { [DllImport("shell32")] static extern int SHQueryUserNotificationState(out int s);
 [STAThread] static void Main(string[] a) { string log = a[0]; Action<string> say = z => File.AppendAllText(log, z + "\r\n"); var f = new Form { Text = "Badge", Width = 400, Height = 200, StartPosition = FormStartPosition.Manual, Left = 100, Top = 100 }; T3 t3 = null; int n = 0; var icons = new System.Collections.Generic.List<IntPtr>();
  Func<string, IntPtr> red = w => { var b = new Bitmap(32, 32); using (var g = Graphics.FromImage(b)) { g.Clear(Color.Transparent); g.FillEllipse(Brushes.Red, 0, 0, 31, 31); g.DrawString(w, new Font("Segoe UI", 15, FontStyle.Bold), Brushes.White, 5, 1); } return b.GetHicon(); };
  var t = new Timer { Interval = 1000 }; t.Tick += (x, y) => { n++; if (n == 1) { t3 = (T3)new TB(); say("init " + t3.HrInit().ToString("x")); } if (n == 2) { int s; int r = SHQueryUserNotificationState(out s); say("may disturb: state " + s + " result " + r.ToString("x")); } if (n == 3) { var i = red("3"); say("icon " + i.ToInt64() + " window " + f.Handle.ToInt64()); say("badge " + t3.SetOverlayIcon(f.Handle, i, "3 messages").ToString("x")); } if (n == 7) say("away " + t3.SetOverlayIcon(f.Handle, IntPtr.Zero, "").ToString("x")); if (n == 10) f.Close(); }; t.Start(); Application.Run(f); } }
'@)
& "$env:WINDIR\Microsoft.NET\Framework64\v4.0.30319\csc.exe" /nologo /target:winexe /out:C:\t\badge.exe /r:System.Windows.Forms.dll,System.Drawing.dll C:\t\badge.cs
# A message as Windows shows it at the lower right.
function Toast { [Windows.UI.Notifications.ToastNotificationManager, Windows.UI.Notifications, ContentType = WindowsRuntime] | Out-Null; [Windows.Data.Xml.Dom.XmlDocument, Windows.Data.Xml.Dom, ContentType = WindowsRuntime] | Out-Null; $x = New-Object Windows.Data.Xml.Dom.XmlDocument; $x.LoadXml('<toast><visual><binding template="ToastGeneric"><text>Made-up message</text><text>Three new ones</text></binding></visual></toast>'); $id = '{1AC14E77-02E7-4E5D-B744-2EB1AE5198B7}\WindowsPowerShell\v1.0\powershell.exe'; $n = [Windows.UI.Notifications.ToastNotificationManager]::CreateToastNotifier($id); "     messages: $($n.Setting)"; $n.Show((New-Object Windows.UI.Notifications.ToastNotification $x)) }
foreach ($v in 'windows', 'noren') {
    Get-Process Noren, badge -EA 0 | Stop-Process -Force; Start-Sleep 1; $env:NOREN_LOG = "C:\t\notify $v.log"; $log = "C:\t\badge $v.log"
    if ($v -ne 'windows') { Copy-Item "C:\mine\$v.exe" C:\t\Noren.exe -Force; Start-Process C:\t\Noren.exe '--bar'; Start-Sleep 6 }
    Start-Process C:\t\badge.exe "`"$log`""; Start-Sleep 5; Shot "notify $v 1 badge"
    Start-Sleep 4; Shot "notify $v 2 away"; Start-Sleep 3; Toast; Start-Sleep 2; Shot "notify $v 3 message"; "--- ${v}"; Get-Content $log; if (Test-Path $env:NOREN_LOG) { Get-Content $env:NOREN_LOG | ? { $_ -match '^badge' } | Group-Object | % { "$($_.Count)x $($_.Name)" } | Select-Object -First 40 }
}
$good = Get-Content 'C:\t\badge windows.log' | ? { $_ -match 'may disturb' }; $ours = Get-Content 'C:\t\badge noren.log' | ? { $_ -match 'may disturb' }; Say ($good -and $good -eq $ours) "with our taskbar programs hear the same: '$ours', Windows alone '$good'"
$b = @(Get-Content 'C:\t\notify noren.log' | ? { $_ -match '^badge' }); Say (($b -join ' ') -eq "badge`t1 badge`t0") "the number came and went: $b"
Get-Process Noren, badge -EA 0 | Stop-Process -Force; "$script:bad bad"

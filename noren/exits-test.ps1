# What Windows does with each way to ask for shutting down, without Noren. Only in the throwaway Windows. NOREN_WHAT: the number for ExitWindowsEx, or i and the number for InitiateShutdown.
. C:\mine\test-tools.ps1
Add-Type -OutputAssembly C:\t\keeper.exe -OutputType WindowsApplication -ReferencedAssemblies System.Windows.Forms, System.Drawing -TypeDefinition @'
using System; using System.IO; using System.Windows.Forms;
public class F : Form { protected override void WndProc(ref Message m) { if (m.Msg == 0x11 || m.Msg == 0x16) { File.AppendAllText(@"C:\out\power-asked.txt", DateTime.Now.ToString("HH:mm:ss.fff") + (m.Msg == 0x11 ? " asked " : " end ") + m.WParam + " " + m.LParam + "\r\n"); if (m.Msg == 0x11) { m.Result = IntPtr.Zero; return; } } base.WndProc(ref m); }
  [STAThread] public static void Main() { Application.Run(new F { Text = "Keeper", Width = 300, Height = 200 }); } }
'@
Add-Type -OutputAssembly C:\t\exits.exe -OutputType ConsoleApplication -TypeDefinition @'
using System; using System.IO; using System.Runtime.InteropServices;
public static class E { [StructLayout(LayoutKind.Sequential, Pack = 4)] struct T { public int n; public long l; public int a; } [DllImport("user32", SetLastError = true)] static extern bool ExitWindowsEx(uint f, uint r); [DllImport("advapi32")] static extern bool OpenProcessToken(IntPtr p, uint a, out IntPtr t); [DllImport("advapi32", CharSet = CharSet.Unicode)] static extern bool LookupPrivilegeValueW(string s, string n, out long l); [DllImport("advapi32")] static extern bool AdjustTokenPrivileges(IntPtr t, bool d, ref T n, int z, IntPtr a, IntPtr b); [DllImport("kernel32")] static extern IntPtr GetCurrentProcess(); [DllImport("advapi32", CharSet = CharSet.Unicode)] static extern uint InitiateShutdownW(string m, string t, uint s, uint f, uint r);
  static void Say(string s) { File.AppendAllText(@"C:\out\power-exits.txt", DateTime.Now.ToString("HH:mm:ss.fff ") + s + "\r\n"); }
  public static void Main(string[] a) { IntPtr t; OpenProcessToken(GetCurrentProcess(), 0x28, out t); var p = new T { n = 1, a = 2 }; LookupPrivilegeValueW(null, "SeShutdownPrivilege", out p.l); AdjustTokenPrivileges(t, false, ref p, 0, IntPtr.Zero, IntPtr.Zero); Say("asks " + a[0]); if (a[0][0] == 'i') { Say("back: " + InitiateShutdownW(null, null, 0, Convert.ToUInt32(a[0].Substring(1), 16), 0x80000000)); return; } bool ok = ExitWindowsEx(Convert.ToUInt32(a[0], 16), 0x80000000); Say("back: " + ok + " " + Marshal.GetLastWin32Error()); } }
'@
Start-Process C:\t\keeper.exe; Start-Sleep 1; Start-Process C:\t\exits.exe $env:NOREN_WHAT -WindowStyle Hidden; Start-Sleep 25; "still there after 25 s: $(Get-Content C:\out\power-exits.txt)"

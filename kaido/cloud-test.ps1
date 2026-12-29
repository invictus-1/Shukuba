# A made-up cloud, and what becomes of its files in Kaidō's bin: with the cloud there, and without it. Only in the throwaway Windows.
$ErrorActionPreference = 'Continue'
Add-Type @"
using System; using System.Runtime.InteropServices; using System.Collections.Generic; using System.Text;
public static class Cloud {
 [StructLayout(LayoutKind.Sequential)] struct Reg { public uint size; [MarshalAs(UnmanagedType.LPWStr)] public string name; [MarshalAs(UnmanagedType.LPWStr)] public string ver; public IntPtr id; public uint idLen; public IntPtr fid; public uint fidLen; public Guid guid; }
 [StructLayout(LayoutKind.Sequential)] struct Pol { public uint size; public ushort h, hm, p, pm; public uint sync, link, man; }
 [StructLayout(LayoutKind.Sequential)] struct Info { [MarshalAs(UnmanagedType.LPWStr)] public string name; public long c, a, w, ch; public uint attr, pad; public long len; public IntPtr id; public uint idLen; public uint flags; public int hr; public long usn; }
 [StructLayout(LayoutKind.Sequential)] struct Cb { public uint type; public IntPtr f; }
 delegate void F(IntPtr info, IntPtr p);
 [DllImport("cldapi", CharSet = CharSet.Unicode)] static extern int CfRegisterSyncRoot(string p, ref Reg r, ref Pol o, uint f);
 [DllImport("cldapi", CharSet = CharSet.Unicode)] static extern int CfUnregisterSyncRoot(string p);
 [DllImport("cldapi", CharSet = CharSet.Unicode)] static extern int CfConnectSyncRoot(string p, [In] Cb[] t, IntPtr ctx, uint f, out long key);
 [DllImport("cldapi")] static extern int CfDisconnectSyncRoot(long key);
 [DllImport("cldapi", CharSet = CharSet.Unicode)] static extern int CfCreatePlaceholders(string p, [In, Out] Info[] v, uint n, uint f, out uint done);
 [DllImport("cldapi")] static extern int CfExecute(IntPtr info, IntPtr p);
 static List<Delegate> keep = new List<Delegate>(); static long key; public static List<string> Log = new List<string>(); static byte[] body = Encoding.ASCII.GetBytes(new string('w', 5000));
 static void Do(IntPtr info, uint type, Action<IntPtr> fill, int size) { IntPtr o = Marshal.AllocHGlobal(48), q = Marshal.AllocHGlobal(64); for (int i = 0; i < 48; i++) Marshal.WriteByte(o, i, 0); for (int i = 0; i < 64; i++) Marshal.WriteByte(q, i, 0); Marshal.WriteInt32(o, 0, 48); Marshal.WriteInt32(o, 4, (int)type); Marshal.WriteInt64(o, 8, Marshal.ReadInt64(info, 8)); Marshal.WriteInt64(o, 16, Marshal.ReadInt64(info, 112)); Marshal.WriteInt64(o, 40, Marshal.ReadInt64(info, 144)); Marshal.WriteInt32(q, 0, size); fill(q); int hr = CfExecute(o, q); lock (Log) Log.Add("  answered " + type + ": " + hr.ToString("x")); }
 static void Fetch(IntPtr info, IntPtr p) { lock (Log) Log.Add("cloud: asked for the content"); IntPtr b = Marshal.AllocHGlobal(body.Length); Marshal.Copy(body, 0, b, body.Length); Do(info, 0, q => { Marshal.WriteIntPtr(q, 16, b); Marshal.WriteInt64(q, 24, 0); Marshal.WriteInt64(q, 32, body.Length); }, 40); }
 static void Renames(IntPtr info, IntPtr p) { int f = Marshal.ReadInt32(p, 8); lock (Log) Log.Add("cloud: told of a move, flags " + f + " (1 folder, 2 from in here, 4 to in here)"); Do(info, 7, q => { }, 16); }
 static void Deletes(IntPtr info, IntPtr p) { lock (Log) Log.Add("cloud: told of a deletion"); Do(info, 6, q => { }, 16); }
 public static string Begin(string p) { var r = new Reg { name = "Harbour", ver = "1", guid = new Guid("5b0f1d7e-3c1c-4e0e-9d5d-0c2f6b1a7a11") }; r.size = (uint)Marshal.SizeOf(r); var o = new Pol { h = 2, p = 3 }; o.size = (uint)Marshal.SizeOf(o); return "register " + CfRegisterSyncRoot(p, ref r, ref o, 0).ToString("x"); }
 public static string Connect(string p) { F a = Fetch, b = Renames, c = Deletes; keep.Add(a); keep.Add(b); keep.Add(c); var t = new[] { new Cb { type = 0, f = Marshal.GetFunctionPointerForDelegate(a) }, new Cb { type = 11, f = Marshal.GetFunctionPointerForDelegate(b) }, new Cb { type = 9, f = Marshal.GetFunctionPointerForDelegate(c) }, new Cb { type = 0xffffffff } }; return "connect " + CfConnectSyncRoot(p, t, IntPtr.Zero, 0, out key).ToString("x"); }
 public static string Leave() { return "disconnect " + CfDisconnectSyncRoot(key).ToString("x"); } public static string End(string p) { return "unregister " + CfUnregisterSyncRoot(p).ToString("x"); }
 public static string Put(string dir, string name) { IntPtr id = Marshal.StringToHGlobalUni(name); long now = DateTime.UtcNow.ToFileTimeUtc(); var v = new[] { new Info { name = name, c = now, a = now, w = now, ch = now, attr = 0x80, len = body.Length, id = id, idLen = (uint)name.Length * 2, flags = 2 } }; uint n; int hr = CfCreatePlaceholders(dir, v, 1, 0, out n); return "put " + name + " " + hr.ToString("x") + " " + v[0].hr.ToString("x"); }
}
"@
md C:\khome -Force | Out-Null; $env:KAIDO_HOME = 'C:\khome'; $bad = 0; $env:KAIDO_CLOUD = 'C:\t\Harbour cloud'; $d = $env:KAIDO_CLOUD
foreach ($way in 'with the cloud there', 'without the cloud') { "--- $way"; md "$d\folder" -Force | Out-Null; [Cloud]::Begin($d); [Cloud]::Connect($d); [Cloud]::Put($d, 'near.txt'); [Cloud]::Put("$d\folder", 'inside.txt'); if ($way -like 'without*') { [Cloud]::Leave() }
    [Cloud]::Log.Clear(); $j = Start-Process C:\mine\tests.exe '--ignored --exact safe_test::from_a_cloud --nocapture' -PassThru -WindowStyle Hidden -RedirectStandardOutput C:\out.txt -RedirectStandardError C:\err.txt; if (-not $j.WaitForExit(50000)) { $j.Kill(); 'BAD  it hung'; $bad++ }
    Get-Content C:\out.txt, C:\err.txt | ? { $_ -and $_ -notmatch '^running|^test result' } | % { "     $_"; if ($_ -match 'FAILED$') { $bad++ } }; [Cloud]::Log | % { "     $_" }
    if ($way -like 'with *') { [Cloud]::Leave() }; [Cloud]::End($d); Get-ChildItem $d -Recurse -Force | % { "     left: $($_.Name) $([int]$_.Attributes)" }; $d = 'C:\t\Second cloud'; $env:KAIDO_CLOUD = $d }
"$bad bad"

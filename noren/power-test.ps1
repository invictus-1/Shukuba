# Noren's real buttons for restart and shutting down. A made-up program says no when Windows asks, so the throwaway Windows stays there. Only in the throwaway Windows.
. C:\mine\test-tools.ps1
$x = 'C:\t\Noren.exe'; Get-Process Noren, plain -EA 0 | Stop-Process -Force; Start-Sleep 1; Copy-Item $(if ($env:NOREN_TRY) { $env:NOREN_TRY } else { 'C:\mine\noren.exe' }) $x -Force
$asked = 'C:\out\power-asked.txt'
Add-Type -OutputAssembly C:\t\keeper.exe -OutputType WindowsApplication -ReferencedAssemblies System.Windows.Forms, System.Drawing -TypeDefinition @'
using System; using System.IO; using System.Windows.Forms;
public class F : Form { protected override void WndProc(ref Message m) { if (m.Msg == 0x11 || m.Msg == 0x16) { File.AppendAllText(@"C:\out\power-asked.txt", DateTime.Now.ToString("HH:mm:ss.fff") + (m.Msg == 0x11 ? " asked " : " end ") + m.WParam + " " + m.LParam + "\r\n"); if (m.Msg == 0x11) { m.Result = IntPtr.Zero; return; } } base.WndProc(ref m); }
  [STAThread] public static void Main() { Application.Run(new F { Text = "Keeper", Width = 300, Height = 200 }); } }
'@
Start-Process C:\t\keeper.exe; Start-Sleep 1
$env:NOREN_HOME = 'C:\t\homepower'; $env:NOREN_LOG = 'C:\out\power.log'; md $env:NOREN_HOME -Force | Out-Null; [IO.File]::WriteAllText("$env:NOREN_HOME\set.txt", "key=1`nbutton=1`nfiles=0`ncolours=Sumi`nlanguage=en`n"); [IO.File]::WriteAllText("$env:NOREN_HOME\bar on.txt", '1')
Start-Process $x '--quiet'; Start-Sleep 6; "running: $((Get-Process Noren -EA 0).Count) Noren, bar $([K]::FindWindowW('Shell_TrayWnd', $null))"
[K]::SetCursorPos(400, 700) | Out-Null; [K]::mouse_event(2, 0, 0, 0, [UIntPtr]::Zero); [K]::mouse_event(4, 0, 0, 0, [UIntPtr]::Zero); Start-Sleep 1
Key 0x5b; Start-Sleep 1; $script:h = [K]::GetForegroundWindow(); Say ([K]::Front() -like 'Noren-*') "the menu is in front: $([K]::Front())"
$what = if ($env:NOREN_WHAT) { $env:NOREN_WHAT } else { 'Shut down' }
if ($what -eq 'Shut down') { Click 'Shut down'; Shot 'power 1 question'; Click 'Shut down' } else {
  # The others stand in the little menu beside it: its arrow is the last button of the menu.
  $e = Named 'Shut down'; $r = $e.Current.BoundingRectangle; "buttons: $((All | % { $_.Current.Name }) -join ' | ')"; $m = All | ? { $q = $_.Current.BoundingRectangle; $q.X -ge $r.Right - 2 -and [Math]::Abs($q.Y - $r.Y) -lt 12 } | Select-Object -First 1
  if ($m) { $r = $m.Current.BoundingRectangle; [K]::SetCursorPos([int]($r.X + $r.Width / 2), [int]($r.Y + $r.Height / 2)) | Out-Null; Start-Sleep -Milliseconds 120; [K]::mouse_event(2, 0, 0, 0, [UIntPtr]::Zero); [K]::mouse_event(4, 0, 0, 0, [UIntPtr]::Zero); Start-Sleep -Milliseconds 500 }
  Shot "power 1 $what"; Click $what; if ($what -in 'Restart', 'Sign out') { Shot "power 2 $what"; Click $what } }
$log = { @(Get-Content C:\out\power.log -EA 0 | ? { $_ -match "^power`t" }) }; $w = 'Lock', 'Sleep', 'Sign out', 'Restart', 'Shut down'; Say (Until { (& $log).Count -gt 0 } 8) "Windows was asked after $script:took ms: $(& $log)"
if ($what -in 'Restart', 'Sign out', 'Shut down') { Say (Until { Test-Path $asked } 12) "Windows asks the programs after $script:took ms: $(Get-Content $asked -EA 0)" } else { Start-Sleep 3; "who is there: $((Get-Process LogonUI -EA 0).Count) sign-in screens" }
Say (@(& $log).Count -eq 1 -and "$(& $log)" -match "\t$([array]::IndexOf($w, $what))\t0\s*$") 'the right one, once, and Windows said yes'; "problems: $((Get-ChildItem "$env:NOREN_HOME\Problems" -EA 0 | Get-Content) -join ' | ')"
Get-WinEvent -FilterHashtable @{ LogName = 'System'; ProviderName = 'User32' } -MaxEvents 3 -EA 0 | % { "$($_.TimeCreated) $($_.Id) $($_.Message -replace '\s+', ' ')" }
"$script:bad bad"

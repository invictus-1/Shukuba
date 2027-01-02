"""Runs the finished Noren in the throwaway Windows, with real key presses. Nothing of it touches this PC.
    python box-test.py <new folder name> [parts...]     parts: calm cpu memory drive explorer ways alone button button2 search many beside broken looks moves speak setup logo motion sign cover film bar; all without any"""
import os, pathlib, shutil, sys, time
sys.stdout.reconfigure(encoding="utf-8")
H = pathlib.Path(__file__).parent; sys.path.insert(0, str(H.parent.parent/'Security'/'fast')); from box import Box
out = pathlib.Path(os.environ.get('NOREN_WORK', 'F:/suite-work/noren'))/sys.argv[1]; out.mkdir(parents=True)
FIRST = r'''if ($env:USERNAME -ne 'WDAGUtilityAccount') { exit 1 }
New-Item -ItemType Directory -Force C:\t, C:\t\home | Out-Null; Copy-Item C:\mine\* C:\t -Force -Recurse; Rename-Item C:\t\noren.exe Noren.exe -EA 0
$l = "$env:ProgramData\Microsoft\Windows\Start Menu\Programs\Plain window.lnk"; $s = (New-Object -ComObject WScript.Shell).CreateShortcut($l); $s.TargetPath = 'C:\t\plain.exe'; $s.Save()
$more = Get-ChildItem "$env:ProgramData\Microsoft\Windows\Start Menu\Programs" -Recurse -Filter *.lnk | Select-Object -First 23; [IO.File]::WriteAllLines('C:\t\home\pins.txt', @("Plain window`t$l") + @($more | % { "$($_.BaseName)`t$($_.FullName)" }))
Get-Process notepad, mmc -EA 0 | Stop-Process -Force; "Windows $([Environment]::OSVersion.Version), $((Get-CimInstance Win32_Processor | Measure-Object NumberOfLogicalProcessors -Sum).Sum) processors, screen $((Get-CimInstance Win32_VideoController)[0].CurrentHorizontalResolution)"'''
PICS = r'''Add-Type -AssemblyName System.Drawing, System.Windows.Forms
Add-Type 'using System; using System.Runtime.InteropServices; public static class K { [DllImport("user32")] public static extern void keybd_event(byte v, byte s, uint f, UIntPtr e); [DllImport("user32")] public static extern bool SetProcessDPIAware(); }'; [K]::SetProcessDPIAware() | Out-Null
$env:NOREN_HOME = 'C:\t\home2'; $env:NOREN_LOG = 'C:\t\pics.log'; Start-Process C:\t\Noren.exe -ArgumentList --quiet; for ($i = 0; $i -lt 100 -and -not ((Get-Content C:\t\pics.log -EA 0) -match 'icons'); $i++) { Start-Sleep -Milliseconds 100 }; Start-Sleep -Milliseconds 300
function Tap($v) { [K]::keybd_event($v, 0, 0, [UIntPtr]::Zero); Start-Sleep -Milliseconds 40; [K]::keybd_event($v, 0, 2, [UIntPtr]::Zero); Start-Sleep -Milliseconds 350 }
function Shot($n) { $s = [Windows.Forms.Screen]::PrimaryScreen.Bounds; $b = New-Object Drawing.Bitmap $s.Width, $s.Height; $g = [Drawing.Graphics]::FromImage($b); $g.CopyFromScreen(0, 0, 0, 0, $b.Size); $b.Save("C:\out\$n.png"); $g.Dispose(); $b.Dispose() }
Tap 0x5b; Shot 'real 1'; Tap 0x09; Tap 0x0d; Shot 'real 2'; Tap 0x50; Tap 0x41; Shot 'real 3'; Tap 0x1b; Tap 0x1b; Get-Content C:\t\home2\pins.txt | % { $_.Split("`t")[0] }; Get-Content C:\t\pics.log | Select-Object -First 12; Get-Process Noren | Stop-Process -Force'''
# A small drive of its own: the one of the throwaway Windows is slow, and there merely opening a folder counts as a change.
DRIVE = r'''"create vdisk file=C:\t\d.vhdx maximum=2000 type=expandable`nselect vdisk file=C:\t\d.vhdx`nattach vdisk`ncreate partition primary`nformat fs=ntfs quick label=Harbour`nassign letter=V" | Set-Content C:\t\d.txt; diskpart /s C:\t\d.txt | Out-Null; fsutil usn createjournal m=33554432 a=4194304 V: | Out-Null; Start-Sleep 1; (New-Object -ComObject Shell.Application).Windows() | % { $_.Quit() }
'''
# Five million made-up names: `many_names` in names_test.rs writes them.
MANY = out.parent/'speed/kept/Names/Q.names'
parts = sys.argv[2:] or 'pics calm cpu memory drive explorer ways alone button button2 search many broken looks moves speak setup'.split(); t0 = time.time()
# The last lines of a test sometimes arrive a moment after it ended. Without its last one, "0 bad", nothing is proven.
def whole(b, p, r):
    f = pathlib.Path(__file__).parent/f'{p}-test.ps1'
    if not f.is_file() or 'bad bad"' not in f.read_text(encoding='utf-8-sig'): return r
    for _ in range(20):
        if r.rstrip().endswith(' bad'): return r
        time.sleep(0.5); r = max(b.out.glob('run-*.txt'), key=lambda f: int(f.stem.split('-')[1])).read_bytes().decode('utf-8-sig', 'replace').replace('\r\n', '\n')
    return r + '\nBAD  its end is missing'
# Old setups are cleared away now and then. Only the parts that compare with one need them.
def there(d):
    for k, f in d.items():
        if not f.is_file(): print('not here:', f.name, flush=True)
    return {k: f for k, f in d.items() if f.is_file()}
b = Box(patience=1500)
try:
    print(f'in line {time.time()-t0:.0f} s', flush=True); print(b.run(FIRST, 60, there({'mine/noren.exe': pathlib.Path(os.environ.get('NOREN_EXE') or H/'target/release-build/release/noren.exe'), 'mine/before.exe': H/'Noren Setup 0.16.0.exe', 'mine/released.exe': H/'dist'/(os.environ.get('NOREN_OLD') or 'Noren-Setup-1.0.1.exe'), 'mine/bar-trial.exe': H/'bar/trial/target/release/bar-trial.exe', 'mine/drive.exe': H/'drive/target/release/drive.exe', 'mine/plain.exe': H/'drive/target/release/plain.exe', 'mine/Back to Windows.cmd': H/'Back to Windows.cmd'} | {f'mine/{f}': H/f for f in ('test-tools.ps1', 'sky-test.ps1', 'file-test.ps1', 'speak-test.ps1', 'setup-test.ps1', 'logo-test.ps1', 'motion-test.ps1', 'sign-test.ps1', 'cover-test.ps1', 'film-test.ps1', 'glass-test.ps1', 'shine-test.ps1', 'right-test.ps1', 'ways-test.ps1', 'bar-test.ps1', 'clear-test.ps1', 'hide-test.ps1', 'peek-test.ps1', 'tap-test.ps1', 'still-test.ps1', 'own-test.ps1', 'twice-test.ps1', 'front-test.ps1', 'power-test.ps1', 'drag-test.ps1', 'exits-test.ps1', 'notify-test.ps1', 'again-test.ps1', 'tongue-test.ps1', 'late-test.ps1', 'offer-test.ps1', 'small-test.ps1', 'stay-test.ps1', 'rest-test.ps1', 'ear-test.ps1', 'wear-test.ps1', 'jump-test.ps1', 'early-test.ps1', 'hard-test.ps1', 'last-test.ps1', 'desk-test.ps1', 'walk-test.ps1', 'admin-test.ps1', 'update-test.ps1', 'hum-test.ps1', 'room-test.ps1', 'order-test.ps1', 'carry-test.ps1', 'gap-test.ps1', 'pin-test.ps1', 'bin-test.ps1', 'pair-test.ps1')} | ({'mine/Q.names': MANY} if {'many', 'beside'} & set(parts) else {}))), flush=True)
    for p in parts:
        # calm0: the same with the older version.
        if p in ('calm0', 'calm1'): b.run(rf"Get-Process Noren -EA 0 | Stop-Process -Force; Start-Sleep 1; Copy-Item C:\mine\{'before' if p == 'calm0' else 'noren'}.exe C:\t\Noren.exe -Force", 30); print(p, 'is', p == 'calm0' and 'the older' or 'the new', flush=True); p = 'calm'
        t = time.time(); r = b.run("$env:NOREN_TRY = 'C:\\mine\\before.exe'; & C:\\mine\\cover-test.ps1" if p == 'cover0' else "$env:NOREN_TRY = 'C:\\mine\\before.exe'; & C:\\mine\\film-test.ps1" if p == 'film0' else "$env:NOREN_TRY = 'C:\\mine\\before.exe'; & C:\\mine\\sign-test.ps1" if p == 'sign0' else "$env:NOREN_TRY = 'C:\\mine\\before.exe'; & C:\\mine\\power-test.ps1" if p == 'power0' else f"$env:NOREN_WHAT = '{p[6:].replace('-', ' ')}'; & C:\\mine\\power-test.ps1" if p.startswith('power-') else f"$env:NOREN_WHAT = '{p[6:]}'; & C:\\mine\\exits-test.ps1" if p.startswith('exits-') else "$env:NOREN_WHAT = 'stays'; & C:\\mine\\room-test.ps1" if p == 'roomstays' else PICS if p == 'pics' else '& C:\\mine\\ways-test.ps1' if p == 'glassways' else f'& C:\\mine\\{p}-test.ps1' if p in ('speak', 'setup', 'logo', 'motion', 'sign', 'cover', 'film', 'glass', 'shine', 'right', 'bar', 'clear', 'hide', 'peek', 'tap', 'still', 'own', 'twice', 'front', 'power', 'drag', 'notify', 'again', 'tongue', 'late', 'offer', 'small', 'stay', 'rest', 'ear', 'wear', 'jump', 'early', 'hard', 'last', 'desk', 'walk', 'admin', 'update', 'hum', 'room', 'order', 'carry', 'gap', 'pin', 'bin', 'pair', 'sky', 'file') else (DRIVE if p in ('search', 'comes') else '') + rf'''& C:\t\drive.exe {p.replace('.', ' ') if p.startswith('asked') else 'speed ' + p if p not in ('ways', 'alone', 'button', 'button2', 'bands', 'bands2', 'front', 'back', 'leave', 'with', 'without', 'search', 'comes', 'many', 'beside', 'broken', 'looks', 'retro', 'moves') else p}''', 300 if p in ('ear', 'setup', 'update', 'hum', 'room', 'logo', 'cover', 'cover0', 'bar', 'last') else 160); r = whole(b, p, r); print(f'--- {p}, {time.time()-t:.0f} s\n{r}', flush=True); [shutil.copy2(f, out) for g in ('*.png', 'power*') for f in b.out.glob(g)]
finally: b.end()

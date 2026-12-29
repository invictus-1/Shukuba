"""Runs bar-trial in the throwaway Windows: python trial.py <new folder name>"""
import pathlib, shutil, sys, time
sys.stdout.reconfigure(encoding="utf-8"); H = pathlib.Path(__file__).parent; sys.path.insert(0, str(H.parents[3]/'Security'/'fast')); from box import Box
out = pathlib.Path.home()/'Desktop'/'To Delete'/'Noren building 2026-12-27'/sys.argv[1]; out.mkdir(parents=True); t = time.time(); b = Box(patience=1200)
try: print(f'in line {time.time()-t:.0f} s', flush=True); print(b.run('& C:\\mine\\trial.ps1', 110, {'mine/bar-trial.exe': H/'target/release/bar-trial.exe', 'mine/trial.ps1': H/'trial.ps1'}), flush=True)
finally: b.end()
[shutil.copy(f, out) for f in b.out.glob("*") if f.is_file()]

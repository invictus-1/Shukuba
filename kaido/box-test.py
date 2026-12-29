"""Runs box-test.ps1 with the built program in the throwaway Windows. Pictures and answers land in the folder named here; a second name is the program to test, a third the script to run, and any more files go along."""
import pathlib, shutil, subprocess, sys, json
H = pathlib.Path(__file__).parent; sys.path.insert(0, str(H.parent.parent/'Security'/'fast')); from box import Box
out = pathlib.Path.home()/'Desktop'/'To Delete'/'Kaido building 2026-12-27'/sys.argv[1]; out.mkdir(parents=True)
import os; t = os.environ.get('KAIDO_TESTS')        # The tests of a finished build, so that the source can change meanwhile.
if not t:
    r = subprocess.run(['cargo', 'test', '--offline', '--no-run', '--message-format=json'], cwd=H, capture_output=True, text=True, encoding='utf-8', timeout=300)
    t = [json.loads(l).get('executable') for l in r.stdout.splitlines() if l.startswith('{')]; t = [x for x in t if x][-1]
# Only the test of a folder on another PC needs a network, and that only to reach itself.
if 'far-test.ps1' in sys.argv: import box; box.CONF = box.CONF.replace('<Networking>Disable</Networking>', '<Networking>Enable</Networking>')
b = Box(patience=int(__import__('os').environ.get('KAIDO_PATIENCE', 1500)))
script = (sys.argv[3:] or ['box-test.ps1'])[0]
# The scripts look for English words, and that Windows may speak another language. Only the test of the languages starts without a choice.
english = '' if script == 'lang-test.ps1' else 'md "$env:LOCALAPPDATA\\Kaido" -Force | Out-Null; [IO.File]::WriteAllText("$env:LOCALAPPDATA\\Kaido\\language.txt", "en")\n'
try: print(b.run(english + (H/script).read_text(encoding='utf-8'), 170, {'mine/kaido.exe': H/(sys.argv[2:] or ['target/release/kaido.exe'])[0], 'mine/tests.exe': t, **{'mine/'+pathlib.Path(x).name: H/x for x in sys.argv[4:]}})); [shutil.copy2(f, out) for f in b.out.glob('*.png')]
finally: b.end()

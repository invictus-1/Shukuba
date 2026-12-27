"""The real program with a made-up folder of full size, on a desktop nobody sees, steered by its own window messages.
    python rehearsal.py <folder with the made-up one in it> <its name> <home for this Kaido> <folder for pictures and answers> [minutes]"""
import ctypes, ctypes.wintypes as wt, os, pathlib, sys, threading, time
H = pathlib.Path(__file__).parent; sys.path.insert(0, str(H.parent/'Security'/'fast')); from desk import Desk
from PIL import Image
ground, name, home, out = sys.argv[1:5]; wait = float((sys.argv[6:] or ['9'])[0]); most = float((sys.argv[5:] or ['25'])[0]) * 60; out = pathlib.Path(out); out.mkdir(parents=True, exist_ok=True); thing = os.path.join(ground, name)
assert 'To Delete' in ground and 'To Delete' in home and os.path.isdir(thing), 'only made-up folders in To Delete'
ctypes.WinDLL('user32').SetProcessDpiAwarenessContext(ctypes.c_void_p(-4)); u = ctypes.WinDLL('user32'); g = ctypes.WinDLL('gdi32'); u.SetThreadDesktop.argtypes = (wt.HANDLE,); u.PostMessageW.argtypes = (wt.HWND, wt.UINT, wt.WPARAM, wt.LPARAM); u.PrintWindow.argtypes = (wt.HWND, wt.HDC, wt.UINT)
for f in (u.GetDC, g.CreateCompatibleDC, g.CreateCompatibleBitmap): f.restype = wt.HANDLE
u.GetDC.argtypes = (wt.HWND,); g.CreateCompatibleDC.argtypes = (wt.HDC,); g.CreateCompatibleBitmap.argtypes = (wt.HDC, ctypes.c_int, ctypes.c_int); g.SelectObject.argtypes = (wt.HDC, wt.HANDLE); g.GetDIBits.argtypes = (wt.HDC, wt.HANDLE, wt.UINT, wt.UINT, ctypes.c_void_p, ctypes.c_void_p, wt.UINT); u.ReleaseDC.argtypes = (wt.HWND, wt.HDC); g.DeleteDC.argtypes = (wt.HDC,); g.DeleteObject.argtypes = (wt.HANDLE,)
log = open(out/'answers.txt', 'a', encoding='utf-8'); t0 = time.perf_counter()
def say(s): s = f'{time.perf_counter() - t0:7.1f} s  {s}'; print(s, flush=True); log.write(s + '\n'); log.flush()
d = Desk([H/os.environ.get('KAIDO_EXE', 'target/release/kaido.exe'), ground], env={'KAIDO_HOME': home})
def until(f, seconds, step=.002):
    t = time.perf_counter()
    while time.perf_counter() - t < seconds:
        if f(): return time.perf_counter() - t
        time.sleep(step)
def bins(): return [x for x in os.listdir(os.path.join(home, 'Bin'))] if os.path.isdir(os.path.join(home, 'Bin')) else []
def steer():
    u.SetThreadDesktop(d.desk); w = []; proc = ctypes.WINFUNCTYPE(wt.BOOL, wt.HWND, wt.LPARAM)
    def each(h, _): b = ctypes.create_unicode_buffer(60); u.GetClassNameW(h, b, 60); w.append(h) if b.value.startswith('Kaido') else None; return True
    until(lambda: (u.EnumDesktopWindows(d.desk, proc(each), 0), w)[1], 10, .02); h = w[0]; time.sleep(1); r = wt.RECT(); u.GetClientRect(h, ctypes.byref(r)); W, HH = r.right, r.bottom
    def shot(n):
        dc = u.GetDC(h); m = g.CreateCompatibleDC(dc); b = g.CreateCompatibleBitmap(dc, W, HH); g.SelectObject(m, b); u.PrintWindow(h, m, 1 | 2)
        i = (ctypes.c_uint32 * 10)(40, W, 2**32 - HH, 1 | 32 << 16); q = ctypes.create_string_buffer(W * HH * 4); g.GetDIBits(m, b, 0, HH, q, i, 0); Image.frombuffer('RGB', (W, HH), q, 'raw', 'BGRX', 0, 1).save(out/f'{n}.png'); g.DeleteObject(b); g.DeleteDC(m); u.ReleaseDC(h, dc)
    def key(v): u.PostMessageW(h, 0x100, v, 1); time.sleep(.05)
    f = u.GetDpiForWindow(h) / 96
    def click(x, y): x, y = int(x), int(y); u.PostMessageW(h, 0x201, 1, y << 16 | x); u.PostMessageW(h, 0x202, 0, y << 16 | x); time.sleep(.15)
    def delete():
        for c in name[:4]: u.PostMessageW(h, 0x102, ord(c), 1)
        time.sleep(.3); key(0x0d); key(0x2e); time.sleep(.4); shot('1 counting'); time.sleep(wait); shot('2 question'); u.PostMessageW(h, 0x100, 0x0d, 1); return until(lambda: not os.path.exists(thing), 30)
    say(f'deleted: out of its folder after {delete()} s'); time.sleep(1.5); shot('3 gone')
    click(W - 70 * f, HH - 28 * f); say(f'put back after {until(lambda: os.path.exists(thing), 30)} s'); time.sleep(1.5); shot('4 back'); key(0x1b); key(0x1b); time.sleep(.3)
    say(f'deleted again after {delete()} s'); time.sleep(wait + 2); click(60 * f, HH - float(os.environ.get("KAIDO_BIN_AT", "183")) * f); time.sleep(.5); shot('5 bin'); click(270 * f, 93 * f); say(f'put back from the bin page after {until(lambda: os.path.exists(thing), 30)} s'); time.sleep(1.5); key(0x1b); time.sleep(.3); key(0x1b); say(f'deleted a third time after {delete()} s'); time.sleep(wait + 2); click(60 * f, HH - float(os.environ.get("KAIDO_BIN_AT", "183")) * f); time.sleep(.5); click(495 * f, 92 * f); time.sleep(.4); shot('6 empty'); key(9); key(0x0d); t = time.perf_counter(); time.sleep(3); shot('7 freeing'); say(f'emptying began: {bins()}')
    n = 0
    while bins() and time.perf_counter() - t < most and d.wait(0) is None:
        time.sleep(.25); n += 1
        if n % 80 == 0: shot('8 freeing'); say(f'still {time.perf_counter() - t:.0f} s')
    say(f'emptied in {time.perf_counter() - t:.1f} s, left in the bin: {bins()}'); time.sleep(1); shot('9 end'); u.PostMessageW(h, 0x10, 0, 0); say(f'closed: {d.wait(8)}, {d.processor_seconds():.0f} s of processor')
th = threading.Thread(target=steer, daemon=True); th.start(); th.join(most + 120); say(f'ended, {d.end()} left over')

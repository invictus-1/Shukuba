"""Only listens: when Explorer's and Kaidō's windows are made, shown, in front and gone, and whether they can be seen. No names, no folders.
   python watch-probe.py <minutes> <file>"""
import ctypes as c, sys, time, ctypes.wintypes as w, collections, threading
u, k = c.WinDLL('user32'), c.WinDLL('kernel32'); out = open(sys.argv[2], 'w', encoding='utf-8', buffering=1); end = time.time() + 60 * float(sys.argv[1])
F = c.WINFUNCTYPE(None, w.HANDLE, w.DWORD, w.HWND, w.LONG, w.LONG, w.DWORD, w.DWORD); u.SetWinEventHook.restype = w.HANDLE; u.SetWinEventHook.argtypes = [w.DWORD, w.DWORD, w.HMODULE, F, w.DWORD, w.DWORD, w.DWORD]
u.GetWindowLongPtrW.restype = c.c_ssize_t; u.GetWindowLongPtrW.argtypes = [w.HWND, c.c_int]; dwm = c.WinDLL('dwmapi'); n = collections.Counter(); mine = {}
NAMES = {0x8000: 'made', 0x8001: 'gone', 0x8002: 'shown', 0x8003: 'hidden', 3: 'front', 0x8017: 'cloaked', 0x8018: 'uncloaked'}
def cls(h): b = c.create_unicode_buffer(80); u.GetClassNameW(h, b, 80); return b.value
def alpha(h):
    if not u.GetWindowLongPtrW(h, -20) & 0x80000: return 255
    a, f, q = c.c_ubyte(255), w.DWORD(), w.DWORD(); return a.value if u.GetLayeredWindowAttributes(h, c.byref(q), c.byref(a), c.byref(f)) and f.value & 2 else 'own'
def state(h): v = c.c_int(); dwm.DwmGetWindowAttribute(h, 14, c.byref(v), 4); return f'visible {u.IsWindowVisible(h)} cloaked {v.value} clear {alpha(h)}'
def on(_, e, h, what, child, tid, ms):
    n[e] += 1
    if what != 0 or not h or e not in NAMES: return
    name = mine.get(h)
    if name is None:
        s = cls(h)
        if s != 'CabinetWClass' and not s.startswith('Kaido-'): return
        name = mine[h] = 'KAIDO' if s.startswith('Kaido-') else f'explorer{len(mine)}'
    p = w.DWORD(); u.GetWindowThreadProcessId(h, c.byref(p)); late = (k.GetTickCount() - ms) & 0xffffffff
    out.write(f'{ms % 10000000} {name:11} {NAMES[e]:9} {state(h)} process {p.value} (told {late} ms later)\n')
    if e == 0x8001: mine.pop(h, None)
cb = F(on); hooks = [u.SetWinEventHook(a, b, None, cb, 0, 0, 2) for a, b in ((3, 3), (0x8000, 0x8003), (0x8017, 0x8018))]; m = w.MSG(); u.SetTimer(None, 0, 1000, None); last = time.time(); out.write('listening\n')
while time.time() < end and u.GetMessageW(c.byref(m), None, 0, 0) > 0:
    u.DispatchMessageW(c.byref(m))
    if time.time() - last > 60: out.write(f'-- in a minute: made {n[0x8000]}, shown {n[0x8002]}, front {n[3]}\n'); n.clear(); last = time.time()
for h in hooks: u.UnhookWinEvent(h)
out.write('ended\n')

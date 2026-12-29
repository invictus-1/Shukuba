//! What the entries in `place.rs` don't reach: Win + E, the folder button on the taskbar, and programs that call Explorer by name, Steam
//! for example. Windows tells every program that asks when another window was made (`RegisterShellHookWindow`). For a new one of
//! Explorer Kaidō asks which folder it shows, shows that folder itself, and then closes the window, as its own button would. Until then
//! `veil.rs` keeps that window out of sight, so nothing flashes up.
//! Nothing of ours gets into Explorer, no key is listened to, and no setting is changed. Only with the switch for Explorer's place.
//!
//! So Kaidō has to be there. With the switch on, closing its window only puts it beside the clock. If it hangs or is gone, Explorer's window
//! simply stays: it is closed only after Kaidō said that it shows the folder.
use crate::{safe::wide, words::tr};
use std::{collections::HashSet, sync::{atomic::{AtomicBool, AtomicI32, AtomicIsize, AtomicU32, Ordering::*}, Mutex}, time::{Duration, Instant}};
use windows::{core::Interface, Win32::{System::{Com::*, Variant::VARIANT}, UI::Shell::{ITaskbarList, TaskbarList, Folder2, IShellFolderViewDual, IShellWindows, IWebBrowser2, PathCreateFromUrlW, SHGetNameFromIDList, SHParseDisplayName, ShellWindows, SIGDN_NORMALDISPLAY}}};
use windows_sys::Win32::{Foundation::*, System::{LibraryLoader::GetModuleHandleW, SystemInformation::GetTickCount}, UI::{Input::KeyboardAndMouse::*, Shell::{Shell_NotifyIconW, NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NIM_MODIFY, NOTIFYICONDATAW}, WindowsAndMessaging::*}};

/// What another thread or the sign beside the clock sends to the window. For each thing `CAUGHT` brings the window says `did`.
pub const CAUGHT: u32 = WM_APP + 21; pub const SIGN: u32 = WM_APP + 22; /** The timer that brings Kaidō to the front. */ pub const TO_FRONT: usize = 3;
/// A key that no keyboard has. As a shortcut of ours it gives the right to come to the front, with the Windows key still held or not.
/// (Noren uses 0xE8 the same way. Never that one, or its menu opens each time.)
const NOTHING: u16 = 0x97; pub const KEYS: [i32; 2] = [2, 3];
/// So long Explorer gets to say where it is.
const PATIENCE: Duration = Duration::from_secs(21);
static MAIN: AtomicIsize = AtomicIsize::new(0); static ON: AtomicBool = AtomicBool::new(false); static SHELL: AtomicU32 = AtomicU32::new(0); static ANEW: AtomicU32 = AtomicU32::new(0);
/// Explorer's windows that were there before, or that were looked at already.
static SEEN: Mutex<Option<HashSet<isize>>> = Mutex::new(None);
/// Somebody asked for Explorer in Kaidō itself: its next window is theirs.
static PASS: Mutex<Option<Instant>> = Mutex::new(None);
static LAST: AtomicIsize = AtomicIsize::new(0); static TRIES: AtomicI32 = AtomicI32::new(0); static WAS: AtomicBool = AtomicBool::new(false); static THERE: AtomicBool = AtomicBool::new(false);
/// What is on its way to the window. An empty path: only Kaidō itself is wanted.
pub enum Got { /** And since when it waits. */ Folder(String, Instant), Chosen(Vec<String>) }
/// Each has a number, and each gets its own answer: when two ask at the same moment, the window takes both with the first message and finds nothing at the second.
static GOT: Mutex<Vec<(u32, Got)>> = Mutex::new(Vec::new()); static DONE: Mutex<Vec<(u32, bool)>> = Mutex::new(Vec::new()); static NUMBER: AtomicU32 = AtomicU32::new(0);
pub fn got() -> Vec<(u32, Got)> { std::mem::take(&mut GOT.lock().unwrap()) }
/// What became of it.
pub fn did(n: u32, ok: bool) { let mut d = DONE.lock().unwrap(); if d.len() > 60 { d.remove(0); } d.push((n, ok)); }

fn explorers(h: HWND) -> bool { let mut b = [0u16; 32]; let n = unsafe { GetClassNameW(h, b.as_mut_ptr(), 32) }; String::from_utf16_lossy(&b[..n.max(0) as usize]) == "CabinetWClass" }
/// Those that can be seen, and those Explorer keeps ready for later.
unsafe extern "system" fn gather(h: HWND, l: LPARAM) -> i32 { if explorers(h) { unsafe { let v = &mut *(l as *mut [HashSet<isize>; 2]); v[(IsWindowVisible(h) == 0) as usize].insert(h as isize); } } 1 }
pub fn is_on() -> bool { ON.load(Relaxed) }
/// Follows the switch.
pub fn turn(h: HWND, on: bool) { unsafe {
    if on == is_on() { return; } ON.store(on, Relaxed);
    MAIN.store(h as isize, Relaxed); if !on { crate::veil::end(); DeregisterShellHookWindow(h); for k in KEYS { UnregisterHotKey(h, k); } sign(h, false); return; }
    let mut v = [HashSet::new(), HashSet::new()]; EnumWindows(Some(gather), &mut v as *mut _ as LPARAM); let [seen, later] = v; *SEEN.lock().unwrap() = Some(seen);
    SHELL.store(RegisterWindowMessageW(wide("SHELLHOOK").as_ptr()), Relaxed); ANEW.store(RegisterWindowMessageW(wide("TaskbarCreated").as_ptr()), Relaxed);
    RegisterShellHookWindow(h); RegisterHotKey(h, KEYS[0], 0, NOTHING as u32); RegisterHotKey(h, KEYS[1], MOD_WIN, NOTHING as u32); crate::veil::begin(early); std::thread::spawn(move || for e in later { crate::veil::ready(e); });
} }
/// Kaidō is about to open Explorer because somebody asked for it.
pub fn let_pass() { *PASS.lock().unwrap() = Some(Instant::now()); }
/// Looks at every message of the window. True: it was one of these.
pub fn heard(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> bool {
    if !is_on() || m < 0xC000 { return false; }
    if m == ANEW.load(Relaxed) { THERE.store(false, Relaxed); kept(h); crate::veil::anew(); return true; } if m != SHELL.load(Relaxed) { return false; }
    let mut s = SEEN.lock().unwrap(); let Some(s) = s.as_mut() else { return true };
    match w as u32 { 1 if explorers(l as HWND) => if s.insert(l) {
        // Told late, because Kaidō hung for a while: by now somebody uses that window.
        if unsafe { GetTickCount().wrapping_sub(GetMessageTime() as u32) } <= 2500 { drop_in(h as isize, l, false); } }, 2 => { s.remove(&l); } _ => {} } true
}
/// A window that comes to the front and was never seen yet. Explorer's own, mostly, long before Windows calls it a new window.
fn early(e: isize) { if !is_on() || !explorers(e as HWND) { return; } if SEEN.lock().unwrap().as_mut().is_some_and(|s| s.insert(e)) { drop_in(MAIN.load(Relaxed), e, true); } }
fn drop_in(h: isize, e: isize, unseen: bool) {
    // “Back to Windows” or another Kaidō took the place away meanwhile. This one, beside the clock, isn't told, so it looks.
    if !crate::place::is_on() { return crate::veil::leave(e); }
    if PASS.lock().unwrap().take().is_some_and(|t| t.elapsed() < Duration::from_secs(10)) || unsafe { GetAsyncKeyState(VK_SHIFT as i32) } < 0 { return crate::veil::leave(e); }
    if unseen { crate::veil::soon(e); }
    std::thread::spawn(move || unsafe { if !unseen { crate::veil::on(e); } if CoInitializeEx(None, COINIT_APARTMENTTHREADED).is_ok() { if !follow(h, e) { crate::veil::lift(e); /* Made in advance, and nobody has seen it yet: it is new again when it is shown. */ if IsWindowVisible(e as HWND) == 0 { if let Some(s) = SEEN.lock().unwrap().as_mut() { s.remove(&e); } } } CoUninitialize(); } else { crate::veil::lift(e); } });
}
fn tell(h: isize, g: Got) -> bool {
    let n = NUMBER.fetch_add(1, Relaxed); GOT.lock().unwrap().push((n, g)); let mut r = 0; unsafe { SendMessageTimeoutW(h as HWND, CAUGHT, 0, 0, SMTO_ABORTIFHUNG, crate::veil::UNTAKEN.as_millis() as u32, &mut r); }
    let ok = { let mut d = DONE.lock().unwrap(); d.iter().position(|d| d.0 == n).is_some_and(|i| d.remove(i).1) };
    // Not answered: when Kaidō is back, it isn't to come to the front with it.
    if !ok { GOT.lock().unwrap().retain(|g| g.0 != n); } ok }
/// True: Kaidō has the folder, and the window was told to close.
unsafe fn follow(h: isize, e: isize) -> bool { unsafe {
    let t = Instant::now(); let gone = || IsWindow(e as HWND) == 0; let start = starts(); let mut found: Option<IWebBrowser2> = None;
    let to = loop {
        if t.elapsed() > PATIENCE || gone() { crate::veil::trace(e, if gone() { "gone before it said where" } else { "never said where" }); return false; }
        if found.is_none() { found = window_of(e); }
        // Its address is there after some 75 ms, long before the folder itself (half a second in the throwaway Windows).
        if let Some(b) = &found { if let Some(p) = address(b, &start) { match where_to(&p) { Some(to) => break to, /* Only Explorer knows it. */ None => { crate::veil::trace(e, "only Explorer knows it"); return false } } } }
        std::thread::sleep(Duration::from_millis(8));
    };
    LAST.store(e, Release); let plain = to.is_empty(); crate::veil::asked(e); crate::veil::trace(e, if found.is_some() { "asked" } else { "asked?" }); if !tell(h, Got::Folder(to, Instant::now())) { crate::problems::note(crate::problem_list::Problem::Slow, crate::problems::Detail::None); crate::veil::trace(e, "NOT TAKEN"); return false; } crate::veil::taken(e); crate::veil::trace(e, "taken");
    // Kaidō can be faster than Explorer. A window that is still being made isn't closed. The taskbar needn't show it either.
    let t = Instant::now(); while IsWindowVisible(e as HWND) == 0 && !gone() && t.elapsed() < Duration::from_secs(2) { std::thread::sleep(Duration::from_millis(10)); }
    if let Ok(b) = CoCreateInstance::<_, ITaskbarList>(&TaskbarList, None, CLSCTX_INPROC_SERVER) { if b.HrInit().is_ok() { let _ = b.DeleteTab(windows::Win32::Foundation::HWND(e as _)); } }
    // “/select” chooses a file once the folder is there. Kaidō lies in front of that window by now.
    if !plain { let t = Instant::now(); let mut since: Option<Instant> = None; while t.elapsed() < Duration::from_millis(1500) && since.is_none_or(|s| s.elapsed() < Duration::from_millis(300)) && !gone() {
        if let Some(v) = found.as_ref().and_then(|b| b.Document().ok()?.cast::<IShellFolderViewDual>().ok()).filter(|v| v.Folder().is_ok()) { since.get_or_insert(Instant::now()); let v = chosen(&v); if !v.is_empty() { tell(h, Got::Chosen(v)); break; } } std::thread::sleep(Duration::from_millis(25)); } }
    // Asked once it may not hear it: while it is still being made, or when several come at once. So it is asked again until it is gone, but only as long as nobody has seen it.
    let t = Instant::now(); let mut last: Option<Instant> = None; while !gone() && crate::veil::holds(e) && t.elapsed() < crate::veil::UNSHOWN + Duration::from_secs(8) { if last.is_none_or(|l| l.elapsed() > Duration::from_millis(250)) { crate::veil::trace(e, if IsWindowVisible(e as HWND) != 0 { "close" } else { "close, not shown yet" }); last = Some(Instant::now()); PostMessageW(e as HWND, WM_CLOSE, 0, 0); } std::thread::sleep(Duration::from_millis(10)); }
    crate::veil::trace(e, if gone() { "gone" } else { "STILL THERE" });
    if last.is_none() && !gone() { PostMessageW(e as HWND, WM_CLOSE, 0, 0); } else if !gone() { crate::problems::note(crate::problem_list::Problem::Window, crate::problems::Detail::None); }
    true
} }
/// That window of Explorer, once it is in Windows' list.
unsafe fn window_of(e: isize) -> Option<IWebBrowser2> { unsafe {
    let list: IShellWindows = CoCreateInstance(&ShellWindows, None, CLSCTX_ALL).ok()?;
    for i in (0..list.Count().ok()?).rev() { let Ok(b) = list.Item(&VARIANT::from(i)).and_then(|d| d.cast::<IWebBrowser2>()) else { continue }; if b.HWND().is_ok_and(|w| w.0 == e) { return Some(b); } } None
} }
/// Home, Quick access, This PC: what Win + E and the button on the taskbar open.
const START: [&str; 3] = ["::{f874310e-b6b7-47dc-bc84-b9e6b38f5903}", "::{679f85cb-0220-4080-b29b-5540cc05aab6}", "::{20d04fe0-3aea-1069-a2d8-08002b30309d}"];
/// Their names, in the language Windows speaks.
unsafe fn starts() -> Vec<(String, String)> { unsafe { START.iter().filter_map(|c| { let mut id = std::ptr::null_mut(); SHParseDisplayName(windows::core::PCWSTR(wide(c).as_ptr()), None, &mut id, 0, None).ok()?; let r = SHGetNameFromIDList(id, SIGDN_NORMALDISPLAY).ok().and_then(|s| { let r = s.to_string().ok(); CoTaskMemFree(Some(s.0 as _)); r }); CoTaskMemFree(Some(id as _)); Some((r?, c.to_string())) }).collect() } }
/// Where it is. A folder has an address at once; the start pages have none, only their name. Everything else has to be asked for itself.
unsafe fn address(b: &IWebBrowser2, start: &[(String, String)]) -> Option<String> { unsafe {
    let u = b.LocationURL().ok()?; if u.to_string().starts_with("file:") { let mut p = [0u16; 2048]; let mut n = p.len() as u32; return PathCreateFromUrlW(&u, windows::core::PWSTR(p.as_mut_ptr()), &mut n, 0).ok().map(|_| String::from_utf16_lossy(&p[..n as usize])); }
    if u.is_empty() { if let Some(n) = b.LocationName().ok().map(|n| n.to_string()).filter(|n| !n.is_empty()) { if let Some(s) = start.iter().find(|s| s.0 == n) { return Some(s.1.clone()); } } }
    let p = b.Document().ok()?.cast::<IShellFolderViewDual>().ok()?.Folder().ok()?.cast::<Folder2>().ok()?.Self_().ok()?.Path().ok()?.to_string(); (!p.is_empty()).then_some(p)
} }
unsafe fn chosen(v: &IShellFolderViewDual) -> Vec<String> { unsafe { let Ok(s) = v.SelectedItems() else { return vec![] }; (0..s.Count().unwrap_or(0).min(1000)).filter_map(|i| Some(s.Item(&VARIANT::from(i)).ok()?.Path().ok()?.to_string())).filter(|p| p.contains('\\') && !p.starts_with("::")).collect() } }
/// Where Kaidō goes for a place of Explorer's. Its start pages have none in Kaidō: then it is only shown. None: that stays with Explorer.
fn where_to(p: &str) -> Option<String> {
    if p.starts_with("::") { return START.iter().any(|s| p.eq_ignore_ascii_case(s)).then(String::new); } std::path::Path::new(p).is_dir().then(|| p.into())
}

// ---- to the front ----

/// The window appears with everything in it: Windows keeps it back until it is painted, or it could be empty for one picture.
pub fn appear(h: HWND, how: SHOW_WINDOW_CMD) { unsafe {
    use windows_sys::Win32::Graphics::{Dwm::{DwmSetWindowAttribute, DWMWA_CLOAK}, Gdi::{InvalidateRect, UpdateWindow}}; let back = |on: i32| { DwmSetWindowAttribute(h, DWMWA_CLOAK as u32, &on as *const _ as _, 4); };
    back(1); crate::mark::tag(h); ShowWindow(h, how); let comes = crate::rise::ready(h); InvalidateRect(h, std::ptr::null(), 0); UpdateWindow(h); back(0); if comes { crate::rise::go(h); }
} }
/// Shows the window and brings it to the front, also if another program was used last.
pub fn show(h: HWND) { unsafe { if IsWindowVisible(h) == 0 { sign(h, false); appear(h, SW_SHOW); SetTimer(h, 1, 120, None); } if IsIconic(h) != 0 { ShowWindow(h, SW_RESTORE); } SetForegroundWindow(h); } }
/// All of it on the screen: what is to be pressed next stands at the bottom.
pub fn whole(h: HWND) { unsafe {
    use windows_sys::Win32::Graphics::Gdi::*; if IsZoomed(h) != 0 || IsIconic(h) != 0 { return; } let mut r: RECT = std::mem::zeroed(); GetWindowRect(h, &mut r); let mut i: MONITORINFO = std::mem::zeroed(); i.cbSize = size_of::<MONITORINFO>() as u32; if GetMonitorInfoW(MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST), &mut i) == 0 { return; }
    let w = i.rcWork; let (a, b) = ((r.right - r.left).min(w.right - w.left), (r.bottom - r.top).min(w.bottom - w.top)); let (x, y) = (r.left.min(w.right - a).max(w.left), r.top.min(w.bottom - b).max(w.top)); if (x, y, x + a, y + b) != (r.left, r.top, r.right, r.bottom) { SetWindowPos(h, std::ptr::null_mut(), x, y, a, b, SWP_NOZORDER | SWP_NOACTIVATE); }
} }
/// The same, on and on for a moment: Explorer's window comes to the front by itself, and when it goes, another one does.
pub fn insist(h: HWND) { show(h); TRIES.store(40, Relaxed); WAS.store(false, Relaxed); front(h); unsafe { SetTimer(h, TO_FRONT, 50, None); } }
pub fn front(h: HWND) { unsafe {
    // Kaidō was in front, and now somebody uses another window: that is theirs to decide.
    let (f, e) = (GetForegroundWindow(), LAST.load(Acquire) as HWND); let there = f == h; if there { WAS.store(true, Relaxed); } if WAS.load(Relaxed) && !there && !f.is_null() && f != e { TRIES.store(0, Relaxed); }
    if there && IsWindow(e) == 0 || TRIES.fetch_sub(1, Relaxed) <= 0 { KillTimer(h, TO_FRONT); return; } if there { return; }
    let k = |f| INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: NOTHING, wScan: 0, dwFlags: f, time: 0, dwExtraInfo: 0 } } }; let v = [k(0), k(KEYEVENTF_KEYUP)]; SendInput(2, v.as_ptr(), size_of::<INPUT>() as i32);
} }

// ---- beside the clock ----

/// Puts the sign there or takes it away. False: Windows didn't take it, without Explorer for example.
fn sign(h: HWND, on: bool) -> bool { unsafe {
    if THERE.swap(on, Relaxed) == on { return true; } let mut n: NOTIFYICONDATAW = std::mem::zeroed(); n.cbSize = size_of::<NOTIFYICONDATAW>() as u32; n.hWnd = h; n.uID = 1;
    if !on { return Shell_NotifyIconW(NIM_DELETE, &n) != 0; }
    n.uFlags = NIF_ICON | NIF_MESSAGE | NIF_TIP; n.uCallbackMessage = SIGN; n.hIcon = worn(); let s = wide(tr("Kaidō is ready")); let k = s.len().min(127); n.szTip[..k].copy_from_slice(&s[..k]);
    let ok = Shell_NotifyIconW(NIM_ADD, &n) != 0; THERE.store(ok, Relaxed); ok
} }
fn worn() -> HICON { crate::mark::small().unwrap_or_else(|| unsafe { LoadIconW(GetModuleHandleW(std::ptr::null()), 1 as _) }) }
/// The theme changed, so the sign changes too, if it is there.
pub fn same_sign(h: HWND) { if THERE.load(Relaxed) { unsafe { let mut n: NOTIFYICONDATAW = std::mem::zeroed(); n.cbSize = size_of::<NOTIFYICONDATAW>() as u32; n.hWnd = h; n.uID = 1; n.uFlags = NIF_ICON; n.hIcon = worn(); Shell_NotifyIconW(NIM_MODIFY, &n); } } }
/// Closing the window with the switch on. False: then it really closes.
pub fn put_away(h: HWND) -> bool { if !is_on() || !sign(h, true) { return false; } unsafe { ShowWindow(h, SW_HIDE); /* Once a second is enough now. */ SetTimer(h, 1, 1000, None); } true }
/// Started with Windows: there is no window yet, only the sign.
pub fn wait(h: HWND) { sign(h, true); unsafe { SetTimer(h, 1, 1000, None); } }
/// Right after signing in the taskbar may not be there yet, and when Explorer starts anew the sign is gone. So it is looked after.
pub fn kept(h: HWND) { if is_on() && unsafe { IsWindowVisible(h) } == 0 && !THERE.load(Relaxed) { sign(h, true); } }
pub fn end(h: HWND) { turn(h, false); }
/// The sign was clicked. True: Kaidō is to end.
pub fn clicked(h: HWND, l: LPARAM) -> bool { unsafe {
    match (l & 0xffff) as u32 { WM_LBUTTONUP => show(h), WM_RBUTTONUP | WM_CONTEXTMENU => {
        let m = CreatePopupMenu(); AppendMenuW(m, MF_STRING, 1, wide(tr("Open Kaidō")).as_ptr()); AppendMenuW(m, MF_STRING, 2, wide(tr("End Kaidō")).as_ptr()); let mut p = std::mem::zeroed(); GetCursorPos(&mut p); SetForegroundWindow(h);
        let r = TrackPopupMenu(m, TPM_RETURNCMD | TPM_RIGHTBUTTON | TPM_NONOTIFY, p.x, p.y, 0, h, std::ptr::null()); DestroyMenu(m); if r == 1 { show(h); } return r == 2; } _ => {} } false
} }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn which_places_come_to_kaido() {
        for p in ["::{20D04FE0-3AEA-1069-A2D8-08002B30309D}", "::{f874310e-b6b7-47dc-bc84-b9e6b38f5903}"] { assert_eq!(where_to(p).as_deref(), Some(""), "{p}"); }
        let d = std::env::temp_dir().to_string_lossy().into_owned(); assert_eq!(where_to(&d), Some(d.clone())); let f = std::env::current_exe().unwrap(); assert!(where_to(&f.to_string_lossy()).is_none());
        for p in ["::{645FF040-5081-101B-9F08-00AA002F954E}", "::{26EE0668-A00A-44D7-9371-BEB064C98683}\\0", "", "C:\\not there at all\\x"] { assert!(where_to(p).is_none(), "{p}"); }
    }
}

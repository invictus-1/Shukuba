//! The Windows key. A listener in our own process, on a thread that does nothing else: it never waits for the window, a drive or Explorer.
//!
//! Pressed and let go alone, the letting go is swallowed, and Windows gets a key without a meaning and the letting go after it. It takes that for a
//! combination and leaves its own menu shut. With any other key nothing is touched, but for T and B while our own taskbar is there: Windows' would walk along its hidden one.
//!
//! **The way back is that it ends with the program.** While the program runs but its window doesn't answer, the key goes to Windows as well.
use crate::{now, problem_list::Problem, problems::{self, Detail}};
use std::{ptr::{null, null_mut}, sync::{atomic::{AtomicBool, AtomicI64, AtomicIsize, AtomicU32, Ordering::SeqCst}, mpsc, OnceLock}, time::Duration};
use windows::{core::implement, Win32::{System::Com::*, UI::Shell::*}};
use windows_sys::Win32::{Foundation::*, Graphics::Gdi::*, System::{LibraryLoader::GetModuleHandleW, Threading::*}, UI::{Input::KeyboardAndMouse::*, WindowsAndMessaging::*}};

pub const ASK: u32 = WM_APP + 1; pub const PING: u32 = WM_APP + 2;
/// Marks what we send ourselves, and the key without a meaning.
const OURS: usize = 0x6e6f_7265; const NOTHING: u16 = 0xE8;
/// With the Windows key they tell our own taskbar that somebody walks along its programs, or its signs. Keys nobody has.
pub const PROGRAMS: u16 = 0x98; pub const SIGNS: u16 = 0x99;
pub static WINDOW: AtomicIsize = AtomicIsize::new(0);
/// Whether the key is ours at all: a switch in the settings.
pub static ON: AtomicBool = AtomicBool::new(true);
/// The number of the last question to the window, and of the last one it answered.
static ASKED: AtomicU32 = AtomicU32::new(0); pub static HEARD: AtomicU32 = AtomicU32::new(0);
/// When the key was let go, for measuring.
pub static AT: AtomicI64 = AtomicI64::new(0);
static ALONE: AtomicBool = AtomicBool::new(false); static THEIRS: AtomicBool = AtomicBool::new(false); static HOT: AtomicBool = AtomicBool::new(false);
static LISTENER: AtomicU32 = AtomicU32::new(0); static OUT: OnceLock<mpsc::SyncSender<(u16, u32)>> = OnceLock::new();

/// The keys that were seen going down.
struct Down([AtomicU32; 8]);
impl Down {
    /// Notes it, and says whether it was down before.
    fn note(&self, vk: u32, down: bool) -> bool { let (i, b) = ((vk >> 5 & 7) as usize, 1u32 << (vk & 31)); (if down { self.0[i].fetch_or(b, SeqCst) } else { self.0[i].fetch_and(!b, SeqCst) }) & b != 0 }
}
static DOWN: Down = Down([const { AtomicU32::new(0) }; 8]);
/// Another listener may stand before ours and keep a shortcut for itself, as PowerToys does. Then only the letting go comes here, of that key or of one that means nothing: the Windows key wasn't pressed alone.
fn kept_from_us(win: bool, down: bool, was: bool) -> bool { !win && !down && !was }
fn key(vk: u16, up: bool) -> INPUT { INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: vk, wScan: 0, dwFlags: if up { KEYEVENTF_KEYUP } else { 0 } | if vk == VK_LWIN || vk == VK_RWIN { KEYEVENTF_EXTENDEDKEY } else { 0 }, time: 0, dwExtraInfo: OURS } } } }
/// A game or a film over the whole screen: the key is none of our business there. A maximised window isn't that, even if the taskbar hides.
pub fn whole_screen() -> bool { !whole_screen_on().is_null() }
/// On which screen, or none.
pub fn whole_screen_on() -> HMONITOR { unsafe {
    let h = GetForegroundWindow(); if h.is_null() || h == GetShellWindow() || h == GetDesktopWindow() || h as isize == WINDOW.load(SeqCst) { return null_mut(); }
    let mut c = [0u16; 32]; let n = GetClassNameW(h, c.as_mut_ptr(), 32); if n > 0 && ["WorkerW", "Progman", "Shell_TrayWnd", "Shell_SecondaryTrayWnd"].iter().any(|k| k.encode_utf16().eq(c[..n as usize].iter().copied())) { return null_mut(); }
    // The previews over the taskbar and the overview of all windows lie in a window of Explorer's as large as the screen, mostly see-through. Of everything that
    // is Explorer's only a folder can really fill the screen.
    let (mut its, mut theirs) = (0, 0); GetWindowThreadProcessId(h, &mut its); GetWindowThreadProcessId(GetShellWindow(), &mut theirs); if its != 0 && its == theirs && !"CabinetWClass".encode_utf16().eq(c[..n.max(0) as usize].iter().copied()) { return null_mut(); }
    let on = MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST); let (mut r, mut m): (RECT, MONITORINFO) = (std::mem::zeroed(), std::mem::zeroed()); m.cbSize = size_of::<MONITORINFO>() as u32;
    if GetWindowRect(h, &mut r) == 0 || GetMonitorInfoW(on, &mut m) == 0 { return null_mut(); }
    let s = m.rcMonitor; if r.left <= s.left && r.top <= s.top && r.right >= s.right && r.bottom >= s.bottom && !(IsZoomed(h) != 0 && GetWindowLongW(h, GWL_STYLE) as u32 & WS_CAPTION == WS_CAPTION) { on } else { null_mut() }
} }
/// The window answers at once, or this once the key is Windows' own. A press takes longer than that, so there is hardly ever a wait.
fn answers() -> bool { let want = ASKED.load(SeqCst); for i in 0..12 { if HEARD.load(SeqCst) == want { return true; } if i < 11 { std::thread::sleep(Duration::from_millis(5)); } } false }

unsafe extern "system" fn listen(n: i32, w: WPARAM, l: LPARAM) -> LRESULT { unsafe {
    if n >= 0 {
        let k = &*(l as *const KBDLLHOOKSTRUCT); let down = matches!(w as u32, WM_KEYDOWN | WM_SYSKEYDOWN); let win = k.vkCode == VK_LWIN as u32 || k.vkCode == VK_RWIN as u32;
        if k.dwExtraInfo != OURS {
            let was = DOWN.note(k.vkCode, down); if kept_from_us(win, down, was) { ALONE.store(false, SeqCst); }
            if down && matches!(k.vkCode, 0x42 | 0x54) && [VK_LWIN, VK_RWIN].iter().any(|v| GetAsyncKeyState(*v as i32) < 0) && ![VK_CONTROL, VK_SHIFT, VK_MENU].iter().any(|v| GetAsyncKeyState(*v as i32) < 0) && crate::bar::walks() { ALONE.store(false, SeqCst); if was || OUT.get().is_some_and(|o| o.try_send((if k.vkCode == 0x54 { PROGRAMS } else { SIGNS }, 0)).is_ok()) { return 1; } }
        }
        if k.dwExtraInfo != OURS && ON.load(SeqCst) {
            if win && down {
                let held = [VK_CONTROL, VK_SHIFT, VK_MENU].iter().any(|v| GetAsyncKeyState(*v as i32) < 0);
                ALONE.store(!held, SeqCst); THEIRS.store(whole_screen(), SeqCst);
                PostMessageW(WINDOW.load(SeqCst) as HWND, PING, ASKED.fetch_add(1, SeqCst).wrapping_add(1) as usize, 0);
            } else if down { ALONE.store(false, SeqCst); } // also Kaidō's 0x97, with which it brings itself to the front: never use that one here
            else if win && ALONE.swap(false, SeqCst) && !THEIRS.load(SeqCst) && answers() && OUT.get().is_some_and(|o| o.try_send((k.vkCode as u16, ASKED.load(SeqCst))).is_ok()) { AT.store(now(), SeqCst); return 1; }
        }
    }
    CallNextHookEx(null_mut(), n, w, l)
} }
/// Windows takes a listener away without a word if it was ever too slow. Its own menu opening is the sign.
#[implement(IAppVisibilityEvents)]
struct Alarm;
impl IAppVisibilityEvents_Impl for Alarm_Impl {
    fn AppVisibilityOnMonitorChanged(&self, _: windows::Win32::Graphics::Gdi::HMONITOR, _: MONITOR_APP_VISIBILITY, _: MONITOR_APP_VISIBILITY) -> windows::core::Result<()> { Ok(()) }
    fn LauncherVisibilityChange(&self, there: windows::core::BOOL) -> windows::core::Result<()> { LAUNCHER.store(there.as_bool(), SeqCst); if there.as_bool() { crate::log("windows menu", &[now()]); again(); } Ok(()) }
}
/// Is Windows' own menu open?
pub static LAUNCHER: AtomicBool = AtomicBool::new(false);
/// Sets the listener anew.
pub fn again() { unsafe { PostThreadMessageW(LISTENER.load(SeqCst), WM_APP, 0, 0); } }

/// Called by the window's own thread, once.
pub fn begin(h: HWND) { unsafe {
    WINDOW.store(h as isize, SeqCst);
    // As a shortcut of ours it also gives the right to come to the front. Without it the window is told directly.
    HOT.store(RegisterHotKey(h, 1, MOD_WIN, NOTHING as u32) != 0, SeqCst);
    let (tx, rx) = mpsc::sync_channel::<(u16, u32)>(16); let _ = OUT.set(tx);
    std::thread::spawn(move || { SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_TIME_CRITICAL); // What still has to be looked at: a key Windows may take for held, at which press that was, and how often it was looked.
        let mut due: Option<(u16, u32, u32)> = None;
        loop {
        let (vk, at) = if let Some((k, at, n)) = due { match rx.recv_timeout(Duration::from_millis(50)) { Ok(v) => v, Err(mpsc::RecvTimeoutError::Disconnected) => return, Err(_) => {
            // While the lock screen or a question of Windows' is there it refuses. Pressed anew it is somebody's own again.
            due = if ASKED.load(SeqCst) != at || GetAsyncKeyState(k as i32) >= 0 || n >= 60 { None } else { let i = [key(k, true)]; SendInput(1, i.as_ptr(), size_of::<INPUT>() as i32); Some((k, at, n + 1)) }; continue; } } } else { match rx.recv() { Ok(v) => v, Err(_) => return } };
        if vk == PROGRAMS || vk == SIGNS { let k = [key(vk, false), key(vk, true)]; SendInput(2, k.as_ptr(), size_of::<INPUT>() as i32); continue; }
        let k = [key(NOTHING, false), key(NOTHING, true), key(vk, true)]; let n = SendInput(3, k.as_ptr(), size_of::<INPUT>() as i32);
        if n != 3 || !HOT.load(SeqCst) { PostMessageW(WINDOW.load(SeqCst) as HWND, ASK, 0, 0); }
        if n != 3 { let k = [key(vk, true)]; SendInput(1, k.as_ptr(), size_of::<INPUT>() as i32); } // it must never stay down
        due = Some((vk, at, 0));
    } });
    std::thread::spawn(|| {
        SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_TIME_CRITICAL); let me = GetModuleHandleW(null()); let mut m: MSG = std::mem::zeroed(); PeekMessageW(&mut m, null_mut(), 0, 0, PM_NOREMOVE); LISTENER.store(GetCurrentThreadId(), SeqCst);
        let set = || SetWindowsHookExW(WH_KEYBOARD_LL, Some(listen), me, 0); let mut h = set(); if h.is_null() { problems::note(Problem::Hook, Detail::System(GetLastError() as i32)); }
        crate::log("listening", &[!h.is_null() as i64]);
        // Without Explorer there is no menu of Windows, so no sign either: then it is set anew every half minute.
        SetTimer(null_mut(), 0, 30_000, None);
        while GetMessageW(&mut m, null_mut(), 0, 0) > 0 { if m.message == WM_APP || m.message == WM_TIMER && (GetShellWindow().is_null() || h.is_null()) { let new = set(); if !new.is_null() { if !h.is_null() { UnhookWindowsHookEx(h); } h = new; } } }
    });
    std::thread::spawn(|| { if CoInitializeEx(None, COINIT_MULTITHREADED).is_err() { return; } let Ok(v) = CoCreateInstance::<_, IAppVisibility>(&AppVisibility, None, CLSCTX_ALL) else { return }; let e: IAppVisibilityEvents = Alarm.into(); let r = v.Advise(&e); crate::log("alarm", &[r.is_ok() as i64]); if r.is_ok() { loop { std::thread::park(); } } });
} }
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_shortcut_somebody_else_kept() {
        let d = Down([const { AtomicU32::new(0) }; 8]); let press = |vk, down| { let was = d.note(vk, down); kept_from_us(vk == 0x5b, down, was) };
        // Alone. Then with a letter: that one is seen going down, which is told elsewhere.
        assert!(!press(0x5b, true) && !press(0x5b, false)); assert!(!press(0x5b, true) && !press(0x45, true) && !press(0x45, false) && !press(0x5b, false));
        // Kept by another program: only its letting go comes, or that of the key PowerToys uses.
        assert!(!press(0x5b, true) && press(0x45, false) && !press(0x5b, false)); assert!(!press(0x5b, true) && press(0xff, false));
        // Held since before the Windows key, and let go meanwhile.
        assert!(!press(0x41, true) && !press(0x5b, true) && !press(0x41, false)); assert!(!d.note(0x54, true) && d.note(0x54, true));
    }
}

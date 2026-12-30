//! The Start button: a small window of ours lies exactly over Windows' own, on every taskbar. A click on it opens the menu.
//!
//! It belongs to the doorman, never to the menu: whatever happens here, the Windows key goes on working. Three threads. One looks where the button is, and
//! has to ask Explorer for that, so it may hang when Explorer hangs. The second has the windows and never asks Explorer anything, so a click always arrives.
//!
//! The third has a spare window under each of ours. When a menu of Windows' own opens, Windows lifts its taskbar to a level where no program's window can
//! follow, and leaves it there until something else is clicked. Only a window that belongs to the taskbar is lifted with it: the spare does, and then lies on
//! top. But such a window shares its mouse input with Explorer, and gets no click while Explorer hangs on one of its own (tried: 0 of 5, a free one 5 of 5).
//! So ours stays free, and the spare is never in the same thread.
//!
//! **The way back is that it ends with the program.** The button underneath is untouched. If the menu doesn't answer, a click opens Windows' own.
use crate::{home, log, logo, now, theme, wide};
use std::{collections::HashMap, ptr::{null, null_mut}, sync::{atomic::{AtomicBool, Ordering::SeqCst}, mpsc, Mutex}};
use windows::Win32::{System::{Com::*, Variant::VARIANT}, UI::Accessibility::{CUIAutomation8, IUIAutomation, IUIAutomation2, IUIAutomationElement, TreeScope_Descendants, UIA_AutomationIdPropertyId, UIA_ControlTypePropertyId, UIA_ImageControlTypeId}};
use windows_sys::Win32::{Foundation::*, Graphics::{Dwm::*, Gdi::*}, System::{LibraryLoader::GetModuleHandleW, SystemInformation::GetSystemTimeAsFileTime, Threading::*}, UI::{Accessibility::{SetWinEventHook, UnhookWinEvent, HWINEVENTHOOK}, HiDpi::GetDpiForWindow, Input::KeyboardAndMouse::*, WindowsAndMessaging::*}};

/// Doorman to menu: open or close, on this screen (wparam), in its middle or on the left (lparam). And where the main taskbar's button is, for the key.
pub const CLICK: u32 = WM_APP + 5; pub const SIDE: u32 = WM_APP + 6;
/// Menu to doorman: the switch in the settings.
pub const SWITCH: u32 = WM_APP + 7;
/// Menu to doorman: other colours, by the number of the theme. The sign takes them on at once.
pub const WEAR: u32 = WM_APP + 10;
const FOUND: u32 = WM_APP + 8; /** Spare to keeper: a click on this taskbar's button. */ const CLICKED: u32 = WM_APP + 9; const SOON: usize = 1; const NOW_AND_THEN: usize = 2; const HURRY: u32 = WM_APP + 12; const CALM: u32 = WM_APP + 13; /** Bar to keeper. */ const BACK: u32 = WM_APP + 14;
pub fn keeper_class() -> String { crate::class().replacen("Noren-", "NorenKeeper-", 1) }
fn cover_class() -> String { crate::class().replacen("Noren-", "NorenButton-", 1) }
fn spare_keeper_class() -> String { crate::class().replacen("Noren-", "NorenSpareKeeper-", 1) }
fn spare_class() -> String { crate::class().replacen("Noren-", "NorenSpare-", 1) }
/// Is the button ours, by the settings? The key's line stands in the same file.
pub fn wanted(set: &str) -> bool { !set.contains("button=0") }

/// Where a Start button is: its taskbar, and its place within it, so that it can be followed without asking anybody.
#[derive(Clone, Copy)]
struct Spot { bar: HWND, x: i32, y: i32, w: i32, h: i32, /** The middle of Windows' own sign, from the button's left edge. */ mid: i32 }
unsafe impl Send for Spot {}
impl PartialEq for Spot { fn eq(&self, o: &Spot) -> bool { (self.bar, self.x, self.y, self.w, self.h, self.mid) == (o.bar, o.x, o.y, o.w, o.h, o.mid) } }
static SPOTS: Mutex<Vec<Spot>> = Mutex::new(vec![]);
/// Every taskbar there is: the main one first, then those of the other screens.
pub fn bars() -> Vec<HWND> { let mut v = vec![]; for c in ["Shell_TrayWnd", "Shell_SecondaryTrayWnd"] { let c = wide(c); let mut h = null_mut(); while v.len() < 16 { h = unsafe { FindWindowExW(null_mut(), h, c.as_ptr(), null()) }; if h.is_null() { break; } if !crate::signs::ours(h) { v.push(h); } } } v }
/// A taskbar whose button isn't at its beginning has its icons in the middle.
pub fn in_the_middle(x: i32, scale: f32) -> bool { x as f32 > 60.0 * scale }
/// Whatever Explorer answers: only something that can be a Start button of this taskbar.
pub fn sane(r: (i32, i32, i32, i32), bar: (i32, i32, i32, i32)) -> Option<(i32, i32, i32, i32)> { let (x, y, w, h) = (r.0 - bar.0, r.1 - bar.1, r.2 - r.0, r.3 - r.1); (w >= 16 && h >= 16 && w <= 300 && h <= 300 && x >= 0 && y >= 0 && x + w <= bar.2 - bar.0 && y + h <= bar.3 - bar.1).then_some((x, y, w, h)) }

/// The middle of Windows' own sign. At the left end of the taskbar the button reaches to the screen's edge, and the sign isn't in its middle. `sign`: where Windows says
/// the picture is, from the button's left edge, and how wide. If it doesn't say, then as far from the right edge as it always is.
pub fn middle(w: i32, h: i32, sign: Option<(i32, i32)>) -> i32 { match sign { Some((x, n)) if n >= 8 && x >= 0 && x + n <= w => x + n / 2, _ if w > h => w - h * 34 / 72, _ => w / 2 } }

/// Set once Noren gives up: from then on nothing of ours touches a taskbar.
static OVER: AtomicBool = AtomicBool::new(false);
/// Takes everything away before Explorer is started again. This program ends right after that, and shouldn't leave in the middle of a question to it.
pub fn end() { OVER.store(true, SeqCst); for c in [keeper_class(), spare_keeper_class()] { let h = window(&c); if !h.is_null() { let mut r = 0; unsafe { SendMessageTimeoutW(h, SWITCH, 0, 0, SMTO_ABORTIFHUNG, 300, &mut r); } } } }
/// A new Explorer is left in peace at first: it has enough to do.
fn settled(bar: HWND) -> bool { unsafe {
    let mut p = 0; GetWindowThreadProcessId(bar, &mut p); let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, p); if h.is_null() { return true; } let (mut a, mut b, mut c, mut d, mut n): (FILETIME, FILETIME, FILETIME, FILETIME, FILETIME) = std::mem::zeroed(); let ok = GetProcessTimes(h, &mut a, &mut b, &mut c, &mut d); CloseHandle(h);
    GetSystemTimeAsFileTime(&mut n); let t = |f: FILETIME| (f.dwHighDateTime as u64) << 32 | f.dwLowDateTime as u64; ok == 0 || old_enough(t(a), t(n))
} }
/// In Windows' own steps of a ten-thousandth of a millisecond. A clock that was set back counts as old enough.
pub fn old_enough(born: u64, now: u64) -> bool { now < born || now - born >= 25_000_000 }

// ---- looking where it is. May wait for Explorer. ----

fn look(rx: mpsc::Receiver<()>, keeper: isize) { unsafe {
    let _ = CoInitializeEx(None, COINIT_MULTITHREADED); let Ok(u) = CoCreateInstance::<_, IUIAutomation>(&CUIAutomation8, None, CLSCTX_ALL) else { return };
    if let Ok(u) = windows_core::Interface::cast::<IUIAutomation2>(&u) { let _ = u.SetConnectionTimeout(2000); let _ = u.SetTransactionTimeout(2000); }
    let Ok(name) = u.CreatePropertyCondition(UIA_AutomationIdPropertyId, &VARIANT::from("StartButton")) else { return }; let Ok(image) = u.CreatePropertyCondition(UIA_ControlTypePropertyId, &VARIANT::from(UIA_ImageControlTypeId.0)) else { return }; let mut signs: HashMap<isize, IUIAutomationElement> = HashMap::new(); let mut known: HashMap<isize, IUIAutomationElement> = HashMap::new();
    while rx.recv().is_ok() {
        while rx.try_recv().is_ok() {} if OVER.load(SeqCst) { return; }
        let old = SPOTS.lock().unwrap_or_else(|e| e.into_inner()).clone(); let all = bars(); known.retain(|b, _| all.iter().any(|x| *x as isize == *b)); let mut v = vec![];
        for bar in all { if !settled(bar) { continue; }
            let mut b: RECT = std::mem::zeroed(); if GetWindowRect(bar, &mut b) == 0 { continue; } let of = |r: RECT| sane((r.left, r.top, r.right, r.bottom), (b.left, b.top, b.right, b.bottom));
            let ask = |e: &IUIAutomationElement| e.CurrentBoundingRectangle().ok().and_then(|r| of(RECT { left: r.left, top: r.top, right: r.right, bottom: r.bottom }));
            let mut plain = false; let mut s = known.get(&(bar as isize)).and_then(&ask);
            if s.is_none() { known.remove(&(bar as isize)); if let Ok(e) = u.ElementFromHandle(windows::Win32::Foundation::HWND(bar)).and_then(|e| e.FindFirst(TreeScope_Descendants, &name)) { s = ask(&e); signs.remove(&(bar as isize)); if let Ok(p) = e.FindFirst(TreeScope_Descendants, &image) { signs.insert(bar as isize, p); } known.insert(bar as isize, e); } }
            // Older Windows: the button is a window of its own.
            if s.is_none() { let w = FindWindowExW(bar, null_mut(), wide("Start").as_ptr(), null()); let mut r = std::mem::zeroed(); if !w.is_null() && GetWindowRect(w, &mut r) != 0 { s = of(r); plain = s.is_some(); } }
            // A hidden taskbar may not say. Then it is where it was.
            if let Some((x, y, w, h)) = s { let sign = signs.get(&(bar as isize)).and_then(|p| p.CurrentBoundingRectangle().ok()).map(|r| (r.left - b.left - x, r.right - r.left)); v.push(Spot { bar, x, y, w, h, mid: if plain { w / 2 } else { middle(w, h, sign) } }); } else if let Some(o) = old.iter().find(|o| o.bar == bar) { v.push(*o); }
        }
        if v != old { for s in &v { log("button", &[now(), s.x as i64, s.w as i64, s.mid as i64]); } *SPOTS.lock().unwrap_or_else(|e| e.into_inner()) = v; PostMessageW(keeper as HWND, FOUND, 0, 0); }
    }
} }

// ---- the windows. Never waits for Explorer. ----

struct Cover { h: HWND, /** The taskbar it belongs to, if it is a spare. */ of: HWND, at: Option<Spot>, seen: bool, lit: bool, down: bool, /** It waited under a film. */ under: bool, /** A spare that lies under ours shows nothing. */ blank: bool, drawn: (i32, i32, bool, bool, bool, u16, i32) }
struct Keeper { me: HWND, spare: bool, on: bool, covers: Vec<Cover>, ticks: u32, hurry: u32, /** What the menu was told, and which one. */ side: (Option<bool>, isize), ask: Option<mpsc::Sender<()>>, /** The window in front, the listener for its program, and whether that window fills a screen. */ front: (isize, u32, isize, bool), /** Our own taskbar stands there and Windows' own is hidden: then there is nothing to cover, and nobody is asked anything. */ rest: bool }
/// Switched off, it asks Explorer nothing at all.
impl Keeper { fn ask(&self) { if let (true, Some(a)) = (self.on && !self.rest, &self.ask) { let _ = a.send(()); } } }
thread_local! { static K: std::cell::RefCell<Option<Keeper>> = const { std::cell::RefCell::new(None) }; }
fn with<T>(f: impl FnOnce(&mut Keeper) -> T) -> Option<T> { K.with(|k| k.try_borrow_mut().ok().and_then(|mut k| k.as_mut().map(f))) }
fn window(class: &str) -> HWND { unsafe { FindWindowW(wide(class).as_ptr(), null()) } }
fn menu() -> HWND { window(&crate::class()) }

/// Starts holding the button. Called by the doorman, once.
pub fn begin() { for spare in [false, true] { std::thread::spawn(move || hold(spare)); } }
fn hold(spare: bool) { unsafe {
    let s = PROCESS_POWER_THROTTLING_STATE { Version: 1, ControlMask: 1 | 4, StateMask: 0 }; SetProcessInformation(GetCurrentProcess(), ProcessPowerThrottling, &s as *const _ as _, size_of_val(&s) as u32); SetPriorityClass(GetCurrentProcess(), ABOVE_NORMAL_PRIORITY_CLASS); SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_HIGHEST);
    let me = GetModuleHandleW(null()); let (mine, over) = if spare { (spare_keeper_class(), spare_class()) } else { (keeper_class(), cover_class()) }; for (n, p) in [(&mine, keeper as unsafe extern "system" fn(HWND, u32, WPARAM, LPARAM) -> LRESULT), (&over, cover)] { let n = wide(n); RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(p), hInstance: me, hCursor: LoadCursorW(null_mut(), IDC_ARROW), lpszClassName: n.as_ptr(), ..std::mem::zeroed() }); }
    // Not a window only for messages: those aren't told when Explorer has started anew.
    let k = CreateWindowExW(WS_EX_TOOLWINDOW, wide(&mine).as_ptr(), null(), WS_POPUP, 0, 0, 0, 0, null_mut(), null_mut(), me, null()); if k.is_null() { return; }
    let ask = (!spare).then(|| { let (tx, rx) = mpsc::channel(); let i = k as isize; std::thread::spawn(move || look(rx, i)); tx });
    let set = std::fs::read_to_string(home().join("set.txt")).unwrap_or_default(); let on = wanted(&set); theme::wear(theme::named(set.lines().find_map(|l| l.strip_prefix("colours=")).unwrap_or_default())); K.with(|x| *x.borrow_mut() = Some(Keeper { me: k, spare, on, covers: vec![], ticks: 0, hurry: 0, side: (None, 0), ask, front: (0, 0, 0, false), rest: false }));
    // Another program came to the front: icons may have moved, the taskbar may lie on top of us, or a film fills the screen.
    SetWinEventHook(EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_FOREGROUND, null_mut(), Some(event), 0, 0, WINEVENT_OUTOFCONTEXT);
    SetTimer(k, NOW_AND_THEN, 1000, None); heed(GetForegroundWindow()); stir(); let mut g = std::mem::zeroed(); while GetMessageW(&mut g, null_mut(), 0, 0) > 0 { DispatchMessageW(&g); }
} }
/// Our own taskbar goes: Windows' own is there again in a moment.
pub fn back() { for c in [keeper_class(), spare_keeper_class()] { let h = window(&c); if !h.is_null() { unsafe { PostMessageW(h, BACK, 0, 0); } } } }
/// Whether there is nothing to do: every taskbar of Windows' own is hidden, and its button was found once, so that the menu knows its side.
fn rests() -> bool {
    let known = !SPOTS.lock().unwrap_or_else(|e| e.into_inner()).is_empty(); let new = known && { let b = bars(); !b.is_empty() && b.iter().all(|b| unsafe { IsWindowVisible(*b) == 0 }) };
    with(|k| { if new && k.front.2 != 0 { unsafe { UnhookWinEvent(k.front.2 as _); } k.front = (0, 0, 0, false); } if new != k.rest { log("rests", &[new as i64]); } k.rest = new; new }).unwrap_or(false)
}
/// Something happened: right now, and a few times more in the next second, because taskbars move with movement.
fn stir() { if rests() { place(); return; } with(|k| { k.ticks = 12; k.ask(); unsafe { SetTimer(k.me, SOON, 60, None); } }); place(); }
/// A film fills the screen, or doesn't any more: Explorer moves its taskbar down or up a moment later. Looked at with every picture for a third of a second.
fn hurry() { let go = with(|k| { let new = k.hurry == 0; k.hurry = 40; new.then_some(k.me as isize) }).flatten(); stir();
    // One step for each picture of the screen, and it ends by itself.
    if let Some(h) = go { std::thread::spawn(move || for _ in 0..400 { let t = std::time::Instant::now(); unsafe { if DwmFlush() < 0 || t.elapsed().as_millis() < 1 { Sleep(8); } let mut r = 0; if SendMessageTimeoutW(h as HWND, HURRY, 0, 0, SMTO_ABORTIFHUNG, 500, &mut r) == 0 || r == 0 { PostMessageW(h as HWND, CALM, 0, 0); return; } } }); } }
/// The program in front tells when its windows change their place. That is how one learns at once that a film fills the screen: nothing comes to the front for it.
fn heed(h: HWND) { unsafe { if with(|k| k.rest).unwrap_or(false) { return; }
    let mut p = 0; GetWindowThreadProcessId(h, &mut p); let full = fills(h); let turned = with(|k| { let mut f = k.front; if p != f.1 { if f.2 != 0 { UnhookWinEvent(f.2 as _); } f.2 = 0; if p != 0 && p != GetCurrentProcessId() { f.2 = SetWinEventHook(EVENT_OBJECT_LOCATIONCHANGE, EVENT_OBJECT_LOCATIONCHANGE, null_mut(), Some(event), p, 0, WINEVENT_OUTOFCONTEXT) as isize; } } let turned = f.3 != full; k.front = (h as isize, p, f.2, full); turned }).unwrap_or(false); if turned { hurry(); }
} }
/// Whether it is as large as its screen.
unsafe fn fills(h: HWND) -> bool { unsafe { let mut r: RECT = std::mem::zeroed(); let mut m: MONITORINFO = std::mem::zeroed(); m.cbSize = size_of::<MONITORINFO>() as u32; GetWindowRect(h, &mut r) != 0 && GetMonitorInfoW(MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST), &mut m) != 0 && { let s = m.rcMonitor; r.left <= s.left && r.top <= s.top && r.right >= s.right && r.bottom >= s.bottom } } }
unsafe extern "system" fn event(_: HWINEVENTHOOK, what: u32, h: HWND, object: i32, _: i32, _: u32, _: u32) { if what == EVENT_SYSTEM_FOREGROUND { if with(|k| k.rest).unwrap_or(false) { return; } heed(h); stir(); } else if object == 0 && with(|k| k.front.0 == h as isize).unwrap_or(false) { heed(h); } else if object == 0 && SPOTS.lock().unwrap_or_else(|e| e.into_inner()).iter().any(|s| s.bar == h) { place(); } }
unsafe extern "system" fn keeper(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT { unsafe {
    match m {
        FOUND | SWITCH | WEAR if with(|k| !k.spare).unwrap_or(false) => { PostMessageW(window(&spare_keeper_class()), m, w, l); }
        CLICKED => { clicked(w as HWND, l as i64); return 0; }
        _ => {}
    }
    match m {
        FOUND => { follow(); place(); return 0; }
        SWITCH => { with(|k| k.on = w != 0); stir(); return 0; }
        WEAR => { theme::wear(w); place(); return 0; }
        WM_TIMER if w == SOON => { let end = with(|k| { k.ticks = k.ticks.saturating_sub(1); if k.ticks % 3 == 0 { k.ask(); } k.ticks == 0 }).unwrap_or(true); if end { KillTimer(h, SOON); } place(); return 0; }
        HURRY => { let more = with(|k| { k.hurry = k.hurry.saturating_sub(1); k.hurry > 0 }).unwrap_or(false); place(); return more as LRESULT; }
        CALM => { with(|k| k.hurry = 0); return 0; }
        BACK => { stir(); SetTimer(h, SOON, 60, None); with(|k| k.ticks = 20); return 0; }
        WM_TIMER => { if rests() { follow(); place(); return 0; } with(|k| k.ask()); heed(GetForegroundWindow()); follow(); place(); return 0; }
        WM_DISPLAYCHANGE | WM_SETTINGCHANGE => { stir(); return 0; }
        _ => { if m == again() { stir(); return 0; } }
    }
    DefWindowProcW(h, m, w, l)
} }
/// What Explorer calls out once it has a new taskbar.
fn again() -> u32 { static M: std::sync::OnceLock<u32> = std::sync::OnceLock::new(); *M.get_or_init(|| unsafe { RegisterWindowMessageW(wide("TaskbarCreated").as_ptr()) }) }
/// Hears when a taskbar moves, to go with it at once: one listener for each program that has one, and that is Explorer.
fn follow() { thread_local! { static OF: std::cell::Cell<(u32, isize)> = const { std::cell::Cell::new((0, 0)) }; } if with(|k| k.rest).unwrap_or(false) { if OF.get().1 != 0 { unsafe { UnhookWinEvent(OF.get().1 as _); } OF.set((0, 0)); } return; }
    let Some(bar) = SPOTS.lock().unwrap_or_else(|e| e.into_inner()).first().map(|s| s.bar) else { return }; let mut p = 0; unsafe { GetWindowThreadProcessId(bar, &mut p); if p == 0 || OF.get().0 == p { return; } if OF.get().1 != 0 { UnhookWinEvent(OF.get().1 as _); } OF.set((p, SetWinEventHook(EVENT_OBJECT_LOCATIONCHANGE, EVENT_OBJECT_LOCATIONCHANGE, null_mut(), Some(event), p, 0, WINEVENT_OUTOFCONTEXT) as isize)); } }

/// What of somebody else's lies over this place of the taskbar: a film or a game that fills this screen, whoever is in front. With two screens one uses
/// the other one meanwhile. Our own windows, what lets clicks through and what Explorer lays there itself don't count, but a folder that fills the screen does.
unsafe fn covered(bar: HWND, r: (i32, i32, i32, i32)) -> HWND { unsafe {
    let mut explorer = 0; GetWindowThreadProcessId(bar, &mut explorer); let me = GetCurrentProcessId(); let mut h = GetTopWindow(null_mut());
    for _ in 0..3000 { if h.is_null() || h == bar { return null_mut(); }
        let mut b: RECT = std::mem::zeroed(); if IsWindowVisible(h) != 0 && GetWindowRect(h, &mut b) != 0 && b.left <= r.0 && b.top <= r.1 && b.right >= r.0 + r.2 && b.bottom >= r.1 + r.3 && IsIconic(h) == 0 && GetWindowLongW(h, GWL_EXSTYLE) as u32 & WS_EX_TRANSPARENT == 0 {
            let mut p = 0; GetWindowThreadProcessId(h, &mut p); let mut hidden = 0u32; DwmGetWindowAttribute(h, DWMWA_CLOAKED as u32, &mut hidden as *mut _ as _, 4);
            let mut c = [0u16; 32]; let n = GetClassNameW(h, c.as_mut_ptr(), 32).max(0) as usize; if hidden == 0 && p != me && h != menu() && (p != explorer || "CabinetWClass".encode_utf16().eq(c[..n].iter().copied())) { return h; } }
        h = GetWindow(h, GW_HWNDNEXT); } null_mut()
} }
/// Whether `h` lies further down than `over`.
unsafe fn below(h: HWND, over: HWND) -> bool { unsafe { let mut w = GetWindow(over, GW_HWNDNEXT); for _ in 0..3000 { if w.is_null() { return false; } if w == h { return true; } w = GetWindow(w, GW_HWNDNEXT); } false } }
/// Puts every window where its button is, or takes it away where there is none to be seen.
fn place() { unsafe {
    if OVER.load(SeqCst) { with(|k| for c in k.covers.drain(..) { DestroyWindow(c.h); }); return; }
    let spots = SPOTS.lock().unwrap_or_else(|e| e.into_inner()).clone(); let there = !menu().is_null(); let full = crate::hook::whole_screen_on();
    let side = spots.first().map(|s| in_the_middle(s.x, GetDpiForWindow(s.bar).max(96) as f32 / 96.0));
    with(|k| {
        while k.covers.len() < spots.len() { k.covers.push(Cover { h: null_mut(), of: null_mut(), at: None, seen: false, lit: false, down: false, under: false, blank: k.spare, drawn: (0, 0, false, false, false, 0, 0) }); }
        let to = menu(); if !k.spare && there && side.is_some() && (side, to as isize) != k.side { PostMessageW(to, SIDE, side.unwrap() as usize, 0); k.side = (side, to as isize); }
        for (i, c) in k.covers.iter_mut().enumerate() {
            c.at = spots.get(i).copied(); let mut to = None; let mut film: HWND = null_mut();
            // A spare goes with its taskbar when Explorer ends, and a new taskbar needs a new one.
            if let Some(s) = c.at { let of = if k.spare { s.bar } else { null_mut() }; if c.h.is_null() || c.of != of || IsWindow(c.h) == 0 {
                if !c.h.is_null() { DestroyWindow(c.h); } let class = if k.spare { spare_class() } else { cover_class() };
                *c = Cover { h: CreateWindowExW(WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOACTIVATE | WS_EX_LAYERED, wide(&class).as_ptr(), wide("Start").as_ptr(), WS_POPUP, 0, 0, 1, 1, of, null_mut(), GetModuleHandleW(null()), null()), of, at: c.at, seen: false, lit: false, down: false, under: false, blank: k.spare, drawn: (0, 0, false, false, false, 0, 0) };
            } }
            if c.h.is_null() { continue; }
            if let Some(s) = c.at { if k.on && there && IsWindowVisible(s.bar) != 0 {
                let mut b: RECT = std::mem::zeroed(); let mut m: MONITORINFO = std::mem::zeroed(); m.cbSize = size_of::<MONITORINFO>() as u32; let screen = MonitorFromWindow(s.bar, MONITOR_DEFAULTTONEAREST); let mut hidden = 0u32; DwmGetWindowAttribute(s.bar, DWMWA_CLOAKED as u32, &mut hidden as *mut _ as _, 4);
                if GetWindowRect(s.bar, &mut b) != 0 && GetMonitorInfoW(screen, &mut m) != 0 && hidden == 0 { let (x, y) = (b.left + s.x, b.top + s.y); let p = POINT { x: x + s.w / 2, y: y + s.h / 2 }; let r = m.rcMonitor; if p.x >= r.left && p.x < r.right && p.y >= r.top && p.y < r.bottom { film = covered(s.bar, (x, y, s.w, s.h)); if if film.is_null() { full != screen } else { k.spare } { to = Some((x, y, s.w, s.h, s.mid, p)); } } }
            } }
            let Some((x, y, w, h, mid, p)) = to else { if c.seen { ShowWindow(c.h, SW_HIDE); c.seen = false; c.lit = false; c.down = false; } continue };
            // Under a film the spare waits with the sign on it, right over Windows' own: when the film goes, ours is there in the same moment.
            if !film.is_null() { c.blank = false; c.lit = false; c.down = false; draw(c, x, y, w, h, mid); if !c.seen || !below(c.h, film) { SetWindowPos(c.h, film, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_NOOWNERZORDER | SWP_SHOWWINDOW); c.seen = true; } c.under = true; continue; }
            let over = GetAncestor(WindowFromPoint(p), GA_ROOT); c.blank = k.spare && over != c.h; draw(c, x, y, w, h, mid);
            // On top of the taskbar and of the spare, but not on top of what somebody else puts there.
            let mut whose = 0; if !k.spare && over != c.h { GetWindowThreadProcessId(over, &mut whose); }
            if !c.seen || std::mem::take(&mut c.under) || c.at.is_some_and(|s| over == s.bar) || whose == GetCurrentProcessId() { SetWindowPos(c.h, HWND_TOPMOST, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_NOOWNERZORDER | SWP_SHOWWINDOW); if !c.seen { log(if k.spare { "spare" } else { "cover" }, &[now(), x as i64, y as i64]); } c.seen = true; }
        }
    });
} }
/// Our sign over theirs. The rest is as good as invisible, but there: a window that is nothing at all in a place isn't clicked there.
unsafe fn draw(c: &mut Cover, x: i32, y: i32, w: i32, h: i32, mid: i32) { unsafe {
    let look = (w, h, c.lit, c.down, c.blank, logo::id(), mid); let at = POINT { x, y }; if c.drawn == look { let mut r = std::mem::zeroed(); GetWindowRect(c.h, &mut r); if (r.left, r.top) != (x, y) { SetWindowPos(c.h, null_mut(), x, y, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOOWNERZORDER | SWP_NOACTIVATE); } return; }
    let d = CreateCompatibleDC(null_mut()); let mut i: BITMAPINFO = std::mem::zeroed(); i.bmiHeader = BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: w, biHeight: -h, biPlanes: 1, biBitCount: 32, ..std::mem::zeroed() }; let mut px: *mut std::ffi::c_void = null_mut(); let b = CreateDIBSection(d, &i, DIB_RGB_COLORS, &mut px, null_mut(), 0); if b.is_null() || px.is_null() { DeleteDC(d); return; } let old = SelectObject(d, b);
    let v = std::slice::from_raw_parts_mut(px as *mut u32, (w * h) as usize); let k = h as f32 / 48.0; let (half, round) = (20.0 * k, 5.0 * k); let light = if c.blank { 0.0 } else if c.down { 22.0 } else if c.lit { 38.0 } else { 0.0 };
    for (n, p) in v.iter_mut().enumerate() { let (dx, dy) = (((n as i32 % w) as f32 + 0.5 - mid as f32).abs() - half + round, ((n as i32 / w) as f32 + 0.5 - h as f32 / 2.0).abs() - half + round); let far = dx.max(0.0).hypot(dy.max(0.0)) + dx.max(dy).min(0.0) - round; let a = ((0.5 - far).clamp(0.0, 1.0) * light).max(1.0) as u32; *p = a * 0x0101_0101; }
    let s = ((if c.down { 29.0 } else { 32.0 }) * k).round() as i32; if let Some(p) = if c.blank { None } else { logo::pic(s) } { let (x0, y0) = (mid - p.w / 2, (h - p.h) / 2); for q in 0..p.h { for o in 0..p.w { let (x, y) = (x0 + o, y0 + q); if x >= 0 && y >= 0 && x < w && y < h { let at = &mut v[(y * w + x) as usize]; *at = logo::over(p.px[(q * p.w + o) as usize], *at); } } } }
    let size = SIZE { cx: w, cy: h }; let from = POINT { x: 0, y: 0 }; let f = BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, BlendFlags: 0, SourceConstantAlpha: 255, AlphaFormat: AC_SRC_ALPHA as u8 }; if UpdateLayeredWindow(c.h, null_mut(), &at, &size, d, &from, 0, &f, ULW_ALPHA) != 0 { c.drawn = look; }
    SelectObject(d, old); DeleteObject(b); DeleteDC(d);
} }

unsafe extern "system" fn cover(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT { unsafe {
    let look = |lit: Option<bool>, down: Option<bool>| { with(|k| if let Some(c) = k.covers.iter_mut().find(|c| c.h == h) { c.lit = lit.unwrap_or(c.lit); c.down = down.unwrap_or(c.down); }); place(); };
    match m {
        // It never comes to the front: whatever is there stays there.
        WM_MOUSEACTIVATE => return MA_NOACTIVATE as LRESULT,
        WM_MOUSEMOVE => { TrackMouseEvent(&mut TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: h, dwHoverTime: 0 }); look(Some(true), None); return 0; }
        0x02A3 => { look(Some(false), Some(false)); return 0; }
        WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => { let (spare, bar) = with(|k| (k.spare, k.covers.iter().find(|c| c.h == h).and_then(|c| c.at).map_or(null_mut(), |s| s.bar))).unwrap_or((false, null_mut())); if spare { PostMessageW(window(&keeper_class()), CLICKED, bar as usize, now() as isize); } else { clicked(bar, now()); } look(None, Some(true)); return 0; }
        WM_LBUTTONUP => { look(None, Some(false)); return 0; }
        // Windows' own list for the right button.
        WM_RBUTTONUP => { keys(&[VK_LWIN, VK_X]); return 0; }
        WM_CLOSE => return 0,
        _ => {}
    }
    DefWindowProcW(h, m, w, l)
} }
unsafe fn clicked(bar: HWND, t: i64) { unsafe {
    let bar = SPOTS.lock().unwrap_or_else(|e| e.into_inner()).iter().find(|s| s.bar == bar).copied(); let to = menu(); let mut p = 0; let mut r = 0;
    // A menu that hangs, or none at all: then it is Windows' own turn.
    if to.is_null() || SendMessageTimeoutW(to, WM_NULL, 0, 0, SMTO_ABORTIFHUNG | SMTO_BLOCK, 400, &mut r) == 0 { log("theirs", &[t]); keys(&[VK_CONTROL, VK_ESCAPE]); return; }
    // The click came to us, so we may let the menu come to the front.
    GetWindowThreadProcessId(to, &mut p); AllowSetForegroundWindow(p); let (screen, side) = bar.map_or((null_mut(), 0), |s| (MonitorFromWindow(s.bar, MONITOR_DEFAULTTONEAREST), in_the_middle(s.x, GetDpiForWindow(s.bar).max(96) as f32 / 96.0) as isize)); PostMessageW(to, CLICK, screen as usize, side); log("clicked", &[t, now()]);
} }
/// Presses these together, as a hand would.
pub unsafe fn keys(v: &[u16]) { unsafe { let one = |vk: u16, up: bool| INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: vk, wScan: 0, dwFlags: if up { KEYEVENTF_KEYUP } else { 0 } | if vk == VK_LWIN { KEYEVENTF_EXTENDEDKEY } else { 0 }, time: 0, dwExtraInfo: 0 } } }; let k: Vec<INPUT> = v.iter().map(|x| one(*x, false)).chain(v.iter().rev().map(|x| one(*x, true))).collect(); SendInput(k.len() as u32, k.as_ptr(), size_of::<INPUT>() as i32); } }
#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn only_a_real_button_is_covered() { let bar = (0, 1032, 1920, 1080); assert_eq!(sane((700, 1032, 744, 1080), bar), Some((700, 0, 44, 48))); for r in [(0, 0, 0, 0), (700, 900, 744, 948), (0, 1032, 1920, 1080), (1900, 1032, 1944, 1080), (700, 1032, 705, 1080)] { assert_eq!(sane(r, bar), None); } }
    #[test] fn the_sign_lies_over_theirs() { assert_eq!(middle(83, 72, Some((31, 36))), 49); assert_eq!(middle(68, 72, Some((16, 36))), 34); assert_eq!(middle(83, 72, None), 49); assert_eq!(middle(55, 48, None), 33); assert_eq!(middle(44, 48, None), 22); for odd in [(-5, 36), (60, 36), (10, 0)] { assert_eq!(middle(83, 72, Some(odd)), 49); } }
    #[test] fn a_new_explorer_is_left_in_peace() { let s = 10_000_000; assert!(!old_enough(100 * s, 101 * s)); assert!(old_enough(100 * s, 103 * s)); assert!(old_enough(100 * s, 99 * s)); }
    #[test] fn left_or_middle() { assert!(!in_the_middle(0, 1.0)); assert!(!in_the_middle(12, 1.0)); assert!(in_the_middle(700, 1.0)); assert!(!in_the_middle(80, 1.5)); }
    #[test] fn the_switch_is_on_until_somebody_turns_it_off() { assert!(wanted("")); assert!(wanted("key=0\n")); assert!(wanted("key=1\nbutton=1\n")); assert!(!wanted("key=1\nbutton=0\n")); }
}

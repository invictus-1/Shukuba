//! Explorer's new window, not seen until it is clear whose folder it is. Without this it flashed up for a moment before Kaidō closed it.
//!
//! Windows tells every program that asks when another window comes to the front (`SetWinEventHook`, from outside, so nothing of ours gets
//! into Explorer), and when Explorer's desktop program makes or shows one. For a new window the first two are before it can be seen. Then it is made fully transparent, as any program may
//! do with any window of the same person. Explorer goes on as always and notices nothing.
//!
//! Explorer also keeps one window ready in advance, unseen, and shows that one when a folder is asked for. By then it is busy, and the first step, telling
//! Windows that a window can be transparent, waits for its owner: it came too late, and Explorer was seen (Steam, 26 December 2026). So that step is done while the window still
//! waits. It looks as always, and what is left to do needs nobody's answer.
//!
//! **No window may stay like that.** If Kaidō doesn't take the folder, it is lifted at once; if Kaidō doesn't answer, after a second and a
//! half; if Explorer doesn't close it, after six; if it doesn't say where it is, after twelve. Those two clocks only run while the window would be seen: on a full PC
//! Explorer needs up to ten seconds to make one, and one that isn't there yet disturbs nobody (27 December 2026: it came after its time was up, and was seen). When Kaidō ends or falls it lifts them all, and what a killed one left behind is found by its mark at
//! the next start.
use crate::safe::wide;
use std::{ptr::{null, null_mut}, sync::{atomic::{AtomicU32, Ordering::*}, Mutex, Once, OnceLock}, time::{Duration, Instant}};
use std::sync::mpsc::{channel, Sender};
use windows_sys::Win32::{Foundation::*, Graphics::Gdi::{RedrawWindow, RDW_ALLCHILDREN, RDW_ERASE, RDW_FRAME, RDW_INVALIDATE}, System::Threading::*, UI::{Accessibility::*, WindowsAndMessaging::*}};

struct Veil { e: isize, since: Instant, shown: Option<Instant>, /** Kaidō was asked to take it. */ asked: Option<Instant>, taken: Option<Instant> }
static OUT: Mutex<Vec<Veil>> = Mutex::new(Vec::new()); static THREAD: AtomicU32 = AtomicU32::new(0); static MET: OnceLock<fn(isize)> = OnceLock::new();
const LOOK: u32 = WM_APP + 1; const ANEW: u32 = WM_APP + 2;
/// So long a window may be out of sight: Kaidō doesn't answer; Explorer doesn't say which folder it is, or doesn't close; it is never shown at all.
pub const UNTAKEN: Duration = Duration::from_millis(1500); pub const UNSHOWN: Duration = Duration::from_secs(20); const SLOW: Duration = Duration::from_secs(6); const UNSAID: Duration = Duration::from_secs(12);
fn mark() -> Vec<u16> { wide("KaidoVeil") }
fn out() -> std::sync::MutexGuard<'static, Vec<Veil>> { OUT.lock().unwrap_or_else(|e| e.into_inner()) }

/// Only in a build for tests: when what happened to which window.
#[cfg(feature = "breaks")]
pub fn trace(e: isize, s: &str) { use std::io::Write; static T: OnceLock<Instant> = OnceLock::new(); let t = T.get_or_init(Instant::now); if let Ok(mut f) = std::fs::OpenOptions::new().append(true).create(true).open(crate::bin::home().join("trace.txt")) { let _ = f.write_all(format!("{} {e:x} {s}\n", t.elapsed().as_millis()).as_bytes()); } }
#[cfg(not(feature = "breaks"))]
pub fn trace(_: isize, _: &str) {}
/// Whether its time is up.
fn over(v: &Veil, now: Instant) -> bool { match (v.taken, v.asked, v.shown) { (Some(t), _, Some(s)) => now - t.max(s) > SLOW, (Some(t), ..) => now - t > UNSHOWN, (_, Some(t), _) => now - t > UNTAKEN, (.., Some(t)) => now - t > UNSAID, _ => now - v.since > UNSHOWN } }

/// Takes it out of sight. Never from the thread of the window: Explorer has to answer.
pub fn on(e: isize) { unsafe {
    let h = e as HWND; let s = GetWindowLongPtrW(h, GWL_EXSTYLE); let able = s & WS_EX_LAYERED as isize != 0; let ours = !GetPropW(h, mark().as_ptr()).is_null(); if s == 0 || able && !ours || out().iter().any(|v| v.e == e) { return; }
    trace(e, "out of sight"); if IsWindowVisible(h) != 0 { trace(e, if able { "WAS SEEN, prepared" } else { "WAS SEEN" }); }
    // Noted and marked first, so that it is lifted whatever happens next.
    out().push(Veil { e, since: Instant::now(), shown: None, asked: None, taken: None }); SetPropW(h, mark().as_ptr(), 1 as _);
    if !able { SetWindowLongPtrW(h, GWL_EXSTYLE, s | WS_EX_LAYERED as isize); } SetLayeredWindowAttributes(h, 0, 0, LWA_ALPHA);
    // That can wait for Explorer. If it was lifted meanwhile, nobody else would ever show it again.
    if !holds(e) { back(h); return; } let t = THREAD.load(Acquire); if t != 0 { PostThreadMessageW(t, LOOK, 0, 0); }
} }
thread_local! { /** Only the thread that is told of new windows has it. */ static HANDS: std::cell::RefCell<Option<Sender<(isize, Sender<()>)>>> = const { std::cell::RefCell::new(None) }; }
/// The same by a thread that waits for it. Every window of Explorer has a thread of its own, and one that is busy may not keep us from the next window.
pub fn soon(e: isize) {
    let (done, wait) = channel(); if HANDS.with(|t| t.borrow().as_ref().is_some_and(|t| t.send((e, done)).is_ok())) { let _ = wait.recv_timeout(Duration::from_millis(30)); } else { on(e); }
}
fn hands() { let (tell, told) = channel::<(isize, Sender<()>)>(); let told = std::sync::Arc::new(Mutex::new(told)); for _ in 0..8 { let told = told.clone(); std::thread::spawn(move || { unsafe { SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_HIGHEST); } loop { let next = told.lock().unwrap_or_else(|e| e.into_inner()).recv(); let Ok((e, done)) = next else { return }; on(e); let _ = done.send(()); } }); } HANDS.with(|t| *t.borrow_mut() = Some(tell)); }
/// One that Explorer keeps for later: it can be taken out of sight in one step from now on.
pub fn ready(e: isize) { unsafe {
    let h = e as HWND; let s = GetWindowLongPtrW(h, GWL_EXSTYLE); if s == 0 || s & WS_EX_LAYERED as isize != 0 || IsWindowVisible(h) != 0 { return; }
    SetPropW(h, mark().as_ptr(), 1 as _); SetWindowLongPtrW(h, GWL_EXSTYLE, s | WS_EX_LAYERED as isize); SetLayeredWindowAttributes(h, 0, 255, LWA_ALPHA);
} }
/// This one stays Explorer's. As soon as it is there it gets back what was changed.
pub fn leave(e: isize) { if unsafe { GetPropW(e as HWND, mark().as_ptr()) }.is_null() { return; } std::thread::spawn(move || { let t = Instant::now(); while t.elapsed() < SLOW { if unsafe { IsWindowVisible(e as HWND) } != 0 { if !out().iter().any(|v| v.e == e) { bare(e as HWND); } return; } std::thread::sleep(Duration::from_millis(50)); } }); }
/// Kaidō is asked now.
pub fn asked(e: isize) { if let Some(v) = out().iter_mut().find(|v| v.e == e) { v.asked = Some(Instant::now()); } }
/// Kaidō shows its folder, so it is about to close.
pub fn taken(e: isize) { if let Some(v) = out().iter_mut().find(|v| v.e == e) { v.taken = Some(Instant::now()); } }
/// Whether it is out of sight now.
pub fn holds(e: isize) -> bool { out().iter().any(|v| v.e == e) }
/// Everybody sees it again. Only one that was taken out of sight here.
pub fn lift(e: isize) { let n = { let mut o = out(); let n = o.len(); o.retain(|v| v.e != e); n - o.len() }; if n > 0 { trace(e, "lifted"); back(e as HWND); } }
/// One nobody has seen yet goes on waiting, ready.
fn back(h: HWND) { unsafe { if IsWindow(h) != 0 && IsWindowVisible(h) == 0 { SetLayeredWindowAttributes(h, 0, 255, LWA_ALPHA); if IsWindowVisible(h) == 0 { return; } } bare(h); } }
fn bare(h: HWND) { unsafe {
    if IsWindow(h) == 0 { return; } SetLayeredWindowAttributes(h, 0, 255, LWA_ALPHA); let s = GetWindowLongPtrW(h, GWL_EXSTYLE); SetWindowLongPtrW(h, GWL_EXSTYLE, s & !(WS_EX_LAYERED as isize)); RemovePropW(h, mark().as_ptr());
    RedrawWindow(h, null(), null_mut(), RDW_ERASE | RDW_INVALIDATE | RDW_FRAME | RDW_ALLCHILDREN);
} }
fn all() { let v: Vec<isize> = match OUT.try_lock() { Ok(mut o) => o.drain(..).map(|v| v.e).collect(), Err(_) => return }; for e in v { bare(e as HWND); } }
/// What a Kaidō that was killed left behind.
unsafe extern "system" fn left(h: HWND, m: LPARAM) -> i32 { unsafe { if !GetPropW(h, m as *const u16).is_null() { bare(h); } } 1 }

unsafe extern "system" fn front(_: HWINEVENTHOOK, how: u32, h: HWND, what: i32, _: i32, _: u32, _: u32) { if what == OBJID_WINDOW && !h.is_null() && how != EVENT_OBJECT_DESTROY && (how == EVENT_OBJECT_SHOW || unsafe { IsWindowVisible(h) } == 0) { if let Some(f) = MET.get() { f(h as isize); } } }
/// Windows that the desktop's own program makes or shows, what Win + E opens for example: also those that don't come to the front. Only that program,
/// and it is quiet while nobody opens anything.
unsafe fn made() -> HWINEVENTHOOK { unsafe { let mut p = 0; GetWindowThreadProcessId(GetShellWindow(), &mut p); if p == 0 { return null_mut(); } SetWinEventHook(EVENT_OBJECT_CREATE, EVENT_OBJECT_SHOW, null_mut(), Some(front), p, 0, WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS) } }
/// Explorer was started again: that is another program now.
pub fn anew() { let t = THREAD.load(Acquire); if t != 0 { unsafe { PostThreadMessageW(t, ANEW, 0, 0); } } }
/// Looks at those that are out of sight. True: there are some left.
fn look() -> bool {
    let now = Instant::now(); let mut o = out(); for v in o.iter_mut() { if unsafe { IsWindowVisible(v.e as HWND) } == 0 { v.shown = None; } else { v.shown.get_or_insert(now); } }
    let late: Vec<(isize, &str)> = o.iter().filter(|v| over(v, now)).map(|v| (v.e, match (v.taken, v.asked, v.shown) { (Some(_), _, Some(_)) => "TIME UP: taken, and it didn't close", (Some(_), ..) => "TIME UP: taken, never shown", (_, Some(_), _) => "TIME UP: Kaido didn't answer", (.., Some(_)) => "TIME UP: it doesn't say where it is", _ => "TIME UP: never shown" })).collect(); o.retain(|v| !late.iter().any(|l| l.0 == v.e) && unsafe { IsWindow(v.e as HWND) } != 0); let more = !o.is_empty(); drop(o); for (e, w) in late { trace(e, w); std::thread::spawn(move || back(e as HWND)); } more
}
/// `met` is told of each window that comes to the front before anybody has seen it.
pub fn begin(met: fn(isize)) {
    if THREAD.load(Acquire) != 0 { return; } let _ = MET.set(met); let m = mark(); unsafe { EnumWindows(Some(left), m.as_ptr() as LPARAM); }
    static FALL: Once = Once::new(); FALL.call_once(|| { let before = std::panic::take_hook(); std::panic::set_hook(Box::new(move |i| { all(); before(i); })); });
    let (tell, told) = std::sync::mpsc::channel(); std::thread::spawn(move || unsafe {
        let mut m = std::mem::zeroed(); PeekMessageW(&mut m, null_mut(), 0, 0, PM_NOREMOVE); THREAD.store(GetCurrentThreadId(), Release); let _ = tell.send(());
        // It sleeps nearly always, but when it is wanted a few thousandths of a second count.
        SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_HIGHEST); hands();
        let hook = SetWinEventHook(EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_FOREGROUND, null_mut(), Some(front), 0, 0, WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS); let mut new = made(); let mut timer = 0;
        while GetMessageW(&mut m, null_mut(), 0, 0) > 0 { match m.message { LOOK | WM_TIMER if m.hwnd.is_null() => { let more = look(); if more && timer == 0 { timer = SetTimer(null_mut(), 0, 40, None); } else if !more && timer != 0 { KillTimer(null_mut(), timer); timer = 0; } } ANEW if m.hwnd.is_null() => { if !new.is_null() { UnhookWinEvent(new); } new = made(); } _ => { DispatchMessageW(&m); } } }
        if !new.is_null() { UnhookWinEvent(new); } UnhookWinEvent(hook); all();
    }); let _ = told.recv_timeout(Duration::from_secs(2));
}
pub fn end() { let t = THREAD.swap(0, AcqRel); if t != 0 { unsafe { PostThreadMessageW(t, WM_QUIT, 0, 0); } } all(); }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn never_out_of_sight_for_long() {
        let t = Instant::now(); let at = |ms| t + Duration::from_millis(ms); let v = |shown: Option<u64>, asked: Option<u64>, taken: Option<u64>| Veil { e: 1, since: t, shown: shown.map(at), asked: asked.map(at), taken: taken.map(at) };
        for (v, last) in [(v(None, None, None), 20000), (v(Some(300), None, None), 12300), (v(Some(300), Some(400), None), 1900), (v(None, Some(100), None), 1600), (v(Some(300), Some(400), Some(500)), 6500), (v(None, Some(400), Some(500)), 20500), (v(Some(9000), Some(400), Some(500)), 15000)] { assert!(!over(&v, at(last - 50)) && over(&v, at(last + 50)), "{last}"); }
    }
}

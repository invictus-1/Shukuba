//! How the window comes: it fades in while it rises a little, and the stations of the road light up one after the other. It can be used from
//! the first moment, nothing waits for it. Whoever switched off animations in Windows doesn't get it.
//!
//! The pace comes from a thread that waits for the screen's own beat. How far it is follows from the clock alone, so a busy Kaidō skips steps
//! and is never late. That thread sets how clear the window is by itself: also if Kaidō hangs, the window doesn't stay half there.

use std::{sync::{atomic::{AtomicBool, AtomicU32, Ordering::*}, Mutex}, time::{Duration, Instant}};
use windows_sys::Win32::{Foundation::*, Graphics::{Dwm::DwmFlush, Gdi::InvalidateRect}, UI::{HiDpi::GetDpiForWindow, WindowsAndMessaging::*}};

/// One step, for the window's own thread.
pub const STEP: u32 = WM_APP + 23;
const FADE: f32 = 140.0; const RISE: f32 = 220.0; const ROAD: f32 = 480.0; const LOW: f32 = 14.0;

struct Coming { since: Instant, /** Where it belongs, and where it was put last. */ home: (i32, i32), put: i32, low: i32, /** Somebody else moved it: then it stays there. */ left: bool, /** Where to, if it was in the middle of a step of ours. */ to: Option<(i32, i32)> }
static NOW: Mutex<Option<Coming>> = Mutex::new(None);
static TURN: AtomicU32 = AtomicU32::new(0); static ASKED: AtomicBool = AtomicBool::new(false);

/// Fast at first, then gently to a stop.
fn ease(t: f32) -> f32 { 1.0 - (1.0 - t.clamp(0.0, 1.0)).powi(3) }
fn clear(ms: f32) -> u8 { (ease(ms / FADE) * 255.0).round() as u8 }
fn below(ms: f32, low: i32) -> i32 { ((1.0 - ease(ms / RISE)) * low as f32).round() as i32 }
/// How bright station `i` of `n` is, 0 to 1. `t`: how far the road is.
pub fn lit(t: f32, i: usize, n: usize) -> f32 { ease(reached(t, i, n)) }
fn reached(t: f32, i: usize, n: usize) -> f32 { let n = n.max(1) as f32; ((t * (n + 1.5) - i as f32) / 2.5).clamp(0.0, 1.0) }
/// The glow around the last one, how wide and how strong: it grows, and is gone at the end.
pub fn glow(t: f32, n: usize) -> (f32, f32) { let q = reached(t, n.max(1) - 1, n); (2.0 + 6.0 * q, (q * std::f32::consts::PI).sin().max(0.0)) }

fn wanted() -> bool { if crate::like::get(crate::like::K::Motion) == 1 { return false; } let mut on = 1i32; unsafe { SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, 0, &mut on as *mut _ as _, 0); } on != 0 }
unsafe fn at(h: HWND) -> (i32, i32) { unsafe { let mut r: RECT = std::mem::zeroed(); GetWindowRect(h, &mut r); (r.left, r.top) } }
unsafe fn put(h: HWND, x: i32, y: i32) { unsafe { SetWindowPos(h, std::ptr::null_mut(), x, y, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_NOOWNERZORDER); } }
/// Moves it on. False: it isn't on its way.
unsafe fn on(h: HWND, end: bool) -> bool { unsafe {
    let mut n = NOW.lock().unwrap_or_else(|e| e.into_inner()); let Some(c) = n.as_mut() else { return false }; let (x, home) = c.home; let was = (x, c.put);
    if !c.left && (at(h) != was || IsZoomed(h) != 0 || IsIconic(h) != 0) { c.left = true; }
    let y = home + if end { 0 } else { below(c.since.elapsed().as_secs_f32() * 1000.0, c.low) }; let go = !c.left && y != c.put; c.put = y; if end { *n = None; } drop(n);
    if go { put(h, x, y); let to = NOW.lock().unwrap_or_else(|e| e.into_inner()).as_mut().and_then(|c| c.to.take()); if let Some((x, y)) = to { put(h, x, y); } } true
} }
/// Windows is about to move it there. Whoever isn't us counts from now on: by the time the next step looks, a step of ours could have covered it.
pub fn moving(x: i32, y: i32) { if let Ok(mut n) = NOW.try_lock() { if let Some(c) = n.as_mut() { if (x, y) != (c.home.0, c.put) { c.left = true; c.to = Some((x, y)); } } } }

/// Right before it is painted and seen: out of sight, a little lower. False: it just appears.
pub fn ready(h: HWND) -> bool { unsafe {
    TURN.fetch_add(1, AcqRel); on(h, true); if !wanted() { if GetWindowLongPtrW(h, GWL_EXSTYLE) & WS_EX_LAYERED as isize != 0 { SetLayeredWindowAttributes(h, 0, 255, LWA_ALPHA); } return false; }
    // It stays a window of this kind afterwards: to change that back could show it empty for one picture.
    SetWindowLongPtrW(h, GWL_EXSTYLE, GetWindowLongPtrW(h, GWL_EXSTYLE) | WS_EX_LAYERED as isize); SetLayeredWindowAttributes(h, 0, 0, LWA_ALPHA);
    let low = (LOW * GetDpiForWindow(h) as f32 / 96.0) as i32; let home = at(h); let still = IsZoomed(h) != 0 || IsIconic(h) != 0; if !still { put(h, home.0, home.1 + low); }
    *NOW.lock().unwrap_or_else(|e| e.into_inner()) = Some(Coming { since: Instant::now(), home, put: home.1 + low, low, left: still, to: None }); true
} }
/// From here on it can be seen.
pub fn go(h: HWND) {
    let me = TURN.load(Acquire); let h = h as isize; let start = Instant::now(); if let Some(c) = NOW.lock().unwrap_or_else(|e| e.into_inner()).as_mut() { c.since = start; }
    let run = move || unsafe { let h = h as HWND; loop {
        let b = Instant::now(); if DwmFlush() != 0 || b.elapsed() < Duration::from_millis(1) { std::thread::sleep(Duration::from_millis(7)); }
        if TURN.load(Acquire) != me { return; } let ms = start.elapsed().as_secs_f32() * 1000.0; SetLayeredWindowAttributes(h, 0, clear(ms), LWA_ALPHA);
        if ms >= ROAD { PostMessageW(h, STEP, 1, me as isize); return; } if !ASKED.swap(true, AcqRel) { PostMessageW(h, STEP, 0, me as isize); }
    } };
    if std::thread::Builder::new().stack_size(64 << 10).spawn(run).is_err() { let h = h as HWND; unsafe { SetLayeredWindowAttributes(h, 0, 255, LWA_ALPHA); on(h, true); } }
}
/// `STEP` arrived.
pub fn step(h: HWND, end: bool, turn: u32) { ASKED.store(false, Release); if turn == TURN.load(Acquire) && unsafe { on(h, end) } && (end || !crate::access::listening()) { unsafe { InvalidateRect(h, std::ptr::null(), 0); } } }
/// How far the road is, 0 to 1. None: it lies there as always.
pub fn road() -> Option<f32> { NOW.lock().ok()?.as_ref().map(|c| (c.since.elapsed().as_secs_f32() * 1000.0 / ROAD).min(1.0)) }

#[cfg(test)]
#[test]
fn it_comes_and_ends_where_it_belongs() {
    assert_eq!((clear(0.0), clear(FADE), clear(9999.0)), (0, 255, 255)); assert_eq!((below(0.0, 14), below(RISE, 14), below(9999.0, 14)), (14, 0, 0));
    for i in 1..50 { let (a, b) = ((i - 1) as f32 * 10.0, i as f32 * 10.0); assert!(clear(b) >= clear(a) && below(b, 14) <= below(a, 14)); } assert!(clear(40.0) > 120, "to be seen at once");
    assert!(glow(0.0, 3).1 < 0.01 && glow(1.0, 3).1 < 0.01 && glow(0.72, 3).1 > 0.8);
    for n in 1..12 { for i in 0..n { assert_eq!(lit(1.0, i, n), 1.0, "{i} of {n}"); if i > 0 { assert_eq!(lit(0.0, i, n), 0.0); assert!(lit(0.5, i, n) <= lit(0.5, i - 1, n)); } } }
}

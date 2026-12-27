//! The small movements. The rule for all of them: what was asked for is on the screen and works at once, the movement only plays around it. None is waited for,
//! and each ends by the clock, however few pictures there was time for. One that draws ends at once if the PC can't keep up.
//!
//! - Opening: the window rises a little, only its place moves (`rise`).
//! - Closing: the menu is gone at once. A picture of it, which takes no clicks and no keys, fades away in its place (`Gone`).
//! - In the menu: the old picture turns into the new one where they differ, a new page comes out of the empty ground (`Soft`). The first picture already is mostly the new one.
use crate::{gfx::{Canvas, R}, log, now, per_ms, theme, wide};
use std::{cell::RefCell, ptr::{null, null_mut}, sync::{Mutex, atomic::{AtomicBool, AtomicI64, Ordering::SeqCst}}, time::{Duration, Instant}};
use windows_sys::Win32::{Foundation::*, Graphics::{Dwm::DwmFlush, Gdi::*}, System::LibraryLoader::GetModuleHandleW, UI::WindowsAndMessaging::*};

/// To the menu: time for the next picture.
pub const TICK: u32 = WM_APP + 11;
/// How long each lasts, in ms.
pub const RISE: f64 = 140.0; pub const GONE: f64 = 110.0; pub const PAGE: f64 = 150.0; pub const LIGHT: f64 = 100.0;
/// If the last picture is longer ago than this, the PC is busy.
pub const LATE: f64 = 45.0;
/// Fast at first, slower towards the end.
pub fn ease(t: f64) -> f64 { let t = 1.0 - t.clamp(0.0, 1.0); 1.0 - t * t * t }

// ---- the beat ----

static BEATS: Mutex<bool> = Mutex::new(false); static ASKED: AtomicBool = AtomicBool::new(false); static UNTIL: AtomicI64 = AtomicI64::new(0);
/// Says it is time once for each picture of the screen, as long as `moving` says so and never longer than a second. Never two at once in the menu's line of messages.
pub fn beat(h: HWND, moving: fn() -> bool) {
    UNTIL.store(now() + (per_ms() * 1000.0) as i64, SeqCst); let mut on = BEATS.lock().unwrap_or_else(|e| e.into_inner()); if *on { return; } *on = true; let h = h as isize;
    let r = std::thread::Builder::new().stack_size(64 << 10).spawn(move || { ASKED.store(false, SeqCst); loop {
        let t = Instant::now(); let ok = unsafe { DwmFlush() } >= 0; if !ok || t.elapsed() < Duration::from_millis(1) { std::thread::sleep(Duration::from_millis(7)); }
        { let mut on = BEATS.lock().unwrap_or_else(|e| e.into_inner()); if !moving() || now() > UNTIL.load(SeqCst) { *on = false; return; } }
        if !ASKED.swap(true, SeqCst) { unsafe { PostMessageW(h as HWND, TICK, 0, 0); } }
    } });
    if r.is_err() { *on = false; }
}
pub fn heard() { ASKED.store(false, SeqCst); }

// ---- the old picture becomes the new one ----

/// Where the two differ, both of them, and how far the new one still has to rise.
pub struct Soft { r: R, from: Vec<u32>, to: Vec<u32>, rise: i32 }
impl Soft {
    /// `was` is the whole old picture, the canvas holds the new one. None if nothing differs.
    pub fn new(cv: &mut Canvas, was: &[u32], rise: i32) -> Option<Soft> {
        let (w, h) = (cv.w as usize, cv.h as usize); let p = cv.pixels(); if was.len() != p.len() || p.is_empty() { return None; }
        let row = |y: usize| (&was[y * w..(y + 1) * w], &p[y * w..(y + 1) * w]); let differs = |y: &usize| { let (a, b) = row(*y); a != b };
        let top = (0..h).find(differs)?; let end = (0..h).rev().find(differs)? + 1; let (mut l, mut e) = (w, 0);
        for y in top..end { let (a, b) = row(y); if let Some(x) = a[..l].iter().zip(&b[..l]).position(|(a, b)| a != b) { l = x; } if let Some(x) = a[e..].iter().zip(&b[e..]).rposition(|(a, b)| a != b) { e += x + 1; } }
        let r = R::new(l as i32, top as i32, e.max(l + 1) as i32 - l as i32, (end - top) as i32); let cut = |v: &[u32]| { let mut o = Vec::with_capacity((r.w * r.h) as usize); for y in top..end { o.extend_from_slice(&v[y * w + l..y * w + l + r.w as usize]); } o };
        Some(Soft { r, from: cut(was), to: cut(p), rise })
    }
    /// From 0, the old one, to 1, exactly the new one. Says what was drawn.
    pub fn draw(&self, cv: &mut Canvas, t: f64) -> R {
        let (r, w, n) = (self.r, cv.w as usize, self.r.w as usize); let k = (t.clamp(0.0, 1.0) * 256.0).round() as u32; let lift = (self.rise as f64 * (1.0 - t.clamp(0.0, 1.0))).round() as i32; let p = cv.pixels();
        for y in 0..r.h { let (at, a) = (((r.y + y) as usize) * w + r.x as usize, y as usize * n); let b = if y >= lift { y - lift } else { y } as usize * n; let (from, to) = (&self.from[a..a + n], &self.to[b..b + n]); let line = &mut p[at..at + n]; if k == 256 { line.copy_from_slice(to); continue; }
            for ((o, a), b) in line.iter_mut().zip(from).zip(to) { let (x, z) = (256 - k, k); *o = ((a & 0xff00ff) * x + (b & 0xff00ff) * z) >> 8 & 0xff00ff | ((a >> 8 & 0xff) * x + (b >> 8 & 0xff) * z) & 0xff00 | ((a >> 24) * x + (b >> 24) * z) >> 8 << 24; } }
        r
    }
}

// ---- after closing ----

struct Ghost { h: HWND, dc: HDC, map: HBITMAP, old: HGDIOBJ, x: i32, y: i32, sink: i32, began: i64, n: i64 }
thread_local! { static GHOST: RefCell<Option<Ghost>> = const { RefCell::new(None) }; static WINDOW: RefCell<HWND> = const { RefCell::new(null_mut()) }; }
/// While one is there.
pub static GHOSTLY: AtomicBool = AtomicBool::new(false);
unsafe extern "system" fn nothing(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT { unsafe { DefWindowProcW(h, m, w, l) } }
/// The window for it, made once. It never comes to the front, and the mouse goes through it.
pub unsafe fn prepare() { unsafe {
    let me = GetModuleHandleW(null()); let class = wide(&crate::class().replacen("Noren-", "NorenGone-", 1)); let c = WNDCLASSW { lpfnWndProc: Some(nothing), hInstance: me, lpszClassName: class.as_ptr(), ..std::mem::zeroed() }; RegisterClassW(&c);
    let h = CreateWindowExW(WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW | WS_EX_TOPMOST, class.as_ptr(), null(), WS_POPUP, 0, 0, 1, 1, null_mut(), null_mut(), me, null()); WINDOW.with(|w| *w.borrow_mut() = h);
} }
/// How a point looks in that picture. Nothing blurs what lies behind it there, so where the menu was see-through it is only half as much.
fn fading(s: u32, bg: u32) -> u32 { let n = s >> 24; if n == 0 { return s | 0xff000000; } let (half, left) = (n / 2, n - n / 2); let f = |k: u32| ((s >> k & 255) + (bg >> k & 255) * half / 255).min(255 - left) << k; f(0) | f(8) | f(16) | (255 - left) << 24 }
/// Puts the picture of the menu where the menu is. True if it lies there now.
pub unsafe fn ghost(cv: &mut Canvas, at: &RECT) -> bool { unsafe {
    unghost(); let h = WINDOW.with(|w| *w.borrow()); let (w, hh) = (cv.w, cv.h); if h.is_null() || w <= 0 || hh <= 0 { return false; }
    let mut i: BITMAPINFO = std::mem::zeroed(); i.bmiHeader = BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: w, biHeight: -hh, biPlanes: 1, biBitCount: 32, ..std::mem::zeroed() };
    let dc = CreateCompatibleDC(null_mut()); let mut px: *mut std::ffi::c_void = null_mut(); let map = CreateDIBSection(dc, &i, DIB_RGB_COLORS, &mut px, null_mut(), 0); if map.is_null() || px.is_null() { DeleteDC(dc); return false; } let old = SelectObject(dc, map);
    let to = std::slice::from_raw_parts_mut(px as *mut u32, (w * hh) as usize); for (o, s) in to.iter_mut().zip(cv.pixels().iter()) { *o = fading(*s, theme::bg()); } corners(to, w, hh, 8.0 * cv.scale, theme::edge());
    let sink = cv.px(8.0); let g = Ghost { h, dc, map, old, x: at.left, y: at.top, sink, began: now(), n: 0 }; let ok = put(&g, 0.0, Some((w, hh)));
    if ok { SetWindowPos(h, HWND_TOPMOST, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW); } GHOST.with(|x| *x.borrow_mut() = Some(g)); GHOSTLY.store(true, SeqCst); if !ok { unghost(); } ok
} }
unsafe fn put(g: &Ghost, t: f64, size: Option<(i32, i32)>) -> bool { unsafe {
    let at = POINT { x: g.x, y: g.y + (g.sink as f64 * t).round() as i32 }; let f = BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, BlendFlags: 0, SourceConstantAlpha: ((1.0 - t) * 255.0).round() as u8, AlphaFormat: AC_SRC_ALPHA as u8 };
    match size { Some((w, h)) => UpdateLayeredWindow(g.h, null_mut(), &at, &SIZE { cx: w, cy: h }, g.dc, &POINT { x: 0, y: 0 }, 0, &f, ULW_ALPHA) != 0, None => UpdateLayeredWindow(g.h, null_mut(), &at, null(), null_mut(), null(), 0, &f, ULW_ALPHA) != 0 }
} }
/// Its next picture.
pub unsafe fn fade() { unsafe {
    let end = GHOST.with(|x| { let mut x = x.borrow_mut(); let Some(g) = x.as_mut() else { return false }; let n = now(); g.n += 1; let t = (n - g.began) as f64 / per_ms() / GONE; let end = t >= 1.0 || !put(g, ease(t), None); if end { log("gone", &[g.began, n, g.n]); } end }); if end { unghost(); }
} }
/// Takes it away at once.
pub unsafe fn unghost() { unsafe { GHOSTLY.store(false, SeqCst); if let Some(g) = GHOST.with(|x| x.borrow_mut().take()) { ShowWindow(g.h, SW_HIDE); /* Windows keeps the last picture of such a window: a tiny one takes no memory. */ let (p, f) = (POINT { x: 0, y: 0 }, BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, BlendFlags: 0, SourceConstantAlpha: 0, AlphaFormat: AC_SRC_ALPHA as u8 }); UpdateLayeredWindow(g.h, null_mut(), null(), &SIZE { cx: 1, cy: 1 }, g.dc, &p, 0, &f, ULW_ALPHA); SelectObject(g.dc, g.old); DeleteObject(g.map); DeleteDC(g.dc); } } }
/// Round corners and the thin line, which Windows draws around the real window. The colours are multiplied with how solid each point is.
fn corners(p: &mut [u32], w: i32, h: i32, rad: f32, edge: u32) {
    let line = 0xff000000 | edge; for x in 0..w { p[x as usize] = line; p[((h - 1) * w + x) as usize] = line; } for y in 0..h { p[(y * w) as usize] = line; p[(y * w + w - 1) as usize] = line; }
    let n = (rad.ceil() as i32).min(w / 2).min(h / 2); for y in 0..n { for x in 0..n { let d = ((rad - x as f32 - 0.5).powi(2) + (rad - y as f32 - 0.5).powi(2)).sqrt(); let solid = (rad - d + 0.5).clamp(0.0, 1.0); let rim = (d - rad + 1.5).clamp(0.0, 1.0);
        for at in [y * w + x, y * w + w - 1 - x, (h - 1 - y) * w + x, (h - 1 - y) * w + w - 1 - x] { let c = p[at as usize]; let whole = { let a = (c >> 24) as f32; a + (255.0 - a) * rim }; let m = |k: u32| { let (a, b) = ((c >> k & 255) as f32, (edge >> k & 255) as f32); (((a + (b - a) * rim) * solid) as u32) << k }; p[at as usize] = m(0) | m(8) | m(16) | ((solid * whole).ceil() as u32) << 24; } } }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn it_begins_with_the_old_picture_and_ends_with_the_new_one() {
        let mut cv = Canvas::new(1.0); cv.resize(200, 120); cv.clip = cv.full(); cv.fill(cv.full(), 0x101820); let was = cv.pixels().to_vec(); assert!(Soft::new(&mut cv, &was, 0).is_none(), "nothing differs");
        cv.fill(R::new(30, 40, 50, 20), 0xf0a040); let new = cv.pixels().to_vec(); let s = Soft::new(&mut cv, &was, 6).unwrap(); assert_eq!((s.r.x, s.r.y, s.r.w, s.r.h), (30, 40, 50, 20)); assert_eq!(s.from.len(), 1000);
        s.draw(&mut cv, 0.0); assert!(cv.pixels() == was); s.draw(&mut cv, 0.5); let mid = cv.pixels()[(50 * 200 + 50) as usize]; assert_eq!(mid, 0x805c30); s.draw(&mut cv, 1.0); assert!(cv.pixels() == new); assert!(Soft::new(&mut cv, &was[1..], 0).is_none(), "another size");
    }
    #[test]
    fn a_see_through_one_fades_too() { assert_eq!(fading(0x204060, 0x101820), 0xff204060); for n in [1u32, 40, 97, 200] { let c = n << 24 | 0x080c10; let o = fading(c, 0x101820); let a = o >> 24; assert!(a < 255 && a >= 255 - n && (0..3).all(|k| (o >> (8 * k) & 255) <= a)); } }
    #[test]
    fn corners_are_round_and_the_middle_is_whole() { let mut p = vec![0xff204060u32; 60 * 40]; corners(&mut p, 60, 40, 8.0, 0x808080); assert_eq!(p[0], 0); assert_eq!(p[59], 0); assert_eq!(p[39 * 60], 0); assert_eq!(p[20 * 60 + 30], 0xff204060); assert_eq!(p[30], 0xff808080); assert!(p.iter().all(|c| { let a = c >> 24; (0..3).all(|k| (c >> (8 * k) & 255) <= a) })); assert_eq!((ease(0.0), ease(1.0), ease(7.0)), (0.0, 1.0, 1.0)); }
}

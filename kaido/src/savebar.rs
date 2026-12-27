//! The bar under another program's "Save as" or "Open" window: the folders that are open in Kaidō. A click, and that window goes there.
//! A window of Kaidō's own that only lies beside the other one. Windows says which window comes to the front (`WINEVENT_OUTOFCONTEXT`),
//! so nothing of ours gets into the other program. It lives and dies with the key in `saveas.rs`: off until somebody switches it on.
use crate::{app, gfx::*, saveas::{self, How}, safe::wide, theme::*, words::tr};
use std::{cell::RefCell, ptr::{null, null_mut}, time::{Duration, Instant}};
use windows_sys::Win32::{Foundation::*, Graphics::{Dwm::*, Gdi::*}, System::LibraryLoader::GetModuleHandleW, UI::{Accessibility::*, HiDpi::*, Input::KeyboardAndMouse::*, WindowsAndMessaging::*}};

/// More than this wouldn't be found faster than in the window itself.
pub const MOST: usize = 6;
/// So long a window gets until it has its list of files.
const GROWS: Duration = Duration::from_secs(3);
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Went { Asked, Done, Stayed }
/// What it shows. Without a window, so that tests can draw it.
#[derive(Default)]
pub struct Bar { /** Whole paths, the one Kaidō shows first. */ pub to: Vec<String>, pub hot: Option<usize>, pub went: Option<(usize, Went)>, pub hits: Vec<R>, /** The button that leads to Kaidō itself. */ pub kaido: R, pub on_kaido: bool }
struct Here { h: HWND, cv: Canvas, bar: Bar, /** The window it belongs to, once that is one for files. */ top: isize, /** The one that came to the front, and since when. */ maybe: Option<(isize, Instant)>, seen: bool, at: R, hook: HWINEVENTHOOK, folders: fn() -> Vec<String>, pick: fn(String), choose: fn(isize) }
thread_local! { static HERE: RefCell<Option<Here>> = const { RefCell::new(None) }; }

/// The folders by name. Two of the same name say what they lie in.
fn names(v: &[String]) -> Vec<String> { let short = |p: &str| app::last(p).to_string(); v.iter().map(|p| { let n = short(p); if v.iter().filter(|o| short(o).to_lowercase() == n.to_lowercase()).count() < 2 { return n; } match p.trim_end_matches('\\').rsplit_once('\\') { Some((up, _)) => format!("{}\\{n}", short(up)), None => n } }).collect() }
/// Each folder once, in the order they came.
pub fn once(v: impl Iterator<Item = String>) -> Vec<String> { let mut o: Vec<String> = vec![]; for p in v { let same = |a: &String| a.trim_end_matches('\\').to_lowercase() == p.trim_end_matches('\\').to_lowercase(); if !p.is_empty() && !o.iter().any(same) { o.push(p); if o.len() == MOST { break; } } } o }

impl Bar {
    pub fn high(k: f32) -> i32 { (46.0 * k).round() as i32 }
    /// How wide it is with everything in it, but never wider than `most`.
    pub fn wide(&self, cv: &mut Canvas, most: i32) -> i32 { self.lay(cv, most).1 }
    /// The places of the folders. What has no room is left out, the last ones first.
    fn button(&self, cv: &mut Canvas) -> R { let k = cv.scale; let px = |v: f32| (v * k).round() as i32; let x = px(14.0) + cv.width(STRONG, "街道") + px(10.0); R::new(x, (Bar::high(k) - px(30.0)) / 2, cv.width(BODY, tr("Choose in Kaidō")) + px(28.0), px(30.0)) }
    fn lay(&self, cv: &mut Canvas, most: i32) -> (Vec<(R, String)>, i32) {
        let k = cv.scale; let px = |v: f32| (v * k).round() as i32; let h = Bar::high(k); let b = self.button(cv); let mut x = b.right() + px(12.0) + cv.width(BODY, tr("Go to||before the names of folders, on a bar under a “Save as” window")) + px(10.0); let mut v = vec![];
        for n in names(&self.to) { let w = (cv.width(BODY, &n) + px(44.0)).min(px(230.0)); if x + w > most - px(8.0) { let left = most - px(8.0) - x; if !v.is_empty() || left < px(70.0) { break; } v.push((R::new(x, (h - px(30.0)) / 2, left, px(30.0)), n)); x += left + px(6.0); break; } v.push((R::new(x, (h - px(30.0)) / 2, w, px(30.0)), n)); x += w + px(6.0); }
        if v.is_empty() { x = b.right() + px(6.0); } (v, x + px(2.0))
    }
    pub fn draw(&mut self, cv: &mut Canvas, w: i32) {
        let k = cv.scale; let px = |v: f32| (v * k).round() as i32; let h = Bar::high(k); let (v, _) = self.lay(cv, w); cv.resize(w, h); let all = cv.full(); cv.fill(all, above()); cv.boxed(all, 0.0, above(), edge(), 1.0); self.hits.clear();
        if let Some((_, Went::Stayed)) = self.went { cv.text_or_two(CAPTION, R::new(px(14.0), px(4.0), w - px(28.0), h - px(8.0)), h - px(8.0), bad(), 16.0, tr("The other window didn't take the folder. Nothing was saved.")); return; }
        let mut x = px(14.0); let a = cv.width(STRONG, "街道"); cv.text(STRONG, R::new(x, 0, a + 1, h), road(), "街道"); let b = self.button(cv); self.kaido = b; cv.boxed(b, 15.0, if self.on_kaido { lifted() } else { road() }, road(), 1.0); cv.text_c(BODY, b, if self.on_kaido { ink() } else { on_road() }, tr("Choose in Kaidō")); if v.is_empty() { return; } x = b.right() + px(12.0); let s = tr("Go to||before the names of folders, on a bar under a “Save as” window"); let a = cv.width(BODY, s); cv.text(BODY, R::new(x, 0, a + 1, h), muted(), s);
        for (i, (r, n)) in v.into_iter().enumerate() {
            let on = matches!(self.went, Some((j, Went::Done)) if i == j); let busy = matches!(self.went, Some((j, Went::Asked)) if i == j); let hot = self.hot == Some(i);
            cv.boxed(r, 15.0, if on { road() } else if busy || hot { chosen() } else { panel() }, if on || busy || hot { road() } else { line() }, 1.0); let c = if on { on_road() } else { road() }; let (fx, fy, u) = (r.x + px(12.0), r.y + (r.h - px(14.0)) / 2, |v: f32| (14.0 * k * v / 16.0).round() as i32);
            cv.round(R::new(fx + u(1.0), fy + u(2.0), u(7.0), u(6.0)), 1.5, c); cv.round(R::new(fx + u(1.0), fy + u(4.0), u(14.0), u(10.0)), 2.0, c); cv.text(BODY, R::new(r.x + px(32.0), r.y, r.w - px(40.0), r.h), if on { on_road() } else { ink() }, &n); self.hits.push(r);
        }
    }
}
/// Where it goes: right below the other window. Without room there above it, and otherwise into its title, beside the buttons for closing.
fn beside(top: R, work: R, w: i32, h: i32, k: f32) -> R {
    let px = |v: f32| (v * k).round() as i32; let gap = px(6.0); let x = top.x.min(work.right() - w).max(work.x);
    if top.bottom() + gap + h <= work.bottom() { return R::new(x, top.bottom() + gap, w, h); } if top.y - gap - h >= work.y { return R::new(x, top.y - gap - h, w, h); }
    R::new((top.right() - px(160.0) - w).max(work.x), top.y.max(work.y) + px(2.0), w, h)
}

/// `choose` shows Kaidō itself, to pick a folder there. `folders` says what is open in Kaidō, `pick` takes what was clicked.
pub fn begin(choose: fn(isize), folders: fn() -> Vec<String>, pick: fn(String)) { if HERE.with(|h| h.borrow().is_some()) { return; } unsafe {
    let me = GetModuleHandleW(null()); let class = wide("KaidoBar"); let c = WNDCLASSW { lpfnWndProc: Some(proc), hInstance: me, hCursor: LoadCursorW(null_mut(), IDC_HAND), lpszClassName: class.as_ptr(), ..std::mem::zeroed() }; RegisterClassW(&c);
    let h = CreateWindowExW(WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TOPMOST, class.as_ptr(), wide("Kaidō").as_ptr(), WS_POPUP, 0, 0, 10, 10, null_mut(), null_mut(), me, null()); if h.is_null() { return; }
    let round = DWMWCP_ROUND; DwmSetWindowAttribute(h, DWMWA_WINDOW_CORNER_PREFERENCE as u32, &round as *const _ as _, 4);
    let hook = SetWinEventHook(EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_FOREGROUND, null_mut(), Some(front), 0, 0, WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS);
    HERE.with(|x| *x.borrow_mut() = Some(Here { h, cv: Canvas::new(1.0), bar: Bar::default(), top: 0, maybe: None, seen: false, at: R::default(), hook, folders, pick, choose }));
} }
pub fn end() { if let Some(b) = HERE.with(|h| h.borrow_mut().take()) { unsafe { UnhookWinEvent(b.hook); DestroyWindow(b.h); } } }
/// What became of the folder that was asked for.
pub fn went(p: &str, how: How) { with(|b| if let Some((i, Went::Asked)) = b.bar.went { if b.bar.to.get(i).is_some_and(|t| t == p) { b.bar.went = Some((i, if how == How::Done { Went::Done } else { Went::Stayed })); unsafe { InvalidateRect(b.h, null(), 0); if how != How::Done { SetTimer(b.h, 2, 2500, None); } } } }); }
fn with<T>(f: impl FnOnce(&mut Here) -> T) -> Option<T> { HERE.with(|h| h.try_borrow_mut().ok().and_then(|mut h| h.as_mut().map(f))) }

unsafe extern "system" fn front(_: HWINEVENTHOOK, _: u32, h: HWND, _: i32, _: i32, _: u32, _: u32) { if h.is_null() || !saveas::dialog(h) { return; } with(|b| { b.maybe = Some((h as isize, Instant::now())); unsafe { SetTimer(b.h, 1, 30, None); } }); }
fn hide(b: &mut Here) { if b.seen { b.seen = false; unsafe { ShowWindow(b.h, SW_HIDE); } } b.top = 0; b.bar.went = None; b.bar.hot = None; b.bar.on_kaido = false; }
/// Thirty times a second, but only while such a window is in front.
fn follow(b: &mut Here, folders: impl Fn() -> Vec<String>) { unsafe {
    let now = GetForegroundWindow(); let k = |b: &mut Here| { hide(b); b.maybe = None; KillTimer(b.h, 1); };
    if b.top == 0 { let Some((m, since)) = b.maybe else { return k(b) }; if since.elapsed() > GROWS { return k(b); }
        // Said to be in front before it is, or before anybody can see it: that comes in a moment.
        if now as isize != m || IsWindowVisible(now) == 0 || !saveas::is_one(now) { return; } let to = folders(); b.top = m; b.bar = Bar { to, ..Bar::default() }; }
    // For a moment between two windows nobody is in front.
    if now.is_null() && IsWindow(b.top as HWND) != 0 { return; } let top = b.top as HWND; 
    // Straight on to another one: that gets its bar next.
    if now != top && b.maybe.is_some_and(|m| m.0 == now as isize) { return hide(b); } if now != top || IsWindowVisible(top) == 0 || IsIconic(top) != 0 { return k(b); }
    let mut r: RECT = std::mem::zeroed(); if DwmGetWindowAttribute(top, DWMWA_EXTENDED_FRAME_BOUNDS as u32, &mut r as *mut _ as _, 16) != 0 && GetWindowRect(top, &mut r) == 0 { return k(b); }
    let r = R::new(r.left, r.top, r.right - r.left, r.bottom - r.top); if b.seen && b.at == r { return; }
    let m = MonitorFromWindow(top, MONITOR_DEFAULTTONEAREST); let mut i: MONITORINFO = std::mem::zeroed(); i.cbSize = size_of::<MONITORINFO>() as u32; GetMonitorInfoW(m, &mut i); let (mut dx, mut dy) = (96, 96); GetDpiForMonitor(m, MDT_EFFECTIVE_DPI, &mut dx, &mut dy); let s = dx as f32 / 96.0; b.cv.set_scale(s);
    let work = R::new(i.rcWork.left, i.rcWork.top, i.rcWork.right - i.rcWork.left, i.rcWork.bottom - i.rcWork.top); let h = Bar::high(s); let w = b.bar.wide(&mut b.cv, r.w.max((420.0 * s) as i32).min(work.w)); let p = beside(r, work, w, h, s);
    SetWindowPos(b.h, HWND_TOPMOST, p.x, p.y, p.w, p.h, SWP_NOACTIVATE | SWP_SHOWWINDOW); if !b.seen || b.at.w != r.w { InvalidateRect(b.h, null(), 0); } b.seen = true; b.at = r;
} }
unsafe extern "system" fn proc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT { unsafe {
    let (x, y) = ((l & 0xffff) as i16 as i32, (l >> 16 & 0xffff) as i16 as i32);
    match m {
        WM_PAINT => { let mut p = std::mem::zeroed(); let dc = BeginPaint(h, &mut p); let mut r: RECT = std::mem::zeroed(); GetClientRect(h, &mut r); if r.right > 0 { with(|b| { b.bar.draw(&mut b.cv, r.right); BitBlt(dc, 0, 0, r.right, r.bottom, b.cv.dc, 0, 0, SRCCOPY); }); } EndPaint(h, &p); return 0; }
        WM_ERASEBKGND => return 1,
        // The other window stays in front, and its line for the name keeps the keyboard.
        WM_MOUSEACTIVATE => return MA_NOACTIVATE as LRESULT,
        WM_TIMER if w == 1 => { let f = with(|b| b.folders); if let Some(f) = f { with(|b| follow(b, f)); } return 0; }
        WM_TIMER => { KillTimer(h, w); with(|b| { b.bar.went = None; InvalidateRect(h, null(), 0); }); return 0; }
        WM_MOUSEMOVE => { TrackMouseEvent(&mut TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: h, dwHoverTime: 0 }); with(|b| { let i = b.bar.hits.iter().position(|r| r.has(x, y)); let on = b.bar.kaido.has(x, y); if b.bar.hot != i || b.bar.on_kaido != on { b.bar.hot = i; b.bar.on_kaido = on; InvalidateRect(h, null(), 0); } }); return 0; }
        0x02A3 => { with(|b| { b.bar.hot = None; b.bar.on_kaido = false; InvalidateRect(h, null(), 0); }); return 0; } // the mouse left
        WM_LBUTTONUP if with(|b| b.bar.kaido.has(x, y) && b.top != 0 && !matches!(b.bar.went, Some((_, Went::Asked)))) == Some(true) => { if let Some((f, t)) = with(|b| (b.choose, b.top)) { f(t); } return 0; }
        WM_LBUTTONUP => { let r = with(|b| { let i = b.bar.hits.iter().position(|r| r.has(x, y)).filter(|_| !matches!(b.bar.went, Some((_, Went::Asked))))?; b.bar.went = Some((i, Went::Asked)); InvalidateRect(h, null(), 0); Some((b.pick, b.bar.to[i].clone())) }); if let Some(Some((f, p))) = r { f(p); } return 0; }
        _ => {}
    }
    DefWindowProcW(h, m, w, l)
} }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn beside_the_other_window() {
        let work = R::new(0, 0, 1920, 1040); let at = |x, y, w, h| beside(R::new(x, y, w, h), work, 500, 46, 1.0); assert_eq!(at(300, 200, 900, 600), R::new(300, 806, 500, 46)); assert_eq!(at(300, 400, 900, 640), R::new(300, 348, 500, 46)); let r = at(0, 0, 1920, 1040); assert!(r.right() <= 1760 && r.y == 2);
        assert_eq!(at(-200, 200, 900, 600).x, 0); assert_eq!(at(1700, 200, 900, 600).right(), 1920); let r = beside(R::new(2000, 100, 800, 500), R::new(1920, 0, 2560, 1400), 700, 60, 1.25); assert_eq!((r.x, r.y), (2000, 608));
    }
    #[test]
    fn each_folder_once() {
        let v = once(["C:\\a\\Pictures", "", "c:\\A\\pictures\\", "D:\\b\\Pictures", "D:\\", "D:\\1", "D:\\2", "D:\\3", "D:\\4"].into_iter().map(String::from)); assert_eq!(v.len(), MOST); assert_eq!(names(&v)[..2], ["a\\Pictures", "b\\Pictures"]); assert_eq!(names(&v)[3], "1");
        let mut cv = Canvas::new(1.0); let mut b = Bar { to: v, ..Bar::default() }; for most in [420, 700, 2000] { let w = b.wide(&mut cv, most); assert!(w <= most, "{w} of {most}"); b.draw(&mut cv, w); assert!(!b.hits.is_empty() && b.hits.iter().all(|r| r.right() < w)); } assert_eq!(b.hits.len(), MOST);
    }
}

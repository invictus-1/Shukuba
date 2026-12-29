//! The setup's window: the curtain hangs over a lit room and parts while it is installed. Removing lets it fall again and puts out the light. The work itself is in `setup.rs`.
use crate::{access::{self, Node, Role, Tree}, cloth, gfx::*, setup::{self, Mode, Place, Stop}, theme::{self, *}, wide, words::tr};
use std::{cell::RefCell, path::PathBuf, ptr::{null, null_mut}, sync::mpsc::{channel, Receiver}, time::{Duration, Instant}};
use windows_sys::Win32::{Foundation::*, Graphics::{Dwm::*, Gdi::*}, System::LibraryLoader::GetModuleHandleW, UI::{HiDpi::*, Input::KeyboardAndMouse::*, WindowsAndMessaging::*}};

const W: f32 = 600.0; const H: f32 = 560.0; const HIGH: f32 = 196.0; const NAME: Font = Font { fam: Fam::Sans, px: 27.0, bold: true, italic: false };
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Act { Theme(usize), SignIn, Forget, Go, Open, Close }
#[derive(Clone, PartialEq, Debug)]
pub enum Stage { Ask, Going, Done { whole: bool }, Failed(Stop) }
pub struct Door { pub cv: Canvas, pub mode: Mode, pub stage: Stage, /** What is installed now. */ pub has: Option<String>, pub sign_in: bool, pub forget: bool, /** Another Start menu that runs. */ pub rival: Option<&'static str>, /** How far the curtain is open. */ pub way: f32, pub hits: Vec<(R, Act)>, pub hot: Option<Act>, pub ring: Option<usize>, /** Windows shows no movement. */ pub still: bool, done: Option<bool> }

impl Door {
    pub fn new(mode: Mode, has: Option<String>, sign_in: bool, rival: Option<&'static str>, still: bool) -> Door { Door { cv: Canvas::new(1.0), mode, stage: Stage::Ask, has, sign_in, forget: false, rival, way: if mode == Mode::Remove { 1.0 } else { 0.0 }, hits: vec![], hot: None, ring: None, still, done: None } }
    pub fn told(&mut self, r: Result<bool, Stop>) { match r { Err(e) => { self.stage = Stage::Failed(e); self.ring = None; } Ok(whole) => self.done = Some(whole) } }
    pub fn set_off(&mut self) { self.stage = Stage::Going; self.ring = None; self.hot = None; self.done = None; }
    /// `dt` seconds later. True while something moves.
    pub fn step(&mut self, dt: f32) -> bool {
        let to = match (self.mode, &self.stage) { (Mode::Install, Stage::Done { .. }) | (Mode::Remove, Stage::Ask | Stage::Failed(_)) => 1.0, (Mode::Install, Stage::Ask | Stage::Failed(_)) | (Mode::Remove, Stage::Done { .. }) => 0.0,
            // The last bit waits for the work.
            (Mode::Install, Stage::Going) => if self.done.is_some() { 1.0 } else { 0.8 }, (Mode::Remove, Stage::Going) => if self.done.is_some() { 0.0 } else { 0.2 } };
        if self.still { self.way = to; } else { let v = dt / 1.3; self.way = if self.way < to { (self.way + v).min(to) } else { (self.way - v).max(to) }; }
        if self.stage == Stage::Going && self.way == to { if let Some(whole) = self.done.take() { self.stage = Stage::Done { whole }; return true; } } self.way != to
    }
    pub fn tab(&mut self, other: bool) { let n = self.hits.len(); if n == 0 { return; } self.ring = Some(match self.ring { None => if other { n - 1 } else { 0 }, Some(i) => if other { (i + n - 1) % n } else { (i + 1) % n } }); }
    fn main(&self) -> Option<Act> { match self.stage { Stage::Ask | Stage::Failed(_) => Some(Act::Go), Stage::Done { .. } => Some(if self.mode == Mode::Install { Act::Open } else { Act::Close }), Stage::Going => None } }
    /// What Enter does.
    pub fn enter(&self) -> Option<Act> { self.ring.and_then(|i| self.hits.get(i)).map(|h| h.1).or_else(|| self.main()) }

    // ---- drawing ----

    fn hit(&mut self, r: R, a: Act) -> bool { self.hits.push((r, a)); let i = self.hits.len() - 1; if self.ring == Some(i) { let q = r.inset(-self.cv.px(3.0)); self.cv.ring(q, 11.0, ink(), 1.6); } self.hot == Some(a) }
    fn button(&mut self, r: R, s: &str, a: Act, strong: bool) { let hot = self.hit(r, a); let (f, e, t) = if strong { let c = if hot { mix(acc(), ink(), 40) } else { acc() }; (c, c, on()) } else { (if hot { tint() } else { btn() }, if hot { acc() } else { edge() }, ink()) }; self.cv.boxed(r, 9.0, f, e, 1.0); self.cv.fit_c(STRONG, r.inset(self.cv.px(6.0)), t, s); }
    fn tick(&mut self, l: &mut R, s: &str, on: bool, a: Act) { let sc = self.cv.scale; let px = move |v: f32| (v * sc).round() as i32; let (d, g) = (px(18.0), px(10.0)); let h = self.cv.words_h(BODY, l.w - d - g, 18.0, s).max(px(22.0)); let r = l.top(h); let gap = px(4.0); let hot = self.hit(r, a); let b = R::new(r.x, r.y + px(2.0), d, d); self.cv.boxed(b, 5.0, if on { acc() } else if hot { panel() } else { btn() }, if on { acc() } else { soft() }, 1.0); if on { let k = self.cv.scale; let c = theme::on(); for i in 0..=20 { let u = i as f32 / 20.0; let (x, y) = if u < 0.4 { (4.6 + 3.0 * u / 0.4, 9.2 + 3.2 * u / 0.4) } else { (7.6 + 6.0 * (u - 0.4) / 0.6, 12.4 - 6.8 * (u - 0.4) / 0.6) }; let w = px(2.0).max(2); self.cv.round(R::new(b.x + (x * k) as i32 - w / 2, b.y + (y * k) as i32 - w / 2, w, w), 1.0, c); } } self.cv.words(BODY, R::new(r.x + d + g, r.y + px(2.0), r.w - d - g, h), ink(), 18.0, s); l.top(gap); }
    fn say(&mut self, l: &mut R, f: Font, c: u32, high: f32, s: &str) { let h = self.cv.words_h(f, l.w, high, s); let r = l.top(h); self.cv.words(f, r, c, high, s); }
    /// The logo, in the colours that are chosen, and the title beside it.
    fn title(&mut self, l: &mut R, s: &str) { let (z, g) = (self.cv.px(40.0), self.cv.px(14.0)); let h = self.cv.words_h(NAME, l.w - z - g, 34.0, s); let r = l.top(h.max(z)); if let Some(p) = crate::logo::pic(z) { self.cv.picture(r.x, r.y, p.w, p.h, &p.px); } self.cv.words(NAME, R::new(r.x + z + g, r.y + (r.h - h) / 2, r.w - z - g, h), ink(), 34.0, s); }
    /// Two buttons beside each other, or one.
    fn go(&mut self, l: &mut R, a: &str, x: Act, b: Option<(&str, Act)>) { let (g, h) = (self.cv.px(10.0), self.cv.px(42.0)); let r = l.top(h); if let Some((s, y)) = b { let w = (self.cv.width(STRONG, s) + self.cv.px(34.0)).max(self.cv.px(120.0)); self.button(R::new(r.x, r.y, r.w - w - g, r.h), a, x, true); self.button(R::new(r.right() - w, r.y, w, r.h), s, y, false); } else { self.button(r, a, x, true); } }
    /// The words from `l` downwards. Returns where they end.
    fn inside(&mut self, mut l: R) -> i32 {
        let k = self.cv.scale; let px = move |v: f32| (v * k).round() as i32; let stage = self.stage.clone(); let close = (tr("Close"), Act::Close);
        match (self.mode, stage) {
            (Mode::Install, Stage::Ask | Stage::Going) => {
                self.title(&mut l, "Noren"); l.top(px(4.0)); self.say(&mut l, FIELD, soft(), 22.0, tr("A quick Start menu, for the Windows key and the Start button")); l.top(px(16.0));
                let t = l.top(px(20.0)); self.cv.text(CAP_STRONG, t, soft(), tr("Colours")); l.top(px(6.0)); let b = l.top(px(28.0)); for i in 0..ALL.len() { let (ground, letters, sign) = sample(i); let q = R::new(b.x + i as i32 * px(44.0), b.y, b.h, b.h); let hot = self.hit(q, Act::Theme(i)); self.cv.boxed(q, 14.0, ground, if i == index() { acc() } else if hot { ink() } else { mix(letters, ground, 110) }, if i == index() { 2.0 } else { 1.0 }); self.cv.round(q.inset(px(8.0)), 9.0, sign); } l.top(px(16.0));
                self.tick(&mut l, tr("Start with Windows"), self.sign_in, Act::SignIn); if let Some(n) = self.rival { l.top(px(8.0)); self.say(&mut l, BODY, bad(), 19.0, &crate::fill!("{n} is running too, and both want the Windows key. Let go of it there first.", n = n)); } l.top(px(14.0));
                let s = match &self.has { None => tr("Install").to_string(), Some(v) if v == setup::VERSION => tr("Install again").into(), Some(_) => crate::fill!("Update to {v}", v = setup::VERSION) }; if self.stage == Stage::Ask { self.go(&mut l, &s, Act::Go, Some(close)); } else { l.top(px(42.0)); } l.top(px(12.0)); self.say(&mut l, CAPTION, soft(), 17.0, &crate::fill!("Version {v}. Only for your Windows account, without an administrator. Nothing is downloaded.", v = setup::VERSION));
            }
            (Mode::Install, Stage::Done { whole }) => { self.title(&mut l, tr("Welcome in")); l.top(px(6.0)); self.say(&mut l, FIELD, soft(), 22.0, tr("Noren is installed. Press the Windows key.")); if let Some(n) = self.rival { l.top(px(10.0)); self.say(&mut l, BODY, bad(), 19.0, &crate::fill!("{n} is running too, and both want the Windows key. Let go of it there first.", n = n)); } if !whole { l.top(px(10.0)); self.say(&mut l, BODY, bad(), 19.0, tr("Windows refused the shortcut or the entry in its list of apps.")); } l.top(px(20.0)); self.go(&mut l, tr("Open Noren"), Act::Open, Some(close)); }
            (Mode::Remove, Stage::Ask | Stage::Going) => { self.title(&mut l, tr("Remove Noren?")); l.top(px(6.0)); self.say(&mut l, FIELD, soft(), 22.0, tr("The Windows key and the Start button open Windows' own menu again. Your programs and files stay as they are.")); l.top(px(18.0)); self.tick(&mut l, tr("Forget the pinned programs and the settings too"), self.forget, Act::Forget); l.top(px(16.0)); if self.stage == Stage::Ask { self.go(&mut l, tr("Remove"), Act::Go, Some((tr("Keep it"), Act::Close))); } }
            (Mode::Remove, Stage::Done { .. }) => { self.title(&mut l, tr("Goodbye")); l.top(px(6.0)); self.say(&mut l, FIELD, soft(), 22.0, tr("Noren is removed. The Windows key opens Windows' own menu again.")); l.top(px(20.0)); self.go(&mut l, tr("Close"), Act::Close, None); }
            (m, Stage::Failed(e)) => { self.title(&mut l, if m == Mode::Install { tr("Not installed") } else { tr("Not removed") }); l.top(px(6.0)); self.say(&mut l, FIELD, bad(), 22.0, &e.text()); l.top(px(20.0)); self.go(&mut l, tr("Try again"), Act::Go, Some(close)); }
        } l.y
    }
    pub fn draw(&mut self, w: i32, h: i32) {
        self.cv.resize(w, h); self.hits.clear(); if let Some(t) = &mut self.cv.told { t.clear(); } let all = self.cv.full(); self.cv.fill(all, bg()); let high = self.cv.px(HIGH);
        // Slow at both ends.
        let u = self.way * self.way * (3.0 - 2.0 * self.way); let top = R::new(0, 0, w, high); cloth::room(&mut self.cv, top, 0.35 + 0.65 * u); cloth::curtain(&mut self.cv, top, cloth::Hang { open: u, far: [18.0, 60.0, 102.0], slim: 0.42, letter: 46.0 });
        let (x, y) = (self.cv.px(36.0), high + self.cv.px(20.0)); let l = R::new(x, y, w - 2 * x, h - y); self.inside(l); if self.stage == Stage::Going { self.hits.clear(); }
    }
    /// For screen readers.
    pub fn describe(&self) -> Tree {
        let mut t = Tree::new(tr("Noren's setup"), self.cv.full()); let none = vec![]; let told = self.cv.told.as_ref().unwrap_or(&none); let mut said: Vec<&(R, String)> = vec![];
        for (i, (r, a)) in self.hits.iter().enumerate() {
            let on: Vec<&(R, String)> = told.iter().filter(|s| r.has(s.0.x + 1, s.0.y + s.0.h / 2)).collect(); let name = if let Act::Theme(i) = a { crate::fill!("Colours: {a}", a = tr(ALL[*i].name)) } else { on.iter().map(|s| s.1.as_str()).collect::<Vec<_>>().join(" ") }; said.extend(on);
            let mut n = Node::new(access::id(format!("{i} {a:?}")), match a { Act::SignIn | Act::Forget => Role::Switch, Act::Theme(_) => Role::Choice, _ => Role::Button }, name, *r); n.press = true; n.on = match a { Act::SignIn => Some(self.sign_in), Act::Forget => Some(self.forget), _ => None }; if let Act::Theme(i) = a { n.chosen = Some(*i == index()); } let at = t.add(0, n); if self.ring == Some(i) { t.focus = at; }
        }
        let mut words = vec![]; for s in told.iter().filter(|s| !said.iter().any(|o| std::ptr::eq(*o, *s))) { t.text(0, Role::Text, s.1.clone(), s.0); words.push(s.1.as_str()); } if self.stage != Stage::Ask { t.news = words.join(" "); } t
    }
    fn at(&self, id: u64) -> Option<usize> { self.hits.iter().enumerate().position(|(i, h)| access::id(format!("{i} {:?}", h.1)) == id) }
}

// ---- the window ----

struct Win { d: Door, place: Place, me: PathBuf, news: Option<Receiver<Result<bool, Stop>>>, /** The menu was asked to open: the window goes a moment later, so that the menu can come to the front first. */ leave: Option<Instant>, last: Instant }
thread_local! { static WIN: RefCell<Option<Win>> = const { RefCell::new(None) }; }
fn with<T>(f: impl FnOnce(&mut Win) -> T) -> Option<T> { WIN.with(|w| w.try_borrow_mut().ok().and_then(|mut w| w.as_mut().map(f))) }
impl Win {
    fn act(&mut self, h: HWND, a: Act) {
        match a {
            Act::Theme(i) => { theme::wear(i); crate::logo::on_window(h, self.d.cv.scale); } Act::SignIn => self.d.sign_in = !self.d.sign_in, Act::Forget => self.d.forget = !self.d.forget, Act::Open => if self.leave.is_none() { setup::open(&self.place); self.leave = Some(Instant::now() + Duration::from_millis(700)); }, Act::Close => unsafe { PostMessageW(h, WM_CLOSE, 0, 0); },
            Act::Go => { if self.news.is_some() { return; } self.d.set_off(); let (tx, rx) = channel(); self.news = Some(rx); let (p, me, mode, sign_in, forget) = (self.place.clone(), self.me.clone(), self.d.mode, self.d.sign_in, self.d.forget);
                std::thread::spawn(move || { let r = match mode { Mode::Install => setup::install(&p, &me, Some(sign_in)).map(|d| { setup::colours(&p.home); setup::begin(&p) && d.whole }), Mode::Remove => setup::remove(&p, forget).map(|()| true) }; let _ = tx.send(r); }); }
        }
    }
    fn step(&mut self) -> bool { let n = Instant::now(); let dt = n.duration_since(self.last).as_secs_f32().min(0.05); self.last = n; if let Some(r) = self.news.as_ref().and_then(|r| r.try_recv().ok()) { self.news = None; self.d.told(r); } self.d.step(dt) || self.d.stage == Stage::Going }
}
/// Opens the window and returns the exit code once it is closed.
pub fn show(mode: Mode, place: Place, me: PathBuf) -> i32 { unsafe {
    let inst = GetModuleHandleW(null()); let class = wide("NorenSetup"); let c = WNDCLASSW { lpfnWndProc: Some(proc), hInstance: inst, hCursor: LoadCursorW(null_mut(), IDC_ARROW), hIcon: LoadIconW(inst, 1 as _), lpszClassName: class.as_ptr(), ..std::mem::zeroed() }; RegisterClassW(&c); let mut p = POINT { x: 0, y: 0 }; GetCursorPos(&mut p);
    let m = MonitorFromPoint(p, MONITOR_DEFAULTTOPRIMARY); let mut i: MONITORINFO = std::mem::zeroed(); i.cbSize = size_of::<MONITORINFO>() as u32; GetMonitorInfoW(m, &mut i); let (mut dx, mut dy) = (96, 96); GetDpiForMonitor(m, MDT_EFFECTIVE_DPI, &mut dx, &mut dy); let k = (dx as f32 / 96.0).min((i.rcWork.bottom - i.rcWork.top) as f32 / H); let (w, h) = ((W * k) as i32, (H * k) as i32);
    let mut moves = 1i32; SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, 0, &mut moves as *mut _ as _, 0); let mut d = Door::new(mode, place.installed(), crate::door::is_listed() && !crate::early::held(), setup::rival(), moves == 0); d.cv.set_scale(k); WIN.with(|x| *x.borrow_mut() = Some(Win { d, place, me, news: None, leave: None, last: Instant::now() }));
    let h = CreateWindowExW(WS_EX_APPWINDOW, class.as_ptr(), wide(tr("Noren's setup")).as_ptr(), WS_POPUP | WS_SYSMENU | WS_MINIMIZEBOX, i.rcWork.left + (i.rcWork.right - i.rcWork.left - w) / 2, i.rcWork.top + (i.rcWork.bottom - i.rcWork.top - h) / 2, w, h, null_mut(), null_mut(), inst, null()); if h.is_null() { return 1; }
    let r = DWMWCP_ROUND; DwmSetWindowAttribute(h, DWMWA_WINDOW_CORNER_PREFERENCE as u32, &r as *const _ as _, 4); crate::logo::on_window(h, k); ShowWindow(h, SW_SHOW); SetForegroundWindow(h);
    // While something moves, one picture for each of the screen's. Otherwise only what somebody does brings a new one.
    let mut m: MSG = std::mem::zeroed(); loop {
        let mut quit = false; while PeekMessageW(&mut m, null_mut(), 0, 0, PM_REMOVE) != 0 { if m.message == WM_QUIT { quit = true; break; } TranslateMessage(&m); DispatchMessageW(&m); } if quit { break; }
        let (moves, leave) = with(|w| (w.step(), w.leave)).unwrap_or((false, None)); if leave.is_some_and(|t| Instant::now() >= t) { DestroyWindow(h); continue; } if moves { InvalidateRect(h, null(), 0); UpdateWindow(h); MsgWaitForMultipleObjects(0, null(), 0, 6, QS_ALLINPUT); DwmFlush(); } else { MsgWaitForMultipleObjects(0, null(), 0, if leave.is_some() { 50 } else { INFINITE }, QS_ALLINPUT); }
    }
    let Some(w) = WIN.with(|x| x.borrow_mut().take()) else { return 1 }; match w.d.stage { Stage::Done { .. } => 0, Stage::Failed(_) => 1, _ => 5 }
} }
const INFINITE: u32 = u32::MAX;
unsafe extern "system" fn proc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT { unsafe {
    let (x, y) = ((l & 0xffff) as i16 as i32, (l >> 16 & 0xffff) as i16 as i32); let over = |x, y| with(|s| s.d.hits.iter().rev().find(|t| t.0.has(x, y)).map(|t| t.1)).flatten(); let again = || { InvalidateRect(h, null(), 0); };
    match m {
        WM_PAINT => { let mut p = std::mem::zeroed(); let dc = BeginPaint(h, &mut p); let mut r: RECT = std::mem::zeroed(); GetClientRect(h, &mut r); with(|s| { if access::listening() && s.d.cv.told.is_none() { s.d.cv.told = Some(vec![]); } s.d.draw(r.right, r.bottom); BitBlt(dc, 0, 0, r.right, r.bottom, s.d.cv.dc, 0, 0, SRCCOPY); }); EndPaint(h, &p); access::drawn(|| with(|s| s.d.describe())); return 0; }
        WM_ERASEBKGND => return 1,
        // The picture moves the window, as a title would.
        WM_NCHITTEST => { let mut p = POINT { x, y }; ScreenToClient(h, &mut p); return if over(p.x, p.y).is_some() { HTCLIENT } else { HTCAPTION } as LRESULT; }
        WM_MOUSEMOVE => { TrackMouseEvent(&mut TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: h, dwHoverTime: 0 }); let a = over(x, y); if with(|s| std::mem::replace(&mut s.d.hot, a) != a) == Some(true) { again(); } return 0; }
        0x02A3 => { with(|s| s.d.hot = None); again(); return 0; } // the mouse left
        WM_LBUTTONUP => { if let Some(a) = over(x, y) { with(|s| { s.d.ring = None; s.act(h, a); }); again(); } return 0; }
        WM_NCLBUTTONDBLCLK => return 0,
        WM_KEYDOWN => { let first = l >> 30 & 1 == 0; match w as u16 { VK_TAB => { let b = GetKeyState(VK_SHIFT as i32) < 0; with(|s| s.d.tab(b)); } VK_RETURN | VK_SPACE if first => { with(|s| if w as u16 == VK_RETURN || s.d.ring.is_some() { if let Some(a) = s.d.enter() { s.act(h, a); } }); } VK_ESCAPE if first => { with(|s| s.act(h, Act::Close)); } _ => {} } again(); return 0; }
        WM_GETOBJECT => if let Some(r) = access::ask(h, w, l) { return r; },
        access::WM_ACCESS => { with(|s| match (w, s.d.at(l as u64)) { (access::PRESS | access::MORE, Some(i)) => { let a = s.d.hits[i].1; s.act(h, a); } (access::FOCUS, Some(i)) => s.d.ring = Some(i), _ => {} }); let mut r: RECT = std::mem::zeroed(); GetClientRect(h, &mut r); access::looked(h, with(|s| { if s.d.cv.told.is_none() { s.d.cv.told = Some(vec![]); } s.d.draw(r.right, r.bottom); s.d.describe() })); again(); return 0; }
        WM_SETFOCUS => { access::front(); return 0; }
        WM_DPICHANGED => { let r = &*(l as *const RECT); with(|s| s.d.cv.set_scale((r.bottom - r.top) as f32 / H)); SetWindowPos(h, null_mut(), r.left, r.top, r.right - r.left, r.bottom - r.top, SWP_NOZORDER | SWP_NOACTIVATE); again(); return 0; }
        // Half done is never a good moment to go.
        WM_CLOSE => { if with(|s| s.news.is_none() && s.d.stage != Stage::Going) == Some(true) { DestroyWindow(h); } return 0; }
        WM_DESTROY => { access::close(h); PostQuitMessage(0); return 0; }
        _ => {}
    }
    DefWindowProcW(h, m, w, l)
} }

#[cfg(test)]
mod tests {
    use super::*; use crate::words::{self, Lang};
    /// Every page in every language, and every text has its room.
    #[test]
    fn every_page() {
        let out = crate::home().join("shots"); std::fs::create_dir_all(&out).unwrap(); let mut short = vec![];
        for l in Lang::ALL { words::set(l); for (n, mode, has, stage, way, rival) in [("1 new", Mode::Install, None, Stage::Ask, 0.0, None), ("2 update", Mode::Install, Some("0.1.0"), Stage::Ask, 0.0, Some("Open-Shell")), ("3 way", Mode::Install, None, Stage::Going, 0.55, None), ("4 there", Mode::Install, None, Stage::Done { whole: true }, 1.0, None), ("5 refused", Mode::Install, None, Stage::Done { whole: false }, 1.0, Some("Open-Shell")), ("6 open", Mode::Install, None, Stage::Failed(Stop::Open), 0.0, None), ("7 link", Mode::Remove, None, Stage::Failed(Stop::Link), 1.0, None), ("7b newer", Mode::Install, None, Stage::Failed(Stop::Newer), 0.0, None), ("7c held", Mode::Remove, None, Stage::Failed(Stop::Held(32)), 1.0, None), ("8 remove", Mode::Remove, None, Stage::Ask, 1.0, None), ("9 gone", Mode::Remove, None, Stage::Done { whole: true }, 0.0, None)] {
            let mut d = Door::new(mode, has.map(String::from), false, rival, false); let going = stage == Stage::Going; d.stage = stage; d.way = way; d.cv.told = Some(vec![]); d.draw(W as i32, H as i32); d.cv.cut.clear(); d.draw(W as i32, H as i32); d.cv.png(&out.join(format!("{} {n}.png", l.tag()))); for (t, need, has) in d.cv.cut.drain(..) { short.push(format!("{} {n}: {t:?} needs {need} and has {has}", l.tag())); }
            for (r, a) in &d.hits { assert!(r.x >= 0 && r.right() <= W as i32 && r.bottom() <= H as i32 - 12, "{} {n}: {a:?} {r:?}", l.tag()); } for (r, s) in d.cv.told.as_ref().unwrap() { assert!(r.bottom() <= H as i32 - 8, "{} {n}: {s} {r:?}", l.tag()); } let t = d.describe(); let mut names = std::collections::HashSet::new(); for q in t.nodes.iter().skip(1).filter(|q| q.press) { assert!(!q.name.trim().is_empty(), "{n}: {q:?}"); assert!(names.insert(q.name.clone()), "{n}: two are called {}", q.name); } assert!(!t.nodes.iter().any(|q| q.name.contains('暖') && q.name.chars().count() == 1)); assert_eq!(d.hits.is_empty(), going);
        } } words::set(Lang::En); assert!(short.is_empty(), "{short:#?}");
    }
    /// The curtain parts whatever the work does, and waits for it.
    #[test]
    fn it_parts() {
        for (mode, after, still) in [(Mode::Install, 0, false), (Mode::Install, 400, false), (Mode::Remove, 0, false), (Mode::Install, 30, true)] { let mut d = Door::new(mode, None, false, None, still); d.set_off(); let mut n = 0; while d.stage == Stage::Going { if n == after { d.told(Ok(true)); } d.step(1.0 / 60.0); n += 1; assert!(n < 3000); } let s = n as f32 / 60.0; println!("{mode:?} {after}: {s:.1} s"); assert!(if still { s < 1.0 } else if after == 0 { (1.0..2.0).contains(&s) } else { s > 6.0 && s < 8.0 }, "{s}"); assert!(!d.step(0.1)); }
        let mut d = Door::new(Mode::Install, None, false, None, false); d.set_off(); for _ in 0..60 { d.step(1.0 / 60.0); } d.told(Err(Stop::Open)); for _ in 0..200 { d.step(1.0 / 60.0); } assert!(d.stage == Stage::Failed(Stop::Open) && d.way == 0.0); d.draw(600, 560); assert_eq!(d.enter(), Some(Act::Go)); d.tab(false); assert!(d.enter().is_some());
    }
}

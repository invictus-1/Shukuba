//! The setup's window: a card with the few questions there are, over the picture of `journey.rs`. The work itself is in `setup.rs`.
use crate::{access::{self, Node, Role, Tree}, gfx::*, journey::{self, Scene}, safe::wide, setup::{self, Kept, Mode, Place, Stop, Was}, theme::{self, *}, words::tr};
use std::{cell::RefCell, path::PathBuf, ptr::{null, null_mut}, sync::mpsc::{channel, Receiver}, time::{Duration, Instant}};
use windows_sys::Win32::{Foundation::*, Graphics::{Dwm::*, Gdi::*}, System::LibraryLoader::GetModuleHandleW, UI::{HiDpi::*, Input::KeyboardAndMouse::*, WindowsAndMessaging::*}};

const NAME: Font = Font { fam: Fam::Sans, px: 27.0, bold: true, italic: false }; const BOARD: Font = Font { fam: Fam::Sign, px: 19.0, bold: false, italic: false };
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Act { Theme(usize), Desktop, Forget, Go, Open, Close, Small, /** The picture itself, on the way. */ Hurry }
#[derive(Clone, PartialEq, Debug)]
pub enum Stage { Ask, Going, Done { whole: bool }, Failed(Stop) }
pub struct Door { pub cv: Canvas, pub mode: Mode, pub stage: Stage, /** What is installed now. */ pub has: Option<String>, pub desktop: bool, pub forget: bool, pub kept: Kept, pub scene: Scene, pub hits: Vec<(R, Act)>, pub hot: Option<Act>, pub ring: Option<usize>, /** How much of the card is there. */ pub card: f32, hurry: f32, /** Windows shows no movement. */ pub still: bool, done: Option<Result<bool, Stop>>, ended: Option<f32> }

impl Door {
    pub fn new(mode: Mode, has: Option<String>, desktop: bool, kept: Kept, still: bool, kind: u8) -> Door {
        let back = mode == Mode::Remove; Door { cv: Canvas::new(1.0), mode, stage: Stage::Ask, desktop: desktop || has.is_none(), has, forget: false, kept, scene: Scene { kind, t: 0.0, way: if back { 1.0 } else { 0.0 }, pace: 0.0, dawn: if back { 0.56 } else { 0.0 }, back, bag: road() }, hits: vec![], hot: None, ring: None, card: 1.0, hurry: 1.0, still, done: None, ended: None }
    }
    /// The work ended. The traveller still arrives, unless something went wrong.
    pub fn told(&mut self, r: Result<bool, Stop>) { if let Err(e) = &r { self.stage = Stage::Failed(e.clone()); self.ring = None; } else { self.done = Some(r); } }
    pub fn set_off(&mut self) { self.stage = Stage::Going; self.ring = None; self.hot = None; self.done = None; self.ended = None; self.hurry = 1.0; }
    /// `dt` seconds later.
    pub fn step(&mut self, dt: f32) {
        let s = &mut self.scene; s.bag = road(); if !self.still { s.t += dt; } let back = self.mode == Mode::Remove; let toward = |a: f32, b: f32, v: f32| a + (b - a) * (dt * v).min(1.0);
        let left = if back { s.way } else { 1.0 - s.way }; let going = self.stage == Stage::Going; let ready = self.done.is_some();
        // The last steps wait for the work.
        let want = if going && (ready || left > 0.12) { (left * 14.0).clamp(0.16, 1.0) } else { 0.0 }; s.pace = toward(s.pace, if left <= 0.0 { 0.0 } else { want }, 7.0);
        if going { let v = if self.still && ready { 1.0 } else { dt * s.pace * self.hurry / 6.6 }; s.way = if back { (s.way - v).max(0.0) } else { (s.way + v).min(1.0) }; }
        let there = if back { s.way <= 0.0 } else { s.way >= 1.0 }; let light = if back { 0.56 * s.way } else if there { 1.0 } else { 0.84 * s.way }; s.dawn = if self.still { light } else { toward(s.dawn, light, 1.6 * self.hurry) };
        if going && there && ready { let e = self.ended.get_or_insert(0.0); *e += dt * self.hurry; if *e > 0.9 || self.still { self.stage = Stage::Done { whole: self.done.take() == Some(Ok(true)) }; } }
        self.card = if self.still { (self.stage != Stage::Going) as u8 as f32 } else { let to = (self.stage != Stage::Going) as u8 as f32; if (self.card - to).abs() < 0.01 { to } else { toward(self.card, to, 6.5) } };
    }
    /// What Tab goes through.
    fn stops(&self) -> Vec<usize> { self.hits.iter().enumerate().filter(|h| h.1.1 != Act::Hurry).map(|h| h.0).collect() }
    pub fn tab(&mut self, other: bool) { let v = self.stops(); if v.is_empty() { return; } let at = self.ring.and_then(|r| v.iter().position(|i| *i == r)); let n = v.len(); self.ring = Some(v[match at { None => if other { n - 1 } else { 0 }, Some(i) => if other { (i + n - 1) % n } else { (i + 1) % n } }]); }
    fn main(&self) -> Option<Act> { match self.stage { Stage::Ask | Stage::Failed(_) => Some(Act::Go), Stage::Done { .. } => Some(if self.mode == Mode::Install { Act::Open } else { Act::Close }), Stage::Going => None } }
    /// What Enter does.
    pub fn enter(&self) -> Option<Act> { self.ring.and_then(|i| self.hits.get(i)).map(|h| h.1).or_else(|| self.main()) }

    // ---- drawing ----

    fn hit(&mut self, r: R, a: Act) -> bool { self.hits.push((r, a)); let i = self.hits.len() - 1; if self.ring == Some(i) { let q = r.inset(-self.cv.px(3.0)); self.cv.ring(q, 11.0, ink(), 1.6); } self.hot == Some(a) }
    fn button(&mut self, r: R, s: &str, a: Act, strong: bool) { let hot = self.hit(r, a); let (f, e, c) = if strong { (if hot { road_hot() } else { road() }, if hot { road_hot() } else { road() }, on_road()) } else { (if hot { lifted() } else { raised() }, if hot { rim() } else { line() }, ink()) }; self.cv.boxed(r, 9.0, f, e, 1.0); self.cv.text_c(STRONG, r, c, s); }
    fn tick(&mut self, l: &mut R, s: &str, on: bool, a: Act) { let sc = self.cv.scale; let px = move |v: f32| (v * sc).round() as i32; let (d, g) = (px(18.0), px(10.0)); let h = self.cv.words_h(BODY, l.w - d - g, 18.0, s).max(px(22.0)); let r = l.top(h); let gap = px(4.0); let hot = self.hit(r, a); let b = R::new(r.x, r.y + px(2.0), d, d); self.cv.boxed(b, 5.0, if on { road() } else if hot { lifted() } else { raised() }, if on { road() } else { rim() }, 1.0); if on { let k = self.cv.scale; let c = on_road(); for i in 0..=20 { let u = i as f32 / 20.0; let (x, y) = if u < 0.4 { (4.6 + 3.0 * u / 0.4, 9.2 + 3.2 * u / 0.4) } else { (7.6 + 6.0 * (u - 0.4) / 0.6, 12.4 - 6.8 * (u - 0.4) / 0.6) }; let w = px(2.0).max(2); self.cv.round(R::new(b.x + (x * k) as i32 - w / 2, b.y + (y * k) as i32 - w / 2, w, w), 1.0, c); } } self.cv.words(BODY, R::new(r.x + d + g, r.y + px(2.0), r.w - d - g, h), ink(), 18.0, s); l.top(gap); }
    fn say(&mut self, l: &mut R, f: Font, c: u32, high: f32, s: &str) { let h = self.cv.words_h(f, l.w, high, s); let r = l.top(h); self.cv.words(f, r, c, high, s); }
    /// The card's words, from `l` downwards. Returns where they end.
    fn inside(&mut self, mut l: R) -> i32 {
        let k = self.cv.scale; let px = move |v: f32| (v * k).round() as i32; let go = |d: &mut Door, l: &mut R, a: &str, x: Act, b: Option<(&str, Act)>| { let r = l.top(px(40.0)); if let Some((s, y)) = b { let w = (d.cv.width(STRONG, s) + px(30.0)).max(px(96.0)); d.button(R::new(r.x, r.y, r.w - w - px(10.0), r.h), a, x, true); d.button(R::new(r.right() - w, r.y, w, r.h), s, y, false); } else { d.button(r, a, x, true); } };
        let stage = self.stage.clone(); match (self.mode, stage) {
            (Mode::Install, Stage::Ask | Stage::Going) => {
                let mut t = l.top(px(38.0)); let s = px(36.0); crate::mark::draw(&mut self.cv, t.x, t.y + (t.h - s) / 2, s); t.lead(s + px(12.0)); let w = self.cv.text(SIGN, R::new(t.x, t.y, px(70.0), t.h), road(), "街道"); self.cv.text(NAME, R::new(t.x + w + px(12.0), t.y, t.w - w - px(12.0), t.h), ink(), "Kaidō"); l.top(px(8.0)); self.say(&mut l, BODY, muted(), 20.0, tr("Opens folders at once, deletes without waiting, finds every file")); l.top(px(18.0));
                let t = l.top(px(20.0)); self.cv.text(CAP_STRONG, t, muted(), tr("Colours")); l.top(px(6.0)); let b = l.top(px(26.0)); let step = b.w / ALL.len() as i32; for (i, t) in ALL.iter().enumerate() { let q = R::new(b.x + i as i32 * step, b.y, b.h, b.h); let hot = self.hit(q, Act::Theme(i)); self.cv.boxed(q, 13.0, t.bg, if i == index() { road() } else if hot { ink() } else { t.muted }, if i == index() { 2.0 } else { 1.0 }); self.cv.round(q.inset(px(8.0)), 9.0, t.road); } l.top(px(16.0));
                self.tick(&mut l, tr("A shortcut on the desktop"), self.desktop, Act::Desktop); l.top(px(14.0)); let s = match &self.has { None => tr("Install").to_string(), Some(v) if v == setup::VERSION => tr("Install again").into(), Some(_) => crate::fill!("Update to {v}", v = setup::VERSION) }; go(self, &mut l, &s, Act::Go, None); l.top(px(12.0)); self.say(&mut l, CAPTION, muted(), 17.0, &crate::fill!("Version {v}. Only for your Windows account, without an administrator. Nothing is downloaded, and nothing starts with Windows.", v = setup::VERSION));
            }
            (Mode::Install, Stage::Done { whole }) => { self.say(&mut l, NAME, ink(), 34.0, tr("You have arrived")); l.top(px(6.0)); self.say(&mut l, BODY, muted(), 20.0, tr("Kaidō is installed. It is in the Start menu.")); if !whole { l.top(px(8.0)); self.say(&mut l, BODY, bad(), 20.0, tr("Windows refused a shortcut or the entry in its list of apps.")); } l.top(px(18.0)); go(self, &mut l, tr("Open Kaidō"), Act::Open, Some((tr("Close"), Act::Close))); }
            (Mode::Remove, Stage::Ask | Stage::Going) => {
                self.say(&mut l, NAME, ink(), 34.0, tr("Remove Kaidō?")); l.top(px(6.0)); self.say(&mut l, BODY, muted(), 20.0, tr("All your files stay where they are. Folders open in Explorer again."));
                if self.kept.bin > 0 { l.top(px(12.0)); self.say(&mut l, BODY, ink(), 20.0, &crate::count!("{n} deleted things are still in Kaidō's bin. They stay there until you install Kaidō again. To put them back or delete them for good, open Kaidō first.", self.kept.bin)); } if self.kept.copies > 0 { l.top(px(12.0)); self.say(&mut l, BODY, ink(), 20.0, tr("A copy isn't finished yet. What is there of it stays, and so does the original.")); } if self.kept.going > 0 { l.top(px(12.0)); self.say(&mut l, BODY, ink(), 20.0, tr("Things you deleted for good are still being taken off the drive. What is left stays there. To finish that, open Kaidō first.")); }
                l.top(px(16.0)); self.tick(&mut l, tr("Forget the settings and the list of problems too"), self.forget, Act::Forget); l.top(px(14.0)); go(self, &mut l, tr("Remove"), Act::Go, Some((tr("Keep it"), Act::Close)));
            }
            (Mode::Remove, Stage::Done { .. }) => { self.say(&mut l, NAME, ink(), 34.0, tr("Safe travels")); l.top(px(6.0)); self.say(&mut l, BODY, muted(), 20.0, tr("Kaidō is removed. All your files are where they were.")); l.top(px(18.0)); go(self, &mut l, tr("Close"), Act::Close, None); }
            (m, Stage::Failed(e)) => { self.say(&mut l, NAME, ink(), 34.0, if m == Mode::Install { tr("Not installed") } else { tr("Not removed") }); l.top(px(6.0)); self.say(&mut l, BODY, bad(), 20.0, &e.text()); l.top(px(18.0)); go(self, &mut l, tr("Try again"), Act::Go, Some((tr("Close"), Act::Close))); }
        } l.y
    }
    pub fn draw(&mut self, w: i32, h: i32) {
        self.cv.resize(w, h); self.hits.clear(); if let Some(t) = &mut self.cv.told { t.clear(); } let k = self.cv.scale; let px = move |v: f32| (v * k).round() as i32; journey::paint(self.cv.pixels(), w, h, k, &self.scene);
        // The signs on the gate belong to the picture, nobody reads them out.
        let (x, y) = journey::board(&self.scene); if x > -30.0 && x < journey::W + 30.0 { let told = self.cv.told.take(); let c = if journey::on_paper(&self.scene) { /* carved into the seal */ 0xf7ecd9 } else { mix(0x1a1216, 0x2a1a14, self.scene.dawn) }; for (i, s) in ["街", "道"].iter().enumerate() { let r = R::new(px(x - 20.0), px(y - 17.0 + 30.0 * i as f32), px(40.0), px(31.0)); if r.x > 0 && r.right() < w { self.cv.text_c(BOARD, r, c, s); } } self.cv.told = told; }
        // The way as on Kaidō's sign: a ring, dots, and where it leads.
        if self.stage == Stage::Going { let a = ((1.0 - self.card) * 255.0) as u32; let r = R::new(px(330.0), px(500.0), px(200.0), px(24.0)); let keep = self.cv.grab(r); let y = r.y + r.h / 2; let paper = journey::on_paper(&self.scene); let (done, to_come, hole, hint) = if paper { (0xc8352b, 0x8b8f98, 0xf1e8d6, 0x4a4438) } else { (road(), 0x6a7590, 0x0a0f1c, 0xb9c2d6) }; for i in 0..8 { let u = i as f32 / 7.0; let x = r.x + px(10.0) + ((r.w - px(20.0)) as f32 * u) as i32; let on = self.scene.way + 0.001 >= u; let d = if i == 0 || i == 7 { px(12.0) } else { px(6.0) }; let q = R::new(x - d / 2, y - d / 2, d, d); self.cv.round(q, 9.0, if on { done } else { to_come }); if i == 0 { self.cv.round(q.inset(px(3.5)), 9.0, hole); } } self.cv.veil(&keep, a); let all = self.cv.full(); self.hits.push((all, Act::Hurry)); let s = tr("A click, and it goes faster"); let t = R::new(px(560.0), px(502.0), w - px(576.0), px(22.0)); let keep = self.cv.grab(t); self.cv.text_r(CAPTION, t, hint, s); self.cv.veil(&keep, if paper { a * 9 / 10 } else { a * 3 / 5 }); }
        if self.card > 0.0 && self.stage != Stage::Going || self.card > 0.03 {
            let (cx, cw, pad) = (px(40.0), px(330.0), px(24.0)); let whole = self.cv.grab(R::new(0, 0, cx + cw + px(40.0), h));
            // How high it is, is known once it was laid out. That is done out of sight first.
            let old = self.cv.clip(R::new(0, 0, 0, 0)); let told = self.cv.told.take(); let (ring, n) = (self.ring.take(), self.hits.len()); let high = self.inside(R::new(cx + pad, 0, cw - 2 * pad, px(2000.0))) + 2 * pad; self.hits.truncate(n); self.cv.unclip(old); self.cv.told = told; self.ring = ring;
            let r = R::new(cx, ((h - high) / 2 - px(8.0)).max(px(14.0)), cw, high); self.cv.shadow(r); let keep = self.cv.grab(r); self.cv.boxed(r, 16.0, bg(), edge(), 1.0); self.cv.veil(&keep, 232); self.inside(R::new(r.x + pad, r.y + pad, cw - 2 * pad, high)); if self.card < 1.0 { self.cv.veil(&whole, (self.card * 255.0) as u32); } if self.stage == Stage::Going { self.hits.truncate(n); } }
        // Small and close, in the corner.
        let pale = if journey::on_paper(&self.scene) || self.scene.kind != 4 && self.scene.dawn > 0.75 { 0x22303c } else { 0xc9d3e6 }; for (i, a) in [Act::Small, Act::Close].into_iter().enumerate() { if a == Act::Close && self.stage == Stage::Going { continue; } let r = R::new(w - px(46.0 * (2 - i) as f32), 0, px(46.0), px(36.0)); let hot = self.hit(r, a); if hot { self.cv.tint(r, if a == Act::Close { 0xd23b3b } else { 0xffffff }, if a == Act::Close { 220 } else { 40 }); } let c = if hot && a == Act::Close { 0xffffff } else { pale }; let (x, y, d) = (r.x + r.w / 2, r.y + r.h / 2, px(5.0)); if a == Act::Small { self.cv.fill(R::new(x - d, y, d * 2, px(1.0).max(1)), c); } else { let t = px(1.3).max(1); for i in 0..=d * 4 { let u = i as f32 / 2.0 - d as f32; for v in [u, -u] { self.cv.round(R::new(x + u as i32 - t / 2, y + v as i32 - t / 2, t.max(2), t.max(2)), 1.0, c); } } } }
    }
    fn name(&self, a: Act) -> Option<String> { Some(match a { Act::Theme(i) => crate::fill!("Colours: {a}", a = tr(ALL[i].name)), Act::Small => tr("Minimise").into(), Act::Close => tr("Close").into(), Act::Hurry => return None, _ => return None }) }
    /// For screen readers.
    pub fn describe(&self) -> Tree {
        let mut t = Tree::new(tr("Kaidō's setup"), self.cv.full()); let none = vec![]; let told = self.cv.told.as_ref().unwrap_or(&none); let id = |i: usize, a: Act| access::id(format!("{i} {a:?}")); let mut said: Vec<&(R, String)> = vec![];
        for (i, (r, a)) in self.hits.iter().enumerate() { if *a == Act::Hurry { continue; } let on: Vec<&(R, String)> = told.iter().filter(|s| r.has(s.0.x + 1, s.0.y + s.0.h / 2)).collect(); let own = on.iter().map(|s| s.1.as_str()).collect::<Vec<_>>().join(" "); said.extend(on); let mut n = Node::new(id(i, *a), match a { Act::Desktop | Act::Forget => Role::Switch, Act::Theme(_) => Role::Choice, _ => Role::Button }, if own.is_empty() || matches!(a, Act::Theme(_)) { self.name(*a).unwrap_or(own) } else { own }, *r); n.press = true; n.on = match a { Act::Desktop => Some(self.desktop), Act::Forget => Some(self.forget), _ => None }; if let Act::Theme(i) = a { n.chosen = Some(*i == index()); } let at = t.add(0, n); if self.ring == Some(i) { t.focus = at; } }
        let mut words = vec![]; for s in told.iter().filter(|s| !said.iter().any(|o| std::ptr::eq(*o, *s))) { t.text(0, Role::Text, s.1.clone(), s.0); words.push(s.1.as_str()); } if self.stage != Stage::Ask { t.news = words.join(" "); } t
    }
    fn at(&self, id: u64) -> Option<usize> { self.hits.iter().enumerate().position(|(i, h)| access::id(format!("{i} {:?}", h.1)) == id) }
}
fn mix(a: u32, b: u32, t: f32) -> u32 { blend(b, a, (t.clamp(0.0, 1.0) * 255.0) as u32) }

// ---- the window ----

struct Win { d: Door, place: Place, me: PathBuf, news: Option<Receiver<(Result<bool, Stop>, Was)>>, open: bool, /** How the older one was found. */ was: Was, last: Instant }
/// So large that all of it has room, on a small screen or a much enlarged one too. `r`: what the taskbar leaves.
fn fit(r: &RECT, k: f32) -> f32 { k.min((r.right - r.left) as f32 / journey::W).min((r.bottom - r.top) as f32 / journey::H).max(0.5) }
fn sized(k: f32) -> (i32, i32) { ((journey::W * k) as i32, (journey::H * k) as i32) }
thread_local! { static WIN: RefCell<Option<Win>> = const { RefCell::new(None) }; }
fn with<T>(f: impl FnOnce(&mut Win) -> T) -> Option<T> { WIN.with(|w| w.try_borrow_mut().ok().and_then(|mut w| w.as_mut().map(f))) }
impl Win {
    fn act(&mut self, h: HWND, a: Act) {
        match a {
            Act::Theme(i) => theme::try_on(i), Act::Desktop => self.d.desktop = !self.d.desktop, Act::Forget => self.d.forget = !self.d.forget, Act::Hurry => self.d.hurry = 5.0, Act::Small => unsafe { ShowWindow(h, SW_MINIMIZE); }, Act::Open => { self.open = true; unsafe { PostMessageW(h, WM_CLOSE, 0, 0); } } Act::Close => unsafe { PostMessageW(h, WM_CLOSE, 0, 0); },
            Act::Go => { if self.news.is_some() { return; } self.d.set_off(); let (tx, rx) = channel(); self.news = Some(rx); let (p, me, mode, desktop, forget, colours, kind) = (self.place.clone(), self.me.clone(), self.d.mode, self.d.desktop, self.d.forget, index(), self.d.scene.kind);
                std::thread::spawn(move || { let mut was = Was::Closed; let r = match mode { Mode::Install => setup::install(&p, &me, Some(desktop)).map(|d| { was = d.was; let _ = std::fs::create_dir_all(&p.home); theme::wear(colours); setup::showed(kind); d.whole }), Mode::Remove => setup::remove(&p, forget).map(|()| true) }; let _ = tx.send((r, was)); }); }
        }
    }
    fn step(&mut self) { let n = Instant::now(); let dt = n.duration_since(self.last).as_secs_f32().min(0.05); self.last = n; if let Some((r, was)) = self.news.as_ref().and_then(|r| r.try_recv().ok()) { self.news = None; self.was = was; self.d.told(r); } self.d.step(dt); }
}
/// Opens the window and returns the exit code once it is closed.
pub fn show(mode: Mode, place: Place, me: PathBuf) -> i32 { unsafe {
    let inst = GetModuleHandleW(null()); let class = wide("KaidoSetup"); let c = WNDCLASSW { lpfnWndProc: Some(proc), hInstance: inst, hCursor: LoadCursorW(null_mut(), IDC_ARROW), hIcon: LoadIconW(inst, 1 as _), lpszClassName: class.as_ptr(), ..std::mem::zeroed() }; RegisterClassW(&c); let mut p = POINT { x: 0, y: 0 }; GetCursorPos(&mut p);
    let m = MonitorFromPoint(p, MONITOR_DEFAULTTOPRIMARY); let mut i: MONITORINFO = std::mem::zeroed(); i.cbSize = size_of::<MONITORINFO>() as u32; GetMonitorInfoW(m, &mut i); let (mut dx, mut dy) = (96, 96); GetDpiForMonitor(m, MDT_EFFECTIVE_DPI, &mut dx, &mut dy); let k = fit(&i.rcWork, dx as f32 / 96.0); let (w, h) = sized(k);
    let mut move_ = 1i32; SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, 0, &mut move_ as *mut _ as _, 0); let mut d = Door::new(mode, place.installed(), place.on_desktop(), setup::kept(&place), move_ == 0, setup::turn(mode, place.picture(), crate::bin::now())); d.cv.set_scale(k); WIN.with(|x| *x.borrow_mut() = Some(Win { d, place: place.clone(), me, news: None, open: false, was: Was::Closed, last: Instant::now() }));
    let h = CreateWindowExW(WS_EX_APPWINDOW, class.as_ptr(), wide(tr("Kaidō's setup")).as_ptr(), WS_POPUP | WS_SYSMENU | WS_MINIMIZEBOX, i.rcWork.left + (i.rcWork.right - i.rcWork.left - w) / 2, i.rcWork.top + (i.rcWork.bottom - i.rcWork.top - h) / 2, w, h, null_mut(), null_mut(), inst, null()); if h.is_null() { return 1; }
    let r = DWMWCP_ROUND; DwmSetWindowAttribute(h, DWMWA_WINDOW_CORNER_PREFERENCE as u32, &r as *const _ as _, 4); let on = 1u32; DwmSetWindowAttribute(h, 20, &on as *const _ as _, 4); crate::mark::wear(h); ShowWindow(h, SW_SHOW); SetForegroundWindow(h);
    // One picture for each of the screen's, at most every 12 ms. Slower while nobody has set off or something else is in front, and none while it is small. Without movement only what somebody does brings a new one.
    let mut m: MSG = std::mem::zeroed(); let mut quit = false; while !quit { while PeekMessageW(&mut m, null_mut(), 0, 0, PM_REMOVE) != 0 { if m.message == WM_QUIT { quit = true; break; } TranslateMessage(&m); DispatchMessageW(&m); } if quit { break; }
        if IsIconic(h) != 0 { MsgWaitForMultipleObjects(0, null(), 0, 200, QS_ALLINPUT); with(|w| w.step()); continue; } let (calm, still) = with(|w| { w.step(); (w.d.stage != Stage::Going && w.d.card >= 1.0 && w.d.scene.pace < 0.01, w.d.still) }).unwrap_or((true, true)); crate::mark::wear(h); InvalidateRect(h, null(), 0); UpdateWindow(h); let rest = if !calm { 9 } else if still { 500 } else if GetForegroundWindow() == h { 40 } else { 160 }; let gone = with(|w| w.last.elapsed()).unwrap_or(Duration::ZERO).as_millis() as u32; if gone < rest { MsgWaitForMultipleObjects(0, null(), 0, rest - gone, QS_ALLINPUT); } if !calm { DwmFlush(); } }
    let w = WIN.with(|x| x.borrow_mut().take()); let Some(w) = w else { return 1 }; /* Who had Kaidō open or ready gets it back as it was, however the setup is closed. */ if w.open { setup::open(&place); } else { setup::again(&place, w.was); } match w.d.stage { Stage::Done { .. } => 0, Stage::Failed(_) => 1, _ => 5 }
} }
unsafe extern "system" fn proc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT { unsafe {
    let (x, y) = ((l & 0xffff) as i16 as i32, (l >> 16 & 0xffff) as i16 as i32); let over = |x, y| with(|s| s.d.hits.iter().rev().find(|t| t.0.has(x, y)).map(|t| t.1)).flatten();
    match m {
        WM_PAINT => { let mut p = std::mem::zeroed(); let dc = BeginPaint(h, &mut p); let mut r: RECT = std::mem::zeroed(); GetClientRect(h, &mut r); with(|s| { if access::listening() && s.d.cv.told.is_none() { s.d.cv.told = Some(vec![]); } s.d.draw(r.right, r.bottom); BitBlt(dc, 0, 0, r.right, r.bottom, s.d.cv.dc, 0, 0, SRCCOPY); }); EndPaint(h, &p); access::drawn(|| with(|s| s.d.describe())); return 0; }
        WM_ERASEBKGND => return 1,
        // The picture moves the window, as a title would.
        WM_NCHITTEST => { let mut p = POINT { x, y }; ScreenToClient(h, &mut p); return if over(p.x, p.y).is_some() { HTCLIENT } else { HTCAPTION } as LRESULT; }
        WM_MOUSEMOVE => { TrackMouseEvent(&mut TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: h, dwHoverTime: 0 }); let a = over(x, y); with(|s| s.d.hot = a); return 0; }
        0x02A3 => { with(|s| s.d.hot = None); return 0; } // the mouse left
        WM_LBUTTONUP => { if let Some(a) = over(x, y) { with(|s| { s.d.ring = None; s.act(h, a); }); } return 0; }
        WM_NCLBUTTONDBLCLK => return 0,
        WM_KEYDOWN => { let again = l >> 30 & 1 == 1; match w as u16 { VK_TAB => { let b = GetKeyState(VK_SHIFT as i32) < 0; with(|s| s.d.tab(b)); } VK_RETURN | VK_SPACE if !again => { with(|s| if w as u16 == VK_RETURN || s.d.ring.is_some() { if let Some(a) = s.d.enter() { s.act(h, a); } }); } VK_ESCAPE if !again => { with(|s| s.act(h, if s.d.stage == Stage::Going { Act::Hurry } else { Act::Close })); } _ => {} } return 0; }
        WM_GETOBJECT => if let Some(r) = access::ask(h, w, l) { return r; },
        access::WM_ACCESS => { with(|s| match (w, s.d.at(l as u64)) { (access::PRESS | access::MORE, Some(i)) => { let a = s.d.hits[i].1; s.act(h, a); } (access::FOCUS, Some(i)) => s.d.ring = Some(i), _ => {} }); let mut r: RECT = std::mem::zeroed(); GetClientRect(h, &mut r); access::looked(with(|s| { if s.d.cv.told.is_none() { s.d.cv.told = Some(vec![]); } s.d.draw(r.right, r.bottom); s.d.describe() })); return 0; }
        WM_SETFOCUS => { access::front(); return 0; }
        WM_DPICHANGED => { let r = &*(l as *const RECT); let mut i: MONITORINFO = std::mem::zeroed(); i.cbSize = size_of::<MONITORINFO>() as u32; let k = (w & 0xffff) as f32 / 96.0; let k = if GetMonitorInfoW(MonitorFromRect(r, MONITOR_DEFAULTTONEAREST), &mut i) != 0 { fit(&i.rcWork, k) } else { k }; let (a, b) = sized(k); with(|s| s.d.cv.set_scale(k)); SetWindowPos(h, null_mut(), r.left, r.top, a, b, SWP_NOZORDER | SWP_NOACTIVATE); return 0; }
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
    /// Never larger than what the screen has left: 1366 x 768 enlarged to 150 %, and an ordinary one.
    #[test]
    fn fits_the_screen() {
        let r = |w, h| RECT { left: 0, top: 0, right: w, bottom: h }; for (w, h, k) in [(1366, 720, 1.5), (1920, 1032, 2.5), (800, 552, 1.0), (1024, 720, 1.25)] { let (a, b) = sized(fit(&r(w, h), k)); assert!(a <= w && b <= h && (a > w - 3 || b > h - 3), "{w} {h}: {a} {b}"); } assert_eq!(fit(&r(1920, 1032), 1.5), 1.5);
    }
    /// Every card in every language, and every text has its room.
    #[test]
    fn every_card() {
        let out = crate::bin::home().join("shots"); std::fs::create_dir_all(&out).unwrap(); let mut short = vec![]; theme::try_on(0);
        for l in Lang::ALL { words::set(l); for (n, mode, has, stage, way, dawn, kept) in [("1 new", Mode::Install, None, Stage::Ask, 0.0, 0.0, Kept::default()), ("2 update", Mode::Install, Some("0.1.0"), Stage::Ask, 0.0, 0.0, Kept::default()), ("3 way", Mode::Install, None, Stage::Going, 0.55, 0.45, Kept::default()), ("4 there", Mode::Install, None, Stage::Done { whole: true }, 1.0, 1.0, Kept::default()), ("5 refused", Mode::Install, None, Stage::Done { whole: false }, 1.0, 1.0, Kept::default()), ("6 open", Mode::Install, None, Stage::Failed(Stop::Open), 0.3, 0.2, Kept::default()), ("7 link", Mode::Remove, None, Stage::Failed(Stop::Link), 0.3, 0.2, Kept::default()), ("8 remove", Mode::Remove, None, Stage::Ask, 1.0, 0.56, Kept { bin: 214, copies: 1, going: 0 }), ("8b going", Mode::Remove, None, Stage::Ask, 1.0, 0.56, Kept { bin: 0, copies: 0, going: 2 }), ("7b held", Mode::Remove, None, Stage::Failed(Stop::Held(32)), 0.6, 0.4, Kept::default()), ("9 gone", Mode::Remove, None, Stage::Done { whole: true }, 0.0, 0.0, Kept::default())] {
            let mut d = Door::new(mode, has.map(String::from), true, kept, false, 0); d.card = if stage == Stage::Going { 0.0 } else { 1.0 }; d.stage = stage; d.scene.way = way; d.scene.dawn = dawn; d.scene.t = 4.0; d.cv.told = Some(vec![]); d.draw(860, 540); d.cv.cut.clear(); d.draw(860, 540); d.cv.png(&out.join(format!("{} {n}.png", l.tag()))); for (t, need, has) in d.cv.cut.drain(..) { short.push(format!("{} {n}: {t:?} needs {need} and has {has}", l.tag())); }
            for (r, a) in &d.hits { assert!(r.x >= 0 && r.y >= 0 && r.right() <= 860 && r.bottom() <= 540, "{} {n}: {a:?} {r:?}", l.tag()); } let t = d.describe(); let mut names = std::collections::HashSet::new(); for q in t.nodes.iter().skip(1).filter(|q| q.press) { assert!(!q.name.trim().is_empty(), "{n}: {q:?}"); if q.name != tr("Close") { assert!(names.insert(q.name.clone()), "{n}: two are called {}", q.name); } }
        } } words::set(Lang::En); assert!(short.is_empty(), "{short:#?}");
    }
    /// Every picture with what stands on it, on the way and at the end.
    #[test]
    fn every_picture() {
        let out = crate::bin::home().join("shots"); std::fs::create_dir_all(&out).unwrap(); theme::try_on(0);
        for kind in 0..journey::KINDS { for (n, mode, stage, way, dawn) in [("1 ask", Mode::Install, Stage::Ask, 0.0, 0.0), ("2 begin", Mode::Install, Stage::Going, 0.14, 0.12), ("3 half", Mode::Install, Stage::Going, 0.55, 0.46), ("4 near", Mode::Install, Stage::Going, 0.93, 0.8), ("5 there", Mode::Install, Stage::Done { whole: true }, 1.0, 1.0), ("6 remove", Mode::Remove, Stage::Ask, 1.0, 0.56), ("7 back", Mode::Remove, Stage::Going, 0.4, 0.22), ("8 gone", Mode::Remove, Stage::Done { whole: true }, 0.0, 0.0)] {
            let mut d = Door::new(mode, None, true, Kept::default(), false, kind); d.card = if stage == Stage::Going { 0.0 } else { 1.0 }; d.stage = stage; d.scene.way = way; d.scene.dawn = dawn; d.scene.t = 4.0; d.scene.pace = 0.6; d.cv.set_scale(1.5); d.draw(1290, 810); d.cv.png(&out.join(format!("{kind} {n}.png"))); } }
    }
    /// From the button to the gate, whatever the work does.
    #[test]
    fn it_arrives() {
        for (mode, after, still) in [(Mode::Install, 0, false), (Mode::Install, 900, false), (Mode::Remove, 0, false), (Mode::Install, 30, true)] { let mut d = Door::new(mode, None, true, Kept::default(), still, 3); d.set_off(); let mut n = 0; while d.stage == Stage::Going { if n == after { d.told(Ok(true)); } if n < after { assert!((0.05..0.95).contains(&if mode == Mode::Install { 1.0 - d.scene.way } else { d.scene.way }) || d.scene.way < 0.95, "it waits for the work"); } d.step(1.0 / 60.0); n += 1; assert!(n < 3000); } let s = n as f32 / 60.0; println!("{mode:?} {after}: {s:.1} s"); if still { assert!(s < 1.0); } else if after == 0 { assert!((5.0..11.0).contains(&s), "{s}"); } for _ in 0..200 { d.step(1.0 / 60.0); } assert_eq!(d.card, 1.0); }
        let mut d = Door::new(Mode::Install, None, true, Kept::default(), false, 1); d.set_off(); for _ in 0..60 { d.step(1.0 / 60.0); } d.told(Err(Stop::Open)); for _ in 0..90 { d.step(1.0 / 60.0); } assert!(d.stage == Stage::Failed(Stop::Open) && d.card == 1.0 && d.scene.pace < 0.01); d.draw(860, 540); assert_eq!(d.enter(), Some(Act::Go)); d.tab(false); assert!(d.enter().is_some());
    }
}

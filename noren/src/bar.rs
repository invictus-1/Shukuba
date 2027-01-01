//! Our own taskbar, in a program of its own beside Explorer. Nothing of it runs inside Explorer and no setting of Windows is changed: Windows' own taskbar is only
//! hidden, and its room stays free for ours.
//!
//! **Nobody may ever sit there without a taskbar.** `--bar` is the watcher: it starts the bar and brings Windows' own back however the bar ends. If the watcher
//! goes, the bar does it and ends. If both are ended by force, Noren's doorman does it (`rescue`). After a restart Windows' own is there by itself.
use crate::{access::{self, Node, Role, Tree}, apps::{self, App, How, Pic}, button, cloth, door, gfx::{Canvas, Fam, Font, R}, home, hook, launch, music, now, weather, paper::{self, Paper}, peek::{self, Card, Peek}, problems::{self, Detail}, problem_list::Problem, signs::{self, Do, Ears, Hand, Net, Sign}, theme as c, tongue::{self, Tongue}, who::{self, Who}, pages::{self, PAGES}, wide, words::{self, tr}};
use std::{cell::RefCell, collections::{HashMap, HashSet}, path::Path, ptr::{null, null_mut}, sync::{atomic::{AtomicBool, AtomicUsize, AtomicU64, Ordering::*}, Arc, Mutex}, time::{Duration, Instant, SystemTime}};
use windows_sys::Win32::{Foundation::*, Globalization::*, Graphics::{Dwm::*, Gdi::*}, System::{LibraryLoader::GetModuleHandleW, Threading::*}, UI::{Accessibility::*, Controls::MARGINS, HiDpi::*, Input::KeyboardAndMouse::*, WindowsAndMessaging::*}};

pub const FLAG: &str = "--bar"; pub const RUN: &str = "--bar-run";
/// How high an island is, how far apart its icons stand, and how large they are. In points.
const HIGH: f32 = 44.0; const STEP: f32 = 46.0; const FACE: f32 = 28.0; const PAD: f32 = 6.0; /** The rod's look: as high as the room Windows keeps free, and the rod itself. */ const ROOM: f32 = 48.0; const WOOD: f32 = 5.0;
/// A program carried over from the menu: first what it is, by WM_COPYDATA, then where the mouse is, that it left, or that it was put down.
pub const GUEST: usize = 0x4e6f; pub const HELD: u32 = WM_APP + 30; pub const GONE: usize = 0; pub const OVER_IT: usize = 1; pub const PUT: usize = 2;
const NEWS: u32 = WM_APP + 1; /** Somebody wants Windows' own back. */ const LEAVE: u32 = WM_APP + 2; /** Signs, sound, network or progress changed. */ const SIGNS: u32 = WM_APP + 3; /** The watcher asks whether it still works. Answering alone isn't enough: one that goes in circles does that too. */ const BEAT: u32 = WM_APP + 4; /** Windows says that icons are others now. */ const FACES: u32 = WM_APP + 9; const REFACE: usize = 21; const RENAMED: usize = 22; /** Some windows may wear another picture now. */ const CLOTHED: usize = 23; static DRESSED: Mutex<Vec<isize>> = Mutex::new(vec![]); /** Whose picture comes from their window, not from their file. */ static WORN: Mutex<Vec<String>> = Mutex::new(vec![]); static NAMED: AtomicBool = AtomicBool::new(false); const TICK: usize = 1; /** Whether the mouse is at the lower edge, while the bar is away under a maximised window. */ const EDGE: usize = 25; /** A moment after signs changed. */ const SIGNED: usize = 24; /** The pinned ones came later. */ const PINS: u32 = WM_APP + 10; static LATER: Mutex<Option<Vec<(String, App)>>> = Mutex::new(None); /** Not there yet: until then the list isn't written. */ static WAITS: AtomicBool = AtomicBool::new(false); /** The mouse rested; is it still there? */ const REST: usize = 2; const AWAY: usize = 3; const RESTED: u32 = 350; /** A cloth comes down, for so many milliseconds. */ const FALL: usize = 4; /** So long the pictures stay when the mouse left and comes no nearer to them; and so long it may stop on another icon on its way there. */ const STAYS: f64 = 350.0; const PAUSE: u32 = 200; /** Nothing is in front. Still? */ const LOST: usize = 6; const SECOND: usize = 7; /** The desktop's picture changed: a moment later Windows has its copy ready. */ const HUNG: usize = 8; /** The glass is worked out. */ const PAPER: u32 = WM_APP + 5; const FALLS: f64 = 170.0;
/// The look: over the whole width with cloths on it, the same with the wooden rod they hang from, or two islands.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Style { Cloths, Wood, Islands }
impl Style {
    pub const ALL: [Style; 3] = [Style::Cloths, Style::Wood, Style::Islands];
    pub fn line(self) -> &'static str { match self { Style::Cloths => "cloths", Style::Wood => "wood", Style::Islands => "islands" } }
    pub fn name(self) -> &'static str { match self { Style::Cloths => tr("Whole width||a look of the taskbar"), Style::Wood => tr("With the rod||a look of the taskbar"), Style::Islands => tr("Islands||a look of the taskbar") } }
    /// From the settings. Whatever isn't known is the first one.
    pub fn of(set: &str) -> Style { let s = set.lines().find_map(|l| l.strip_prefix("bar=")).unwrap_or_default().trim(); Style::ALL.into_iter().find(|x| x.line() == s).unwrap_or(Style::Cloths) }
}
/// The most see-through a curtain gets, in tenths: it is still there then.
pub const VEILS: u8 = 9;
/// It goes over the whole width.
static ROD: AtomicBool = AtomicBool::new(true);
/// The box of the signs that don't stand beside the clock: how many beside each other, how large a place is, and the room around them. BOX: whether somebody clicked elsewhere.
const ROW: usize = 5; const CELL: f32 = 40.0; const RIM: f32 = 8.0; const BOX: usize = 5;

/// Whether somebody switched it on. A small file of its own, because the bar switches itself off too: by its menu, or when it failed three times.
fn note() -> std::path::PathBuf { home().join("bar on.txt") }
pub fn wanted() -> bool { note().exists() }
fn set(on: bool) { if on { let _ = std::fs::write(note(), "1"); } else { let _ = std::fs::remove_file(note()); } }
/// The problem log belongs to the menu alone. What goes wrong here is written down for it, and it takes it over.
fn trouble() -> std::path::PathBuf { home().join("bar trouble.txt") }
fn tell(s: &str) { use std::io::Write; if let Ok(mut f) = std::fs::OpenOptions::new().append(true).create(true).open(trouble()) { let _ = writeln!(f, "{s}"); } }
pub fn heard() { let f = trouble(); if let Ok(s) = std::fs::read_to_string(&f) { let _ = std::fs::remove_file(&f); for l in s.lines().take(20) { problems::note(match l { "gave up" => Problem::BarGaveUp, "ended" => Problem::BarEnded, "start" => Problem::Start, _ => continue }, Detail::None); } } }
/// The switch in the settings.
pub fn want(on: bool) { set(on); if on { begin(); } else { leave(); } }
/// Asks a running one to end. Its watcher ends with it, Windows' own comes back.
pub fn leave() { let h = unsafe { FindWindowW(wide(&class()).as_ptr(), null()) }; if !h.is_null() { unsafe { PostMessageW(h, LEAVE, 0, 0); } } }
/// Started by the switch: then the bar only stays while the switch is on, however quickly somebody changes their mind.
pub const KEPT: &str = "kept"; static BY_SWITCH: AtomicBool = AtomicBool::new(false);
/// Whether Windows' own taskbar stands at another edge than the lower one. Ours only knows that one.
pub fn aside() -> bool { let h = theirs(); if h.is_null() { return false; } unsafe { let mut r: RECT = std::mem::zeroed(); if GetWindowRect(h, &mut r) == 0 { return false; } let m = area(MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST) as isize); elsewhere_than_below((r.left, r.top, r.right, r.bottom), (m.left, m.top, m.right, m.bottom)) } }
fn elsewhere_than_below(r: (i32, i32, i32, i32), m: (i32, i32, i32, i32)) -> bool { let (w, h) = (r.2 - r.0, r.3 - r.1); w > 0 && h > 0 && (h > w || (r.1 + r.3) / 2 < (m.1 + m.3) / 2) }
/// Starts it if it is wanted. One that is there already stays the only one.
pub fn begin() { if wanted() { std::thread::spawn(|| { if let Ok(mut c) = std::process::Command::new(std::env::current_exe().unwrap_or_default()).args([FLAG, KEPT]).spawn() { let _ = c.wait(); } }); } }

// ---- what stands in it ----

/// One program: pinned, open, or both. `id`: its file or its Store id, in small letters.
#[derive(Clone)]
pub struct Item { pub id: String, pub app: App, pub pinned: bool, pub wins: Vec<isize> }
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Act { Start, Item(usize), /** The arrow before the signs. */ More, Sign(usize), /** The language of typing. */ Tongue, /** A or あ. */ Way, Quick, Clock, /** What is playing. */ Music, Weather }
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Isle { Apps, Clock, /** The signs behind the arrow, above it. */ Box }
pub fn id_of(h: &How, key: &str) -> String { match h { How::Direct { exe, .. } => exe.to_lowercase(), How::Store(s) => s.to_lowercase(), How::Shell(_) => key.to_lowercase() } }
/// Everything stays where it is, wherever a hand put it. What is new comes last, the pinned ones before the others. `open`: each window with its program.
pub fn arrange(old: &[Item], pins: &[(String, App)], open: &[(isize, String, App)]) -> Vec<Item> {
    let mut v: Vec<Item> = old.iter().map(|o| match pins.iter().find(|p| p.0 == o.id) { Some((id, a)) => Item { id: id.clone(), app: a.clone(), pinned: true, wins: vec![] }, None => Item { pinned: false, wins: vec![], ..o.clone() } }).collect();
    let mut at = v.iter().rposition(|x| x.pinned).map_or(0, |p| p + 1); for (id, a) in pins { if !v.iter().any(|x| x.id == *id) { v.insert(at, Item { id: id.clone(), app: a.clone(), pinned: true, wins: vec![] }); at += 1; } }
    for (h, id, a) in open { let id = id.clone(); match v.iter_mut().find(|x| x.id == id) { Some(x) => x.wins.push(*h), None => v.push(Item { id, app: a.clone(), pinned: false, wins: vec![*h] }) } }
    for x in &mut v { if let Some(o) = old.iter().find(|o| o.id == x.id) { if x.app.pic.is_none() { x.app.pic = o.app.pic.clone(); } } }
    v.retain(|x| x.pinned || !x.wins.is_empty()); v
}
/// Windows keep the order they were opened in, whichever is in front. `order`: every window seen so far that still exists, one that is out of sight for a while (locked, screens asleep) too: it comes back to its own place. True if there is a new one.
fn settle(order: &mut Vec<isize>, open: &mut [isize], exists: impl Fn(isize) -> bool) -> bool { order.retain(|h| open.contains(h) || exists(*h)); let n = order.len(); for h in open.iter() { if !order.contains(h) { order.push(*h); } } open.sort_by_key(|h| order.iter().position(|o| o == h)); order.len() != n }
/// That order, kept for the next start of the bar: after an update the windows are still the same ones. Only numbers, worthless once Windows was started again.
static ORDER: Mutex<Option<Vec<isize>>> = Mutex::new(None);
fn order_file() -> std::path::PathBuf { home().join("bar windows.txt") }
fn order_of(s: &str) -> Vec<isize> { let mut v: Vec<isize> = vec![]; for h in s.lines().filter_map(|l| l.trim().parse().ok()).take(2000) { if !v.contains(&h) { v.push(h); } } v }
fn in_order(open: &mut [isize]) {
    let new = { let mut o = ORDER.lock().unwrap_or_else(|e| e.into_inner()); let o = o.get_or_insert_with(|| order_of(&std::fs::read_to_string(order_file()).unwrap_or_default())); settle(o, open, |h| unsafe { IsWindow(h as HWND) } != 0) };
    // Nothing here waits for a drive. Whoever writes last writes the newest.
    if new { std::thread::spawn(|| { static ONE: Mutex<()> = Mutex::new(()); let _one = ONE.lock().unwrap_or_else(|e| e.into_inner()); let v = ORDER.lock().unwrap_or_else(|e| e.into_inner()).clone().unwrap_or_default(); apps::write(&order_file(), v.iter().map(|h| format!("{h}\n")).collect::<String>().as_bytes()); }); }
}
/// What a click on a program does.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Click { Open, Front(isize), Away(isize) }
pub fn clicked(wins: &[isize], front: isize) -> Click { match wins { [] => Click::Open, [one] => if *one == front { Click::Away(*one) } else { Click::Front(*one) }, v => Click::Front(v.iter().position(|w| *w == front).map_or(v[0], |i| v[(i + 1) % v.len()])) } }

/// What a hand is carrying to another place.
#[derive(Clone, PartialEq, Debug)]
pub enum Carry { Item(String), Sign((isize, u32)) }
pub struct Bar { /** Its own place stays empty meanwhile. */ pub carry: Option<Carry>, pub items: Vec<Item>, pub front: isize, pub wants: HashSet<isize>, pub hot: Option<Act>, pub down: Option<Act>, pub time: String, pub day: String, step: f32, pub signs: Vec<Sign>, /** The box is there. */ pub open: bool, pub ears: Ears, pub tongue: Tongue, pub ways: Vec<Option<signs::Way>>, /** What programs put on their icons, numbers mostly. */ pub notes: Vec<Option<Arc<Pic>>>, pub rod: bool, pub wood: bool, /** How see-through the curtain is, in tenths. */ pub veil: u8, /** How far each curtain has come down, from 0 to 1. Those that aren't in it are up. */ pub hung: HashMap<String, f32>, pub song: Option<music::Song>, pub sky: Option<weather::Sky>, /** Little room: of the music only its button. */ pub tight: bool, /** What the keyboard is on. */ pub ring: Option<Act>, /** So many new things a program has by its title. */ pub counts: HashMap<String, u32> }
impl Bar {
    pub fn new() -> Bar { Bar { carry: None, items: vec![], front: 0, wants: HashSet::new(), hot: None, down: None, time: String::new(), day: String::new(), step: STEP, signs: vec![], open: false, ears: Ears::default(), tongue: Tongue::default(), ways: vec![], notes: vec![], rod: false, wood: false, veil: 0, hung: HashMap::new(), song: None, sky: None, tight: false, ring: None, counts: HashMap::new() } }
    fn quick(&self) -> f32 { QUICK + if self.ears.power.is_some() { 27.0 } else { 0.0 } }
    fn music(&self, second: bool) -> f32 { if second || self.song.is_none() { 0.0 } else if self.tight { SIGN } else { SONG } }
    fn seen(&self, second: bool) -> Vec<usize> { if second { vec![] } else { (0..self.signs.len()).filter(|i| self.signs[*i].shown).collect() } }
    pub fn boxed(&self) -> Vec<usize> { (0..self.signs.len()).filter(|i| !self.signs[*i].shown).collect() }
    pub fn box_high(&self) -> f32 { self.boxed().len().div_ceil(ROW).max(1) as f32 * CELL + 2.0 * RIM }
    fn arrow(&self, second: bool) -> bool { !second && (matches!(self.carry, Some(Carry::Sign(_))) || self.signs.iter().any(|s| !s.shown)) }
    /// Puts a program at the `to`th place. True if it stood elsewhere.
    fn put_item(&mut self, id: &str, to: usize) -> bool { let Some(i) = self.items.iter().position(|x| x.id == id) else { return false }; let to = to.min(self.items.len() - 1); if i == to { return false; } let x = self.items.remove(i); self.items.insert(to, x); true }
    /// Puts a sign at the `to`th place, in the box or beside the clock.
    fn put_sign(&mut self, key: (isize, u32), shown: bool, to: usize) -> bool { let Some(i) = self.signs.iter().position(|s| s.key() == key) else { return false }; let was = self.signs[i].shown; let mut s = self.signs.remove(i); s.shown = shown; let boxed = self.boxed().len(); let to = if shown { boxed + to.min(self.signs.len() - boxed) } else { to.min(boxed) }; self.signs.insert(to, s); (i, was) != (to, shown) }
    /// How wide an island wants to be, in points. `most`: there is no more room.
    pub fn wide(&mut self, i: Isle, second: bool, cv: &mut Canvas, most: f32) -> f32 { match i {
        Isle::Apps => { let n = self.items.len().max(1) as f32; let rest = 2.0 * PAD + STEP + 11.0; self.step = STEP.min((most - rest) / n).max(12.0); rest + self.items.len() as f32 * self.step }
        Isle::Clock => self.beside(second, cv), Isle::Box => self.boxed().len().clamp(1, ROW) as f32 * CELL + 2.0 * RIM } }
    fn beside(&self, second: bool, cv: &mut Canvas) -> f32 { let k = cv.scale; let digits = |s: &str| s.chars().map(|c| if c.is_ascii_digit() { '0' } else { c }).collect::<String>(); /* As wide whatever it says: nothing beside it moves every second. */ let w = cv.width(TIME, &self.time).max(cv.width(TIME, &digits(&self.time))).max(cv.width(DAY, &self.day)) as f32 / k; w + self.quick() + 34.0 + self.music(second) + if self.sky.is_some() { SKY } else { 0.0 } + self.told() + self.seen(second).len() as f32 * SIGN + if self.arrow(second) { ARROW } else { 0.0 } }
    fn told(&self) -> f32 { (if self.tongue.word.is_empty() { 0.0 } else { TONGUE }) + if self.tongue.way.is_some() { SIGN } else { 0.0 } }
    /// How far its cloth hangs down, from 0 to 1.
    fn down(&self, it: &Item) -> f32 { self.hung.get(&it.id).map_or(0.0, |t| crate::motion::ease(*t as f64) as f32) }
    /// Every curtain goes on from where it is, down or up, however quickly somebody changes. True while one still moves.
    fn sway(&mut self, by: f32) -> bool { let Bar { items, front, hung, .. } = self; hung.retain(|k, _| items.iter().any(|i| i.id == *k)); let mut on = false;
        for i in items.iter() { let to = if i.wins.contains(front) { 1.0 } else { 0.0f32 }; let t = hung.get(&i.id).copied().unwrap_or(0.0); if t == to { continue; } let n = if to > t { (t + by).min(to) } else { (t - by).max(to) }; if n == 0.0 { hung.remove(&i.id); } else { hung.insert(i.id.clone(), n); } on |= n != to; } on }
    /// Draws an island, and says where everything in it is.
    pub fn draw(&self, i: Isle, second: bool, cv: &mut Canvas) -> Vec<(R, Act)> {
        let v = self.drawn(i, second, cv); if let Some((r, _)) = self.ring.filter(|_| !second).and_then(|a| v.iter().find(|s| s.1 == a)) { let d = cv.px(2.0); cv.ring(r.inset(d), 9.0, c::ink(), 1.8); } v
    }
    fn drawn(&self, i: Isle, second: bool, cv: &mut Canvas) -> Vec<(R, Act)> {
        let all = cv.full(); cv.clip = all; cv.fill(all, c::ground()); let mut v = vec![]; if !self.rod || i == Isle::Box { self.part(i, second, cv, all, &mut v); return v; }
        // One window for all of it: two beside each other would show a seam in the glass. Everything can be clicked from the rod down to the edge of the screen, and into the corners.
        let wood = if self.wood { cv.px(WOOD) } else { 1 }; let side = (self.beside(second, cv) * cv.scale).round() as i32; if self.wood { cloth::rod(cv, R::new(0, 0, all.w, wood)); } else { cv.fill(R::new(0, 0, all.w, wood), c::edge()); } let r = R::new(0, wood, all.w, all.h - wood);
        self.part(Isle::Apps, second, cv, R::new(r.x, r.y, r.w - side, r.h), &mut v); self.part(Isle::Clock, second, cv, R::new(r.right() - side, r.y, side, r.h), &mut v);
        for (q, a) in &mut v { q.y = 0; q.h = all.h; if *a == Act::Start { q.w += q.x; q.x = 0; } if *a == Act::Clock { q.w = all.w - q.x; } } v
    }
    fn part(&self, i: Isle, second: bool, cv: &mut Canvas, all: R, v: &mut Vec<(R, Act)>) { let k = cv.scale; let px = move |v: f32| (v * k).round() as i32; let (pad, high) = (px(PAD), all.h); /* On a low taskbar everything is a little smaller. */ let (tall, box_) = (px(38.0).min(high - 2), px(36.0).min(high - 2)); let face = px(FACE).min(high - px(8.0));
        let light = |cv: &mut Canvas, r: R, a: Act, on: bool| { let hot = self.hot == Some(a); if on || hot || self.down == Some(a) { cv.round(r, 10.0, if on || self.down == Some(a) { c::tint() } else { c::sheet() }); } };
        match i {
            Isle::Apps => {
                let r = R::new(all.x + pad, all.y, px(STEP), high); let q = r.mid(px(40.0), tall); light(cv, q, Act::Start, false); let s = px(30.0).min(high - px(6.0)); if let Some(p) = crate::logo::pic(s) { let q = r.mid(p.w, p.h); cv.picture(q.x, q.y, p.w, p.h, &p.px); } v.push((r, Act::Start));
                let x = r.right() + px(5.0); if !self.rod { cv.fill(R::new(x, (high - px(22.0)) / 2, 1, px(22.0)), c::edge()); } let from = x + px(6.0);
                for (n, it) in self.items.iter().enumerate() {
                    let (a, b) = ((n as f32 * self.step * k) as i32, ((n + 1) as f32 * self.step * k) as i32); let r = R::new(from + a, all.y, b - a, high); let act = Act::Item(n); let on = it.wins.contains(&self.front); let wants = it.wins.iter().any(|w| self.wants.contains(w));
                    let q = r.mid((r.w - px(4.0)).max(4), tall); light(cv, q, act, on && !self.rod);
                    if self.rod {
                        let w = px(42.0).min(r.w - px(2.0)); let long = ((high - px(2.0)) as f32 * self.down(it)) as i32; cloth::hang(cv, R::new(r.x + (r.w - w) / 2, r.y, w, long), 2, c::cloth(), 1.0 - self.veil as f32 / 10.0);
                    }
                    let up = px(1.0); let s = face.min(r.w - px(2.0)).max(8); if matches!(&self.carry, Some(Carry::Item(c)) if *c == it.id) { cv.round(r.mid(s, s), 7.0, c::tint()); v.push((r, act)); continue; }
                    match &it.app.pic { Some(p) if p.w == s => { let q = r.mid(s, s); cv.picture(q.x, q.y - up, s, s, &p.px); } Some(p) => { let p = apps::shrink(p, s); let q = r.mid(s, s); cv.picture(q.x, q.y - up, s, s, &p.px); } None => { let q = r.mid(s, s); cv.round(q, 7.0, c::btn()); let l: String = it.app.name.chars().next().map(|c| c.to_uppercase().collect()).unwrap_or_default(); cv.text_c(TIME, q, c::ink(), &l); } }
                    // At the upper corner: below are the marks for its windows.
                    if let Some(p) = self.notes.get(n).and_then(|p| p.as_ref()) { let w = px(FINE); let q = R::new((r.x + (r.w + s) / 2 - w + px(5.0)).min(r.right() - w), r.y + (r.h - s) / 2 - up - px(4.0), w, w); if p.w == w { cv.picture(q.x, q.y, w, w, &p.px); } else { cv.picture(q.x, q.y, w, w, &apps::shrink(p, w).px); } }
                    // No picture, but a number in its title: that one, on red.
                    else if let Some(c) = self.counts.get(&it.id) { let t = if *c > 99 { "99+".into() } else { c.to_string() }; let h = px(FINE); let w = (cv.width(NEW, &t) + px(8.0)).max(h).min(r.w); let q = R::new((r.x + (r.w + s) / 2 - h + px(5.0)).min(r.right() - w).max(r.x), r.y + (r.h - s) / 2 - up - px(4.0), w, h); cv.round(q, 8.0, 0xc42b1c); cv.text_c(NEW, q, 0xffffff, &t); }
                    // One mark for each window, three at most. The one in front has a long one, one that wants something another colour.
                    let many = it.wins.len().min(3) as i32; if let Some(g) = self.ways.get(n).copied().flatten() { let w = px(28.0).min(r.w - px(4.0)); let t = R::new(r.x + (r.w - w) / 2, r.bottom() - px(5.0), w, px(3.0)); cv.round(t, 1.5, c::edge()); let part = if g.kind & 1 != 0 { 1.0 } else { g.part }; cv.round(R::new(t.x, t.y, ((t.w as f32 * part) as i32).max(t.h), t.h), 1.5, if g.kind & 12 != 0 { c::bad() } else { c::acc() }); }
                    else if many > 0 && self.rod {
                        // A thin line, half see-through. More windows are the same line in parts, three at most. On the curtain and for one that wants something it is longer and plain to see.
                        let long = self.down(it); let whole = px(if wants { 24.0 } else { 16.0 + 8.0 * long }).min(r.w - px(4.0)); let gap = px(3.0); let (w, h) = (((whole - (many - 1) * gap) / many).max(2), px(2.0).max(2)); let mut x = r.x + (r.w - many * w - (many - 1) * gap) / 2;
                        let col = if wants { c::bad() } else if long > 0.5 && !c::now().dark && self.veil < 5 { c::SIGNS } else { c::acc() }; let thick = if wants { 1.0 } else { (0.6 - self.veil as f32 * 0.035) * (1.0 - long) + 0.9 * long }; for _ in 0..many { cv.tint(R::new(x, r.bottom() - px(5.0), w, h), col, (thick * 255.0) as u32); x += w + gap; }
                    }
                    else if many > 0 { let (w, gap, h) = (if on && many == 1 { px(16.0) } else { px(5.0) }, px(3.0), px(3.0)); let mut x = r.x + (r.w - many * w - (many - 1) * gap) / 2; for _ in 0..many { cv.round(R::new(x, high - px(5.0), w, h), 1.5, if wants { c::bad() } else if on { c::acc() } else { c::soft() }); x += w + gap; } }
                    v.push((r, act));
                }
            }
            Isle::Box => for (n, i) in self.boxed().into_iter().enumerate() {
                let r = R::new(all.x + px(RIM + (n % ROW) as f32 * CELL), all.y + px(RIM + (n / ROW) as f32 * CELL), px(CELL), px(CELL)); light(cv, r.mid(px(CELL - 4.0), px(CELL - 4.0)), Act::Sign(i), false); if self.carry == Some(Carry::Sign(self.signs[i].key())) { cv.round(r.mid(px(FINE), px(FINE)), 4.0, c::tint()); } else if let Some(p) = &self.signs[i].pic { let s = px(FINE); let q = r.mid(s, s); if p.w == s { cv.picture(q.x, q.y, s, s, &p.px); } else { cv.picture(q.x, q.y, s, s, &apps::shrink(p, s).px); } } v.push((r, Act::Sign(i)));
            }
            Isle::Clock => {
                let mut x = all.x + px(6.0);
                if let (Some(m), true) = (&self.song, self.music(second) > 0.0) { let r = R::new(x, all.y, px(self.music(second)), high); light(cv, r.mid(r.w - px(2.0), box_), Act::Music, false); let s = px(16.0); let y = all.y + (high - s) / 2; cv.icon(if m.plays { STILL } else { PLAY }, r.x + px(6.0), y, s, c::ink());
                    if !self.tight { let t = R::new(r.x + px(28.0), r.y, r.w - px(34.0), r.h); let half = high / 2; if high < px(36.0) || m.artist.is_empty() { cv.text(DAY, t, c::ink(), &m.title); } else { cv.text(DAY, R::new(t.x, t.y + px(4.0), t.w, half - px(3.0)), c::ink(), &m.title); cv.text(DAY, R::new(t.x, t.y + half, t.w, half - px(4.0)), c::soft(), &m.artist); } } v.push((r, Act::Music)); x += r.w; }
                if let Some(k) = &self.sky { let r = R::new(x, all.y, px(SKY), high); light(cv, r.mid(r.w - px(2.0), box_), Act::Weather, false); let s = px(18.0); cv.icon(k.picture(), r.x + px(6.0), all.y + (high - s) / 2, s, c::ink()); cv.text(TIME, R::new(r.x + px(28.0), r.y, r.w - px(29.0), r.h), c::ink(), &k.degrees()); v.push((r, Act::Weather)); x += r.w; }
                if self.arrow(second) { let r = R::new(x, all.y, px(ARROW), high); light(cv, r.mid(px(ARROW - 2.0), box_), Act::More, false); let s = px(15.0); let q = r.mid(s, s); cv.icon(if self.open { "M6 9l6 6l6 -6" } else { "M6 15l6 -6l6 6" }, q.x, q.y, s, c::soft()); v.push((r, Act::More)); x += r.w; }
                for i in self.seen(second) { let r = R::new(x, all.y, px(SIGN), high); light(cv, r.mid(px(SIGN - 2.0), box_), Act::Sign(i), false); if self.carry == Some(Carry::Sign(self.signs[i].key())) { cv.round(r.mid(px(FINE), px(FINE)), 4.0, c::tint()); } else if let Some(p) = &self.signs[i].pic { let s = px(FINE); if p.w == s { let q = r.mid(s, s); cv.picture(q.x, q.y, s, s, &p.px); } else { let p = apps::shrink(p, s); let q = r.mid(s, s); cv.picture(q.x, q.y, s, s, &p.px); } } v.push((r, Act::Sign(i))); x += r.w; }
                if !self.tongue.word.is_empty() { let r = R::new(x, all.y, px(TONGUE), high); light(cv, r.mid(r.w - px(2.0), box_), Act::Tongue, false); cv.text_c(DAY, r, c::ink(), &self.tongue.word); v.push((r, Act::Tongue)); x += r.w; }
                if let Some(w) = self.tongue.way { let r = R::new(x, all.y, px(SIGN), high); light(cv, r.mid(px(SIGN - 2.0), box_), Act::Way, false); cv.text_c(TIME, r, c::ink(), w); v.push((r, Act::Way)); x += r.w; }
                let r = R::new(x + px(2.0), all.y, px(self.quick()), high); light(cv, r.mid(r.w - px(2.0), box_), Act::Quick, false); let s = px(18.0); let y = all.y + (high - s) / 2; let e = self.ears;
                cv.icon(match e.net { Net::Air => AIR, Net::Cable => CABLE, Net::None => NONET }, r.x + px(9.0), y, s, if e.net == Net::None { c::soft() } else { c::ink() }); cv.icon(match e.loud { Some(l) if !e.mute && l > 0 => if l < 40 { QUIET } else { LOUD }, _ => MUTE }, r.x + px(35.0), y, s, c::ink());
                if let Some((n, fills)) = e.power { let x = r.x + px(61.0); let col = if n <= 20 && !fills { c::bad() } else { c::ink() }; cv.icon(BATTERY, x, y, s, col); let z = |v: f32| (s as f32 * v / 24.0).round() as i32; /* While it fills, a lightning stands in it. How full it is, is said when the mouse rests there. */ if fills { cv.icon(BOLT, x, y, s, c::acc()); } else { cv.fill(R::new(x + z(5.0), y + z(9.5), (z(12.0) * n as i32 / 100).max(1), z(5.0)), col); } } v.push((r, Act::Quick));
                let r = R::new(r.right() + px(2.0), all.y, all.right() - r.right() - px(8.0), high); light(cv, r.mid(r.w, box_), Act::Clock, false); let t = R::new(r.x, r.y, r.w - px(8.0), r.h); let half = high / 2; if high < px(36.0) { /* No room for the day below it, as with Windows' own. */ cv.text_r(TIME, t, c::ink(), &self.time); } else { cv.text_r(TIME, R::new(t.x, t.y + px(4.0), t.w, half - px(3.0)), c::ink(), &self.time); cv.text_r(DAY, R::new(t.x, t.y + half, t.w, half - px(4.0)), c::soft(), &self.day); } v.push((r, Act::Clock));
            }
        }
    }
}
const TIME: Font = Font { fam: Fam::Sans, px: 14.0, bold: true, italic: false }; const DAY: Font = Font { fam: Fam::Sans, px: 12.0, bold: false, italic: false };
/// The width of a small sign, of the arrow, and of network and sound together. How large a sign is.
const SIGN: f32 = 28.0; const TONGUE: f32 = 46.0; const ARROW: f32 = 22.0; const QUICK: f32 = 62.0; const SONG: f32 = 168.0; const SKY: f32 = 74.0; const NEW: Font = Font { fam: Fam::Sans, px: 10.5, bold: true, italic: false };
const PLAY: &str = "M8 5l11 7l-11 7z"; const STILL: &str = "M8 5v14M16 5v14"; const BATTERY: &str = "M2 7h18v10h-18zM22.500 10.500v3"; const BOLT: &str = "M12 9l-3.500 3.500h4l-2.500 3"; const FINE: f32 = 16.0;
const AIR: &str = "M3 9c5-5 13-5 18 0M6 13c3.500-3.500 8.500-3.500 12 0M9 16.500c1.700-1.700 4.300-1.700 6 0M12 20v.01"; const CABLE: &str = "M4 5h16v11h-16zM9 20h6M12 16v4"; const NONET: &str = "M4 5h16v11h-16zM9 20h6M12 16v4M9 8l6 5M15 8l-6 5";
const MUTE: &str = "M4 9h4l5-4v14l-5-4h-4zM16 10l5 5M21 10l-5 5"; const QUIET: &str = "M4 9h4l5-4v14l-5-4h-4zM16 9.500c1.500 1.500 1.500 3.500 0 5"; const LOUD: &str = "M4 9h4l5-4v14l-5-4h-4zM16 9.500c1.500 1.500 1.500 3.500 0 5M18.500 7c3 3 3 7 0 10";

// ---- Windows' own taskbar ----

/// Whether our taskbar is there and wants to hear of Windows + T and Windows + B. For the listener for the keyboard: it takes no time.
pub fn walks() -> bool { unsafe { let c = wide(&class()); let mark = wide(WALKS); let mut h = null_mut(); for _ in 0..24 { h = FindWindowExW(null_mut(), h, c.as_ptr(), null()); if h.is_null() { return false; } if !GetPropW(h, mark.as_ptr()).is_null() { return true; } } false } }
const WALKS: &str = "Noren walks"; /** It was asked to end. Bringing Windows' own back can take seconds, and it answers nobody meanwhile: that is no fault. */ const LEAVES: &str = "Noren leaves";
pub fn class() -> String { crate::class().replacen("Noren-", "NorenBar-", 1) }
fn owner(h: HWND) -> u32 { let mut p = 0; unsafe { GetWindowThreadProcessId(h, &mut p); } p }
/// Windows' own: the one of the first screen, then those of the others. Never our window that goes by the same name.
fn bars() -> Vec<HWND> { let mut v = vec![]; for c in ["Shell_TrayWnd", "Shell_SecondaryTrayWnd"] { let c = wide(c); let mut h = null_mut(); while v.len() < 16 { h = unsafe { FindWindowExW(null_mut(), h, c.as_ptr(), null()) }; if h.is_null() { break; } if !signs::ours(h) { v.push(h); } } } v }
fn theirs() -> HWND { bars().first().copied().unwrap_or(null_mut()) }
/// Ours is ending: from now on nothing here hides Windows' own.
/// A sign was clicked twice, and the button is still down.
static TWICE: AtomicBool = AtomicBool::new(false);
static OVER: AtomicBool = AtomicBool::new(false); pub fn over() -> bool { OVER.load(SeqCst) }
fn mark() -> std::path::PathBuf { home().join("bar hidden.txt") }
/// Whether a taskbar of Windows is there for good. While Explorer still builds it, nothing of ours touches it: a new one is seen beside ours for a few seconds.
pub fn finished(h: HWND) -> bool { unsafe {
    let empty = FindWindowExW(h, null_mut(), wide("Windows.UI.Composition.DesktopWindowContentBridge").as_ptr(), null()).is_null();
    let p = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, owner(h)); if p.is_null() { return false; } let mut t = [0u64; 4]; let q = t.as_mut_ptr() as *mut FILETIME; let ok = GetProcessTimes(p, q, q.add(1), q.add(2), q.add(3)); CloseHandle(p); let mut n: FILETIME = std::mem::zeroed(); windows_sys::Win32::System::SystemInformation::GetSystemTimeAsFileTime(&mut n);
    let n = (n.dwHighDateTime as u64) << 32 | n.dwLowDateTime as u64; ok != 0 && old_enough(t[0], n) && (/* Windows 10 has no such part, nothing is waited for there. */ !empty || crate::build() < 22000 || old_enough(t[0] + 200_000_000, n))
} }
/// Six seconds, in the hundreds of nanoseconds Windows counts in. A clock that was set back counts as old.
fn old_enough(born: u64, now: u64) -> bool { now < born || now - born >= 60_000_000 }
/// Whether it can be see-through at all, whether it is so altogether, and whether it still has the mark of ours without being so. Windows' own has none of that by itself.
fn seen_through(h: HWND) -> (bool, bool, bool) { unsafe { let had = GetWindowLongW(h, GWL_EXSTYLE) as u32 & WS_EX_LAYERED != 0; let mut a = 255u8; let mut f = 0; let ours = had && GetLayeredWindowAttributes(h, null_mut(), &mut a, &mut f) != 0 && f & LWA_ALPHA != 0; (had, ours && a == 0, ours && a == 255) } }
/// Hides it or brings it back. The note tells the doorman that somebody has to bring it back.
/// Windows' own bar shows itself now and then, when one of its windows comes to the front, and Explorer takes its time to hide it again: that was a flicker. So it is see-through as well, and nobody sees it. Whether it is ours to undo is told by the window itself (see-through altogether), so that this also works after a crash.
/// The style asks Explorer, which may be busy: never on a thread that draws. The strength asks nobody.
fn clear(h: HWND, on: bool) { unsafe {
    let (had, gone, left) = seen_through(h);
    if on { if gone { return; } if had { SetLayeredWindowAttributes(h, 0, 0, LWA_ALPHA); return; } } else if gone { SetLayeredWindowAttributes(h, 0, 255, LWA_ALPHA); } else if !left { return; }
    static BUSY: AtomicUsize = AtomicUsize::new(0); if on && BUSY.load(SeqCst) >= 4 { return; } BUSY.fetch_add(1, SeqCst); let w = h as isize;
    std::thread::spawn(move || { let h = w as HWND; let s = GetWindowLongW(h, GWL_EXSTYLE);
        if on { if !OVER.load(SeqCst) { SetWindowLongW(h, GWL_EXSTYLE, s | WS_EX_LAYERED as i32); SetLayeredWindowAttributes(h, 0, 0, LWA_ALPHA); /* Switched off just now: nothing of ours stays on it. */ if OVER.load(SeqCst) { SetLayeredWindowAttributes(h, 0, 255, LWA_ALPHA); SetWindowLongW(h, GWL_EXSTYLE, s & !(WS_EX_LAYERED as i32)); } } } else { SetWindowLongW(h, GWL_EXSTYLE, s & !(WS_EX_LAYERED as i32)); } BUSY.fetch_sub(1, SeqCst); });
} }
fn windows_own(on: bool) { if !on { if OVER.load(SeqCst) { return; } /* Nobody could bring it back without the note. */ if !mark().exists() && std::fs::write(mark(), "1").is_err() { return; } } for h in bars() { if !on && !finished(h) { continue; } if on { signs::unlead(h); } clear(h, !on); if (unsafe { IsWindowVisible(h) } != 0) != on { unsafe { ShowWindowAsync(h, if on { SW_SHOWNA } else { SW_HIDE }); } } } }
/// Until it is really there again, five seconds at most.
fn bring_back() { bring_back_in(Duration::from_secs(5)); }
fn bring_back_in(most: Duration) { OVER.store(true, SeqCst); button::back(); let t = Instant::now(); while t.elapsed() < most { windows_own(true); std::thread::sleep(Duration::from_millis(15)); let v = bars(); if !v.is_empty() && v.iter().all(|h| unsafe { IsWindowVisible(*h) != 0 } && { let (_, gone, left) = seen_through(*h); !gone && !left }) { break; } } for h in bars() { signs::unlead(h); } let _ = std::fs::remove_file(mark()); crate::log("brought back", &[now() as i64, std::process::id() as i64, t.elapsed().as_millis() as i64, bars().len() as i64]); }
/// For Noren's doorman, now and then: the bar and its watcher are both gone, and Windows' own is still hidden.
pub fn rescue() { if !mark().exists() { return; } unsafe { let m = OpenMutexW(SYNCHRONIZATION_SYNCHRONIZE, 0, wide(&format!("Local\\{}-bar-door", crate::class())).as_ptr()); if !m.is_null() { CloseHandle(m); return; } } bring_back(); }
unsafe extern "system" fn its(h: HWND, l: LPARAM) -> i32 { unsafe { let f = &mut *(l as *mut (u32, HWND)); let mut c = [0u16; 10]; let n = GetClassNameW(h, c.as_mut_ptr(), 10).max(0) as usize; if owner(h) == f.0 && String::from_utf16_lossy(&c[..n]).starts_with("NorenBar-") { f.1 = h; 0 } else { 1 } } }

/// Whether a watcher is there.
fn watched() -> bool { unsafe { let m = OpenMutexW(SYNCHRONIZATION_SYNCHRONIZE, 0, wide(&format!("Local\\{}-bar-door", crate::class())).as_ptr()); if m.is_null() { return false; } CloseHandle(m); true } }
/// By the doorman, at its very start: the taskbar doesn't wait for the menu, which reads every program first (13 seconds after signing in, and Discord had come meanwhile).
/// Until ours stands, programs find no row at all.
pub fn first_of_all() { if !wanted() { return; } if !watched() { begin(); } std::thread::spawn(|| { let t = Instant::now(); while t.elapsed() < Duration::from_secs(90) { if !wanted() { break; } if signs::led() { return; } signs::hold(); std::thread::sleep(Duration::from_millis(50)); } signs::unlead_all(); }); }
/// By the menu: only if nobody did it yet.
pub fn begin_once() { if !watched() { begin(); } }
/// How long it may be silent. A restore point of Windows holds up the disk for some seconds, and a taskbar that was only waiting was ended for it.
const SILENCE: Duration = Duration::from_secs(15);
/// The watcher's whole life.
pub fn watch(kept: bool) { unsafe {
    // Switched off and on again at once, the one before is still ending. On a busy PC that takes a while; one that hangs is ended by its watcher after about twenty seconds. Whoever waits goes as soon as the switch is off.
    let t = Instant::now(); while !door::first("bar-door") { if !kept || !wanted() || t.elapsed() > Duration::from_secs(40) { return; } std::thread::sleep(Duration::from_millis(100)); } let me = std::env::current_exe().unwrap_or_default(); let mut ended: Vec<Instant> = vec![];
    loop {
        if kept && !wanted() { signs::unlead_all(); return; }
        let Ok(mut p) = std::os::windows::process::CommandExt::creation_flags(std::process::Command::new(&me).args([RUN, &std::process::id().to_string(), if kept { KEPT } else { "" }]), ABOVE_NORMAL_PRIORITY_CLASS).spawn() else { signs::AGAIN.store(false, SeqCst); bring_back(); return }; let since = Instant::now(); let mut heard = Instant::now(); let mut its_own: HWND = null_mut(); let mut leaves: Option<Instant> = None;
        let good = loop {
            if let Ok(Some(s)) = p.try_wait() { break s.success() || leaves.is_some(); } use std::os::windows::io::AsRawHandle; WaitForSingleObject(p.as_raw_handle() as _, 1000);
            let mut f: (u32, HWND) = (p.id(), its_own); /* Looked for once, not every second. */ if f.1.is_null() || IsWindow(f.1) == 0 || owner(f.1) != f.0 { f.1 = null_mut(); EnumWindows(Some(its), &mut f as *mut _ as LPARAM); its_own = f.1; } let mut r = 0; /* Its windows are there long before it listens, and right after signing in everything is slow. */ let ok = if since.elapsed() < Duration::from_secs(15) { true } else if f.1.is_null() { false } else { SendMessageTimeoutW(f.1, BEAT, 0, 0, SMTO_BLOCK, 2000, &mut r) != 0 && r == 1 };
            // One that was asked to end isn't started again, however it ends.
            if leaves.is_none() && !f.1.is_null() && !GetPropW(f.1, wide(LEAVES).as_ptr()).is_null() { leaves = Some(Instant::now()); }
            if let Some(t) = leaves { if t.elapsed() > Duration::from_secs(8) { let _ = p.kill(); let _ = p.wait(); break true; } continue; }
            if ok { heard = Instant::now(); } else if heard.elapsed() > SILENCE { let _ = p.kill(); let _ = p.wait(); break false; }
        };
        crate::log("bar ended", &[now() as i64, std::process::id() as i64, good as i64, since.elapsed().as_millis() as i64]); if !good { ended.push(Instant::now()); ended.retain(|t| t.elapsed().as_secs() < 120); } signs::AGAIN.store(!good && ended.len() < 3, SeqCst); bring_back(); if good { return; } if ended.len() >= 3 { set(false); tell("gave up"); return; } tell("ended"); std::thread::sleep(Duration::from_millis(300));
    }
} }

// ---- the bar itself ----

struct Win { h: HWND, isle: Isle, /** Its screen, and whether that isn't the first. */ screen: isize, second: bool, film: bool, shown: bool, cv: Canvas, spots: Vec<(R, Act)>, at: (i32, i32, i32, i32), /** What lies behind it, and for which place that was worked out. */ back: Vec<u32>, for_: (i32, i32, i32, i32, u64) }
impl Win {
    /// Its glass. `r`: its screen.
    fn glaze(&mut self, at: (i32, i32, i32, i32), r: &RECT, p: Option<&(isize, Paper)>, count: u64) {
        let k = (at.0, at.1, at.2, at.3, count); if !c::glass() { self.back = vec![]; self.for_ = (0, 0, 0, 0, 0); return; } let Some(p) = p else { let b = c::bg(); paper::lay(self.cv.pixels(), |_| b); return };
        if self.for_ != k || self.back.len() != (at.2 * at.3) as usize { self.back = p.1.behind(at.0 - r.left, r.bottom - at.1 - at.3, at.2, at.3); self.for_ = k; } let b = &self.back; let bare = c::bg(); paper::lay(self.cv.pixels(), |i| b.get(i).copied().unwrap_or(bare));
    }
}
/// The left button went down on something that can be moved. `on`: it is being moved, not just clicked. `was`: how the programs stood before.
struct Drag { what: Carry, from: (i32, i32), on: bool, was: Vec<String>, /** It comes from the menu: the program, and how often the mouse button was found up since. */ guest: Option<(App, u8)> }
struct All { drag: Option<Drag>, /** The picture that goes along with the mouse, and its half. */ ghost: (HWND, i32), /** What lies on each screen's desktop, how often that was asked, and when Windows' copy of it was made. */ papers: Vec<(isize, Paper)>, count: u64, copied: Option<SystemTime>, bar: Bar, wins: Vec<Win>, pins: Vec<(String, App)>, known: HashMap<isize, (String, App)>, hook: u32, made: u32, over: isize, peek: Option<Peek>, moves: bool, /** Who was in front when the box opened. */ front: isize, /** When the curtains moved last. */ fell: i64, /** Since when nothing is in front. */ lost: i64, /** Where the mouse was a moment ago, on the taskbar. */ trail: Vec<(i64, i32, i32)>, /** Who was in front when somebody began to walk with the keyboard. */ walk: isize, /** When it left the pictures or came nearer last, and how far it was then. */ left: (i64, i32), /** What it is about, and on which screen. */ about: Option<(isize, Act)>, set: Option<SystemTime>, /** Whose picture was asked for since it stands there. */ asked: HashSet<String>, /** The pictures there were. */ pics: HashMap<String, Arc<Pic>> }
thread_local! { static ALL: RefCell<Option<All>> = const { RefCell::new(None) }; }
fn with<T>(f: impl FnOnce(&mut All) -> T) -> Option<T> { ALL.with(|a| a.try_borrow_mut().ok().and_then(|mut a| a.as_mut().map(f))) }
static POST: Mutex<Vec<(String, Pic)>> = Mutex::new(vec![]); static DREW: AtomicU64 = AtomicU64::new(0); static BEATEN: AtomicU64 = AtomicU64::new(0);

/// The pinned ones of the bar. The first time those of Windows' taskbar are taken over, only read. (`bar pins.txt` of 0.10.0 was wrong and isn't read any more.)
fn pins() -> Vec<(String, App)> {
    let w = Who::new(); let named = |w: &Who, a: &App| w.pin(a).unwrap_or_else(|| id_of(&a.how, &a.key));
    if let Ok(s) = std::fs::read_to_string(home().join("bar pinned.txt")) { return s.lines().filter_map(|l| l.split_once('\t')).filter_map(|(n, k)| { let (k, id) = k.split_once('\t').unwrap_or((k, "")); Some((id.to_string(), who::app(k, n)?)) }).map(|(id, a)| (if id.is_empty() { named(&w, &a) } else { id }, a)).collect(); }
    let v: Vec<_> = who::pinned().into_iter().map(|a| (named(&w, &a), a)).collect(); if !v.is_empty() { put(&v); } v
}
fn keep(v: &[(String, App)]) { if !WAITS.load(SeqCst) { put(v); } }
fn put(v: &[(String, App)]) { apps::write(&home().join("bar pinned.txt"), v.iter().map(|(id, a)| format!("{}\t{}\t{id}\n", a.name.replace(['\t', '\n', '\r'], " "), a.key)).collect::<String>().as_bytes()); }
fn bare(exe: &str) -> How { How::Direct { exe: exe.into(), args: String::new(), dir: String::new(), show: 1, link: exe.into() } }
/// How the key of a program begins that Windows says nothing about. No file is called like that.
const NAMELESS: &str = "?program ";
/// Which program a window belongs to. A Store app's window belongs to a frame of Windows, so its own mark comes first.
fn program(h: HWND) -> Option<App> { unsafe {
    use windows::Win32::{Foundation::PROPERTYKEY, UI::Shell::PropertiesSystem::*}; let key = PROPERTYKEY { fmtid: windows::core::GUID::from_u128(0x9f4c2855_9f79_4b39_a8d0_e1d42de1d5f3), pid: 5 };
    let mark = SHGetPropertyStoreForWindow::<IPropertyStore>(windows::Win32::Foundation::HWND(h)).ok().and_then(|s| s.GetValue(&key).ok()).map(|v| v.to_string()).unwrap_or_default();
    let title = { let mut b = [0u16; 128]; let n = GetWindowTextW(h, b.as_mut_ptr(), 128).max(0) as usize; String::from_utf16_lossy(&b[..n]) };
    let made = |key: String, name: String, how: How| Some(App { plain: apps::plain(&name), key, name, how, stamp: 0, pic: None, aside: false, loose: false }); if mark.contains('!') { return made(mark.clone(), title, How::Store(mark)); }
    /* Nobody says which program it is: the window stands there all the same, by its title and with the picture it wears. */ let Some(exe) = who::exe(owner(h)) else { let k = format!("{NAMELESS}{}", owner(h)); return made(k.clone(), title, How::Shell(k)); };
    let name = Path::new(&exe).file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or(title); let how = bare(&exe); made(exe, name, how)
} }
/// The windows a taskbar shows: seen, not a tool, nobody else's.
unsafe extern "system" fn each(h: HWND, l: LPARAM) -> i32 { unsafe {
    let v = &mut *(l as *mut Vec<isize>); let ex = GetWindowLongW(h, GWL_EXSTYLE) as u32; if IsWindowVisible(h) == 0 || ex & WS_EX_APPWINDOW == 0 && (!GetWindow(h, GW_OWNER).is_null() || ex & (WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE) != 0) || GetWindowTextLengthW(h) == 0 { return 1; }
    let mut c = 0u32; DwmGetWindowAttribute(h, DWMWA_CLOAKED as u32, &mut c as *mut _ as _, 4); if c == 0 { v.push(h as isize); } 1
} }
#[cfg(test)]
pub fn windows() -> Vec<isize> { let mut v: Vec<isize> = vec![]; unsafe { EnumWindows(Some(each), &mut v as *mut _ as LPARAM); } v }
/// The picture a window itself wears. A window that hangs is not waited for.
unsafe fn worn(h: HWND, px: i32) -> Option<Pic> { unsafe {
    if h.is_null() { return None; } let ask = |k: u32| { let mut r = 0usize; if SendMessageTimeoutW(h, WM_GETICON, k as usize, 0, SMTO_ABORTIFHUNG | SMTO_BLOCK, 300, &mut r) == 0 { 0 } else { r } };
    let i = [ICON_BIG, ICON_SMALL2].into_iter().map(ask).chain([GCLP_HICON, GCLP_HICONSM].into_iter().map(|k| GetClassLongPtrW(h, k))).find(|i| *i != 0)?; signs::of_icon(i as _, px)
} }
/// How far two pictures of one size are apart, 0 to 255 for each point and colour.
fn apart(a: &Pic, b: &Pic) -> u32 { if (a.w, a.h) != (b.w, b.h) || a.px.is_empty() { return 255; } let d: u64 = a.px.iter().zip(&b.px).map(|(a, b)| (0..4).map(|k| ((a >> (8 * k)) as u8).abs_diff((b >> (8 * k)) as u8) as u64).sum::<u64>()).sum(); (d / (4 * a.px.len() as u64)) as u32 }
/// The picture of a window that wears another one than its program's file has: Kaidō takes on the colours of its theme. Only for programs without a mark of their own, as
/// Windows' taskbar does it. For all others the file's is the finer one.
unsafe fn own_face(id: &str, h: HWND, px: i32) -> Option<Pic> { unsafe {
    if h.is_null() || !id.contains(":\\") { return None; } let p = worn(h, px)?; if p.px.iter().all(|x| *x == 0) { return None; } let file = program(h)?.key;
    // Drawn in the same way from the file's own, in the sizes windows usually have.
    for size in [32, 48, 16, 256, 64, 24] { let mut i = null_mut(); if PrivateExtractIconsW(fixed(&file)?.as_ptr(), 0, size, size, &mut i, null_mut(), 1, 0) != 1 || i.is_null() { return None; } let q = signs::of_icon(i, px); DestroyIcon(i); if q.is_some_and(|q| apart(&p, &q) < 10) { return None; } } Some(p)
} }
/// Whether it is noted as one whose window has the say. True if that is new.
fn wears(id: &str, on: bool) -> bool { let mut w = WORN.lock().unwrap_or_else(|e| e.into_inner()); let i = w.iter().position(|x| x == id); match (i, on) { (None, true) => { if w.len() > 200 { w.clear(); } w.push(id.into()); true } (Some(i), false) => { w.swap_remove(i); true } _ => false } }
/// Looks at the pictures of the windows that changed something. Nothing here waits for them.
fn clothed() { let v = std::mem::take(&mut *DRESSED.lock().unwrap_or_else(|e| e.into_inner())); let Some((to, px, v)) = with(|a| (a.wins.first().map_or(0, |w| w.h as isize), a.wins.first().map_or(28, |w| w.cv.px(FACE)), a.bar.items.iter().filter(|i| i.id.contains(":\\")).filter_map(|i| i.wins.first().filter(|h| v.contains(h)).map(|h| (i.id.clone(), *h, i.app.pic.clone()))).collect::<Vec<_>>())) else { return }; if v.is_empty() { return; }
    std::thread::spawn(move || unsafe { for (id, h, had) in v { match own_face(&id, h as HWND, px) { Some(p) => { wears(&id, true); if had.is_none_or(|o| *o != p) { crate::log("bar picture of a window", &[1]); POST.lock().unwrap_or_else(|e| e.into_inner()).push((id, p)); PostMessageW(to as HWND, NEWS, 0, 0); } } None => if wears(&id, false) { PostMessageW(to as HWND, FACES, 0, 0); } } } });
}
/// A program's file is another one than last time, after an update for example: its picture comes from the file itself. Windows goes on giving the old one for a while.
fn renewed(file: &str, px: i32) -> Option<Pic> {
    static AGES: Mutex<Option<HashMap<String, (SystemTime, bool)>>> = Mutex::new(None); if !file.to_lowercase().ends_with(".exe") { return None; } let t = std::fs::metadata(file).and_then(|m| m.modified()).ok()?;
    { let mut a = AGES.lock().unwrap_or_else(|e| e.into_inner()); let a = a.get_or_insert_with(HashMap::new); if a.len() > 500 { a.clear(); } match a.get_mut(file) { None => { a.insert(file.into(), (t, false)); return None; } Some(x) => { if x.0 != t { *x = (t, true); } if !x.1 { return None; } } } }
    let size = [16, 24, 32, 48, 64, 128, 256].into_iter().find(|s| *s >= px).unwrap_or(256); let mut h = null_mut(); let p = unsafe { if PrivateExtractIconsW(fixed(file)?.as_ptr(), 0, size, size, &mut h, null_mut(), 1, 0) != 1 || h.is_null() { return None; } let p = signs::of_icon(h, size); DestroyIcon(h); p? }; Some(if size == px { p } else { apps::shrink(&p, px) })
}
/// As Windows wants it there: 260 letters, no more.
fn fixed(s: &str) -> Option<[u16; 260]> { let v = wide(s); let mut b = [0u16; 260]; b.get_mut(..v.len())?.copy_from_slice(&v); Some(b) }
/// A program that comes back wears the picture it had, and is asked for a new one all the same: it may have changed meanwhile.
fn pictured(v: &mut [Item], pics: &HashMap<String, Arc<Pic>>, asked: &mut HashSet<String>) { asked.retain(|a| v.iter().any(|i| i.id == *a)); for i in v { if i.app.pic.is_none() { i.app.pic = pics.get(&i.id).cloned(); } } }
/// Looks again which windows there are. True if anything changed.
fn look() -> bool { if dragged() { return false; } unsafe {
    let mut v: Vec<isize> = vec![]; EnumWindows(Some(each), &mut v as *mut _ as LPARAM); v.reverse(); in_order(&mut v); let f = GetForegroundWindow() as isize;
    // Asked outside of `with`: Windows may hand over other messages meanwhile, and they need it too.
    let new: Vec<isize> = with(|a| { a.known.retain(|h, _| v.contains(h)); v.iter().copied().filter(|h| !a.known.contains_key(h)).collect::<Vec<_>>() }).unwrap_or_default(); let new: Vec<(isize, (String, App))> = if new.is_empty() { vec![] } else { let w = Who::new(); new.into_iter().filter_map(|h| { let p = program(h as HWND)?; Some((h, (w.window(h).unwrap_or_else(|| id_of(&p.how, &p.key)), p))) }).collect() };
    with(|a| {
        a.known.extend(new); let mut open = vec![]; for h in &v { if let Some(p) = a.known.get(h) { open.push((*h, p.0.clone(), p.1.clone())); } }
        let new = arrange(&a.bar.items, &a.pins, &open); let front = if v.contains(&f) { f } else if a.wins.iter().any(|w| w.h as isize == f) { a.bar.front } else { 0 };
        // While one window makes room for another, Windows has none in front for a moment. Only when that lasts is it meant.
        let front = if front != 0 || !v.contains(&a.bar.front) || a.lost != 0 && now() - a.lost > (120.0 * crate::per_ms()) as i64 { a.lost = 0; front } else { if a.lost == 0 { a.lost = now(); SetTimer(a.wins[0].h, LOST, 140, None); } a.bar.front }; a.bar.wants.retain(|w| *w != front && v.contains(w)); signs::wanting(a.bar.wants.iter());
        let shape = |i: &[Item]| i.iter().map(|x| (x.id.clone(), x.pinned, x.wins.clone())).collect::<Vec<_>>(); let mut counts = HashMap::new(); for i in &new { let n = i.wins.iter().map(|w| signs::count(&peek::title(*w), &i.app.name)).max().unwrap_or(0); if n > 0 { counts.insert(i.id.clone(), n); } } let changed = counts != a.bar.counts || front != a.bar.front || shape(&new) != shape(&a.bar.items); if changed { crate::log("bar items", &[new.len() as i64, new.iter().filter(|i| i.pinned).count() as i64, new.iter().filter(|i| !i.wins.is_empty()).count() as i64]); } a.bar.counts = counts; a.bar.items = new; pictured(&mut a.bar.items, &a.pics, &mut a.asked); if front != a.bar.front { a.bar.front = front; if a.bar.rod && a.moves { a.fell = now(); SetTimer(a.wins[0].h, FALL, 10, None); } else { a.bar.sway(1.0); } }
        // Pictures that are missing are fetched by others: nothing here waits for a drive.
        let px = a.wins.first().map_or(28, |w| w.cv.px(FACE)); let need: Vec<(String, App, isize)> = a.bar.items.iter().filter(|i| !a.asked.contains(&i.id)).map(|i| (i.id.clone(), App { pic: None, ..i.app.clone() }, i.wins.first().copied().unwrap_or(0))).collect(); if !need.is_empty() { let to = a.wins.first().map_or(0, |w| w.h as isize); for n in &need { a.asked.insert(n.0.clone()); } std::thread::spawn(move || {
            // Windows sometimes has none at the first try, right after a program was put there for example.
            let mut need = need; need.retain(|n| { if n.1.key.starts_with(NAMELESS) { if let Some(p) = worn(n.2 as HWND, px) { POST.lock().unwrap_or_else(|e| e.into_inner()).push((n.0.clone(), p)); PostMessageW(to as HWND, NEWS, 0, 0); } return false; } if n.2 == 0 { /* Closed: it keeps what its window wore last. */ return !WORN.lock().unwrap_or_else(|e| e.into_inner()).contains(&n.0); } match own_face(&n.0, n.2 as HWND, px) { Some(p) => { wears(&n.0, true); POST.lock().unwrap_or_else(|e| e.into_inner()).push((n.0.clone(), p)); PostMessageW(to as HWND, NEWS, 0, 0); false } None => { wears(&n.0, false); true } } }); need.retain(|n| match renewed(&n.1.key, px) { Some(p) => { crate::log("bar picture renewed", &[1]); POST.lock().unwrap_or_else(|e| e.into_inner()).push((n.0.clone(), p)); PostMessageW(to as HWND, NEWS, 0, 0); false } None => true }); if need.is_empty() { return; } for wait in [0, 300, 1000, 3000] { std::thread::sleep(Duration::from_millis(wait)); let got = Mutex::new(HashSet::new()); let just: Vec<App> = need.iter().map(|n| n.1.clone()).collect(); apps::icons(&just, px, &HashSet::new(), |i, p| { got.lock().unwrap_or_else(|e| e.into_inner()).insert(i); POST.lock().unwrap_or_else(|e| e.into_inner()).push((need[i].0.clone(), p)); PostMessageW(to as HWND, NEWS, 0, 0); }); let got = got.into_inner().unwrap_or_default(); crate::log("bar pictures", &[need.len() as i64, got.len() as i64]); let mut i = 0; need.retain(|_| { i += 1; !got.contains(&(i - 1)) }); if need.is_empty() { break; } }
            // None even now: its window has one.
            for (id, _, h) in need { if let Some(p) = worn(h as HWND, px) { crate::log("bar picture worn", &[1]); POST.lock().unwrap_or_else(|e| e.into_inner()).push((id, p)); PostMessageW(to as HWND, NEWS, 0, 0); } }
        }); }
        changed
    }).unwrap_or(false)
} }
/// The clock counts seconds too, if somebody wants that. Then it is woken just after each new one: every half second alone would let it stumble.
static SECONDS: AtomicBool = AtomicBool::new(false);
/// The date has its year, if somebody wants that.
static YEAR: AtomicBool = AtomicBool::new(false);
/// How the date is written.
fn dated(l: words::Lang, year: bool) -> &'static str { use words::Lang::*; match (l, year) { (En, false) => "ddd d MMM", (En, true) => "ddd d MMM yyyy", (Ja | Zh, false) => "M月d日 ddd", (Ja | Zh, true) => "yyyy年M月d日 ddd", (Ko, false) => "M월 d일 ddd", (Ko, true) => "yyyy년 M월 d일 ddd", (_, false) => "ddd d. MMM", (_, true) => "ddd d. MMM yyyy" } }
unsafe fn next_second(h: HWND) { unsafe { if SECONDS.load(SeqCst) { let mut n: SYSTEMTIME = std::mem::zeroed(); windows_sys::Win32::System::SystemInformation::GetLocalTime(&mut n); SetTimer(h, SECOND, 1005 - (n.wMilliseconds as u32).min(999), None); } else { KillTimer(h, SECOND); } } }
/// New time: true if it reads differently now.
fn tells() -> bool { let t = clock(); with(|a| { let n = (a.bar.time.as_str(), a.bar.day.as_str()) != (&t.0, &t.1); (a.bar.time, a.bar.day) = t; n }).unwrap_or(false) }
/// The clock, in the way this PC writes it.
fn clock() -> (String, String) { unsafe { let short = if SECONDS.load(SeqCst) { 0 } else { TIME_NOSECONDS };
    let mut b = [0u16; 80]; let n = GetTimeFormatEx(null(), short, null(), null(), b.as_mut_ptr(), 80); let t = String::from_utf16_lossy(&b[..(n - 1).max(0) as usize]); let l = wide(words::lang().locale()); let f = wide(dated(words::lang(), YEAR.load(SeqCst)));
    let n = GetDateFormatEx(l.as_ptr(), 0, null(), f.as_ptr(), b.as_mut_ptr(), 80, null()); (t, String::from_utf16_lossy(&b[..(n - 1).max(0) as usize]))
} }
static PAPERS: Mutex<Vec<(isize, Paper)>> = Mutex::new(vec![]);
/// Works out the glass again, on a thread of its own.
fn papers() { let Some((to, v)) = with(|a| { a.copied = paper::changed(); let mut v: Vec<(isize, (i32, i32, i32, i32), i32)> = vec![]; for w in &a.wins { if !v.iter().any(|x| x.0 == w.screen) { let r = area(w.screen); v.push((w.screen, (r.left, r.top, r.right - r.left, r.bottom - r.top), 160)); } } (a.wins.first().map_or(0, |w| w.h as isize), v) }) else { return };
    std::thread::spawn(move || unsafe { let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_APARTMENTTHREADED); let p = paper::all(&v); *PAPERS.lock().unwrap_or_else(|e| e.into_inner()) = p; PostMessageW(to as HWND, PAPER, 0, 0); windows::Win32::System::Com::CoUninitialize(); }); }
/// Colours, glass and language stand in Noren's settings. True if they changed.
fn settings() -> bool { let f = home().join("set.txt"); let at = std::fs::metadata(&f).and_then(|m| m.modified()).ok(); if with(|a| a.set == at && at.is_some()).unwrap_or(true) { return false; } with(|a| a.set = at);
    let s = std::fs::read_to_string(&f).unwrap_or_default(); let said = |k: &str| s.lines().find_map(|l| l.strip_prefix(k)).unwrap_or_default().trim().to_string(); words::load(&s); c::load(&s); c::wear(c::named(&said("colours="))); c::tune(if crate::see_through() { said("glass=").parse().unwrap_or(5).min(c::CLEAR) } else { 0 });
    let style = Style::of(&s); let rod = style != Style::Islands; ROD.store(rod, SeqCst); with(|a| { a.moves = said("moves=") != "0"; SECONDS.store(said("seconds=") == "1", SeqCst); YEAR.store(said("year=") == "1", SeqCst); music::want(said("music=") != "0"); weather::want(said("weather=") == "1"); a.bar.wood = style == Style::Wood; a.bar.veil = said("veil=").parse().unwrap_or(0).min(VEILS); if a.bar.rod != rod { a.bar.rod = rod; for w in &mut a.wins { w.shown = false; } } }); true }
/// Windows gives a window that isn't active a plain grey in place of its glass. Ours never is, so it is told so, and only a change counts.
unsafe fn fresh(h: HWND) { unsafe { DefWindowProcW(h, WM_NCACTIVATE, 0, -1); DefWindowProcW(h, WM_NCACTIVATE, 1, -1); } }
unsafe fn dress(h: HWND) { unsafe {
    let flat = ROD.load(SeqCst) && with(|a| a.wins.iter().any(|w| w.h == h && w.isle == Isle::Apps)).unwrap_or(false);
    let e = c::edge(); let e = if flat { 0xffff_fffe } else { (e & 0xff) << 16 | e & 0xff00 | e >> 16 }; /* The taskbar itself has a glass of its own, see `paper.rs`: Windows' own comes and goes there. */ let own = with(|a| a.wins.iter().any(|w| w.h == h && w.isle != Isle::Box)).unwrap_or(false); let g = c::glass() && !own; for (k, v) in [(34u32, e), (33, if flat { 1 } else { 2 }), (20, c::now().dark as u32), (38, if g { 3 } else { 1 })] { DwmSetWindowAttribute(h, k, &v as *const _ as _, 4); }
    let m = if g { -1 } else { 0 }; DwmExtendFrameIntoClientArea(h, &MARGINS { cxLeftWidth: m, cxRightWidth: m, cyTopHeight: m, cyBottomHeight: m }); fresh(h);
} }
/// Puts every island in its place and draws it.
fn place() { unsafe {
    let t = now(); let screens: Vec<(isize, bool)> = with(|a| a.wins.iter().filter(|w| w.isle == Isle::Apps).map(|w| (w.screen, w.second)).collect()).unwrap_or_default(); let mut moves = vec![];
    for (s, second) in screens { let r = area(s); /* It was just taken away. */ if r.right <= r.left { continue; } let (mut dx, mut dy) = (96, 96); GetDpiForMonitor(s as HMONITOR, MDT_EFFECTIVE_DPI, &mut dx, &mut dy); let k = dx as f32 / 96.0; let room = room(s, k);
    moves.extend(with(|a| { let All { bar, wins, over, papers, count, .. } = a; let paper = papers.iter().find(|p| p.0 == s); let hot = if *over == s { bar.hot } else { None }; let was = std::mem::replace(&mut bar.hot, hot); bar.ways = bar.items.iter().map(|i| signs::way(&i.wins)).collect(); bar.notes = bar.items.iter().map(|i| signs::note(&i.wins)).collect(); let whole = (r.right - r.left) as f32 / k; let mut side = 0.0; let mut v = vec![]; bar.tight = whole < 1150.0;
        for i in [Isle::Clock, Isle::Apps] { let Some(w) = wins.iter_mut().find(|w| w.isle == i && w.screen == s) else { continue }; w.cv.set_scale(k); if bar.rod && i == Isle::Clock { side = bar.beside(second, &mut w.cv); w.spots.clear(); continue; }
            if bar.rod { bar.wide(i, second, &mut w.cv, whole - side - 16.0); let (ww, hh) = (r.right - r.left, w.cv.px(room)); let at = (r.left, r.bottom - hh, ww, hh); w.cv.resize(ww, hh); w.spots = bar.draw(i, second, &mut w.cv); w.glaze(at, &r, paper, *count); if at != w.at { w.at = at; v.push((w.h, at)); } continue; }
            let wide = bar.wide(i, second, &mut w.cv, whole - 2.0 * side - 32.0); if i == Isle::Clock { side = wide; }
            let (ww, hh, low) = ((wide * k).round() as i32, w.cv.px(HIGH - ROOM + room), w.cv.px(3.0)); let x = match i { Isle::Clock => r.right - w.cv.px(8.0) - ww, _ => (r.left + r.right - ww) / 2 }; let at = (x, r.bottom - low - hh, ww, hh); w.cv.resize(ww, hh); w.spots = bar.draw(i, second, &mut w.cv); w.glaze(at, &r, paper, *count); if at != w.at { w.at = at; v.push((w.h, at)); } } 
        // The box stands above its arrow, on the first screen.
        if !second { let arrow = wins.iter().filter(|w| w.screen == s && w.isle != Isle::Box).find_map(|w| w.spots.iter().find(|q| q.1 == Act::More).map(|q| (w.at.0 + q.0.x + q.0.w / 2, w.at.1))); if arrow.is_none() && std::mem::take(&mut bar.open) { for w in wins.iter_mut().filter(|w| w.isle == Isle::Box) { w.shown = false; } } crate::log("arrow", &[arrow.map_or(-1, |a| a.0 as i64)]); let at = |t: Act| wins.iter().filter(|w| w.screen == s).find_map(|w| w.spots.iter().find(|q| q.1 == t).map(|q| (w.at.0 + q.0.x + q.0.w / 2) as i64)).unwrap_or(-1); crate::log("tongue at", &[at(Act::Tongue), at(Act::Way), at(Act::Quick), at(Act::Clock)]);
            if let Some(w) = wins.iter_mut().find(|w| w.isle == Isle::Box) { w.spots.clear(); if let (true, Some((mid, top))) = (bar.open, arrow) { w.cv.set_scale(k); let wide = bar.wide(Isle::Box, false, &mut w.cv, 0.0); let (ww, hh, g) = (w.cv.px(wide), w.cv.px(bar.box_high()), w.cv.px(8.0)); let at = ((mid - ww / 2).clamp(r.left + g, (r.right - g - ww).max(r.left + g)), (top - g - hh).max(r.top), ww, hh); w.cv.resize(ww, hh); w.spots = bar.draw(Isle::Box, false, &mut w.cv); if at != w.at { w.at = at; v.push((w.h, at)); } } } }
        bar.hot = was; v }).unwrap_or_default()); }
    for (h, (x, y, w, hh)) in moves { SetWindowPos(h, HWND_TOPMOST, x, y, w, hh, SWP_NOACTIVATE); } show(); let said: Vec<HWND> = with(|a| a.wins.iter().map(|w| w.h).collect()).unwrap_or_default(); for h in said { access::drawn_in(h, || with(|a| in_words(a, h)).flatten()); } let _ = DREW.fetch_add(1, SeqCst); crate::log("bar", &[t, now()]);
} }
/// How high it is on this screen, in points: as high as the room Windows keeps free there. Windows 11 keeps 48, Windows 10 40 or, with small buttons, 30. If it keeps none, because the taskbar hides, 48.
fn room(s: isize, k: f32) -> f32 { unsafe { let mut m: MONITORINFO = std::mem::zeroed(); m.cbSize = size_of::<MONITORINFO>() as u32; if GetMonitorInfoW(s as HMONITOR, &mut m) == 0 { return ROOM; } high((m.rcMonitor.bottom - m.rcWork.bottom) as f32 / k) } }
fn high(free: f32) -> f32 { if (29.5..=60.5).contains(&free) { free } else { ROOM } }
/// The screens where a maximised window reaches down to the edge, because Windows' taskbar is to hide by itself. There ours goes away as well, and comes when the mouse touches the edge.
static LOW: Mutex<Vec<isize>> = Mutex::new(vec![]);
/// Whether somebody wants the bar on such a screen just now.
fn near(s: isize) -> bool { let r = area(s); let mut p = POINT { x: 0, y: 0 }; unsafe { GetCursorPos(&mut p); } with(|a| { let w = a.wins.iter().find(|w| w.screen == s && w.isle == Isle::Apps); let there = w.is_some_and(|w| !w.film); there && (a.bar.ring.is_some() && w.is_some_and(|w| !w.second) || a.bar.open && w.is_some_and(|w| !w.second) || a.about.is_some_and(|x| x.0 == s) || a.drag.is_some()) || at_edge((p.x, p.y), (r.left, r.top, r.right, r.bottom), if there { w.map_or(2, |w| r.bottom - w.at.1) } else { 2 }) }).unwrap_or(false) }
fn at_edge(p: (i32, i32), r: (i32, i32, i32, i32), high: i32) -> bool { p.0 >= r.0 && p.0 < r.2 && p.1 >= r.3 - high && p.1 < r.3 }
fn area(s: isize) -> RECT { unsafe { let mut m: MONITORINFO = std::mem::zeroed(); m.cbSize = size_of::<MONITORINFO>() as u32; GetMonitorInfoW(s as HMONITOR, &mut m); m.rcMonitor } }
fn show() { with(|a| for w in &mut a.wins { unsafe { let d = GetDC(w.h); let r = w.cv.full(); w.cv.onto(d, r); ReleaseDC(w.h, d); } }); }
/// Overlays of graphics drivers, wallpapers and the like lay a window as large as the screen over or under everything, and nobody sees it. On an empty desktop it is the uppermost one, and would pass for a film.
/// A film or a game belongs on a taskbar, or somebody is using it just now.
unsafe fn unseen(h: HWND) -> bool { unsafe { let ex = GetWindowLongW(h, GWL_EXSTYLE) as u32; let mut a = 255u8; let mut how = 0u32; let drawn = ex & WS_EX_LAYERED == 0 || GetLayeredWindowAttributes(h, null_mut(), &mut a, &mut how) != 0; helper(ex, !GetWindow(h, GW_OWNER).is_null(), drawn, how & LWA_ALPHA != 0 && a == 0, GetForegroundWindow() == h) } }
/// `ex`: its kind. `drawn`: not a see-through picture of its own. `clear`: made invisible as a whole.
fn helper(ex: u32, owned: bool, drawn: bool, clear: bool, front: bool) -> bool { clear || !front && (!drawn || ex & WS_EX_APPWINDOW == 0 && (owned || ex & (WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE) != 0)) }
/// A film or a game fills the first screen: then nothing of ours is there. The uppermost window of any size counts, whoever is in front.
unsafe extern "system" fn film_(h: HWND, l: LPARAM) -> i32 { unsafe {
    let f = &mut *(l as *mut (RECT, u32, u8)); let mut r: RECT = std::mem::zeroed(); if IsWindowVisible(h) == 0 || IsIconic(h) != 0 || GetWindowLongW(h, GWL_EXSTYLE) as u32 & WS_EX_TRANSPARENT != 0 || GetWindowRect(h, &mut r) == 0 { return 1; } let s = f.0;
    let (w, hh) = (r.right.min(s.right) - r.left.max(s.left), r.bottom.min(s.bottom) - r.top.max(s.top)); if w < 300 || hh < 300 { return 1; } let mut c = 0u32; DwmGetWindowAttribute(h, DWMWA_CLOAKED as u32, &mut c as *mut _ as _, 4); let p = owner(h); if c != 0 || p == std::process::id() || unseen(h) { return 1; }
    let mut b = [0u16; 32]; let n = GetClassNameW(h, b.as_mut_ptr(), 32).max(0) as usize; let n = String::from_utf16_lossy(&b[..n]); if n.starts_with("Noren-") || p == f.1 && n != "CabinetWClass" { return 1; }
    // A maximised window with its title fills the screen too if Windows' taskbar hides by itself. That is no film.
    if r.left <= s.left && r.top <= s.top && r.right >= s.right && r.bottom >= s.bottom { f.2 = if IsZoomed(h) != 0 && GetWindowLongW(h, GWL_STYLE) as u32 & WS_CAPTION == WS_CAPTION { 2 } else { 1 }; } 0
} }
/// Every screen by itself: a film on one leaves the other alone.
fn film() { unsafe { let mut screens: Vec<isize> = with(|a| a.wins.iter().map(|w| w.screen).collect()).unwrap_or_default(); screens.dedup(); let o = owner(theirs());
    for s in screens { let mut f = (area(s), o, 0u8); EnumWindows(Some(film_), &mut f as *mut _ as LPARAM); { let mut v = LOW.lock().unwrap_or_else(|e| e.into_inner()); v.retain(|x| *x != s); if f.2 == 2 { v.push(s); SetTimer(with(|a| a.wins[0].h).unwrap_or(null_mut()), EDGE, 100, None); } } let away_all = f.2 == 1 || f.2 == 2 && !near(s); let v = with(|a| { let (rod, open) = (a.bar.rod, a.bar.open); a.wins.iter_mut().filter(|w| w.screen == s).filter_map(|w| { let new = w.film != away_all || !w.shown; w.film = away_all; w.shown = true; new.then_some((w.h, away_all || rod && w.isle == Isle::Clock || !open && w.isle == Isle::Box)) }).collect::<Vec<_>>() }).unwrap_or_default(); if v.is_empty() { continue; }
        for (h, away) in v { /* Before it is seen: a window that gets its glass afterwards stays grey. */ if !away { dress(h); } SetWindowPos(h, HWND_TOPMOST, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | if away { SWP_HIDEWINDOW } else { SWP_SHOWWINDOW }); if !away { fresh(h); } } if !away_all { show(); } } } }
/// Two islands on every screen where Windows has a taskbar: only there is room for them.
fn screens() -> bool { unsafe {
    let first = MonitorFromPoint(POINT { x: 0, y: 0 }, MONITOR_DEFAULTTOPRIMARY) as isize; let mut want = vec![first]; for b in bars() { let s = MonitorFromWindow(b, MONITOR_DEFAULTTONEAREST) as isize; if !want.contains(&s) { want.push(s); } }
    let have = with(|a| a.wins.iter().filter(|w| w.isle == Isle::Apps).map(|w| w.screen).collect::<Vec<_>>()).unwrap_or_default(); if have.first() == want.first() && { let (mut a, mut b) = (have.clone(), want.clone()); a.sort_unstable(); b.sort_unstable(); a == b } { return false; }
    // The windows of the first screen stay the same ones whatever happens: messages come to them.
    let gone = with(|a| { for w in a.wins.iter_mut().filter(|w| !w.second) { w.screen = first; w.shown = false; } let g: Vec<HWND> = a.wins.iter().filter(|w| w.second && !want[1..].contains(&w.screen)).map(|w| w.h).collect(); a.wins.retain(|w| !g.contains(&w.h)); g }).unwrap_or_default(); for h in gone { DestroyWindow(h); }
    for s in &want[1..] { if with(|a| a.wins.iter().any(|w| w.screen == *s)).unwrap_or(true) { continue; } let v = pair(*s, true); with(|a| a.wins.extend(v)); } true
} }
unsafe fn pair(screen: isize, second: bool) -> Vec<Win> { unsafe { [Isle::Apps, Isle::Clock, Isle::Box].into_iter().filter(|i| !second || *i != Isle::Box).filter_map(|isle| { let h = CreateWindowExW(WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE, wide(&class()).as_ptr(), wide("Noren").as_ptr(), WS_POPUP, 0, 0, 10, 10, null_mut(), null_mut(), GetModuleHandleW(null()), null()); (!h.is_null()).then(|| Win { h, isle, screen, second, film: false, shown: false, cv: { let mut c = Canvas::new(1.0); c.most = 12; c }, spots: vec![], at: (0, 0, 0, 0), back: vec![], for_: (0, 0, 0, 0, 0) }) }).collect() } }

/// Shows what the mouse rests on: the windows of a program, or a name. Nothing of it takes the front.
unsafe fn peep() { unsafe {
    let Some((a, s)) = with(|a| a.bar.hot.map(|h| (h, a.over))).flatten() else { return }; let first = with(|a| a.wins[0].h).unwrap_or(null_mut()); if with(|x| x.about == Some((s, a))).unwrap_or(true) { return; }
    let (name, wins, pic) = with(|x| match a { Act::Item(i) => x.bar.items.get(i).map_or((String::new(), vec![], None), |i| (i.app.name.clone(), i.wins.clone(), i.app.pic.clone())), Act::Sign(i) => (x.bar.signs.get(i).map(|s| s.tip.replace(['\r', '\n'], "  ")).unwrap_or_default(), vec![], None), Act::Tongue | Act::Way => (x.bar.tongue.name.clone(), vec![], None), Act::Quick => (x.bar.levels(false), vec![], None), Act::Music => (x.bar.song.as_ref().map(|s| s.line()).unwrap_or_default(), vec![], None), Act::Weather => (x.bar.sky.as_ref().map(|s| s.line()).unwrap_or_default(), vec![], None), _ => (String::new(), vec![], None) }).unwrap_or_default();
    if name.is_empty() { shut(); return; } let cards: Vec<Card> = wins.iter().map(|w| Card { win: *w, title: peek::title(*w), away: IsIconic(*w as HWND) != 0 }).collect();
    if with(|x| x.peek.is_none()).unwrap_or(true) { let h = CreateWindowExW(WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE, wide(&class()).as_ptr(), wide("Noren").as_ptr(), WS_POPUP, 0, 0, 10, 10, null_mut(), null_mut(), GetModuleHandleW(null()), null()); if h.is_null() { return; } dress(h); with(|x| x.peek = Some(Peek::new(h))); }
    let r = area(s); let done = with(|x| { let w = x.wins.iter().find(|w| w.screen == s && w.spots.iter().any(|q| q.1 == a))?; let q = w.spots.iter().find(|q| q.1 == a)?.0; let (mid, top, k) = (w.at.0 + q.x + q.w / 2, w.at.1 + q.y, w.cv.scale); let p = x.peek.as_mut()?; p.cv.set_scale(k); (p.name, p.cards, p.pic, p.hot) = (name, cards, pic, None);
        let g = p.cv.px(8.0); let (w, h) = p.size(r.right - r.left - 2 * g); p.cv.resize(w, h); let v = p.draw(); p.at = ((mid - w / 2).clamp(r.left + g, (r.right - g - w).max(r.left + g)), top - g - h, w, h); x.about = Some((s, a)); x.left = (0, 0); p.live(&v); Some((p.h, p.at)) }).flatten();
    let Some((h, (x, y, w, hh))) = done else { return }; SetWindowPos(h, HWND_TOPMOST, x, y, w, hh, SWP_NOACTIVATE | SWP_SHOWWINDOW); fresh(h); with(|x| if let Some(p) = &mut x.peek { let d = GetDC(p.h); let r = p.cv.full(); p.cv.onto(d, r); ReleaseDC(p.h, d); }); SetTimer(first, AWAY, 120, None); crate::log("peek", &[wins.len() as i64]);
} }
/// What it says changed while it is there.
unsafe fn anew() { unsafe { with(|a| a.about = None); peep(); } }
unsafe fn shut() { unsafe { let (h, first) = with(|a| { a.about = None; let f = a.wins[0].h; (a.peek.as_mut().map_or(null_mut(), |p| { p.still(); p.h }), f) }).unwrap_or((null_mut(), null_mut())); KillTimer(first, AWAY); KillTimer(first, REST); if !h.is_null() { ShowWindow(h, SW_HIDE); } } }
/// The pinned ones as they stand on the taskbar, and written down that way.
fn sorted(a: &mut All) { let All { pins, bar, .. } = a; pins.sort_by_key(|p| bar.items.iter().position(|i| i.id == p.0).unwrap_or(usize::MAX)); keep(pins); }

// ---- moving by hand ----

fn dragged() -> bool { with(|a| a.drag.as_ref().is_some_and(|d| d.on)).unwrap_or(false) }
/// From here on the mouse is heard wherever it goes, until the button is let go.
unsafe fn take_up(h: HWND, u: Option<Act>) { unsafe {
    let mut p = POINT { x: 0, y: 0 }; GetCursorPos(&mut p); /* An older Esc isn't meant. A short one while the hand rests still counts at its next move, or when it lets go. */ GetAsyncKeyState(VK_ESCAPE as i32); if with(|a| { let what = match u { Some(Act::Item(i)) => a.bar.items.get(i).map(|x| Carry::Item(x.id.clone())), Some(Act::Sign(i)) => a.bar.signs.get(i).map(|s| Carry::Sign(s.key())), _ => None }; a.drag = what.map(|what| Drag { what, from: (p.x, p.y), on: false, was: a.bar.items.iter().map(|i| i.id.clone()).collect(), guest: None }); a.drag.is_some() }).unwrap_or(false) { SetCapture(h); }
} }
/// The mouse moved with the button down. False: nothing is carried, or not far enough yet to be meant.
unsafe fn carry(h: HWND, w: WPARAM) -> bool { unsafe {
    let Some((on, from, k)) = with(|a| a.drag.as_ref().map(|d| (d.on, d.from, a.wins[0].cv.scale))).flatten() else { return false }; let mut p = POINT { x: 0, y: 0 }; GetCursorPos(&mut p);
    if w & 1 == 0 || GetAsyncKeyState(VK_ESCAPE as i32) != 0 { let was = drop_it(false); if GetCapture() == h { ReleaseCapture(); } return was; }
    if !on { if ((p.x - from.0).abs().max((p.y - from.1).abs()) as f32) < 7.0 * k { return false; } with(|a| { if let Some(d) = &mut a.drag { d.on = true; a.bar.carry = Some(d.what.clone()); } a.bar.hot = None; a.bar.down = None; }); shut(); ghost(); place(); crate::log("drag", &[p.x as i64, p.y as i64]); }
    let (at, half) = with(|a| a.ghost).unwrap_or((null_mut(), 0)); if !at.is_null() { SetWindowPos(at, HWND_TOPMOST, p.x - half, p.y - half, 0, 0, SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW); }
    let (new, open) = aim(p.x, p.y); if open { boxes(true); } else if new { place(); } true
} }
/// Whatever is carried stands at once where it would be put down. Says whether it moved, and whether the box should open.
fn aim(x: i32, y: i32) -> (bool, bool) { with(|a| { let All { bar, wins, drag, .. } = a; let Some(d) = drag else { return (false, false) }; let inside = |w: &Win| x >= w.at.0 && x < w.at.0 + w.at.2 && y >= w.at.1 && y < w.at.1 + w.at.3;
    match &d.what {
        Carry::Item(id) => { let Some(w) = wins.iter().filter(|w| w.isle == Isle::Apps).find(|w| { let r = area(w.screen); x >= r.left && x < r.right && y >= r.top && y < r.bottom }) else { return (false, false) }; let to = w.spots.iter().filter(|s| matches!(s.1, Act::Item(_)) && x >= w.at.0 + s.0.right()).count(); (bar.put_item(id, to), false) }
        Carry::Sign(key) => {
            if let Some(w) = wins.iter().find(|w| w.isle == Isle::Box && bar.open && inside(w)) { let k = w.cv.scale; let cell = |v: i32| ((v as f32 / k - RIM) / CELL).max(0.0) as usize; return (bar.put_sign(*key, false, cell(y - w.at.1) * ROW + cell(x - w.at.0).min(ROW - 1)), false); }
            let Some(w) = wins.iter().find(|w| w.isle != Isle::Box && !w.second && inside(w) && w.spots.iter().any(|s| s.1 == Act::More)) else { return (false, false) }; let Some(more) = w.spots.iter().find(|s| s.1 == Act::More).map(|s| s.0) else { return (false, false) }; let x = x - w.at.0;
            // Over the arrow it goes into the box, and that opens.
            if x >= more.right() { (bar.put_sign(*key, true, ((x - more.right()) as f32 / (SIGN * w.cv.scale)) as usize), false) } else if x >= more.x { let was = bar.signs.iter().any(|s| s.key() == *key && s.shown); (was && bar.put_sign(*key, false, usize::MAX), !bar.open) } else { (false, false) }
        }
    } }).unwrap_or((false, false)) }
/// Puts a square picture on a layered window, its middle at `m`.
pub unsafe fn float(h: HWND, p: &Pic, m: POINT) { unsafe {
    let s = p.w;
    let mut f: BITMAPINFO = std::mem::zeroed(); f.bmiHeader = BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: s, biHeight: -s, biPlanes: 1, biBitCount: 32, ..std::mem::zeroed() }; let mut bits = null_mut(); let dc = CreateCompatibleDC(null_mut()); let b = CreateDIBSection(dc, &f, DIB_RGB_COLORS, &mut bits, null_mut(), 0); if b.is_null() { DeleteDC(dc); return; }
    let n = p.px.len().min((s * s) as usize); std::ptr::copy_nonoverlapping(p.px.as_ptr(), bits as *mut u32, n); let old = SelectObject(dc, b as _); let bl = BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, BlendFlags: 0, SourceConstantAlpha: 235, AlphaFormat: AC_SRC_ALPHA as u8 };
    UpdateLayeredWindow(h, null_mut(), &POINT { x: m.x - s / 2, y: m.y - s / 2 }, &SIZE { cx: s, cy: s }, dc, &POINT { x: 0, y: 0 }, 0, &bl, ULW_ALPHA); SelectObject(dc, old); DeleteObject(b as _); DeleteDC(dc);
} }
/// Its picture, on a window of its own that no click ever meets.
unsafe fn ghost() { unsafe {
    let Some((p, s)) = with(|a| { let (w, bar) = (&a.wins[0], &a.bar); match bar.carry.as_ref()? { Carry::Item(id) => Some((bar.items.iter().find(|i| i.id == *id)?.app.pic.clone()?, w.cv.px(FACE + 4.0))), Carry::Sign(k) => Some((bar.signs.iter().find(|s| s.key() == *k)?.pic.clone()?, w.cv.px(FINE + 4.0))) } }).flatten() else { return }; let p = if p.w == s { Pic { w: p.w, h: p.h, px: p.px.clone() } } else { apps::shrink(&p, s) };
    let h = with(|a| a.ghost.0).unwrap_or(null_mut()); let h = if h.is_null() { CreateWindowExW(WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_LAYERED | WS_EX_TRANSPARENT, wide(&class()).as_ptr(), wide("Noren").as_ptr(), WS_POPUP, 0, 0, 1, 1, null_mut(), null_mut(), GetModuleHandleW(null()), null()) } else { h }; if h.is_null() { return; } with(|a| a.ghost = (h, s / 2));
    let mut m = POINT { x: 0, y: 0 }; GetCursorPos(&mut m); float(h, &p, m);
} }
/// Put down, or let go with nothing changed. False: nothing was carried, so it was a click.
unsafe fn drop_it(put: bool) -> bool { unsafe {
    let Some(d) = with(|a| a.drag.take()).flatten() else { return false }; if !d.on { return false; } let put = put && GetAsyncKeyState(VK_ESCAPE as i32) == 0; let g = with(|a| a.ghost.0).unwrap_or(null_mut()); if !g.is_null() { ShowWindow(g, SW_HIDE); }
    // One from the menu is pinned with this. Not put down, it goes again with the next look.
    if let (Some((app, _)), Carry::Item(id), true) = (&d.guest, &d.what, put) { let new = who::lasting(id, app); with(|a| if !a.pins.iter().any(|p| p.0 == *id) { a.pins.push((id.clone(), new)); }); }
    with(|a| { a.bar.carry = None; match (&d.what, put) { (Carry::Item(_), true) => sorted(a), (Carry::Item(_), false) => { if d.guest.is_some() { a.bar.items.retain(|i| d.was.contains(&i.id)); } a.bar.items.sort_by_key(|i| d.was.iter().position(|w| *w == i.id)); } (Carry::Sign(_), true) => signs::keep(a.bar.signs.iter().map(|s| (s.name.clone(), s.shown)).collect()), _ => {} } a.bar.signs = signs::all(); a.front = GetForegroundWindow() as isize; });
    // The button that was held isn't a click elsewhere, and Esc was meant for this alone.
    for k in [VK_LBUTTON, VK_RBUTTON, VK_ESCAPE] { GetAsyncKeyState(k as i32); } look(); place(); film(); crate::log("dropped", &[put as i64]); true
} }

/// What the menu asks about a program, or wants done with it, as "key, tab, name". 0: no answer, or it can't stand here. Otherwise 1, and 2 if it is pinned.
const HAS: usize = 0x4e70; const PIN: usize = 0x4e71; const UNPIN: usize = 0x4e72;
unsafe fn guest(from: HWND, l: LPARAM) -> LRESULT { unsafe {
    if l == 0 || WAITS.load(SeqCst) || with(|a| a.drag.is_some() || a.wins.is_empty()).unwrap_or(true) { return 0; } let mut b = [0u16; 80]; let n = GetClassNameW(from, b.as_mut_ptr(), 80).max(0) as usize; if String::from_utf16_lossy(&b[..n]) != crate::class() { return 0; }
    let c = &*(l as *const windows_sys::Win32::System::DataExchange::COPYDATASTRUCT); if !(GUEST..=UNPIN).contains(&c.dwData) || c.lpData.is_null() || c.cbData > 65536 { return 0; } let v: Vec<u16> = (0..c.cbData as usize / 2).map(|i| (c.lpData as *const u16).add(i).read_unaligned()).collect(); let s = String::from_utf16_lossy(&v);
    let Some(app) = s.split_once('\t').and_then(|(k, n)| who::app(k, n)) else { return 0 }; let id = Who::new().pin(&app).unwrap_or_else(|| id_of(&app.how, &app.key)); let there = with(|a| a.pins.iter().any(|p| p.0 == id)).unwrap_or(false);
    if c.dwData != GUEST { if c.dwData != HAS && (c.dwData == PIN) != there { pin(&id, &app, !there); return 1 + !there as LRESULT; } return 1 + there as LRESULT; } shut(); GetAsyncKeyState(VK_ESCAPE as i32); GetAsyncKeyState(VK_LBUTTON as i32);
    with(|a| { let was: Vec<String> = a.bar.items.iter().map(|i| i.id.clone()).collect(); if !was.contains(&id) { a.bar.items.push(Item { id: id.clone(), app: app.clone(), pinned: false, wins: vec![] }); } a.bar.hot = None; a.bar.down = None; a.bar.carry = Some(Carry::Item(id.clone())); a.drag = Some(Drag { what: Carry::Item(id), from: (0, 0), on: true, was, guest: Some((app, 0)) }); }); place(); crate::log("guest", &[now()]); 1
} }
/// Pins it behind the others, or takes it off. One that is open stays until it is closed.
fn pin(id: &str, app: &App, on: bool) { if on && app.key.starts_with(NAMELESS) { return; } let new = who::lasting(id, app); with(|a| { if on { a.pins.push((id.into(), new)); } else { a.pins.retain(|p| p.0 != id); } sorted(a); }); look(); place(); }
/// The menu's side of it. None: our taskbar isn't there, and Windows' own lets nobody pin. It may be busy, and a right-click doesn't wait for long.
fn ask_about(what: usize, key: &str, name: &str, ms: u32) -> Option<isize> { if cfg!(test) || !wanted() { return None; } unsafe {
    let (h, from) = (FindWindowW(wide(&class()).as_ptr(), null()), FindWindowW(wide(&crate::class()).as_ptr(), null())); if h.is_null() || from.is_null() { return None; } let v: Vec<u16> = format!("{key}\t{name}").encode_utf16().collect(); let t = now();
    let c = windows_sys::Win32::System::DataExchange::COPYDATASTRUCT { dwData: what, cbData: v.len() as u32 * 2, lpData: v.as_ptr() as _ }; let mut r = 0usize; let ok = SendMessageTimeoutW(h, WM_COPYDATA, from as WPARAM, &c as *const _ as LPARAM, SMTO_ABORTIFHUNG | SMTO_BLOCK, ms, &mut r) != 0; crate::log("asked", &[what as i64, r as i64, ((now() - t) as f64 / crate::per_ms() * 1000.0) as i64]); Some(if ok { r as isize } else { 0 })
} }
/// Whether it is pinned there. Without an answer it counts as not: pinning it twice does nothing.
pub fn has(key: &str, name: &str) -> Option<bool> { ask_about(HAS, key, name, 150).map(|r| r == 2) }
/// True if it is as wanted now.
pub fn pinned(key: &str, name: &str, on: bool) -> bool { ask_about(if on { PIN } else { UNPIN }, key, name, 2000) == Some(1 + on as isize) }
fn guested() -> bool { with(|a| a.drag.as_ref().is_some_and(|d| d.guest.is_some())).unwrap_or(false) }
/// Where the menu's hand is now, or what became of it.
unsafe fn held(w: usize, x: i32, y: i32) { unsafe { if !guested() { return; } match w { OVER_IT => if aim(x, y).0 { place(); }, PUT => { aim(x, y); drop_it(true); } _ => { drop_it(false); } } } }
/// The menu ended with a program in hand: nobody says so. Twice in a row without a button down is enough.
unsafe fn forgotten() { unsafe { let up = GetAsyncKeyState(VK_LBUTTON as i32) >= 0 && GetAsyncKeyState(VK_RBUTTON as i32) >= 0; if with(|a| a.drag.as_mut().and_then(|d| d.guest.as_mut()).is_some_and(|g| { g.1 = if up { g.1 + 1 } else { 0 }; g.1 > 2 })).unwrap_or(false) { drop_it(false); } } }

/// Its own messages.
unsafe fn peeked(h: HWND, m: u32, x: i32, y: i32) -> Option<LRESULT> { unsafe {
    if !with(|a| a.peek.as_ref().is_some_and(|p| p.h == h)).unwrap_or(false) { return None; } let again = || { with(|a| if let Some(p) = &mut a.peek { p.draw(); let d = GetDC(p.h); let r = p.cv.full(); p.cv.onto(d, r); ReleaseDC(p.h, d); }); };
    match m {
        WM_PAINT => { let mut s = std::mem::zeroed(); let d = BeginPaint(h, &mut s); with(|a| if let Some(p) = &mut a.peek { let r = p.cv.full(); p.cv.onto(d, r); }); EndPaint(h, &s); Some(0) }
        // Asked only while the mouse is there: otherwise Windows says at once that it left, again and again, and nothing else is ever done.
        WM_MOUSEMOVE | 0x02A3 => { if m == WM_MOUSEMOVE { TrackMouseEvent(&mut TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: h, dwHoverTime: 0 }); } let new = with(|a| a.peek.as_mut().is_some_and(|p| { let o = if m == WM_MOUSEMOVE { p.over(x, y) } else { None }; std::mem::replace(&mut p.hot, o) != o })).unwrap_or(false); if new { again(); } Some(0) }
        WM_LBUTTONUP | WM_MBUTTONUP => { let o = with(|a| a.peek.as_ref().and_then(|p| p.over(x, y))).flatten(); match o { Some(peek::Act::Front(w)) if m == WM_LBUTTONUP => { shut(); to_front(w as HWND); } Some(peek::Act::Front(w) | peek::Act::Close(w)) => { shut(); PostMessageW(w as HWND, WM_CLOSE, 0, 0); } None => {} } Some(0) }
        // The button goes down: nothing yet. The taskbar's own answer to that puts the pictures away, and then the click would land on what lies below.
        WM_LBUTTONDOWN..=WM_MOUSELAST => Some(0),
        WM_MOUSEACTIVATE => Some(MA_NOACTIVATE as LRESULT), WM_ERASEBKGND => Some(1), WM_NCACTIVATE => Some(DefWindowProcW(h, m, 1, -1)), _ => None
    }
} }
fn chord(k: &[u16]) { unsafe { button::keys(k); } }
/// A window with an administrator's rights doesn't let itself be shown or made small by us, Windows refuses it. What its own title bar's menu does it still does when asked.
unsafe fn ask(h: HWND, how: i32, or: u32) { unsafe { if ShowWindowAsync(h, how) == 0 { PostMessageW(h, WM_SYSCOMMAND, or as usize, 0); } } }
unsafe fn to_front(h: HWND) { unsafe { if IsIconic(h) != 0 { ask(h, SW_RESTORE, SC_RESTORE); } if SetForegroundWindow(h) == 0 { SwitchToThisWindow(h, 1); } } }
fn press(i: usize, hand: Hand) { if let Some(k) = with(|a| a.bar.signs.get(i).map(|s| s.key())).flatten() { signs::click(k, hand); } }
/// Opens or shuts the box of the signs.
unsafe fn boxes(on: bool) { unsafe { if !on || !with(|a| a.bar.open).unwrap_or(false) { STAYS_OPEN.store(false, SeqCst); } let Some(first) = with(|a| (a.bar.open != on).then(|| { a.bar.open = on; for w in a.wins.iter_mut().filter(|w| w.isle == Isle::Box) { w.shown = false; } a.front = GetForegroundWindow() as isize; a.wins[0].h })).flatten() else { return };
    for k in [VK_LBUTTON, VK_RBUTTON, VK_ESCAPE] { GetAsyncKeyState(k as i32); } if on { SetTimer(first, BOX, 40, None); } else { KillTimer(first, BOX); } shut();
    /* The keyboard was in it: back to its arrow. */ if !on && with(|a| matches!(a.bar.ring, Some(Act::Sign(i)) if a.bar.signs.get(i).is_some_and(|s| !s.shown))).unwrap_or(false) { stand(Some(Act::More)); } place(); film(); crate::log("box", &[on as i64, GetForegroundWindow() as i64, now()]);
} }
/// Somebody asked a sign in the box for its menu. That menu is a window in front, with many programs: the box stays for it, until a click elsewhere.
static STAYS_OPEN: AtomicBool = AtomicBool::new(false);
/// Whether the box has done its work: a click elsewhere, Esc, or another window came to the front. The menu of a sign belongs to an unseen window, and leaves it there.
unsafe fn elsewhere() -> bool { unsafe {
    let ours = with(|a| a.wins.iter().any(|w| peek::under_mouse(w.h))).unwrap_or(true); let hit = [VK_LBUTTON, VK_RBUTTON].iter().fold(false, |b, k| (GetAsyncKeyState(*k as i32) != 0) | b); /* While the keyboard is in the box, Esc comes to its window. Heard here as well it counted twice on a busy PC: the box was shut, and the taskbar left at once. */ let keys = with(|a| a.bar.ring.is_some() && a.wins.iter().any(|w| w.h == GetForegroundWindow())).unwrap_or(false);
    if hit && !ours || GetAsyncKeyState(VK_ESCAPE as i32) != 0 && !keys { return true; }
    if STAYS_OPEN.load(SeqCst) { return false; } let f = GetForegroundWindow(); let mut r: RECT = std::mem::zeroed(); with(|a| a.front).is_some_and(|x| x != f as isize) && !f.is_null() && IsWindowVisible(f) != 0 && GetWindowRect(f, &mut r) != 0 && r.right - r.left > 40 && r.bottom - r.top > 40
} }
unsafe fn does(h: HWND, a: Act, again: bool) { unsafe { if !matches!(a, Act::More | Act::Sign(_)) { boxes(false); } match a {
    Act::Start => { let m = FindWindowW(wide(&crate::class()).as_ptr(), null()); if m.is_null() { std::thread::spawn(|| { let _ = launch::run(&std::env::current_exe().unwrap_or_default().to_string_lossy(), ""); }); } else { AllowSetForegroundWindow(owner(m)); PostMessageW(m, button::CLICK, MonitorFromWindow(h, MONITOR_DEFAULTTOPRIMARY) as usize, !ROD.load(SeqCst) as isize); } }
    Act::Item(i) => { let Some((it, front)) = with(|a| a.bar.items.get(i).cloned().map(|i| (i, a.bar.front))).flatten() else { return }; match if again { Click::Open } else { clicked(&it.wins, front) } { Click::Front(h) => to_front(h as HWND), Click::Away(h) => ask(h as HWND, SW_MINIMIZE, SC_MINIMIZE), Click::Open => { std::thread::spawn(move || if launch::start(&it.app.how, false).is_err() { tell("start"); }); } } }
    Act::More => { let on = with(|a| a.bar.open).unwrap_or(true); boxes(!on); } Act::Sign(i) => press(i, Hand::Left), Act::Quick => chord(&[VK_LWIN, b'A' as u16]), Act::Tongue => chord(&[VK_LWIN, VK_SPACE]), Act::Way => tongue::turn(), Act::Music => music::ask(music::Do::Turn), Act::Weather => if let Some(t) = weather::tenki() { AllowSetForegroundWindow(u32::MAX); std::thread::spawn(move || if launch::run(&t.to_string_lossy(), "").is_err() { tell("start"); }); }, /* Windows 10 has another shortcut for it. */ Act::Clock => if crate::build() < 22000 { chord(&[VK_LWIN, VK_MENU, b'D' as u16]) } else { chord(&[VK_LWIN, b'N' as u16]) },
} } }
// ---- with the keyboard ----

/// Where one can go from here, from left to right: over the taskbar of the first screen, or through the box while the keyboard is in it.
fn ways(a: &All) -> Vec<(isize, Act)> { let boxed = |x: Act| matches!(x, Act::Sign(i) if a.bar.signs.get(i).is_some_and(|s| !s.shown)); let inside = a.bar.open && a.bar.ring.is_some_and(boxed); let mut v: Vec<(i32, isize, Act)> = a.wins.iter().filter(|w| !w.second && (w.isle == Isle::Box) == inside).flat_map(|w| w.spots.iter().map(|s| (if inside { 0 } else { w.at.0 + s.0.x }, w.h as isize, s.1))).collect(); v.sort_by_key(|x| x.0); v.into_iter().map(|x| (x.1, x.2)).collect() }
/// The keyboard goes there, and its window to the front: only the one in front hears the keys.
unsafe fn stand(to: Option<Act>) { unsafe { let h = with(|a| { a.bar.ring = to; let t = to?; a.wins.iter().find(|w| !w.second && w.spots.iter().any(|s| s.1 == t)).map(|w| w.h) }).flatten(); if let Some(h) = h { if GetForegroundWindow() != h { SetForegroundWindow(h); } with(|a| if a.bar.open { a.front = h as isize; }); } } }
/// Windows + T goes along the programs, one further each time. Windows + B goes to the signs.
unsafe fn walk(signs: bool) { unsafe {
    let film = with(|a| a.wins[0].film && !LOW.lock().unwrap_or_else(|e| e.into_inner()).contains(&a.wins[0].screen)).unwrap_or(true); if film { return; } shut(); if with(|a| a.bar.ring.is_none()).unwrap_or(false) { let f = GetForegroundWindow() as isize; with(|a| a.walk = f); } boxes(false);
    let to = with(|a| { let v = ways(a); let is = |x: &Act| if signs { matches!(x, Act::More | Act::Sign(_) | Act::Quick) } else { matches!(x, Act::Item(_)) }; let first = v.iter().map(|x| x.1).find(is); if signs { return first; } let v: Vec<Act> = v.into_iter().map(|x| x.1).filter(is).collect(); match a.bar.ring.and_then(|r| v.iter().position(|x| *x == r)) { Some(i) => Some(v[(i + 1) % v.len()]), None => first.or(Some(Act::Start)) } }).flatten();
    stand(to); film_and_place(); crate::log("walk", &[signs as i64, GetForegroundWindow() as i64]);
} }
unsafe fn film_and_place() { place(); film(); }
/// Over, and `back`: to the window there was before.
unsafe fn walked(back: bool) { unsafe { let Some(was) = with(|a| a.bar.ring.take().map(|_| if back { std::mem::take(&mut a.walk) } else { a.walk })).flatten() else { return }; if back && was != 0 && IsWindow(was as HWND) != 0 && SetForegroundWindow(was as HWND) == 0 { /* Refused: the keys would go nowhere. */ SwitchToThisWindow(was as HWND, 1); } film_and_place(); crate::log("walked", &[back as i64, was as i64, GetForegroundWindow() as i64, now()]); } }
/// A key while the keyboard is on the taskbar. False: not one of ours.
unsafe fn pressed(h: HWND, k: u16) -> bool { unsafe {
    // Something came in front for a moment and went again: Windows gives the front back to the taskbar, and the walk is over. Esc leads back all the same.
    if k == VK_ESCAPE && with(|a| a.bar.ring.is_none()).unwrap_or(false) { let was = with(|a| std::mem::take(&mut a.walk)).unwrap_or(0) as HWND; if was.is_null() || IsWindow(was) == 0 { return false; } if SetForegroundWindow(was) == 0 { SwitchToThisWindow(was, 1); } return true; }
    let Some((at, v, open)) = with(|a| a.bar.ring.map(|r| (r, ways(a), a.bar.open))).flatten() else { return false }; let shift = GetKeyState(VK_SHIFT as i32) < 0; let n = v.len(); let i = v.iter().position(|x| x.1 == at); let boxed = open && i.is_some_and(|i| v.iter().all(|x| x.0 == v[i].0) && matches!(at, Act::Sign(_)));
    let go = |to: usize| { stand(v.get(to).map(|x| x.1)); place(); }; if n == 0 { return false; } let i = i.unwrap_or(0);
    match k {
        VK_LEFT => go((i + n - 1) % n), VK_RIGHT => go((i + 1) % n), VK_HOME => go(0), VK_END => go(n - 1), VK_UP if boxed => go(i.saturating_sub(ROW)), VK_DOWN if boxed => go((i + ROW).min(n - 1)),
        // From the programs to the signs and back, as Windows has it.
        VK_TAB => { let item = matches!(at, Act::Item(_)); if boxed { boxes(false); } else { go(v.iter().position(|x| if item { matches!(x.1, Act::More | Act::Sign(_) | Act::Quick) } else { matches!(x.1, Act::Item(_)) }).unwrap_or(0)); } }
        VK_ESCAPE => if open { boxes(false); } else { walked(true); },
        VK_RETURN | VK_SPACE | VK_UP if k != VK_UP || at == Act::More => match at {
            Act::More => { boxes(true); let to = with(|a| a.bar.boxed().first().map(|i| Act::Sign(*i))).flatten(); if to.is_some() { stand(to); place(); } }
            // The taskbar is in front now, so the one that was there before isn't: a click would put it away.
            Act::Item(i) if !shift => { let w = with(|a| { let f = a.bar.front; a.bar.items.get(i).map(|x| clicked(&x.wins, f)) }).flatten(); match w { Some(Click::Away(w) | Click::Front(w)) => to_front(w as HWND), _ => does(h, at, false) } } _ => does(h, at, shift) },
        VK_APPS => at_hand(h, at), VK_F10 if shift => at_hand(h, at), _ => return false
    } true
} }
unsafe fn at_hand(h: HWND, a: Act) { unsafe { if let Act::Sign(i) = a { STAYS_OPEN.store(true, SeqCst); press(i, Hand::Right); } else { right(h, Some(a)); } } }
// ---- in words, for screen readers ----

impl Bar {
    /// The same number as long as it is the same thing, wherever it stands.
    fn number(&self, a: Act) -> u64 { match a { Act::Item(i) => access::id(("item", self.items.get(i).map(|i| &i.id))), Act::Sign(i) => access::id(("sign", self.signs.get(i).map(|s| s.key()))), a => access::id(format!("{a:?}")) } }
    /// Its name, what else there is to say.
    fn called(&self, a: Act) -> (String, String) { let s = |t: &str| (t.to_string(), String::new()); match a {
        Act::Start => s(tr("Start")), Act::More => s(tr("Hidden icons")), Act::Clock => s(&format!("{}, {}", self.time, self.day)), Act::Tongue | Act::Way => (self.tongue.name.clone(), tr("Language").into()),
        Act::Quick => (tr("Sound and network").into(), self.levels(true)), Act::Music => (self.song.as_ref().map(|s| s.line()).unwrap_or_default(), match &self.song { Some(s) if s.plays => tr("Playing||music").into(), _ => tr("Paused||music").into() }), Act::Weather => s(&self.sky.as_ref().map(|s| s.line()).unwrap_or_default()), Act::Sign(i) => s(&self.signs.get(i).map(|s| s.tip.replace(['\r', '\n'], "  ")).unwrap_or_default()),
        Act::Item(i) => { let Some(i) = self.items.get(i) else { return s("") }; let mut h = vec![]; if !i.wins.is_empty() { h.push(crate::fill!("Open windows: {n}", n = i.wins.len())); } if i.wins.iter().any(|w| self.wants.contains(w)) { h.push(tr("Wants attention").into()); } if let Some(n) = self.counts.get(&i.id) { h.push(crate::fill!("New: {n}||so many messages", n = n)); } (i.app.name.clone(), h.join(", ")) }
    } }
    /// How loud, and how full the battery is.
    fn levels(&self, mute: bool) -> String { let mut v: Vec<String> = self.ears.loud.iter().map(|l| if mute && self.ears.mute { format!("0 % ({l} %)") } else { format!("{l} %") }).collect(); if let Some((n, fills)) = self.ears.power { v.push(if fills { crate::fill!("Battery {n} %, charging", n = n) } else { crate::fill!("Battery {n} %", n = n) }); } v.join(", ") }
    fn words(&self, spots: &[(R, Act)], all: R) -> Tree {
        let mut t = Tree::new(tr("Taskbar"), all); t.nodes[0].role = Role::Bar; let many = spots.iter().filter(|s| matches!(s.1, Act::Item(_))).count() as i32;
        for (r, a) in spots { let (name, help) = self.called(*a); if name.is_empty() { continue; } let mut n = Node::new(self.number(*a), Role::Button, name, *r); n.press = true; n.help = help; if let Act::Item(i) = a { n.place = (*i as i32 + 1, many, 0); } let i = t.add(0, n); if self.ring == Some(*a) { t.focus = i; } } t
    }
}
fn in_words(a: &All, h: HWND) -> Option<Tree> { let w = a.wins.iter().find(|w| w.h == h)?; Some(a.bar.words(&w.spots, w.cv.full())) }
/// Which of Windows' settings the right mouse button offers there, by their names in `pages.rs`. An empty one is a line.
const POWER: &str = "Power and sleep";
fn offers(a: Option<Act>) -> &'static [&'static str] { match a { Some(Act::Quick) => &["Volume mixer", "Sound", "Sound devices", "", "Network and internet", POWER], Some(Act::Clock) => &["Date and time", "Notifications", "Do not disturb"], Some(Act::Tongue | Act::Way) => &["Language and region", "Typing"], _ => &[] } }
/// For a menu of Windows', which takes the see-through parts as they are.
fn bitmap(p: &Pic) -> Option<HBITMAP> { unsafe { let mut f: BITMAPINFO = std::mem::zeroed(); f.bmiHeader = BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: p.w, biHeight: -p.h, biPlanes: 1, biBitCount: 32, ..std::mem::zeroed() }; let mut b = null_mut(); let h = CreateDIBSection(null_mut(), &f, DIB_RGB_COLORS, &mut b, null_mut(), 0); if h.is_null() { return None; } std::ptr::copy_nonoverlapping(p.px.as_ptr(), b as *mut u32, p.px.len()); Some(h) } }
/// The menu of the right mouse button: Windows draws it, in our light or dark.
unsafe fn right(h: HWND, a: Option<Act>) { unsafe {
    let m = CreatePopupMenu(); let add = |n: usize, s: &str| { AppendMenuW(m, MF_STRING, n, wide(&s.replace('&', "&&")).as_ptr()); }; let line = || { AppendMenuW(m, MF_SEPARATOR, 0, null()); }; let it = match a { Some(Act::Item(i)) => with(|a| a.bar.items.get(i).cloned()).flatten(), _ => None };
    // What the program itself offers stands on top, as Windows has it.
    let jumps = it.as_ref().map_or(vec![], |it| crate::jumps::of(&it.id, with(|a| a.wins.first().map_or(16, |w| w.cv.px(16.0))).unwrap_or(16), Duration::from_millis(400))); let mut kept: Vec<HBITMAP> = vec![]; let flat: Vec<crate::jumps::What> = jumps.iter().flat_map(|g| g.entries.iter().map(|e| e.what.clone())).collect(); let mut k = 200;
    for g in &jumps { if k > 200 { line(); } AppendMenuW(m, MF_STRING | MF_DISABLED | MF_GRAYED, 0, wide(&g.name.replace('&', "&&")).as_ptr()); for e in &g.entries { if e.what == crate::jumps::What::Line { line(); } else { let s: String = e.name.chars().take(60).collect(); add(k, &if e.name.chars().count() > 60 { format!("{s}…") } else { s }.replace(['\t', '\n', '\r'], " ")); if let Some(b) = e.pic.as_ref().and_then(bitmap) { let mut i: MENUITEMINFOW = std::mem::zeroed(); i.cbSize = size_of::<MENUITEMINFOW>() as u32; i.fMask = MIIM_BITMAP; i.hbmpItem = b; SetMenuItemInfoW(m, k as u32, 0, &i); kept.push(b); } } k += 1; } } if k > 200 { line(); }
    if let Some(it) = &it {
        for (n, w) in it.wins.iter().take(20).enumerate() { let mut b = [0u16; 80]; let k = GetWindowTextW(*w as HWND, b.as_mut_ptr(), 80).max(0) as usize; add(100 + n, &String::from_utf16_lossy(&b[..k])); } if !it.wins.is_empty() { line(); }
        /* Without a file there is nothing to start, pin or show. */ let known = !it.app.key.starts_with(NAMELESS); if known { add(1, if it.wins.is_empty() { tr("Open||a program or file") } else { tr("Open another window") }); if !it.id.ends_with(r"\windows\explorer.exe") && launch::may_admin(&it.app.how) { add(5, tr("Run as administrator")); } let bin = it.app.key == apps::BIN; add(2, if it.pinned { tr("Unpin") } else { tr("Pin") }); if bin { add(6, tr("Empty…||the recycle bin")); } else { add(3, tr("Show its folder")); } } if !it.wins.is_empty() { if known { line(); } add(4, if it.wins.len() > 1 { tr("Close all windows") } else { tr("Close||a window") }); }
    } else if !offers(a).is_empty() { for (n, o) in offers(a).iter().enumerate() { if o.is_empty() { line(); } else if *o == POWER && with(|a| a.bar.ears.power.is_none()).unwrap_or(true) { } else { add(20 + n, tr(o)); } }
    } else if a == Some(Act::Music) { add(90, tr("Previous||a piece of music")); add(91, if with(|a| a.bar.song.as_ref().is_some_and(|s| s.plays)).unwrap_or(false) { tr("Pause||music") } else { tr("Play||music") }); add(92, tr("Next||a piece of music"));
    } else { add(10, tr("Task Manager")); add(11, tr("Noren, Settings")); line(); add(12, tr("Back to Windows' own taskbar")); }
    let mut p = POINT { x: 0, y: 0 }; GetCursorPos(&mut p); if let Some(x) = with(|x| { let w = x.wins.iter().find(|w| w.h == h)?; x.bar.ring.filter(|r| Some(*r) == a).and_then(|r| w.spots.iter().find(|s| s.1 == r)).map(|s| w.at.0 + s.0.x) }).flatten() { p.x = x; } let mut b: RECT = std::mem::zeroed(); if GetWindowRect(h, &mut b) != 0 { p.y = b.top - 6; } crate::theirs::dark(); SetForegroundWindow(h); let n = TrackPopupMenu(m, TPM_RETURNCMD | TPM_RIGHTBUTTON | TPM_BOTTOMALIGN, p.x, p.y, 0, h, null()); PostMessageW(h, WM_NULL, 0, 0); DestroyMenu(m); for b in kept { DeleteObject(b as _); }
    match (n, it) {
        (200.., _) => if let Some(w) = flat.get(n as usize - 200).cloned() { AllowSetForegroundWindow(u32::MAX); std::thread::spawn(move || if !crate::jumps::start(&w) { tell("start"); }); }, (100..=199, Some(it)) => if let Some(w) = it.wins.get(n as usize - 100) { to_front(*w as HWND); }, (1, Some(it)) => { std::thread::spawn(move || { let _ = launch::start(&it.app.how, false); }); } (5, Some(it)) => { std::thread::spawn(move || if launch::start(&it.app.how, true).is_err() { tell("start"); }); } (3, Some(it)) => { std::thread::spawn(move || { let _ = launch::show(&it.app.how); }); }
        (6, _) => { std::thread::spawn(|| { /* Its owner is a window nobody sees: a question is no program of its own on the taskbar. */ let o = CreateWindowExW(WS_EX_TOOLWINDOW, wide("STATIC").as_ptr(), null(), WS_POPUP, 0, 0, 0, 0, null_mut(), null_mut(), GetModuleHandleW(null()), null()); let yes = MessageBoxW(o, wide(tr("Empty Windows' Recycle Bin? Everything in it is then gone for good.")).as_ptr(), wide(apps::bin_name()).as_ptr(), MB_YESNO | MB_DEFBUTTON2 | MB_ICONWARNING | MB_SETFOREGROUND | MB_TOPMOST) == IDYES; if !o.is_null() { DestroyWindow(o); } if yes && launch::power(launch::Power::Bin).is_err() { tell("bin"); } }); }
        (4, Some(it)) => for w in it.wins { PostMessageW(w as HWND, WM_CLOSE, 0, 0); }, (2, Some(it)) => pin(&it.id, &it.app, !it.pinned),
        (10, _) => { std::thread::spawn(|| { let _ = launch::shell("taskmgr.exe", false); }); } (11, _) => { std::thread::spawn(|| { let _ = launch::run(&std::env::current_exe().unwrap_or_default().to_string_lossy(), crate::SETTINGS); }); } (12, _) => { set(false); PostQuitMessage(0); }
        (90..=92, None) if a == Some(Act::Music) => music::ask([music::Do::Back, music::Do::Turn, music::Do::Next][n as usize - 90]),
        (20..=99, None) => if let Some(p) = offers(a).get(n as usize - 20).and_then(|o| PAGES.iter().find(|p| p.name == *o)) { std::thread::spawn(|| { if launch::shell(&pages::target(p), false).is_err() { tell("start"); } }); }, _ => {}
    }
} }
/// Hears when Explorer shows a window, and only Explorer: a taskbar of its own is hidden again at once. A new Explorer is a new program.
unsafe fn beside() { unsafe { thread_local! { static OF: std::cell::Cell<(u32, isize)> = const { std::cell::Cell::new((0, 0)) }; } let b = theirs(); if b.is_null() { return; } let p = owner(b); let old = OF.get(); if p == 0 || p == old.0 { return; }
    if old.1 != 0 { UnhookWinEvent(old.1 as _); } OF.set((p, SetWinEventHook(EVENT_OBJECT_SHOW, EVENT_OBJECT_SHOW, null_mut(), Some(shown), p, 0, WINEVENT_OUTOFCONTEXT) as isize)); } }
unsafe extern "system" fn shown(_: HWINEVENTHOOK, _: u32, h: HWND, o: i32, _: i32, _: u32, _: u32) { if o == 0 && !h.is_null() && bars().contains(&h) { windows_own(false); } }
unsafe extern "system" fn proc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT { unsafe {
    let (x, y) = ((l & 0xffff) as i16 as i32, (l >> 16 & 0xffff) as i16 as i32); let under = || with(|a| a.wins.iter().find(|w| w.h == h).and_then(|w| w.spots.iter().find(|s| s.0.has(x, y)).map(|s| s.1))).flatten();
    if let Some(r) = peeked(h, m, x, y) { return r; }
    if let Some((hook, made)) = with(|a| (a.hook, a.made)) {
        if m == hook && m != 0 { if matches!(w & 0x7fff, 4 | 8) { tongue::stir(); }
            // Only a title is another one. Some programs do that many times a second, and it hardly ever matters here: one look for all of them.
            if w == 6 { { let mut d = DRESSED.lock().unwrap_or_else(|e| e.into_inner()); if d.is_empty() { SetTimer(with(|a| a.wins[0].h).unwrap_or(h), CLOTHED, 1000, None); } if !d.contains(&l) { d.push(l); } } if !NAMED.swap(true, SeqCst) { SetTimer(with(|a| a.wins[0].h).unwrap_or(h), RENAMED, 400, None); } return 0; }
            if w & 0xffff == 0x8006 { let new = with(|a| { let new = a.bar.front != l && a.bar.wants.insert(l); if new { signs::wanting(a.bar.wants.iter()); } new }).unwrap_or(false); if new { place(); } return 0; } if look() { place(); } film(); return 0; }
        if m == made && m != 0 { beside(); windows_own(false); return 0; }
    }
    match m {
        WM_HOTKEY => { walk(w == 2); return 0; }
        WM_COPYDATA => return guest(w as HWND, l), HELD => { held(w, x, y); return 0; }
        WM_KEYDOWN | WM_SYSKEYDOWN if pressed(h, w as u16) => return 0,
        WM_ACTIVATE if w & 0xffff == 0 => { crate::log("left", &[h as i64, l as i64, now()]); if !with(|a| a.wins.iter().any(|w| w.h as isize == l)).unwrap_or(true) { walked(false); } }
        WM_MOUSEACTIVATE => return MA_NOACTIVATE as LRESULT, WM_ERASEBKGND => return 1, WM_NCACTIVATE => return DefWindowProcW(h, m, 1, -1),
        WM_PAINT => { let mut p = std::mem::zeroed(); let d = BeginPaint(h, &mut p); with(|a| if let Some(w) = a.wins.iter_mut().find(|w| w.h == h) { let r = w.cv.full(); w.cv.onto(d, r); }); EndPaint(h, &p); return 0; }
        NEWS => { with(|a| for (id, p) in std::mem::take(&mut *POST.lock().unwrap_or_else(|e| e.into_inner())) { let p = Arc::new(p); a.pics.insert(id.clone(), p.clone()); for i in a.bar.items.iter_mut().filter(|i| i.id == id) { i.app.pic = Some(p.clone()); } }); place(); return 0; }
        BEAT => return (now() as u64 - BEATEN.load(SeqCst) < (4000.0 * crate::per_ms()) as u64) as LRESULT,
        WM_TIMER if w == TICK => { BEATEN.store(now() as u64, SeqCst); forgotten(); if BY_SWITCH.load(SeqCst) && !wanted() { PostQuitMessage(0); return 0; } let mut new = tells(); if settings() { new = true; tells(); next_second(h); place(); for h in with(|a| a.wins.iter().map(|w| w.h).collect::<Vec<_>>()).unwrap_or_default() { dress(h); } } new |= look(); new |= screens(); beside(); windows_own(false); film(); if new { place(); }
            // Pictures that change by themselves, by day or in turn: nobody says so.
            static BEATS: AtomicU64 = AtomicU64::new(0); if BEATS.fetch_add(1, SeqCst) % 20 == 19 && c::glass() { let at = paper::changed(); if with(|a| a.copied != at).unwrap_or(false) { papers(); } } return 0; }
        PAPER => { let p = std::mem::take(&mut *PAPERS.lock().unwrap_or_else(|e| e.into_inner())); if !p.is_empty() { with(|a| { a.papers = p; a.count += 1; }); place(); } return 0; }
        WM_SETTINGCHANGE => { SetTimer(with(|a| a.wins[0].h).unwrap_or(h), HUNG, 1500, None); }
        WM_TIMER if w == HUNG => { KillTimer(h, HUNG); papers(); return 0; }
        WM_DISPLAYCHANGE | WM_DPICHANGED => { screens(); place(); SetTimer(with(|a| a.wins[0].h).unwrap_or(h), HUNG, 700, None); return 0; }
        WM_TIMER if w == BOX => { if !with(|a| a.bar.open).unwrap_or(true) || !dragged() && elsewhere() { let open = with(|a| a.bar.open).unwrap_or(false); if open { boxes(false); } else { KillTimer(h, BOX); film(); } } return 0; }
        WM_TIMER if w == EDGE => { let v = LOW.lock().unwrap_or_else(|e| e.into_inner()).clone(); if v.is_empty() { KillTimer(h, EDGE); } else if v.iter().any(|s| { let there = near(*s); with(|a| a.wins.iter().any(|w| w.screen == *s && w.isle == Isle::Apps && w.film == there)).unwrap_or(false) }) { film(); } return 0; }
        WM_TIMER if w == SECOND => { if tells() { place(); } next_second(h); return 0; }
        WM_TIMER if w == CLOTHED => { KillTimer(h, CLOTHED); clothed(); return 0; }
        WM_TIMER if w == RENAMED => { KillTimer(h, RENAMED); NAMED.store(false, SeqCst); if look() { place(); } return 0; }
        WM_TIMER if w == LOST => { KillTimer(h, LOST); if look() { place(); } return 0; }
        WM_TIMER if w == FALL => { let done = with(|a| { let t = now(); let by = (t - a.fell) as f64 / crate::per_ms() / FALLS; a.fell = t; !a.bar.sway(by as f32) }).unwrap_or(false); if done { KillTimer(h, FALL); } place(); return 0; }
        WM_TIMER if w == REST => { KillTimer(h, REST); peep(); return 0; }
        // It goes when the mouse is neither on it nor on what it is about.
        WM_TIMER if w == AWAY => { let (p, about) = with(|a| (a.peek.as_ref().map_or(null_mut(), |p| p.h), a.about)).unwrap_or((null_mut(), None)); let on = with(|a| a.bar.hot.map(|h| (a.over, h)) == about && a.wins.iter().any(|w| peek::under_mouse(w.h))).unwrap_or(false); let stay = on || peek::under_mouse(p); let mut m = POINT { x: 0, y: 0 }; GetCursorPos(&mut m);
            // On its way to the pictures it crosses the gap below them, or other icons: as long as it comes nearer they stay.
            let stay = with(|a| { if stay { a.left = (0, 0); return true; } let Some(p) = a.peek.as_ref().filter(|p| !p.cards.is_empty()) else { return false }; let (t, d) = (now(), peek::far((m.x, m.y), p.at)); if a.left.0 == 0 || d < a.left.1 { a.left = (t, d); } (t - a.left.0) as f64 / crate::per_ms() < STAYS }).unwrap_or(false); if !stay { shut(); } return 0; }
        // Icons are others now: a program was updated or put there. Many such notices come at once, so one look a little later is enough for all.
        FACES => { SetTimer(with(|a| a.wins[0].h).unwrap_or(h), REFACE, 1500, None); return 0; }
        WM_TIMER if w == REFACE => { KillTimer(h, REFACE); with(|a| a.asked.clear()); crate::log("faces", &[now()]); if look() { place(); } return 0; }
        WM_GETOBJECT if with(|a| a.wins.iter().any(|w| w.h == h)).unwrap_or(false) => if let Some(r) = access::ask(h, w, l) { return r; },
        access::WM_ACCESS => { if w == access::LOOK { access::looked(h, with(|a| in_words(a, h)).flatten()); } else if w == access::PRESS { let u = with(|a| { let w = a.wins.iter().find(|w| w.h == h)?; w.spots.iter().map(|s| s.1).find(|s| a.bar.number(*s) == l as u64) }).flatten(); if let Some(u) = u { crate::log("told to", &[now()]); /* No hand was on it, so Windows wouldn't let the menu come to the front. Its own shortcut may. */ if u == Act::Start { chord(&[VK_LWIN, 0xE8]); } else { does(h, u, false); } } } return 0; }
        WM_DESTROY => access::close(h),
        SIGNS => { SetTimer(with(|a| a.wins[0].h).unwrap_or(h), SIGNED, 30, None); return 0; }
        PINS => { if let Some(v) = LATER.lock().unwrap_or_else(|e| e.into_inner()).take() { WAITS.store(false, SeqCst); with(|a| { a.pins = v; sorted(a); }); look(); place(); } return 0; }
        WM_TIMER if w == SIGNED => { KillTimer(h, SIGNED); signs::heard(); with(|a| { if !a.drag.as_ref().is_some_and(|d| d.on) { a.bar.signs = signs::all(); } a.bar.ears = signs::ears(); a.bar.tongue = tongue::now(); a.bar.song = music::now(); a.bar.sky = weather::now(); crate::log("signs", &[a.bar.signs.len() as i64, a.bar.ears.loud.map_or(-1, |l| l as i64), a.bar.ears.net as i64]); }); place(); if with(|a| matches!(a.about, Some((_, Act::Quick | Act::Tongue | Act::Way | Act::Music | Act::Weather)))).unwrap_or(false) { anew(); } return 0; }
        WM_MOUSEWHEEL => { let mut p = POINT { x, y }; ScreenToClient(h, &mut p); if with(|a| a.wins.iter().find(|w| w.h == h).is_some_and(|w| w.spots.iter().any(|s| matches!(s.1, Act::Quick | Act::Music) && s.0.has(p.x, p.y)))).unwrap_or(false) { signs::sound(Do::Louder(((w >> 16) as u16 as i16).signum() as i32 * 2)); /* The number stands there at once, and follows. */ if with(|a| { a.over = a.wins.iter().find(|w| w.h == h).map_or(0, |w| w.screen); a.bar.hot = Some(Act::Quick); a.about != Some((a.over, Act::Quick)) }).unwrap_or(false) { anew(); } } return 0; }
        WM_LBUTTONDBLCLK if matches!(under(), Some(Act::Sign(_))) => { if let Some(Act::Sign(i)) = under() { press(i, Hand::Twice); TWICE.store(true, SeqCst); } return 0; }
        WM_MOUSEMOVE if carry(h, w) => return 0,
        WM_CAPTURECHANGED => { drop_it(false); return 0; }
        WM_MOUSEMOVE => { TrackMouseEvent(&mut TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: h, dwHoverTime: 0 }); let u = under(); if let Some(Act::Sign(i)) = u { press(i, Hand::Over); }
            let mut m = POINT { x, y }; ClientToScreen(h, &mut m); let (toward, first) = with(|a| { let t = now(); let old = (t as f64 - 120.0 * crate::per_ms()) as i64; let n = a.trail.iter().filter(|p| p.0 < old).count().min(a.trail.len().saturating_sub(1)); a.trail.drain(..n); a.trail.push((t, m.x, m.y));
                let (f, room) = (a.trail[0], a.wins[0].cv.px(30.0)); (a.about.is_some() && a.peek.as_ref().is_some_and(|p| !p.cards.is_empty() && peek::heading((f.1, f.2), (m.x, m.y), p.at, room)), a.wins[0].h) }).unwrap_or((false, null_mut())); if toward { SetTimer(first, REST, PAUSE, None); }
            if with(|a| { a.over = a.wins.iter().find(|w| w.h == h).map_or(0, |w| w.screen); std::mem::replace(&mut a.bar.hot, u) != u }).unwrap_or(false) { place(); let (first, open) = with(|a| (a.wins[0].h, a.about.is_some())).unwrap_or((null_mut(), false)); if open && toward { } else if open && u.is_some() { peep(); } else { SetTimer(first, REST, RESTED, None); } } return 0; }
        0x02A3 => { if with(|a| a.bar.hot.take().is_some() | a.bar.down.take().is_some()).unwrap_or(false) { place(); } return 0; }
        WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => { shut(); let u = under(); crate::log("bar down", &[x as i64, y as i64, u.is_some() as i64]); with(|a| a.bar.down = u); place(); take_up(h, u); return 0; }
        WM_LBUTTONUP if drop_it(true) => { if GetCapture() == h { ReleaseCapture(); } return 0; }
        WM_LBUTTONUP | WM_MBUTTONUP => { /* The end of a double-click is an input of its own, and Windows takes the right back with each. */ if m == WM_LBUTTONUP && TWICE.swap(false, SeqCst) { signs::may_front(); } let u = under(); if m == WM_LBUTTONUP && GetCapture() == h { ReleaseCapture(); } let d = with(|a| a.bar.down.take()).flatten(); place(); if let Some(u) = u { if m == WM_MBUTTONUP { match u { Act::Item(_) => does(h, u, true), Act::Sign(i) => press(i, Hand::Middle), Act::Quick => signs::sound(Do::Mute), _ => {} } } else if d == Some(u) { crate::log("bar click", &[now()]); does(h, u, GetKeyState(VK_SHIFT as i32) < 0); } } return 0; }
        WM_RBUTTONUP => { shut(); let u = under(); if let Some(Act::Sign(i)) = u { STAYS_OPEN.store(true, SeqCst); /* Heard here, so it is no click elsewhere: the menu may lie under the mouse by the next look. */ GetAsyncKeyState(VK_RBUTTON as i32); press(i, Hand::Right); return 0; } right(h, u); with(|a| a.bar.hot = None); place(); return 0; }
        LEAVE => { let first = with(|a| a.wins[0].h).unwrap_or(h); for w in [h, first] { SetPropW(w, wide(LEAVES).as_ptr(), 1 as _); } PostQuitMessage(0); return 0; }
        WM_CLOSE => return 0, WM_ENDSESSION if w != 0 => { bring_back_in(Duration::from_millis(700)); std::process::exit(0); }
        _ => {}
    } DefWindowProcW(h, m, w, l)
} }
/// The bar's whole life. 0 when somebody wanted Windows' own back.
pub fn run(door: u32, kept: bool) -> i32 { unsafe {
    BY_SWITCH.store(kept, SeqCst);
    if !door::first("bar") { return 0; } launch::around(); let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_APARTMENTTHREADED);
    // Awake at once, however busy the PC is.
    let s = PROCESS_POWER_THROTTLING_STATE { Version: 1, ControlMask: 1 | 4, StateMask: 0 }; SetProcessInformation(GetCurrentProcess(), ProcessPowerThrottling, &s as *const _ as _, size_of_val(&s) as u32); windows_sys::Win32::System::Memory::SetProcessWorkingSetSizeEx(GetCurrentProcess(), 12 << 20, 64 << 20, 1 | 8);
    // Without its watcher it doesn't stay.
    let d = OpenProcess(PROCESS_SYNCHRONIZE, 0, door); if d.is_null() { return 0; } let d = d as isize; std::thread::spawn(move || { WaitForSingleObject(d as HANDLE, INFINITE); bring_back(); std::process::exit(3); });
    let me = GetModuleHandleW(null()); let name = wide(&class()); /* Without this style Windows never says that somebody clicked twice: two single clicks came instead, and many programs show their menu for one. */ let wc = WNDCLASSW { style: CS_DBLCLKS, lpfnWndProc: Some(proc), hInstance: me, hCursor: LoadCursorW(null_mut(), IDC_ARROW), lpszClassName: name.as_ptr(), ..std::mem::zeroed() }; RegisterClassW(&wc);
    BEATEN.store(now() as u64, SeqCst); let v = pair(MonitorFromPoint(POINT { x: 0, y: 0 }, MONITOR_DEFAULTTOPRIMARY) as isize, false); if v.len() < 3 { return 4; } let first = v[0].h;
    let (time, day) = clock();
    // One of the pinned ones may lie on a server that is off. Then the bar begins without them, and they come when they are there.
    let to = first as isize; WAITS.store(true, SeqCst); std::thread::spawn(move || { let c = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_APARTMENTTHREADED); let v = pins(); *LATER.lock().unwrap_or_else(|e| e.into_inner()) = Some(v); PostMessageW(to as HWND, PINS, 0, 0); if c.is_ok() { windows::Win32::System::Com::CoUninitialize(); } });
    let mut early = None; let t = Instant::now(); while early.is_none() && t.elapsed() < Duration::from_millis(1500) { std::thread::sleep(Duration::from_millis(1)); early = LATER.lock().unwrap_or_else(|e| e.into_inner()).take(); } if early.is_some() { WAITS.store(false, SeqCst); } ALL.with(|a| *a.borrow_mut() = Some(All { drag: None, ghost: (null_mut(), 0), papers: vec![], count: 0, copied: None, bar: Bar { time, day, wants: signs::recall().into_iter().collect(), ..Bar::new() }, wins: v, pins: early.unwrap_or_default(), known: HashMap::new(), hook: RegisterWindowMessageW(wide("SHELLHOOK").as_ptr()), made: RegisterWindowMessageW(wide("TaskbarCreated").as_ptr()), over: 0, moves: true, front: 0, fell: 0, lost: 0, trail: vec![], left: (0, 0), walk: 0, peek: None, about: None, set: None, asked: HashSet::new(), pics: HashMap::new() }));
    settings(); tells(); next_second(first); screens(); papers(); place(); look(); place(); let (r, size) = (area(MonitorFromPoint(POINT { x: 0, y: 0 }, MONITOR_DEFAULTTOPRIMARY) as isize), with(|a| (a.wins[0].cv.px(FINE), a.wins[0].cv.px(room(a.wins[0].screen, a.wins[0].cv.scale)))).unwrap_or((16, 48))); signs::begin(first, SIGNS, size.0, (r.left, r.bottom - size.1, r.right - r.left, size.1)); RegisterShellHookWindow(first); { use windows_sys::Win32::UI::Shell::*; let all = SHChangeNotifyEntry { pidl: null_mut(), fRecursive: 1 }; SHChangeNotifyRegister(first, SHCNRF_ShellLevel, (SHCNE_ASSOCCHANGED | SHCNE_UPDATEIMAGE) as i32, FACES, 1, &all); } { let both = RegisterHotKey(first, 1, MOD_WIN, hook::PROGRAMS as u32) != 0 && RegisterHotKey(first, 2, MOD_WIN, hook::SIGNS as u32) != 0; if both { SetPropW(first, wide(WALKS).as_ptr(), 1 as _); } crate::log("walks", &[both as i64]); } SetTimer(first, TICK, 500, None); film(); windows_own(false); beside(); crate::log("bar there", &[now()]); BEATEN.store(now() as u64, SeqCst);
    let mut m = std::mem::zeroed(); while GetMessageW(&mut m, null_mut(), 0, 0) > 0 { TranslateMessage(&m); DispatchMessageW(&m); } crate::log("bar ends", &[now() as i64, std::process::id() as i64]); bring_back(); 0
} }

#[cfg(test)]
mod tests {
    use super::*;
    fn app(n: &str) -> App { let k = format!(r"C:\made up\{n}.exe"); App { how: bare(&k), key: k, name: n.into(), plain: n.into(), stamp: 0, pic: None, aside: false, loose: false } }
    #[test]
    fn the_date_has_its_year_if_wanted() {
        let on = |l: words::Lang, year| unsafe { let mut t: SYSTEMTIME = std::mem::zeroed(); (t.wYear, t.wMonth, t.wDay) = (2026, 12, 31); let mut b = [0u16; 80]; let n = GetDateFormatEx(wide(l.locale()).as_ptr(), 0, &t, wide(dated(l, year)).as_ptr(), b.as_mut_ptr(), 80, null()); String::from_utf16_lossy(&b[..(n - 1).max(0) as usize]) };
        use words::Lang::*; for l in [En, De, Es, Ja, Ko, Ru, Zh] { let (a, b) = (on(l, false), on(l, true)); println!("{a} | {b}"); assert!(!a.contains("2026") && b.contains("2026") && b.contains("31") && a.contains("31"), "{a} {b}"); } assert_eq!(on(En, true), "Thu 31 Dec 2026"); assert_eq!(on(De, true), "Do 31. Dez 2026"); assert_eq!(on(Ja, true), "2026年12月31日 木");
    }
    #[test]
    fn windows_keep_their_order() {
        let mut o = vec![]; let mut go = |v: &[isize], gone: &[isize]| { let mut v = v.to_vec(); let new = settle(&mut o, &mut v, |h| !gone.contains(&h)); (v, new) };
        assert_eq!(go(&[1, 3], &[]), (vec![1, 3], true)); assert_eq!(go(&[3, 1], &[]), (vec![1, 3], false), "another one in front"); assert_eq!(go(&[3], &[]), (vec![3], false)); assert_eq!(go(&[3, 1], &[]), (vec![1, 3], false), "out of sight and back");
        assert_eq!(go(&[], &[]), (vec![], false)); assert_eq!(go(&[3, 1], &[]), (vec![1, 3], false), "all of them, as when the screens sleep"); assert_eq!(go(&[5, 3, 1], &[]), (vec![1, 3, 5], true), "a new one comes last");
        assert_eq!(go(&[5, 3], &[1]), (vec![3, 5], false)); assert_eq!(go(&[1, 5, 3], &[]), (vec![3, 5, 1], true), "closed, and its number given to another");
        // The bar starts again.
        let mut again = order_of("3\n5\n\nx\n3\n1\n"); assert_eq!(again, [3, 5, 1]); let mut v = [1, 5, 3]; assert!(!settle(&mut again, &mut v, |_| true)); assert_eq!(v, [3, 5, 1]);
    }
    #[test]
    fn pinned_ones_stay_where_they_are() {
        let pins = [("a".to_string(), app("a")), ("b".to_string(), app("b"))]; let one = arrange(&[], &pins, &[(1, "x".into(), app("x")), (2, "b".into(), app("other file")), (3, "x".into(), app("x"))]); let say = |v: &[Item]| v.iter().map(|i| format!("{}{}{:?}", i.app.name, if i.pinned { "*" } else { "" }, i.wins)).collect::<Vec<_>>().join(" "); assert_eq!(say(&one), "a*[] b*[2] x[1, 3]");
        // A closed one goes, a new one comes last.
        let two = arrange(&one, &pins, &[(1, "x".into(), app("x")), (3, "x".into(), app("x")), (9, "c".into(), app("c")), (2, "b".into(), app("b"))]); assert_eq!(say(&two), "a*[] b*[2] x[1, 3] c[9]"); let three = arrange(&two, &pins, &[(9, "c".into(), app("c"))]); assert_eq!(say(&three), "a*[] b*[] c[9]");
        // Unpinned while open it stays, otherwise it goes.
        assert_eq!(say(&arrange(&two, &pins[..1], &[(2, "b".into(), app("b"))])), "a*[] b[2]"); assert_eq!(say(&arrange(&three, &pins[..1], &[])), "a*[]");
    }
    #[test]
    fn a_helper_is_no_film() {
        let (t, n, a) = (WS_EX_TOOLWINDOW, WS_EX_NOACTIVATE, WS_EX_APPWINDOW); for (ex, owned, drawn, clear, front, is) in [(0, false, true, false, false, false), (0, false, true, false, true, false), (t, false, true, false, false, true), (n | WS_EX_TOPMOST, false, true, false, false, true), (t, false, true, false, true, false), (t | a, false, true, false, false, false), (0, true, true, false, false, true), /* NVIDIA's overlay, as found on a real PC. */ (0x0808_0080, false, true, false, false, true), (0x0808_0080, false, false, false, false, true), (WS_EX_LAYERED, false, false, false, false, true), (WS_EX_LAYERED, false, true, true, true, true), (WS_EX_LAYERED, false, true, false, false, false)] { assert_eq!(helper(ex, owned, drawn, clear, front), is, "{ex:x} {owned} {drawn} {clear} {front}"); }
    }
    #[test]
    fn as_high_as_windows_leaves_room() { for (free, want) in [(48.0, 48.0), (40.0, 40.0), (30.0, 30.0), (0.0, 48.0), (2.0, 48.0), (90.0, 48.0)] { assert_eq!(high(free), want); } }
    #[test]
    fn a_low_bar_has_everything() {
        for (k, h) in [(1.0, 30.0), (1.0, 40.0), (1.5, 40.0), (1.0, 48.0)] { let mut b = Bar::new(); b.rod = true; (b.time, b.day) = ("23:58".into(), "Wed 30 Sep".into()); b.items = arrange(&[], &[("a".into(), app("a"))], &[(1, "x".into(), app("x"))]); let mut cv = Canvas::new(k); let side = b.beside(false, &mut cv); b.wide(Isle::Apps, false, &mut cv, 800.0 - side - 16.0); let (w, hh) = (cv.px(800.0), cv.px(h)); cv.resize(w, hh); let v = b.draw(Isle::Apps, false, &mut cv); assert!(v.iter().all(|x| x.0.y >= 0 && x.0.bottom() <= hh)); assert!([Act::Start, Act::Item(1), Act::Quick, Act::Clock].iter().all(|a| v.iter().any(|x| x.1 == *a))); cv.png(&crate::home().with_file_name(format!("low {h} {k}.png"))); }
    }
    #[test]
    fn where_windows_taskbar_stands() { let m = (0, 0, 1920, 1080); for (r, side) in [((0, 1040, 1920, 1080), false), ((0, 1078, 1920, 1118), false), ((0, 0, 1920, 40), true), ((0, 0, 62, 1080), true), ((1858, 0, 1920, 1080), true), ((0, 0, 0, 0), false)] { assert_eq!(elsewhere_than_below(r, m), side, "{r:?}"); }
        for (p, h, on) in [((5, 1079), 2, true), ((5, 1077), 2, false), ((5, 1040), 48, true), ((-1, 1079), 2, false), ((5, 1080), 48, false)] { assert_eq!(at_edge(p, m, h), on); } }
    #[test]
    fn moved_by_hand() {
        let pins = [("a".to_string(), app("a")), ("b".to_string(), app("b"))]; let mut b = Bar::new(); let open = [(1, "x".to_string(), app("x")), (2, "y".to_string(), app("y"))]; b.items = arrange(&[], &pins, &open); let say = |b: &Bar| b.items.iter().map(|i| i.id.as_str()).collect::<String>(); assert_eq!(say(&b), "abxy");
        assert!(b.put_item("x", 0) && !b.put_item("x", 0) && !b.put_item("gone", 1)); assert_eq!(say(&b), "xaby"); assert!(b.put_item("a", 99)); assert_eq!(say(&b), "xbya"); b.items = arrange(&b.items, &pins, &open); assert_eq!(say(&b), "xbya", "it stays where the hand put it"); b.items = arrange(&b.items, &pins, &open[1..]); assert_eq!(say(&b), "bya"); let more = [pins[0].clone(), pins[1].clone(), ("n".to_string(), app("n"))]; assert_eq!(arrange(&b.items, &more, &open[1..]).last().unwrap().id, "n");
        let p = Arc::new(Pic { w: 1, h: 1, px: vec![0] }); b.signs = [1, 3, 0, 2].map(|i| signs::made(i, p.clone())).into(); let say = |b: &Bar| b.signs.iter().map(|s| format!("{}{}", s.name, if s.shown { "*" } else { "" })).collect::<Vec<_>>().join(" "); let k = |i: u32| (i as isize + 1, i);
        assert!(b.put_sign(k(3), true, 1) && !b.put_sign(k(3), true, 1)); assert_eq!(say(&b), "s1 s0* s3* s2*"); assert!(b.put_sign(k(2), false, 0)); assert_eq!(say(&b), "s2 s1 s0* s3*"); assert!(b.put_sign(k(0), false, 99) && b.put_sign(k(3), true, 99) == false); assert_eq!(say(&b), "s2 s1 s0 s3*"); for i in [2, 1, 0] { b.put_sign(k(i), true, 0); } assert_eq!(say(&b), "s0* s1* s2* s3*");
        // Nothing is left in the box: its arrow goes, but not while something is carried that may go into it.
        assert!(!b.arrow(false)); b.carry = Some(Carry::Sign(k(0))); assert!(b.arrow(false) && !b.arrow(true)); assert_eq!(b.box_high(), CELL + 2.0 * RIM); assert!(!b.put_sign((99, 9), true, 0));
    }
    #[test]
    fn a_click_does_what_one_expects() { assert_eq!(clicked(&[], 5), Click::Open); assert_eq!(clicked(&[5], 5), Click::Away(5)); assert_eq!(clicked(&[5], 1), Click::Front(5)); assert_eq!(clicked(&[5, 6, 7], 1), Click::Front(5)); assert_eq!(clicked(&[5, 6, 7], 6), Click::Front(7)); assert_eq!(clicked(&[5, 6, 7], 7), Click::Front(5)); }
    #[test]
    fn a_new_explorer_is_left_in_peace() { let s = 10_000_000; assert!(!old_enough(100 * s, 105 * s)); assert!(old_enough(100 * s, 106 * s)); assert!(old_enough(100 * s, 99 * s)); }
    #[test]
    fn the_islands() {
        let d = std::env::var_os("NOREN_HOME").map(std::path::PathBuf::from).unwrap_or_else(std::env::temp_dir); std::fs::create_dir_all(&d).unwrap(); let pic = |i: usize, s: i32| Arc::new(Pic { w: s, h: s, px: vec![0xff000000 | [0x3f7bd9, 0xc2553f, 0x5a5fc7, 0xd9822b][i % 4]; (s * s) as usize] });
        for (t, k, n) in [(0, 1.5, 8), (4, 1.0, 8), (0, 1.0, 60)] { c::wear(t); let mut cv = Canvas::new(k); let mut b = Bar::new(); (b.time, b.day) = ("18:42".into(), "Sun 27 Dec".into()); b.front = 2; b.wants.insert(4); b.hot = Some(Act::Item(5)); b.open = n == 60; b.ears = Ears { net: if n == 60 { Net::Air } else { Net::Cable }, loud: Some(k as u8 * 60 - 30), mute: false, power: None }; b.tongue = Tongue::default(); b.tongue.word = if n == 60 { "日本語" } else { "ENG" }.into(); b.tongue.way = (n == 60).then_some("あ"); b.signs = (0..5).map(|i| signs::made(i, pic(i, cv.px(FINE)))).collect(); b.ways = vec![None; n]; b.notes = vec![None; n]; b.notes[1] = Some(pic(3, cv.px(FINE))); b.ways[5] = Some(signs::Way { part: 0.6, kind: 2 }); b.items = (0..n).map(|i| { let mut a = app(&format!("App {i}")); if i != 3 { a.pic = Some(pic(i, cv.px(FACE))); } Item { id: a.key.clone(), app: a, pinned: i < 5, wins: if i == 1 { vec![2] } else if i == 2 { vec![3, 4] } else if i > 4 { vec![100 + i as isize] } else { vec![] } } }).collect();
            for i in [Isle::Apps, Isle::Clock] { let w = b.wide(i, false, &mut cv, 1000.0); assert!(w <= 1000.5, "{w}"); let (w, h) = (cv.px(w), cv.px(HIGH)); cv.resize(w, h); let v = b.draw(i, false, &mut cv); assert_eq!(v.len(), if i == Isle::Apps { n + 1 } else if n == 60 { 8 } else { 7 }); for (r, a) in &v { assert!(r.x >= 0 && r.right() <= w + 1 && r.w > 5, "{a:?} {r:?} of {w}"); } cv.png(&d.join(format!("bar {t} {n} {i:?}.png"))); }
            // The rod: everything in one window, each at its own place, and into the corners.
            b.rod = true; b.wood = t == 4; b.sway(1.0); let whole = 1600.0; let side = b.beside(false, &mut cv); b.wide(Isle::Apps, false, &mut cv, whole - side - 16.0); let (w, h) = (cv.px(whole), cv.px(ROOM)); cv.resize(w, h); let v = b.draw(Isle::Apps, false, &mut cv); assert_eq!(v.len(), n + 1 + if n == 60 { 8 } else { 7 }); for (i, (r, a)) in v.iter().enumerate() { assert!(r.x >= 0 && r.right() <= w && r.w > 5 && r.y == 0 && r.h == h, "{a:?} {r:?} of {w}"); assert!(v[..i].iter().all(|(q, _)| q.right() <= r.x + 1), "{a:?}"); }
            assert!(v[0].0.x == 0 && v.last().unwrap().0.right() == w); cv.png(&d.join(format!("rod {t} {n}.png"))); b.hung = [(b.items[1].id.clone(), 0.2), (b.items[6].id.clone(), 0.3)].into(); let _ = b.draw(Isle::Apps, false, &mut cv); cv.png(&d.join(format!("rod {t} {n} on its way.png")));
            // Colours of one's own, and a curtain that is see-through.
            b.hung.clear(); assert!(!b.sway(1.0)); let (w, h) = (cv.px(whole), cv.px(ROOM)); cv.resize(w, h); for (n2, veil, own) in [(0, 0, Some(0x74c6ffu32)), (1, 5, Some(0xb794ff)), (2, 9, Some(0xf2c14e)), (3, 0, Some(0xb83a34)), (4, 5, None)] { for t2 in [t, 7] { c::wear(t2); c::choose(own); b.veil = veil; let _ = b.draw(Isle::Apps, false, &mut cv); cv.png(&d.join(format!("own {t2} {n} {n2}.png"))); c::choose(None); } } c::wear(t); b.veil = 0;
            let short = b.wide(Isle::Clock, false, &mut cv, 0.0); b.time = "18:42:07".into(); let long = b.wide(Isle::Clock, false, &mut cv, 0.0); b.time = "11:11:11".into(); assert!(long >= short); assert_eq!(b.wide(Isle::Clock, false, &mut cv, 0.0), long); b.time = "18:42:07".into(); let _ = b.draw(Isle::Apps, false, &mut cv); cv.png(&d.join(format!("seconds {t} {n}.png"))); b.time = "18:42".into(); let before = (b.wide(Isle::Clock, false, &mut cv, 0.0), b.day.clone()); b.day = "Sun 27 Dec 2026".into(); assert!(b.wide(Isle::Clock, false, &mut cv, 0.0) > before.0); let _ = b.draw(Isle::Apps, false, &mut cv); cv.png(&d.join(format!("year {t} {n}.png"))); b.day = before.1;
            // Everything new at once: music, weather, a battery, numbers from titles, and the keyboard on one of them.
            { let was = b.beside(false, &mut cv); b.counts = [(b.items[2].id.clone(), 7), (b.items[6].id.clone(), 240)].into(); b.sky = Some(weather::made(-12)); for (m, (power, plays)) in [((63, false), true), ((12, false), false), ((80, true), true)].into_iter().enumerate() { b.song = Some(music::Song { title: "A song about the harbour at night".into(), artist: "Seven Lamps".into(), plays }); b.ears.power = Some(power); b.tight = m == 2; b.ring = Some([Act::Item(2), Act::Quick, Act::More][m]); let side = b.beside(false, &mut cv); assert_eq!((side - was).round(), 27.0 + SKY + if m == 2 { SIGN } else { SONG }); b.wide(Isle::Apps, false, &mut cv, whole - side - 16.0); let v = b.draw(Isle::Apps, false, &mut cv); for a in [Act::Music, Act::Weather, Act::Quick, Act::Clock, Act::Item(n - 1)] { assert!(v.iter().any(|x| x.1 == a), "{a:?}"); } assert!(v.iter().enumerate().all(|(i, x)| v[..i].iter().all(|q| q.0.right() <= x.0.x + 1))); cv.png(&d.join(format!("new {t} {n} {m}.png"))); assert_eq!(b.music(true), 0.0); }
              b.song = None; b.sky = None; b.ears.power = None; b.counts.clear(); b.tight = false; b.ring = None; }
            // The box: only what doesn't stand in the bar, five beside each other.
            let was = std::mem::take(&mut b.signs); b.signs = (0..43).map(|i| signs::made(i, pic(i, cv.px(FINE)))).collect(); b.open = true; let (w, h) = (b.wide(Isle::Box, false, &mut cv, 0.0), b.box_high()); assert_eq!((w, h), (216.0, 216.0)); let (w, h) = (cv.px(w), cv.px(h)); cv.resize(w, h); let v = b.draw(Isle::Box, false, &mut cv); assert_eq!(v.len(), 21); assert!(v.iter().all(|(r, a)| r.x > 0 && r.y > 0 && r.right() < w && r.bottom() < h && matches!(a, Act::Sign(i) if i % 2 == 1))); assert!(v[5].0.y > v[4].0.y && v[5].0.x == v[0].0.x); cv.png(&d.join(format!("box {t}.png"))); b.signs = was;
        } c::wear(0); for (s, x) in [("", Style::Cloths), ("bar=rod\n", Style::Cloths), ("key=1\nbar=wood\nglass=5", Style::Wood), ("bar=islands", Style::Islands)] { assert_eq!(Style::of(s), x); }
        let one = |n: &str, w: isize| Item { id: n.into(), app: app(n), pinned: true, wins: vec![w] }; let mut b = Bar::new(); b.items = vec![one("a", 1), one("b", 2), one("c", 3)]; b.front = 1; assert!(b.sway(0.5) && !b.sway(0.6) && !b.sway(0.1)); assert_eq!((b.down(&b.items[0]), b.down(&b.items[1])), (1.0, 0.0));
        // Changed twice in the middle of it: nobody jumps.
        b.front = 2; assert!(b.sway(0.25)); b.front = 3; assert!(b.sway(0.25)); let h = |b: &Bar, n: &str| b.hung.get(n).copied().unwrap_or(0.0); assert_eq!((h(&b, "a"), h(&b, "b"), h(&b, "c")), (0.5, 0.0, 0.25)); b.front = 0; while b.sway(0.25) {} assert!(b.hung.is_empty());
    }
    #[test]
    fn a_program_that_comes_back_has_its_picture() {
        let p = Arc::new(Pic { w: 1, h: 1, px: vec![7] }); let a = App { key: "x".into(), name: "x".into(), plain: "x".into(), how: How::Shell("x".into()), stamp: 0, pic: None, aside: false, loose: false };
        let mut asked: HashSet<String> = ["x".into()].into(); let pics: HashMap<String, Arc<Pic>> = [("x".into(), p)].into(); let open = arrange(&[], &[], &[(1, "x".into(), a.clone())]);
        let mut gone = arrange(&open, &[], &[]); assert!(gone.is_empty()); pictured(&mut gone, &pics, &mut asked); assert!(asked.is_empty(), "it is asked for again"); let mut back = arrange(&gone, &[], &[(2, "x".into(), a)]); pictured(&mut back, &pics, &mut asked); assert!(back[0].app.pic.is_some());
    }
    #[test]
    fn every_offer_is_a_page() { for a in [Act::Quick, Act::Clock, Act::Tongue, Act::Way] { let o = offers(Some(a)); assert!(!o.is_empty()); for n in o.iter().filter(|n| !n.is_empty()) { assert!(PAGES.iter().any(|p| p.name == *n), "{n}"); } } assert!(offers(None).is_empty() && offers(Some(Act::Start)).is_empty() && offers(Some(Act::Item(0))).is_empty()); }
    #[test]
    fn in_words_for_who_cannot_see_it() {
        let mut b = Bar::new(); (b.time, b.day) = ("18:42".into(), "Mon 28 Dec".into()); b.ears.loud = Some(40); let a = app("Paint"); b.items = vec![Item { id: "p".into(), app: a.clone(), pinned: true, wins: vec![5, 6] }, Item { id: "q".into(), app: app("Quiet"), pinned: true, wins: vec![] }]; b.wants.insert(6); let r = R::new(0, 0, 10, 10); let spots = [Act::Start, Act::Item(0), Act::Item(1), Act::Item(9), Act::More, Act::Quick, Act::Clock].map(|a| (r, a));
        let t = b.words(&spots, r); let v: Vec<String> = t.nodes.iter().map(|n| format!("{}/{}", n.name, n.help)).collect(); assert_eq!(v, ["Taskbar/", "Start/", "Paint/Open windows: 2, Wants attention", "Quiet/", "Hidden icons/", "Sound and network/40 %", "18:42, Mon 28 Dec/"]); assert_eq!(t.focus, 0); b.ring = Some(Act::Item(1)); assert_eq!(b.words(&spots, r).nodes[b.words(&spots, r).focus].name, "Quiet"); b.ears.power = Some((63, true)); b.counts = [("p".into(), 3)].into(); b.song = Some(music::Song { title: "Harbour".into(), artist: "Seven Lamps".into(), plays: false }); assert_eq!(b.called(Act::Quick).1, "40 %, Battery 63 %, charging"); assert_eq!(b.called(Act::Item(0)).1, "Open windows: 2, Wants attention, New: 3"); assert_eq!(b.called(Act::Music), ("Harbour, Seven Lamps".into(), "Paused".into())); let old = b.number(Act::Item(0)); b.items.swap(0, 1); assert_eq!(b.number(Act::Item(1)), old, "it stays the same when it moves");
    }
    /// For measuring: `NOREN_SPEED=1`, in the release build. One drawing of a whole 4K taskbar, step by step.
    #[test]
    fn how_long_a_drawing_takes() {
        if std::env::var_os("NOREN_SPEED").is_none() { return; } c::wear(0); c::tune(5); let mut cv = Canvas::new(1.5); let mut b = Bar::new(); b.rod = true; (b.time, b.day) = ("18:42:07".into(), "Mon 28 Dec".into()); b.ears.loud = Some(40); b.items = (0..14).map(|i| { let mut a = app(&format!("App {i}")); a.pic = Some(Arc::new(Pic { w: 42, h: 42, px: vec![0xff3f7bd9; 42 * 42] })); Item { id: a.key.clone(), app: a, pinned: i < 7, wins: if i > 4 { vec![i as isize] } else { vec![] } } }).collect(); b.ways = vec![None; 14]; b.notes = vec![None; 14]; b.front = 6; b.sway(1.0);
        let at = (0, 0, 3840, 2160); let p = Paper::new(None, paper::Lies::Fill, 0x203040, at, at, 160); let t = Instant::now(); let mut back = vec![]; for _ in 0..20 { back = p.behind(0, 0, 3840, 72); } let behind = t.elapsed() / 20; cv.resize(3840, 72); let (mut d, mut l, mut n) = (Duration::ZERO, Duration::ZERO, 0); let side = b.beside(false, &mut cv); b.wide(Isle::Apps, false, &mut cv, 2560.0 - side - 16.0); for i in 0..220 { b.time = format!("18:42:{:02}", i % 60); let t = Instant::now(); b.draw(Isle::Apps, false, &mut cv); let u = Instant::now(); paper::lay(cv.pixels(), |i| back[i]); if i >= 20 { d += u - t; l += u.elapsed(); n += 1; } } println!("behind {behind:?}, draw {:?}, lay {:?}", d / n, l / n);
    }
}

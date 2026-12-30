//! Two folders side by side, each with its own tabs. The one in front lives in `App` itself, like the tab in front does; the other one waits
//! here with everything that belongs to it. To draw it, or to do something with it, the two change places for that moment.
use super::*;

pub struct Half { /** Where it stands in the window, its tabs included. */ frame: R, pub path: String, card: Option<crate::bin::Card>, before: Vec<String>, after: Vec<String>, rows: Vec<Row>, shown: Vec<u32>, by: By, down: bool, pub sel: HashSet<u32>, at: usize, anchor: usize, scroll: i32, ask: String, ticket: u64, waits: Option<Instant>, going: Option<(String, Way)>, deep: Option<Deep>, view: View, other: View, cols: usize, torn: bool, cells: Cells, names: Vec<(usize, R)>, labels: Vec<(usize, R)>, room: (i32, i32, R), pub list_at: R, reveal: bool, tabs: Vec<tabs::Tab>, tab: usize, gone: Vec<String>, wanted: Option<(String, bool)>, aim: Option<(String, String)>, also: Vec<String>, naming: Option<Naming>, address: Option<Naming>, look: Option<Look> }
/// The other half, whether both are wanted and there is room for them, which of them is in front, and how much of the width the left one has.
pub struct Pair { pub far: Option<Box<Half>>, pub on: bool, pub fits: bool, pub second: bool, pub share: f32, /** The other one is being drawn. */ pub drawing: bool, pub frame: R, /** The line between them is being moved. */ pub pulled: bool, all: R }
impl Default for Pair { fn default() -> Pair { Pair { far: None, on: false, fits: false, second: false, share: 0.5, drawing: false, frame: R::default(), pulled: false, all: R::default() } } }

impl Half { #[cfg(test)] pub fn is_calm(&self) -> bool { self.waits.is_none() } #[cfg(test)] pub fn has(&self, n: &str) -> bool { self.rows.iter().any(|r| r.name == n) } pub fn chosen_at(&self, i: usize) -> bool { self.shown.get(i).is_some_and(|r| self.sel.contains(r)) } pub fn waits_for(&self, t: u64) -> bool { self.ticket == t } }
impl App {
    /// Both can be seen.
    pub fn both(&self) -> bool { self.pair.on && self.pair.fits && self.pair.far.is_some() && self.page == Page::Folder }
    /// A button, as it is noted: one of the other half says so.
    pub fn whose(&self, a: Act) -> Act { if self.pair.drawing { Act::Far(Box::new(a)) } else { a } }
    fn exchange(&mut self) {
        let Some(mut o) = self.pair.far.take() else { return }; macro_rules! each { ($($f:ident)*) => { $(std::mem::swap(&mut self.$f, &mut o.$f);)* } }
        each!(card path before after rows shown by down sel at anchor scroll ask ticket waits going deep view other cols torn cells names labels room list_at reveal tabs tab gone wanted aim also naming address look); std::mem::swap(&mut self.pair.frame, &mut o.frame); self.pair.far = Some(o);
    }
    /// The two change places, and so do their buttons.
    fn swap(&mut self) {
        let f = self.pair.frame; self.exchange(); self.pair.second = !self.pair.second;
        for (r, a) in &mut self.hits { *a = match std::mem::replace(a, Act::Nothing) { Act::Far(b) => *b, a if f.has(r.x + r.w / 2, r.y + r.h / 2) && !matches!(a, Act::Split | Act::Edge(_)) => Act::Far(Box::new(a)), a => a }; }
    }
    /// Does something with the other half, without going there.
    #[cfg(test)] pub fn far_scroll(&self) -> i32 { self.pair.far.as_ref().map_or(0, |o| o.scroll) }
    pub(super) fn over_there<T>(&mut self, f: impl FnOnce(&mut App) -> T) -> Option<T> { self.pair.far.as_ref()?; self.swap(); let r = f(self); self.swap(); Some(r) }
    /// Draws the other half. Its buttons are noted as such, so nothing has to be turned round.
    pub fn behind(&mut self, f: impl FnOnce(&mut App)) { self.exchange(); self.pair.drawing = true; f(self); self.pair.drawing = false; self.exchange(); }
    /// The other half comes to the front.
    pub fn turn(&mut self) { if !self.pair.on || self.pair.far.is_none() { return; } self.named(false); self.look = None; self.menu = None; self.lasso = None; self.ring = None; self.ask_on = false; self.grip = None; self.late = None; self.tap = None; self.leaves(); self.swap(); self.title = true; }
    pub(super) fn is_there(&self, x: i32, y: i32) -> bool { self.both() && self.palette.is_none() && !self.hints.at_all.has(x, y) && self.question.is_none() && self.props.is_none() && self.look.is_none() && self.menu.is_none() && self.pair.far.as_ref().is_some_and(|o| o.frame.has(x, y)) }
    /// Whoever clicks into a half wants to work there.
    pub(super) fn touch(&mut self, x: i32, y: i32) { if self.is_there(x, y) { self.turn(); } }
    /// One or two.
    pub fn sides(&mut self) { self.page = Page::Folder; if self.pair.on { self.pair.on = false; return; } if self.pair.far.is_some() { self.pair.on = true; return self.again(); } let p = self.tab_path(self.tab).to_string(); self.next_to(&p); }
    /// Opens a folder in the other half.
    pub fn next_to(&mut self, p: &str) {
        if p.is_empty() { return; } self.page = Page::Folder; let new = self.pair.far.is_none();
        if new { self.pair.far = Some(Box::new(Half { frame: R::default(), path: String::new(), card: None, before: vec![], after: vec![], rows: vec![], shown: vec![], by: self.by, down: self.down, sel: HashSet::new(), at: 0, anchor: 0, scroll: 0, ask: String::new(), ticket: 0, waits: None, going: None, deep: None, view: View::Details, other: View::Large, cols: 1, torn: false, cells: Cells::default(), names: vec![], labels: vec![], room: (1, 0, R::default()), list_at: R::default(), reveal: false, tabs: vec![tabs::Tab::default()], tab: 0, gone: vec![], wanted: None, aim: None, also: vec![], naming: None, address: None, look: None })); }
        self.pair.on = true; self.over_there(|a| if new { a.go(p) } else { a.visit_here(p) });
    }
    /// The last tab of a half was closed, and the other one has the window for itself.
    pub(super) fn half_closed(&mut self) { self.turn(); self.pair.on = false; self.pair.far = None; self.pair.second = false; }
    /// Where the other half is, if something can go there from here.
    pub fn over_to(&self) -> Option<&str> { let o = self.pair.far.as_ref().filter(|_| self.both())?; (!o.path.is_empty() && o.deep.is_none() && o.path != self.path).then_some(&o.path) }
    /// What is chosen goes to the folder beside it.
    pub(super) fn across(&mut self, copy: bool) {
        let Some(to) = self.over_to().map(String::from) else { return }; let v = self.chosen(); if v.is_empty() { return; } if v.iter().any(|r| r.odd) { return self.say(tr("One of these has a name that isn't proper text. This trial version can't move or copy it."), Tone::Bad); }
        let v: Vec<String> = v.iter().map(|r| join(&self.path, &r.name)).collect(); let t = lowly(&to); if v.iter().any(|p| t.starts_with(&lowly(p))) { return self.say(tr("A folder can't go into itself."), Tone::Bad); }
        self.bring(Held { groups: courier::groups(v.into_iter()), copy, theirs: true }, to);
    }

    // ---- where they stand ----

    /// Whether both fit into this room, looked at before anything is drawn.
    pub fn halves_fit(&mut self, w: i32) { self.pair.fits = w >= self.cv.px(580.0); }
    /// The left one, the line between them, the right one.
    pub fn halves(&mut self, all: R) -> (R, R, R) { self.pair.all = all; let g = self.cv.px(10.0); let least = self.cv.px(270.0); let w = (((all.w - g) as f32 * self.pair.share).round() as i32).clamp(least.min((all.w - g) / 2), (all.w - g - least).max((all.w - g) / 2)); (R::new(all.x, all.y, w, all.h), R::new(all.x + w, all.y, g, all.h), R::new(all.x + w + g, all.y, all.w - w - g, all.h)) }
    pub(super) fn pull_line(&mut self, x: i32) { let a = self.pair.all; if a.w > 0 { let s = (x - a.x) as f32 / a.w as f32; /* The middle is easy to find again. */ self.pair.share = if (s - 0.5).abs() < 0.015 { 0.5 } else { s.clamp(0.15, 0.85) }; } }
}

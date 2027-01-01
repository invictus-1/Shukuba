//! What the menu looks like when it opens: five looks, one of which everybody chooses. While one types, each of them turns into the same board (`menu.rs`).
use super::*;
use crate::{recent, theme};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Look { Curtain, Hall, Classic, /** After the menu of Windows 7. */ Seven, /** After that of Windows 10. */ Ten }
impl Look {
    pub const ALL: [Look; 5] = [Look::Curtain, Look::Hall, Look::Classic, Look::Seven, Look::Ten];
    /// Its pinned ones stand below each other, and it grows with them.
    pub fn lists(self) -> bool { matches!(self, Look::Classic | Look::Seven) }
    pub fn name(self) -> &'static str { match self { Look::Curtain => "Curtain", Look::Hall => "Hall", Look::Classic => "Classic", Look::Seven => "Retro 7", Look::Ten => "Retro 10" } }
    pub fn named(n: &str) -> Look { Look::ALL.into_iter().find(|l| l.name() == n).unwrap_or(Look::Curtain) }
}
/// Where the pinned ones stand, as if there were room for all of them. `field` is the part one sees.
#[derive(Default)]
pub struct Plan { pub cells: Vec<R>, /** One for each group: all that belongs to it. */ areas: Vec<R>, pub(super) heads: Vec<R>, pub field: R, total: i32, /** One step of the wheel. */ unit: i32 }
impl Plan { pub(super) fn step(&self) -> i32 { self.unit.max(1) } }
/// What a name is being typed for.
#[derive(Clone, PartialEq, Debug)]
pub enum Naming { /** A new group, for this pinned one. */ New(String), Old(String), /** The place whose weather is shown. */ Town }
const ROW: f32 = 45.0; const HEADING: f32 = 30.0;
/// So many files of a program in its little menu.
const DOCS: usize = 5;

impl Menu {
    /// How large the window should be, before the screen says how much room there is.
    pub fn size(&self) -> (f32, f32) { match self.look {
        Look::Curtain => (W, H), Look::Hall => (1400.0, 600.0), Look::Ten => (884.0, 660.0),
        Look::Classic | Look::Seven => { let g = self.groups().len(); (680.0, (self.pins.len() as f32 * ROW + if g > 1 { g as f32 * HEADING } else { 0.0 } + 166.0).clamp(660.0, if self.look == Look::Seven { 780.0 } else { 1500.0 })) }
    } }

    // ---- groups ----

    /// In their order. Those without one come first.
    pub fn groups(&self) -> Vec<String> { let mut v: Vec<String> = vec![]; if self.pins.iter().any(|p| p.group.is_empty()) { v.push(String::new()); } for p in &self.pins { if !v.contains(&p.group) { v.push(p.group.clone()); } } v }
    /// Each group in one piece.
    pub fn regroup(&mut self) { let g = self.groups(); self.pins.sort_by_key(|p| g.iter().position(|x| *x == p.group)); }
    fn changed(&mut self) { self.regroup(); self.sel = None; self.jobs.push(Job::Pins(self.pins.clone())); if self.look.lists() { self.jobs.push(Job::Look); } }
    pub(super) fn into_group(&mut self, key: &str, g: &str) { if let Some(i) = self.pins.iter().position(|p| p.key == key) { let mut p = self.pins.remove(i); p.group = g.into(); self.pins.push(p); self.changed(); } }
    pub(super) fn apart(&mut self, g: &str) { for p in self.pins.iter_mut().filter(|p| p.group == g) { p.group.clear(); } self.changed(); }
    pub(super) fn named(&mut self, keep: bool) {
        let Some((what, name)) = self.naming.take() else { return }; let name = name.trim().to_string(); if !keep || name.is_empty() { return; }
        match what { Naming::Town => { self.said = Some((tr("Looking…||for a town").into(), false)); self.jobs.push(Job::Town(name)); } Naming::New(k) => self.into_group(&k, &name), Naming::Old(g) => { for p in self.pins.iter_mut().filter(|p| p.group == g) { p.group = name.clone(); } self.changed(); } }
    }
    pub(super) fn off(&self) -> i32 { (self.scroll * self.plan.unit).min(self.plan.total - self.plan.field.h).max(0) }
    /// Where a pinned one would land: before which, and in which group.
    fn landing(&self, x: i32, y: i32) -> Option<(usize, usize, bool)> {
        let f = self.plan.field; if !f.has(x, y) { return None; } let (x, y) = (x - f.x, y - f.y + self.off()); let g = self.groups();
        if let Some(i) = self.plan.cells.iter().position(|c| c.inset(-2).has(x, y)) { return Some((i, g.iter().position(|k| *k == self.pins[i].group)?, true)); }
        let n = self.plan.areas.iter().position(|a| a.has(x, y)).or_else(|| (self.look != Look::Hall && !g.is_empty()).then(|| g.len() - 1))?; Some((self.pins.iter().rposition(|p| p.group == g[n])? + 1, n, false))
    }
    pub(super) fn land(&mut self, i: usize, x: i32, y: i32) {
        let Some((to, g, on)) = self.landing(x, y) else { return }; let g = self.groups()[g].clone(); if i >= self.pins.len() { return; } let mut p = self.pins.remove(i); let to = if !on && i < to { to - 1 } else { to }; p.group = g; self.pins.insert(to.min(self.pins.len()), p); self.changed();
    }
    /// The pinned one next to the chosen one, as it looks on the screen.
    pub(super) fn next(&self, k: Key) -> Option<usize> {
        let n = self.pins.len(); if n == 0 { return None; } let Some(i) = self.sel.filter(|i| *i < n) else { return Some(if matches!(k, Key::Up | Key::Left | Key::PageUp | Key::End) { n - 1 } else { 0 }) };
        let c = &self.plan.cells; if c.len() != n { return Some(i); } let me = c[i];
        let near = |least: i32, down: bool| c.iter().enumerate().filter(|(_, r)| if down { r.y >= me.y + least } else { r.y <= me.y - least }).min_by_key(|(_, r)| ((r.y - me.y).abs(), (r.x - me.x).abs())).map(|x| x.0);
        let page = (self.plan.field.h - me.h).max(me.h); let ends = |down: bool| c.iter().enumerate().max_by_key(|(_, r)| (if down { r.y } else { -r.y }, -(r.x - me.x).abs())).map(|x| x.0);
        Some(match k { Key::Left => i.saturating_sub(1), Key::Right => (i + 1).min(n - 1), Key::Up => near(1, false).unwrap_or(i), Key::Down => near(1, true).unwrap_or(i), Key::PageUp => near(page, false).or_else(|| ends(false)).unwrap_or(i), Key::PageDown => near(page, true).or_else(|| ends(true)).unwrap_or(i), Key::Home => 0, Key::End => n - 1, _ => i })
    }
    pub(super) fn show_pin(&mut self, i: usize) { let (Some(c), u, h) = (self.plan.cells.get(i).copied(), self.plan.unit.max(1), self.plan.field.h) else { return }; let o = self.off(); if c.y < o { self.scroll = c.y / u; } else if c.bottom() > o + h { self.scroll = (c.bottom() - h + u - 1) / u; } }

    // ---- files opened last ----

    /// While somebody looks at them, nothing may move under the mouse: then they wait until the menu is shut.
    pub fn set_recent(&mut self, v: Vec<Recent>, seen: bool) { if seen && self.view == View::Home { self.later = Some(v); } else { self.recent = v; } }
    /// Those that this program opens, by Windows' settings.
    fn docs(&self, app: usize) -> Vec<usize> {
        if !self.recent_on { return vec![]; } let (id, exe) = match &self.apps[app].how { How::Store(i) => (i.to_lowercase(), String::new()), How::Direct { exe, .. } => (String::new(), exe.to_lowercase()), _ => return vec![] };
        self.recent.iter().enumerate().filter(|(_, r)| !r.dir && (!id.is_empty() && r.by.0 == id || !exe.is_empty() && r.by.1 == exe)).map(|x| x.0).take(DOCS).collect()
    }
    /// The little menu of a pinned one: files first if it was the arrow, last otherwise.
    pub(super) fn of_pin(&mut self, i: usize, x: i32, y: i32, arrow: bool) {
        let Some(app) = self.app_of(i) else { return }; let docs: Vec<Item> = self.docs(app).into_iter().map(Item::Doc).collect(); if arrow { if docs.is_empty() { return; } self.sel = Some(i); self.small = Some(Small { x, y, on: Row::App(app), items: docs, pick: None }); return; }
        let mut last = self.of_app(app); let a = &self.apps[app]; let mut v = vec![Item::Open]; if crate::launch::may_admin(&a.how) { v.push(Item::Admin); } v.push(Item::Unpin); v.extend(self.on_bar(app)); if matches!(&a.how, How::Direct { .. }) { v.push(Item::Show); }
        let mine = &self.pins[i].group; v.extend(self.groups().iter().enumerate().filter(|(_, g)| *g != mine).map(|(n, _)| Item::To(n)).take(5)); v.push(Item::Group); v.append(&mut last); v.extend(docs); self.sel = Some(i); self.small = Some(Small { x, y, on: Row::App(app), items: v, pick: None });
    }

    // ---- drawing ----

    pub(super) fn home(&mut self, all: R) { match self.look { Look::Curtain => self.at_the_curtain(all), Look::Hall => self.in_the_hall(all), Look::Classic => self.classic(all), Look::Seven => self.seven(all), Look::Ten => self.ten(all) } }
    fn px(&self, v: f32) -> i32 { self.cv.px(v) }

    fn at_the_curtain(&mut self, all: R) {
        let mut r = all; let foot = r.foot(self.px(60.0)); let cloth = r.top(self.px(100.0)); self.curtain(cloth, 0.0); r.top(self.px(14.0)); let mut r = R::new(r.x + self.px(28.0), r.y, r.w - self.px(56.0), r.h);
        let s = r.top(self.px(48.0)); self.search(s, 12.0, tr("Type to find apps, settings and files, or a sum")); r.top(self.px(12.0)); let mut side = r.tail(self.px(256.0)); r.tail(self.px(20.0));
        let many = self.groups().len() > 1; let hd = if many { R::new(r.x, r.y + self.px(2.0), r.w, self.px(26.0)) } else { r.top(self.px(26.0)) }; r.foot(self.px(6.0)); let (w, h, gap) = (self.px(100.0), self.px(91.0), self.px(4.0)); let cols = ((r.w + gap) / (w + gap)).max(1); self.lay(r, cols, w, h, gap); self.pinned(r, false); if !many || self.scroll == 0 { self.over_pins(hd); }
        if self.recent_on && !self.recent.is_empty() { let mut a = side.top(self.px(26.0 + 4.0 * 44.0 + 8.0)); self.files(&mut a, 4); }
        self.title(&mut side, tr("Folders and settings")); let two = self.recent_on && !self.recent.is_empty(); self.folders(side, if two { 2 } else { 1 }, if two { 38.0 } else { 41.0 });
        self.feet(foot);
    }
    fn in_the_hall(&mut self, all: R) {
        let mut r = all; let foot = r.foot(self.px(60.0)); let head = r.top(self.px(92.0)); self.hall_head(head, 0.0); let mut r = R::new(r.x + self.px(34.0), r.y, r.w - self.px(68.0), r.h);
        let mut low = r.foot(self.px(92.0)); let t = low.top(self.px(26.0)); self.cv.text(HEAD, t, c::soft(), tr("Folders and settings")); let n = self.places.len().max(1) as i32; let gap = self.px(10.0); let w = (low.w - gap * (n - 1)) / n;
        for i in 0..self.places.len() { let b = R::new(low.x + i as i32 * (w + gap), low.y + self.px(2.0), w, self.px(48.0)); let a = Act::Place(i); let lit = self.lit(&a) || self.down.as_ref() == Some(&a); self.cv.boxed(b, 11.0, if lit { c::tint() } else { c::sheet() }, c::edge(), 1.0); let (n, _, s) = self.places[i]; self.cv.icon(s, b.x + self.px(12.0), b.y + self.px(15.0), self.px(18.0), c::acc()); let k = self.px(38.0); self.cv.fit(SMALLER, R::new(b.x + k, b.y, b.w - k - self.px(9.0), b.h), c::ink(), tr(n)); self.spot(b, a); }
        if self.recent_on && !self.recent.is_empty() { let mut side = r.tail(self.px(276.0)); r.tail(self.px(20.0)); let fit = ((side.h - self.px(26.0)) / self.px(44.0)).max(1) as usize; self.files(&mut side, fit); }
        r.foot(self.px(12.0)); self.cards(r); self.pinned(r, false); self.feet(foot);
    }
    fn hall_head(&mut self, r: R, t: f32) {
        self.back(r);
        // A few petals. They sway for a moment when the menu opens.
        for (i, (x, y, a)) in [(0.05, 0.16, 0.3), (0.13, 0.76, 1.9), (0.23, 0.74, 0.9), (0.30, 0.30, 2.6), (0.37, 0.62, 0.5), (0.45, 0.50, 2.9), (0.54, 0.28, 0.8), (0.62, 0.20, 1.6), (0.66, 0.78, 0.2), (0.985, 0.72, 1.2)].into_iter().enumerate() { let go = t * (8.0 + i as f32 % 3.0 * 4.0) * self.cv.scale; self.petal(r.x as f32 + r.w as f32 * x - go, r.y as f32 + r.h as f32 * y + go * 0.6, 10.0 * self.cv.scale, a + t * 0.5, r); }
        let mut h = R::new(r.x + self.px(34.0), r.y + self.px(22.0), r.w - self.px(68.0), self.px(48.0)); let s = h.tail(self.px(430.0)); self.search(s, 24.0, tr("Just start typing")); let w = self.px(42.0); self.logo(h.x, h.y + (h.h - w) / 2, w); h.lead(w + self.px(16.0)); self.cv.text(f(24.0, true), h, c::ink(), "Noren"); 
    }
    fn petal(&mut self, x: f32, y: f32, s: f32, a: f32, clip: R) {
        let (sin, cos) = a.sin_cos(); let q = s.ceil() as i32 + 1; let r = R::new(x as i32 - q, y as i32 - q, 2 * q, 2 * q).and(clip).and(self.cv.clip); let (w, col) = (self.cv.w, c::acc()); let px = self.cv.pixels();
        for j in r.y..r.bottom() { for i in r.x..r.right() { let (dx, dy) = (i as f32 + 0.5 - x, j as f32 + 0.5 - y); let (u, v) = (dx * cos + dy * sin, dy * cos - dx * sin); let d = 0.46 * s * (1.0 - (u / s).powi(2)) - v.abs(); if d > 0.0 { let p = &mut px[(j * w + i) as usize]; *p = blend(col, *p, (d.min(1.0) * 105.0) as u32); } } }
    }
    fn classic(&mut self, all: R) {
        let g = self.px(12.0); let mut r = all.inset(g); let mut left = r.lead((r.w * 57 / 100).min(self.px(376.0))); r.lead(self.px(14.0)); if self.behind.is_some() { self.cv.tint(left, c::strip(), 150); } else { self.cv.round(left, 12.0, c::side()); } left = left.inset(self.px(8.0));
        self.below_the_list(&mut left);
        self.lay(left, 1, left.w, self.px(ROW), 0); self.pinned(left, true);
        // the right side
        let mut h = r.top(self.px(46.0)); let b = h.tail(self.px(44.0)); let a = Act::Go(View::Set); let lit = self.lit(&a); if lit { self.cv.round(b, 9.0, c::tint()); } self.cv.icon(GEAR, b.x + self.px(12.0), b.y + self.px(13.0), self.px(20.0), if lit { c::acc() } else { c::soft() }); self.spot(b, a); h.lead(self.px(12.0)); let w = self.px(28.0); self.logo(h.x, h.y + (h.h - w) / 2, w); h.lead(w + self.px(11.0)); self.cv.text(STRONG, h, c::ink(), "Noren");
        let line = |m: &mut Menu, r: &mut R| { let l = r.top(m.px(13.0)); m.cv.fill(R::new(l.x + m.px(12.0), l.y + m.px(6.0), l.w - m.px(24.0), m.px(1.0)), c::edge()); }; line(self, &mut r);
        let p = r.foot(self.px(46.0)); r.foot(self.px(8.0)); let n = self.places.len() as i32; let f = r.top((n * self.px(39.0)).min(r.h)); self.folders(f, 1, 39.0);
        if self.recent_on && !self.recent.is_empty() && r.h > self.px(13.0 + 26.0 + 88.0) { line(self, &mut r); let fit = ((r.h - self.px(26.0)) / self.px(44.0)).min(8) as usize; self.files(&mut r, fit); }
        self.cv.round(p, 10.0, c::side()); let mut p = p; let more = p.tail(self.px(46.0)); for (b, a) in [(p, Act::Power(Power::ShutDown)), (more, Act::Power2)] { let lit = self.lit(&a) || self.down.as_ref() == Some(&a); if lit { self.cv.round(b, 10.0, c::tint()); } self.spot(b, a); }
        self.cv.icon(POWER, p.x + self.px(12.0), p.y + self.px(13.0), self.px(20.0), c::acc()); self.cv.fit(TEXT, R::new(p.x + self.px(46.0), p.y, p.w - self.px(46.0), p.h), c::ink(), tr("Shut down")); self.cv.icon(path::RIGHT, more.x + self.px(15.0), more.y + self.px(15.0), self.px(16.0), c::soft());
        self.asks_below(all);
    }
    /// The search, and the way to all apps above it.
    fn below_the_list(&mut self, left: &mut R) {
        let k = self.px(12.0);
        let s = left.foot(self.px(46.0)); self.search(s, 10.0, tr("Search apps and files")); left.foot(self.px(8.0)); let a = left.foot(self.px(42.0)); let act = Act::Go(View::All); let lit = self.lit(&act); if lit { self.cv.round(a, 9.0, c::tint()); } self.cv.icon(GRID, a.x + k, a.y + self.px(11.0), self.px(20.0), c::acc()); self.cv.fit(TEXT, R::new(a.x + self.px(46.0), a.y, a.w - self.px(80.0), a.h), c::acc(), tr("All apps")); self.cv.icon(path::RIGHT, a.right() - self.px(28.0), a.y + self.px(13.0), self.px(16.0), c::acc()); self.spot(a, act);
        let l = left.foot(self.px(8.0)); self.cv.fill(R::new(l.x + k, l.y + self.px(3.0), l.w - 2 * k, self.px(1.0)), c::edge());
        // Only whole rows: of one more there would be a sliver of its picture above the line.
        let row = self.px(ROW); if self.groups().len() < 2 && self.pins.len() as i32 * row > left.h && left.h > row { left.h -= left.h % row; }
    }
    /// Questions and answers need more room than there is on one side.
    fn asks_below(&mut self, all: R) { let asks = self.sure.is_some() || self.naming.is_some(); if !asks && (self.said.is_none() || self.word_in_field().is_some()) { return; } /* An answer waits for nobody, so it leaves the search free, which is at the bottom here. */ let end = if asks { all.bottom() } else { self.field.y - self.px(8.0) }; let b = R::new(all.x, end - self.px(62.0), all.w, self.px(62.0)); self.spot(b, Act::Nothing); self.feet(b); }
    /// What was done, if it is short enough to stand in the search field instead of its hint. Only where that is at the bottom.
    fn word_in_field(&mut self) -> Option<String> { if matches!(self.look, Look::Curtain | Look::Hall) || self.sure.is_some() || self.naming.is_some() { return None; } let s = self.said.as_ref().filter(|s| !s.1)?.0.clone(); (self.cv.width(SMALLER, &s) <= self.field.w - self.px(62.0)).then_some(s) }
    /// Dark glass in the colour of the curtain, with a light edge in the middle, as it was in fashion then. White is easy to read on all of it.
    fn gloss(&mut self, r: R) { let top = c::cloth().0; /* See-through it is deeper, so that the words stay readable. */ let top = if c::glass() { theme::mix(top, 0, 90) } else { top }; let n = c::dark_glass(top); let seen = self.behind.is_some(); for y in 0..r.h { let t = y as u32 * 255 / r.h.max(1) as u32; let d = if t < 118 { t / 3 } else { 82 + (t - 118) / 4 }; let x = theme::mix(top, 0, d); let l = R::new(r.x, r.y + y, r.w, 1); if seen { self.cv.tint(l, x, 225); } else { self.cv.fill(l, c::through(x, n)); } } }
    /// After Windows 7: a light list on dark glass, the places beside it as plain words.
    fn seven(&mut self, all: R) {
        const WHITE: u32 = 0xffffff; self.gloss(all); let line = theme::mix(c::cloth().0, WHITE, 150); let mut r = all.inset(self.px(9.0)); let mut left = r.lead((r.w * 60 / 100).min(self.px(390.0))); r.lead(self.px(12.0)); r.tail(self.px(3.0));
        if self.behind.is_some() { self.cv.tint(left, c::panel(), 215); self.cv.ring(left, 6.0, line, 1.0); } else { self.cv.boxed(left, 6.0, c::panel(), line, 1.0); } left = left.inset(self.px(7.0)); self.below_the_list(&mut left); self.lay(left, 1, left.w, self.px(ROW), 0); self.pinned(left, true);
        // Our lantern in a frame, where the picture of the account was.
        let mut h = r.top(self.px(74.0)); let z = self.px(60.0); let f_ = R::new(h.x + self.px(8.0), h.y + self.px(3.0), z, z); let g = h.tail(self.px(40.0)); self.cv.boxed(f_, 7.0, theme::mix(c::cloth().0, 0, 120), line, 1.5); let w = self.px(42.0); self.logo(f_.x + (z - w) / 2, f_.y + (z - w) / 2, w); let t = R::new(f_.right() + self.px(12.0), f_.y, g.x - f_.right() - self.px(12.0), f_.h); self.cv.text(STRONG, t, WHITE, "Noren");
        let dark = |m: &mut Menu, b: R, a: &Act| if m.lit(a) || m.down.as_ref() == Some(a) { m.cv.boxed(b, 4.0, theme::mix(c::cloth().0, 0, 120), line, 1.0); };
        let b = R::new(g.x, g.y + self.px(12.0), g.w, self.px(40.0)); let a = Act::Go(View::Set); dark(self, b, &a); self.cv.icon(GEAR, b.x + self.px(10.0), b.y + self.px(10.0), self.px(20.0), WHITE); self.spot(b, a);
        let p = r.foot(self.px(40.0)); r.foot(self.px(10.0)); for i in 0..self.places.len() { if r.h < self.px(35.0) { break; } let b = r.top(self.px(35.0)); let a = Act::Place(i); dark(self, b, &a); self.cv.fit(TEXT, R::new(b.x + self.px(12.0), b.y, b.w - self.px(18.0), b.h), WHITE, tr(self.places[i].0)); self.spot(b, a); }
        if self.recent_on && !self.recent.is_empty() && r.h > self.px(12.0 + 26.0 + 64.0) {
            let l = r.top(self.px(12.0)); self.cv.fill(R::new(l.x + self.px(10.0), l.y + self.px(6.0), l.w - self.px(20.0), 1), line); let t = r.top(self.px(26.0)); self.cv.fit(HEAD, R::new(t.x + self.px(12.0), t.y, t.w - self.px(18.0), t.h), WHITE, tr("Opened last"));
            for i in 0..self.recent.len().min(8) { if r.h < self.px(32.0) { break; } let b = r.top(self.px(32.0)); let x = self.recent[i].clone(); let a = Act::Recent(i); let busy = self.busy.as_deref() == Some(x.path.as_str()); if busy { self.cv.boxed(b, 4.0, theme::mix(c::cloth().0, 0, 120), WHITE, 1.0); } else { dark(self, b, &a); } self.cv.icon(picture_of(&x.name, x.dir), b.x + self.px(12.0), b.y + self.px(7.0), self.px(18.0), WHITE); self.cv.text(SMALLER, R::new(b.x + self.px(38.0), b.y, b.w - self.px(44.0), b.h), WHITE, if busy { tr("Starting…") } else { &x.name }); self.spot(b, a); }
        }
        // The button with its arrow.
        let mut p = p; let more = p.tail(self.px(38.0)); for (b, a) in [(p, Act::Power(Power::ShutDown)), (more, Act::Power2)] { let on = self.lit(&a) || self.down.as_ref() == Some(&a); self.cv.boxed(b, 4.0, theme::mix(c::cloth().0, 0, if on { 170 } else { 95 }), line, 1.0); self.spot(b, a); }
        self.cv.fit(TEXT, R::new(p.x + self.px(14.0), p.y, p.w - self.px(20.0), p.h), WHITE, tr("Shut down")); self.cv.icon(path::RIGHT, more.x + self.px(11.0), more.y + self.px(12.0), self.px(16.0), WHITE); self.asks_below(all);
    }
    /// After Windows 10: a narrow row of signs, all apps by their letters, and square tiles. Nothing has a round corner.
    fn ten(&mut self, all: R) {
        let mut r = all; let mut rail = r.lead(self.px(52.0)); if self.behind.is_some() { self.cv.tint(rail, c::strip(), 150); } else { self.cv.fill(rail, c::side()); } let step = self.px(46.0); let mut said: Option<(R, String)> = None; let mut signs = vec![(rail.top(step), GRID, Act::Go(View::All))];
        signs.push((rail.foot(step), POWER, Act::Power2)); signs.push((rail.foot(step), GEAR, Act::Go(View::Set))); for i in (0..self.places.len()).rev() { if rail.h < step { break; } signs.push((rail.foot(step), self.places[i].2, Act::Place(i))); }
        for (b, s, a) in signs { let on = self.lit(&a) || self.down.as_ref() == Some(&a) || self.ring.as_ref() == Some(&a); if on { self.cv.fill(b, c::tint()); if let Some(n) = self.sign(&a) { said = Some((b, n)); } } /* Windows' settings have a wheel there already, ours have our lantern. */ if a == Act::Go(View::Set) { let z = self.px(26.0); self.logo(b.x + (b.w - z) / 2, b.y + (b.h - z) / 2, z); } else { let z = self.px(20.0); self.cv.icon(s, b.x + (b.w - z) / 2, b.y + (b.h - z) / 2, z, if on { c::acc() } else { c::ink() }); } self.spot(b, a); }
        let mut mid = r.lead(self.px(292.0)); mid.lead(self.px(8.0)); mid.tail(self.px(14.0)); let s = mid.foot(self.px(58.0)); self.search(R::new(s.x + self.px(4.0), s.y + self.px(8.0), s.w - self.px(4.0), self.px(42.0)), 0.0, tr("Search apps and files")); mid.top(self.px(8.0)); if self.recent_on && !self.recent.is_empty() { self.files(&mut mid, 3); mid.top(self.px(6.0)); }
        self.by_letters(mid); r.top(self.px(14.0)); r.foot(self.px(12.0)); r.tail(self.px(14.0)); r.lead(self.px(4.0)); if self.groups().len() < 2 { let hd = r.top(self.px(28.0)); self.over_pins(hd); }
        let (t, gap) = (self.px(100.0), self.px(4.0)); let cols = ((r.w + gap) / (t + gap)).max(1); self.lay(r, cols, t, t, gap); self.pinned(r, false);
        // What a sign means stands beside it: it has no words of its own.
        if let Some((b, n)) = said.filter(|_| self.small.is_none()) { let w = self.cv.width(TEXT, &n) + self.px(24.0); let q = R::new(b.right() + self.px(4.0), b.y + self.px(6.0), w, b.h - self.px(12.0)); self.cv.shadow(q); self.cv.boxed(q, 0.0, c::btn(), c::edge(), 1.0); self.cv.text_c(TEXT, q, c::ink(), &n); }
        self.asks_below(all);
    }
    /// All apps in a narrow column, rolled by itself.
    fn by_letters(&mut self, r: R) {
        let h = self.px(38.0); let fit = (r.h / h).max(1); self.list_most = (self.lines.len() as i32 - fit).max(0); self.list_at = self.list_at.clamp(0, self.list_most); self.list = r; let old = self.cv.clip(r);
        for (n, i) in (self.list_at as usize..self.lines.len()).take(fit as usize).enumerate() { let b = R::new(r.x, r.y + n as i32 * h, r.w, h); match self.lines[i] { Line::Head(x) => { self.cv.text(HEAD, R::new(b.x + self.px(14.0), b.y, b.w, b.h), c::acc(), &x.to_string()); }
            Line::App(x) => { let a = Act::App(x); let name = self.apps[x].name.clone(); let busy = self.busy.as_deref() == Some(self.apps[x].key.as_str()); if busy || self.lit(&a) || self.down.as_ref() == Some(&a) { self.cv.fill(b, c::tint()); } let z = self.px(SMALL); self.face(Some(x), &name, R::new(b.x + self.px(8.0), b.y + (h - z) / 2, z, z)); self.cv.text(TEXT, R::new(b.x + self.px(46.0), b.y, b.w - self.px(52.0), h), if busy { c::acc() } else { c::ink() }, if busy { tr("Starting…") } else { &name }); self.spot(b, a); } } }
        self.cv.unclip(old); if self.list_most > 0 { let z = (r.h * fit / self.lines.len().max(1) as i32).max(self.px(24.0)); self.cv.fill(R::new(r.right() + self.px(6.0), r.y + (r.h - z) * self.list_at / self.list_most, self.px(3.0), z), c::edge()); }
    }

    // ---- their parts ----

    fn search(&mut self, s: R, rad: f32, t: &str) { self.field = s; let k = self.px(20.0); self.cv.boxed(s, rad, c::sheet(), c::edge(), 1.0); self.cv.icon(path::SEARCH, s.x + self.px(18.0), s.y + (s.h - k) / 2, k, c::acc()); let t_ = R::new(s.x + self.px(52.0), s.y, s.w - self.px(62.0), s.h); self.caret = (t_.x, t_.y + self.px(12.0)); if let Some(w) = self.word_in_field() { self.cv.fit(TEXT, t_, c::acc(), &w); } else if self.here() { let x = self.px(22.0); self.type_line(R::new(t_.x, s.y + (s.h - x) / 2, self.px(1.5).max(1), x)); } else { self.cv.fit(TEXT, t_, c::soft(), t); } }
    fn title(&mut self, r: &mut R, t: &str) { let h = r.top(self.px(26.0)); self.cv.fit(HEAD, R::new(h.x + self.px(12.0), h.y, h.w - self.px(12.0), h.h), c::soft(), t); }
    /// "Pinned" and the way to all apps.
    fn over_pins(&mut self, mut hd: R) { let e = self.cv.width(TEXT, tr("All apps")); let link = hd.tail((e + self.px(22.0)).max(self.px(96.0))); let a = Act::Go(View::All); let col = if self.lit(&a) { c::ink() } else { c::acc() }; let many = self.groups().len() > 1; if !many { let g = self.groups().first().cloned().unwrap_or_default(); self.cv.text(HEAD, hd, c::soft(), if g.is_empty() { tr("Pinned") } else { &g }); if !g.is_empty() { let w = self.cv.width(HEAD, &g) + self.px(8.0); self.spot(R::new(hd.x, hd.y, w.min(hd.w), hd.h), Act::Group(0)); } } self.cv.text(TEXT, R::new(link.right() - e - self.px(20.0), link.y, e + 2, link.h), col, tr("All apps")); self.cv.icon(path::RIGHT, link.right() - self.px(17.0), link.y + self.px(5.0), self.px(16.0), col); self.spot(link, a); }
    fn finish_plan(&mut self, field: R, total: i32, unit: i32) { self.plan.field = field; self.plan.total = total; self.plan.unit = unit.max(1); self.fit = (field.h / unit.max(1)).max(1) as usize; self.most = ((total - field.h).max(0) + unit - 1) / unit.max(1); self.scroll = self.scroll.clamp(0, self.most); }
    /// Groups one below the other. Their names only if there is more than one.
    fn lay(&mut self, r: R, cols: i32, w: i32, h: i32, gap: i32) {
        let g = self.groups(); self.plan = Plan::default(); let (mut y, head) = (0, if g.len() > 1 { self.px(HEADING) } else { 0 });
        for k in &g { let n = self.pins.iter().filter(|p| p.group == *k).count() as i32; let from = y; if head > 0 { self.plan.heads.push(R::new(0, y, r.w, head)); y += head; } for i in 0..n { self.plan.cells.push(R::new(i % cols * (w + gap), y + i / cols * (h + gap), w, h)); } y += (n + cols - 1) / cols * (h + gap); self.plan.areas.push(R::new(0, from, r.w, y - from)); }
        self.finish_plan(r, y - gap, h + gap);
    }
    /// Groups side by side, each on a card.
    fn cards(&mut self, r: R) {
        let g = self.groups(); self.plan = Plan::default(); let n = g.len().max(1) as i32; let (gap, pad, head) = (self.px(18.0), self.px(14.0), self.px(40.0)); let per = n.min((r.w / self.px(310.0)).max(1)).min(3); let cw = (r.w - gap * (per - 1)) / per; let (w, h) = (self.px(94.0), self.px(88.0)); let cols = ((cw - 2 * pad) / w).max(1); let w = (cw - 2 * pad) / cols; let mut y = 0;
        for row in g.chunks(per as usize) {
            let most = row.iter().map(|k| self.pins.iter().filter(|p| p.group == *k).count() as i32).max().unwrap_or(0); let high = head + (most + cols - 1) / cols * h + pad;
            for (c, k) in row.iter().enumerate() { let x = c as i32 * (cw + gap); self.plan.areas.push(R::new(x, y, cw, high)); self.plan.heads.push(R::new(x + pad + self.px(6.0), y + self.px(4.0), cw - 2 * pad, head - self.px(6.0))); for i in 0..self.pins.iter().filter(|p| p.group == *k).count() as i32 { self.plan.cells.push(R::new(x + pad + i % cols * w, y + head + i / cols * h, w, h)); } } y += high + gap;
        } self.finish_plan(r, y - gap, h);
    }
    fn pinned(&mut self, r: R, list: bool) {
        let old = self.cv.clip(r); if self.pins.is_empty() { let t = R::new(r.x + self.px(10.0), r.y + self.px(20.0), r.w - self.px(20.0), self.px(80.0)); self.cv.words(TEXT, t, c::soft(), 22.0, tr("Nothing is pinned yet. Open All apps, and pin with the right mouse button.")); }
        let o = self.off(); let to = |v: R| R::new(r.x + v.x, r.y + v.y - o, v.w, v.h); let from = match self.drag { Some((i, _, _, true)) => Some(i), _ => None }; let land = from.and_then(|_| self.landing(self.mouse.0, self.mouse.1)); let groups = self.groups();
        if self.look == Look::Hall { for (i, a) in self.plan.areas.clone().into_iter().enumerate() { let b = to(a); if b.y < r.bottom() && b.bottom() > r.y { self.cv.boxed(b, 13.0, c::sheet(), if land.is_some_and(|l| l.1 == i) { c::acc() } else { c::edge() }, 1.0); } } }
        for (i, h) in self.plan.heads.clone().into_iter().enumerate() { let b = to(h); if b.y >= r.bottom() || b.bottom() <= r.y { continue; } let a = Act::Group(i); let g = groups[i].clone(); let mine = land.is_some_and(|l| l.1 == i) || self.lit(&a) && !g.is_empty(); let x = if list { self.px(12.0) } else { 0 }; let t = R::new(b.x + x, b.y, b.w - x, b.h); let name = if g.is_empty() { tr("Pinned") } else { &g }; self.cv.text(HEAD, t, if mine { c::acc() } else if self.look == Look::Hall { c::ink() } else { c::soft() }, name); if !g.is_empty() { let w = self.cv.width(HEAD, name) + self.px(8.0); self.spot(R::new(t.x, t.y, w.min(t.w), t.h), a); } }
        for i in 0..self.pins.len() {
            let b = to(self.plan.cells[i]); if b.y >= r.bottom() || b.bottom() <= r.y { continue; } let p = self.pins[i].clone(); let app = self.at.get(&p.key).copied(); let a = Act::Pin(i); let busy = self.busy.as_deref() == Some(p.key.as_str()); let down = self.down.as_ref() == Some(&a); let col = if app.is_some() || self.apps.is_empty() { c::ink() } else { c::soft() }; let rad = if list { 9.0 } else { 11.0 };
            // A square one of cloth, with its name at the lower left.
            if self.look == Look::Ten {
                if self.behind.is_some() { self.cv.tint(b, c::cloth().0, 225); } else { self.cv.fill(b, c::cloth().0); } self.spot(b, a.clone()); if busy || self.sel == Some(i) { self.cv.ring(b, 0.0, c::ink(), 2.0); } else if down || self.lit(&a) || land.is_some_and(|l| l.2 && l.0 == i) { self.cv.ring(b, 0.0, c::acc(), 2.0); }
                let s = self.px(ICON); if from != Some(i) { let g = if down { self.px(3.0) } else { 0 }; self.face(app, &p.name, R::new(b.x + (b.w - s) / 2, b.y + self.px(20.0), s, s).inset(g)); } self.cv.text(TILE, R::new(b.x + self.px(8.0), b.bottom() - self.px(26.0), b.w - self.px(12.0), self.px(20.0)), c::SIGNS, if busy { tr("Starting…") } else { &p.name }); continue;
            }
            if busy || down { self.cv.boxed(b, rad, c::tint(), c::acc(), 1.5); } else if self.sel == Some(i) { self.cv.boxed(b, rad, c::tint(), c::acc(), 1.5); } else if self.lit(&a) || self.lit(&Act::Arrow(i)) { self.cv.round(b, rad, c::tint()); }
            if land.is_some_and(|l| l.2 && l.0 == i) { if list { self.cv.fill(R::new(b.x + self.px(8.0), b.y, b.w - self.px(16.0), self.px(2.0)), c::acc()); } else { self.cv.round(R::new(b.x - self.px(3.0), b.y + self.px(8.0), self.px(3.0), b.h - self.px(16.0)), 1.5, c::acc()); } }
            self.spot(b, a);
            if list {
                let s = self.px(30.0); if from != Some(i) { self.face(app, &p.name, R::new(b.x + self.px(10.0), b.y + (b.h - s) / 2, s, s)); } let mut t = R::new(b.x + self.px(54.0), b.y, b.w - self.px(58.0), b.h); let arrow = t.tail(self.px(40.0));
                if busy { self.cv.fit(TEXT, t, c::acc(), tr("Starting…")); } else { if self.cv.width(TEXT, &p.name) <= t.w { self.cv.text(TEXT, t, col, &p.name); } else { self.short(t, col, &p.name); } if app.is_some_and(|a| !self.docs(a).is_empty()) { let a = Act::Arrow(i); let lit = self.lit(&a); self.cv.icon(path::RIGHT, arrow.x + self.px(12.0), arrow.y + (arrow.h - self.px(16.0)) / 2, self.px(16.0), if lit { c::acc() } else { c::soft() }); self.spot(arrow, a); } }
            } else {
                let s = self.px(ICON); if from != Some(i) { let g = if down { self.px(3.0) } else { 0 }; self.face(app, &p.name, R::new(b.x + (b.w - s) / 2, b.y + self.px(9.0), s, s).inset(g)); } let t = R::new(b.x + self.px(3.0), b.y + self.px(52.0), b.w - self.px(6.0), self.px(36.0)); if busy { self.cv.fit_c(TILE, R::new(t.x, t.y, t.w, t.h / 2), c::acc(), tr("Starting…")); } else { self.two(t, col, &p.name); }
            }
        }
        self.cv.unclip(old); if self.most > 0 { let h = (r.h * r.h / self.plan.total.max(1)).max(self.px(24.0)); let y = r.y + (r.h - h) * o / (self.plan.total - r.h).max(1); self.cv.round(R::new(r.right() + self.px(if list { 2.0 } else { 6.0 }), y, self.px(4.0), h), 2.0, c::edge()); }
    }
    fn files(&mut self, r: &mut R, most: usize) {
        self.title(r, tr("Opened last")); let now = recent::now();
        for i in 0..self.recent.len().min(most) { let b = r.top(self.px(44.0)); let x = self.recent[i].clone(); let a = Act::Recent(i); let busy = self.busy.as_deref() == Some(x.path.as_str()); let lit = self.lit(&a) || self.down.as_ref() == Some(&a) || busy; if lit { self.cv.round(b, 9.0, c::tint()); }
            self.cv.icon(picture_of(&x.name, x.dir), b.x + self.px(12.0), b.y + self.px(13.0), self.px(19.0), c::acc()); let k = self.px(42.0); let t = R::new(b.x + k, b.y + self.px(3.0), b.w - k - self.px(6.0), self.px(20.0)); self.cv.text(f(14.0, false), t, c::ink(), &x.name); self.cv.text(TILE, R::new(t.x, b.y + self.px(22.0), t.w, self.px(18.0)), if busy { c::acc() } else { c::soft() }, &if busy { tr("Starting…").into() } else { recent::when(x.at, now) }); self.spot(b, a); }
    }
    fn folders(&mut self, r: R, cols: i32, h: f32) {
        let (h, w) = (self.px(h), r.w / cols); for i in 0..self.places.len() { let j = i as i32; let b = R::new(r.x + j % cols * w, r.y + j / cols * h, w, h); if b.bottom() > r.bottom() + 1 { break; } let (n, _, s) = self.places[i]; let a = Act::Place(i); let lit = self.lit(&a) || self.down.as_ref() == Some(&a); if lit { self.cv.round(b, 9.0, c::tint()); }
            let z = self.px(19.0); self.cv.icon(s, b.x + self.px(12.0), b.y + (h - z) / 2, z, if lit { c::acc() } else { c::soft() }); let k = self.px(if cols > 1 { 38.0 } else { 44.0 }); self.cv.fit(if cols > 1 { SMALLER } else { TEXT }, R::new(b.x + k, b.y, b.w - k, b.h), c::ink(), tr(n)); self.spot(b, a); }
    }
    /// One line, or more in smaller letters if it is long.
    fn line(&mut self, r: R, col: u32, s: &str) {
        if self.cv.width(TEXT, s) <= r.w { self.cv.text(TEXT, r, col, s); return; } let (mut font, mut h) = (SMALLER, 0); for v in [13.0, 12.0, 11.0, 10.5] { font = f(v, false); h = self.cv.words_h(font, r.w, v * 1.36, s); if h <= r.h { break; } }
        #[cfg(test)] if h > r.h { self.cv.cut.push((s.into(), h, r.h)); }
        self.cv.words(font, R::new(r.x, r.y + (r.h - h) / 2, r.w, h), col, font.px * 1.36, s);
    }
    pub(super) fn question(&self) -> Option<&'static str> { self.sure.map(|p| match p { Power::Restart => tr("Restart now? Programs with unsaved work will ask first."), Power::SignOut => tr("Sign out now? Programs with unsaved work will ask first."), Power::Bin => tr("Empty Windows' Recycle Bin? Everything in it is then gone for good."), _ => tr("Shut down now? Programs with unsaved work will ask first.") }) }
    /// What the name is for that is being typed.
    pub(super) fn asked_name(&self) -> &'static str { if matches!(self.naming, Some((Naming::Town, _))) { tr("Town or city") } else { tr("Name of the group") } }
    pub(super) fn feet(&mut self, r: R) {
        self.cv.fill(r, c::sheet()); self.cv.fill(R::new(r.x, r.y, r.w, self.px(1.0)), c::edge()); let mut r = R::new(r.x + self.px(20.0), r.y, r.w - self.px(40.0), r.h);
        let two = |m: &mut Menu, r: &mut R, v: [(&str, Act, bool); 2]| for (t, a, main) in v { let w = m.cv.width(STRONG, t) + m.px(36.0); let b = r.tail(w); let b = R::new(b.x, b.y + m.px(11.0), b.w, b.h - m.px(22.0)); let lit = m.lit(&a); if main { m.cv.round(b, 9.0, if lit { c::ink() } else { c::acc() }); } else { m.cv.boxed(b, 9.0, if lit { c::tint() } else { c::btn() }, c::edge(), 1.0); } m.cv.text_c(STRONG, b, if main { if lit { c::bg() } else { c::on() } } else { c::ink() }, t); m.spot(b, a); r.tail(m.px(10.0)); };
        if let Some((_, name)) = self.naming.clone() {
            two(self, &mut r, [(tr("Cancel"), Act::Name(false), false), (tr("Keep||a name"), Act::Name(true), true)]); let w = self.cv.text(TEXT, r, c::soft(), self.asked_name()); r.lead(w + self.px(14.0)); let b = R::new(r.x, r.y + self.px(10.0), r.w.min(self.px(320.0)), r.h - self.px(20.0)); self.field = b; self.cv.boxed(b, 9.0, c::bg(), c::acc(), 1.0); let t = R::new(b.x + self.px(12.0), b.y, b.w - self.px(24.0), b.h);
            let old = self.cv.clip(t); let w = self.cv.width(TEXT, &name) + if name.ends_with(' ') { self.px(4.0) } else { 0 }; let o = (w - t.w + self.px(4.0)).max(0); self.cv.text(TEXT, R::new(t.x - o, t.y, w + 4, t.h), c::ink(), &name); self.type_line(R::new(t.x - o + w + 1, t.y + self.px(9.0), self.px(1.5), t.h - self.px(18.0))); self.cv.unclip(old); self.caret = (t.x - o + w, t.y + self.px(8.0)); return;
        }
        if let Some(p) = self.sure {
            let (q, y) = (self.question().unwrap_or_default(), match p { Power::Restart => tr("Restart"), Power::SignOut => tr("Sign out"), Power::Bin => tr("Empty it||the recycle bin"), _ => tr("Shut down") }); /* The one that does nothing lies where the click before was. */ two(self, &mut r, [(tr("Stay here"), Act::No, true), (y, Act::Yes, false)]); self.line(r, c::ink(), q); return;
        }
        if matches!(self.look, Look::Curtain | Look::Hall) {
            let v = [(POWER, tr("Shut down"), Power::ShutDown), (AGAIN, tr("Restart"), Power::Restart), (OUT, tr("Sign out"), Power::SignOut), (MOON, tr("Sleep"), Power::Sleep), (path::LOCK, tr("Lock"), Power::Lock)];
            // All five the same size, and small enough to stand beside each other.
            let free = r.w - self.px(42.0) - if self.look == Look::Hall { self.cv.width(TEXT, tr("All apps")) + self.px(48.0) } else { 0 }; let mut font = TEXT; while font.px > 11.0 && v.iter().map(|x| self.cv.width(font, x.1) + self.px(58.0)).sum::<i32>() > free { font.px -= 0.5; }
            for (s, t, p) in v {
                let w = self.cv.width(font, t) + self.px(48.0); let b = r.tail(w); let b = R::new(b.x, b.y + self.px(10.0), b.w, b.h - self.px(20.0)); let a = Act::Power(p); let lit = self.lit(&a) || self.down.as_ref() == Some(&a); if lit { self.cv.round(b, 9.0, c::tint()); }
                self.cv.icon(s, b.x + self.px(10.0), b.y + (b.h - self.px(19.0)) / 2, self.px(19.0), if lit { c::acc() } else { c::soft() }); self.cv.text(font, R::new(b.x + self.px(36.0), b.y, b.w - self.px(38.0), b.h), if lit { c::ink() } else { c::soft() }, t); self.spot(b, a);
            }
            let g = R::new(r.x - self.px(8.0), r.y + self.px(10.0), self.px(40.0), r.h - self.px(20.0)); let a = Act::Go(View::Set); let lit = self.lit(&a); if lit { self.cv.round(g, 9.0, c::tint()); } self.cv.icon(GEAR, g.x + self.px(10.0), g.y + (g.h - self.px(20.0)) / 2, self.px(20.0), if lit { c::acc() } else { c::soft() }); self.spot(g, a); r.lead(self.px(42.0));
            if self.look == Look::Hall { let t = tr("All apps"); let w = self.cv.width(TEXT, t) + self.px(24.0); let b = r.lead(w); let b = R::new(b.x, b.y + self.px(10.0), b.w, b.h - self.px(20.0)); let a = Act::Go(View::All); let lit = self.lit(&a); if lit { self.cv.round(b, 9.0, c::tint()); } self.cv.text_c(TEXT, b, c::acc(), t); self.spot(b, a); r.lead(self.px(12.0)); }
        }
        match self.said.clone() { Some((s, bad)) => self.line(r, if bad { c::bad() } else { c::acc() }, &s), None if self.look == Look::Curtain && r.w >= self.px(110.0) => { let w = self.px(28.0); self.logo(r.x, r.y + (r.h - w) / 2, w); r.lead(w + self.px(11.0)); self.cv.text(STRONG, r, c::ink(), "Noren"); } _ => {} }
    }

    // ---- movement ----

    /// Whether anything moves when it opens.
    pub fn sways(&self) -> bool { self.moves && self.view == View::Home && matches!(self.look, Look::Curtain | Look::Hall) && self.small.is_none() && self.drag.is_none() }
    /// One picture of the movement, from 0 to 1. It begins and ends exactly as the menu looks at rest. Says what was drawn anew.
    pub fn sway(&mut self, t: f32) -> Option<R> {
        if !self.sways() { return None; } let t = (t.clamp(0.0, 1.0) * std::f32::consts::PI).sin(); let t = if t < 0.001 { 0.0 } else { t }; let n = self.spots.len(); let told = self.cv.told.take(); // those words are known
        let r = if self.look == Look::Curtain { let r = R::new(0, 0, self.cv.w, self.px(100.0)); self.back(r); self.curtain(r, t); r } else { let r = R::new(0, 0, self.cv.w, self.px(92.0)); self.hall_head(r, t); r }; self.spots.truncate(n); self.cv.told = told; Some(r)
    }

    // ---- settings ----

    pub(super) fn settings(&mut self, r: R) {
        let old = self.cv.clip(r); let step = self.px(52.0); let y = r.y - self.scroll * step; self.laid.clear(); self.laying = Some(y); self.steps = (step, r.h); let wide = r.w > self.px(1050.0); let half = (r.w - self.px(28.0)) / 2; let mut a = R::new(r.x, y, if wide { half } else { r.w }, 1 << 20); let mut b = R::new(r.right() - half, y, half, 1 << 20);
        self.update_(&mut a); a.top(self.px(4.0)); self.choose(&mut a); let end = if wide { self.switches_(&mut b); self.buttons(&mut a); a.y.max(b.y) } else { self.switches_(&mut a); self.buttons(&mut a); a.y }; self.laying = None; self.cv.unclip(old);
        self.most = ((end - y - r.h).max(0) + step - 1) / step; self.scroll = self.scroll.clamp(0, self.most); if self.most > 0 { let h = r.h * r.h / (end - y).max(1); self.cv.round(R::new(r.right() + self.px(6.0), r.y + (r.h - h) * self.scroll / self.most, self.px(5.0), h), 2.0, c::edge()); }
    }
    fn choose(&mut self, r: &mut R) {
        let k = self.px(74.0); let gap = self.px(6.0); let mut b = r.top(self.px(42.0)); let l = b.lead(k); self.cv.fit(TEXT, R::new(l.x, l.y, l.w - gap, l.h), c::ink(), tr("Look||settings: curtain, hall or classic")); let n = if b.w < self.px(560.0) { 3 } else { 5 }; let w = (b.w - (n - 1) * gap) / n; if n == 3 { r.top(self.px(48.0)); }
        for (i, x) in Look::ALL.into_iter().enumerate() { let i = i as i32; let c = R::new(b.x + i % n * (w + gap), b.y + i / n * self.px(48.0), w, b.h); let a = Act::Look(x); let on = self.look == x; self.cv.boxed(c, 9.0, if on { c::tint() } else if self.lit(&a) { c::btn() } else { c::sheet() }, if on { c::acc() } else { c::edge() }, if on { 1.5 } else { 1.0 }); self.cv.fit_c(TEXT, c, c::ink(), tr(x.name())); self.spot(c, a); } r.top(self.px(8.0));
        let per = if r.w < self.px(740.0) { 4 } else { 8 }; let w = (r.w - k - (per - 1) * gap) / per;
        for (n, line) in (0..8usize).collect::<Vec<_>>().chunks(per as usize).enumerate() { let mut b = r.top(self.px(38.0)); let l = b.lead(k); if n == 0 { self.cv.fit(TEXT, R::new(l.x, l.y, l.w - gap, l.h), c::ink(), tr("Colours")); } for (j, &i) in line.iter().enumerate() { let q = R::new(b.x + j as i32 * (w + gap), b.y, w, b.h); let a = Act::Theme(i); let (bg, ink, road) = theme::sample(i); let on = theme::index() == i; self.cv.boxed(q, 9.0, bg, if on || self.lit(&a) { c::acc() } else { c::edge() }, if on { 2.0 } else { 1.0 }); let d = self.px(9.0); self.cv.round(R::new(q.x + self.px(9.0), q.y + (q.h - d) / 2, d, d), 4.5, road); self.cv.fit(TILE, R::new(q.x + self.px(24.0), q.y, q.w - self.px(28.0), q.h), ink, tr(theme::ALL[i].name)); self.spot(q, a); } r.top(gap); } r.top(self.px(2.0));
        self.accents_(r, k); self.steps_(r, k); let shut = !self.clear || self.behind.is_some(); if shut { let mut b = r.top(self.px(20.0)); b.lead(k); self.cv.fit(TILE, b, c::soft(), if self.behind.is_some() { tr("Not together with a picture of your own behind the menu.") } else if !crate::blurs() { tr("Only from Windows 11, version 22H2, on.") } else { tr("Switched off in Windows' settings, under Colours.") }); } r.top(self.px(6.0));
        let v: Vec<Option<Lang>> = std::iter::once(None).chain(Lang::ALL.map(Some)).collect();
        for (n, line) in v.chunks(per as usize).enumerate() { let mut b = r.top(self.px(34.0)); let l = b.lead(k); if n == 0 { self.cv.fit(TEXT, R::new(l.x, l.y, l.w - gap, l.h), c::ink(), tr("Language")); } for (j, x) in line.iter().enumerate() { let q = R::new(b.x + j as i32 * (w + gap), b.y, w, b.h); let a = Act::Speak(*x); let on = words::chosen() == *x; self.cv.boxed(q, 9.0, if on { c::tint() } else if self.lit(&a) { c::btn() } else { c::sheet() }, if on { c::acc() } else { c::edge() }, if on { 1.5 } else { 1.0 }); self.cv.fit_c(TILE, q.inset(3), c::ink(), x.map_or(tr("Like Windows"), |l| l.name())); self.spot(q, a); } r.top(gap); } r.top(self.px(6.0));
    }
    /// How much shines through: off, and ten steps beside each other, filled up to the chosen one. The menu itself shows at once how it looks.
    fn steps_(&mut self, r: &mut R, k: i32) { let s = tr("Glass||settings: how much shines through the menu"); self.steps_of(r, k, s, self.glass, c::CLEAR, Act::Glass); }
    fn steps_of(&mut self, r: &mut R, k: i32, name: &str, at: u8, most: u8, act: fn(u8) -> Act) {
        let gap = self.px(6.0); let mut b = r.top(self.px(34.0)); let l = b.lead(k); self.cv.fit(TEXT, R::new(l.x, l.y, l.w - gap, l.h), c::ink(), name);
        let (a, on) = (act(0), at == 0); let q = b.lead(self.px(58.0)); self.cv.boxed(q, 9.0, if on { c::tint() } else if self.lit(&a) { c::btn() } else { c::sheet() }, if on { c::acc() } else { c::edge() }, if on { 1.5 } else { 1.0 }); self.cv.fit_c(TILE, q.inset(3), c::ink(), tr("Off||settings")); self.spot(q, a); b.lead(gap);
        let say = b.tail(self.px(52.0)); let s = if at == 0 { String::new() } else { format!("{} %", at as i32 * 10) }; self.cv.fit_c(TILE, say, c::soft(), &s); let n = most as i32;
        for i in 1..=n { let (x0, x1) = (b.x + (i - 1) * b.w / n, b.x + i * b.w / n); let a = act(i as u8); let full = i <= at as i32; let h = self.px(if self.lit(&a) || i == at as i32 { 20.0 } else { 12.0 }); let q = R::new(x0, b.y + (b.h - h) / 2, x1 - x0 - self.px(3.0), h); let col = if full { theme::mix(c::edge(), c::acc(), 90 + i as u32 * 165 / n as u32) } else if self.lit(&a) { c::soft() } else { c::edge() }; self.cv.round(q, 4.0, col); self.spot(R::new(x0, b.y, x1 - x0, b.h), a); }
        r.top(gap);
    }
    /// A colour of one's own for this theme: the theme's by itself at the left, then thirteen in three strengths.
    fn accents_(&mut self, r: &mut R, k: i32) {
        let (gap, high) = (self.px(6.0), self.px(22.0)); let mut b = r.top(3 * high + 2 * gap); let l = b.lead(k); self.cv.fit(TEXT, R::new(l.x, l.y, l.w - gap, self.px(34.0)), c::ink(), tr("Accent||settings: a colour of one's own")); let own = theme::accent(theme::index());
        let mine = own.filter(|c| !theme::ACCENTS.iter().any(|a| a.1.contains(c))); let mut left = b.lead(self.px(104.0)); let half = (left.h - gap) / 2;
        for (a, on, dot, s) in [(Act::Accent(None), own.is_none(), Some(theme::ALL[theme::index()].plain()), tr("Theme's||the colour a theme has by itself")), (Act::OwnAccent, mine.is_some(), mine, tr("Your own …||button: choose a colour"))] {
            let q = left.top(half); left.top(gap); self.cv.boxed(q, 9.0, if on { c::tint() } else if self.lit(&a) { c::btn() } else { c::sheet() }, if on { c::acc() } else { c::edge() }, if on { 1.5 } else { 1.0 }); let mut t = q.inset(3); if let Some(x) = dot { let d = self.px(12.0); self.cv.round(R::new(q.x + self.px(9.0), q.y + (q.h - d) / 2, d, d), 6.0, x); t.lead(self.px(20.0)); } self.cv.fit_c(TILE, t, c::ink(), s); self.spot(q, a); }
        b.lead(gap); let n = theme::ACCENTS.len() as i32;
        for (i, (_, v)) in theme::ACCENTS.iter().enumerate() { for (j, x) in v.iter().enumerate() { let (x0, x1) = (b.x + i as i32 * b.w / n, b.x + (i as i32 + 1) * b.w / n); let q = R::new(x0, b.y + j as i32 * (high + gap), x1 - x0 - self.px(4.0), high); let a = Act::Accent(Some(*x)); let on = own == Some(*x); let lit = self.lit(&a); if on || lit { self.cv.boxed(R::new(q.x - 2, q.y - 2, q.w + 4, q.h + 4), 8.0, c::bg(), if on { c::ink() } else { c::soft() }, if on { 2.0 } else { 1.0 }); } self.cv.round(if on { q.inset(self.px(2.0)) } else { q }, 6.0, *x); self.spot(q, a); } }
        r.top(self.px(10.0));
    }
    /// How the date under the clock is written: the one that is chosen, and a click opens the list of all.
    fn days_(&mut self, r: &mut R) {
        let b = r.top(self.px(52.0)); let b = R::new(b.x, b.y, b.w, b.h - self.px(5.0)); let a = Act::Days; let lit = self.lit(&a); self.cv.boxed(b, 10.0, if lit { c::btn() } else { c::sheet() }, c::edge(), 1.0); let (k, wide) = (self.px(16.0), self.px(224.0));
        for (f, y, h, col, t) in [(f(14.0, false), 3.0, 21.0, c::ink(), tr("Date on the clock")), (TILE, 23.0, 19.0, c::soft(), tr("On Noren's own taskbar."))] { self.cv.fit(f, R::new(b.x + k, b.y + self.px(y), b.w - wide - 2 * k, self.px(h)), col, t); }
        let q = R::new(b.right() - wide - self.px(12.0), b.y + self.px(7.0), wide, b.h - self.px(14.0)); self.cv.boxed(q, 9.0, if lit { c::tint() } else { c::btn() }, c::acc(), 1.0); let d = self.px(14.0); self.cv.icon(path::DOWN, q.right() - d - self.px(10.0), q.y + (q.h - d) / 2, d, c::soft());
        let s = self.day.write(&crate::date::today(), self.weekday); self.cv.fit(TEXT, R::new(q.x + self.px(12.0), q.y, q.w - self.px(40.0), q.h), c::ink(), &s); self.spot(b, a);
    }
    fn switches_(&mut self, r: &mut R) {
        let place: String = self.town.chars().take(24).collect(); let sky = if self.weather { fill!("{p}. Asks open-meteo.com every half hour, with this place alone.", p = place) } else { tr("Asks open-meteo.com every half hour, with the place you name. Off, nothing is asked.").into() };
        for (t, sub, a, on) in [(tr("The Windows key opens Noren"), tr("Ctrl + Esc opens what it always did."), Act::Key, self.key_on), (tr("The Start button opens Noren"), tr("The right mouse button there does what it always did."), Act::Button, self.button_on), (tr("Noren's own taskbar"), if self.bar_aside && !self.bar_on { tr("Only with Windows' taskbar at the lower edge. Move it there first.") } else { tr("New, and still being tried. Windows' own comes back as soon as ours ends.") }, Act::Bar, self.bar_on), (tr("Seconds on the clock"), tr("On Noren's own taskbar."), Act::Seconds, self.seconds), (tr("The weekday with the numbers"), tr("On Noren's own taskbar."), Act::Weekday, self.weekday), (tr("Music on the taskbar"), tr("While something plays. A click stops it and goes on, the wheel makes it louder."), Act::Music, self.music), (tr("Weather on the taskbar"), sky.as_str(), Act::Weather, self.weather), (tr("Typing finds files on all drives"), tr("By a list of their names, shared with Kaidō. No file is opened for it."), Act::Files, self.files_on), (tr("Show the files opened last"), tr("Windows keeps that list. Noren only reads it."), Act::RecentOn, self.recent_on), (tr("Movement"), tr("Small ones, when it opens, closes and changes. Cut short when the PC can't keep up."), Act::Moves, self.moves), (tr("Your own picture behind the menu"), if self.behind.is_some() { tr("Switched off, Noren's copy of it is gone. The picture itself stays.") } else { tr("Find one by typing its name, then choose it with the right mouse button.") }, Act::Behind, self.behind.is_some()), (tr("Look for updates once a day"), tr("While you use Noren. It asks GitHub and only tells you. Nothing is downloaded without a click."), Act::Daily, self.daily), (tr("Start with Windows"), tr("Right after signing in. The only thing Noren changes in Windows."), Act::SignIn, self.sign_in)] {
            if matches!(a, Act::Seconds | Act::Weekday | Act::Music | Act::Weather) && !self.bar_on || a == Act::Weekday && !self.day.numbers() { continue; }
            let b = r.top(self.px(52.0)); let b = R::new(b.x, b.y, b.w, b.h - self.px(5.0)); self.cv.boxed(b, 10.0, if self.lit(&a) { c::btn() } else { c::sheet() }, c::edge(), 1.0); let k = self.px(16.0); self.cv.fit(f(14.0, false), R::new(b.x + k, b.y + self.px(3.0), b.w - self.px(96.0), self.px(21.0)), c::ink(), t); self.cv.fit(TILE, R::new(b.x + k, b.y + self.px(23.0), b.w - self.px(96.0), self.px(19.0)), c::soft(), sub);
            let s = R::new(b.right() - self.px(60.0), b.y + (b.h - self.px(24.0)) / 2, self.px(44.0), self.px(24.0)); self.cv.boxed(s, 12.0, if on { c::acc() } else { c::btn() }, if on { c::acc() } else { c::soft() }, 1.0); let d = self.px(16.0); self.cv.round(R::new(if on { s.right() - d - self.px(4.0) } else { s.x + self.px(4.0) }, s.y + self.px(4.0), d, d), 8.0, if on { c::on() } else { c::soft() }); self.spot(b, a.clone());
            if a == Act::Seconds { self.days_(r); }
            if a == Act::Weather && on { let b = r.top(self.px(40.0)); let t = tr("Another place …"); let q = R::new(b.x, b.y, self.cv.width(TEXT, t) + self.px(32.0), b.h - self.px(5.0)); let a = Act::Town; self.cv.boxed(q, 9.0, if self.lit(&a) { c::tint() } else { c::btn() }, c::edge(), 1.0); self.cv.text_c(TEXT, q, c::ink(), t); self.spot(q, a); }
            if a == Act::Bar && on { let gap = self.px(6.0); let b = r.top(self.px(40.0)); let w = (b.w - 2 * gap) / 3; for (i, x) in crate::bar::Style::ALL.into_iter().enumerate() { let q = R::new(b.x + i as i32 * (w + gap), b.y, w, b.h - self.px(5.0)); let a = Act::Bars(x); let on = self.style == x; self.cv.boxed(q, 9.0, if on { c::tint() } else if self.lit(&a) { c::btn() } else { c::sheet() }, if on { c::acc() } else { c::edge() }, if on { 1.5 } else { 1.0 }); self.cv.fit_c(TEXT, q, c::ink(), x.name()); self.spot(q, a); } if self.style != crate::bar::Style::Islands { let k = self.px(150.0); self.steps_of(r, k, tr("See-through curtain||settings: of the taskbar"), self.veil, crate::bar::VEILS, Act::Veil); } }
        }
    }
    /// Updates: how it stands, and what a click does next.
    fn update_(&mut self, r: &mut R) {
        let (say, does) = match &self.fresh_ {
            Fresh::Quiet => (fill!("This is Noren {v}.", v = env!("CARGO_PKG_VERSION")), tr("Look for an update")), Fresh::Asking => (tr("Looking…||for an update").into(), ""),
            Fresh::Newest => (fill!("Noren {v} is the newest.", v = env!("CARGO_PKG_VERSION")), tr("Look again||for an update")), Fresh::Nothing => (tr("No Noren has been released yet.").into(), tr("Look again||for an update")),
            Fresh::There(x) => (fill!("Noren {v} is there.", v = x.version), tr("Download||an update")), Fresh::Loading(v) => (fill!("Downloading Noren {v}…", v = v), ""), Fresh::Ready(v) => (fill!("Noren {v} is ready. Your settings stay.", v = v), tr("Open its setup")),
            Fresh::Bad(w) => (match w { Fail::Reach => tr("GitHub can't be reached. Is the PC online?"), Fail::Limit => tr("GitHub is asked too often just now. Try again in an hour."), Fail::Http(_) | Fail::Answer => tr("GitHub's answer can't be read. Try again later."), Fail::NoSetup => tr("The newest release has no setup for Noren."), Fail::Save => tr("The download couldn't be saved. Is the drive full?"), Fail::Open => tr("Windows didn't open the setup."), Fail::Sent | Fail::Big | Fail::Unsigned | Fail::NotNewer => tr("The download isn't what it should be. Noren didn't keep it.") }.into(), tr("Try again||looking for an update")) };
        let b = r.top(self.px(52.0)); let mut b = R::new(b.x, b.y, b.w, b.h - self.px(5.0)); let bad = matches!(self.fresh_, Fresh::Bad(_)); self.cv.boxed(b, 10.0, c::sheet(), if matches!(self.fresh_, Fresh::There(_) | Fresh::Ready(_)) { c::acc() } else { c::edge() }, 1.0); b.lead(self.px(16.0)); b.tail(self.px(8.0)); let notes = matches!(self.fresh_, Fresh::There(_)).then(|| tr("What's new"));
        for (t, a, first) in [(does, Act::Update, true), (notes.unwrap_or(""), Act::Notes, false)] { if t.is_empty() { continue; } let q = b.tail(self.cv.width(TEXT, t) + self.px(28.0)); let q = R::new(q.x, q.y + self.px(6.0), q.w, q.h - self.px(12.0)); b.tail(self.px(8.0)); self.cv.boxed(q, 9.0, if self.lit(&a) { c::tint() } else { c::btn() }, if first && !bad { c::acc() } else { c::edge() }, 1.0); self.cv.text_c(TEXT, q, c::ink(), t); self.spot(q, a); }
        self.cv.text_or_two(f(14.0, false), b, b.h, c::ink(), 18.0, &say);
    }
    fn buttons(&mut self, r: &mut R) {
        r.top(self.px(3.0)); let b = r.top(self.px(40.0)); let mut x = b.x; for (t, a) in [(tr("End Noren"), Act::End), (tr("Copy the problem report"), Act::Report), (tr("Licences"), Act::Licences)] { let w = self.cv.width(TEXT, t) + self.px(32.0); let c = R::new(x, b.y, w, b.h); self.cv.boxed(c, 10.0, if self.lit(&a) { c::tint() } else { c::btn() }, c::edge(), 1.0); self.cv.text_c(TEXT, c, c::ink(), t); self.spot(c, a); x += w + self.px(10.0); }
        let n = problems::list().len(); let v = env!("CARGO_PKG_VERSION"); let s = if option_env!("NOREN_RELEASE").is_some() { fill!("Noren {v}. Problems noted: {n}, without names.", v = v, n = n) } else { fill!("Noren {v}, a trial. Problems noted: {n}, without names.", v = v, n = n) }; let t = r.top(self.px(24.0)); self.cv.fit(TILE, t, c::soft(), &s);
    }
}

//! The eight ways to show a folder, the same as Windows has: four sizes with pictures, a list, details, tiles and content. Each folder
//! remembers its own. All but the details are drawn here, from one measure: how large a place is and how many stand beside each other.
use super::*;
use crate::{draw::{tone, tone_dim}, gfx::{BODY, CAPTION, STRONG}, path, pics, snaps::{self, How}, theme::*};
use View::*;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum View { Details, Large, List, Small, Medium, Huge, Tiles, Content }
/// By their numbers, which stay the same: they are written down.
const NUMBERED: [View; 8] = [Details, Large, List, Small, Medium, Huge, Tiles, Content];
impl View {
    /// As they are offered, the largest first. Ctrl + Shift and the number of the place.
    pub const ALL: [View; 8] = [Huge, Large, Medium, Small, List, Details, Tiles, Content];
    /// One step up with Ctrl and the wheel is the next one here.
    const STEPS: [View; 8] = [Content, Tiles, Details, List, Small, Medium, Large, Huge];
    pub fn of(n: u8) -> View { NUMBERED.get(n as usize).copied().unwrap_or(Details) }
    pub fn number(self) -> u8 { NUMBERED.iter().position(|v| *v == self).unwrap() as u8 }
    pub fn words(self) -> &'static str { match self { Huge => key("Extra large||a view: the size of pictures"), Large => key("Large||a view: the size of pictures"), Medium => key("Medium||a view: the size of pictures"), Small => key("Small||a view: the size of pictures"), List => key("List||a view"), Details => key("Details||a view"), Tiles => key("Tiles||a view"), Content => key("Content||a view: one below the other, with a picture") } }
    pub fn icon(self) -> &'static str { match self { Huge => path::PICTURE, Large => path::GRID, Medium => path::NINE, Small => path::DOTS, List => path::COLUMNS, Details => path::LIST, Tiles => path::TASKS, Content => path::CONTENT } }
    /// Several stand beside each other: the arrows left and right go to them.
    pub fn many(self) -> bool { !matches!(self, Details | Content) }
    /// Downwards first, and the next column to the right. It rolls sideways.
    pub fn down(self) -> bool { self == List }
    /// The wheel goes by one line at a time instead of three.
    pub fn tall(self) -> bool { matches!(self, Huge | Large | Medium | List | Tiles | Content) }
    pub fn step(self, up: bool) -> View { let s = &View::STEPS; let i = s.iter().position(|v| *v == self).unwrap(); s[if up { (i + 1).min(7) } else { i.saturating_sub(1) }] }
}

/// What somebody chose for a folder: its path and the view. The rule under Settings counts for all others.
#[derive(Default)]
pub struct Views(HashMap<String, View>);
fn file() -> std::path::PathBuf { bin::home().join("folder views.txt") }
impl Views {
    pub fn load() -> Views {
        let s = std::fs::read_to_string(file()); let mut v = HashMap::new();
        // Before there were eight, two lists said which folders show pictures and which don't.
        if let Ok(s) = s { for l in s.lines().take(5000) { if let Some((n, p)) = l.split_once(' ') { if let Ok(n) = n.parse::<u8>() { if (n as usize) < 8 && !p.is_empty() { v.insert(p.to_string(), View::of(n)); } } } } } else { for (f, w) in [("lists.txt", Details), ("views.txt", Large)] { for l in std::fs::read_to_string(bin::home().join(f)).unwrap_or_default().lines().take(5000).filter(|l| !l.is_empty()) { v.insert(l.to_string(), w); } } }
        Views(v)
    }
    pub fn of(&self, p: &str) -> View { self.0.get(p).copied().unwrap_or_else(|| View::of(like::get(K::View))) }
    pub fn set(&mut self, p: &str, v: View) { /* Also when it is the same as the rule: the rule may change, and this folder was chosen by hand. */ self.0.insert(p.into(), v); let mut l: Vec<String> = self.0.iter().map(|(p, v)| format!("{} {p}\n", v.number())).collect(); l.sort_unstable(); like::write(&file(), &l.concat()); }
}

impl App {
    /// What this folder is shown as: what somebody chose for it, otherwise the rule.
    pub fn dress_folder(&mut self) { self.view = self.views.of(&self.path); if self.view != Details { self.other = self.view; } }
    pub fn show_as(&mut self, v: View) { if self.page != Page::Folder { return; } if v != Details { self.other = v; } if self.view != v { self.view = v; let p = self.path.clone(); self.views.set(&p, v); self.cols = 1; self.scroll = 0; self.reveal = true; } }
    /// Ctrl and the wheel, as in Explorer. A touchpad sends a lot of small ones, so there is a moment between two steps.
    pub fn zoom(&mut self, up: bool) { if self.page != Page::Folder || self.look.is_some() || self.menu.is_some() || self.question.is_some() || self.zoomed.elapsed().as_millis() < 90 { return; } self.zoomed = Instant::now(); self.show_as(self.view.step(up)); }
    pub(super) fn view_lines(&self) -> Vec<menu::Line> { const KEYS: [&str; 8] = ["Ctrl + Shift + 1", "Ctrl + Shift + 2", "Ctrl + Shift + 3", "Ctrl + Shift + 4", "Ctrl + Shift + 5", "Ctrl + Shift + 6", "Ctrl + Shift + 7", "Ctrl + Shift + 8"]; View::ALL.into_iter().zip(KEYS).map(|(v, k)| menu::line(tr(v.words()), Act::View(v), k, v.icon()).on(v == self.view)).collect() }
    /// The views, and what can stand beside the list.
    pub(super) fn view_menu(&self) -> Vec<menu::Line> { let mut v = self.view_lines(); let on = like::get(like::K::Panel) == 1; v.push(menu::line(tr("Preview beside the list"), Act::Like(like::K::Panel, 1 - on as u8), "Alt + P", path::PICTURE).on(on).gap()); if self.view == Details { v.push(menu::line(tr("Columns||of the list"), Act::Nothing, "", path::TABLE).more(menu::More::Here(self.column_lines()))); } v }
    /// The picture that is wanted of a row, in a box. Signs of programs are never blown up.
    fn wanted_of(&self, i: usize, (w, h): (i32, i32), sign: i32) -> Option<pics::Key> { let d = &self.rows[self.shown[i] as usize]; if d.odd || d.dir() || !pics::can(d.ext(), d.attr) { return None; } Some((join(&self.path, &d.name), d.time, d.size, if snaps::how(d.ext()) == Some(How::Sign) { (sign.min(w), sign.min(h)) } else { (w, h) })) }
    /// The sign a program or a shortcut carries itself, also in the lists.
    pub fn own_of(&self, i: usize, s: i32) -> Option<pics::Key> { let d = &self.rows[*self.shown.get(i)? as usize]; (!d.odd && !d.dir() && pics::signed(d.ext()) && pics::can(d.ext(), d.attr)).then(|| (join(&self.path, &d.name), d.time, d.size, (s, s))) }
    /// The picture of a row in its box, or the drawing for its kind. Gives back where it is.
    fn face(&mut self, i: usize, area: R, at: &Option<pics::Key>, s: i32, sign: i32) {
        let id = self.shown[i] as usize; let has = at.as_ref().and_then(|k| self.pics.get(k)); let waits = at.is_some() && has.is_none();
        let own = has.is_some_and(|p| p.is_some()) && at.as_ref().is_some_and(|k| pics::signed(list::end(&k.0.to_lowercase()))); let q = if own { let (w, h, p) = at.as_ref().and_then(|k| self.pics.sign(k)).flatten().unwrap_or_default(); let q = R::new(area.x + (area.w - w) / 2, area.y + (area.h - h) / 2, w, h); self.cv.picture(q.x, q.y, w, h, &p); q } else if let Some(Some(p)) = has { let q = R::new(area.x + (area.w - p.w) / 2, area.y + (area.h - p.h) / 2, p.w, p.h); self.cv.picture(q.x, q.y, p.w, p.h, &p.px); if list::kind(&self.rows[id]).0 == list::Sort::Film { self.play(q); } q } else {
            let d = &self.rows[id]; let (sort, dim, low) = (list::kind(d).0, d.hidden() || waits, d.low.clone()); let dir = d.dir(); let own = if sign == 0 { self.own_of(i, s) } else { None };
            // Logos may be as large as the signs of programs beside them.
            let logo = sign > 0 && !dir && like::get(K::Logos) == 0 && self.logos.get(list::end(&low), sign) != crate::logos::Is::None; let s = if logo { sign } else { s }; let q = R::new(area.x + (area.w - s) / 2, area.y + (area.h - s) / 2, s, s); let c = if dim { tone_dim(sort) } else { tone(sort) }; if waits && pics::signed(list::end(&low)) { /* Its own sign is on the way. */ } else if sign > 0 && !logo { self.mark(sort, q.x, q.y, s, c); } else { self.emblem(&low, own, sort, q, c, dim); } q };
        self.names.push((i, q));
    }
    /// A video looks like a photo otherwise.
    fn play(&mut self, q: R) { let d = (q.h / 5).clamp(self.cv.px(12.0), self.cv.px(30.0)); if q.w < d * 2 || q.h < d * 2 { return; } let g = (d / 4).max(2); let b = R::new(q.x + g, q.bottom() - d - g, d, d); self.cv.round(b, 99.0, 0x10151c); let s = d * 7 / 10; self.cv.icon(path::PLAY, b.x + (d - s) / 2, b.y + (d - s) / 2, s, 0xffffff); }
    /// How wide a column of the list is: as its longest name needs, within reason. The longest is taken by its bytes, which is close enough.
    fn column(&mut self, most: i32) -> i32 { let px = |v: f32| (v * self.cv.scale).round() as i32; let (lo, hi, more) = (px(150.0), px(420.0), px(52.0)); let Some(i) = self.shown.iter().max_by_key(|i| self.rows[**i as usize].called().len()) else { return lo }; let s = self.rows[*i as usize].called().to_string(); (self.cv.width(BODY, &s) + more).clamp(lo, hi).min(most.max(lo)) }
    pub fn cells_in(&mut self, mut r: R) {
        let sc = self.cv.scale; let px = move |v: f32| (v * sc).round() as i32; let (v, n) = (self.view, self.shown.len()); let down = v.down(); if down { r.h -= px(12.0); } let wide = r.w - px(if down { 12.0 } else { 26.0 }); let (a, b) = (px(6.0), px(4.0));
        // A place, the box for the picture in it, and how large a drawing and a program's sign are.
        let (w, th, bw, bh, draw, sign) = match v { Huge => (276, 302, 256, 256, 108, 96), Large => (176, 174, 156, 130, 54, 64), Medium => (118, 120, 98, 76, 40, 48), Tiles => (250, 72, 56, 56, 34, 40), Content => (0, 64, 72, 48, 30, 36), _ => (240, 28, 17, 17, 17, 0) };
        let (w, th, bw, bh, draw, sign) = (px(w as f32), px(th as f32), px(bw as f32), px(bh as f32), px(draw as f32), px(sign as f32)); let w = if v == Content { wide } else if down { self.column(wide) } else { w };
        // Per line: beside each other, or for the list below each other.
        let per = if down { r.h / th } else { wide / w.max(1) }.max(1); let tw = if down { w } else { wide / per }; let (long, one) = if down { (wide, tw) } else { (r.h, th) }; let fit = (long / one.max(1)).max(1); let all = n.div_ceil(per as usize) as i32;
        self.cols = per as usize; self.boxed = (bw, bh); if std::mem::take(&mut self.reveal) { self.scroll = (self.at as i32 / per - fit / 2).max(0); }
        let from = if down { self.groove_below(R::new(r.x, r.bottom(), r.w, px(12.0)), fit, all) } else { self.groove(r, fit, all) }; self.none_in(r, n); self.cells = Cells { r, w: tw, h: th, cols: per, gap: if v == Small || down { 0 } else { b }, down };
        let old = self.cv.clip(R::new(r.x, r.y, r.w - if down { px(8.0) } else { 0 }, r.h)); let (first, end) = ((from * per) as usize, (((from + fit + 1) * per) as usize).min(n)); let mut wish = vec![]; let rad = if v == Small || down { 6.0 } else { 8.0 };
        for i in first..end {
            let k = (i - first) as i32; let (x, y) = if down { (k / per, k % per) } else { (k % per, k / per) }; let id = self.shown[i]; let b = R::new(r.x + a + x * tw, r.y + y * th, tw - b, th - if v == Small || down { 0 } else { b }); let hot = self.hit(b, Act::Row(i)); let on = self.sel.contains(&id);
            if on || hot { self.cv.round(b, rad, if on { self.picked_in() } else { hover() }); } if i == self.at && !on && !self.sel.is_empty() { self.cv.ring(b, rad, trail(), 1.0); }
            let (name, short, dim) = { let d = &self.rows[id as usize]; (d.name.clone(), d.called().to_string(), d.hidden() || self.is_cut(&d.name)) }; let own = last(&short).to_string(); let col = if dim { muted() } else { ink() };
            let at = if sign > 0 { self.wanted_of(i, (bw, bh), sign) } else { None };
            match v {
                Huge | Large | Medium => {
                    let area = R::new(b.x + (b.w - bw) / 2, b.y + px(8.0), bw, bh); self.face(i, area, &at, draw, sign);
                    if !self.name_in(&name, R::new(b.x + px(3.0), area.bottom() + px(1.0), b.w - px(6.0), px(28.0))) { let room = b.w - px(if v == Medium { 8.0 } else { 16.0 }); self.cv.text_c(BODY, R::new(b.x + (b.w - room) / 2, area.bottom() + px(4.0), room, px(22.0)), col, &own); let t = self.cv.width(BODY, &own).min(room) + px(8.0); let q = R::new(b.x + (b.w - t) / 2, area.bottom() + px(2.0), t, px(26.0)); self.names.push((i, q)); self.labels.push((i, q)); }
                }
                Tiles | Content => {
                    let area = R::new(b.x + px(6.0), b.y + (b.h - bh) / 2, bw, bh); self.face(i, area, &at, draw, sign); let (kind, dir, time, size) = { let d = &self.rows[id as usize]; (list::kind(d).1, d.dir(), list::day(d.time, self.now), list::size(d.size)) };
                    let x = area.right() + px(12.0); let side = if v == Content && b.w > px(430.0) { px(210.0) } else { 0 }; let room = b.right() - px(10.0) - x - side; let lines: Vec<String> = if v == Tiles && !dir { vec![kind, size.clone()] } else if v == Content && side == 0 && !dir { vec![words::list(&[&kind, &size])] } else { vec![kind] };
                    let (h1, h2) = (px(20.0), px(17.0)); let mut y = b.y + (b.h - h1 - h2 * lines.len() as i32) / 2; if !self.name_in(&name, R::new(x - px(7.0), y - px(3.0), room + px(7.0), px(26.0))) { let f = if v == Content { STRONG } else { BODY }; self.cv.text(f, R::new(x, y, room, h1), col, &own); let t = self.cv.width(f, &own).min(room) + px(8.0); let q = R::new(x - px(4.0), y, t, h1); self.names.push((i, q)); self.labels.push((i, q)); }
                    y += h1; for s in &lines { self.cv.text(CAPTION, R::new(x, y, room, h2), muted(), s); y += h2; }
                    if side > 0 { let e = R::new(b.right() - side, b.y + (b.h - h1 - h2) / 2, side - px(12.0), h1); self.cv.text_r(CAPTION, e, muted(), &time); if !dir { self.cv.text_r(CAPTION, R::new(e.x, e.y + h1, e.w, h2), ink(), &size); } }
                }
                _ => {
                    let q = R::new(b.x + px(6.0), b.y + (b.h - draw) / 2, draw, draw); self.face(i, q, &None, draw, 0); let x = q.right() + px(9.0); let room = b.right() - px(8.0) - x;
                    if !self.name_in(&name, R::new(x - px(7.0), b.y + px(1.0), room + px(7.0), b.h - px(2.0))) { self.cv.text(BODY, R::new(x, b.y, room, b.h), col, &own); let t = self.cv.width(BODY, &own).min(room) + px(8.0); let q = R::new(x - px(4.0), b.y, t, b.h); self.names.push((i, q)); self.labels.push((i, q)); }
                }
            }
            wish.extend(at);
        }
        // The next screen, and half of the last one: there before anybody scrolls to them.
        if sign > 0 { let more = end - first; for i in (end..(end + more).min(n)).chain(first.saturating_sub(more / 2)..first) { wish.extend(self.wanted_of(i, (bw, bh), sign)); } }
        self.wished.extend(wish); self.cv.unclip(old);
    }
    /// The bar below, for the list that rolls sideways.
    fn groove_below(&mut self, g: R, fit: i32, all: i32) -> i32 {
        let sc = self.cv.scale; let px = move |v: f32| (v * sc).round() as i32; let most = (all - fit).max(0); let g = R::new(g.x + px(6.0), g.y, g.w - px(12.0), g.h); self.room = (fit, most, g); self.scroll = self.scroll.clamp(0, most); let s = self.scroll;
        if most > 0 { let hot = self.hit(g, Act::Bar) || self.drag.is_some(); let t = (g.w * fit / all).max(px(28.0)).min(g.w); let x = g.x + ((g.w - t) as f64 * s as f64 / most as f64) as i32; self.cv.round(R::new(x + px(2.0), g.y + px(3.0), t - px(4.0), px(6.0)), 3.0, if hot { muted() } else { rim() }); }
        s
    }
}

#[cfg(test)]
#[test]
fn numbers_of_the_views_stay() { assert_eq!((View::of(0), View::of(1), View::of(99)), (Details, Large, Details)); for v in View::ALL { assert_eq!(View::of(v.number()), v); assert!(View::STEPS.contains(&v)); } assert_eq!((Huge.step(true), Large.step(true), Content.step(false), Details.step(true)), (Huge, Huge, Content, List)); }

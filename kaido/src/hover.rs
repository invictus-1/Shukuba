//! A small box at the mouse, once it rests on a file or a folder: what it is, how large, and the few things that matter for its kind.
//! It goes with the first movement and never stands in the way: there is nothing in it to click. What is in it comes from `facts.rs`.
use super::*;
use crate::{facts::{self, Of}, gfx::*, like::K, theme::*};

/// One file or folder, with what the list knows of it already.
#[derive(Clone)]
pub struct Thing { pub path: String, pub name: String, pub kind: String, pub dir: bool, pub link: bool, pub attr: u32, pub time: i64, pub size: u64 }
impl Thing { pub fn key(&self) -> facts::Key { facts::Key { path: self.path.clone(), time: self.time, size: self.size, of: if self.dir && !self.link { Of::Folder } else { Of::File } } } }
pub struct Hover { at: (i32, i32), since: Instant, /** It was there, or something else happened: only a movement begins anew. */ over: bool, pub thing: Option<Thing>, pub shown: bool }
impl Default for Hover { fn default() -> Hover { Hover { at: (-1, -1), since: Instant::now(), over: true, thing: None, shown: false } } }
/// So long the mouse has to rest, and so much longer the box waits for what it asks about. It asks earlier, so that it mostly has it by then.
const REST: u128 = 550; const WAIT: u128 = 1100; const ASK: u128 = 130;

impl App {
    /// What is known of one thing, in lines: what it is, then what its kind has to tell, then the rest.
    pub fn told_of(&mut self, t: &Thing, deep: u8) -> (Vec<(&'static str, String)>, bool) {
        let known = self.facts.get(&t.key()); let mut v = vec![(tr("Kind||column"), t.kind.clone())]; let all = known.as_ref().map_or(vec![], |k| facts::lines(k, deep, self.now)); let rest = |p: facts::Part| matches!(p, facts::Part::Times | facts::Part::Drive);
        v.extend(all.iter().filter(|l| !rest(l.part)).map(|l| (l.what, l.says.clone()))); if known.is_none() && t.dir && !t.link { v.push((tr("Holds||in Properties"), tr("still counting").into())); }
        if !t.dir { v.push((tr("Size||column"), if deep > facts::FEW { exact(t.size) } else { list::size(t.size) })); } let day = if t.time > 0 { t.time } else { known.as_ref().and_then(|k| facts::n(k, facts::What::Changed)).unwrap_or(0) as i64 }; if day > 0 { v.push((tr("Changed||column"), list::day(day, self.now))); } v.extend(all.into_iter().filter(|l| rest(l.part)).map(|l| (l.what, l.says))); (v, known.is_some())
    }
    /// One row of the list, if it can be looked at.
    pub fn thing_of(&mut self, a: &Act) -> Option<Thing> { match a {
        Act::Far(b) => { let b = (**b).clone(); self.over_there(|a| a.thing_of(&b)).flatten() }
        Act::Row(i) if self.page == Page::Folder => self.row_thing(*self.shown.get(*i)?),
        Act::Row(i) if self.page == Page::Find => { let (path, dir, size) = self.found(*i)?; let name = last(&path).to_string(); let kind = if dir { tr("Folder||kind of file").into() } else { list::word_of(&name.to_lowercase()) }; Some(Thing { path, name, kind, dir, link: false, attr: 0, time: 0, size }) }
        _ => None } }
    pub fn row_thing(&self, id: u32) -> Option<Thing> { let d = self.rows.get(id as usize).filter(|d| !d.odd)?; Some(Thing { path: join(&self.path, &d.name), name: last(&d.name).into(), kind: list::kind(d).1, dir: d.dir(), link: d.link, attr: d.attr, time: d.time, size: d.size }) }
    /// Nothing else is open or going on that the box would cover or disturb.
    fn hover_may(&self) -> bool { like::get(K::Hover) == 0 && matches!(self.page, Page::Folder | Page::Find) && self.menu.is_none() && self.palette.is_none() && self.question.is_none() && self.props.is_none() && self.look.is_none() && self.naming.is_none() && self.address.is_none() && self.lasso.is_none() && self.drag.is_none() && self.grip.is_none() && self.lift.is_none() && self.held.is_none() && !self.own && self.heading.is_none() && self.taken.is_none() && self.pulls.is_none() && !self.pair.pulled && !self.writing && self.tap.is_none() }
    /// The mouse moved. True: the box was there and goes.
    pub(super) fn hover_moves(&mut self, x: i32, y: i32) -> bool {
        let near = self.cv.px(3.0); let h = &mut self.hover; if (x - h.at.0).abs() <= near && (y - h.at.1).abs() <= near && (x, y) != (-1, -1) { return false; }
        let (was, had) = (h.shown, h.thing.is_some()); *h = Hover { at: (x, y), over: (x, y) == (-1, -1), ..Hover::default() }; if had { self.ask_facts(); } was
    }
    /// A key, a button or the wheel: it goes, and only comes back after a movement.
    pub fn hover_off(&mut self) { let had = self.hover.thing.take().is_some(); self.hover.shown = false; self.hover.over = true; if had { self.ask_facts(); } }
    /// Looked at a few times a second. True: something has to be drawn anew.
    pub(super) fn hover_rests(&mut self) -> bool {
        if self.hover.over && !self.hover.shown { return false; } if !self.hover_may() { let was = self.hover.shown; self.hover_off(); return was; } let gone = self.hover.since.elapsed().as_millis(); if self.hover.shown || gone < ASK { return false; }
        if self.hover.thing.is_none() { let (x, y) = self.hover.at; let t = self.under(x, y).and_then(|a| self.thing_of(&a)); if t.is_none() { self.hover.over = true; return false; } if let Some(t) = &t { self.facts.old(&t.key()); } self.hover.thing = t; self.ask_facts(); }
        let k = self.hover.thing.as_ref().unwrap().key(); if gone < REST || gone < WAIT && self.facts.get(&k).is_none() { return false; } self.hover.shown = true; true
    }
    /// Everything that the window wants to know just now, the box first.
    pub fn ask_facts(&mut self) { let v = self.hover.thing.iter().map(|t| (t.key(), t.attr)).chain(self.asking.iter().cloned()).collect(); self.facts.wish(v); }
    pub fn hover_in(&mut self) {
        if !self.hover.shown || !self.hover_may() { return; } let Some(t) = self.hover.thing.clone() else { return }; let (rows, _) = self.told_of(&t, facts::FEW); let sc = self.cv.scale; let px = move |v: f32| (v * sc).round() as i32; let full = self.cv.full();
        let most = px(400.0).min(full.w - px(24.0)); let pad = px(12.0); let lw = rows.iter().map(|r| self.cv.width(CAPTION, r.0)).max().unwrap_or(0) + px(14.0); let vw = rows.iter().map(|r| self.cv.width(CAPTION, &r.1)).max().unwrap_or(0) + px(2.0); let w = (lw + vw).max(self.cv.width(CAP_STRONG, &t.name) + px(2.0)).clamp(px(120.0), most - 2 * pad); let lw = lw.min(w / 2);
        let nh = self.cv.words_h(CAP_STRONG, w, 17.0, &t.name).min(px(51.0)); let hs: Vec<i32> = rows.iter().map(|r| self.cv.words_h(CAPTION, w - lw, 17.0, &r.1).clamp(px(17.0), px(51.0)) + px(2.0)).collect(); let h = nh + px(6.0) + hs.iter().sum::<i32>();
        // Below the mouse and to its right, or on the other side of it where there is no room.
        let (bw, bh) = (w + 2 * pad, h + 2 * px(9.0)); let (mx, my) = self.hover.at; let x = if mx + px(12.0) + bw <= full.w - px(6.0) { mx + px(12.0) } else { (mx - px(8.0) - bw).max(px(6.0)).min(full.w - px(6.0) - bw) }; let y = if my + px(20.0) + bh <= full.h - px(6.0) { my + px(20.0) } else { (my - px(8.0) - bh).max(px(6.0)) };
        let b = R::new(x, y, bw, bh); self.cv.pane(b, 8.0, above(), edge(), through()); let (x, mut y) = (x + pad, y + px(9.0)); let old = self.cv.clip(R::new(x, y, w, nh)); self.cv.words(CAP_STRONG, R::new(x, y, w, nh), ink(), 17.0, &t.name); self.cv.unclip(old); y += nh + px(6.0);
        for ((k, v), h) in rows.iter().zip(&hs) { self.cv.text(CAPTION, R::new(x, y, lw - px(8.0), px(17.0)), muted(), k); let r = R::new(x + lw, y, w - lw, *h); let old = self.cv.clip(r); self.cv.words(CAPTION, r, ink(), 17.0, v); self.cv.unclip(old); y += h; }
    }
}

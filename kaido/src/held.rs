//! While something is held with the mouse: the list and the left side roll on when it comes near their ends, or with the wheel. And the tabs,
//! which can be taken along to another place, or to the other half.
use super::*;
use crate::{gfx::*, theme::*};

/// A tab under the mouse button.
pub struct Taken { i: usize, from: (i32, i32), pub on: bool, /** Into the other half, and before which one there. */ to: Option<(bool, usize)> }

impl App {
    // ---- rolling on ----

    /// True as long as something is held over the window. Called by a clock, so it goes on while the mouse rests.
    pub fn held_rolls(&mut self) -> bool {
        let Some((x, y)) = self.over_at else { return false }; if self.held.is_none() { return false; } if self.is_there(x, y) { self.over_there(|a| a.rolls_at(x, y)); } else { self.rolls_at(x, y); } true
    }
    /// Near the end of the list and beyond it. The further out, the faster.
    fn rolls_at(&mut self, x: i32, y: i32) {
        let since = self.rolled.elapsed().as_millis(); if since < 45 || self.question.is_some() { return; } let e = self.cv.px(26.0); let deep = |at: i32, lo: i32, hi: i32| if at < lo + e { at - lo - e } else if at > hi - e { at - hi + e } else { 0 };
        if self.side_holds(x, y) { let d = deep(y, self.side_upper().y, self.side_upper().bottom()); if d != 0 && self.side_roll(d.signum() * self.cv.px(9.0)) { self.rolled = Instant::now(); } return; }
        // A folder in the path and a tab are places to let go, not the end of the list.
        let (r, c) = (self.list_at, self.cells); if self.page != Page::Folder || c.r.w <= 0 || c.r.h < e * 3 || matches!(self.under(x, y), Some(Act::Go(_) | Act::Tab(_) | Act::NoTab(_))) { return; }
        let d = if c.down { if y < r.y || y > r.bottom() { return; } deep(x, c.r.x, c.r.right()) } else { if x < r.x || x > r.right() { return; } deep(y, c.r.y, c.r.bottom()) }; if d == 0 { return; }
        let n = if self.view.tall() { if since < 170 { return; } d.signum() } else { d.signum() * (1 + d.abs() / e).min(5) }; let to = (self.scroll + n).clamp(0, self.room.1.max(0)); if to != self.scroll { self.scroll = to; self.rolled = Instant::now(); }
    }
    /// The wheel, turned while something is held. Windows gives it to nobody then, so the window listens for it itself.
    pub fn held_wheel(&mut self, rows: i32) -> bool { if self.over_at.is_none() || self.held.is_none() { return false; } self.wheel(rows); true }

    // ---- a tab taken along ----

    pub(super) fn tab_from(&mut self, i: usize, x: i32, y: i32) { self.taken = Some(Taken { i, from: (x, y), on: false, to: None }); }
    pub fn tab_taken(&self) -> bool { self.taken.as_ref().is_some_and(|t| t.on) }
    /// False: no tab was taken.
    pub(super) fn tab_moves(&mut self, x: i32, y: i32) -> bool {
        let far = self.cv.px(8.0); let Some(t) = &mut self.taken else { return false }; if !t.on { if (x - t.from.0).abs().max((y - t.from.1).abs()) <= far { return false; } t.on = true; } let i = t.i;
        // Before the first one whose middle is to the right of the mouse.
        let row = |s: &App, there: bool| -> Vec<(R, usize)> { s.hits.iter().filter_map(|h| match &h.1 { Act::Tab(j) if !there => Some((h.0, *j)), Act::Far(b) if there => if let Act::Tab(j) = **b { Some((h.0, j)) } else { None }, _ => None }).collect() };
        let there = self.is_there(x, y); let v = row(self, there); let at = v.iter().find(|h| x < h.0.x + h.0.w / 2).map(|h| h.1).unwrap_or_else(|| v.last().map_or(0, |h| h.1 + 1)); let near = v.first().is_some_and(|h| y > h.0.y - far * 5 && y < h.0.bottom() + far * 5);
        let to = if there { Some((true, if near { at } else { usize::MAX })) } else if near && at != i && at != i + 1 { Some((false, at)) } else { None }; if let Some(t) = &mut self.taken { t.to = to; } true
    }
    /// It was let go. True: it was a tab that had been taken along.
    pub(super) fn tab_ends(&mut self) -> bool {
        let Some(t) = self.taken.take() else { return false }; if !t.on { return false; } if t.i >= self.tabs.len() { return true; }
        match t.to {
            Some((false, to)) => { let front = self.tab; let x = self.tabs.remove(t.i); let to = if to > t.i { to - 1 } else { to }.min(self.tabs.len()); self.tabs.insert(to, x); /* The one in front stays in front. */ self.tab = if front == t.i { to } else { let f = if front > t.i { front - 1 } else { front }; if f >= to { f + 1 } else { f } }; }
            Some((true, to)) => { let p = self.tab_path(t.i).to_string(); if p.is_empty() { return true; } /* The last one of a half stays there, and is open in both. */ let gone = self.tabs.len() > 1; if self.over_there(|a| a.tab_comes(&p, to)) == Some(true) { if gone { self.close_tab(t.i); self.gone.pop(); } self.turn(); } }
            None => {} } true
    }
    fn tab_comes(&mut self, p: &str, to: usize) -> bool { let n = self.tabs.len(); self.new_tab(p, true); if self.tabs.len() == n { return false; } let i = self.tab; let to = to.min(n); if to != i { let x = self.tabs.remove(i); self.tabs.insert(to, x); self.tab = to; } true }
    /// Where it would go, and its name under the mouse.
    pub fn tab_in(&mut self) {
        let Some(t) = self.taken.as_ref().filter(|t| t.on) else { return }; let (i, to) = (t.i, t.to); if i >= self.tabs.len() { return; } let px = { let s = self.cv.scale; move |v: f32| (v * s).round() as i32 };
        let v: Vec<(R, usize)> = self.hits.iter().filter_map(|h| match (&h.1, to) { (Act::Tab(j), Some((false, _))) => Some((h.0, *j)), (Act::Far(b), Some((true, _))) => if let Act::Tab(j) = **b { Some((h.0, j)) } else { None }, _ => None }).collect();
        if let Some((_, n)) = to { let x = v.iter().find(|h| h.1 == n).map(|h| h.0.x - px(3.0)).or_else(|| v.last().map(|h| h.0.right() + px(1.0))); if let (Some(x), Some(h)) = (x, v.first()) { self.cv.round(R::new(x, h.0.y + px(3.0), px(3.0), h.0.h - px(6.0)), 2.0, road()); } if let (Some((true, _)), Some(o)) = (to, &self.pair.far) { let r = o.list_at; self.cv.ring(r, 8.0, road(), 2.0); } }
        let s = last(self.tab_path(i)).to_string(); let w = (self.cv.width(BODY, &s) + px(26.0)).min(px(220.0)); let (w0, h0) = (self.cv.w, self.cv.h); let b = R::new((self.mouse.0 + px(10.0)).clamp(0, (w0 - w).max(0)), (self.mouse.1 + px(10.0)).clamp(0, (h0 - px(30.0)).max(0)), w, px(30.0)); self.cv.boxed(b, 8.0, raised(), road(), 1.0); self.cv.text(BODY, R::new(b.x + px(12.0), b.y, b.w - px(18.0), b.h), ink(), &s);
    }
}

//! A box drawn with the mouse: everything it touches is chosen. It begins where no name and no picture is; on those, dragging takes the
//! file along. It is remembered in the list's own measure, so that it grows while the list rolls on under it.
use super::*;

/// How the list was drawn last: where it begins, how large one place is, how many stand side by side.
#[derive(Clone, Copy, Default)]
pub struct Cells { pub r: R, pub w: i32, pub h: i32, pub cols: i32, /** Between two of them, where nothing is. */ pub gap: i32, /** Below each other first, and it rolls sideways. */ pub down: bool }
pub struct Lasso { from: (i32, i32), /** What was chosen before, for Ctrl and Shift. */ base: HashSet<u32>, turn: bool, /** The mouse went far enough: it can be seen. */ pub on: bool, last: Option<(i32, i32, i32, i32)>, /** The row it began on, beside its name. */ row: Option<usize> }

impl Cells {
    /// Rows from and to, columns from and to, of what a box touches. In the list's own measure. None: nothing.
    fn touched(&self, a: (i32, i32), b: (i32, i32)) -> Option<(i32, i32, i32, i32)> {
        if self.w <= 0 || self.h <= 0 || self.cols <= 0 { return None; } let side = |a: i32, b: i32, step: i32| { let (lo, hi) = (a.min(b), a.max(b)); let first = (lo + self.gap).div_euclid(step).max(0); let end = hi.div_euclid(step); (first, end) };
        let (y0, y1) = side(a.1, b.1, self.h); let (x0, x1) = side(a.0, b.0, self.w); let (x1, y1) = if self.down { (x1, y1.min(self.cols - 1)) } else { (x1.min(self.cols - 1), y1) }; (y0 <= y1 && x0 <= x1).then_some((y0, y1, x0, x1))
    }
}

impl App {
    /// What a box that is being drawn remembers of the rows, by name: they are about to be read again.
    pub(super) fn lasso_names(&self) -> Option<(HashSet<String>, Option<String>)> { self.lasso.as_ref().map(|l| (l.base.iter().filter_map(|i| self.rows.get(*i as usize)).map(|r| r.name.clone()).collect(), l.row.and_then(|i| self.shown.get(i)).map(|i| self.rows[*i as usize].name.clone()))) }
    pub(super) fn lasso_again(&mut self, was: Option<(HashSet<String>, Option<String>)>) { let (Some(l), Some((base, row))) = (&mut self.lasso, was) else { self.lasso = None; return }; l.last = None; l.base = self.rows.iter().enumerate().filter(|(_, r)| base.contains(&r.name)).map(|(i, _)| i as u32).collect(); l.row = row.and_then(|n| self.shown.iter().position(|i| self.rows[*i as usize].name == n)); }
    fn inside(&self, x: i32, y: i32) -> (i32, i32) { let (a, b) = self.rolled_by(); (x - self.cells.r.x + a, y - self.cells.r.y + b) }
    /// How far the list is rolled, to the right and down.
    fn rolled_by(&self) -> (i32, i32) { let c = &self.cells; if c.down { (self.scroll * c.w, 0) } else { (0, self.scroll * c.h) } }
    /// The mouse was pressed where nothing is, or beside a name.
    pub fn lasso_from(&mut self, x: i32, y: i32, m: Mods, base: HashSet<u32>) { let p = self.inside(x, y); self.lasso = Some(Lasso { from: p, base: if m.ctrl || m.shift { base } else { HashSet::new() }, turn: m.ctrl, on: false, last: None, row: None }); }
    pub(super) fn lasso_at(&mut self, i: usize) { if let Some(l) = &mut self.lasso { l.row = Some(i); } }
    /// Begun on a row and drawn over into the other half: whoever does that wants to take the file there, not to choose.
    pub(super) fn box_leaves(&mut self, x: i32, y: i32) -> bool {
        let Some(i) = self.lasso.as_ref().filter(|l| l.on).and_then(|l| l.row) else { return false }; let e = self.cv.px(20.0); if !self.both() || !self.is_there(x, y) || !self.pair.far.as_ref().is_some_and(|o| x > o.list_at.x + e && x < o.list_at.right() - e) { return false; }
        self.lasso = None; let Some(id) = self.shown.get(i).copied() else { return true }; self.sel = HashSet::from([id]); self.at = i; self.anchor = i; let r = &self.rows[id as usize]; if !r.odd && self.naming.is_none() { self.pull_out = Some((vec![join(&self.path, &r.name)], r.link)); self.own = true; } true
    }
    /// Whether that place of a row belongs to its file: the picture or the name.
    pub fn solid(&self, i: usize, x: i32, y: i32) -> bool { self.names.iter().any(|n| n.0 == i && n.1.has(x, y)) }
    /// It goes on to where the mouse is. True if something looks different.
    pub fn lasso_to(&mut self) -> bool {
        let to = self.inside(self.mouse.0, self.mouse.1); let far = self.cv.px(5.0); let c = self.cells; let n = self.shown.len() as i32; let Some(l) = &mut self.lasso else { return false };
        if !l.on { if (to.0 - l.from.0).abs().max((to.1 - l.from.1).abs()) <= far { return false; } l.on = true; }
        let t = c.touched(l.from, to); if t == l.last { return true; } l.last = t; let mut sel = l.base.clone(); let mut near = None;
        if let Some((y0, y1, x0, x1)) = t { let (l0, l1, p0, p1) = if c.down { (x0, x1, y0, y1) } else { (y0, y1, x0, x1) }; for y in l0..=l1 { if y * c.cols >= n { break; } for x in p0..=p1 { let i = y * c.cols + x; if i >= n { break; } let id = self.shown[i as usize]; if l.turn && l.base.contains(&id) { sel.remove(&id); } else { sel.insert(id); } near = Some(i as usize); } } if if c.down { to.0 < l.from.0 } else { to.1 < l.from.1 } { near = Some((l0 * c.cols + p0) as usize).filter(|i| *i < n as usize); } }
        self.sel = sel; if let Some(i) = near { self.at = i; self.anchor = i; } true
    }
    /// Over the edge the list rolls on by itself, faster further out. False: no box is being drawn.
    pub fn lasso_rolls(&mut self) -> bool {
        if !self.lasso.as_ref().is_some_and(|l| l.on) { return false; } let c = self.cells; let (at, lo, hi, h) = if c.down { (self.mouse.0, c.r.x, c.r.right(), c.w.max(1)) } else { (self.mouse.1, c.r.y, c.r.bottom(), c.h.max(1)) }; let past = if at < lo { at - lo } else if at > hi { at - hi } else { 0 };
        if past != 0 { let n = if self.view.tall() { past.signum() } else { past.signum() + (past / h).clamp(-6, 6) }; self.scroll = (self.scroll + n).clamp(0, self.room.1.max(0)); self.lasso_to(); } true
    }
    pub fn lasso_in(&mut self) {
        let Some(l) = self.lasso.as_ref().filter(|l| l.on) else { return }; let (c, by) = (self.cells, self.rolled_by()); let (ax, ay) = (l.from.0 + c.r.x - by.0, l.from.1 + c.r.y - by.1); let (bx, by) = self.mouse; let r = R::new(ax.min(bx), ay.min(by), (ax - bx).abs().max(1), (ay - by).abs().max(1));
        let old = self.cv.clip(c.r); self.cv.tint(r, crate::theme::road(), 38); let e = self.cv.px(1.0).max(1); for s in [R::new(r.x, r.y, r.w, e), R::new(r.x, r.bottom() - e, r.w, e), R::new(r.x, r.y, e, r.h), R::new(r.right() - e, r.y, e, r.h)] { self.cv.tint(s, crate::theme::road(), 190); } self.cv.unclip(old);
    }
}

#[cfg(test)]
#[test]
fn a_box_touches_what_lies_under_it() {
    let list = Cells { r: R::new(0, 0, 500, 300), w: 500, h: 32, cols: 1, gap: 0, down: false }; let t = |c: &Cells, a, b| c.touched(a, b);
    assert_eq!(t(&list, (100, 5), (200, 20)), Some((0, 0, 0, 0))); assert_eq!(t(&list, (200, 100), (100, 5)), Some((0, 3, 0, 0))); assert_eq!(t(&list, (100, -40), (200, -10)), None); assert_eq!(t(&list, (100, -40), (200, 40)), Some((0, 1, 0, 0))); assert_eq!(t(&list, (600, 5), (700, 20)), None);
    let grid = Cells { r: R::new(0, 0, 700, 600), w: 176, h: 174, cols: 3, gap: 4, down: false }; assert_eq!(t(&grid, (10, 10), (400, 200)), Some((0, 1, 0, 2))); assert_eq!(t(&grid, (173, 10), (175, 50)), Some((0, 0, 1, 0)).filter(|_| false)); assert_eq!(t(&grid, (500, 300), (900, 900)), Some((1, 5, 2, 2)));
}

//! What rises above our taskbar while the mouse rests on something: living pictures of a program's windows, or only a name.
//! Windows itself draws the pictures into our window, so they cost nothing and move.
use crate::{apps::{self, Pic}, gfx::{Canvas, Fam, Font, R}, theme as c};
use std::{ptr::null_mut, sync::Arc};
use windows_sys::Win32::{Foundation::*, Graphics::Dwm::*, UI::WindowsAndMessaging::*};

const NAME: Font = Font { fam: Fam::Sans, px: 13.0, bold: false, italic: false };
/// A card: how wide, how high its picture, its title, and the room between. In points.
const WIDE: f32 = 208.0; const HIGH: f32 = 117.0; const HEAD: f32 = 30.0; const GAP: f32 = 8.0;
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Act { Front(isize), Close(isize) }
#[derive(Clone, PartialEq, Debug)]
pub struct Card { pub win: isize, pub title: String, /** Put away: there is no living picture then. */ pub away: bool }
/// What is shown: windows, or without any a name.
pub struct Peek { pub h: HWND, pub cards: Vec<Card>, pub name: String, pub pic: Option<Arc<Pic>>, pub hot: Option<Act>, pub spots: Vec<(R, Act)>, pub cv: Canvas, thumbs: Vec<isize>, pub at: (i32, i32, i32, i32) }
impl Peek {
    pub fn new(h: HWND) -> Peek { Peek { h, cards: vec![], name: String::new(), pic: None, hot: None, spots: vec![], cv: Canvas::new(1.0), thumbs: vec![], at: (0, 0, 0, 0) } }
    /// How large it wants to be. More windows than fit beside each other make the cards narrower, and from there on some are left out.
    pub fn size(&mut self, most: i32) -> (i32, i32) {
        if self.cards.is_empty() { let w = self.cv.width(NAME, &self.name) + self.cv.px(24.0); return (w.min(most), self.cv.px(32.0)); }
        let k = self.cv.scale; let fit = ((most as f32 / k - GAP) / (120.0 + GAP)).max(1.0) as usize; self.cards.truncate(fit); let n = self.cards.len() as f32; let w = WIDE.min((most as f32 / k - GAP) / n - GAP);
        (self.cv.px(GAP + n * (w + GAP)), self.cv.px(HEAD + HIGH + 2.0 * GAP))
    }
    /// Draws it, and says where the living pictures go.
    pub fn draw(&mut self) -> Vec<(isize, R)> {
        let all = self.cv.full(); self.cv.clip = all; self.cv.fill(all, c::ground()); self.spots.clear(); let mut v = vec![]; if self.cards.is_empty() { let n = self.name.clone(); self.cv.fit_c(NAME, all, c::ink(), &n); return v; }
        let (g, head) = (self.cv.px(GAP), self.cv.px(HEAD)); let n = self.cards.len() as i32; let w = (all.w - g) / n - g;
        for (i, k) in self.cards.clone().into_iter().enumerate() {
            let r = R::new(g + i as i32 * (w + g), g, w, all.h - 2 * g); let on = matches!(self.hot, Some(Act::Front(h) | Act::Close(h)) if h == k.win); if on { self.cv.round(R::new(r.x - g / 2, r.y - g / 2, r.w + g, r.h + g), 9.0, c::sheet()); }
            let x = R::new(r.right() - head, r.y, head, head - g / 2); let s = self.cv.px(16.0); if let Some(p) = &self.pic { let p = if p.w == s { p.clone() } else { Arc::new(apps::shrink(p, s)) }; self.cv.picture(r.x + g / 2, r.y + (x.h - s) / 2, s, s, &p.px); }
            let from = r.x + g / 2 + s + g / 2; let t = R::new(from, r.y, if on { x.x } else { r.right() } - from - g / 2, x.h); self.cv.fit(NAME, t, c::ink(), &k.title);
            if on { if self.hot == Some(Act::Close(k.win)) { self.cv.round(x, 7.0, c::bad()); } let s = self.cv.px(14.0); let q = x.mid(s, s); self.cv.icon("M6 6l12 12M18 6l-12 12", q.x, q.y, s, if self.hot == Some(Act::Close(k.win)) { c::bg() } else { c::ink() }); }
            let p = R::new(r.x, r.y + head, r.w, r.h - head); if k.away { self.cv.round(p, 7.0, c::btn()); let s = self.cv.px(40.0); if let Some(i) = &self.pic { let i = apps::shrink(i, s); let q = p.mid(s, s); self.cv.picture(q.x, q.y, s, s, &i.px); } } else { v.push((k.win, p)); }
            self.spots.push((x, Act::Close(k.win))); self.spots.push((r, Act::Front(k.win)));
        } v
    }
    pub fn over(&self, x: i32, y: i32) -> Option<Act> { self.spots.iter().find(|s| s.0.has(x, y)).map(|s| s.1) }
    /// Lets Windows draw the pictures.
    pub fn live(&mut self, v: &[(isize, R)]) { self.still(); for (w, r) in v { unsafe {
        let mut t = 0isize; if DwmRegisterThumbnail(self.h, *w as HWND, &mut t) != 0 { continue; } self.thumbs.push(t); let mut s = SIZE { cx: 0, cy: 0 }; DwmQueryThumbnailSourceSize(t, &mut s); let q = inside(*r, s.cx, s.cy);
        let p = DWM_THUMBNAIL_PROPERTIES { dwFlags: DWM_TNP_RECTDESTINATION | DWM_TNP_VISIBLE | DWM_TNP_OPACITY, rcDestination: RECT { left: q.x, top: q.y, right: q.right(), bottom: q.bottom() }, rcSource: std::mem::zeroed(), opacity: 255, fVisible: 1, fSourceClientAreaOnly: 0 }; DwmUpdateThumbnailProperties(t, &p);
    } } }
    pub fn still(&mut self) { for t in self.thumbs.drain(..) { unsafe { DwmUnregisterThumbnail(t); } } }
}
/// As large as it fits, in the middle, never larger than it is.
fn inside(r: R, w: i32, h: i32) -> R { if w <= 0 || h <= 0 { return r; } let k = (r.w as f32 / w as f32).min(r.h as f32 / h as f32).min(1.0); r.mid(((w as f32 * k) as i32).max(1), ((h as f32 * k) as i32).max(1)) }
pub fn title(h: isize) -> String { let mut b = [0u16; 200]; let n = unsafe { GetWindowTextW(h as HWND, b.as_mut_ptr(), 200) }.max(0) as usize; String::from_utf16_lossy(&b[..n]) }
/// Whether the mouse, that came from `a` to `b` in a moment, is on its way to what is shown above. Its way is followed up to the lower edge of it.
pub fn heading(a: (i32, i32), b: (i32, i32), at: (i32, i32, i32, i32), room: i32) -> bool { let up = a.1 - b.1; let left = b.1 - (at.1 + at.3); if up < 1 { return false; } let x = b.0 as f32 + (b.0 - a.0) as f32 * left.max(0) as f32 / up as f32; x >= (at.0 - room) as f32 && x <= (at.0 + at.2 + room) as f32 }
/// How far it still is from there.
pub fn far(p: (i32, i32), at: (i32, i32, i32, i32)) -> i32 { let d = |v: i32, from: i32, long: i32| (from - v).max(v - from - long).max(0); d(p.0, at.0, at.2) + d(p.1, at.1, at.3) }
/// Whether the mouse is on this window.
pub fn under_mouse(h: HWND) -> bool { let mut p = POINT { x: 0, y: 0 }; unsafe { GetCursorPos(&mut p); let w = WindowFromPoint(p); !h.is_null() && w == h && w != null_mut() } }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_picture_fits() { let r = R::new(10, 10, 200, 100); let q = inside(r, 1920, 1080); assert_eq!((q.w, q.h), (177, 100)); assert_eq!(q.x, 21); let q = inside(r, 50, 20); assert_eq!((q.w, q.h), (50, 20)); assert_eq!(inside(r, 0, 0).w, 200); let q = inside(r, 5000, 10); assert!(q.h >= 1 && q.w <= 200); }
    /// From an icon to the second picture, over the icon beside it. Along the taskbar, or down, is another matter.
    #[test]
    fn on_the_way() { let at = (10, 100, 440, 170); assert!(heading((86, 320), (110, 312), at, 30)); assert!(heading((86, 320), (86, 318), at, 30)); assert!(heading((400, 300), (250, 280), at, 30)); assert!(!heading((86, 320), (160, 319), at, 30)); assert!(!heading((86, 320), (100, 320), at, 30)); assert!(!heading((86, 320), (90, 326), at, 30)); assert!(!heading((900, 320), (904, 310), at, 30)); assert_eq!((far((20, 120), at), far((20, 280), at), far((460, 280), at), far((0, 90), at)), (0, 10, 20, 20)); }
    #[test]
    fn the_cards() {
        let d = std::env::var_os("NOREN_HOME").map(std::path::PathBuf::from).unwrap_or_else(std::env::temp_dir); std::fs::create_dir_all(&d).unwrap();
        for (k, n, most) in [(1.5, 3, 3000), (1.0, 1, 1900), (1.0, 0, 1900), (1.0, 40, 1200)] { let mut p = Peek::new(null_mut()); p.cv = Canvas::new(k); p.name = "Made-up program".into(); p.pic = Some(Arc::new(Pic { w: 28, h: 28, px: vec![0xff3f7bd9; 784] })); p.cards = (0..n).map(|i| Card { win: i + 1, title: format!("Window {i} with a rather long title, longer than a card"), away: i == 1 }).collect(); p.hot = Some(Act::Close(1));
            let (w, h) = p.size(most); assert!(w <= most, "{w}"); p.cv.resize(w, h); let v = p.draw(); assert_eq!(v.len(), p.cards.iter().filter(|c| !c.away).count()); for (_, r) in &v { assert!(r.x >= 0 && r.right() <= w && r.bottom() <= h && r.w > 40, "{r:?}"); } assert_eq!(p.over(1, 1), None); if n > 0 { let r = v[0].1; assert_eq!(p.over(r.x + 5, r.y + 5), Some(Act::Front(1))); } p.cv.png(&d.join(format!("peek {n}.png"))); }
    }
}

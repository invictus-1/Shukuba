//! The small picture at the mouse while files are dragged: the first three on top of each other, and what they are. It is drawn from what the
//! window knows already, so ten thousand files take no longer than one. Windows' own way of making it asks for every single file.
use super::*;
use crate::{draw::tone, gfx::*, list::Sort, theme::*};

/// Points as Windows wants them for a window that lets things through: with how much they cover, the colours multiplied by it.
pub struct Shade { pub w: i32, pub h: i32, pub px: Vec<u32> }
/// Where the mouse holds it.
pub const GRIP: f32 = 9.0;
const SIGN: f32 = 38.0;

impl App {
    /// The logo in the size it will be dragged in is asked for as soon as the button goes down.
    pub fn shade_soon(&mut self) { let q = self.cv.px(SIGN); if let Some(r) = self.shown.get(self.at).map(|i| &self.rows[*i as usize]).filter(|r| !r.dir()) { let e = r.ext().to_string(); let _ = self.logos.get(&e, q); } }
    /// What is chosen, the one under the mouse first.
    pub fn shade(&mut self) -> Option<Shade> {
        let mut first: Vec<usize> = vec![]; if self.shown.get(self.at).is_some_and(|r| self.sel.contains(r)) { first.push(self.at); } first.extend((0..self.shown.len()).filter(|i| *i != self.at && self.sel.contains(&self.shown[*i])).take(3 - first.len()));
        let r = &self.rows[*self.shown.get(*first.first()?)? as usize]; let words = named(&r.name, self.sel.len()); let (a, b) = (self.shaded(&first, &words, 0)?, self.shaded(&first, &words, 0xffffff)?);
        // On black and on white: from the difference follows what it covers.
        let px = a.2.iter().zip(&b.2).map(|(k, l)| { let c = 255 - ((l >> 8 & 255) as i32 - (k >> 8 & 255) as i32).clamp(0, 255) as u32; c << 24 | [16, 8, 0].iter().map(|s| (k >> s & 255).min(c) << s).sum::<u32>() }).collect(); Some(Shade { w: a.0, h: a.1, px })
    }
    fn shaded(&mut self, v: &[usize], words: &str, back: u32) -> Option<(i32, i32, Vec<u32>)> {
        let px = { let s = self.cv.scale; move |f: f32| (f * s).round() as i32 }; let (side, step) = (px(68.0), px(7.0)); let deep = v.len() as i32 - 1; let tw = (self.cv.width(CAPTION, words) + px(20.0)).min(px(230.0)); let (w, h) = ((side + deep * step).max(tw) + px(4.0), side + deep * step + px(32.0));
        let mut s = Sheet::default(); let told = self.cv.told.take(); self.cv.turn(&mut s); self.cv.resize(w, h); self.cv.clip = self.cv.full(); let all = self.cv.full(); self.cv.fill(all, back);
        for (k, i) in v.iter().enumerate().rev() { let r = R::new(px(2.0) + k as i32 * step, px(2.0) + (deep - k as i32) * step, side - px(4.0), side - px(4.0)); self.cv.boxed(r, 10.0, raised(), edge(), 1.0); if k > 0 { continue; }
            let d = &self.rows[self.shown[*i] as usize]; let (name, dir, sort) = (d.name.clone(), d.dir(), if d.dir() { Sort::Folder } else { list::sort_of(d.ext()) }); let p = join(&self.path, &name); let room = r.inset(px(5.0));
            if let Some((pw, ph, v)) = if dir { None } else { self.pics.any(&p, room.w) } { self.cv.picture(room.x + (room.w - pw) / 2, room.y + (room.h - ph) / 2, pw, ph, &v); continue; }
            let q = px(SIGN); let m = r.mid(q, q); let c = tone(sort); if dir { self.mark(Sort::Folder, m.x, m.y, q, c); } else { let own = self.own_of(*i, q); let soon = match &own { Some(k) => self.pics.get(k).is_none(), None => crate::like::get(crate::like::K::Logos) != 1 && matches!(self.logos.get(list::end(&name.to_lowercase()), q), crate::logos::Is::Soon) }; /* Not there yet: the drawing, it can't wait. */ if soon { self.mark(sort, m.x, m.y, q, c); } else { self.emblem(&name.to_lowercase(), own, sort, m, c, false); } } }
        let t = R::new(px(2.0), h - px(26.0), tw, px(24.0)); self.cv.boxed(t, 7.0, raised(), edge(), 1.0); self.cv.text(CAPTION, R::new(t.x + px(10.0), t.y, t.w - px(18.0), t.h), ink(), words);
        let out = self.cv.pixels().iter().map(|p| p & 0xffffff).collect(); self.cv.turn(&mut s); self.cv.told = told; Some((w, h, out))
    }
}

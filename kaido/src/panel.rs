//! What a file looks like, beside the list, without opening anything: the same as the quick look, only that it stays.
use super::*;
use crate::{draw::*, gfx::*, like::K, look::{Look, Seen}, theme::*};

impl App {
    /// How wide it is. Nothing, if nobody wants it or the list needs the room.
    pub fn panel_wide(&self, w: i32) -> i32 { if like::get(K::Panel) == 0 || self.page != Page::Folder || self.pair.on && self.pair.fits || w < self.cv.px(620.0) { 0 } else { (w * 32 / 100).clamp(self.cv.px(230.0), self.cv.px(460.0)) } }
    /// What is in it, into this room. Gives back what there is to say instead, if there is nothing to be seen.
    pub fn insides(&mut self, l: &mut Look, r: R, id: u32, foot: R) -> Option<String> {
        let sc = self.cv.scale; let px = move |v: f32| (v * sc).round() as i32; let d = &self.rows[id as usize]; let (path, dir, odd, attr) = (join(&self.path, &d.name), d.dir(), d.odd, d.attr); let (ww, hh) = ((r.w / 40 * 40).max(40), (r.h / 40 * 40).max(40));
        // The next picture and the one before are made as well, so that the arrows don't wait.
        let key = |s: &App, i: usize| s.shown.get(i).and_then(|i| { let d = &s.rows[*i as usize]; (!d.odd && !d.dir() && crate::pics::inside(d.ext(), d.attr)).then(|| (join(&s.path, &d.name), d.time, d.size, (ww, hh))) }); let at = self.at; let mine = key(self, at);
        if mine.is_some() { let v: Vec<_> = [Some(at), Some(at + 1), at.checked_sub(1)].into_iter().flatten().filter_map(|i| key(self, i)).collect(); self.wished.splice(0..0, v); }
        if l.path != path || l.key != mine { let new = l.path != path; l.path = path.clone(); l.key = mine.clone(); if new { l.top = 0; l.seen = None; if mine.is_none() && !odd { self.work.peek(path, dir, attr); } } }
        if let Some(k) = &mine { match self.pics.get(k) { Some(Some(p)) => { self.cv.picture(r.x + (r.w - p.w) / 2, r.y + (r.h - p.h) / 2, p.w, p.h, &p.px); return None; } None => return None, Some(None) => {} } }
        Some(match &l.seen {
            Some(Seen::Text(v, more)) if !v.is_empty() => { let h = px(19.0); let fit = r.h / h; l.top = l.top.min((v.len() as i32 - fit).max(0)); let old = self.cv.clip(r); for k in 0..fit { let Some(s) = v.get((l.top + k) as usize) else { break }; if !s.is_empty() { self.cv.text(BODY, R::new(r.x, r.y + k * h, r.w, h), ink(), s); } }
                self.cv.unclip(old); if *more && l.top + fit >= v.len() as i32 { self.cv.text_r(CAPTION, foot, muted(), tr("Only the beginning is shown")); } return None; }
            Some(Seen::Text(..)) => tr("This file is empty").into(), Some(Seen::Folder(f, n)) => if f + n == 0 { tr("This folder is empty").into() } else if *n == 0 { list::files(*f) } else if *f == 0 { list::folders(*n) } else { words::list(&[&list::files(*f), &list::folders(*n)]) },
            Some(_) => tr("There is no quick look for this kind yet. Enter opens it.").into(), None if mine.is_none() && !odd => String::new(), None => tr("Windows can't show this one small. Enter opens it.").into() })
    }
    /// The panel. Of one chosen thing its insides and what is known of it, of several their sum, of none the folder.
    pub fn panel_in(&mut self, b: R) {
        self.cv.boxed(b, 10.0, sheet(), line(), 1.0); self.panel_at = b; let sc = self.cv.scale; let px = move |v: f32| (v * sc).round() as i32; let mut r = b.inset(px(16.0)); let old = self.cv.clip(r);
        let one = self.shown.get(self.at).copied().filter(|i| self.sel.len() == 1 && self.sel.contains(i));
        let mut facts: Vec<(&str, String)> = vec![]; let (title, says, mark): (String, String, Option<(String, list::Sort)>) = if let Some(id) = one {
            let d = &self.rows[id as usize]; let ((sort, kind), name) = (list::kind(d), last(&d.name).to_string()); facts.push((tr("Kind||column"), kind)); if !d.dir() { facts.push((tr("Size||column"), exact(d.size))); } facts.push((tr("Changed||column"), list::day(d.time, self.now)));
            let mut low = r.foot((px(26.0) * facts.len() as i32 + px(74.0)).min(r.h / 2)); low.top(px(12.0)); let mut l = self.panel.take().unwrap_or(Look { path: String::new(), key: None, seen: None, top: 0 }); let says = self.insides(&mut l, r, id, R::new(r.x, r.bottom() - px(20.0), r.w, px(20.0))); self.panel = Some(l);
            if let Some(s) = says { let s_ = px(84.0).min(r.w / 2); let q = R::new(r.x + (r.w - s_) / 2, r.y + ((r.h - s_) / 2 - px(20.0)).max(0), s_, s_); let own = if sort == list::Sort::Folder { None } else { self.own_of(self.at, s_) }; self.emblem(&name.to_lowercase(), own, sort, q, tone(sort), false); let t = R::new(r.x, q.bottom() + px(12.0), r.w, px(20.0)); let h = self.cv.words_h(BODY, r.w, 18.0, &s).min(r.h); if self.cv.width(BODY, &s) <= r.w { self.cv.text_c(BODY, t, muted(), &s); } else { self.cv.words(BODY, R::new(r.x, q.bottom() + px(12.0), r.w, h), muted(), 18.0, &s); } } r = low; (name, String::new(), None)
        } else if self.sel.is_empty() { self.panel = None; let n = self.shown.len(); let (d, size) = self.shown.iter().map(|i| &self.rows[*i as usize]).fold((0, 0), |a, r| (a.0 + r.dir() as u64, a.1 + r.size)); facts.push((tr("Holds||in Properties"), { let f = n as u64 - d; if d == 0 { list::files(f) } else if f == 0 { list::folders(d) } else { words::list(&[&list::files(f), &list::folders(d)]) } })); if size > 0 { facts.push((tr("Files||their size together"), list::size(size))); } (last(&self.path).to_string(), tr("Choose a file to see what is in it.").into(), Some((String::new(), list::Sort::Folder))) }
        else { self.panel = None; let v = self.chosen(); let (d, size) = v.iter().fold((0, 0), |a, r| (a.0 + r.dir() as u64, a.1 + r.size)); let n = v.len() as u64; if n > d { facts.push((tr("Files||their size together"), list::size(size))); } (list::things(n), String::new(), Some((String::new(), list::Sort::Folder))).clone() };
        if let Some((n, s)) = mark { let k = px(72.0); let q = r.top((r.h / 2).max(k)); self.mark(s, q.x + (q.w - k) / 2, q.y + (q.h - k) / 2, k, tone(s)); let _ = n; }
        let h = self.cv.words_h(STRONG, r.w, 19.0, &title).min(px(40.0)); let t = r.top(h + px(8.0)); let c = self.cv.clip(R::new(t.x, t.y, t.w, h)); self.cv.words(STRONG, t, ink(), 19.0, &title); self.cv.unclip(c);
        for (k, v) in facts { let l = r.top(px(26.0)); if l.bottom() > b.bottom() { break; } let w = self.cv.width(CAPTION, k) + px(14.0); self.cv.text(CAPTION, l, muted(), k); self.cv.text_r(BODY, R::new(l.x + w, l.y, l.w - w, l.h), ink(), &v); }
        if !says.is_empty() && r.h > px(30.0) { r.top(px(8.0)); self.cv.words(CAPTION, r, muted(), 17.0, &says); } self.cv.unclip(old);
    }
    pub(super) fn panel_wheel(&mut self, rows: i32) -> bool { if self.menu.is_some() || self.look.is_some() || !self.panel_at.has(self.mouse.0, self.mouse.1) { return false; } if let Some(l) = &mut self.panel { l.top = (l.top - rows).max(0); } true }
    /// The folders among what is shown, for their numbers.
    pub fn count_of(&mut self, i: usize) -> Option<u32> { let d = &self.rows[self.shown[i] as usize]; if like::get(K::Counts) == 1 || !d.dir() || d.odd || d.link || d.attr & crate::look::AWAY != 0 { return None; } let p = join(&self.path, &d.name); let n = self.counts.get(&p); self.counting.push((p, d.time)); n }
}

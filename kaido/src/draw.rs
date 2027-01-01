//! The window's picture: the road along the top, places on the left, the list, and what is going on along the bottom.
use crate::{app::*, words::{self, tr}, hunt::How, names::{Kinds, Order}, bin::{self, State}, gfx::*, list::{self, By, Sort}, path, problems};
use crate::{like::{self, Part, K}, logos::{self, Is}, others, pics, space::Bit};
use std::sync::atomic::Ordering::*;

use crate::theme::*;
pub const MAP: &str = "M4 4h9v16H4zM16 4h4v7h-4zM16 14h4v6h-4z";
pub const BIN: &str = "M4 7h16M9 7V4h6v3M6 7l1 14h10l1-14M10 11v6M14 11v6";
pub const DRIVE: &str = "M4 6h16v12H4zM4 13h16M16 16h.01";
/// How high the title bar is.
pub const TITLE_BAR: f32 = 34.0;
pub const HOME: &str = "M4 11 12 4l8 7v9H4zM10 20v-6h4v6";

impl App {
    pub fn hit(&mut self, r: R, a: Act) -> bool { let a = self.whose(a); if let Some(v) = &mut self.laying { v.push((r, a.clone())); } let hot = self.question.is_none() && self.hot.as_ref() == Some(&a); let r = r.and(self.cv.clip); if r.w > 0 && r.h > 0 { self.hits.push((r, a)); } hot }
    pub fn button(&mut self, r: R, s: &str, a: Act, strong: bool, on: bool) {
        // In a question its buttons are the only ones.
        let hot = on && self.hot.as_ref() == Some(&a);
        if on { if let Some(v) = &mut self.laying { v.push((r, a.clone())); } let c = self.cv.clip; self.hits.push((r.and(c), a)); }
        let (f, e, i) = if strong { (road(), road(), on_road()) } else { (if hot { lifted() } else { raised() }, if hot { rim() } else { line() }, ink()) };
        let (f, i) = if on { (if strong && hot { road_hot() } else { f }, i) } else { (panel(), faint()) };
        self.cv.boxed(r, 7.0, f, if on { e } else { line() }, 1.0); self.cv.text_c(BODY, r, i, s);
    }
    pub fn folder(&mut self, x: i32, y: i32, s: i32, c: u32) { let u = |v: f32| (s as f32 * v / 16.0).round() as i32; self.cv.round(R::new(x + u(1.0), y + u(2.0), u(7.0), u(6.0)), 1.5, blend(panel(), c, 90)); if s >= self.cv.px(24.0) { self.cv.round(R::new(x + u(1.0), y + u(4.0), u(14.0), u(9.0)), 2.0, blend(panel(), c, 90)); self.cv.round(R::new(x + u(1.0), y + u(5.6), u(14.0), u(8.4)), 2.0, c); } else { self.cv.round(R::new(x + u(1.0), y + u(4.0), u(14.0), u(10.0)), 2.0, c); } }
    /// What a file is, as a drawing in its colour.
    pub fn mark(&mut self, sort: Sort, x: i32, y: i32, s: i32, c: u32) {
        if sort == Sort::Folder { return self.folder(x, y, s, c); } let u = |v: f32| (s as f32 * v / 24.0).round() as i32;
        // A breath of the same colour inside.
        if let Some((l, t, w, h)) = match sort { Sort::Picture | Sort::Film | Sort::Program => Some((4.0, 5.0, 16.0, 14.0)), Sort::Text | Sort::Code => Some((5.0, 3.0, 14.0, 18.0)), Sort::Packed => Some((4.0, 9.0, 16.0, 11.0)), _ => None } { self.cv.tint(R::new(x + u(l), y + u(t), u(w), u(h)), c, 34); }
        self.cv.icon(sign_of(sort), x, y, s, c);
    }

    /// The sign of a file: the logo of the program that opens it, or the drawing for its kind. Programs and shortcuts have their own (`own`:
    /// its path, time and size). Until it is known nothing is drawn: a moment later the right one is there, instead of two one after the other.
    pub fn emblem(&mut self, low: &str, own: Option<pics::Key>, sort: Sort, q: R, c: u32, dim: bool) {
        if sort == Sort::Folder || like::get(K::Logos) == 1 { return self.mark(sort, q.x, q.y, q.w, c); }
        if let Some(k) = own { let old = self.pics.sign(&k).map(|p| p.map(|(w, h, px)| ((w, h), if dim { logos::pale(&others::Pic { w, h, px }).px } else { px }))); self.wished.push(k); match old { Some(Some(((w, h), v))) => self.cv.picture(q.x + (q.w - w) / 2, q.y + (q.h - h) / 2, w, h, &v), Some(None) => self.mark(sort, q.x, q.y, q.w, c), None => {} } return; }
        match self.logos.get(list::end(low), q.w) { Is::Here(p) => if dim { let p = logos::pale(p); self.cv.picture(q.x, q.y, p.w, p.h, &p.px); } else { self.cv.picture(q.x + (q.w - p.w) / 2, q.y + (q.h - p.h) / 2, p.w, p.h, &p.px); }, Is::None => self.mark(sort, q.x, q.y, q.w, c), Is::Soon => {} }
    }
    pub fn draw(&mut self, w: i32, h: i32) { self.tip_goes(); self.wished.clear(); self.counting.clear(); self.paint(w, h); let v = std::mem::take(&mut self.wished); self.pics.wish(v); let v = std::mem::take(&mut self.counting); self.counts.wish(v); self.heeding(); }
    fn paint(&mut self, w: i32, h: i32) {
        self.hints_now(); self.stays(); let beside = self.side_wide(w); self.halves_fit(w - beside - self.cv.px(36.0)); self.cv.resize(w, h); self.hits.clear(); self.name_box = None; self.names.clear(); self.labels.clear(); let told = cfg!(test) || crate::access::listening(); self.cv.told = told.then(Vec::new); self.now = list::from_unix(bin::now());
        let sc = self.cv.scale; let px = move |v: f32| (v * sc).round() as i32; let (p8, p12, p16) = (px(8.0), px(12.0), px(16.0));
        let mut all = self.cv.full(); self.cv.clip = all; self.cv.fill(all, ground());
        let bar = all.top(px(TITLE_BAR)); self.title_bar(bar);
        let mut top = all.top(px(62.0)); let foot = all.foot(px(56.0));
        // the road
        top.lead(p16); let s = px(30.0); let b = top.lead(s + px(10.0)); crate::mark::draw(&mut self.cv, b.x, b.y + (b.h - s) / 2, s); /* In a narrow window the folder's name needs the room more. */ if w >= px(720.0) { let sign = top.lead(px(66.0)); let half = self.cv.width(SIGN, "街"); self.cv.text(SIGN, sign, ink(), "街"); self.cv.text(SIGN, R::new(sign.x + half, sign.y, sign.w - half, sign.h), road(), "道"); }
        for (d, a, on) in [(path::LEFT, Act::Before, self.can_before()), (path::RIGHT, Act::After, self.can_after()), (path::UP, Act::Up, self.page != Page::Folder || parent(&self.path).is_some())] { let r = top.lead(px(30.0)); let b = R::new(r.x, r.y + (r.h - r.w) / 2, r.w, r.w); let hot = on && self.hit(b, a); if hot { self.cv.round(b, 6.0, hover()); } let s = px(18.0); self.cv.icon(d, b.x + (b.w - s) / 2, b.y + (b.h - s) / 2, s, if on { ink() } else { faint() }); }
        top.lead(p12); top.w -= p16;
        let mut ask = R::new(top.right() - px(270.0).min(top.w * 2 / 5), top.y + px(14.0), px(270.0).min(top.w * 2 / 5), px(34.0)); if self.page == Page::Find { let w = (top.w - px(130.0)).min(px(620.0)).max(ask.w); ask = R::new(top.right() - w, ask.y, w, ask.h); } top.w -= ask.w + p16;
        if self.page == Page::Folder {
            // The details, the last other way, and all of them. The rightmost first.
            let more = top.tail(px(18.0)); let b = R::new(more.x, more.y + px(16.0), px(18.0), px(30.0)); let hot = self.hit(b, Act::Views); if hot { self.cv.round(b, 6.0, hover()); } let s = px(12.0); self.cv.icon(path::DOWN, b.x + (b.w - s) / 2, b.y + (b.h - s) / 2, s, if hot { ink() } else { muted() });
            for v in [self.other, View::Details] { let r = top.tail(px(32.0)); let b = R::new(r.x, r.y + px(16.0), px(30.0), px(30.0)); let hot = self.hit(b, Act::View(v)); let on = self.view == v; if hot || on { self.cv.round(b, 6.0, if on { chosen() } else { hover() }); } let s = px(16.0); self.cv.icon(v.icon(), b.x + (b.w - s) / 2, b.y + (b.h - s) / 2, s, if on { road() } else { muted() }); }
            if w >= px(860.0) { let r = top.tail(px(36.0)); let b = R::new(r.x, r.y + px(16.0), px(30.0), px(30.0)); let hot = self.hit(b, Act::Sides); let on = self.pair.on; if hot || on { self.cv.round(b, 6.0, if on { chosen() } else { hover() }); } let s = px(16.0); self.cv.icon(path::TWO, b.x + (b.w - s) / 2, b.y + (b.h - s) / 2, s, if on { road() } else { muted() }); } top.w -= p8;
        }
        self.road(top);
        if matches!(self.page, Page::Folder | Page::Find) {
            self.hit(ask, Act::Ask); self.cv.boxed(ask, 8.0, sheet(), if self.ask_on { road() } else { line() }, 1.0);
            ask.lead(px(10.0)); let i = ask.lead(px(24.0)); let s = px(16.0); self.cv.icon(path::SEARCH, i.x, i.y + (i.h - s) / 2, s, muted());
            if self.typed().is_empty() { let s = if self.page == Page::Find { tr("Part of a name, or .png") } else { tr("Find here: a word, or .png") }; self.cv.text(BODY, R::new(ask.x, ask.y, ask.w - p8, ask.h), muted(), s); if self.ask_on { self.cv.fill(R::new(ask.x, ask.y + px(8.0), px(1.5).max(1), ask.h - px(16.0)), road()); } }
            else {
                let x = R::new(ask.right() - px(30.0), ask.y, px(30.0), ask.h); let hot = self.hit(x, Act::Clear); let s = px(14.0); self.cv.icon(path::CLOSE, x.x + (x.w - s) / 2, x.y + (x.h - s) / 2, s, if hot { ink() } else { muted() });
                let room = R::new(ask.x, ask.y, ask.w - x.w, ask.h); let t = self.typed().to_string(); let n = self.cv.width(BODY, &t); let old = self.cv.clip(room); let from = room.x - (n + px(3.0) - room.w).max(0);
                self.cv.text(BODY, R::new(from, room.y, n + 2, room.h), ink(), &t); if self.ask_on { self.cv.fill(R::new(from + n + 1, room.y + px(8.0), px(1.5).max(1), room.h - px(16.0)), road()); } self.cv.unclip(old);
            }
        }
        // the sides
        all.lead(p12); let side = all.lead(beside); let e = all.lead(p12); all.w -= p12;
        self.side_in(side); self.edge_in(e, 0);
        self.panel_at = R::default(); if self.both() {
            let (a, mid, b) = self.halves(all); let (here, there) = if self.pair.second { (b, a) } else { (a, b) };
            let hot = self.hit(mid, Act::Split) || self.pair.pulled; if hot { let k = px(3.0); self.cv.round(R::new(mid.x + (mid.w - k) / 2, mid.y + mid.h / 2 - px(28.0), k, px(56.0)), 3.0, road()); }
            // First the other one: what the drawing leaves behind is about the one in front.
            self.behind(|s| s.half_in(there)); self.half_in(here);
        } else {
        if self.tabs.len() > 1 && like::get(K::Tabs) == 1 { let t = all.top(px(38.0)); self.tabs_in(t, false); }
        let pw = self.panel_wide(all.w); if pw > 0 { let p = all.tail(pw); let e = all.tail(px(10.0)); self.panel_in(p); self.edge_in(e, 1); }
        self.cv.boxed(all, 10.0, sheet(), line(), 1.0);
        let inner = all.inset(self.cv.px(1.0).max(1)); let old = self.cv.clip(inner);
        match self.page { Page::Folder => self.rows_in(inner), Page::Find => self.find_in(inner), Page::Bin => self.bin_in(inner), Page::Problems => self.problems_in(inner), Page::Names => self.names_in(inner), Page::Space => self.space_in(inner), Page::Twins => self.twins_in(inner), Page::Settings => self.settings_in(inner) }
        self.lasso_in(); self.cv.unclip(old); self.list_at = inner;
        } let inner = self.list_at;
        self.foot(foot);
        self.tab_in(); if let Some(a) = self.aimed.as_ref().filter(|a| a.effect != 0) { let r = match &a.on { Some(Act::Far(b)) if **b == Act::Nothing => self.pair.far.as_ref().map(|o| o.list_at), Some(o) => self.hits.iter().find(|h| h.1 == *o).map(|h| h.0), None => Some(inner) }; if let Some(r) = r { self.cv.ring(r, 8.0, road(), 2.0); } }
        if let Some(r) = self.ring.as_ref().filter(|_| self.menu.is_none() && self.question.is_none()).and_then(|a| self.hits.iter().rev().find(|h| h.1 == *a)).map(|h| h.0) { self.cv.ring(r, 7.0, road(), 2.0); }
        self.hints_in();
        if self.menu.is_some() { self.menu_in(); }
        if self.look.is_some() { self.look_in(); }
        if self.props.is_some() { self.props_in(); }
        if self.palette.is_some() && self.question.is_none() { self.palette_in(); }
        if self.question.is_some() { self.asks(); }
        // The window's own buttons work whatever is open. A menu that lies on them comes first.
        let v = self.trio; for (i, b) in v.into_iter().enumerate() { if !self.menu.as_ref().is_some_and(|m| m.covers(b)) { self.hits.push((b, Act::Win(i as u8))); } }
    }
    /// One of two: its tabs, and its folder below them. Its frame says which one the keys are for.
    fn half_in(&mut self, mut r: R) {
        self.pair.frame = r; self.names.clear(); self.labels.clear(); let far = self.pair.drawing; let t = r.top(self.cv.px(38.0)); self.tabs_in(t, false); self.cv.boxed(r, 10.0, sheet(), if far { line() } else { blend(road(), sheet(), 150) }, 1.0);
        let inner = r.inset(self.cv.px(1.0).max(1)); let old = self.cv.clip(inner); self.rows_in(inner); if !far { self.lasso_in(); } self.cv.unclip(old); self.list_at = inner;
    }
    /// The colour of what is chosen. In the half behind it is paler.
    pub fn picked_in(&self) -> u32 { if self.pair.drawing { blend(chosen(), sheet(), 120) } else { chosen() } }
    /// The top of the window, which is ours too: the tabs or its name, and the three buttons. Where nothing is, the window can be taken along.
    fn title_bar(&mut self, r: R) {
        let sc = self.cv.scale; let px = move |v: f32| (v * sc).round() as i32; let w = px(46.0); self.bar = r; let whole = self.whole;
        for (i, d) in [path::SMALL, if whole { path::BACK_TO } else { path::LARGE }, path::CLOSE].into_iter().enumerate() {
            let b = R::new(r.right() - w * (3 - i as i32), r.y, w, r.h); self.trio[i] = b; let hot = self.hot == Some(Act::Win(i as u8)); if hot { self.cv.fill(b, if i == 2 { 0xc42b1c } else { hover() }); }
            let s = px(if i == 2 { 14.0 } else { 13.0 }); self.cv.icon(d, b.x + (b.w - s) / 2, b.y + (b.h - s) / 2, s, if hot && i == 2 { 0xffffff } else if hot { ink() } else { muted() });
        }
        let room = R::new(r.x + px(10.0), r.y + px(4.0), r.w - 3 * w - px(60.0), r.h - px(4.0));
        if like::get(K::Tabs) == 0 && !self.tabs.is_empty() && !self.both() { self.tabs_in(room, true); } else { self.cv.text(CAPTION, R::new(r.x + px(16.0), r.y, room.w, r.h), muted(), &format!("{} - Kaidō", last(&self.path))); }
    }
    /// The folders that are open, above the list. Only there when there are several.
    fn tabs_in(&mut self, mut r: R, top: bool) {
        let sc = self.cv.scale; let px = move |v: f32| (v * sc).round() as i32; r.h -= if top { 0 } else { px(6.0) }; let n = self.tabs.len() as i32; let mut more = r.tail(px(34.0)); let g = px(4.0); let w = ((r.w - g * n) / n).clamp(px(96.0), px(210.0)); let old = self.cv.clip(r);
        // Too many: the one in front stays in the middle, Ctrl + Tab goes on.
        let fit = (r.w / (w + g)).max(1) as usize; let first = if self.tabs.len() <= fit { 0 } else { self.tab.saturating_sub(fit / 2).min(self.tabs.len() - fit) };
        for i in first..(first + fit).min(self.tabs.len()) {
            let mut b = r.lead(w); r.lead(g); let on = i == self.tab && self.page == Page::Folder; let hot = self.hit(b, Act::Tab(i)); if on || hot || !top { self.cv.round(b, 8.0, if on { self.picked_in() } else if hot { hover() } else { sheet() }); }
            if (n > 1 || self.pair.drawing || self.both()) && (w > px(64.0) || on) { let mut x = b.tail(px(28.0).min(b.w)); let s = px(12.0); let h = self.hit(x, Act::NoTab(i)); if h { let q = R::new(x.x + (x.w - px(20.0)) / 2, x.y + (x.h - px(20.0)) / 2, px(20.0), px(20.0)); self.cv.round(q, 5.0, line()); } x.x += (x.w - s) / 2; x.y += (x.h - s) / 2; if h || hot || on { self.cv.icon(path::CLOSE, x.x, x.y, s, if h { ink() } else { muted() }); } }
            b.lead(px(11.0)); if b.w > px(60.0) { let f = b.lead(px(21.0)); let q = px(14.0); self.folder(f.x, f.y + (f.h - q) / 2, q, if on { tone(Sort::Folder) } else { blend(tone(Sort::Folder), panel(), 120) }); } if b.w > 0 { let s = last(self.tab_path(i)).to_string(); self.cv.text(BODY, b, if on { ink() } else { muted() }, &s); }
        }
        if top { more.x = more.x.min(r.x); } self.cv.unclip(old); let s0 = px(if top { 26.0 } else { 30.0 }); let b = R::new(more.x, more.y + (more.h - s0) / 2, s0, s0); let p = self.tab_path(self.tab).to_string(); let hot = self.hit(b, Act::NewTab(p)); if hot { self.cv.round(b, 6.0, hover()); } let s = px(15.0); self.cv.icon(path::PLUS, b.x + (b.w - s) / 2, b.y + (b.h - s) / 2, s, if hot { ink() } else { muted() });
    }
    fn road(&mut self, r: R) {
        let sc = self.cv.scale; let px = move |v: f32| (v * sc).round() as i32; let (dot, gap) = (px(11.0), px(8.0));
        // Beside the stops lies the path itself: a click there makes it text.
        if self.page == Page::Folder { let b = R::new(r.x, r.y + px(14.0), r.w, px(34.0)); let hot = self.hit(b, Act::Address); if let Some(n) = self.address.take() { self.address_x = self.field(&n, b); self.address = Some(n); return; } if hot { self.cv.round(b, 7.0, sheet()); } }
        let stops: Vec<(String, Act)> = match self.page {
            Page::Bin => vec![(tr("Kaidō's bin").into(), Act::Nothing)], Page::Problems => vec![(tr("Problems").into(), Act::Nothing)], Page::Settings => vec![(tr("Settings").into(), Act::Nothing)], Page::Names => vec![(last(&self.path).to_string(), Act::Go(self.path.clone())), (tr("New names").into(), Act::Nothing)], Page::Find => vec![(tr("Search").into(), Act::Nothing)],
            Page::Twins => self.twins.as_ref().map_or(vec![], |t| vec![(last(&t.top).to_string(), Act::Go(t.top.clone())), (tr("Duplicates").into(), Act::Nothing)]),
            Page::Space => { let mut v = vec![]; if let Some(s) = &self.space { let mut d = s.at; if let Some(t) = &s.tree { while d != 0 { v.push((t.dir(d).to_string(), Act::Into(d))); d = t.v[d as usize].up; } } v.push((fill!("Space in {a}", a = last(&s.top)), Act::Into(0))); v.reverse(); } v }
            Page::Folder => { let mut v = vec![]; let mut p = self.path.clone(); while !p.is_empty() { let up = parent(&p); v.push((if up.is_none() && p.starts_with(r"\\") { p.trim_end_matches('\\').to_string() } else { last(&p).to_string() }, Act::Go(p.clone()))); match up { Some(q) => p = q, None => break } } v.reverse(); v }
        };
        let wide: Vec<i32> = stops.iter().enumerate().map(|(i, s)| { let f = if i + 1 == stops.len() { TITLE } else { BODY }; dot + gap + self.cv.width(f, &s.0) }).collect();
        let way = px(34.0); let mut first = 0; let sum = |f: usize| wide[f..].iter().sum::<i32>() + (wide.len() - f) as i32 * way + if f > 0 { px(30.0) } else { 0 };
        while first + 1 < stops.len() && sum(first) > r.w { first += 1; }
        let (mut x, mid) = (r.x, r.y + r.h / 2);
        let line = |s: &mut App, x: i32, c: u32| { let c = blend(c, bg(), 160); let mut q = x; while q < x + way - px(12.0) { s.cv.round(R::new(q, mid - px(1.0), px(2.0), px(2.0)), 1.0, c); q += px(5.0); } };
        if first > 0 { let b = R::new(x, r.y, px(24.0), r.h); let hot = self.hit(b, stops[first - 1].1.clone()); self.cv.text(BODY, b, if hot { road() } else { muted() }, "…"); x += px(20.0); line(self, x, along(0, stops.len() - first)); x += way - px(4.0); }
        let comes = crate::rise::road(); let n = stops.len() - first;
        for (i, (s, a)) in stops.iter().enumerate().skip(first) {
            let on = comes.map_or(1.0, |t| crate::rise::lit(t, i - first, n)); let c = along(i - first, n); let lamp = blend(c, blend(trail(), bg(), 105), (on * 255.0) as u32);
            let end = i + 1 == stops.len(); let b = R::new(x, r.y + px(10.0), wide[i].min(r.right() - x), r.h - px(20.0));
            let hot = !end && self.hit(b, a.clone()); let o = R::new(x, mid - dot / 2, dot, dot);
            // The last one glows for a moment when it is reached.
            if let Some((wide, much)) = comes.filter(|_| end).map(|t| crate::rise::glow(t, n)) { self.cv.round(o.inset(-px(wide)), 20.0, blend(road(), bg(), (much * 95.0) as u32)); }
            self.cv.round(o, 20.0, lamp); if !end { self.cv.round(o.inset(px(2.0).max(1)), 20.0, ground()); }
            self.cv.text(if end { TITLE } else { BODY }, R::new(x + dot + gap, r.y, b.w - dot - gap, r.h), if hot { road() } else { ink() }, s);
            x += wide[i] + px(10.0); if !end { line(self, x, c); x += way - px(10.0); }
        }
    }
    /// The bar on the right, and how far it can be scrolled.
    pub fn groove(&mut self, r: R, fit: i32, all: i32) -> i32 {
        let sc = self.cv.scale; let px = move |v: f32| (v * sc).round() as i32; let most = (all - fit).max(0); let g = R::new(r.right() - px(13.0), r.y, px(12.0), r.h); self.room = (fit.max(1), most, g);
        let s = if self.page == Page::Folder { &mut self.scroll } else { &mut self.bin_scroll }; *s = (*s).clamp(0, most); let s = *s;
        if most > 0 { let hot = self.hit(g, Act::Bar) || self.drag.is_some() && !self.pair.drawing; let t = (g.h * fit / all).max(px(28.0)).min(g.h); let y = g.y + ((g.h - t) as f64 * s as f64 / most as f64) as i32; self.cv.round(R::new(g.x + px(3.0), y + px(2.0), px(6.0), t - px(4.0)), 3.0, if hot { muted() } else { rim() }); }
        s
    }
    pub fn empty(&mut self, r: R, a: &str, b: &str) { let sc = self.cv.scale; let px = move |v: f32| (v * sc).round() as i32; let y = r.y + r.h / 3; self.cv.text_c(TITLE, R::new(r.x, y, r.w, px(26.0)), ink(), a); self.cv.text_c(BODY, R::new(r.x, y + px(28.0), r.w, px(22.0)), muted(), b); }
    fn rows_in(&mut self, mut r: R) {
        let sc = self.cv.scale; let px = move |v: f32| (v * sc).round() as i32; let (row, pad) = (px([26.0, 32.0, 42.0][like::get(K::Rows) as usize]), px(12.0)); let head = r.top(px(38.0)); r.h -= px(6.0);
        let heads = self.heads_in(r, head);
        self.cv.fill(R::new(r.x + pad, r.y - 1, r.w - 2 * pad, 1), line()); r.top(px(4.0));
        if self.view != View::Details { return self.cells_in(r); }
        self.cols = 1; let fit = r.h / row; let n = self.shown.len(); if std::mem::take(&mut self.reveal) { self.scroll = (self.at as i32 - fit / 2).max(0); } let from = self.groove(r, fit, n as i32);
        self.cells = Cells { r, w: r.w, h: row, cols: 1, gap: 0, down: false }; self.none_in(r, n);
        let old = self.cv.clip(r);
        for k in 0..=fit { let i = (from + k) as usize; if i >= n { break; }
            let id = self.shown[i]; let b = R::new(r.x + px(6.0), r.y + k * row, r.w - px(22.0), row); let hot = self.hit(b, Act::Row(i)); let on = self.sel.contains(&id);
            if on || hot { self.cv.round(b, 6.0, if on { self.picked_in() } else { hover() }); } if i == self.at && !on && !self.sel.is_empty() { self.cv.ring(b, 6.0, trail(), 1.0); }
            let d = &self.rows[id as usize]; let short = d.called().to_string(); let ((sort, kind), name, dim, dir) = (list::kind(d), d.name.clone(), d.hidden() || self.is_cut(&d.name), d.dir()); let held = if dir && heads.iter().any(|h| h.0 == By::Size) { self.count_of(i) } else { None };
            let s = px(17.0); let iy = b.y + (row - s) / 2; let tone = tone(sort);
            // The name first, wherever it stands: a screen reader says it in the order it is drawn.
            for (c, (by, x, w)) in heads.iter().copied().enumerate().filter(|h| h.1.0 == By::Name).chain(heads.iter().copied().enumerate().filter(|h| h.1.0 != By::Name)) { let end = c + 1 == heads.len(); match by {
                By::Name => { let (ix, xn) = (x, x + px(28.0)); let xk = x + w + if end { px(6.0) } else { 0 }; let own = self.own_of(i, s); let low = self.rows[id as usize].low.clone(); self.emblem(&low, own, sort, R::new(ix, iy, s, s), if dim { blend(tone, panel(), 130) } else { tone }, dim);
                    if !self.name_in(&name, R::new(xn - px(7.0), b.y + px(2.0), xk - xn - px(4.0), row - px(4.0))) { let (dir, own) = if self.deep.is_some() { short.rsplit_once('\\').unwrap_or(("", &short)) } else { ("", &short[..]) }; let room = xk - xn - px(12.0); self.cv.text(BODY, R::new(xn, b.y, room, row), if dim { muted() } else { ink() }, own); let wide = self.cv.width(BODY, own).min(room); self.names.push((i, R::new(ix - px(4.0), b.y, xn + wide + px(8.0) - ix, row))); self.labels.push((i, R::new(xn - px(3.0), b.y, wide + px(7.0), row))); if !dir.is_empty() { let w = self.cv.width(BODY, own) + px(12.0); if w < room - px(40.0) { self.cv.text(CAPTION, R::new(xn + w, b.y, room - w, row), muted(), dir); } } } }
                By::Kind => { self.cv.text(BODY, R::new(x, b.y, w - px(10.0), row), if dim { muted() } else { softly(tone) }, &kind); }
                By::Size => { let r = R::new(x, b.y, w - if end { 0 } else { px(10.0 + PIN_GAP) }, row); if let Some(n) = held { let s = if n >= crate::counts::MOST { fill!("{n} and more||things in a folder", n = list::number(n as u64)) } else { list::things(n as u64) }; self.cv.text_r(BODY, r, if n == 0 { faint() } else { muted() }, &s); } else { let s = self.said_in(by, id as usize); self.cv.text_r(BODY, r, ink(), &s); } }
                by => { let room = w - px(8.0); let t = { let d = &self.rows[id as usize]; match by { By::Time => Some(d.time), By::Made => Some(d.made), By::Seen => Some(d.seen), _ => None } }; let s = match t { Some(t) => list::day_in(t, self.now, room, |s| self.cv.width(BODY, s)), None => self.said_in(by, id as usize) }; self.cv.text(BODY, R::new(x, b.y, room, row), muted(), &s); } } }
        }
        self.cv.unclip(old);
    }
    /// The search on all drives.
    fn find_in(&mut self, mut r: R) {
        let sc = self.cv.scale; let px = move |v: f32| (v * sc).round() as i32; let (row, pad) = (px(32.0), px(12.0)); let Some(f) = &self.hunt else { return }; f.hunt.seen(true);
        let (ask, here, how, f_torn) = (f.ask.clone(), f.here.clone(), f.hunt.how(), f.hunt.torn()); let known = here.chars().next().is_some_and(|c| how.iter().any(|h| h.0 == c.to_ascii_uppercase()));
        // The buttons go on in a second line if there is no room.
        let mut chips: Vec<(String, Act, bool)> = [(tr("Folders||button: only these"), Kinds::Folders), (tr("Pictures||button: only these"), Kinds::Pictures), (tr("Videos||button: only these"), Kinds::Films), (tr("Sound||button: only these"), Kinds::Sounds), (tr("Documents||button: only these"), Kinds::Texts), (tr("Programs||button: only these"), Kinds::Programs), (tr("Packed||button: only these"), Kinds::Packed)].into_iter().map(|(s, k)| (s.to_string(), Act::Kinds(k), ask.kinds == k)).collect();
        if known { let mut n = last(&here).to_string(); if n.chars().count() > 24 { n = n.chars().take(23).collect::<String>() + "…"; } chips.push((fill!("Only in {a}", a = n), Act::Only, ask.below.is_some())); }
        let (ch, mut x, mut y) = (px(28.0), r.x + pad, r.y + px(10.0)); for (s, a, on) in chips { let w = self.cv.width(CAPTION, &s) + px(if matches!(a, Act::Kinds(_)) { 34.0 } else { 22.0 }); if x + w > r.right() - pad && x > r.x + pad { x = r.x + pad; y += ch + px(6.0); } let b = R::new(x, y, w, ch); let hot = self.hit(b, a.clone()); self.cv.boxed(b, 14.0, if on { chosen() } else if hot { hover() } else { panel() }, if on { road() } else { line() }, 1.0); let mut b = b; if let Act::Kinds(k) = &a { let c = tone(match k { Kinds::Pictures => Sort::Picture, Kinds::Films => Sort::Film, Kinds::Sounds => Sort::Sound, Kinds::Texts => Sort::Text, Kinds::Programs => Sort::Program, Kinds::Packed => Sort::Packed, _ => Sort::Folder }); let d = px(7.0); self.cv.round(R::new(b.x + px(11.0), b.y + (b.h - d) / 2, d, d), 4.0, c); b.lead(px(12.0)); } self.cv.text_c(CAPTION, b, if on { ink() } else if hot { ink() } else { muted() }, &s); x += w + px(6.0); }
        r.top(y + ch + px(4.0) - r.y);
        // What isn't complete yet is always said.
        let list = |k: How| how.iter().filter(|h| h.1 == k).map(|h| format!("{}:", h.0)).collect::<Vec<_>>().join(", "); let so_far = |k: How| how.iter().filter(|h| h.1 == k).map(|h| h.2 as u64).sum::<u64>(); let mut notes: Vec<(String, u32)> = vec![];
        let l = list(How::First); if !l.is_empty() { notes.push((fill!("Reading the names on {l} for the first time, {n} so far. After this it is quick.", l = l, n = list::number(so_far(How::First))), road())); }
        let l = list(How::Older); if !l.is_empty() { notes.push((fill!("{l} is from last time. A new list is being read, {n} names so far.", l = l, n = list::number(so_far(How::Older))), muted())); }
        let l = list(How::Still); if !l.is_empty() { notes.push((fill!("Kaidō can't follow what changes on {l}, so new names may be missing. F5 reads it again.", l = l), muted())); }
        let l = list(How::Failed); if !l.is_empty() { notes.push((fill!("{l} couldn't be read, so nothing from there is shown.", l = l), bad())); }
        for (d, n, p) in f_torn { let s = if n == 1 { fill!("“{p}” is damaged on the drive.", p = p) } else { count!("{n} folders on {d} are damaged, “{p}” is one of them.", n, d = format!("{d}:"), p = p) }; notes.push((words::sentences(&[&s, tr("What is in there is missing here, not deleted.")]), bad())); }
        for (s, c) in notes { let b = r.top(px(24.0)); self.cv.text(CAPTION, R::new(b.x + pad, b.y, b.w - 2 * pad, b.h), c, &s); }
        let nothing = ask.words.trim().is_empty() && ask.kinds == Kinds::All; if nothing || how.is_empty() {
            let _ = self.groove(r, 1, 0); if how.is_empty() { return self.empty(r, tr("There is no drive to search"), tr("It works on drives in this PC and on USB drives.")); } let mut b = R::new(r.x, r.y + r.h / 5, r.w, px(30.0)); self.cv.text_c(TITLE, b, ink(), if ask.below.is_some() { tr("Search in this folder") } else { tr("Search on all drives") }); b.y += px(44.0);
            for (a, t) in [(tr("harbor notes||example of a search: two words in a name"), tr("both words, in any order")), (tr(".png  or  .jpg,.webp||two examples of a search"), tr("a kind of file")), (tr("\"old harbor\"||example of a search, keep the straight quotation marks"), tr("exactly this, with the space")), (tr("maps\\ harbor||example of a search: a folder, a backslash, a word"), tr("in a folder called maps"))] { let m = b.x + b.w / 2; self.cv.text_r(BODY, R::new(b.x, b.y, m - b.x - px(14.0), px(28.0)), road(), a); self.cv.text(BODY, R::new(m + px(14.0), b.y, b.w / 2 - px(20.0), px(28.0)), muted(), t); b.y += px(28.0); } return;
        }
        let head = r.top(px(34.0)); r.h -= px(6.0); let (ws, wt) = (px(92.0), if r.w > px(560.0) { px(170.0) } else { 0 }); let right = r.right() - px(22.0); let (xs, xt) = (right - ws, right - ws - wt); let xn = r.x + pad + px(28.0); let wn = ((xt - xn) as f32 * 0.48) as i32; let xf = xn + wn;
        for (o, s, x, w) in [(Some(Order::Name), tr("Name||column"), r.x + pad, wn), (None, tr("In||column: the folder"), xf, xt - xf), (Some(Order::Time), tr("Changed||column"), xt, wt), (Some(Order::Size), tr("Size||column"), xs, ws)] {
            if w <= 0 { continue; } let c = R::new(x, head.y, w, head.h); let on = o == Some(ask.order); let hot = o.is_some_and(|o| self.hit(c, Act::Column(o))); let (n, k) = (self.cv.width(CAPTION, s), px(12.0)); let tx = if o == Some(Order::Size) { c.right() - n } else { c.x }; self.cv.text(CAPTION, R::new(tx, c.y, n + 1, c.h), if hot || on { ink() } else { muted() }, s);
            if on { let ix = if o == Some(Order::Size) { tx - k - px(4.0) } else { tx + n + px(4.0) }; self.cv.icon(if ask.down { path::DOWN } else { path::UP }, ix, c.y + (c.h - k) / 2, k, road()); }
        }
        self.cv.fill(R::new(r.x + pad, r.y - 1, r.w - 2 * pad, 1), line()); r.top(px(4.0));
        let Some(f) = &self.hunt else { return }; let Some(g) = &f.got else { let _ = self.groove(r, 1, 0); return self.empty(r, tr("Looking …"), ""); }; let n = g.v.len(); let (at, on) = (f.at, f.picked); let fit = r.h / row; let all = g.all;
        let from = self.groove(r, fit, n as i32); if n == 0 { return self.empty(r, tr("Nothing has a name like that"), if all == 0 { tr("The first list is still being read.") } else if ask.below.is_some() || ask.kinds != Kinds::All { tr("Another button above may be the reason.") } else { "" }); }
        // Only what can be seen is taken out of the lists.
        struct Seen { name: String, dir: String, is_dir: bool, link: bool, hidden: bool, time: i64, size: u64 }
        let see: Vec<Seen> = { let g = self.hunt.as_ref().unwrap().got.as_ref().unwrap(); let l: Vec<_> = g.lists.iter().map(|l| l.read().unwrap()).collect(); g.v.iter().skip(from as usize).take(fit as usize + 1).map(|(d, i)| { let n = &l[*d as usize]; Seen { name: n.name(*i).into(), dir: n.folder(*i), is_dir: n.is_dir(*i), link: n.is_link(*i), hidden: n.attr(*i) & 2 != 0, time: n.time(*i), size: n.size(*i) } }).collect() };
        let old = self.cv.clip(r);
        for (k, s) in see.into_iter().enumerate() { let i = from as usize + k; let b = R::new(r.x + px(6.0), r.y + k as i32 * row, r.w - px(22.0), row); let hot = self.hit(b, Act::Row(i)); if (on && i == at) || hot { self.cv.round(b, 6.0, if on && i == at { chosen() } else { hover() }); }
            let q = px(17.0); let (ix, iy) = (r.x + pad, b.y + (row - q) / 2); let sort = if s.is_dir { Sort::Folder } else { list::kind_of(&s.name.to_lowercase()) }; let t = tone(sort); let low = s.name.to_lowercase(); let own = (!s.is_dir && pics::signed(list::end(&low))).then(|| (join(&s.dir, &s.name), s.time, s.size, (q, q))); self.emblem(&low, own, sort, R::new(ix, iy, q, q), if s.hidden || s.is_dir && s.link { blend(t, panel(), 130) } else { t }, s.hidden);
            self.cv.text(BODY, R::new(xn, b.y, wn - px(12.0), row), if s.hidden { muted() } else { ink() }, &s.name); self.cv.text(CAPTION, R::new(xf, b.y, xt - xf - px(12.0), row), muted(), &s.dir); if wt > 0 { let t = list::day_in(s.time, self.now, wt - px(8.0), |s| self.cv.width(BODY, s)); self.cv.text(BODY, R::new(xt, b.y, wt - px(8.0), row), muted(), &t); } if !s.is_dir { self.cv.text_r(BODY, R::new(xs, b.y, ws, row), ink(), &list::size(s.size)); }
        }
        self.cv.unclip(old);
    }
    pub fn is_cut(&self, n: &str) -> bool { self.cut_names.contains(n) && self.cut.as_ref().is_some_and(|c| !c.copy && c.groups.iter().any(|g| g.0 == self.path)) }
    /// The field for a new name, if this is the one that gets it.
    pub fn name_in(&mut self, name: &str, r: R) -> bool {
        if self.naming.as_ref().is_none_or(|n| n.old != name) { return false; } let n = self.naming.take().unwrap(); let r2 = r.and(self.cv.clip); self.hits.push((r2, Act::Nothing)); let x = self.field(&n, r); self.name_box = Some((r2, x)); self.naming = Some(n); true
    }
    /// A line of text being typed. Says where its first letter stands.
    pub fn field(&mut self, n: &Naming, r: R) -> i32 {
        let s: String = n.text.iter().collect(); let (a, z) = n.span();
        let sc = self.cv.scale; let px = move |v: f32| (v * sc).round() as i32; self.cv.boxed(r, 5.0, bg(), road(), 1.0); let q = r.inset(px(6.0)); let q = R::new(q.x, r.y, q.w, r.h); let old = self.cv.clip(q);
        let w = self.cv.width(BODY, &s); let mut to = |i: usize| self.cv.width(BODY, &n.text[..i].iter().collect::<String>()); let (c, a, z) = (to(n.at), to(a), to(z));
        let roll = n.roll.get().max(c + px(3.0) - q.w).min(c).min((w + px(3.0) - q.w).max(0)).max(0); n.roll.set(roll); let x = q.x - roll;
        if n.some() { self.cv.fill(R::new(x + a, r.y + px(4.0), z - a + 1, r.h - px(8.0)), trail()); } self.cv.text(BODY, R::new(x, r.y, w + 2, r.h), ink(), &s); if !n.some() { self.cv.fill(R::new(x + c, r.y + px(6.0), px(1.5).max(1), r.h - px(12.0)), road()); }
        self.cv.unclip(old); x
    }
    pub fn none_in(&mut self, r: R, n: usize) { if n == 0 { if self.path.is_empty() || self.waits.is_some_and(|t| t.elapsed().as_millis() > 200) { self.empty(r, tr("Looking …"), ""); } else if self.waits.is_some() {} else if self.ask.is_empty() { self.empty(r, tr("This folder is empty"), ""); } else { if let Some(d) = &self.deep { if d.done() { self.empty(r, tr("Nothing below fits either"), tr("Esc shows this folder again")); } else { self.empty(r, tr("Looking in all folders below …"), ""); } } else { self.empty(r, tr("Nothing here fits"), &fill!("{key} looks in all folders below. Esc shows everything again.", key = words::keys("Ctrl + Enter"))); }; } } }
    fn bin_in(&mut self, mut r: R) {
        let sc = self.cv.scale; let px = move |v: f32| (v * sc).round() as i32; let pad = px(14.0); let head = r.top(px(44.0));
        // What is in it, or what is over: put back, or gone for good.
        let some = self.batches.iter().filter(|b| b.state == State::Here).count(); let there = self.batches.iter().filter(|b| matches!(b.state, State::Here | State::Going)).count(); let v = self.binned(); let can = !self.past && self.batches.get(self.entry).is_some_and(|b| b.state == State::Here);
        let mut c = head; c.lead(pad); c.w -= pad; c.y += px(12.0); let over = self.batches.len() - there; self.chips(&mut c, vec![(if there > 0 { fill!("In the bin ({n})", n = list::number(there as u64)) } else { tr("In the bin").into() }, Act::Past(false), !self.past), (if over > 0 { fill!("History ({n})", n = list::number(over as u64)) } else { tr("History").into() }, Act::Past(true), self.past)]);
        let mut head = r.top(px(50.0) + c.y - head.bottom()); head.y += c.y - head.y; head.h = px(50.0); r.h -= px(6.0);
        head.lead(pad); head.w -= pad; let bh = px(34.0); let y = head.y + (head.h - bh) / 2;
        let all = if self.past { vec![(tr("Clear history"), Act::Forget, over > 0, false)] } else { vec![(tr("Put back"), Act::PutBack, can, true), (tr("Delete for good"), Act::ForGood, can, false), (tr("Empty now"), Act::EmptyAll, some > 0, false)] };
        let mut x = head.x; for (s, a, on, strong) in all { let w = self.cv.width(BODY, s) + px(28.0); self.button(R::new(x, y, w, bh), s, a, strong, on); x += w + px(8.0); }
        let (s, w) = (if self.past { tr("This only empties the list. No file is touched.") } else { tr("The space on the drive is free once this is emptied.") }, head.right() - x - px(8.0)); if w > px(120.0) { let h = self.cv.words_h(CAPTION, w, 17.0, s); self.cv.words(CAPTION, R::new(x + px(8.0), y + (bh - h) / 2, w, h), muted(), 17.0, s); }
        self.cv.fill(R::new(r.x + pad, r.y - 1, r.w - 2 * pad, 1), line()); r.top(px(6.0));
        let torn = crate::bin::TORN.load(Relaxed); if torn > 0 && !self.past { let s = words::sentences(&[&count!("{n} deletions can't be read: the drive is damaged there.", torn), tr("They are still there, and Windows can often repair the drive.")]); let b = r.top(px(26.0)); self.cv.text(CAPTION, R::new(b.x + pad, b.y, b.w - 2 * pad, b.h), bad(), &s); }
        let row = px(56.0); let fit = r.h / row; let n = v.len(); let from = self.groove(r, fit, n as i32);
        if n == 0 { if self.past { self.empty(r, tr("Nothing here yet"), tr("What you put back or delete for good is listed here.")); } else { self.empty(r, tr("The bin is empty"), tr("What you delete with Kaidō comes here, and can be put back.")); } }
        let old = self.cv.clip(r);
        for k in 0..=fit { let Some(&i) = v.get((from + k) as usize) else { break };
            let b = R::new(r.x + px(6.0), r.y + k * row, r.w - px(22.0), row - px(2.0)); let hot = self.hit(b, Act::Entry(i)); let on = i == self.entry; if on || hot { self.cv.round(b, 7.0, if on { chosen() } else { hover() }); }
            let d = self.batches[i].clone(); let live = d.state == State::Here; let s = px(20.0); let sort = if d.items[0].dir { Sort::Folder } else { list::kind_of(&d.items[0].name.to_lowercase()) }; self.emblem(&d.items[0].name.to_lowercase(), None, sort, R::new(b.x + px(8.0), b.y + px(9.0), s, s), if live { tone(sort) } else { faint() }, !live);
            let w = px(230.0).min(b.w / 2); let (l, e) = (R::new(b.x + px(40.0), b.y + px(6.0), b.w - px(60.0) - w, px(22.0)), R::new(b.right() - w - px(10.0), b.y + px(6.0), w, px(22.0)));
            self.cv.text(STRONG, l, if live { ink() } else { muted() }, &names(&d.items)); self.cv.text(CAPTION, R::new(l.x, l.bottom(), l.w, l.h), muted(), &fill!("From {p}", p = d.from));
            let sum = d.sum.map_or(String::new(), |(f, n)| words::list(&[&list::files(f), &list::size(n)]));
            let (state, c) = match d.state { State::Here => (fill!("Deleted {t}", t = lower(&list::day(list::from_unix(d.when), self.now))), muted()), State::Going => (tr("Space is being freed").into(), road()), State::Gone(t) => (fill!("Gone for good, {t}", t = lower(&list::day(list::from_unix(t), self.now))), muted()), State::Back(t) => (fill!("Put back {t}||when it was put back", t = lower(&list::day(list::from_unix(t), self.now))), muted()) };
            self.cv.text_r(BODY, e, if live { ink() } else { muted() }, &sum); self.cv.text_r(CAPTION, R::new(e.x, e.bottom(), e.w, e.h), c, &state);
        }
        self.cv.unclip(old);
    }
    fn problems_in(&mut self, mut r: R) {
        let sc = self.cv.scale; let px = move |v: f32| (v * sc).round() as i32; let pad = px(14.0); let mut head = r.top(px(58.0)); head.lead(pad); r.h -= px(6.0);
        let on = problems::is_on(); let v = problems::list(); let bh = px(34.0); let y = head.y + (head.h - bh) / 2; let mut x = head.x;
        for (s, a, can) in [(tr("Copy report"), Act::CopyLog, true), (tr("Delete all"), Act::ClearLog, !v.is_empty()), (if on { tr("Turn off") } else { tr("Turn on") }, Act::SwitchLog, true)] { let w = self.cv.width(BODY, s) + px(28.0); self.button(R::new(x, y, w, bh), s, a, false, can); x += w + px(8.0); }
        self.cv.fill(R::new(r.x + pad, r.y - 1, r.w - 2 * pad, 1), line()); r.top(px(8.0));
        if v.is_empty() { self.room = (1, 0, R::default()); return self.empty(r, if on { tr("No problems so far") } else { tr("Problems aren't recorded") }, tr("This list never holds a name or a path, and nothing is ever sent.")); }
        let w = r.w - px(36.0); let row = v.iter().map(|e| [e.what, e.fix].iter().map(|s| self.cv.words_h(BODY, w, 20.0, tr(s))).sum::<i32>()).max().unwrap_or(0) + px(56.0); let fit = (r.h / row).max(1); let from = self.groove(r, fit, v.len() as i32); let old = self.cv.clip(r);
        for (k, e) in v.iter().skip(from as usize).take(fit as usize + 1).enumerate() { let b = R::new(r.x + pad, r.y + k as i32 * row, r.w - px(36.0), row);
            self.cv.text(STRONG, R::new(b.x, b.y, b.w, px(22.0)), ink(), &if e.times > 1 { count!("{place}, {n} times", e.times, place = tr(e.place)) } else { tr(e.place).to_string() }); self.cv.text_r(CAPTION, R::new(b.x + b.w / 2, b.y, b.w / 2, px(22.0)), muted(), &e.when);
            let mut y = b.y + px(22.0); for (s, c) in [(tr(e.what), ink()), (tr(e.fix), muted())] { let h = self.cv.words_h(BODY, w, 20.0, s); self.cv.words(BODY, R::new(b.x, y, w, h), c, 20.0, s); y += h; }
            let s = fill!("Code {c}", c = [&e.code.to_string(), &e.detail, &e.spot].into_iter().filter(|s| !s.is_empty()).map(|s| s.as_str()).collect::<Vec<_>>().join(", ")); self.cv.text(CAPTION, R::new(b.x, y, w, px(20.0)), muted(), &s);
        }
        self.cv.unclip(old);
    }
    /// Text over as many lines as it needs, and no more than that.
    pub fn lines(&mut self, l: &mut R, c: u32, s: &str) { let h = self.cv.words_h(BODY, l.w, 20.0, s); let t = l.top(h); self.cv.words(BODY, t, c, 20.0, s); }
    fn settings_in(&mut self, mut r: R) {
        let sc = self.cv.scale; let px = move |v: f32| (v * sc).round() as i32; let step = px(20.0);
        // The pages stand at the top and stay there, in as many lines as they need.
        let (ch, mut x, mut y) = (px(32.0), r.x + px(16.0), r.y + px(14.0)); for p in Part::ALL { let s = tr(p.words()); let w = self.cv.width(BODY, s) + px(26.0); if x + w > r.right() - px(12.0) && x > r.x + px(16.0) { x = r.x + px(16.0); y += ch + px(6.0); } self.chip(R::new(x, y, w, ch), s, Act::Part(p), p == self.part); x += w + px(6.0); }
        r.top(y + ch + px(12.0) - r.y); self.cv.fill(R::new(r.x + px(14.0), r.y - 1, r.w - px(28.0), 1), line()); let l = R::new(r.x + px(20.0), r.y + px(14.0), r.w - px(44.0), px(9000.0));
        // How high all of it is, is known once it was laid out. That is done out of sight first.
        let old = self.cv.clip(R::new(r.x, r.y, 0, 0)); let n = self.hits.len(); self.laying = Some(vec![]); let all = self.settings_at(l) - r.y; self.hits.truncate(n); self.cv.unclip(old); let v = self.laying.take().unwrap_or_default(); self.laid = (v.into_iter().map(|(b, a)| (b.y - r.y, b.h, a)).collect(), step, r.h);
        let from = self.groove(r, r.h / step, (all + step - 1) / step); let old = self.cv.clip(r); self.settings_at(R::new(l.x, l.y - from * step, l.w, l.h)); self.cv.unclip(old);
    }
    /// One of several to choose from.
    fn chip(&mut self, b: R, s: &str, a: Act, on: bool) { let hot = self.hit(b, a); self.cv.boxed(b, 16.0, if on { chosen() } else if hot { hover() } else { panel() }, if on { road() } else { line() }, 1.0); self.cv.text_c(BODY, b, if on || hot { ink() } else { muted() }, s); }
    /// Chips in as many lines as they need, from the left. Gives back where they end.
    pub fn chips(&mut self, l: &mut R, v: Vec<(String, Act, bool)>) { let sc = self.cv.scale; let px = move |v: f32| (v * sc).round() as i32; let (ch, mut x) = (px(32.0), l.x); for (s, a, on) in v { let w = (self.cv.width(BODY, &s) + px(26.0)).min(l.w); if x + w > l.right() + 1 && x > l.x { x = l.x; l.top(ch + px(6.0)); } self.chip(R::new(x, l.y, w, ch), &s, a, on); x += w + px(6.0); } l.top(ch); }
    /// A choice: what it is about on the left, the ways on the right, or below where there is no room.
    fn wish_in(&mut self, l: &mut R, w: &like::Wish) {
        let sc = self.cv.scale; let px = move |v: f32| (v * sc).round() as i32; let now = like::get(w.k); let mut ways: Vec<(String, Act, bool)> = w.ways.iter().enumerate().map(|(i, s)| (tr(s).to_string(), Act::Like(w.k, i as u8), i as u8 == now)).collect(); if w.k == K::View { let old = ways; ways = View::ALL.iter().map(|v| old[v.number() as usize].clone()).collect(); }
        let wide = ways.iter().map(|v| self.cv.width(BODY, &v.0) + px(26.0) + px(6.0)).sum::<i32>() - px(6.0); let beside = wide <= l.w * 6 / 10 && l.w - wide - px(24.0) > px(190.0); let y = l.y; let mut t = R::new(l.x, l.y, if beside { l.w - wide - px(24.0) } else { l.w }, l.h);
        let a = t.top(px(23.0)); self.cv.text(STRONG, a, ink(), tr(w.title)); self.lines(&mut t, muted(), tr(w.help)); let end = if beside { let mut c = R::new(l.right() - wide, y + px(6.0), wide + 1, l.h); self.chips(&mut c, ways); t.y.max(c.y) } else { t.top(px(6.0)); self.chips(&mut t, ways); t.y };
        l.top(end - y + px(11.0)); self.cv.fill(R::new(l.x, l.y, l.w, 1), line()); l.top(px(11.0));
    }
    /// The slider. The icons themselves stand beside it, so that whoever pulls sees at once what it does.
    fn vivid_in(&mut self, l: &mut R, w: &like::Wish) {
        let sc = self.cv.scale; let px = move |v: f32| (v * sc).round() as i32; let (now, last, d, gap) = (like::get(w.k), w.ways.len() as i32 - 1, px(28.0), px(14.0));
        let t = l.top(px(23.0)); self.cv.text(STRONG, R::new(t.x, t.y, t.w - px(80.0), t.h), ink(), tr(w.title)); self.cv.text_r(BODY, t, if now == w.first { muted() } else { road() }, &fill!("{n} %||share", n = crate::theme::vivid())); self.lines(l, muted(), tr(w.help)); l.top(px(8.0)); let b = l.top(px(34.0)); let y = b.y + (b.h - d) / 2;
        let bar = R::new(b.x + d + gap, b.y, px(230.0).min(b.w - 2 * (d + gap)), b.h); self.vivid_at = bar; let base = now_colour();
        for (x, up, on) in [(b.x, false, now > 0), (bar.right() + gap, true, (now as i32) < last)] { let q = R::new(x, y, d, d); let hot = if on { self.hit(q, Act::Tinge(up)) } else { false }; self.cv.boxed(q, 14.0, if hot { hover() } else { panel() }, if hot { muted() } else { line() }, 1.0); let k = px(12.0); self.cv.round(R::new(x + (d - k) / 2, y + (d - k) / 2, k, k), 6.0, crate::theme::stretched(base, crate::theme::share(if up { last as u8 } else { 0 }))); }
        let hot = self.hit(bar, Act::Vivid) || self.tinging; let k = px(18.0); let (from, long) = (bar.x + k / 2, (bar.w - k).max(1)); let at = |n: i32| from + long * n / last; let h = px(6.0); let top = bar.y + (bar.h - h) / 2;
        let mut x = 0; while x < long { let c = crate::theme::stretched(base, 20 + (180 * x / long) as u32); self.cv.fill(R::new(from + x, top, px(3.0).min(long - x), h), c); x += px(3.0); } let m = at(w.first as i32); self.cv.fill(R::new(m, top - px(4.0), px(1.0).max(1), h + px(8.0)), muted());
        let q = R::new(at(now as i32) - k / 2, bar.y + (bar.h - k) / 2, k, k); self.cv.round(q, 9.0, if hot { road() } else { muted() }); self.cv.round(q.inset(px(2.0)), 7.0, panel()); self.cv.round(q.inset(px(5.0)), 4.0, if hot { road() } else { ink() });
        let all = [Sort::Folder, Sort::Picture, Sort::Film, Sort::Sound, Sort::Code, Sort::Making, Sort::Packed, Sort::Program]; let (s, step) = (px(24.0), px(33.0)); let need = step * all.len() as i32; let mut x = bar.right() + gap + d + px(24.0); let mut y = b.y + (b.h - s) / 2; if x + need > l.right() { l.top(px(8.0)); x = l.x; y = l.top(px(28.0)).y + px(2.0); } for a in all { self.mark(a, x, y, s, tone(a)); x += step; }
        l.top(px(11.0)); self.cv.fill(R::new(l.x, l.y, l.w, 1), line()); l.top(px(11.0));
    }
    /// The mouse is at `x` on the slider.
    pub(super) fn vivid_to(&mut self, x: i32) { let (b, k, last) = (self.vivid_at, self.cv.px(18.0), like::wish(K::Vivid).ways.len() as i32 - 1); let long = b.w - k; if long <= 0 { return; } let n = ((x - b.x - k / 2) * last + long / 2).div_euclid(long).clamp(0, last) as u8; if n != like::get(K::Vivid) { like::try_on(K::Vivid, n); crate::theme::tinge(); } }
    fn settings_at(&mut self, mut l: R) -> i32 {
        let sc = self.cv.scale; let px = move |v: f32| (v * sc).round() as i32; let part = self.part;
        if part == Part::Look { self.colours(&mut l); }
        if part == Part::Updates { self.updates_at(&mut l); }
        if part == Part::Language { self.tongues(&mut l); return l.y + px(18.0); }
        if part == Part::Windows { return self.with_windows(l); }
        for w in like::ALL.iter().filter(|w| w.part == part) { if w.k == K::Vivid { self.vivid_in(&mut l, w); } else { self.wish_in(&mut l, w); } }
        if part == Part::Menu {
            let t = l.top(px(23.0)); self.cv.text(STRONG, t, ink(), tr("Their lines, one by one")); self.lines(&mut l, muted(), tr("Click one that you never use, and it stays away. Lines appear here once a menu has shown them.")); l.top(px(8.0));
            let v: Vec<_> = like::lines().into_iter().map(|(s, on)| (s.clone(), Act::Line(s), on)).collect(); if !v.is_empty() { self.chips(&mut l, v); l.top(px(12.0)); }
        }
        if part == Part::Side {
            for (t, h, tools) in [(tr("Places"), tr("Drag them into any order, also between the top and the bottom. A folder dropped on “Places” gets a place of its own."), false), (tr("Buttons"), tr("Settings always stays, so everything can be brought back."), true)] {
                let b = l.top(px(23.0)); self.cv.text(STRONG, b, ink(), t); self.lines(&mut l, muted(), h); l.top(px(8.0)); let v: Vec<_> = self.stands(tools).into_iter().map(|(s, o, on)| (s, Act::Stand(o), on)).collect(); if !v.is_empty() { self.chips(&mut l, v); } l.top(px(14.0));
            }
            if self.has_habits() { let s = tr("Forget what is used often"); let w = self.cv.width(BODY, s) + px(28.0); let b = l.top(px(34.0)); self.button(R::new(b.x, b.y, w, b.h), s, Act::ForgetOften, false, true); l.top(px(10.0)); }
        }
        if part == Part::Bin { let t = l.top(px(23.0)); self.cv.text(STRONG, t, ink(), tr("The bin never empties by itself")); self.lines(&mut l, muted(), tr("Only you decide when something is gone for good. Under Bin you see what is in it.")); l.top(px(8.0)); }
        if part == Part::Updates { self.licences_at(&mut l); }
        if !like::as_it_came(part) || part == Part::Side && !self.side_as_it_came() { let s = tr("This page as it came"); let w = self.cv.width(BODY, s) + px(28.0); let b = l.top(px(34.0)); self.button(R::new(b.x, b.y, w, b.h), s, Act::AsItCame(part), false, true); }
        l.y + px(18.0)
    }
    fn colours(&mut self, l: &mut R) {
        let sc = self.cv.scale; let px = move |v: f32| (v * sc).round() as i32;
        let t = l.top(px(28.0)); self.cv.text(TITLE, R::new(t.x, t.y, t.w - px(140.0), t.h), ink(), tr("Colours")); self.cv.text_r(CAPTION, R::new(t.right() - px(130.0), t.y, px(130.0), t.h), muted(), concat!("Kaidō ", env!("CARGO_PKG_VERSION"))); l.top(px(8.0)); let g = px(8.0); let w = ((l.w - 3 * g) / 4).min(px(190.0));
        for k in 0..2 { let mut b = l.top(px(42.0)); l.top(g); for i in k * 4..k * 4 + 4 { let t = &worn(i); let q = b.lead(w); b.lead(g); let hot = self.hit(q, Act::Theme(i)); self.cv.boxed(q, 8.0, t.bg, if hot { t.muted } else { t.line }, 1.0); let d = px(11.0); for (n, c) in [t.road, t.more[Hue::Folder as usize], t.more[Hue::Third as usize]].into_iter().enumerate().rev() { self.cv.round(R::new(q.x + px(12.0) + n as i32 * px(8.0), q.y + (q.h - d) / 2, d, d), 9.0, c); } self.cv.text(BODY, R::new(q.x + px(48.0), q.y, q.w - px(52.0), q.h), t.ink, tr(t.name)); if i == index() { self.cv.ring(q, 8.0, road(), 2.0); } } }
        // The accent, for this theme alone.
        l.top(px(8.0)); let t = l.top(px(23.0)); self.cv.text(STRONG, t, ink(), tr("Accent colour")); self.lines(l, muted(), &fill!("For {a} only. Each theme remembers its own. Kaidō makes it light or deep enough to be read.", a = tr(now().name))); l.top(px(8.0));
        let (d, mut x) = (px(28.0), l.x); let own = accent(index()); let mut v: Vec<(Act, u32, bool)> = vec![(Act::Accent(None), ALL[index()].road, own.is_none())]; v.extend(ACCENTS.iter().map(|c| (Act::Accent(Some(c.1)), c.1, own == Some(c.1))));
        for (n, (a, c, on)) in v.into_iter().enumerate() { let b = R::new(x, l.y, d, d); let hot = self.hit(b, a); self.cv.round(b, 14.0, if on { road() } else if hot { muted() } else { line() }); self.cv.round(b.inset(px(2.0)), 13.0, panel()); self.cv.round(b.inset(px(if hot || on { 4.0 } else { 5.0 })), 11.0, c); x += d + px(if n == 0 { 16.0 } else { 7.0 }); if n == 0 { self.cv.fill(R::new(x - px(9.0), l.y + px(4.0), 1, d - px(8.0)), line()); } }
        let mine = own.filter(|c| !ACCENTS.iter().any(|a| a.1 == *c)); let s = tr("Your own …||button: choose a colour"); let w = self.cv.width(BODY, s) + px(if mine.is_some() { 48.0 } else { 26.0 }); x += px(6.0); if x + w > l.right() { x = l.x; l.top(d + px(6.0)); }
        let b = R::new(x, l.y - px(2.0), w, px(32.0)); let hot = self.hit(b, Act::OwnAccent); self.cv.boxed(b, 16.0, if mine.is_some() { chosen() } else if hot { hover() } else { panel() }, if mine.is_some() { road() } else { line() }, 1.0); let mut r = b; if let Some(c) = mine { let q = px(14.0); self.cv.round(R::new(b.x + px(12.0), b.y + (b.h - q) / 2, q, q), 7.0, c); r.lead(px(22.0)); } self.cv.text_c(BODY, r, if hot || mine.is_some() { ink() } else { muted() }, s); l.top(px(36.0));
        l.top(px(10.0)); self.cv.fill(R::new(l.x, l.y, l.w, 1), line()); l.top(px(11.0));
    }
    fn tongues(&mut self, l: &mut R) {
        let sc = self.cv.scale; let px = move |v: f32| (v * sc).round() as i32;
        let t = l.top(px(28.0)); self.cv.text(TITLE, t, ink(), tr("Language")); l.top(px(8.0)); let now = words::chosen(); let (ch, mut x) = (px(32.0), l.x);
        for (s, k) in std::iter::once((tr("Like Windows"), None)).chain(words::Lang::ALL.into_iter().map(|k| (k.name(), Some(k)))) { let w = self.cv.width(BODY, s) + px(26.0); if x + w > l.right() && x > l.x { x = l.x; l.top(ch + px(6.0)); } let b = R::new(x, l.y, w, ch); let on = now == k; let hot = self.hit(b, Act::Speak(k)); self.cv.boxed(b, 16.0, if on { chosen() } else if hot { hover() } else { panel() }, if on { road() } else { line() }, 1.0); self.cv.text_c(BODY, b, if on || hot { ink() } else { muted() }, s); x += w + px(6.0); }
        l.top(ch);
    }
    fn with_windows(&mut self, mut l: R) -> i32 {
        let sc = self.cv.scale; let px = move |v: f32| (v * sc).round() as i32; let on = self.placed;
        let k = crate::saveas::is_on(); let key = words::keys(crate::saveas::KEY); let s = if k { tr("Switch off") } else { tr("Switch on") }; let w = self.cv.width(BODY, s) + px(28.0); let y = l.y; let mut b = R::new(l.x, l.y, l.w - w - px(16.0), l.h);
        let t = b.top(px(28.0)); self.cv.text(TITLE, t, ink(), tr("Kaidō's folder in “Save as” windows")); let s2 = if k { fill!("On, while Kaidō is open: a bar under each “Save as” or “Open” window shows your open folders. A click on one or {key} goes there.", key = key) } else { tr("Off. It puts a bar with your open folders under each “Save as” or “Open” window. The window itself stays the one from Windows.").to_string() }; self.lines(&mut b, if k { road() } else { muted() }, &s2);
        self.button(R::new(l.right() - w, y + px(8.0), w, px(34.0)), s, Act::SaveKey, false, true); l.top((b.y - y).max(px(50.0)));
        l.top(px(16.0)); self.cv.fill(R::new(l.x, l.y - px(2.0), l.w, 1), line()); l.top(px(14.0));
        let t = l.top(px(28.0)); self.cv.text(TITLE, t, ink(), tr("Kaidō in Explorer's place"));
        if !crate::place::HERE && !on { self.lines(&mut l, muted(), tr("Not in this version. There is one with a gentler switch, to try out by itself.")); return l.y + px(18.0); }
        let t = l.top(px(26.0)); let d = px(9.0); self.cv.round(R::new(t.x, t.y + (t.h - d) / 2, d, d), 9.0, if on { road() } else { muted() }); self.cv.text(BODY, R::new(t.x + d + px(8.0), t.y, t.w - d - px(8.0), t.h), if on { road() } else { muted() }, if on { tr("On: folders open in Kaidō") } else { tr("Off: folders open in Explorer") });
        l.top(px(8.0)); let b = l.top(px(34.0)); let s = if on { tr("Switch off") } else { tr("Switch on") }; let w = self.cv.width(BODY, s) + px(28.0); self.button(R::new(b.x, b.y, w, b.h), s, Act::Place, !on, true); l.top(px(18.0)); self.cv.fill(R::new(l.x, l.y - px(8.0), l.w, 1), line());
        if on {
            use crate::early::{self, Is}; let k = early::is(); let s = if k == Is::Off { tr("Switch on") } else { tr("Switch off") }; let w = self.cv.width(BODY, s) + px(28.0); l.top(px(4.0)); let y = l.y; let mut b = R::new(l.x, l.y, l.w - w - px(16.0), l.h);
            let t = b.top(px(28.0)); self.cv.text(TITLE, t, ink(), tr("Start with Windows")); self.lines(&mut b, if k == Is::On { road() } else { muted() }, match k { Is::On => tr("On: Kaidō is ready beside the clock soon after you sign in."), Is::Off => tr("Off: after you sign in, folders open in Explorer until you open Kaidō once."), Is::Held => tr("Windows itself has it switched off. Under Apps, Startup in Windows' settings you can allow it.") });
            self.button(R::new(l.right() - w, y + px(8.0), w, px(34.0)), s, Act::Early, false, true); l.top((b.y - y).max(px(50.0))); l.top(px(16.0)); self.cv.fill(R::new(l.x, l.y - px(4.0), l.w, 1), line()); l.top(px(8.0));
        }
        for (a, b) in [(tr("What it does"), String::new()), (tr("Opens in Kaidō"), fill!("Folders that other programs open, folders on the desktop, {key} and the folder button on the taskbar. If Explorer opens a window, Kaidō shows its folder and closes that window.", key = words::keys("Win + E"))), (tr("Still opens in Explorer"), tr("Windows' own bin, the control panel, phones and zip files, and whatever you open while you hold Shift.").into()), (tr("When you close Kaidō"), tr("It waits beside the clock, so all this goes on working. A right click there ends it.").into()), (tr("If something goes wrong"), String::new()), (tr("Kaidō doesn't open"), tr("The folder opens in Explorer. The third time in two minutes, this switches itself off.").into()), (tr("Without Kaidō"), tr("“Back to Windows” beside the program puts it all back with Windows' own tools.").into())] {
            if b.is_empty() { let t = l.top(px(28.0)); self.cv.text(STRONG, t, ink(), a); continue; } let t = l.top(px(20.0)); self.cv.text(BODY, t, ink(), a); self.lines(&mut l, muted(), &b); l.top(px(4.0)); }
        l.y + px(18.0)
    }
    fn space_in(&mut self, mut r: R) {
        let sc = self.cv.scale; let px = move |v: f32| (v * sc).round() as i32; let Some(s) = &self.space else { return };
        if s.tree.is_none() { let l = &s.live; let t = held(l.files.load(Relaxed), l.folders.load(Relaxed), l.bytes.load(Relaxed)); self.room = (1, 0, R::default()); let direct = l.direct.load(Relaxed); if direct && l.files.load(Relaxed) == 0 { return self.empty(r, tr("Windows asks for permission …"), tr("Only administrators may read a drive directly. Kaidō's helper only reads, and ends with Kaidō.")); } return self.empty(r, if l.done.load(Acquire) { tr("This folder couldn't be read") } else if direct { tr("Reading the drive directly …") } else { tr("Counting …") }, &t); }
        let (n, pick, over, at) = (s.list.len(), s.pick, s.over, s.at); let mut l = r.lead((r.w * 2 / 5).clamp(px(230.0), px(460.0))); r.lead(px(2.0)); l.y += px(6.0); l.h -= px(12.0); let m = R::new(r.x, r.y + px(8.0), r.w - px(8.0), r.h - px(16.0));
        // on the left: what lies in here, the largest first
        // Counted before: what grew since then.
        if let Some((time, grew)) = self.space.as_ref().and_then(|s| Some((s.past.as_ref()?.time, s.grew))) { let mut c = R::new(l.x + px(8.0), l.y, l.w - px(24.0), l.h); let y = c.y; self.chips(&mut c, vec![(tr("Largest first").into(), Act::Grew(false), !grew), (tr("What grew most").into(), Act::Grew(true), grew)]); let e = c.top(px(22.0)); self.cv.text(CAPTION, R::new(e.x + px(4.0), e.y + px(3.0), e.w, e.h), muted(), &fill!("Compared with: {a}", a = list::day(list::from_unix(time), self.now))); l.top(c.y - y + px(4.0)); }
        let row = px(44.0); let fit = l.h / row; let from = self.groove(l, fit, n as i32); if n == 0 { self.empty(l, tr("This folder is empty"), ""); } let old = self.cv.clip(l);
        for k in 0..=fit { let i = (from + k) as usize; if i >= n { break; } let Some((bit, name, size, all, files)) = self.space.as_ref().and_then(|s| { let t = s.tree.as_ref()?; let b = s.list[i]; Some((b, t.name(b), t.size(b), t.v[at as usize].size.max(1), if let Bit::Dir(d) = b { t.v[d as usize].files as u64 } else { 0 })) }) else { break };
            let b = R::new(l.x + px(6.0), l.y + k * row, l.w - px(20.0), row - px(2.0)); let hot = self.hit(b, Act::Spot(i)); let on = pick == Some(bit); if on || hot { self.cv.round(b, 6.0, if on { chosen() } else { hover() }); }
            let c = if let Bit::File(..) = bit { tone(list::kind_of(&name.to_lowercase())) } else if let Bit::Dir(_) = bit { tone(Sort::Folder) } else { muted() }; let q = px(17.0); let low = name.to_lowercase(); let e = R::new(b.x + px(8.0), b.y + px(5.0), q, q); match bit { Bit::Dir(_) => self.mark(Sort::Folder, e.x, e.y, q, c), Bit::File(..) => self.emblem(&low, None, list::kind_of(&low), e, c, false), _ => self.mark(Sort::Other, e.x, e.y, q, c) }
            let t = R::new(b.x + px(34.0), b.y + px(2.0), b.w - px(44.0), px(22.0)); let what = list::size(size); let w = self.cv.width(STRONG, &what); self.cv.text(BODY, R::new(t.x, t.y, t.w - w - px(10.0), t.h), ink(), &name); self.cv.text_r(STRONG, t, ink(), &what);
            let share = (size as f64 / all as f64).min(1.0); let more = self.space.as_ref().and_then(|s| Some(s.past.as_ref()?.more(s.tree.as_ref()?, bit))).filter(|m| m.unsigned_abs() >= crate::grown::SHOWN).map(|m| (format!("{}{}", if m < 0 { '−' } else { '+' }, list::size(m.unsigned_abs())), m > 0)); let p = { let p = fill!("{n} %||share", n = words::tenth(share * 100.0)); if files > 0 { words::list(&[&list::files(files), &p]) } else { p } }; let mut pw = self.cv.width(CAPTION, &p); if let Some((s, up)) = more { let w = self.cv.width(CAP_STRONG, &s); self.cv.text_r(CAP_STRONG, R::new(t.x, b.y + px(23.0), t.w - pw - px(9.0), px(18.0)), if up { road() } else { muted() }, &s); pw += w + px(9.0); } let g = R::new(t.x, b.y + px(30.0), (t.w - pw - px(12.0)).max(px(20.0)), px(5.0)); self.cv.round(g, 2.5, line()); let w = (g.w as f64 * share) as i32; if w > 0 { self.cv.round(R::new(g.x, g.y, w.max(px(3.0)), g.h), 2.5, c); } self.cv.text_r(CAPTION, R::new(t.x, b.y + px(23.0), t.w, px(18.0)), muted(), &p);
        }
        self.cv.unclip(old); self.map_in(m, at);
        // what the mouse is on, and what is chosen
        let find = |s: &crate::app::Space, b: Bit| s.map.iter().rposition(|x| x.bit == b); let marks: Vec<(usize, u32)> = self.space.as_ref().map_or(vec![], |s| pick.and_then(|b| find(s, b)).map(|i| (i, 0xffffff)).into_iter().chain(over.map(|i| (i, 0xd6f7ec))).collect());
        for (i, c) in marks { if let Some(b) = self.space.as_ref().and_then(|s| s.map.get(i).copied()) { let (x, y) = (b.x.round() as i32, b.y.round() as i32); let q = R::new(x, y, ((b.x + b.w).round() as i32 - x).max(px(3.0)), ((b.y + b.h).round() as i32 - y).max(px(3.0))); let e = px(2.0).max(1); for z in [R::new(q.x, q.y, q.w, e), R::new(q.x, q.bottom() - e, q.w, e), R::new(q.x, q.y, e, q.h), R::new(q.right() - e, q.y, e, q.h)] { self.cv.fill(z, c); } } }
        let c = self.cv.clip; self.hits.push((m.and(c), Act::Map));
    }
    /// The map. It is drawn once and kept as a picture, until the folder or the size changes.
    fn map_in(&mut self, m: R, at: u32) {
        if m.w < 8 || m.h < 8 { return; } let sc = self.cv.scale; let px = move |v: f32| (v * sc).round() as i32;
        if self.space.as_ref().is_some_and(|s| s.made == Some((at, m))) { let s = self.space.take().unwrap(); self.cv.picture(m.x, m.y, m.w, m.h, &s.image); self.space = Some(s); return; }
        let Some(mut s) = self.space.take() else { return }; let old = self.cv.clip(m); self.cv.fill(m, bg());
        if let Some(t) = &s.tree {
            s.map = t.map(at, (m.x as f32, m.y as f32, m.w as f32, m.h as f32), sc);
            for b in &s.map { let (x, y) = (b.x.round() as i32, b.y.round() as i32); let q = R::new(x, y, (b.x + b.w).round() as i32 - x, (b.y + b.h).round() as i32 - y); if q.w <= 0 || q.h <= 0 { continue; }
                if b.frame { self.cv.fill(q, 0x26343f); if q.h > px(44.0) && q.w > px(60.0) { self.cv.text(CAPTION, R::new(q.x + px(5.0), q.y, q.w - px(8.0), px(17.0)), 0xc7d6e4, &format!("{}  {}", t.name(b.bit), list::size(t.size(b.bit)))); } continue; }
                // Lighter at the top, darker at the bottom: the blocks stand apart without lines.
                let c = blend(match b.bit { Bit::Rest(_) => 0x55677a, Bit::Dir(_) => blend(0x20303a, shade(Sort::Folder), 105), _ => shade(b.sort) }, 0x101820, 205); let e = if q.w > 3 && q.h > 3 { 1 } else { 0 }; let (h, w) = (q.h - e, q.w - e);
                let step = (h / 24).max(1); let mut k = 0; while k < h { let z = step.min(h - k); self.cv.fill(R::new(q.x, q.y + k, w, z), blend(0x0c1218, c, (k * 105 / h.max(1)) as u32)); k += z; }
                if let Bit::File(..) = b.bit { if q.w > px(70.0) && q.h > px(34.0) { let r = R::new(q.x + px(6.0), q.y + px(3.0), q.w - px(10.0), px(17.0)); self.cv.text(CAP_STRONG, r, 0x0c1218, &t.name(b.bit)); self.cv.text(CAPTION, R::new(r.x, r.bottom() - px(2.0), r.w, r.h), 0x0c1218, &list::size(t.size(b.bit))); } }
            }
        }
        let (g, p) = self.cv.grab(m); s.image = p.into_iter().map(|c| c | 0xff00_0000).collect(); s.made = (g == m).then_some((at, m)); self.cv.unclip(old); self.space = Some(s);
    }
    /// The quick look: a picture as large as the window allows, the beginning of a text, or what there is to say about it.
    fn look_in(&mut self) {
        let sc = self.cv.scale; let px = move |v: f32| (v * sc).round() as i32; let Some(id) = self.shown.get(self.at).copied().filter(|i| self.sel.contains(i)) else { self.look = None; return }; if self.page != Page::Folder { self.look = None; return; }
        let full = self.cv.full(); let b = R::new(full.w / 14, full.h / 14, full.w - full.w / 7, full.h - full.h / 7); let mut r = R::new(b.x + px(22.0), b.y + px(14.0), b.w - px(44.0), b.h - px(28.0)); let head = r.top(px(44.0));
        let (d, now) = (&self.rows[id as usize], self.now); let (name, dir) = (last(&d.name).to_string(), d.dir()); let (sort, kind) = list::kind(d);
        let facts = [Some(kind), (!dir).then(|| list::size(d.size)), Some(list::day(d.time, now))].into_iter().flatten().collect::<Vec<_>>(); let facts = words::list(&facts.iter().map(|s| s.as_str()).collect::<Vec<_>>());
        self.cv.tint(full, 0x05080c, 130); self.hits.clear(); if let Some(t) = &mut self.cv.told { t.clear(); } self.hits.push((full, Act::Shut)); self.hits.push((b, Act::Nothing)); self.cv.pane(b, 12.0, above(), edge(), through());
        let fw = self.cv.width(BODY, &facts).min(head.w / 2); self.cv.text(TITLE, R::new(head.x, head.y, head.w - fw - px(16.0), px(30.0)), ink(), &name); self.cv.text_r(BODY, R::new(head.x, head.y, head.w, px(30.0)), muted(), &facts);
        let mut l = self.look.take().unwrap(); let says = self.insides(&mut l, r, id, R::new(b.x, b.bottom() - px(22.0), b.w - px(16.0), px(20.0))); self.look = Some(l); let Some(words) = says else { return };
        let s = px(96.0); let (x, y) = (r.x + (r.w - s) / 2, r.y + (r.h - s) / 2 - px(24.0)); let own = if dir { None } else { self.own_of(self.at, s) }; self.emblem(&name.to_lowercase(), own, sort, R::new(x, y, s, s), tone(sort), false); self.cv.text_c(BODY, R::new(r.x, y + s + px(14.0), r.w, px(24.0)), muted(), &words);
    }
    fn props_in(&mut self) {
        let sc = self.cv.scale; let px = move |v: f32| (v * sc).round() as i32; let full = self.cv.full(); let Some(p) = &self.props else { return };
        let (title, place, mut rows) = (p.title.clone(), p.place.clone(), p.rows.clone()); let mut sum = vec![];
        if let Some(l) = &p.live { let done = l.done.load(Acquire); let n = |a: &std::sync::atomic::AtomicU64| a.load(Relaxed); let (f, b) = (n(&l.files) + p.add.0, n(&l.bytes) + p.add.1);
            sum.push((tr("Size||in Properties"), exact(b))); sum.push((tr("Holds||in Properties"), { let h = fill!("{files} {folders}||3 files / in 2 folders", files = list::files(f), folders = count!("in {n} folders", n(&l.folders))); if done { h } else { words::list(&[&h, tr("still counting")]) } })); if p.add.0 == 0 { sum.push((tr("On the drive||in Properties"), list::size(n(&l.disk)))); }
            if n(&l.links) > 0 { sum.push((tr("Links||in Properties"), fill!("{n}, not counted along", n = list::number(n(&l.links))))); } if n(&l.torn) > 0 { sum.push((tr("Damaged||in Properties"), count!("{n} folders, not counted along", n(&l.torn)))); } if n(&l.shut) > 0 { sum.push((tr("Not counted||in Properties"), count!("{n} folders that Windows doesn't let you see", n(&l.shut)))); } if done { sum.push((tr("Counted in||in Properties, how long it took"), took(l))); }
        } else { sum.push((tr("Size||in Properties"), exact(p.add.1))); if p.add.0 > 1 { sum.push((tr("Holds||in Properties"), list::files(p.add.0))); } }
        let at = rows.len().min(1); rows.splice(at..at, sum); self.cv.tint(full, 0x05080c, 110); self.hits.clear(); if let Some(t) = &mut self.cv.told { t.clear(); } self.hits.push((full, Act::Shut));
        let w = px(560.0).min(full.w - px(40.0)); let iw = w - px(48.0); let lw = (rows.iter().map(|r| self.cv.width(BODY, r.0)).max().unwrap_or(0) + px(16.0)).clamp(px(110.0), iw / 2); let hs: Vec<i32> = rows.iter().map(|r| self.cv.words_h(BODY, iw - lw, 20.0, &r.1).clamp(px(20.0), px(80.0)) + px(8.0)).collect(); let h = px(24.0 + 30.0 + 14.0 + 16.0 + 36.0 + 24.0) + hs.iter().sum::<i32>();
        let b = R::new((full.w - w) / 2, ((full.h - h) / 2).max(0), w, h); self.hits.push((b, Act::Nothing)); self.cv.pane(b, 12.0, above(), edge(), through()); let (x, mut y) = (b.x + px(24.0), b.y + px(24.0)); self.cv.text(TITLE, R::new(x, y, iw, px(30.0)), ink(), &title); y += px(44.0);
        for ((k, v), h) in rows.iter().zip(&hs) { self.cv.text(BODY, R::new(x, y, lw, px(20.0)), muted(), k); let old = self.cv.clip(R::new(x + lw, y, iw - lw, *h)); self.cv.words(BODY, R::new(x + lw, y, iw - lw, *h), ink(), 20.0, v); self.cv.unclip(old); y += h; }
        let by = b.bottom() - px(24.0 + 36.0); let cw = self.cv.width(BODY, tr("Close")) + px(36.0); self.button(R::new(b.right() - px(24.0) - cw, by, cw, px(36.0)), tr("Close"), Act::Shut, true, true); if let Some(p) = place { let s = tr("What takes up the space"); let w = self.cv.width(BODY, s) + px(32.0); self.button(R::new(b.right() - px(32.0) - cw - w, by, w, px(36.0)), s, Act::Space(p), false, true); }
    }
    fn foot(&mut self, r: R) {
        let sc = self.cv.scale; let px = move |v: f32| (v * sc).round() as i32; let mut r = R::new(r.x + px(16.0), r.y + px(8.0), r.w - px(28.0), r.h - px(16.0)); let bh = px(34.0); let by = r.y + (r.h - bh) / 2;
        // Another program's window waits for a folder: only that counts now.
        if self.choosing.is_some() && self.page == Page::Folder { let mut n = crate::app::last(&self.choice()).to_string(); if n.chars().count() > 24 { n = n.chars().take(23).collect::<String>() + "…"; }
            for (s, a, main) in [(fill!("Use “{a}”||a folder, for the “Save as” window of another program", a = n), Act::Give, true), (tr("Cancel").to_string(), Act::NoGive, false)] { let w = self.cv.width(BODY, &s) + px(28.0); self.button(R::new(r.right() - w, by, w, bh), &s, a, main, true); r.w -= w + px(8.0); }
            r.w -= px(8.0); let s = tr("Go to the folder you want for the other window."); let h = self.cv.words_h(BODY, r.w, 18.0, s); self.cv.words(BODY, R::new(r.x, r.y + ((r.h - h) / 2).max(0), r.w, r.h), road(), 18.0, s); return; }
        // From the right: what can be undone, and deleting.
        if let Some(mut s) = self.undo_words() { if s.chars().count() > 34 { s = s.chars().take(33).collect::<String>() + "…"; } let w = self.cv.width(BODY, &s) + px(28.0); if w < r.w / 2 { self.button(R::new(r.right() - w, by, w, bh), &s, Act::Undo, false, true); r.w -= w + px(8.0); } }
        if self.can_paste() { let s = self.cut_words(); let w = self.cv.width(BODY, &s) + px(28.0); if w < r.w * 2 / 3 { self.button(R::new(r.right() - w, by, w, bh), &s, Act::Paste, self.lefts.is_empty(), true); r.w -= w + px(8.0); } }
        if self.page == Page::Folder && !self.sel.is_empty() { let w = self.cv.width(BODY, tr("Delete")) + px(28.0); self.button(R::new(r.right() - w, by, w, bh), tr("Delete"), Act::Delete, false, true); r.w -= w + px(8.0); }
        if let Some(a) = &self.aimed { let (s, c) = (a.words.clone(), if a.effect == 0 { muted() } else { road() }); self.cv.text(STRONG, r, c, &s); return; }
        // What can't be undone comes before everything else, with its Stop.
        let f = self.work.burning.lock().unwrap().clone(); if let Some(f) = f {
            // A copy that runs as well keeps the left half, with its own buttons.
            let (mut r, whole, both) = (r, &mut r, self.work.courier.busy()); if both { let half = r.w / 2; r.x += half + px(12.0); r.w -= half + px(12.0); whole.w = half - px(12.0); }
            let stop = self.cv.width(BODY, tr("Stop")) + px(28.0); self.button(R::new(r.right() - stop, by, stop, bh), tr("Stop"), Act::Quench, false, true); r.w -= stop + px(16.0); let n = f.t.files.load(Relaxed);
            let s = match f.all { Some((a, _)) => count!("{a} of {n} files", a, a = list::number(n.min(a))), None => list::files(n) }; self.cv.text(BODY, R::new(r.x, r.y, r.w, px(24.0)), ink(), &fill!("Deleting for good: {files}", files = s));
            let mut g = R::new(r.x, r.y + px(29.0), r.w, px(5.0)); self.cv.round(g, 2.5, line()); if let Some((a, _)) = f.all { g.w = (g.w as f64 * n as f64 / a.max(1) as f64).min(g.w as f64) as i32; if g.w > 0 { self.cv.round(g, 2.5, road()); } } if !both { return; }
        }
        if let Some(h) = self.work.courier.haul() {
            let stop = self.cv.width(BODY, tr("Stop")) + px(28.0); self.button(R::new(r.right() - stop, by, stop, bh), tr("Stop"), Act::Halt, false, true); r.w -= stop + px(8.0); let on = h.paused.load(Relaxed);
            let w = self.cv.width(BODY, tr("Go on")).max(self.cv.width(BODY, tr("Pause"))) + px(28.0); self.button(R::new(r.right() - w, by, w, bh), if on { tr("Go on") } else { tr("Pause") }, Act::Hold, false, true); r.w -= w + px(16.0);
            let (mut s, part) = h.words(); let n = self.work.courier.waiting(); if n > 0 { s += &if matches!(words::lang(), words::Lang::Zh | words::Lang::Ja) { format!("。{}", count!("{n} more after this", n)) } else { format!(". {}", count!("{n} more after this", n)) }; }
            let mut g = R::new(r.x, r.y + px(29.0), r.w, px(5.0)); self.cv.text(BODY, R::new(r.x, r.y, r.w, px(24.0)), ink(), &s); self.cv.round(g, 2.5, line()); g.w = (g.w as f64 * part) as i32; if g.w > 0 { self.cv.round(g, 2.5, road()); } return;
        }
        let f = self.work.freeing.lock().unwrap().clone(); let paused = self.work.paused.load(Relaxed);
        if f.is_some() || paused {
            let w = self.cv.width(BODY, tr("Go on")).max(self.cv.width(BODY, tr("Pause"))) + px(28.0); self.button(R::new(r.right() - w, by, w, bh), if paused { tr("Go on") } else { tr("Pause") }, Act::Pause, false, true); r.w -= w + px(16.0);
            let (l, mut g) = (R::new(r.x, r.y, r.w, px(24.0)), R::new(r.x, r.y + px(29.0), r.w, px(5.0)));
            let Some(f) = f else { self.cv.text(BODY, l, ink(), tr("Freeing space is paused.")); return };
            let (n, b) = (f.t.files.load(Relaxed), f.t.bytes.load(Relaxed));
            self.cv.text(BODY, l, ink(), &match f.all { Some((a, z)) => fill!("{b} of {z} is free, {files} gone||so many of so many files", b = list::size(b), z = list::size(z), files = count!("{a} of {n} files", a, a = list::number(n))), None => fill!("Freeing space: {files}, {b} so far", files = list::files(n), b = list::size(b)) });
            self.cv.round(g, 2.5, line()); if let Some((a, _)) = f.all { g.w = (g.w as f64 * n as f64 / a.max(1) as f64).min(g.w as f64) as i32; if g.w > 0 { self.cv.round(g, 2.5, road()); } }
            // What was just said waits: this is what counts now.
            return;
        }
        if self.slow() { self.cv.text(BODY, r, ink(), tr("Still working on it: Windows is slow to let go of something.")); return; }
        if let Some((s, t, _)) = self.said.clone() { let c = match t { Tone::Plain => ink(), Tone::Good => road(), Tone::Bad => bad() };
            // It may be about just that, "press Go on". Then the button is there as well.
            if t == Tone::Bad && self.page == Page::Folder && !self.lefts.is_empty() && !self.work.courier.busy() { let a = tr("Go on"); let w = self.cv.width(BODY, a) + px(28.0); self.button(R::new(r.right() - w, by, w, bh), a, Act::GoOn, true, true); r.w -= w + px(16.0); }
            if self.cv.width(BODY, &s) <= r.w { self.cv.text(BODY, r, c, &s); } else { let h = self.cv.words_h(CAPTION, r.w, 17.0, &s); self.cv.words(CAPTION, R::new(r.x, r.y + ((r.h - h) / 2).max(0), r.w, r.h), c, 17.0, &s); } return; }
        if let (Page::Folder, Some(l)) = (self.page, self.lefts.first()) {
            let (a, b) = (tr("Go on"), tr("Forget it")); let s = l.words();
            let w = self.cv.width(BODY, b) + px(28.0); self.button(R::new(r.right() - w, by, w, bh), b, Act::LetGo, false, true); r.w -= w + px(8.0); let w = self.cv.width(BODY, a) + px(28.0); self.button(R::new(r.right() - w, by, w, bh), a, Act::GoOn, true, true); r.w -= w + px(16.0);
            let h = self.cv.words_h(BODY, r.w, 18.0, &s); self.cv.words(BODY, R::new(r.x, r.y + ((r.h - h) / 2).max(0), r.w, r.h), ink(), 18.0, &s); return;
        }
        if self.page == Page::Twins { if self.twins.as_ref().is_some_and(|t| t.on.0 > 0) { let w = self.cv.width(BODY, tr("Delete")) + px(28.0); self.button(R::new(r.right() - w, by, w, bh), tr("Delete"), Act::Delete, true, true); r.w -= w + px(8.0); } if self.twins.as_ref().is_some_and(|t| self.twin(t.at).is_some()) { let s = tr("Go to its folder"); let w = self.cv.width(BODY, s) + px(28.0); self.button(R::new(r.right() - w, by, w, bh), s, Act::Where, false, true); r.w -= w + px(12.0); } let s = self.twins_words(); let h = self.cv.words_h(BODY, r.w, 18.0, &s); self.cv.words(BODY, R::new(r.x, r.y + ((r.h - h) / 2).max(0), r.w, r.h), muted(), 18.0, &s); return; }
        if self.page == Page::Space && self.can_direct() { let s = tr("Count faster"); let w = self.cv.width(BODY, s) + px(28.0); let main = self.space.as_ref().is_some_and(|s| s.tree.is_none()); self.button(R::new(r.right() - w, by, w, bh), s, Act::Direct, main, true); r.w -= w + px(12.0); if main { self.cv.words(BODY, R::new(r.x, r.y + px(1.0), r.w, r.h), muted(), 18.0, tr("“Count faster” reads the drive's own table instead: every file, in seconds. Windows asks for permission first.")); return; } }
        if self.page == Page::Space { let Some(s) = &self.space else { return }; let Some(t) = &s.tree else { return }; let sure = s.pick.is_some(); let b = s.over.and_then(|i| s.map.get(i)).map(|b| b.bit).or(s.pick);
            let words = match b { Some(b) => { let w = if let Bit::Rest(_) = b { fill!("Many small ones in {p}", p = self.spot_path(b).unwrap_or_default()) } else { format!("{}: {}", list::size(t.size(b)), self.spot_path(b).unwrap_or_default()) }; w } None => { let l = &s.live; let shut = l.shut.load(Relaxed); let s = words::ended(&fill!("{what}, counted in {t}", what = held(t.v[0].files as u64, t.v[0].dirs as u64, t.v[0].size), t = took(l))); let s = if shut == 0 { s } else { words::sentences(&[&s, &if l.direct.load(Relaxed) { count!("{n} entries in the drive's table couldn't be read.", shut) } else { count!("{n} folders couldn't be read.", shut) }]) }; let torn = l.torn.load(Relaxed); if torn == 0 { s } else { words::sentences(&[&s, &count!("{n} folders are damaged on the drive, so what is in them isn't counted.", torn)]) } } };
            if sure { let s = tr("Go to its folder"); let w = self.cv.width(BODY, s) + px(28.0); self.button(R::new(r.right() - w, by, w, bh), s, Act::Where, true, true); r.w -= w + px(12.0); } let h = self.cv.words_h(BODY, r.w, 18.0, &words); self.cv.words(BODY, R::new(r.x, r.y + ((r.h - h) / 2).max(0), r.w, r.h), if b.is_some() { ink() } else { muted() }, 18.0, &words); return; }
        if self.page == Page::Find { let Some(f) = &self.hunt else { return }; let on = f.picked; let s = match &f.got { Some(g) if !(g.ask.words.trim().is_empty() && g.ask.kinds == Kinds::All) => { let t = g.took.as_secs_f64() * 1000.0; fill!("{f} found among {a} names, in {t}", f = list::number(g.v.len() as u64), a = list::number(g.all as u64), t = if t < 1.0 { fill!("{t} ms", t = "< 1") } else if t < 1000.0 { fill!("{t} ms", t = format!("{t:.0}")) } else { fill!("{t} seconds||how long it took", t = words::tenth(t / 1000.0)) }) } _ => String::new() }; if on { let s = tr("Go to its folder"); let w = self.cv.width(BODY, s) + px(28.0); self.button(R::new(r.right() - w, by, w, bh), s, Act::Where, true, true); r.w -= w + px(12.0); } self.cv.text(BODY, r, muted(), &s); return; }
        if self.page != Page::Folder { return; }
        if !self.ask.trim().is_empty() { let s = tr("On all drives"); let w = self.cv.width(BODY, s) + px(28.0); if w < r.w / 3 { self.button(R::new(r.right() - w, by, w, bh), s, Act::Find(None), false, true); r.w -= w + px(8.0); } }
        if !self.ask.trim().is_empty() && self.deep.is_none() { let s = tr("Look in all folders below"); let w = self.cv.width(BODY, s) + px(28.0); self.button(R::new(r.right() - w, by, w, bh), s, Act::Deep, self.shown.is_empty(), true); r.w -= w + px(8.0); }
        let (n, all) = (self.shown.len(), self.rows.len()); let s = if let Some(d) = &self.deep { let (f, a) = d.count(); let mut v = vec![fill!("{f} found among {a} names below", f = list::number(f as u64), a = list::number(a as u64))]; if f > n { v.push(count!("the first {n} are shown", n)); } if !d.done() { v.push(tr("still looking").into()); } if d.torn() > 0 { v.push(count!("{n} folders are damaged and couldn't be read", d.torn())); } if d.done() && d.full() { v.push(tr("there are more than Kaidō can remember").into()); } words::list(&v.iter().map(|s| s.as_str()).collect::<Vec<_>>()) } else if n == all { list::things(n as u64) } else { count!("{a} of {n} things", all, a = list::number(n as u64)) }; let mut s = vec![s];
        if !self.sel.is_empty() { let v = self.chosen_sum().1; s.push(count!("{n} chosen", self.sel.len())); if v > 0 { s.push(list::size(v)); } }
        let torn = self.torn && self.deep.is_none(); if torn { s.push(tr("the rest of this folder is damaged and can't be read").into()); }
        let s = words::list(&s.iter().map(|s| s.as_str()).collect::<Vec<_>>());
        self.cv.text(BODY, r, if torn { bad() } else { muted() }, &s);
    }
    fn asks(&mut self) {
        let sc = self.cv.scale; let px = move |v: f32| (v * sc).round() as i32; let full = self.cv.full(); self.cv.tint(full, 0x05080c, 150); self.hits.clear(); if let Some(t) = &mut self.cv.told { t.clear(); } self.hits.push((full, Act::Nothing));
        let Some(q) = &self.question else { return }; let yes = q.yes;
        let (keep, third) = match &q.about { About::Clash(_) => (tr("Leave them out"), tr("Cancel")), About::Join(_) => (tr("Leave both"), ""), About::Close => (tr("Not yet"), ""), About::Twins { .. } => (tr("Keep them"), ""), _ => (tr("Keep it"), "") };
        let (title, path, facts, warn, go) = match &q.about {
            About::Clash(c) => { let one = c.n == 1; (if one { fill!("“{a}” is there already", a = c.first) } else { count!("{n} files are there already", c.n) }, c.to.clone(), if one { tr("Nothing is ever replaced. With “Keep both” the new one gets a number.").to_string() } else { fill!("“{a}” and others. Nothing is ever replaced. With “Keep both” the new ones get a number.", a = c.first) }, if c.gone { tr("What you leave out stays where it is now.").into() } else { tr("What you leave out isn't copied.").into() }, tr("Keep both")) }
            About::Join(m) => { let (old, new) = (&m.v[0].0.name, &m.v[0].1); (fill!("There is a folder “{a}” already", a = new), join(&m.to, new), fill!("Put both together? What is in “{a}” goes into it.", a = old), tr("Nothing is ever replaced. Files with the same name get a number.").into(), tr("Put together")) }
            About::Close if !self.work.courier.busy() => (tr("Kaidō is still deleting something").into(), self.leaving.iter().find(|l| l.burn).map_or(String::new(), |l| l.from.clone()), self.work.burning.lock().unwrap().as_ref().map_or(String::new(), |f| list::files(f.t.files.load(Relaxed))), tr("If you close it now, the rest stays where it is.").into(), tr("Close")),
            About::Close => { let h = self.work.courier.haul(); (if h.as_ref().is_some_and(|h| h.gone) { tr("Kaidō is still moving something").into() } else { tr("Kaidō is still copying something").into() }, h.as_ref().map_or(String::new(), |h| h.to.clone()), h.map_or(String::new(), |h| h.words().0), { let a = tr("If you close it now, you can go on the next time you open it."); let burns = self.leaving.iter().any(|l| l.burn); let a = if self.work.courier.haul().is_some_and(|h| h.sheds()) { tr("If you close it now, the rest stays where it is.") } else { a }; let s = match self.work.courier.waiting() { 0 if burns => a.to_string(), 0 => words::sentences(&[a, tr("Nothing is lost.")]), n => words::sentences(&[a, &count!("{n} more that are waiting have not begun yet and won't be done.", n)]) }; if burns { words::sentences(&[&s, tr("Something is being deleted for good as well. What isn't gone yet then stays where it is.")]) } else { s } }, tr("Close")) }
            About::Delete { from, items, good, card, t, done, .. } => {
                let one = items.len() == 1; let p = if one { join(from, &items[0].name) } else { from.clone() }; let ready = done.load(Acquire);
                let (f, d, b, l) = (t.files.load(Relaxed), t.folders.load(Relaxed), t.bytes.load(Relaxed), t.links.load(Relaxed));
                let mut s = held(f, d + items.iter().filter(|i| i.dir).count() as u64, b); if !ready { s = fill!("Counting: {what}", what = s); }
                if l > 0 { s = words::sentences(&[&words::ended(&s), &count!("{n} links: only the links go, not what they lead to.", l)]); }
                (if *good { fill!("Delete {what} for good?", what = names(items)) } else { fill!("Delete {what}?", what = names(items)) }, p, s, if card.is_some_and(|c| c.bare) { tr("A drive like this can't have a bin, so this can't be undone.").to_string() } else if *good { tr("This can't be undone.").to_string() } else { tr("It goes into Kaidō's bin and can be put back. The space is free once you empty the bin.").into() }, if *good { tr("Delete for good") } else { tr("Delete") })
            }
            About::Twins { n, bytes, top } => (count!("Delete {n} duplicates?", *n), top.clone(), words::list(&[&list::files(*n as u64), &list::size(*bytes)]), tr("One of each stays where it is. The others go into Kaidō's bin and can be put back. The space is free once you empty the bin.").into(), tr("Delete")),
            About::Give(v) => { let s = v.iter().filter_map(|b| b.sum).fold((0, 0), |a, b| (a.0 + b.0, a.1 + b.1)); let sure = v.iter().all(|b| b.sum.is_some());
                (if v.len() == 1 { fill!("Delete {what} for good?", what = names(&v[0].items)) } else { tr("Empty the bin?").into() }, if v.len() == 1 { fill!("It was in {p}", p = v[0].from) } else { count!("{n} deletions", v.len()) }, if sure { words::list(&[&list::files(s.0), &list::size(s.1)]) } else { tr("Not all of it is counted yet").into() }, tr("This can't be undone.").into(), tr("Delete for good")) }
        }; let grave = matches!(&q.about, About::Give(_) | About::Delete { good: true, .. });
        let drive = if matches!(&q.about, About::Delete { .. }) { fill!("On drive {d}", d = &path[..2]) } else { String::new() };
        let w = px(560.0).min(full.w - px(40.0)); let iw = w - px(48.0); let ph = self.cv.words_h(BODY, iw - px(24.0), 20.0, &path).min(px(100.0)); let wh = self.cv.words_h(BODY, iw, 20.0, &warn); let fh = self.cv.words_h(BODY, iw, 20.0, &facts);
        let h = px(24.0 + 30.0 + 12.0) + ph + px(20.0) + if drive.is_empty() { 0 } else { px(24.0) } + px(12.0) + fh + px(8.0) + wh + px(24.0 + 36.0 + 24.0);
        let b = R::new((full.w - w) / 2, ((full.h - h) / 2).max(0), w, h); self.cv.pane(b, 12.0, above(), edge(), through());
        let (x, mut y) = (b.x + px(24.0), b.y + px(24.0)); self.cv.text(TITLE, R::new(x, y, iw, px(30.0)), ink(), &title); y += px(42.0);
        let pb = R::new(x, y, iw, ph + px(20.0) + if drive.is_empty() { 0 } else { px(24.0) }); self.cv.boxed(pb, 8.0, bg(), line(), 1.0); let mut py = pb.y + px(10.0);
        if !drive.is_empty() { self.cv.text(STRONG, R::new(x + px(12.0), py, iw - px(24.0), px(22.0)), road(), &drive); py += px(24.0); }
        let old = self.cv.clip(pb); self.cv.words(BODY, R::new(x + px(12.0), py, iw - px(24.0), ph), ink(), 20.0, &path); self.cv.unclip(old); y = pb.bottom() + px(12.0);
        self.cv.words(BODY, R::new(x, y, iw, fh), ink(), 20.0, &facts); y += fh + px(8.0); self.cv.words(BODY, R::new(x, y, iw, wh), if grave { bad() } else { muted() }, 20.0, &warn);
        let by = b.bottom() - px(24.0 + 36.0); let (wy, wn) = (self.cv.width(BODY, go) + px(36.0), self.cv.width(BODY, keep) + px(36.0));
        let (ny, nn) = (R::new(b.right() - px(24.0) - wy, by, wy, px(36.0)), R::new(b.right() - px(24.0) - wy - px(8.0) - wn, by, wn, px(36.0)));
        self.button(ny, go, Act::Yes, yes, true); self.button(nn, keep, Act::No, !yes, true);
        if !third.is_empty() { let w = self.cv.width(BODY, third) + px(36.0); self.button(R::new(x, by, w, px(36.0)), third, Act::Cancel, false, true); }
    }
}
fn lower(s: &str) -> String { let mut c = s.chars(); c.next().map_or(String::new(), |f| f.to_lowercase().collect::<String>() + c.as_str()) }
/// Numbers on the right of their column stay a little away from the next one.
pub const PIN_GAP: f32 = 12.0;
pub fn tone_dim(s: Sort) -> u32 { blend(tone(s), panel(), 130) }
pub fn tone(s: Sort) -> u32 { match s { Sort::Other => muted(), s => sign(which(s)) } }
/// What the slider itself is painted with.
fn now_colour() -> u32 { more(Hue::Folder) }
fn which(s: Sort) -> Hue { match s { Sort::Folder => Hue::Folder, Sort::Picture => Hue::Picture, Sort::Film => Hue::Film, Sort::Sound => Hue::Sound, Sort::Code => Hue::Code, Sort::Making => Hue::Making, Sort::Packed => Hue::Packed, Sort::Program => Hue::Program, Sort::Text | Sort::Other => Hue::Text } }
pub fn sign_of(s: Sort) -> &'static str { match s { Sort::Folder => path::FOLDER, Sort::Picture => path::PICTURE, Sort::Film => path::FILM, Sort::Sound => path::SOUND, Sort::Code => path::SOURCE, Sort::Making => path::CUBE, Sort::Packed => path::BOX, Sort::Program => path::WINDOW, Sort::Text => path::NOTE, Sort::Other => path::SHEET } }
/// The map's blocks always have dark words on them, so on light themes they are paler than the signs.
fn shade(s: Sort) -> u32 { let c = more(which(s)); if now().dark { c } else { blend(0xffffff, c, 120) } }
/// How long a count took, in words.
fn took(l: &crate::space::Live) -> String { let t = l.took.load(Relaxed); if t < 10 { tr("under 0.01 seconds").into() } else { fill!("{t} seconds||how long it took", t = words::hundredth(t as f64 / 1000.0)) } }
/// 3 files in 2 folders, 12 MB.
fn held(f: u64, d: u64, b: u64) -> String { words::list(&[&fill!("{files} {folders}||3 files / in 2 folders", files = list::files(f), folders = count!("in {n} folders", d)), &list::size(b)]) }

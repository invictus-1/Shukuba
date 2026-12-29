//! One box for everything Kaidō can do, and for every place it knows (Ctrl + Shift + P). And what Ctrl + L proposes while a path is typed.
use super::*;
use crate::{draw::*, gfx::*, path, theme::*};
use std::sync::Mutex;

/// One line: its words, what else finds it, the keys that do the same, its sign, what it does, and whether it is so already.
#[derive(Clone)]
struct Way { words: String, more: String, low: String, keys: &'static str, icon: &'static str, act: Act, on: bool }
pub struct Palette { ask: Naming, all: Vec<Way>, shown: Vec<usize>, at: usize, roll: i32, room: i32 }
/// Under the path while it is typed: whole paths, and which one the arrows chose.
#[derive(Default)]
pub struct Hints { v: Vec<String>, at: Option<usize>, typed: String, /** The folder that was looked into, and the folders in it. */ into: Arc<Mutex<(String, Vec<String>)>>, asked: String, own: bool, pub at_all: R }
const SEEN: i32 = 11; const FEW: usize = 8;

/// How well it fits: every word has to be in it. Smaller is better.
fn fits(low: &str, more: &str, ask: &[String]) -> Option<u32> { let mut n = 0; for w in ask { n += match low.find(w.as_str()) { Some(0) => 0, Some(i) if low[..i].ends_with(|c: char| !c.is_alphanumeric()) => 1, Some(_) => 3, None if more.contains(w.as_str()) => 5, None => return None }; } Some(n) }
fn asks(s: &str) -> Vec<String> { s.to_lowercase().split_whitespace().map(String::from).collect() }

impl App {
    /// Every place somebody may want to go to: the left side, what is used often, the drives, and where this window has been.
    fn known_places(&self) -> Vec<String> {
        let mut v: Vec<String> = self.kept_places(); v.extend(self.often_folders()); v.extend(self.before.iter().rev().chain(&self.after).cloned()); v.extend(self.places.iter().map(|p| p.1.clone())); v.extend(self.drives.iter().map(|d| d.at.clone()));
        let mut had = HashSet::new(); v.retain(|p| !p.is_empty() && had.insert(lowly(p))); v
    }
    fn every_way(&self) -> Vec<Way> {
        let mut v: Vec<Way> = vec![]; let folder = self.page == Page::Folder && !self.path.is_empty(); let some = folder && !self.sel.is_empty(); let one = some && self.sel.len() == 1; let below = self.below();
        let mut add = |words: &str, act: Act, keys: &'static str, icon: &'static str| v.push(Way { words: words.into(), more: String::new(), low: words.to_lowercase(), keys, icon, act, on: false });
        if some && !below { add(tr("Rename"), Act::Rename, "F2", path::PEN); add(tr("Delete"), Act::Delete, "Delete", path::TRASH); add(tr("Copy"), Act::Copy, "Ctrl + C", path::COPY); add(tr("Cut||short, below a picture"), Act::Cut, "Ctrl + X", path::CUT); }
        if some { add(tr("Properties"), Act::Props, "Alt + Enter", path::INFO); add(tr("Copy the path"), Act::CopyPath, "Ctrl + Shift + C", path::LINK); } if one { add(tr("Quick look"), Act::Look, "Space", path::PICTURE); if let Some(p) = self.target() { if self.chosen().first().is_some_and(|r| !r.dir()) { add(tr("Open with"), Act::OpenWith, "", path::GRID); } else { add(tr("Open on the other side"), Act::Beside(p), "", path::TWO); } } if !below { add(tr("Create a shortcut"), Act::Shortcut, "", path::SHORTCUT); } }
        if self.can_paste() { add(&self.cut_words(), Act::Paste, "Ctrl + V", path::PASTE); } if let Some(u) = self.undo_words() { add(&u, Act::Undo, "Ctrl + Z", path::UNDO); } if some && self.over_to().is_some() { add(tr("Copy to the other side"), Act::Across(true), "", path::COPY); add(tr("Move to the other side"), Act::Across(false), "", path::RIGHT); }
        if folder { if !below { add(tr("New folder"), Act::NewFolder, "Ctrl + Shift + N", path::FOLDER); } add(tr("Choose everything"), Act::All, "Ctrl + A", path::CHECK); if !some { add(tr("Properties"), Act::Props, "Alt + Enter", path::INFO); add(tr("Copy the path"), Act::CopyPath, "Ctrl + Shift + C", path::LINK); }
            add(tr("Type a path"), Act::Address, "Ctrl + L", path::PEN); add(tr("Find in this folder"), Act::Ask, "Ctrl + F", path::SEARCH); if !self.ask.trim().is_empty() { add(tr("Look in all folders below"), Act::Deep, "Ctrl + Enter", path::SEARCH); } add(tr("Open a terminal here"), Act::Terminal, "", path::PROMPT); add(tr("Show this folder in Explorer"), Act::Explorer, "", path::OPEN); add(tr("Refresh"), Act::Refresh, "F5", path::AGAIN); add(tr("What takes up the space here"), Act::Space(self.path.clone()), "", path::PIE); add(tr("Find duplicates here"), Act::Twins(self.path.clone()), "", path::COPY);
            if let Some(o) = self.one_of(&self.path) { add(tr("Take this folder off the left side"), Act::Stand(o), "Ctrl + D", path::PIN); } else { add(tr("Keep this folder on the left side"), Act::Keep(self.path.clone()), "Ctrl + D", path::PIN); } if crate::like::often() > 0 { add(if self.pinned(&self.path) { tr("Unpin from “Used often”") } else { tr("Pin under “Used often”") }, Act::Pin(self.path.clone(), false), "", path::PIN); } }
        add(if self.pair.on { tr("One folder alone") } else { tr("Two folders side by side") }, Act::Sides, "F9", path::TWO); if self.both() { add(tr("Go to the other side"), Act::Turn, "F6", path::TWO); }
        add(tr("New tab"), Act::NewTab(self.tab_path(self.tab).into()), "Ctrl + T", path::TAB); if self.tabs.len() > 1 { add(tr("Close this tab"), Act::NoTab(self.tab), "Ctrl + W", path::CLOSE); } if !self.gone.is_empty() { add(tr("Bring back the closed tab"), Act::TabBack, "Ctrl + Shift + T", path::TAB); }
        add(tr("Search on all drives"), Act::Find(None), "Ctrl + Shift + F", path::SEARCH); add(tr("Bin"), Act::Bin, "", path::TRASH); if self.batches.iter().any(|b| b.state == State::Here) { add(tr("Empty the bin"), Act::EmptyAll, "", path::TRASH); } add(tr("Problems"), Act::Problems, "", path::INFO); add(tr("Settings"), Act::Settings, "", path::SORT);
        if folder { let now = self.view; for l in self.view_lines() { if let Act::View(g) = l.act { v.push(Way { low: fill!("View: {a}", a = l.words).to_lowercase(), words: fill!("View: {a}", a = l.words), more: String::new(), keys: l.key, icon: g.icon(), act: l.act, on: g == now }); } }
            for (b, w) in columns::ALL.iter().map(|a| (a.0, tr(a.2))) { let words = fill!("Sort by: {a}", a = w); v.push(Way { low: words.to_lowercase(), words, more: String::new(), keys: "", icon: path::SORT, act: Act::Head(b), on: self.by == b }); } }
        // Every choice under Settings, without going there.
        for w in &like::ALL { for (i, s) in w.ways.iter().enumerate() { let words = format!("{}: {}", tr(w.title), tr(s)); v.push(Way { low: words.to_lowercase(), words, more: tr(w.part.words()).to_lowercase(), keys: "", icon: path::SORT, act: Act::Like(w.k, i as u8), on: like::get(w.k) == i as u8 }); } }
        for (i, t) in crate::theme::ALL.iter().enumerate() { let words = fill!("Theme: {a}", a = t.name); v.push(Way { low: words.to_lowercase(), words, more: String::new(), keys: "", icon: path::PICTURE, act: Act::Theme(i), on: crate::theme::index() == i }); }
        for p in Part::ALL { let words = format!("{}: {}", tr("Settings"), tr(p.words())); v.push(Way { low: words.to_lowercase(), words, more: String::new(), keys: "", icon: path::SORT, act: Act::SettingsAt(p), on: false }); }
        for p in self.known_places() { let w = last(&p).to_string(); v.push(Way { low: w.to_lowercase(), words: w, more: p.to_lowercase(), keys: "", icon: path::FOLDER, act: Act::Go(p), on: false }); } v
    }
    /// Opens the box, or closes it.
    pub fn palette(&mut self) { if self.palette.take().is_some() || self.question.is_some() { return; } self.named(false); self.menu = None; self.props = None; self.look = None; self.ask_on = false; self.ring = None; let all = self.every_way(); self.palette = Some(Palette { ask: Naming { old: String::new(), text: vec![], at: 0, all: false }, all, shown: vec![], at: 0, roll: 0, room: SEEN }); self.palette_sifts(); }
    fn palette_sifts(&mut self) {
        let Some(p) = &mut self.palette else { return }; let s: String = p.ask.text.iter().collect(); let a = asks(&s); p.at = 0; p.roll = 0;
        // A path is a place, even one nobody has been to.
        p.all.retain(|w| w.keys != "\0"); let t = whole(s.trim().trim_matches('"'), &self.path); if s.contains(['\\', '/']) || s.trim().ends_with(':') { p.all.push(Way { words: t.clone(), more: String::new(), low: s.to_lowercase(), keys: "\0", icon: path::RIGHT, act: Act::GoTyped(t), on: false }); }
        let mut v: Vec<(u32, usize)> = p.all.iter().enumerate().filter_map(|(i, w)| if a.is_empty() { Some((0, i)) } else { fits(&w.low, &w.more, &a).map(|n| (n, i)) }).collect(); v.sort(); p.shown = v.into_iter().map(|x| x.1).collect();
    }
    pub(super) fn palette_does(&mut self, i: usize, m: Mods) { let Some(p) = self.palette.take() else { return }; let Some(w) = p.shown.get(i).map(|i| &p.all[*i]) else { return }; let a = w.act.clone(); if m.ctrl { if let Act::Go(p) = &a { return self.new_tab(&p.clone(), true); } } self.act(a, Mods::default()); }
    pub(super) fn palette_letter(&mut self, c: char) { if let Some(p) = &mut self.palette { type_in(&mut p.ask, c); self.palette_sifts(); } }
    pub(super) fn palette_paste(&mut self, s: &str) { if let Some(p) = &mut self.palette { for c in s.trim().lines().next().unwrap_or("").chars().filter(|c| !c.is_control()).take(400) { type_in(&mut p.ask, c); } self.palette_sifts(); } }
    pub(super) fn palette_key(&mut self, k: Key, m: Mods) {
        let Some(p) = &mut self.palette else { return }; let n = p.shown.len();
        match k { Key::Escape => self.palette = None, Key::Letter('P') if m.ctrl => self.palette = None, Key::Enter => { let i = p.at; self.palette_does(i, m); }
            Key::Down | Key::Tab if n > 0 && !m.shift => p.at = (p.at + 1) % n, Key::Up | Key::Tab if n > 0 => p.at = (p.at + n - 1) % n, Key::PageDown if n > 0 => p.at = (p.at + 10).min(n - 1), Key::PageUp => p.at = p.at.saturating_sub(10),
            k => { let was = p.ask.text.clone(); edit(&mut p.ask, k, m); if p.ask.text != was { self.palette_sifts(); } return; } }
        if let Some(p) = &mut self.palette { let at = p.at as i32; p.roll = p.roll.clamp((at - p.room + 1).max(0), at); }
    }
    pub(super) fn palette_wheel(&mut self, rows: i32) -> bool { let Some(p) = &mut self.palette else { return false }; p.roll = (p.roll - rows).clamp(0, (p.shown.len() as i32 - p.room).max(0)); true }
    pub fn palette_on(&self) -> Option<Act> { self.palette.as_ref().map(|p| Act::Pick(p.at)) }
    pub fn palette_is(&self, i: usize) -> bool { self.palette.as_ref().and_then(|p| p.shown.get(i).map(|k| p.all[*k].on)).unwrap_or(false) }
    pub fn palette_in(&mut self) {
        let Some(mut p) = self.palette.take() else { return }; let sc = self.cv.scale; let px = move |v: f32| (v * sc).round() as i32; let full = self.cv.full(); self.cv.tint(full, 0x05080c, 90); self.hits.clear(); if let Some(t) = &mut self.cv.told { t.clear(); } self.hits.push((full, Act::Shut));
        let (row, side) = (px(34.0), px(8.0)); let w = px(620.0).min(full.w - px(40.0)); let room = ((full.h - px(76.0) - px(72.0)) / row).clamp(3, SEEN); let n = p.shown.len() as i32; let few = n.clamp(1, room); p.room = room; p.roll = p.roll.clamp(0, (n - room).max(0));
        let b = R::new((full.w - w) / 2, px(60.0).min(full.h / 8), w, px(58.0) + few * row + side); self.hits.push((b, Act::Nothing)); self.cv.pane(b, 12.0, above(), edge(), through());
        let q = R::new(b.x + side, b.y + side, w - side * 2, px(40.0)); self.field(&p.ask, q); if p.ask.text.is_empty() { self.cv.text(BODY, R::new(q.x + px(12.0), q.y, q.w - px(20.0), q.h), muted(), tr("What do you want to do? Or a folder")); }
        let l = R::new(b.x + side, q.bottom() + px(8.0), w - side * 2, few * row); if n == 0 { self.cv.text(BODY, R::new(l.x + px(12.0), l.y, l.w - px(24.0), row), muted(), tr("Nothing is called that.")); }
        for k in 0..few.min(n) { let i = (p.roll + k) as usize; let Some(w) = p.shown.get(i).map(|i| &p.all[*i]) else { break }; let r = R::new(l.x, l.y + k * row, l.w, row); let hot = self.hit(r, Act::Pick(i)); if hot || i == p.at { self.cv.round(r, 7.0, if i == p.at { chosen() } else { hover() }); }
            let s = px(17.0); let (ix, iy) = (r.x + px(11.0), r.y + (row - s) / 2); if let Act::Go(_) = w.act { self.folder(ix, iy, s, tone(list::Sort::Folder)); } else { self.cv.icon(w.icon, ix, iy, s, super::menu::hue(w.icon)); }
            let t = R::new(r.x + px(40.0), r.y, r.w - px(54.0), row); let far = match &w.act { Act::Go(p) => parent(p).unwrap_or_default(), _ if w.on => tr("so it is now").into(), _ if w.keys.len() > 1 => words::keys(w.keys), _ => String::new() }; let need = self.cv.width(BODY, &w.words).min(t.w); let left = t.w - need - px(16.0);
            self.cv.text(BODY, t, ink(), &w.words); if !far.is_empty() && left > px(40.0) { let f = self.cv.width(CAPTION, &far).min(left); self.cv.text(CAPTION, R::new(t.right() - f, t.y, f, t.h), if w.on { road() } else { muted() }, &far); } }
        if n > room { let g = R::new(b.right() - px(6.0), l.y, px(3.0), l.h); let h = (g.h * room / n).max(px(20.0)); self.cv.round(R::new(g.x, g.y + (g.h - h) * p.roll / (n - room).max(1), g.w, h), 2.0, rim()); }
        self.palette = Some(p);
    }

    // ---- while a path is typed ----

    /// After each letter: the folders in the one that is typed so far, and places known by that name.
    pub fn hints_now(&mut self) {
        let Some(a) = &self.address else { self.hints = Hints::default(); return }; let s: String = a.text.iter().collect(); if a.all || s == self.hints.typed && !self.hints.own { return; }
        if s != self.hints.typed { self.hints.at = None; } self.hints.typed = s.clone(); self.hints.own = false; let t = s.trim().trim_start_matches('"'); if t.is_empty() { self.hints.v = self.known_places().into_iter().take(FEW).collect(); return; }
        let mut v: Vec<String> = vec![]; let t = whole(t, &self.path); let (dir, part) = match (s.ends_with(['\\', '/']), t.rfind('\\')) { (true, _) => (t.clone(), String::new()), (_, Some(i)) => (t[..=i].to_string(), t[i + 1..].to_lowercase()), _ => (String::new(), t.to_lowercase()) };
        // Another PC may take its time to answer, so nobody waits for any of them.
        if !dir.is_empty() && !dir.starts_with(r"\\") { let c = self.hints.into.lock().unwrap(); if lowly(&c.0) == lowly(&dir) { let mut near: Vec<&String> = c.1.iter().filter(|n| n.to_lowercase().starts_with(&part)).collect(); near.extend(c.1.iter().filter(|n| !part.is_empty() && { let n = n.to_lowercase(); !n.starts_with(&part) && n.contains(&part) })); v.extend(near.into_iter().take(FEW).map(|n| join(&dir, n))); }
            else if self.hints.asked != lowly(&dir) { drop(c); self.hints.asked = lowly(&dir); let (into, wake) = (self.hints.into.clone(), self.wake.clone()); std::thread::spawn(move || { let mut v: Vec<String> = list::read(&dir).map_or(vec![], |r| r.1.into_iter().filter(|r| r.dir() && !r.odd).map(|r| r.name).collect()); v.sort_by_key(|n| n.to_lowercase()); *into.lock().unwrap() = (dir, v); wake(); }); } }
        let a = asks(&s); if !s.contains(['\\', '/', ':']) { let mut k: Vec<(u32, String)> = self.known_places().into_iter().filter_map(|p| fits(&last(&p).to_lowercase(), &p.to_lowercase(), &a).map(|n| (n, p))).collect(); k.sort_by_key(|k| k.0); let mut k: Vec<String> = k.into_iter().map(|k| k.1).collect(); k.append(&mut v); v = k; }
        let mut had = HashSet::new(); had.insert(lowly(&t)); v.retain(|p| had.insert(lowly(p))); v.truncate(FEW); self.hints.v = v;
    }
    /// The folders have been read by now.
    pub(super) fn hints_came(&mut self) -> bool { if self.address.is_none() || self.hints.asked.is_empty() { return false; } let is = { let c = self.hints.into.lock().unwrap(); !c.0.is_empty() && lowly(&c.0) == self.hints.asked }; if !is { return false; } self.hints.asked.clear(); self.hints.own = true; self.hints_now(); true }
    /// Up and Down choose one, Tab takes it over to type on.
    pub(super) fn hints_key(&mut self, k: Key) -> bool {
        let n = self.hints.v.len(); if n == 0 { return false; } let h = &mut self.hints;
        match k { Key::Down => h.at = Some(h.at.map_or(0, |i| (i + 1) % n)), Key::Up => h.at = Some(h.at.map_or(n - 1, |i| (i + n - 1) % n)), Key::Tab => { let p = join(&h.v[h.at.unwrap_or(0)], ""); let text: Vec<char> = p.chars().collect(); self.address = Some(Naming { old: String::new(), at: text.len(), text, all: false }); self.hints.at = None; self.hints_now(); } Key::Enter => { let Some(i) = h.at else { return false }; let p = h.v[i].clone(); self.address = None; self.hints = Hints::default(); self.go(&p); } _ => return false } true
    }
    pub fn hints_on(&self) -> Option<Act> { let i = self.hints.at?; self.address.is_some().then(|| self.hints.v.get(i).map(|p| Act::Go(p.clone())))? }
    pub fn hints_in(&mut self) {
        if self.address.is_none() || self.hints.v.is_empty() { self.hints.at_all = R::default(); return; } let sc = self.cv.scale; let px = move |v: f32| (v * sc).round() as i32; let Some(f) = self.hits.iter().rev().find(|h| h.1 == Act::Address).map(|h| h.0) else { return }; let v = self.hints.v.clone(); let (row, side) = (px(30.0), px(6.0));
        let w = f.w.max(px(360.0)).min(self.cv.w - f.x - px(8.0)); let b = R::new(f.x, f.bottom() + px(4.0), w, v.len() as i32 * row + side * 2); let hides = |r: &R| b.has(r.x + r.w / 2, r.y + r.h / 2); self.hits.retain(|h| !hides(&h.0)); if let Some(t) = &mut self.cv.told { t.retain(|t| !hides(&t.0)); }
        self.hints.at_all = b; self.hits.push((b, Act::Address)); self.cv.pane(b, 10.0, above(), edge(), through()); for (i, p) in v.iter().enumerate() { let r = R::new(b.x + side, b.y + side + i as i32 * row, w - side * 2, row); let hot = self.hit(r, Act::Go(p.clone())); let on = self.hints.at == Some(i); if hot || on { self.cv.round(r, 6.0, if on { chosen() } else { hover() }); } let s = px(16.0); self.folder(r.x + px(9.0), r.y + (row - s) / 2, s, tone(list::Sort::Folder)); let t = R::new(r.x + px(34.0), r.y, r.w - px(44.0), row); let n = last(p).to_string(); self.cv.text(BODY, t, ink(), &n); let u = parent(p).unwrap_or_default(); let left = t.w - self.cv.width(BODY, &n).min(t.w) - px(14.0); if left > px(50.0) && !u.is_empty() { let k = self.cv.width(CAPTION, &u).min(left); self.cv.text(CAPTION, R::new(t.right() - k, t.y, k, t.h), muted(), &u); } }
    }
}
fn type_in(n: &mut Naming, c: char) { if n.all { n.text.drain(..n.at); n.at = 0; n.all = false; } if n.text.len() < 400 { n.text.insert(n.at, c); n.at += 1; } }
/// The keys of every line of text.
pub fn edit(n: &mut Naming, k: Key, m: Mods) {
    let was = std::mem::replace(&mut n.all, false); let end = n.text.len();
    match k { Key::Letter('A') if m.ctrl => { n.at = end; n.all = end > 0; } Key::Left => n.at = if was { 0 } else { n.at.saturating_sub(1) }, Key::Right => if !was { n.at = (n.at + 1).min(end) }, Key::Home => n.at = 0, Key::End => n.at = end, Key::Back => if was { n.text.drain(..n.at); n.at = 0; } else if n.at > 0 { n.at -= 1; n.text.remove(n.at); }, Key::Delete => if was { n.text.drain(..n.at); n.at = 0; } else if n.at < end { n.text.remove(n.at); }, _ => n.all = was }
}

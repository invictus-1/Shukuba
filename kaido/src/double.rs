//! The page with the files that are there more than once. Nothing on it is chosen by itself, one of each always stays, and what goes, goes into
//! the bin after a question.
use super::*;
use crate::{draw::tone, gfx::*, list::Sort, theme::*, path, twins::{self, Group}};

pub struct Twins { pub top: String, pub small: bool, live: Arc<twins::Live>, pub got: Option<Vec<Group>>, /** Which group, and which of it. MAX: its heading. */ lines: Vec<(u32, u32)>, pub at: usize, /** How many are chosen, and how large they are. */ pub on: (usize, u64), /** Looked at once more before they go. */ check: Option<std::sync::mpsc::Receiver<(Vec<String>, usize)>> }
/// Those on their way into the bin, folder by folder.
#[derive(Default)]
pub struct Run { left: usize, moved: usize, stay: usize, why: Option<String>, ids: Vec<String>, sent: Vec<String> }
const HEADING: u32 = u32::MAX;

impl App {
    pub(super) fn twins_in_folder(&mut self, top: String) { if self.twins.as_ref().is_some_and(|t| t.top == top) { self.page = Page::Twins; self.ask_on = false; return; } self.twins_look(top, false); }
    pub(super) fn twins_look(&mut self, top: String, small: bool) { if let Some(t) = &self.twins { t.live.stop.store(true, Release); } self.ask_on = false; self.bin_scroll = 0; self.page = Page::Twins; let live = twins::find(top.clone(), if small { 1 } else { twins::LEAST }, self.wake.clone()); self.twins = Some(Twins { top, small, live, got: None, lines: vec![], at: 0, on: (0, 0), check: None }); }
    /// Takes in what was found, and what may go. True if something has to be drawn.
    pub(super) fn twinned(&mut self) -> bool {
        let Some(t) = &mut self.twins else { return false }; if t.got.is_none() { let Some(g) = t.live.got.lock().unwrap().take() else { return false }; t.got = Some(g); self.twins_lines(); return true; }
        let Some(Ok((go, stay))) = t.check.as_ref().map(|c| c.try_recv()) else { return false }; t.check = None; if go.is_empty() { self.say(tr("Some of these have changed since, so they stay. Press F5 to look again."), Tone::Bad); return true; }
        let mut by: Vec<(String, Vec<Item>)> = vec![]; let mut at: HashMap<String, usize> = HashMap::new(); for p in &go { let Some(d) = parent(p) else { continue }; let i = *at.entry(d.clone()).or_insert_with(|| { by.push((d, vec![])); by.len() - 1 }); by[i].1.push(Item { name: last(p).into(), dir: false, size: safe::facts(p).map_or(0, |f| f.size) }); }
        self.twin_run = Some(Run { left: by.len(), stay, sent: go, ..Default::default() }); for (d, v) in by { self.leave(d, v, false, None); if let Some(l) = self.leaving.last_mut() { l.twin = true; } } true
    }
    pub(super) fn twins_busy(&self) -> bool { self.page == Page::Twins && self.twins.as_ref().is_some_and(|t| t.got.is_none() || t.check.is_some()) }
    fn twins_lines(&mut self) { let Some(t) = &mut self.twins else { return }; let Some(g) = &t.got else { return }; t.lines = g.iter().enumerate().flat_map(|(i, g)| std::iter::once((i as u32, HEADING)).chain((0..g.v.len() as u32).map(move |k| (i as u32, k)))).collect(); t.on = g.iter().fold((0, 0), |a, g| { let n = g.v.iter().filter(|o| o.on).count(); (a.0 + n, a.1 + n as u64 * g.size) }); t.at = t.at.clamp(1, t.lines.len().max(2) - 1); }
    /// The file of a line.
    pub fn twin(&self, i: usize) -> Option<&twins::One> { let t = self.twins.as_ref()?; let (g, k) = *t.lines.get(i)?; t.got.as_ref()?.get(g as usize)?.v.get(k as usize) }
    pub fn twin_place(&self, i: usize) -> (i32, i32) { let n = |t: &Twins, i: usize| t.lines[..i].iter().filter(|l| l.1 != HEADING).count() as i32; self.twins.as_ref().map_or((0, 0), |t| (n(t, i.min(t.lines.len())) + 1, n(t, t.lines.len()))) }
    /// Chosen or not any more. One of them always stays.
    pub(super) fn twin_turn(&mut self, i: usize) {
        let Some(t) = &mut self.twins else { return }; let Some(&(g, k)) = t.lines.get(i) else { return }; if k == HEADING || t.check.is_some() { return; } t.at = i; let Some(v) = t.got.as_mut().map(|v| &mut v[g as usize].v) else { return }; let k = k as usize; if v[k].on { v[k].on = false; }
        else if v.iter().filter(|o| !o.on).count() < 2 { return self.say(tr("One of them always stays."), Tone::Plain); } else if let Err(w) = bin::may(&v[k].path) { let s = fill!("“{a}” stays. {why}", a = last(&v[k].path), why = why(w)); return self.say(s, Tone::Bad); } else { v[k].on = true; } self.twins_lines();
    }
    /// All but the oldest of each, or none.
    pub(super) fn twins_all(&mut self, on: bool) { let Some(t) = &mut self.twins else { return }; if t.check.is_some() { return; } for g in t.got.iter_mut().flatten() { /* What may not go is the one that stays. */ let locked: Vec<bool> = g.v.iter().map(|o| on && bin::may(&o.path).is_err()).collect(); let keep = locked.iter().position(|l| *l).unwrap_or(0); for (i, o) in g.v.iter_mut().enumerate() { o.on = on && i != keep && !locked[i]; } } self.twins_lines(); }
    pub(super) fn twins_ask(&mut self) { let Some(t) = &self.twins else { return }; if t.on.0 == 0 || t.check.is_some() || self.twin_run.is_some() { return; } self.question = Some(Question { about: About::Twins { n: t.on.0, bytes: t.on.1, top: t.top.clone() }, yes: true }); }
    pub(super) fn twins_go(&mut self) { let Some(t) = &mut self.twins else { return }; let v: Vec<Group> = t.got.iter().flatten().filter(|g| g.v.iter().any(|o| o.on)).cloned().collect(); let (tx, rx) = std::sync::mpsc::channel(); t.check = Some(rx); let wake = self.wake.clone(); std::thread::spawn(move || { let _ = tx.send(twins::sure(&v)); wake(); }); }
    /// One folder of them is done. At the end it is said for all of them together, and they can be put back together.
    pub(super) fn twins_did(&mut self, r: &bin::Report) {
        let Some(n) = &mut self.twin_run else { return }; n.left = n.left.saturating_sub(1); n.moved += r.moved; n.stay += r.failed.len(); if r.moved > 0 { n.ids.push(r.id.clone()); } if let (None, Some(f)) = (&n.why, r.failed.first()) { n.why = Some(why(f.1)); } if n.left > 0 { return; }
        let n = self.twin_run.take().unwrap(); if !n.ids.is_empty() { self.steps.push(Step::Twins(n.ids)); } let gone: HashSet<&String> = n.sent.iter().filter(|p| safe::facts(p).is_none()).collect();
        if let Some(g) = self.twins.as_mut().and_then(|t| t.got.as_mut()) { for g in g.iter_mut() { g.v.retain(|o| !gone.contains(&o.path)); } g.retain(|g| g.v.len() > 1); } self.twins_lines();
        let mut s = count!("{n} duplicates went into the bin.", n.moved); if n.stay > 0 { s = words::sentences(&[&s, &count!("{n} stayed as they were.", n.stay)]); if let Some(w) = &n.why { s = words::sentences(&[&s, w]); } } self.say(s, if n.stay == 0 { Tone::Good } else { Tone::Bad });
    }
    pub(super) fn twins_key(&mut self, k: Key, m: Mods) {
        let Some(t) = &self.twins else { return }; let n = t.lines.len(); let step = |from: usize, by: i32| { let mut i = from as i32; loop { i += by; if i < 0 || i as usize >= n { return from; } if t.lines[i as usize].1 != HEADING { return i as usize; } } }; let near = |i: usize| if n > 0 && t.lines[i.min(n - 1)].1 == HEADING { i.min(n - 1) + 1 } else { i.min(n.max(1) - 1) };
        let to = match k { Key::Escape | Key::Back | Key::Left => { self.page = Page::Folder; return; } Key::F5 => { let (p, s) = (t.top.clone(), t.small); return self.twins_look(p, s); } Key::Delete => return self.twins_ask(), Key::Enter if m.ctrl => return self.act(Act::Where, m), Key::Enter | Key::Letter(' ') => { let i = t.at; return self.twin_turn(i); }
            Key::Down => step(t.at, 1), Key::Up => step(t.at, -1), Key::PageDown => near(t.at + 10), Key::PageUp => near(t.at.saturating_sub(10)), Key::Home => near(0), Key::End => near(n), _ => return };
        if n == 0 { return; } self.twins.as_mut().unwrap().at = to; let (r, _, _) = self.room; let e = to as i32; if e <= self.bin_scroll { self.bin_scroll = (e - 1).max(0); } else if e >= self.bin_scroll + r { self.bin_scroll = e - r + 1; }
    }
    pub(crate) fn twins_in(&mut self, mut r: R) {
        let sc = self.cv.scale; let px = move |v: f32| (v * sc).round() as i32; let pad = px(14.0); let Some(t) = &self.twins else { return }; let (small, on, at) = (t.small, t.on, t.at);
        let mut c = r.top(px(56.0)); c = R::new(c.x + pad, c.y + px(12.0), c.w - 2 * pad, px(32.0)); let mut v = vec![(tr("From 100 KB").into(), Act::TwinSmall(false), !small), (tr("Small ones too").into(), Act::TwinSmall(true), small)]; let some = t.got.as_ref().is_some_and(|g| !g.is_empty()); let sum = t.got.as_ref().map(|g| (g.iter().map(|g| g.v.len() as u64).sum::<u64>(), g.iter().map(|g| g.spare()).sum::<u64>())); let live = t.live.clone();
        if some { v.push((tr("Choose all but the oldest").into(), Act::TwinsAll(true), false)); if on.0 > 0 { v.push((tr("Choose none").into(), Act::TwinsAll(false), false)); } } let from = c.y; self.chips(&mut c, v); let more = c.y - from - px(32.0); if more > 0 { r.top(more); } self.cv.fill(R::new(r.x + pad, r.y - 1, r.w - 2 * pad, 1), line());
        let Some((files, spare)) = sum else { self.room = (1, 0, R::default()); let (n, all, read) = (live.files.load(Relaxed), live.all.load(Relaxed), live.read.load(Relaxed)); if all == 0 { return self.empty(r, tr("Looking at every file …"), &list::files(n)); } self.empty(r, tr("Comparing what is in them …"), &fill!("{a} of {b}||how much is done", a = list::size(read), b = list::size(all))); let g = R::new(r.x + r.w / 4, r.y + r.h / 3 + px(62.0), r.w / 2, px(6.0)); self.cv.round(g, 3.0, line()); let w = (g.w as f64 * (read as f64 / all as f64).min(1.0)) as i32; if w > 0 { self.cv.round(R::new(g.x, g.y, w, g.h), 3.0, road()); } return };
        if !some { self.room = (1, 0, R::default()); return self.empty(r, tr("No duplicates here"), tr("Windows' own folders and installed programs are left out.")); }
        let _ = (files, spare); let row = px(44.0); let fit = r.h / row; let n = self.twins.as_ref().unwrap().lines.len(); let from = self.groove(r, fit, n as i32); let old = self.cv.clip(r); let now = self.now;
        for k in 0..=fit { let i = (from + k) as usize; let Some(&(g, w)) = self.twins.as_ref().and_then(|t| t.lines.get(i)) else { break }; let b = R::new(r.x + px(6.0), r.y + k * row, r.w - px(22.0), row - px(2.0)); let Some(e) = self.twins.as_ref().and_then(|t| t.got.as_ref()).map(|v| &v[g as usize]) else { break };
            if w == HEADING { let a = words::list(&[&count!("{n} times the same", e.v.len()), &fill!("{a} each", a = list::size(e.size))]); let z = fill!("{a} could be free", a = list::size(e.spare())); let q = R::new(b.x + px(8.0), b.y + px(14.0), b.w - px(18.0), px(24.0)); let zw = self.cv.width(STRONG, &z); self.cv.text(STRONG, R::new(q.x, q.y, q.w - zw - px(12.0), q.h), ink(), &a); self.cv.text_r(STRONG, q, road(), &z); self.cv.fill(R::new(q.x, b.bottom() - 1, q.w, 1), line()); continue; }
            let o = e.v[w as usize].clone(); let hot = self.hit(b, Act::Twin(i)); if o.on || hot || i == at { self.cv.round(b, 6.0, if o.on { chosen() } else { hover() }); } let s = px(17.0); let x = R::new(b.x + px(10.0), b.y + (b.h - s) / 2, s, s); self.cv.boxed(x, 4.0, if o.on { road() } else { sheet() }, if o.on { road() } else { edge() }, 1.0); if o.on { let q = px(13.0); self.cv.icon(path::CHECK, x.x + (s - q) / 2, x.y + (s - q) / 2, q, bg()); }
            let name = last(&o.path).to_string(); let low = name.to_lowercase(); let sort = list::kind_of(&low); let q = px(20.0); self.emblem(&low, None, sort, R::new(b.x + px(38.0), b.y + (b.h - q) / 2, q, q), if sort == Sort::Other { muted() } else { tone(sort) }, false); let day = list::day(o.time, now); let dw = self.cv.width(CAPTION, &day);
            let l = R::new(b.x + px(68.0), b.y + px(2.0), b.w - px(78.0), px(21.0)); self.cv.text(BODY, R::new(l.x, l.y, l.w - dw - px(12.0), l.h), ink(), &name); self.cv.text_r(CAPTION, l, muted(), &day); self.cv.text(CAPTION, R::new(l.x, l.bottom() - px(2.0), l.w, px(19.0)), muted(), &parent(&o.path).unwrap_or_default()); }
        self.cv.unclip(old);
    }
    /// What stands at the bottom.
    pub(crate) fn twins_words(&self) -> String { let Some(t) = &self.twins else { return String::new() }; let Some(g) = &t.got else { return String::new() }; if t.on.0 > 0 { return words::list(&[&count!("{n} chosen", t.on.0), &list::size(t.on.1)]); } if g.is_empty() { return String::new(); } let shut = t.live.shut.load(Relaxed); let s = words::sentences(&[&count!("{n} files are there more than once.", g.iter().map(|g| g.v.len()).sum::<usize>()), &fill!("With one of each, {a} would be free.", a = list::size(g.iter().map(|g| g.spare()).sum()))]); if shut == 0 { s } else { words::sentences(&[&s, &count!("{n} folders couldn't be read.", shut)]) } }
}

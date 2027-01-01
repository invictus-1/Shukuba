//! Properties: everything there is to know of what was chosen, under headings. A click on a value copies it. The checksums are worked out when
//! somebody asks for them, and compared with one that lies on the clipboard, as most pages show one beside a download.
use super::*;
use crate::{draw::*, facts::{self, Known, Of, Part as P}, gfx::*, theme::*};
use std::{io::Read, sync::{atomic::AtomicU64, Mutex}};

pub struct Props { pub title: String, /** What is said at once. */ pub rows: Vec<(&'static str, String)>, pub live: Option<Arc<Live>>, /** Only files, no folder: how many, bytes. */ pub add: (u64, u64), /** The folder, for the button about its space. */ pub place: Option<String>, pub one: Option<One>, pub sums: Option<Arc<Sums>>, /** Whether a checksum on the clipboard is one of these: its name, or that it is none of them. */ pub same: Option<Option<&'static str>>, top: i32, /** How far it can be rolled, and how much is seen. */ most: (i32, i32), /** What a click on each of them copies, and what it is. */ pub values: Vec<(&'static str, String)>, copied: Option<(u16, Instant)>, since: Instant }
/// The one thing it is about, and what Windows said of it at once.
pub struct One { pub key: facts::Key, pub attr: u32, pub dir: bool, seed: Known, signs: bool }
impl One { fn sign(&self) -> facts::Key { facts::Key { of: Of::Signature, ..self.key.clone() } } }
impl Props { pub fn new(title: String, rows: Vec<(&'static str, String)>, live: Option<Arc<Live>>, add: (u64, u64), place: Option<String>, one: Option<One>) -> Props { Props { title, rows, live, add, place, one, sums: None, same: None, top: 0, most: (0, 0), values: vec![], copied: None, since: Instant::now() } } }

/// The checksums of one file, all in one reading.
#[derive(Default)] pub struct Sums { pub read: AtomicU64, pub all: AtomicU64, pub stop: AtomicBool, pub over: AtomicBool, pub out: Mutex<Option<Vec<(&'static str, String)>>> }
pub const KINDS: [&str; 4] = ["SHA-256", "SHA-1", "MD5", "BLAKE3"];
impl Sums {
    pub fn start(path: &str, wake: Wake) -> Arc<Sums> { let s = Arc::new(Sums::default()); let (m, p) = (s.clone(), path.to_string()); std::thread::spawn(move || { safe::calm(); let r = m.work(&p); *m.out.lock().unwrap() = r; m.over.store(true, Release); wake(); }); s }
    fn work(&self, p: &str) -> Option<Vec<(&'static str, String)>> {
        let mut f = std::os::windows::fs::OpenOptionsExt::share_mode(std::fs::OpenOptions::new().read(true), 7).open(safe::far(p)).ok()?; self.all.store(f.metadata().ok()?.len(), Relaxed); let mut h: Vec<_> = KINDS.iter().map(|k| Some(hikyaku::hash::hasher(k, false))).collect(); let (mut a, mut b) = (vec![0u8; 4 << 20], vec![0u8; 4 << 20]); let mut n = f.read(&mut a).ok()?;
        // The next piece is read while every checksum goes through this one, each on its own.
        while n > 0 { if self.stop.load(Relaxed) { return None; } let now = &a[..n]; let next = std::thread::scope(|s| { for x in h.iter_mut().flatten() { s.spawn(move || x.update(now)); } f.read(&mut b) }).ok()?; self.read.fetch_add(n as u64, Relaxed); std::mem::swap(&mut a, &mut b); n = next; }
        Some(KINDS.into_iter().zip(h.iter_mut().map(|h| h.take().unwrap().finish().to_lowercase())).collect())
    }
}
/// The checksum in a text that was copied, if it is one: 32, 40 or 64 signs, as pages write them, also with the kind before it or the name behind it.
fn sum_in(s: &str) -> Option<String> { if s.len() > 2000 { return None; } s.split(|c: char| c.is_whitespace() || matches!(c, ':' | '=' | '*' | '(' | ')')).find(|w| matches!(w.len(), 32 | 40 | 64) && w.bytes().all(|b| b.is_ascii_hexdigit())).map(str::to_lowercase) }

/// The lines about the room on a drive.
fn has_left(d: &crate::work::Drive) -> [(&'static str, String); 3] { [(tr("Room for||in Properties"), exact(d.all)), (tr("Used||in Properties"), exact(d.all - d.free.min(d.all))), (tr("Free||in Properties"), exact(d.free))] }
impl App {
    pub(super) fn properties(&mut self) {
        let (from, items): (String, Vec<Item>) = match self.page {
            Page::Folder if !self.sel.is_empty() => (self.path.clone(), self.chosen().iter().map(|r| Item { name: r.name.clone(), dir: r.dir() && !r.link, size: r.size }).collect()),
            Page::Space => match self.space.as_ref().and_then(|s| s.pick).filter(|b| !matches!(b, Bit::Rest(_))).and_then(|b| Some((b, self.spot_path(b)?))) { Some((b, p)) => match parent(&p) { Some(q) => (q, vec![Item { name: last(&p).into(), dir: matches!(b, Bit::Dir(_)), size: safe::facts(&p).map_or(0, |f| f.size) }]), None => return self.about(p) }, None => return },
            Page::Find => match self.picked() { Some((p, dir, size)) => match parent(&p) { Some(q) => (q, vec![Item { name: last(&p).into(), dir, size }]), None => return }, None => return },
            Page::Folder if !self.path.is_empty() => return self.about(self.path.clone()), _ => return,
        };
        self.know(from, items);
    }
    fn drive_at(&self, p: &str) -> Option<usize> { self.drives.iter().position(|d| d.at.trim_end_matches('\\') == p.trim_end_matches('\\')) }
    /// The drive whose Properties are open.
    pub(super) fn props_drive(&self) -> Option<usize> { self.drive_at(self.props.as_ref()?.place.as_ref()?) }
    /// What it has left changed meanwhile.
    pub(super) fn props_left(&mut self) { let Some(i) = self.props_drive() else { return }; let new = has_left(&self.drives[i]); if let Some(p) = &mut self.props { for r in &mut p.rows { if let Some(n) = new.iter().find(|n| n.0 == r.0) { r.1 = n.1.clone(); } } } }
    /// The same for one folder or drive, by its path.
    pub(super) fn about(&mut self, p: String) { match parent(&p) { Some(q) => self.know(q, vec![Item { name: last(&p).into(), dir: true, size: 0 }]), None => {
        let mut rows = vec![(tr("Kind||in Properties"), tr("Drive||what this is").to_string())]; if let Some(i) = self.drive_at(&p) { rows.extend(has_left(&self.drives[i])); }
        rows.extend(drive_says(&p)); self.menu = None; self.props = Some(Props::new(p[..2].to_string(), rows, Some(space::count(vec![p.clone()], false, self.wake.clone())), (0, 0), Some(p), None)); } } }
    fn know(&mut self, from: String, items: Vec<Item>) {
        let mut rows = vec![]; let mut about = None;
        if let [i] = &items[..] { let p = join(&from, &i.name); let low = i.name.to_lowercase(); rows.push((tr("Kind||in Properties"), if i.dir { tr("Folder||kind of file").into() } else { let mut e = list::word_of(&low); if let Some(x) = low.rsplit_once('.').filter(|x| !x.0.is_empty() && list::is_known(x.1)) { e += &format!(" (.{})", x.1); } e }));
            let mut one = One { key: facts::Key { path: p.clone(), time: 0, size: i.size, of: Of::File }, attr: 0, dir: i.dir, seed: vec![], signs: false }; if let Some(f) = safe::facts(&p) { if f.link { rows[0].1 = tr("Link: only itself, not what it leads to").into(); } one.key.time = f.changed; one.attr = f.attr; one.signs = !i.dir && !f.link && f.attr & crate::look::AWAY == 0 && facts::signs(list::end(&low)); use facts::{Val, What::*}; one.seed = vec![(Changed, Val::N(f.changed.max(0) as u64)), (Made, Val::N(f.made.max(0) as u64)), (Attr, Val::N(f.attr as u64))]; } about = Some(one); }
        rows.insert(rows.len().min(1), (tr("In||in Properties"), from.clone())); let some: Vec<String> = items.iter().filter(|i| !i.dir).map(|i| i.name.clone()).collect(); let dirs: Vec<String> = items.iter().filter(|i| i.dir).map(|i| join(&from, &i.name)).collect();
        self.menu = None; self.props = Some(Props::new(names(&items), rows, (!dirs.is_empty() || some.len() > 1).then(|| space::count_all(dirs.clone(), (!some.is_empty()).then(|| (from.clone(), some)), self.wake.clone())), if dirs.is_empty() { (items.len() as u64, items.iter().map(|i| i.size).sum()) } else { (0, 0) }, if items.len() == 1 { dirs.first().cloned() } else { None }, about));
        if let Some(o) = self.props.as_ref().and_then(|p| p.one.as_ref()) { let v = vec![(o.key.clone(), o.attr)]; self.asking = v; self.ask_facts(); }
    }
    pub(super) fn close_props(&mut self) -> bool { if let Some(p) = self.props.take() { if let Some(l) = p.live { l.stop.store(true, Release); } if let Some(s) = p.sums { s.stop.store(true, Release); } true } else { false } }
    /// Something in it moves by itself: what is being counted, the checksums, and the word that something is copied.
    pub(super) fn props_move(&mut self) -> bool { let Some(p) = &mut self.props else { return false }; let mut r = p.live.as_ref().is_some_and(|l| !l.done.load(Acquire)); if let Some(s) = &p.sums { let over = s.over.load(Acquire); r |= !over; if over && p.same.is_none() && !self.wants_text { self.wants_text = true; p.same = Some(None); } } if let Some(c) = &p.copied { r = true; if c.1.elapsed().as_millis() > 1300 { p.copied = None; } } r | (p.top != p.top.clamp(0, p.most.0)) }
    /// What lies on the clipboard as text, asked for by `wants_text`.
    pub fn compare(&mut self, t: &str) { let Some(p) = &mut self.props else { return }; let Some(v) = p.sums.as_ref().and_then(|s| s.out.lock().unwrap().clone()) else { return }; p.same = Some(sum_in(t).map(|t| v.iter().find(|s| s.1 == t).map_or("", |s| s.0))); }
    /// Another program copied something.
    pub fn text_came(&mut self) { if self.props.as_ref().is_some_and(|p| p.same.is_some()) { self.wants_text = true; } }
    pub fn props_wheel(&mut self, rows: i32) { let step = self.cv.px(22.0); self.props_roll(-rows * step); }
    fn props_roll(&mut self, by: i32) { if let Some(p) = &mut self.props { p.top = (p.top + by).clamp(0, p.most.0.max(0)); } }
    /// A key for it. False: it isn't one.
    pub(super) fn props_key(&mut self, k: Key, m: Mods) -> bool {
        let Some(p) = &self.props else { return false }; let (step, page) = (self.cv.px(44.0), (p.most.1 - self.cv.px(40.0)).max(1)); match k { Key::Up => self.props_roll(-step), Key::Down => self.props_roll(step), Key::PageUp => self.props_roll(-page), Key::PageDown => self.props_roll(page), Key::Home => self.props_roll(-1_000_000), Key::End => self.props_roll(1_000_000), Key::Letter('C') if m.ctrl && !m.shift && !m.alt => self.props_does(&Act::FactsAll), _ => return false } true
    }
    pub(super) fn props_does(&mut self, a: &Act) {
        let all = if *a == Act::FactsAll { self.props_rows().map(|v| { let mut s = self.props.as_ref().unwrap().title.clone(); for (h, rows) in v { if let Some(h) = h { s += &format!("\n\n{h}"); } for r in rows { s += &format!("\n{}: {}", r.0, r.1); } } s }) } else { None }; let Some(p) = &mut self.props else { return };
        match a { Act::Fact(i) => if let Some(s) = p.values.get(*i as usize) { self.copy = Some(s.1.clone()); self.a_text = true; p.copied = Some((*i, Instant::now())); }, Act::FactsAll => { self.copy = all; self.a_text = true; p.copied = Some((u16::MAX, Instant::now())); } Act::Checks => if let Some(o) = p.one.as_ref().filter(|_| p.sums.is_none()) { p.sums = Some(Sums::start(&o.key.path, self.wake.clone())); p.top = 1_000_000; }, _ => {} }
    }
    /// All of it, under its headings. The last of each row: fine, or a warning.
    #[allow(clippy::type_complexity)]
    pub fn props_rows(&mut self) -> Option<Vec<(Option<&'static str>, Vec<(&'static str, String, bool)>)>> {
        let now = self.now; let p = self.props.as_ref()?; let mut first: Vec<(&'static str, String, bool)> = p.rows.iter().map(|r| (r.0, r.1.clone(), false)).collect(); let mut sum: Vec<(&'static str, String)> = vec![];
        if let Some(l) = &p.live { let done = l.done.load(Acquire); let n = |a: &AtomicU64| a.load(Relaxed); let (f, b) = (n(&l.files), n(&l.bytes)); let less = done && n(&l.shut) + n(&l.torn) + n(&l.blind) > 0; let least = |s: String| if less { fill!("at least {a}", a = s) } else { s };
            sum.push((tr("Size||in Properties"), least(exact(b)))); sum.push((tr("Holds||in Properties"), { let h = if p.add.0 > 0 { list::files(f) } else { fill!("{files} {folders}||3 files / in 2 folders", files = list::files(f), folders = count!("in {n} folders", n(&l.folders))) }; if done { h } else { words::list(&[&h, tr("still counting")]) } })); if !l.mute.load(Relaxed) { sum.push((tr("On the drive||in Properties"), least(list::size(n(&l.disk))))); }
            if done && n(&l.away) > 0 { sum.push((tr("Also elsewhere||in Properties"), fill!("{a} of that is somewhere else on the drive too. Deleting this wouldn't free it.", a = list::size(n(&l.away))))); }
            let c = facts::counted(l); sum.extend(facts::lines(&c, facts::MORE, now).into_iter().filter(|x| x.part == P::Inside).skip(2).map(|x| (x.what, x.says)));
            if n(&l.links) > 0 { sum.push((tr("Links||in Properties"), fill!("{n}, not counted along", n = list::number(n(&l.links))))); } if n(&l.torn) > 0 { sum.push((tr("Damaged||in Properties"), count!("{n} folders, not counted along", n(&l.torn)))); } if n(&l.shut) > 0 { sum.push((tr("Not counted||in Properties"), count!("{n} folders that Windows doesn't let you see", n(&l.shut)))); } if done { sum.push((tr("Counted in||in Properties, how long it took"), took(l))); }
        } else { sum.push((tr("Size||in Properties"), exact(p.add.1))); if p.add.0 > 1 { sum.push((tr("Holds||in Properties"), list::files(p.add.0))); } }
        let at = first.len().min(1); first.splice(at..at, sum.into_iter().map(|s| (s.0, s.1, false))); let mut v = vec![(None, first)];
        if let Some(o) = &p.one { let known = self.facts.get(&o.key); let signs = if o.signs { Some(self.facts.get(&o.sign())) } else { None }; let lines = facts::lines(known.as_deref().unwrap_or(&o.seed), facts::ALL, now);
            for part in [P::Picture, P::Camera, P::Film, P::Sound, P::Document, P::Program, P::Inside, P::Text, P::Link, P::Times, P::Drive] {
                let mut r: Vec<_> = lines.iter().filter(|l| l.part == part).map(|l| (l.what, l.says.clone(), false)).collect();
                if part == P::Program { if let Some(s) = &signs { let (w, good) = s.as_ref().map_or((tr("being looked at||a signature").to_string(), None), |k| facts::signed(k)); r.push((tr("Signature||details: of a program"), w, good == Some(false))); } } if part == P::Drive { r.push((tr("Full path||details"), o.key.path.clone(), false)); } if !r.is_empty() { v.push((Some(part.words()), r)); } }
            if let Some(s) = &p.sums { let out = s.out.lock().unwrap().clone(); let r = match out { Some(k) => { let mut r: Vec<_> = k.into_iter().map(|s| (s.0, s.1, false)).collect(); if let Some(Some(n)) = p.same { r.push((tr("Compared||details: with a checksum that was copied"), if n.is_empty() { tr("It isn't the one you copied. The file is another one, or damaged.").into() } else { fill!("It is the one you copied ({n})||a checksum", n = n) }, n.is_empty())); } else { r.push((tr("Compare||details: with a checksum that was copied"), tr("Copy the one from the page you got the file from. Kaidō says here whether it is the same.").into(), false)); } r } None if s.over.load(Acquire) => vec![(tr("Checksums||details: a heading"), tr("The file couldn't be read.").into(), true)], None => vec![(tr("Checksums||details: a heading"), { let (a, b) = (s.read.load(Relaxed), s.all.load(Relaxed)); fill!("being worked out, {n} %", n = (a as u128 * 100 / b.max(1) as u128).min(99)) }, false)] }; v.push((Some(tr("Checksums||details: a heading")), r)); } }
        Some(v)
    }
    pub fn props_in(&mut self) {
        // What its kind has to tell comes a moment later. Until then nothing is shown, so that it doesn't grow under the eyes.
        let Some(p) = &self.props else { return }; let one = p.one.as_ref().map(|o| (o.key.clone(), o.attr, o.signs, o.dir)); let young = p.since.elapsed().as_millis() < 250; if let Some((k, attr, signs, _)) = &one { let mut v = vec![(k.clone(), *attr)]; if *signs { v.push((facts::Key { of: Of::Signature, ..k.clone() }, *attr)); } self.asking.extend(v); if !cfg!(test) && young && self.facts.get(k).is_none() { return; } }
        let Some(all) = self.props_rows() else { return }; let sc = self.cv.scale; let px = move |v: f32| (v * sc).round() as i32; let full = self.cv.full(); let p = self.props.as_ref().unwrap(); let (title, place, copied, top) = (p.title.clone(), p.place.clone(), p.copied.as_ref().map(|c| c.0), p.top); let sums = p.sums.is_some();
        self.cv.tint(full, 0x05080c, 110); self.hits.clear(); if let Some(t) = &mut self.cv.told { t.clear(); } self.hits.push((full, Act::Shut)); let w = px(620.0).min(full.w - px(40.0)); let iw = w - px(48.0); let gap = px(8.0); let space = px(22.0);
        let lw = (all.iter().flat_map(|s| &s.1).map(|r| self.cv.width(BODY, r.0)).max().unwrap_or(0) + px(16.0)).clamp(px(110.0).min(iw / 3), iw * 2 / 5); let vw = iw - lw - space; let high = |s: &mut App, v: &str| s.cv.words_h(BODY, vw, 20.0, v).clamp(px(20.0), px(100.0)) + px(6.0); let label = |s: &mut App, v: &str| s.cv.words_h(BODY, lw - px(10.0), 20.0, v).clamp(px(20.0), px(60.0)) + px(6.0);
        let hs: Vec<Vec<i32>> = all.iter().map(|s| s.1.iter().map(|r| high(self, &r.1).max(label(self, r.0))).collect()).collect(); let body: i32 = hs.iter().zip(&all).map(|(h, s)| h.iter().sum::<i32>() + if s.0.is_some() { px(34.0) } else { 0 }).sum(); let (head, foot) = (px(24.0 + 36.0 + 12.0), px(14.0 + 36.0 + 20.0));
        let h = (head + body + foot).min(full.h - px(24.0)).max(head + foot + px(30.0)); let b = R::new((full.w - w) / 2, ((full.h - h) / 2).max(0), w, h); self.hits.push((b, Act::Nothing)); self.cv.pane(b, 12.0, above(), edge(), through()); let room = R::new(b.x + px(24.0), b.y + head, iw, h - head - foot); let most = (body - room.h).max(0); let top = top.clamp(0, most);
        let mut t = R::new(room.x, b.y + px(20.0), iw, px(40.0)); if let Some((k, _, _, dir)) = &one { let low = last(&k.path).to_lowercase(); let sort = if *dir { list::Sort::Folder } else { list::kind_of(&low) }; let s = px(32.0); let own = (crate::pics::signed(list::end(&low)) && !*dir).then(|| (k.path.clone(), k.time, k.size, (s, s))); self.emblem(&low, own, sort, R::new(t.x, t.y + px(4.0), s, s), tone(sort), false); t.lead(s + px(12.0)); } self.cv.text(TITLE, t, ink(), &title);
        let old = self.cv.clip(room); let mut y = room.y - top; let mut values = vec![]; for ((head, rows), hs) in all.iter().zip(&hs) { if let Some(s) = head { self.cv.text(CAP_STRONG, R::new(room.x, y + px(10.0), iw, px(20.0)), road(), s); y += px(34.0); }
            for (r, h) in rows.iter().zip(hs) { let i = values.len() as u16; values.push((r.0, r.1.clone())); if y + h > room.y && y < room.bottom() { let vr = R::new(room.x + lw, y, iw - lw, *h); self.cv.words(BODY, R::new(room.x, y, lw - px(10.0), *h), muted(), 20.0, r.0);
                let hot = self.hit(vr, Act::Fact(i)); let done = copied == Some(i); if hot || done { self.cv.round(R::new(vr.x - px(6.0), vr.y - px(3.0), vr.w + px(4.0), vr.h), 5.0, hover()); let s = px(14.0); self.cv.icon(if done { crate::path::CHECK } else { crate::path::COPY }, vr.right() - px(20.0), vr.y + px(3.0), s, if done { road() } else { muted() }); }
                let c = self.cv.clip(R::new(vr.x, vr.y, vw, *h)); self.cv.words(BODY, R::new(vr.x, vr.y, vw, *h), if r.2 { bad() } else { ink() }, 20.0, &r.1); self.cv.unclip(c); } y += h; } } self.cv.unclip(old);
        // How far down one is, and that there is more.
        if most > 0 { let k = (room.h as i64 * room.h as i64 / body.max(1) as i64).max(px(24.0) as i64) as i32; let at = room.y + ((room.h - k) as i64 * top as i64 / most as i64) as i32; self.cv.round(R::new(b.right() - px(12.0), at, px(4.0), k), 2.0, trail()); for (yes, y) in [(top > 0, room.y), (top < most, room.bottom() - 1)] { if yes { self.cv.fill(R::new(b.x + 1, y, b.w - 2, 1), line()); } } }
        let by = b.bottom() - px(20.0 + 36.0); let mut x = b.right() - px(24.0); let mut left = vec![(tr("Close"), Act::Shut, true, true)]; if let Some(p) = place { left.push((tr("What takes up the space"), Act::Space(p), false, true)); } if let Some((_, attr, _, false)) = &one { if attr & (crate::look::AWAY | safe::DIR) == 0 { left.push((tr("Checksums||details: a button"), Act::Checks, false, !sums)); } } left.push((if copied == Some(u16::MAX) { tr("Copied||on a button, for a moment") } else { tr("Copy all||details: a button") }, Act::FactsAll, false, true));
        for (s, a, strong, on) in left { let w = self.cv.width(BODY, s) + px(32.0); if x - w < b.x + px(24.0) { continue; } self.button(R::new(x - w, by, w, px(36.0)), s, a, strong, on); x -= w + gap; }
        let p = self.props.as_mut().unwrap(); p.values = values; p.most = (most, room.h); p.top = top;
    }
}
/// What a drive says of itself: its name, how it is formatted, what it is.
fn drive_says(p: &str) -> Vec<(&'static str, String)> { unsafe {
    use windows_sys::Win32::Storage::FileSystem::*; let root = safe::wide(&format!("{}\\", &p[..2])); let (mut n, mut f, mut id) = ([0u16; 261], [0u16; 64], 0u32); let mut v = vec![]; v.push((tr("It is||details: a built-in drive, a stick or the like"), match GetDriveTypeW(root.as_ptr()) { 2 => tr("a stick or card||a drive"), 3 => tr("built in or plugged in||a drive"), 4 => tr("on another PC||a drive"), 5 => tr("for discs||a drive"), _ => return vec![] }.to_string()));
    if GetVolumeInformationW(root.as_ptr(), n.as_mut_ptr(), 261, &mut id, std::ptr::null_mut(), std::ptr::null_mut(), f.as_mut_ptr(), 64) != 0 { let s = |b: &[u16]| String::from_utf16_lossy(&b[..b.iter().position(|c| *c == 0).unwrap_or(b.len())]); if !s(&n).is_empty() { v.push((tr("Name||details: of a drive"), s(&n))); } v.push((tr("Formatted as||details: NTFS or the like"), s(&f))); v.push((tr("Number||details: of a drive"), format!("{:04X}-{:04X}", id >> 16, id & 0xffff))); } v
} }

#[cfg(test)]
#[test]
fn a_checksum_among_words() { let s = "a".repeat(64); for t in [s.clone(), format!("SHA256: {s}\n"), format!("{}  Harbour.zip", s.to_uppercase()), format!("SHA256 (Harbour.zip) = {s}")] { assert_eq!(sum_in(&t).as_deref(), Some(s.as_str())); } assert!(sum_in("harbour").is_none() && sum_in(&"g".repeat(64)).is_none() && sum_in(&"a".repeat(65)).is_none() && sum_in("").is_none()); assert_eq!(sum_in(&"B".repeat(32)).unwrap(), "b".repeat(32)); }

//! What takes up the space: everything below a folder, counted with many hands at a time, and laid out as a map.
//! It only reads names and sizes. Links aren't followed. A file with several names (hard links) counts as often as it has a name, but its size only once: in each folder, and in the one above them.
use crate::{grown::{self, Past}, helper::{self, Not}, list::{self, Sort}, ntfs::{self, Found}, room, safe::{self, DIR}, work::Wake};
use std::{collections::{HashMap, HashSet}, sync::{atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering::*}, Arc, Mutex, OnceLock}, thread, time::{Duration, Instant}};

/// A file: where its name begins, how long it is, and what it takes up on the drive.
#[derive(Clone, Copy)]
pub struct File { at: u32, len: u16, pub size: u64 }
#[derive(Clone, Copy, Default)]
pub struct Dir { at: u32, len: u16, pub up: u32, pub size: u64, pub files: u32, pub dirs: u32, /** Its place in `kids` and in `own`. */ kids: (u32, u32), own: (u32, u32) }
/// Everything that was found. All names lie one after the other in one place: a drive can hold ten million.
pub struct Tree { pub v: Vec<Dir>, kids: Vec<u32>, own: Vec<File>, names: Vec<u8> }
/// The same before it is put in order. The first folder is the one that was asked for.
#[derive(Default)]
struct Raw { names: Vec<u8>, dirs: Vec<(u32, u16, u32)>, /** In which folder, and its number on the drive. */ files: Vec<(u32, u32, File)>, /** Those with several names, by number, and what they take up. */ many: HashMap<u32, u64> }
/// The number of a file that has none.
const NONE: u32 = u32::MAX;
impl Raw {
    fn name(&mut self, n: &str) -> (u32, u16) { let at = self.names.len(); if at + n.len() > u32::MAX as usize { return (0, 0); } self.names.extend(n.as_bytes()); (at as u32, n.len() as u16) }
    fn dir(&mut self, up: u32, n: &str) -> u32 { let (a, l) = self.name(n); self.dirs.push((a, l, up)); self.dirs.len() as u32 - 1 }
    fn file(&mut self, dir: u32, rec: u32, n: &str, size: u64) { let (at, len) = self.name(n); self.files.push((dir, rec, File { at, len, size })); }
    /// Puts it in order: folders from the top down, in each one the largest first. What hangs in the air is left out.
    fn tree(self) -> Tree {
        let n = self.dirs.len(); let mut first = vec![0u32; n + 1]; for (i, d) in self.dirs.iter().enumerate().skip(1) { if (d.2 as usize) < n && d.2 as usize != i { first[d.2 as usize + 1] += 1; } } for i in 0..n { first[i + 1] += first[i]; }
        let (mut to, mut kids) = (first.clone(), vec![0u32; first[n] as usize]); for (i, d) in self.dirs.iter().enumerate().skip(1) { if (d.2 as usize) < n && d.2 as usize != i { let t = &mut to[d.2 as usize]; kids[*t as usize] = i as u32; *t += 1; } }
        let (mut order, mut new) = (Vec::with_capacity(n), vec![u32::MAX; n]); let mut v: Vec<Dir> = Vec::with_capacity(n); if n > 0 { order.push(0u32); new[0] = 0; let d = self.dirs[0]; v.push(Dir { at: d.0, len: d.1, ..Default::default() }); }
        let mut i = 0; while i < order.len() { let o = order[i] as usize; let from = v.len() as u32; for k in &kids[first[o] as usize..first[o + 1] as usize] { if new[*k as usize] != u32::MAX { continue; } new[*k as usize] = v.len() as u32; order.push(*k); let d = self.dirs[*k as usize]; v.push(Dir { at: d.0, len: d.1, up: i as u32, ..Default::default() }); } v[i].kids = (from, v.len() as u32); i += 1; }
        drop((order, kids, first, to)); let m = v.len(); let mut first = vec![0u32; m + 1]; let at = |d: u32| new.get(d as usize).copied().filter(|d| *d != u32::MAX); for f in &self.files { if let Some(d) = at(f.0) { first[d as usize + 1] += 1; } } for i in 0..m { first[i + 1] += first[i]; }
        let mut own = vec![File { at: 0, len: 0, size: 0 }; first[m] as usize]; let mut to = first.clone(); let mut twice = vec![]; for (d, rec, mut f) in self.files { if let Some(d) = at(d) { if let Some(z) = (!self.many.is_empty()).then(|| self.many.get(&rec)).flatten() { f.size = *z; twice.push((rec, d, *z)); } let t = &mut to[d as usize]; own[*t as usize] = f; *t += 1; v[d as usize].size += f.size; } }
        once(&mut v, twice);
        for i in 0..m { v[i].own = (first[i], first[i + 1]); v[i].files = first[i + 1] - first[i]; }
        for i in (1..m).rev() { let (u, d) = (v[i].up as usize, v[i]); v[u].size = v[u].size.wrapping_add(d.size); v[u].files += d.files; v[u].dirs += d.dirs + 1; }
        let mut kids: Vec<u32> = (0..m as u32).collect(); for d in &v { kids[d.kids.0 as usize..d.kids.1 as usize].sort_unstable_by_key(|k| std::cmp::Reverse(v[*k as usize].size)); }
        // Sorting the files is most of the work, and every folder stands for itself.
        thread::scope(|s| { let (mut rest, mut i, mut done) = (&mut own[..], 0, 0u32); let part = rest.len() / 8 + 1; while i < m { let from = i; let start = done; while i < m && ((done - start) as usize) < part { done = v[i].own.1; i += 1; } let (a, b) = std::mem::take(&mut rest).split_at_mut((done - start) as usize); rest = b; let v = &v; s.spawn(move || for d in &v[from..i] { a[(d.own.0 - start) as usize..(d.own.1 - start) as usize].sort_unstable_by_key(|f| std::cmp::Reverse(f.size)); }); } });
        let mut names = self.names; names.shrink_to_fit(); Tree { v, kids, own, names }
    }
}
/// A file with several names is in each of its folders, and in the one above them only once. So it is taken away again there: going through its names in the order
/// of the folders, that is where the way to one meets the way to the next. Until the sums are made, a folder can have less than nothing.
fn once(v: &mut [Dir], mut twice: Vec<(u32, u32, u64)>) {
    if twice.is_empty() { return; } let m = v.len(); let mut n = vec![1u32; m]; for i in (1..m).rev() { n[v[i].up as usize] += n[i]; }
    let (mut place, mut next) = (vec![0u32; m], vec![1u32; m]); for i in 1..m { let u = v[i].up as usize; place[i] = next[u]; next[u] += n[i]; next[i] = place[i] + 1; }
    twice.sort_unstable_by_key(|t| (t.0, place[t.1 as usize])); for w in twice.windows(2) { if w[0].0 != w[1].0 { continue; } let (mut a, mut b) = (w[0].1, w[1].1); while a != b { if a > b { a = v[a as usize].up; } else { b = v[b as usize].up; } } let d = &mut v[a as usize]; d.size = d.size.wrapping_sub(w[0].2); }
}
/// Which files were met already, by their number: a bit for each, in pieces that are made when they are needed.
struct Met(Vec<OnceLock<Box<[AtomicU64]>>>);
impl Met {
    fn new() -> Met { Met((0..4096).map(|_| OnceLock::new()).collect()) }
    fn first(&self, rec: u32) -> bool { let b = self.0[rec as usize >> 20].get_or_init(|| (0..1 << 14).map(|_| AtomicU64::new(0)).collect()); let bit = 1 << (rec & 63); b[(rec as usize & 0xf_ffff) >> 6].fetch_or(bit, Relaxed) & bit == 0 }
}
/// One with several names: how many it has (if it was asked), how many of them were met, how long it is, and what it takes up.
struct Shared { links: u32, met: u32, size: u64, disk: u64 }
/// How far it is. The numbers count up while it runs.
#[derive(Default)]
pub struct Live { pub files: AtomicU64, pub folders: AtomicU64, pub bytes: AtomicU64, pub disk: AtomicU64, pub links: AtomicU64, pub shut: AtomicU64, /** Those that are damaged, not counted in `shut`. */ pub torn: AtomicU64, /** Files that could be listed, but not asked. */ pub blind: AtomicU64, /** How much of it has further names here, and was counted once. */ pub twice: AtomicU64, /** How much of it has a name elsewhere too. Only known if every file was asked. */ pub away: AtomicU64, /** This drive doesn't say what it takes up there. */ pub mute: AtomicBool, /** What the drive needs for its own lists. Known only when it was read directly. */ pub lists: AtomicU64, pub direct: AtomicBool, /** Why it couldn't be read directly: 1 the person said no, otherwise Windows' number. */ pub refused: AtomicU64, pub stop: AtomicBool, pub done: AtomicBool, pub took: AtomicU64, pub tree: Mutex<Option<Tree>>, /** An older count to compare with. */ pub past: Mutex<Option<Past>>, /** The largest file, and when something was changed last. Only known when the folders were read. */ pub big: Mutex<(u64, String)>, pub fresh: std::sync::atomic::AtomicI64 }
pub static HANDS: AtomicUsize = AtomicUsize::new(16);

/// Counts everything in these folders. With `keep` it also remembers it, for the map: then it is one folder.
pub fn count(tops: Vec<String>, keep: bool, wake: Wake) -> Arc<Live> { let l = Arc::new(Live::default()); let m = l.clone(); thread::spawn(move || { run(&tops, keep, &m); wake(); }); l }
pub fn run(tops: &[String], keep: bool, l: &Live) { walk(tops, None, keep, false, l) }
/// The same for Properties: some files of a folder can go along, and every file is asked how many names it has.
pub fn count_all(tops: Vec<String>, some: Option<(String, Vec<String>)>, wake: Wake) -> Arc<Live> { let l = Arc::new(Live::default()); let m = l.clone(); thread::spawn(move || { walk(&tops, some, false, true, &m); wake(); }); l }
pub fn walk(tops: &[String], some: Option<(String, Vec<String>)>, keep: bool, all: bool, l: &Live) {
    let t = Instant::now(); let tree = Mutex::new(Raw::default()); tree.lock().unwrap().dir(0, "");
    let (some, names) = some.map_or((None, Default::default()), |(d, n)| (Some(d), n.into_iter().collect::<HashSet<_>>())); let root = |p: &str| if p.len() == 2 { format!("{p}\\") } else { p.to_string() };
    let q = Mutex::new(tops.iter().chain(&some).enumerate().map(|(i, p)| (0u32, p.trim_end_matches('\\').to_string(), i == tops.len())).collect::<Vec<_>>()); let open = AtomicUsize::new(q.lock().unwrap().len());
    // Numbers only mean something on one and the same drive.
    let first = q.lock().unwrap().first().map(|j| j.1.clone()); let one = q.lock().unwrap().iter().all(|j| j.1.get(..2).map(str::to_lowercase) == first.as_ref().and_then(|f| f.get(..2)).map(str::to_lowercase));
    let (unit, kind) = first.and_then(|p| safe::look(&root(&p)).ok()).map_or((None, String::new()), |h| (room::unit(&h).filter(|_| one), safe::volume(&h).map_or(String::new(), |v| v.1))); l.mute.store(unit.is_none() && !kind.to_lowercase().contains("fat"), Relaxed);
    let met = Met::new(); let (many, log) = (Mutex::new(HashMap::<u32, Shared>::new()), Mutex::new(vec![]));
    thread::scope(|s| for _ in 0..HANDS.load(Relaxed) { s.spawn(|| { let mut idle = 0; let mut noted: Vec<(u32, u32, u64)> = vec![]; while open.load(Acquire) > 0 && !l.stop.load(Relaxed) {
        let Some((id, p, part)) = q.lock().unwrap().pop() else { idle += 1; if idle < 50 { thread::yield_now(); } else { thread::sleep(Duration::from_micros(100)); } continue }; idle = 0;
        let (mut dirs, mut own, mut sum, mut links) = (vec![], vec![], (0, 0, 0), vec![]); let (mut big, mut fresh) = ((l.big.lock().unwrap().0, None), 0);
        let r = safe::look(&root(&p)).and_then(|h| { let each = |e: safe::Entry| {
            if part && (e.attr & DIR != 0 || !names.contains(&String::from_utf16_lossy(e.name))) { return; }
            if safe::is_link(e.attr, e.tag) { l.links.fetch_add(1, Relaxed); } else if e.attr & DIR != 0 { dirs.push(String::from_utf16_lossy(e.name)); }
            else {
                let (mut size, mut disk, mut rec, mut n, mut again) = (e.size, e.disk, NONE, 0, false);
                if let Some(u) = unit {
                    disk = room::whole(disk, u); if (e.id & 0xffff_ffff_ffff) < NONE as u64 { rec = e.id as u32; again = !met.first(rec); }
                    // A folder can say something old about a file with several names, and nothing right about a pressed one. Those are asked themselves.
                    if all || again || e.disk < e.size { match room::by_name(&h, e.name).filter(|_| e.tag != 0x8000_0013) { Some(x) => (n, disk, size) = (x.0, room::whole(x.1, u), x.3), None => { l.blind.fetch_add(1, Relaxed); } } }
                    if rec != NONE && (again || n > 1) { links.push((rec, n, size, disk)); } if rec != NONE && !again && !all { noted.push((rec, (disk / u) as u32, size)); }
                }
                sum.0 += 1; if again { l.twice.fetch_add(disk, Relaxed); } else { sum.1 += size; sum.2 += disk; }
                fresh = fresh.max(e.time); if size > big.0 { big = (size, Some(String::from_utf16_lossy(e.name))); } if keep { own.push((String::from_utf16_lossy(e.name), rec, disk)); }
            }
        }; if unit.is_some() { safe::list_known(&h, each) } else { safe::list(&h, each) } });
        if let Err(w) = r { if w.torn() { &l.torn } else { &l.shut }.fetch_add(1, Relaxed); }
        if !links.is_empty() { let mut m = many.lock().unwrap(); for (rec, n, size, disk) in links { let s = m.entry(rec).or_insert(Shared { links: 0, met: 0, size, disk }); s.met += 1; s.links = s.links.max(n); } }
        l.fresh.fetch_max(fresh, Relaxed); if let Some(n) = big.1 { let mut b = l.big.lock().unwrap(); if big.0 > b.0 { *b = (big.0, n); } } l.files.fetch_add(sum.0, Relaxed); l.bytes.fetch_add(sum.1, Relaxed); l.disk.fetch_add(sum.2, Relaxed); l.folders.fetch_add(dirs.len() as u64, Relaxed);
        let first = if keep { let mut v = tree.lock().unwrap(); let first = v.dirs.len() as u32; for n in &dirs { v.dir(id, n); } for (n, rec, z) in &own { v.file(id, *rec, n, *z); } first } else { 0 };
        open.fetch_add(dirs.len(), AcqRel); q.lock().unwrap().extend(dirs.into_iter().enumerate().map(|(i, n)| (first + i as u32, format!(r"{p}\{n}"), false))); open.fetch_sub(1, AcqRel);
    } if !noted.is_empty() { log.lock().unwrap().push(noted); } }); });
    // The first name of such a file was counted with what its folder said. Now it is known.
    let many = many.into_inner().unwrap(); if !many.is_empty() { let u = unit.unwrap_or(1); for (rec, n, size) in log.into_inner().unwrap().into_iter().flatten() { if let Some(s) = many.get(&rec) { l.bytes.fetch_add(s.size.wrapping_sub(size), Relaxed); l.disk.fetch_add(s.disk.wrapping_sub(n as u64 * u), Relaxed); } } }
    l.away.store(many.values().filter(|s| s.met < s.links).map(|s| s.disk).sum(), Relaxed);
    if keep && !l.stop.load(Relaxed) { let mut raw = tree.into_inner().unwrap(); raw.many = many.into_iter().map(|(r, s)| (r, s.disk)).collect(); let top = raw.tree(); finish(&tops[0], top, t.elapsed(), l); } else { l.took.store(t.elapsed().as_millis() as u64, Relaxed); l.done.store(true, Release); }
}

/// Counts a whole drive by its own table. Windows asks first. If that doesn't work, `refused` says why, and nothing is counted.
pub fn count_direct(letter: char, wake: Wake) -> Arc<Live> { let l = Arc::new(Live::default()); l.direct.store(true, Relaxed); let m = l.clone(); thread::spawn(move || { direct(letter, &m); wake(); }); l }
pub fn direct(letter: char, l: &Live) {
    let mut t = None; let mut b = Gather::default();
    let most = holds(letter); let mut wrong = false; let r = helper::read(letter, |f| { t.get_or_insert_with(Instant::now); if f.disk > most { wrong = true; } if !l.stop.load(Relaxed) { b.take(f, l); } });
    // More than fits on the drive can't be true. Then the folders are counted instead.
    let r = r.and_then(|s| if wrong || l.disk.load(Relaxed) > most { Err(Not::Code(windows_sys::Win32::Foundation::ERROR_INVALID_DATA)) } else { Ok(s) });
    match r { Err(e) => { l.refused.store(match e { Not::No => 1, Not::Code(c) => (c as u64).max(2) }, Relaxed); }
        Ok(s) => { l.shut.store(s.damaged, Relaxed); if !l.stop.load(Relaxed) { return finish(&format!("{letter}:\\"), b.end(l), t.map_or(Duration::ZERO, |t| t.elapsed()), l); } } }
    l.took.store(t.map_or(0, |t| t.elapsed().as_millis() as u64), Relaxed); l.done.store(true, Release);
}
/// Hands it over together with what it was before, and only then keeps the numbers for the next time.
fn finish(top: &str, t: Tree, took: Duration, l: &Live) { let (past, keep) = grown::compare(top, l.direct.load(Relaxed), &t); *l.past.lock().unwrap() = past; *l.tree.lock().unwrap() = Some(t); l.took.store(took.as_millis() as u64, Relaxed); l.done.store(true, Release); keep(); }
/// How much fits on a drive.
fn holds(letter: char) -> u64 { let mut all = 0; if unsafe { windows_sys::Win32::Storage::FileSystem::GetDiskFreeSpaceExW(safe::wide(&format!("{letter}:\\")).as_ptr(), std::ptr::null_mut(), &mut all, std::ptr::null_mut()) } == 0 || all == 0 { u64::MAX } else { all } }
/// Puts together what comes from the drive's table: things in no order, some of them in several parts.
#[derive(Default)]
pub struct Gather { raw: Raw, /** Record number to folder. */ place: Vec<u32>, parts: HashMap<u32, Found> }
impl Gather {
    pub fn take(&mut self, f: Found, l: &Live) {
        l.lists.fetch_add(f.lists, Relaxed);
        // Everything in several parts waits until all of them are there.
        if f.part || f.more { let e = self.parts.entry(f.rec).or_default(); let whole = !f.part; e.rec = f.rec; e.size = e.size.max(f.size); e.disk += f.disk; e.names += f.names; e.link |= f.link; if whole { e.dir = f.dir; e.more = true; } e.also.extend(f.also); if !f.name.is_empty() { if e.name.is_empty() || whole { let old = (std::mem::replace(&mut e.up, f.up), std::mem::replace(&mut e.name, f.name)); if !old.1.is_empty() { e.also.push(old); } } else { e.also.push((f.up, f.name)); } } return; }
        self.put(f, l);
    }
    fn put(&mut self, f: Found, l: &Live) {
        if self.raw.dirs.is_empty() { self.raw.dir(u32::MAX, ""); } if f.name.is_empty() || f.rec == ntfs::ROOT { return; } if f.link { l.links.fetch_add(1, Relaxed); return; }
        if f.dir { let i = self.raw.dir(f.up, &f.name); let r = f.rec as usize; if self.place.len() <= r { self.place.resize(r + r / 8 + 1, u32::MAX); } self.place[r] = i; l.folders.fetch_add(1, Relaxed); }
        else { self.raw.file(f.up, f.rec, &f.name, f.disk); if !f.also.is_empty() { self.raw.many.insert(f.rec, f.disk); for (up, n) in &f.also { self.raw.file(*up, f.rec, n, f.disk); } l.twice.fetch_add(f.disk * f.also.len() as u64, Relaxed); } l.files.fetch_add(1 + f.also.len() as u64, Relaxed); l.bytes.fetch_add(f.size, Relaxed); l.disk.fetch_add(f.disk, Relaxed); }
    }
    pub fn end(mut self, l: &Live) -> Tree {
        for (_, f) in std::mem::take(&mut self.parts) { if f.more { self.put(f, l); } }
        if self.raw.dirs.is_empty() { self.raw.dir(u32::MAX, ""); } let at = |r: u32| if r == ntfs::ROOT { 0 } else { self.place.get(r as usize).copied().unwrap_or(u32::MAX) };
        for d in self.raw.dirs.iter_mut().skip(1) { d.2 = at(d.2); } for f in &mut self.raw.files { f.0 = at(f.0); } self.raw.tree()
    }
}

/// One thing in the list or on the map: a folder, a file in one, or what is too small to be drawn there.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Bit { Dir(u32), File(u32, u32), Rest(u32) }
/// A block of the map, in points of the window.
#[derive(Clone, Copy)]
pub struct Block { pub x: f32, pub y: f32, pub w: f32, pub h: f32, pub bit: Bit, pub sort: Sort, /** A folder's frame, with room for its name. */ pub frame: bool }

impl Tree {
    fn text(&self, at: u32, len: u16) -> &str { std::str::from_utf8(&self.names[at as usize..at as usize + len as usize]).unwrap_or("") }
    pub fn dir(&self, i: u32) -> &str { let d = &self.v[i as usize]; self.text(d.at, d.len) }
    fn file(&self, d: u32, i: u32) -> File { self.own[self.v[d as usize].own.0 as usize + i as usize] }
    fn called(&self, d: u32, i: u32) -> &str { let f = self.file(d, i); self.text(f.at, f.len) }
    /// The files of a folder, the largest first.
    pub fn files(&self, d: u32) -> impl Iterator<Item = (&str, u64)> { let o = self.v[d as usize].own; self.own[o.0 as usize..o.1 as usize].iter().map(|f| (self.text(f.at, f.len), f.size)) }
    /// What it takes up on the drive.
    pub fn size(&self, b: Bit) -> u64 { match b { Bit::Dir(i) => self.v[i as usize].size, Bit::File(d, i) => self.file(d, i).size, Bit::Rest(_) => 0 } }
    /// The way from the top, without the top itself.
    pub fn way(&self, b: Bit) -> String { let (mut d, mut s) = match b { Bit::Dir(i) => (i, String::new()), Bit::File(d, i) => (d, self.called(d, i).to_string()), Bit::Rest(d) => (d, String::new()) }; while d != 0 { let n = self.dir(d); s = if s.is_empty() { n.to_string() } else { format!(r"{n}\{s}") }; d = self.v[d as usize].up; } s }
    pub fn name(&self, b: Bit) -> String { match b { Bit::Dir(i) => self.dir(i).to_string(), Bit::File(d, i) => self.called(d, i).to_string(), Bit::Rest(_) => crate::words::tr("Many small ones").into() } }
    /// What lies directly in a folder, the largest first.
    pub fn within(&self, d: u32) -> Vec<Bit> { let n = &self.v[d as usize]; let mut v: Vec<Bit> = self.kids[n.kids.0 as usize..n.kids.1 as usize].iter().map(|k| Bit::Dir(*k)).chain((0..n.own.1 - n.own.0).map(|i| Bit::File(d, i))).collect(); v.sort_by_key(|b| std::cmp::Reverse(self.size(*b))); v }
    /// Lays a folder out: the area of each block is its share. `unit` is how much a point is on this screen.
    pub fn map(&self, d: u32, r: (f32, f32, f32, f32), unit: f32) -> Vec<Block> { let mut v = vec![]; self.lay(d, r, unit, 0, &mut v); v }
    fn lay(&self, d: u32, (x, y, w, h): (f32, f32, f32, f32), u: f32, deep: u32, out: &mut Vec<Block>) {
        // What lies in here under several names is drawn under each, so together that can be more than the folder takes up.
        let mut v = self.within(d); let total: u64 = v.iter().map(|b| self.size(*b)).sum(); if total == 0 || w < 2.0 || h < 2.0 { return; }
        let per = w as f64 * h as f64 / total as f64; let many = v.len(); v.truncate(v.partition_point(|b| self.size(*b) as f64 * per >= (6.0 * u * u) as f64)); let cut = v.len() < many;
        let mut sizes: Vec<f64> = v.iter().map(|b| self.size(*b) as f64 * per).collect(); if cut { let rest = w as f64 * h as f64 - sizes.iter().sum::<f64>(); if rest >= 1.0 { sizes.push(rest); v.push(Bit::Rest(d)); } }
        for (b, (x, y, w, h)) in v.iter().zip(squares(&sizes, (x, y, w, h))) { match *b {
            Bit::Dir(i) if w > 5.0 * u && h > 5.0 * u && deep < 60 => {
                let named = deep < 3 && w > 60.0 * u && h > 44.0 * u; let e = if deep < 4 { 1.0 * u } else { 0.0 }; let top = if named { 17.0 * u } else { e };
                out.push(Block { x, y, w, h, bit: *b, sort: Sort::Folder, frame: true }); self.lay(i, (x + e, y + top, w - 2.0 * e, h - top - e), u, deep + 1, out);
            }
            b => out.push(Block { x, y, w, h, bit: b, sort: match b { Bit::File(d, i) => list::kind_of(&self.called(d, i).to_lowercase()), Bit::Dir(_) => Sort::Folder, _ => Sort::Other }, frame: false }),
        } }
    }
}
/// Fills a box with areas of the given sizes, largest first, each as close to a square as it gets.
fn squares(v: &[f64], (x, y, w, h): (f32, f32, f32, f32)) -> Vec<(f32, f32, f32, f32)> {
    let (mut x, mut y, mut w, mut h) = (x as f64, y as f64, w as f64, h as f64); let (mut out, mut i) = (Vec::with_capacity(v.len()), 0);
    while i < v.len() {
        let side = w.min(h).max(0.01); let worst = |sum: f64, max: f64, min: f64| (side * side * max / (sum * sum)).max(sum * sum / (side * side * min.max(1e-9)));
        let (mut n, mut sum) = (1, v[i]); while i + n < v.len() && worst(sum + v[i + n], v[i], v[i + n]) <= worst(sum, v[i], v[i + n - 1]) { sum += v[i + n]; n += 1; }
        let deep = if i + n == v.len() { if w >= h { w } else { h } } else { (sum / side).min(if w >= h { w } else { h }) }; let mut at = 0.0;
        for s in &v[i..i + n] { let long = s / sum * side; out.push(if w >= h { (x as f32, (y + at) as f32, deep as f32, long as f32) } else { ((x + at) as f32, y as f32, long as f32, deep as f32) }); at += long; }
        if w >= h { x += deep; w -= deep; } else { y += deep; h -= deep; } i += n;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*; use crate::safe_test::ground; use std::fs;
    #[test]
    fn counts_and_lays_out() {
        let (_g, d) = ground("space"); let mut all = 0; for i in 0..30usize { let p = d.join(format!("f{}", i % 5)).join(format!("g{i}")); fs::create_dir_all(&p).unwrap(); for k in 0..20 { let n = (i * 700 + k * 90) % 20000; fs::write(p.join(format!("x{k}.{}", ["png", "txt", "mp4"][k % 3])), vec![0u8; n]).unwrap(); all += n as u64; } } fs::write(d.join("top.zip"), vec![0u8; 50_000]).unwrap(); all += 50_000;
        assert!(std::process::Command::new("cmd").args(["/c", "mklink", "/J"]).arg(d.join("f1").join("round and round")).arg(&d).output().unwrap().status.success());
        let l = Live::default(); run(&[d.to_str().unwrap().into()], true, &l); let n = |a: &AtomicU64| a.load(Relaxed); assert_eq!((n(&l.files), n(&l.folders), n(&l.bytes), n(&l.links), n(&l.shut)), (601, 35, all, 1, 0)); assert!(n(&l.disk) >= all - 601 * 700);
        let t = l.tree.lock().unwrap().take().unwrap(); let all = n(&l.disk); assert_eq!((t.v[0].size, t.v[0].files, t.v[0].dirs), (all, 601, 35)); let w = t.within(0); assert_eq!(w.len(), 6); assert!(w.windows(2).all(|p| t.size(p[0]) >= t.size(p[1]))); assert_eq!(w.iter().map(|b| t.size(*b)).sum::<u64>(), all);
        for i in 1..t.v.len() as u32 { assert!(d.join(t.way(Bit::Dir(i))).is_dir()); }
        // The map: nothing sticks out, nothing overlaps, and an area is as large as its share.
        let m = t.map(0, (10.0, 20.0, 800.0, 500.0), 1.0); let leaf: Vec<_> = m.iter().filter(|b| !b.frame).collect(); assert!(leaf.len() > 300); for b in &m { assert!(b.x >= 9.9 && b.y >= 19.9 && b.x + b.w <= 810.1 && b.y + b.h <= 520.1 && b.w > 0.0 && b.h > 0.0); }
        for (i, a) in leaf.iter().enumerate() { for b in &leaf[..i] { assert!(a.x + a.w <= b.x + 0.05 || b.x + b.w <= a.x + 0.05 || a.y + a.h <= b.y + 0.05 || b.y + b.h <= a.y + 0.05); } }
        let z = m.iter().find(|b| matches!(b.bit, Bit::File(0, _))).unwrap(); assert!((z.w as f64 * z.h as f64 / 400_000.0 - 50_000.0 / all as f64).abs() < 0.001); assert!(t.map(0, (0.0, 0.0, 1.0, 1.0), 1.0).is_empty());
        // Only counted: the same numbers. A folder that isn't there is said to be shut.
        let l = Live::default(); run(&[d.join("f0").to_str().unwrap().into(), d.join("f1").to_str().unwrap().into(), d.join("none").to_str().unwrap().into()], false, &l); assert_eq!((n(&l.files), n(&l.folders), n(&l.shut)), (240, 12, 1)); assert!(l.tree.lock().unwrap().is_none());
    }
    /// From the drive's table: in any order, in parts, with links, names twice, and what hangs in the air.
    #[test]
    fn puts_a_table_together() {
        let f = |rec, up, name: &str, size, disk| Found { rec, up, name: name.into(), size, disk, names: 1, ..Default::default() }; let d = |rec, up, name: &str| Found { dir: true, lists: 4096, ..f(rec, up, name, 0, 0) }; let l = Live::default(); let mut g = Gather::default();
        let mut v = vec![d(5, 5, "."), d(40, 5, "Harbour"), d(41, 40, "写真"), d(30, 41, "Deep"), f(50, 30, "a.png", 5000, 8192), f(51, 40, "b.txt", 5, 0), f(52, 5, "c.bin", 100_000, 102_400), Found { link: true, ..d(53, 40, "way") }, f(54, 999, "lost.txt", 9, 4096), Found { names: 2, ..f(55, 41, "twice.jpg", 4000, 4096) }];
        // One in three parts: its name in one, its size in another. The part comes before or after the whole.
        v.extend([Found { rec: 60, part: true, disk: 40_960, size: 40_000, ..Default::default() }, Found { rec: 60, more: true, disk: 8192, ..Default::default() }, Found { part: true, ..f(60, 41, "large.mp4", 0, 0) }]);
        let mut x = 7u64; for _ in 0..50 { for i in (1..v.len()).rev() { x = x.wrapping_mul(0x5851_f42d_4c95_7f2d).wrapping_add(1); v.swap(i, (x >> 33) as usize % (i + 1)); } let (l, mut g) = (Live::default(), Gather::default()); for f in &v { g.take(f.clone(), &l); } let t = g.end(&l); assert_eq!((t.v[0].files, t.v[0].dirs, t.v[0].size), (5, 3, 8192 + 102_400 + 4096 + 49_152)); assert_eq!((l.links.load(Relaxed), l.lists.load(Relaxed)), (1, 5 * 4096)); }
        for f in v { g.take(f, &l); } let t = g.end(&l); let w = t.within(0); assert_eq!(w.iter().map(|b| t.name(*b)).collect::<Vec<_>>(), ["c.bin", "Harbour"]); let h = t.within(0)[1]; let Bit::Dir(h) = h else { panic!() }; let p = t.within(h); assert_eq!(p.iter().map(|b| t.way(*b)).collect::<Vec<_>>(), [r"Harbour\写真", r"Harbour\b.txt"]); let Bit::Dir(p) = p[0] else { panic!() }; assert_eq!(t.within(p).iter().map(|b| (t.name(*b), t.size(*b))).collect::<Vec<_>>(), [("large.mp4".to_string(), 49_152), ("Deep".into(), 8192), ("twice.jpg".into(), 4096)]);
        // Nothing at all, and folders that lie in each other: no endless walk.
        assert_eq!(Gather::default().end(&Live::default()).v.len(), 1); let mut g = Gather::default(); for f in [d(70, 71, "a"), d(71, 70, "b"), f(72, 70, "c", 1, 1)] { g.take(f, &Live::default()); } let t = g.end(&Live::default()); assert_eq!((t.v.len(), t.v[0].files), (1, 0));
    }
}

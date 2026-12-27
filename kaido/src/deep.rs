//! Finding in all folders below. The names are read once, with many hands at a time; after that every letter typed only goes through memory.
//! It only reads names. Links aren't followed, and what Windows doesn't let anybody see is left out.
use crate::{list::Row, safe::{self, DIR}, work::Wake};
use std::{sync::{atomic::{AtomicBool, AtomicUsize, Ordering::*}, Arc, Mutex}, thread, time::Duration};
use windows_sys::Win32::Storage::FileSystem::{FILE_ATTRIBUTE_HIDDEN, FILE_ATTRIBUTE_SYSTEM};

pub struct Found { dir: Arc<str>, name: Box<str>, /** Empty if it is the same. */ low: Box<str>, size: u64, time: i64, attr: u32, tag: u32, odd: bool }
impl Found {
    fn low(&self) -> &str { if self.low.is_empty() { &self.name } else { &self.low } }
    fn fits(&self, words: &[&str]) -> bool { let l = self.low(); words.iter().all(|w| { let k = w.strip_prefix('*').unwrap_or(w); if k.len() > 1 && k.starts_with('.') { self.attr & DIR == 0 && l.ends_with(k) } else { l.contains(k) } }) }
    fn row(&self) -> Row { Row::below(&self.dir, &self.name, self.size, self.time, self.attr, self.tag, self.odd) }
}
#[derive(Default)]
struct Shared { new: Mutex<Vec<Found>>, stop: AtomicBool, done: AtomicBool, full: AtomicBool, count: AtomicUsize, torn: AtomicUsize }
/// Everything below one folder, and which of it fits.
pub struct Deep { s: Arc<Shared>, all: Vec<Found>, fit: Vec<u32>, ask: String }
/// More than this is never kept: enough for a full drive, and a limit for the memory.
const MOST: usize = 4_000_000;
/// More rows than this are never shown at once.
pub const ROWS: usize = 50_000;

impl Deep {
    pub fn start(top: &str, ask: &str, wake: Wake) -> Deep {
        let s = Arc::new(Shared::default()); let (s2, top) = (s.clone(), top.trim_end_matches('\\').to_string());
        thread::spawn(move || { walk(&top, &s2); s2.done.store(true, Release); wake(); });
        Deep { s, all: vec![], fit: vec![], ask: ask.to_lowercase() }
    }
    pub fn done(&self) -> bool { self.s.done.load(Acquire) && self.s.new.lock().unwrap().is_empty() }
    /// So many folders are damaged, so what is in them isn't there.
    pub fn torn(&self) -> usize { self.s.torn.load(Relaxed) }
    pub fn full(&self) -> bool { self.s.full.load(Relaxed) }
    /// How many fit, out of how many.
    pub fn count(&self) -> (usize, usize) { (self.fit.len(), self.all.len()) }
    /// Takes in what was found since. Gives the rows that fit, as long as there is room for them.
    pub fn pull(&mut self) -> Option<Vec<Row>> {
        let new = std::mem::take(&mut *self.s.new.lock().unwrap()); if new.is_empty() { return None; }
        let (from, had) = (self.all.len(), self.fit.len()); self.all.extend(new); let f = self.sift(from); self.fit.extend(f); Some(self.rows(had))
    }
    pub fn ask(&mut self, ask: &str) -> Vec<Row> { self.ask = ask.to_lowercase(); self.fit = self.sift(0); self.rows(0) }
    fn rows(&self, from: usize) -> Vec<Row> { self.fit.iter().take(ROWS).skip(from).map(|i| self.all[*i as usize].row()).collect() }
    fn sift(&self, from: usize) -> Vec<u32> {
        let words: Vec<&str> = self.ask.split_whitespace().collect(); if words.is_empty() { return vec![]; } let v = &self.all[from..]; let part = v.len().div_ceil(8).max(5000);
        thread::scope(|s| { let words = &words; let h: Vec<_> = v.chunks(part).enumerate().map(|(k, c)| s.spawn(move || c.iter().enumerate().filter(|(_, f)| f.fits(words)).map(|(i, _)| (from + k * part + i) as u32).collect::<Vec<_>>())).collect(); h.into_iter().flat_map(|h| h.join().unwrap_or_default()).collect() })
    }
}
impl Drop for Deep { fn drop(&mut self) { self.s.stop.store(true, Release); } }

fn walk(top: &str, s: &Shared) {
    let q = Mutex::new(vec![Arc::<str>::from("")]); let open = AtomicUsize::new(1);
    thread::scope(|t| for _ in 0..8 { t.spawn(|| { safe::calm(); while open.load(Acquire) > 0 && !s.stop.load(Relaxed) {
        let Some(d) = q.lock().unwrap().pop() else { thread::sleep(Duration::from_micros(200)); continue };
        let (mut new, mut dirs) = (vec![], vec![]);
        let r = safe::look(&if d.is_empty() { format!("{top}\\") } else { format!(r"{top}\{d}") }).and_then(|h| safe::list(&h, |e| {
            const OWN: u32 = FILE_ATTRIBUTE_HIDDEN | FILE_ATTRIBUTE_SYSTEM; if e.attr & OWN == OWN { return; }
            let t = String::from_utf16(e.name); let odd = t.is_err(); let name = t.unwrap_or_else(|_| String::from_utf16_lossy(e.name)); let low = name.to_lowercase();
            if e.attr & DIR != 0 && !safe::is_link(e.attr, e.tag) && !odd { dirs.push(Arc::<str>::from(if d.is_empty() { name.clone() } else { format!(r"{d}\{name}") })); }
            new.push(Found { dir: d.clone(), low: if low == name { "".into() } else { low.into() }, name: name.into(), size: e.size, time: e.time, attr: e.attr, tag: e.tag, odd });
        })); if r.is_err_and(|w| w.torn()) { s.torn.fetch_add(1, Relaxed); }
        if s.count.fetch_add(new.len(), Relaxed) > MOST { s.full.store(true, Relaxed); s.stop.store(true, Release); }
        open.fetch_add(dirs.len(), AcqRel); q.lock().unwrap().extend(dirs); s.new.lock().unwrap().extend(new); open.fetch_sub(1, AcqRel);
    } }); });
}

//! Listens for the file search while nobody searches. Windows only remembers the last changes of a drive (32 MB of notes on most PCs, which a busy drive fills within
//! an hour or two). Whoever asks later than that has to read the whole drive again: minutes of work. So the menu notes the numbers of the folders in which something
//! changed since the list was kept, and the next search reads only those. As Kaidō does it, in a file of our own in our own folder.
//!
//! Only numbers are noted, no names, and they never leave this PC. A drive is only asked for a moment, so it can always be taken out.
use crate::names::{self, Sum};
use std::{collections::HashSet, fs, io::Read, path::{Path, PathBuf}, sync::{Condvar, Mutex}, time::{Duration, Instant}};

/// More changed folders than this, and reading the drive again is just as quick.
const MOST: usize = 400_000;
/// So many, and it is worth keeping the list anew.
pub const MANY: usize = 20_000;
const MAGIC: &[u8] = b"Noren heard 1\n\0\0";
struct Heard { letter: char, /** Which journal. */ id: u64, /** Where the kept list ends, and how far has been listened. */ base: i64, at: i64, dirs: HashSet<u64>, /** As far as it is written down. */ kept: i64, /** How much the journal holds. */ room: i64 }
#[derive(Default)]
struct Ear { v: Vec<Heard>, on: bool, over: bool }
static EAR: Mutex<Ear> = Mutex::new(Ear { v: vec![], on: false, over: false }); static TURN: Condvar = Condvar::new();

fn file(home: &Path, c: char) -> PathBuf { names::file(home, c).with_extension("heard") }
/// Which journal a kept list belongs to, and where it ends. Reads only its beginning.
fn head(lists: &Path, c: char) -> Option<(u64, i64)> { let mut b = [0u8; 64]; fs::File::open(names::file(lists, c)).ok()?.read_exact(&mut b).ok()?; let h: Vec<u64> = names::back(b.strip_prefix(names::MAGIC)?); (h[0] == c as u64 && h[1] != 0 && h[2] != 0).then_some((h[1], h[2] as i64)) }
/// What is written down: which journal, from where, how far, and the folders. None if it is damaged.
fn read(home: &Path, c: char) -> Option<(u64, i64, i64, HashSet<u64>)> { let b = fs::read(file(home, c)).ok()?; let (b, s) = b.split_at_checked(b.len().checked_sub(8)?)?; let mut sum = Sum::new(); sum.add(b); if sum.0.to_le_bytes() != s { return None; } let v: Vec<u64> = names::back(b.strip_prefix(MAGIC)?); (v.len() >= 4 && v[0] == c as u64).then(|| (v[1], v[2] as i64, v[3] as i64, v[4..].iter().copied().collect())) }
/// What changed since the list that ends at `at`: the folders, and how far that goes. What changed since an earlier point holds all that changed since a later one.
/// None: nobody listened, or something was missed.
pub fn noted(home: &Path, c: char, id: u64, at: i64) -> Option<(HashSet<u64>, i64)> { read(home, c).filter(|r| r.0 == id && r.1 <= at && at <= r.2).map(|r| (r.3, r.2)) }
/// So many folders are noted that the list is worth keeping anew.
pub fn many(home: &Path, c: char) -> bool { read(home, c).is_some_and(|r| r.3.len() > MANY) }

impl Heard {
    fn new(letter: char, id: u64, at: i64) -> Heard { Heard { letter, id, base: at, at, dirs: HashSet::new(), kept: 0, room: 32 << 20 } }
    /// Goes on from what was noted last time, if that goes with the list that is there. Otherwise it begins where the list ends.
    fn load(lists: &Path, home: &Path, c: char) -> Option<Heard> { let (id, at) = head(lists, c)?; let mut n = Heard::new(c, id, at); if let Some((_, base, to, dirs)) = read(home, c).filter(|r| r.0 == id && r.1 <= at && at <= r.2) { n.base = base; n.at = to; n.kept = to; n.dirs = dirs; } Some(n) }
    fn save(&mut self, home: &Path) {
        if self.kept == self.at { return; } let mut b = MAGIC.to_vec(); b.extend_from_slice(names::raw(&[self.letter as u64, self.id, self.base as u64, self.at as u64])); let v: Vec<u64> = self.dirs.iter().copied().collect(); b.extend_from_slice(names::raw(&v)); let mut s = Sum::new(); s.add(&b); b.extend_from_slice(&s.0.to_le_bytes());
        let p = file(home, self.letter); let q = p.with_extension("heard new"); let _ = fs::create_dir_all(p.parent().unwrap()); if fs::write(&q, b).is_ok() && fs::rename(&q, p).is_ok() { self.kept = self.at; }
    }
    /// Listens on. How much was new; None if something was missed, then only reading the drive again helps.
    fn listen(&mut self) -> Option<i64> {
        // A drive that is taken out, or another one with its letter: nothing is lost by that.
        let Ok(h) = names::top_of(self.letter) else { return Some(0) }; let Some(j) = names::journal(&h) else { return Some(0) }; if j.UsnJournalID != self.id { return Some(0); }
        self.room = (j.MaximumSize as i64).max(1 << 20); if j.NextUsn <= self.at { return Some(0); } let was = self.at; self.dirs.extend(names::since(&h, self.id, &mut self.at)?); (self.dirs.len() <= MOST).then_some(self.at - was)
    }
}
/// One round over all drives that have a list. How long until the next one: soon where much is going on, so that no journal runs over.
fn round(e: &mut Ear, lists: &Path, home: &Path, since: Duration) -> Duration {
    let mut next = 10.0f64;
    for c in 'A'..='Z' {
        let i = e.v.iter().position(|h| h.letter == c); let Some((id, at)) = head(lists, c) else { if let Some(i) = i { e.v.remove(i); } continue };
        // A newer list was kept, by us or by Kaidō: from its end on it is listened anew. If the journal doesn't reach back there, what was heard so far still holds for it.
        let mut new = match i { None => Heard::load(lists, home, c), Some(i) if e.v[i].id != id || at > e.v[i].base || at < e.v[i].base => Some(Heard::new(c, id, at)), Some(_) => None };
        let fits = |h: &Heard| h.id == id && h.base <= at && at <= h.at;
        let mut n = None; if let Some(h) = &mut new { n = h.listen(); if n.is_none() && i.is_some_and(|i| fits(&e.v[i])) { new = None; } }
        if let Some(h) = new { match i { Some(i) => e.v[i] = h, None => e.v.push(h) } } else if let Some(i) = i { n = e.v[i].listen(); }
        let Some(i) = e.v.iter().position(|h| h.letter == c) else { continue };
        // Missed: it waits, with nothing to tell, until there is a newer list.
        let Some(n) = n else { let h = &mut e.v[i]; h.dirs = HashSet::new(); h.at = i64::MIN; let _ = fs::remove_file(file(home, c)); continue };
        let h = &mut e.v[i]; if n > 0 { next = next.min(since.as_secs_f64().max(0.5) * (h.room / 8) as f64 / n as f64); } /* The search is a program of its own and reads what is written down; the last quarter it learns from the journal. */ if h.kept == 0 || h.at - h.kept > h.room / 4 { h.save(home); }
    }
    Duration::from_secs_f64(next.max(2.0))
}
static WANTED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
/// Whether to listen. From the first yes on, until the menu ends.
pub fn listen(on: bool) {
    // Not on the thread that asks: a round may be waiting for a drive that sleeps, and holds the lock meanwhile.
    WANTED.store(on, std::sync::atomic::Ordering::SeqCst); std::thread::spawn(|| {
        let on = WANTED.load(std::sync::atomic::Ordering::SeqCst); let mut e = lock(); let first = on && !e.on; e.on = on; if !on { e.v.clear(); } drop(e); TURN.notify_all(); if !first { return; }
        crate::disk::calm(); let home = crate::home(); let mut e = lock(); /* As long ago as it takes to count as rested. */ let mut since = Duration::from_secs(20);
        loop { if e.over || !e.on { return; } let wait = round(&mut e, &crate::find::lists(), &home, since); let last = Instant::now(); e = TURN.wait_timeout_while(e, wait, |e| !e.over && e.on).unwrap_or_else(|e| e.into_inner()).0; since = last.elapsed(); }
    });
}
fn lock() -> std::sync::MutexGuard<'static, Ear> { EAR.lock().unwrap_or_else(|e| e.into_inner()) }
/// The menu ends: what was heard is written down. If a drive keeps it waiting, the end doesn't.
pub fn end() { let (t, r) = std::sync::mpsc::channel(); std::thread::spawn(move || { finish(); let _ = t.send(()); }); let _ = r.recv_timeout(Duration::from_millis(1500)); }
fn finish() { let mut e = lock(); e.over = true; if e.on { let home = crate::home(); for h in e.v.iter_mut().filter(|h| h.at != i64::MIN) { h.save(&home); } } drop(e); TURN.notify_all(); }

/// For the tests: a listener that was just started, one round of it, and one whose journal ran over.
#[cfg(test)]
pub struct Trial(Ear);
#[cfg(test)]
impl Trial {
    pub fn new() -> Trial { Trial(Ear { v: vec![], on: true, over: false }) }
    pub fn round(&mut self, lists: &Path, home: &Path) -> usize { round(&mut self.0, lists, home, Duration::from_secs(1)); self.0.v.iter().map(|h| h.dirs.len()).sum() }
    pub fn missed(&mut self) { for h in &mut self.0.v { h.at = 8; } }
    pub fn end(&mut self, home: &Path) { for h in &mut self.0.v { h.save(home); } }
}

#[cfg(test)]
mod tests {
    use super::*; use crate::names::{follow, tests::{ask, made, read as walked, right}, Names}; use std::sync::RwLock;
    /// Nobody searches for a long time, and Windows' journal doesn't reach back any more: what was noted meanwhile is enough.
    #[test]
    fn heard_while_nobody_searched() {
        let d = made("heard"); for i in 0..20 { fs::create_dir_all(d.join(format!("set {i}/Deep"))).unwrap(); fs::write(d.join(format!("set {i}/Deep/item.txt")), "x").unwrap(); }
        let settled = || { let l = RwLock::new(walked(&d)); follow(&l).unwrap(); l.into_inner().unwrap() };
        let (lists, home) = (crate::home().join("heard lists"), crate::home().join("heard notes")); let n = settled(); n.save(&lists).unwrap(); let c = n.letter; let (j, first) = n.upto();
        let mut e = Trial::new(); e.round(&lists, &home); assert!(noted(&home, c, j, first).is_some(), "the first round is written down");
        fs::write(d.join("set 1/later.txt"), "x").unwrap(); fs::remove_dir_all(d.join("set 2")).unwrap(); fs::rename(d.join("set 3"), d.join("called anew")).unwrap(); assert!(e.round(&lists, &home) > 0); e.end(&home);
        // As if the journal began after that: only the notes know of it.
        let (dirs, at) = noted(&home, c, j, first).unwrap(); assert!(!dirs.is_empty() && at > first); let mut m = Names::load(&lists, c).unwrap(); m.hear(noted(&home, c, j, first)); assert_eq!(m.upto().1, at); let l = RwLock::new(m); follow(&l).unwrap(); let m = l.into_inner().unwrap(); right(&m, &d); assert_eq!(ask(&m, "later"), ["later.txt"]);
        // Started again it goes on from its notes. A newer list: what is noted begins anew.
        let mut e = Trial::new(); e.round(&lists, &home); m.save(&lists).unwrap(); e.round(&lists, &home); e.end(&home); assert!(noted(&home, c, j, first).is_none() && noted(&home, c, j, m.upto().1).is_some());
        // Something was missed: nothing is told rather than something wrong. The next list helps.
        e.missed(); e.round(&lists, &home); assert!(noted(&home, c, j, m.upto().1).is_none()); let n = settled(); n.save(&lists).unwrap(); e.round(&lists, &home); assert!(noted(&home, c, j, n.upto().1).is_some());
    }
    #[test]
    fn what_was_noted_is_read_again_or_not_at_all() {
        let d = crate::home().join("ear a"); let mut h = Heard::new('Q', 7, 100); h.at = 500; h.dirs = (1..50).collect(); h.save(&d);
        assert_eq!(noted(&d, 'Q', 7, 100), Some(((1..50).collect(), 500))); assert!(noted(&d, 'Q', 7, 300).is_some() && noted(&d, 'Q', 7, 500).is_some()); for (id, at) in [(8, 100), (7, 99), (7, 501)] { assert_eq!(noted(&d, 'Q', id, at), None); } assert!(noted(&d, 'R', 7, 100).is_none() && !many(&d, 'Q'));
        let f = file(&d, 'Q'); let good = fs::read(&f).unwrap(); for i in 0..good.len() { let mut b = good.clone(); b[i] ^= 4; fs::write(&f, &b).unwrap(); assert!(noted(&d, 'Q', 7, 100).is_none(), "{i}"); } fs::write(&f, &good[..good.len() / 2]).unwrap(); assert!(noted(&d, 'Q', 7, 100).is_none()); fs::write(&f, "").unwrap(); assert!(noted(&d, 'Q', 7, 100).is_none());
    }
}

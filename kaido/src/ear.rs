//! Listens for the search while nobody searches. Windows only remembers the last changes of a drive (32 MB of notes on most PCs, which a busy
//! drive fills within an hour). Whoever asks later than that has to read the whole drive again. So as long as Kaidō runs, it notes the numbers of
//! the folders in which something changed since its list was kept, and the next search reads only those.
//!
//! Only numbers are noted, no names. They lie beside the list, and never leave this PC. A drive is only asked for a moment, so it can always be taken out.
use crate::names::{self, Sum};
use std::{collections::HashSet, fs, io::Read, path::{Path, PathBuf}, sync::{Condvar, Mutex}, time::{Duration, Instant}};

/// More changed folders than this, and reading the drive again is just as quick.
const MOST: usize = 400_000;
/// So many, and it is worth keeping the list anew.
pub const MANY: usize = 20_000;
const MAGIC: &[u8] = b"Kaido heard 1\n\0\0";
struct Heard { letter: char, /** Which journal. */ id: u64, /** Where the kept list ends, and how far has been listened. */ base: i64, at: i64, dirs: HashSet<u64>, /** As far as it is written down. */ kept: i64, /** How much the journal holds. */ room: i64 }
#[derive(Default)]
struct Ear { home: PathBuf, v: Vec<Heard>, on: bool, over: bool }
static EAR: Mutex<Option<Ear>> = Mutex::new(None); static TURN: Condvar = Condvar::new();
fn with<T>(f: impl FnOnce(&mut Ear) -> T) -> T { f(EAR.lock().unwrap_or_else(|e| e.into_inner()).get_or_insert_default()) }

fn file(home: &Path, c: char) -> PathBuf { names::file(home, c).with_extension("heard") }
/// Which journal a kept list belongs to, and where it ends. Reads only its first line.
fn head(home: &Path, c: char) -> Option<(u64, i64)> { let mut b = [0u8; 64]; fs::File::open(names::file(home, c)).ok()?.read_exact(&mut b).ok()?; let h: Vec<u64> = names::back(b.strip_prefix(names::MAGIC)?); (h[0] == c as u64 && h[1] != 0 && h[2] != 0).then_some((h[1], h[2] as i64)) }

/// Noren keeps its lists in the same files, so a list may be newer than the one from which on was listened. What changed since an earlier point holds all that changed since a later one, as long as it was heard that far.
fn fits(base: i64, at: i64, heard: i64) -> bool { base <= at && at <= heard }
impl Heard {
    fn new(letter: char, id: u64, at: i64) -> Heard { Heard { letter, id, base: at, at, dirs: HashSet::new(), kept: at, room: 32 << 20 } }
    /// What was noted last time, if it goes with the list that is there. Damaged or not: otherwise it begins where the list ends.
    fn load(home: &Path, c: char) -> Option<Heard> {
        let (id, at) = head(home, c)?; let mut n = Heard::new(c, id, at); let read = || { let b = fs::read(file(home, c)).ok()?; let (b, s) = b.split_at_checked(b.len().checked_sub(8)?)?; let mut sum = Sum::new(); sum.add(b); if sum.0.to_le_bytes() != s { return None; } let v: Vec<u64> = names::back(b.strip_prefix(MAGIC)?); (v.len() >= 4 && v[..2] == [c as u64, id] && fits(v[2] as i64, at, v[3] as i64)).then_some(v) };
        if let Some(v) = read() { n.base = v[2] as i64; n.at = v[3] as i64; n.kept = n.at; n.dirs = v[4..].iter().copied().collect(); } Some(n)
    }
    fn save(&mut self, home: &Path) { if self.kept == self.at { return; } self.kept = self.at; let mut b = MAGIC.to_vec(); b.extend_from_slice(names::raw(&[self.letter as u64, self.id, self.base as u64, self.at as u64])); let v: Vec<u64> = self.dirs.iter().copied().collect(); b.extend_from_slice(names::raw(&v)); let mut s = Sum::new(); s.add(&b); b.extend_from_slice(&s.0.to_le_bytes()); let p = file(home, self.letter); let q = p.with_extension("heard new"); if fs::write(&q, b).is_ok() { let _ = fs::rename(q, p); } }
    /// Listens on. How much was new; None if something was missed, then only reading the drive again helps.
    fn listen(&mut self) -> Option<i64> {
        // A drive that is taken out, or another one with its letter: nothing is lost by that.
        let Some(h) = names::top_of(self.letter).ok() else { return Some(0) }; let Some(j) = names::journal(&h) else { return Some(0) }; if j.UsnJournalID != self.id { return Some(0); }
        self.room = (j.MaximumSize as i64).max(1 << 20); if j.NextUsn <= self.at { return Some(0); } let was = self.at;
        let Some(v) = names::since(&h, self.id, &mut self.at) else { self.at = was; /* Taken out this very moment: nothing was missed. */ return if names::top_of(self.letter).ok().as_ref().and_then(names::journal).is_some_and(|j| j.UsnJournalID == self.id) { None } else { Some(0) }; }; self.dirs.extend(v); (self.dirs.len() <= MOST).then_some(self.at - was)
    }
}
/// One round over all drives that have a list. How long until the next one: soon where much is going on, so that no journal runs over.
fn round(e: &mut Ear, since: Duration) -> Duration {
    let mut next = 20.0f64; let home = e.home.clone(); e.v.retain_mut(|h| match h.listen() { Some(n) => { if n > 0 { next = next.min(since.as_secs_f64().max(0.5) * (h.room / 8) as f64 / n as f64); } /* After a crash it goes on from there. */ if h.at - h.kept > h.room / 4 { h.save(&home); } true } None => { let _ = fs::remove_file(file(&home, h.letter)); false } }); Duration::from_secs_f64(next.max(2.0))
}
/// From now on, until Kaidō ends.
pub fn start(home: &Path) {
    let first = with(|e| { e.home = home.into(); !std::mem::replace(&mut e.on, true) }); if !first { return; } let home = home.to_path_buf();
    std::thread::spawn(move || {
        crate::safe::calm(); let v: Vec<Heard> = ('A'..='Z').filter_map(|c| Heard::load(&home, c)).collect(); let mut e = EAR.lock().unwrap_or_else(|e| e.into_inner()); if let Some(e) = e.as_mut() { for h in v { if !e.v.iter().any(|o| o.letter == h.letter) { e.v.push(h); } } } /* Not a time before now: right after the PC was switched on there is none. */ let mut last: Option<Instant> = None;
        loop { let Some(x) = e.as_mut() else { return }; if x.over { return; } let wait = round(x, last.map_or(Duration::from_secs(20), |l| l.elapsed())); last = Some(Instant::now()); e = TURN.wait_timeout_while(e, wait, |e| e.as_ref().is_some_and(|e| !e.over)).unwrap_or_else(|e| e.into_inner()).0; }
    });
}
/// Kaidō ends: what was heard is written down.
pub fn end() { with(|e| { e.over = true; let home = e.home.clone(); if e.on { for h in &mut e.v { h.save(&home); } } }); TURN.notify_all(); }
/// What changed since the kept list, which ends at `at` (perhaps a little more): the folders, and how far that goes. None: nobody listened, or something was missed.
pub fn heard(c: char, id: u64, at: i64) -> Option<(HashSet<u64>, i64)> { with(|e| e.v.iter().find(|h| h.letter == c && h.id == id && fits(h.base, at, h.at)).map(|h| (h.dirs.clone(), h.at))) }
/// How many folders the kept list is behind. None: nobody listens.
pub fn behind(c: char) -> Option<usize> { with(|e| if e.on { e.v.iter().find(|h| h.letter == c).map(|h| h.dirs.len()) } else { None }) }
/// A list was kept that ends at `at`. From there on it is listened anew.
pub fn anew(c: char, id: u64, at: i64) { with(|e| { e.v.retain(|h| h.letter != c); if !e.on { return; } let _ = fs::remove_file(file(&e.home, c)); if id != 0 && at != 0 { e.v.push(Heard::new(c, id, at)); } }) }

/// For the tests: as if Kaidō had just been started, one round at once, and as if a journal had run over.
#[cfg(test)]
pub fn again(home: &Path) { *EAR.lock().unwrap() = Some(Ear { home: home.into(), v: ('A'..='Z').filter_map(|c| Heard::load(home, c)).collect(), on: true, over: false }); }
#[cfg(test)]
pub fn listen() { with(|e| { round(e, Duration::from_secs(1)); }) }
#[cfg(test)]
pub fn missed(c: char) { with(|e| for h in &mut e.v { if h.letter == c { h.at = 8; } }) }

#[cfg(test)]
mod tests {
use crate::names::{*, tests::*}; use std::{fs, sync::RwLock};
fn put(n: &Names, h: &std::path::Path) { n.save(h).unwrap(); crate::ear::anew(n.letter, n.upto().0, n.kept_to()); }
/// Nobody searches for a while, but Kaidō listens: the next search only reads what changed, however far Windows' own notes reach.
#[test]
fn heard_while_nobody_searched() {
    let d = made("heard"); let h = d.parent().unwrap().parent().unwrap().join("heard home"); for i in 0..12 { fs::create_dir_all(d.join(format!("set {i}/deep"))).unwrap(); fs::write(d.join(format!("set {i}/deep/item.txt")), "x").unwrap(); }
    let first = read(&d); let c = first.letter; crate::ear::again(&h); put(&first, &h); let kept = Names::load(&h, c).unwrap(); assert!(kept.waiting() == 0 && crate::ear::behind(c) == Some(0));
    let look = || { let mut n = Names::load(&h, c).unwrap(); let (j, at) = n.upto(); n.hear(crate::ear::heard(c, j, at)); (n.upto().1 > at, n.waiting(), { assert!(n.follows()); let l = RwLock::new(n); follow(&l).unwrap(); let n = l.into_inner().unwrap(); right(&n, &d); n }) };
    fs::write(d.join("set 3/deep/new.png"), "x").unwrap(); fs::rename(d.join("set 4"), d.join("set 5/set 4")).unwrap(); fs::remove_dir_all(d.join("set 6")).unwrap(); crate::ear::listen(); let (on, due, _) = look(); assert!(on && due >= 4);
    // Kaidō ends and starts again: it goes on from what it wrote down.
    crate::ear::end(); fs::write(d.join("set 7/between.txt"), "x").unwrap(); crate::ear::again(&h); assert!(crate::ear::behind(c).unwrap() >= 4); fs::create_dir_all(d.join("made/after/it")).unwrap(); crate::ear::listen(); let (on, _, n) = look(); assert!(on && ask(&n, "between").len() == 1);
    // Another program (Noren) puts a newer list there, without a word to Kaidō: what was heard still counts, now and after a new start. An older list than what was heard is never filled up with it.
    let old = fs::read(file(&h, c)).unwrap(); fs::write(d.join("set 8/for noren.txt"), "x").unwrap(); let other = read(&d); other.save(&h).unwrap(); fs::write(d.join("set 9/after noren.txt"), "x").unwrap(); crate::ear::listen(); let (on, due, n) = look(); assert!(on && due > 0 && ask(&n, "noren").len() == 2);
    crate::ear::end(); crate::ear::again(&h); let (on, due, n) = look(); assert!(on && due > 0 && ask(&n, "noren").len() == 2); put(&other, &h); crate::ear::listen(); fs::write(file(&h, c), &old).unwrap(); let (on, _, _) = look(); assert!(!on); crate::ear::end(); crate::ear::again(&h); assert_eq!(crate::ear::behind(c), Some(0)); crate::ear::listen(); look();
    // What was written down is damaged, or belongs to another list: it begins where the list ends.
    crate::ear::end(); let f = file(&h, c).with_extension("heard"); let good = fs::read(&f).unwrap(); for i in [3, 20, good.len() - 12, good.len() - 1] { let mut b = good.clone(); b[i] ^= 4; fs::write(&f, b).unwrap(); crate::ear::again(&h); assert_eq!(crate::ear::behind(c), Some(0)); look(); }
    fs::write(&f, &good).unwrap(); crate::ear::again(&h); put(&n, &h); assert!(crate::ear::behind(c) == Some(0) && !f.exists()); fs::write(&f, &good).unwrap(); crate::ear::again(&h); assert!(crate::ear::behind(c).unwrap() > 0); let (_, due, _) = look(); assert!(due > 0);
    // Something was missed: nobody pretends to know.
    crate::ear::missed(c); crate::ear::listen(); assert!(crate::ear::behind(c).is_none() && !f.exists()); look();
}
}

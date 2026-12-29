//! Finding on all drives. Keeps the lists of names (see `names.rs`), and looks through them behind the window, so typing never waits.
use crate::{bin, ear, names::{self, Ask, Names, Walk}, problem_list::Problem, problems::{note, Detail}, safe, work::Wake};
use std::{sync::{atomic::{AtomicBool, AtomicU64, Ordering::*}, mpsc::*, Arc, Mutex, RwLock}, thread, time::{Duration, Instant}};

/// What is known about a drive.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum How { /** The kept list is being opened. */ Opening, /** Its folders are being read, and there is nothing to look through yet. */ First, Ready, /** There is a list, and a newer one is being read. */ Older, /** Read once, but nobody says what changed since. */ Still, Failed }
pub struct Place { pub letter: char, pub how: How, pub names: Option<Arc<RwLock<Names>>>, pub walk: Arc<Walk> }
/// What fits: on which drive, and which thing there. Holds the lists it belongs to.
pub struct Got { pub ask: Ask, pub lists: Vec<Arc<RwLock<Names>>>, pub v: Vec<(u8, u32)>, pub all: usize, pub took: Duration }
struct Shared { places: Mutex<Vec<Place>>, got: Mutex<Option<Got>>, /** The window shows it. */ seen: AtomicBool, over: AtomicBool, /** Grows with every change of a list. */ turn: AtomicU64, /** F5: read the drives again. */ again: AtomicU64, asking: AtomicBool, wake: Wake }
pub struct Hunt { s: Arc<Shared>, tell: Sender<Ask>, last: Ask, told: u64 }

/// Drives that are in or on this PC and keep a journal.
fn letters() -> Vec<char> { let m = unsafe { windows_sys::Win32::Storage::FileSystem::GetLogicalDrives() }; (0..26).filter(|i| m >> i & 1 != 0).map(|i| (b'A' + i as u8) as char).filter(|c| safe::has_table(*c)).collect() }

impl Hunt {
    pub fn start(wake: Wake) -> Hunt { Hunt::with(letters(), wake) }
    pub fn with(l: Vec<char>, wake: Wake) -> Hunt {
        let s = Arc::new(Shared { places: Mutex::new(l.iter().map(|c| Place { letter: *c, how: How::Opening, names: None, walk: Default::default() }).collect()), got: Mutex::new(None), seen: AtomicBool::new(true), over: AtomicBool::new(false), turn: AtomicU64::new(1), again: AtomicU64::new(0), asking: AtomicBool::new(false), wake });
        for i in 0..l.len() { let s = s.clone(); thread::spawn(move || keep(&s, i, l_of(&s, i))); }
        let (tell, asks) = channel::<Ask>(); let s2 = s.clone();
        thread::spawn(move || while let Ok(mut a) = asks.recv() {
            // Whoever types quickly only wants the answer to the last letter.
            while let Ok(b) = asks.try_recv() { a = b; } s2.asking.store(true, Release); let t = Instant::now();
            let lists: Vec<_> = s2.places.lock().unwrap().iter().filter_map(|p| p.names.clone()).collect(); let (v, all) = { let g: Vec<_> = lists.iter().map(|l| l.read().unwrap()).collect(); let r: Vec<&Names> = g.iter().map(|g| &**g).collect(); (names::find(&r, &a), r.iter().map(|n| n.len()).sum()) };
            *s2.got.lock().unwrap() = Some(Got { ask: a, lists, v, all, took: t.elapsed() }); s2.asking.store(false, Release); (s2.wake)();
        });
        Hunt { s, tell, last: Ask::default(), told: 0 }
    }
    /// With one list that is there already, for the tests.
    #[cfg(test)]
    pub fn of(n: Names, wake: Wake) -> Hunt { let h = Hunt::with(vec![], wake); h.s.places.lock().unwrap().push(Place { letter: n.letter, how: How::Ready, names: Some(Arc::new(RwLock::new(n))), walk: Default::default() }); h }
    #[cfg(test)]
    pub fn set(&self, how: How, n: usize) { let mut p = self.s.places.lock().unwrap(); p[0].how = how; p[0].walk.count.store(n, Relaxed); }
    pub fn ask(&mut self, a: &Ask) { self.last = a.clone(); self.told = self.s.turn.load(Acquire); let _ = self.tell.send(a.clone()); }
    /// The newest answer, once. Asks again by itself when a list has changed.
    pub fn news(&mut self) -> Option<Got> { let t = self.s.turn.load(Acquire); if t != self.told && !self.s.asking.load(Acquire) { let a = self.last.clone(); self.ask(&a); } self.s.got.lock().unwrap().take() }
    #[cfg(test)]
    pub fn asked_again(&self) -> u64 { self.s.again.load(Acquire) }
    pub fn again(&self) { self.s.again.fetch_add(1, AcqRel); }
    /// While nobody looks, nothing is followed.
    pub fn seen(&self, on: bool) { self.s.seen.store(on, Release); }
    pub fn how(&self) -> Vec<(char, How, usize)> { self.s.places.lock().unwrap().iter().map(|p| (p.letter, p.how, p.walk.count.load(Relaxed))).collect() }
    /// Drives with damaged folders: what is in those is missing. How many, and the first.
    pub fn torn(&self) -> Vec<(char, usize, String)> { self.s.places.lock().unwrap().iter().filter_map(|p| { let n = p.names.as_ref()?.try_read().ok()?; Some((p.letter, n.torn.len(), n.torn.first()?.clone())) }).collect() }
    /// Something isn't finished, so the picture changes by itself.
    pub fn busy(&self) -> bool { self.s.asking.load(Acquire) || self.s.places.lock().unwrap().iter().any(|p| matches!(p.how, How::Opening | How::First | How::Older)) }
}
impl Drop for Hunt { fn drop(&mut self) { self.s.over.store(true, Release); for p in self.s.places.lock().unwrap().iter() { p.walk.stop.store(true, Release); } } }
const AGE: Duration = Duration::from_secs(600);
/// The kept list is worth writing again. Not after every search: it is large.
fn old(home: &std::path::Path, c: char, age: Duration) -> bool { std::fs::metadata(names::file(home, c)).and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok()).is_none_or(|t| t > age) }
/// While Kaidō listens (see `ear.rs`), the kept list stays good with the folders it noted beside it, so it is written again only when those are many.
fn worth(home: &std::path::Path, c: char) -> bool { match ear::behind(c) { Some(n) => n >= ear::MANY || old(home, c, Duration::from_secs(86_400)), None => old(home, c, AGE) } }
fn l_of(s: &Shared, i: usize) -> char { s.places.lock().unwrap()[i].letter }

/// One drive, for as long as the search is open: its list from last time, what changed since, and then what changes.
/// A drive that can't say what changed on it (some USB drives keep no journal) is read once, and again only when somebody comes back to the page later or presses F5.
fn keep(s: &Shared, i: usize, c: char) {
    let set = |how: How, n: Option<Arc<RwLock<Names>>>| { let mut p = s.places.lock().unwrap(); p[i].how = how; if n.is_some() { p[i].names = n; } drop(p); s.turn.fetch_add(1, AcqRel); (s.wake)(); };
    let home = bin::home(); let mut list = Names::load(home, c).map(|mut n| { n.hear(); Arc::new(RwLock::new(n)) }); let (mut fresh, mut still, mut left) = (false, false, false); let mut walked: Option<Instant> = None; let mut again = s.again.load(Acquire);
    if let Some(l) = &list { let n = l.read().unwrap(); fresh = n.follows(); if !fresh && !n.has_journal() && !old(home, c, AGE) { fresh = true; still = true; walked = Some(Instant::now()); } drop(n); set(if still { How::Still } else if fresh { How::Ready } else { How::Older }, Some(l.clone())); }
    while !s.over.load(Acquire) {
        let a = s.again.load(Acquire); if a != again { again = a; fresh = false; }
        if !fresh {
            if !s.seen.load(Acquire) && list.is_some() { thread::sleep(Duration::from_millis(300)); continue; }
            set(if list.is_some() { How::Older } else { How::First }, None); let w = s.places.lock().unwrap()[i].walk.clone(); w.count.store(0, Relaxed);
            match Names::read(c, &format!("{c}:\\"), &w, 8) {
                Ok(n) => { let n = Arc::new(RwLock::new(n)); set(How::Older, Some(n.clone())); still = names::follow(&n).is_none(); if n.read().unwrap().save(home).is_err() { note(Problem::Names, Detail::None); } list = Some(n.clone()); fresh = true; left = false; walked = Some(Instant::now()); set(if still { How::Still } else { How::Ready }, Some(n)); }
                Err(names::Not::Stopped) => return, Err(e) => { note(Problem::Names, match e { names::Not::Code(k) => Detail::System(k as i32), _ => Detail::None }); set(if list.is_some() { How::Still } else { How::Failed }, None); return; }
            }
        }
        let Some(l) = &list else { return };
        if !s.seen.load(Acquire) {
            left = true; if !still && l.read().unwrap().changed.load(Relaxed) && worth(home, c) { let n = l.read().unwrap(); if n.save(home).is_err() { note(Problem::Names, Detail::None); n.changed.store(false, Relaxed); } }
        } else if still { if left && walked.is_none_or(|t| t.elapsed() > AGE) { fresh = false; continue; } }
        else {
            let less = l.read().unwrap().tidied(300_000); if let Some(n) = less { let n = Arc::new(RwLock::new(n)); list = Some(n.clone()); set(How::Ready, Some(n)); continue; }
            match names::follow(l) { Some(new) => if new { s.turn.fetch_add(1, AcqRel); (s.wake)(); },
                // Never one reading right after the other: if the last one was a moment ago, a new one won't help.
                None => if walked.is_some_and(|t| t.elapsed() < AGE) { still = true; set(How::Still, None); } else { fresh = false; continue; } }
        }
        for _ in 0..10 { if s.over.load(Acquire) { return; } thread::sleep(Duration::from_millis(100)); }
    }
}

//! Finding on all drives. Keeps the lists of names (see `names.rs`), and looks through them behind the window, so typing never waits.
use crate::{bin, ear, names::{self, Ask, Names, Walk}, problem_list::Problem, problems::{note, Detail}, work::Wake};
use std::{sync::{atomic::{AtomicBool, AtomicU64, Ordering::*}, mpsc::*, Arc, Mutex, RwLock}, thread, time::{Duration, Instant}};

/// What is known about a drive.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum How { /** The kept list is being opened. */ Opening, /** Its folders are being read, and there is nothing to look through yet. */ First, Ready, /** There is a list, and a newer one is being read. */ Older, /** Read once, but nobody says what changed since. */ Still, Failed, /** Taken out. If it comes back, it is a new one. */ Gone }
pub struct Place { pub letter: char, pub how: How, pub names: Option<Arc<RwLock<Names>>>, pub walk: Arc<Walk> }
/// What fits: on which drive, and which thing there. Holds the lists it belongs to.
pub struct Got { pub ask: Ask, pub lists: Vec<Arc<RwLock<Names>>>, pub v: Vec<(u8, u32)>, pub all: usize, pub took: Duration }
struct Shared { places: Mutex<Vec<Place>>, got: Mutex<Option<Got>>, /** The window shows it. */ seen: AtomicBool, over: AtomicBool, /** Grows with every change of a list. */ turn: AtomicU64, /** F5: read the drives again. */ again: AtomicU64, asking: AtomicBool, wake: Wake }
pub struct Hunt { s: Arc<Shared>, tell: Sender<Ask>, last: Ask, told: u64 }

/// Drives that are in or on this PC and can be searched.
fn letters() -> Vec<char> { let m = unsafe { windows_sys::Win32::Storage::FileSystem::GetLogicalDrives() }; (0..26).filter(|i| m >> i & 1 != 0).map(|i| (b'A' + i as u8) as char).filter(|c| names::formatted(*c).is_some()).collect() }

impl Hunt {
    pub fn start(wake: Wake) -> Hunt { let h = Hunt::with(letters(), wake); let s = h.s.clone(); thread::spawn(move || watch(&s)); h }
    pub fn with(l: Vec<char>, wake: Wake) -> Hunt {
        let s = Arc::new(Shared { places: Mutex::new(vec![]), got: Mutex::new(None), seen: AtomicBool::new(true), over: AtomicBool::new(false), turn: AtomicU64::new(1), again: AtomicU64::new(0), asking: AtomicBool::new(false), wake });
        for c in l { came(&s, c); }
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
    pub fn how(&self) -> Vec<(char, How, usize)> { self.s.places.lock().unwrap().iter().filter(|p| p.how != How::Gone).map(|p| (p.letter, p.how, p.walk.count.load(Relaxed))).collect() }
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
/// A drive to search.
fn came(s: &Arc<Shared>, c: char) { let mut p = s.places.lock().unwrap(); let i = p.len(); p.push(Place { letter: c, how: How::Opening, names: None, walk: Default::default() }); drop(p); let s = s.clone(); thread::spawn(move || keep(&s, i, c)); }
/// Drives are plugged in and taken out while the search is open. Which letters there are costs nothing to ask; the drives themselves are only asked if that has changed, and now and then for a card in its reader.
fn watch(s: &Arc<Shared>) {
    let has = || unsafe { windows_sys::Win32::Storage::FileSystem::GetLogicalDrives() }; let mut was = has(); let mut n = 0;
    while !s.over.load(Acquire) { thread::sleep(Duration::from_millis(500)); n += 1; if !s.seen.load(Acquire) || has() == was && n % 20 != 0 { continue; } was = has(); now_there(s, &letters()); }
}
fn now_there(s: &Arc<Shared>, l: &[char]) {
    let mut new = l.to_vec(); let mut less = false; for p in s.places.lock().unwrap().iter_mut().filter(|p| p.how != How::Gone) { if l.contains(&p.letter) { new.retain(|c| *c != p.letter); } else { p.how = How::Gone; p.names = None; p.walk.stop.store(true, Release); less = true; } }
    for c in &new { came(s, *c); } if less || !new.is_empty() { s.turn.fetch_add(1, AcqRel); (s.wake)(); }
}
/// Keeps a list, and goes on with what was kept: then it lies in the file and no longer in the memory.
fn put_by(l: &RwLock<Names>, home: &std::path::Path) -> Option<Arc<RwLock<Names>>> { let n = l.read().unwrap(); match n.anew(home) { Ok(m) => { ear::anew(n.letter, n.upto().0, n.kept_to()); m.map(|m| Arc::new(RwLock::new(m))) } Err(_) => { note(Problem::Names, Detail::None); n.changed.store(false, Relaxed); None } } }
/// With fewer names than this, a drive that can't say what changed on it is simply read again.
const FEW: usize = 200_000;

/// One drive, for as long as the search is open: its list from last time, what changed since, and then what changes.
/// A drive that can't say what changed on it (USB sticks with exFAT or FAT32 keep no journal) is read each time the search is opened, and again when somebody comes back to the page or presses F5. Only a large one not so often.
fn keep(s: &Shared, i: usize, c: char) {
    let set = |how: How, n: Option<Arc<RwLock<Names>>>| { let mut p = s.places.lock().unwrap(); if p[i].how == How::Gone { return; } p[i].how = how; if n.is_some() { p[i].names = n; } drop(p); s.turn.fetch_add(1, AcqRel); (s.wake)(); };
    let home = bin::home(); /* What was still in use the last time. */ crate::kept::sweep(&names::file(&home, c)); let mut list = Names::load(home, c).map(|mut n| { let (j, at) = n.upto(); n.hear(ear::heard(c, j, at)); Arc::new(RwLock::new(n)) }); let gone = s.places.lock().unwrap()[i].walk.clone(); let mut took = Duration::ZERO; let mut tried: Option<Instant> = None; let (mut fresh, mut still, mut left, mut away) = (false, false, false, false); let mut walked: Option<Instant> = None; let mut again = s.again.load(Acquire);
    if let Some(l) = &list { let n = l.read().unwrap(); fresh = n.follows(); if !fresh && !n.has_journal() && n.len() > FEW && !old(home, c, AGE) { fresh = true; still = true; walked = Some(Instant::now()); } drop(n); set(if still { How::Still } else if fresh { How::Ready } else { How::Older }, Some(l.clone())); }
    while !s.over.load(Acquire) && !gone.stop.load(Acquire) {
        let a = s.again.load(Acquire); if a != again { again = a; fresh = false; }
        if !fresh {
            if !s.seen.load(Acquire) && list.is_some() { thread::sleep(Duration::from_millis(300)); continue; }
            set(if list.is_some() { How::Older } else { How::First }, None); let w = s.places.lock().unwrap()[i].walk.clone(); w.count.store(0, Relaxed); let begun = Instant::now();
            match Names::read(c, &format!("{c}:\\"), &w, 8) {
                Ok(n) => { let n = Arc::new(RwLock::new(n)); set(How::Older, Some(n.clone())); took = begun.elapsed(); still = names::follow(&n).is_none(); let n = if gone.stop.load(Acquire) { None } else { put_by(&n, home) }.unwrap_or(n); list = Some(n.clone()); fresh = true; left = false; walked = Some(Instant::now()); set(if still { How::Still } else { How::Ready }, Some(n)); }
                Err(names::Not::Stopped) => return, Err(names::Not::Gone) => { let mut p = s.places.lock().unwrap(); p[i].how = How::Gone; p[i].names = None; drop(p); s.turn.fetch_add(1, AcqRel); (s.wake)(); return; } Err(_) if gone.stop.load(Acquire) && !unsafe { windows_sys::Win32::Storage::FileSystem::GetLogicalDrives() } >> (c as u8 - b'A') & 1 != 0 => return, Err(e) => { note(Problem::Names, match e { names::Not::Code(k) => Detail::System(k as i32), _ => Detail::None }); set(if list.is_some() { How::Still } else { How::Failed }, None); return; }
            }
        }
        // Somebody was away for a while, and another drive has come under the same letter.
        if s.seen.load(Acquire) && std::mem::take(&mut away) && list.as_ref().is_some_and(|l| !l.read().unwrap().belongs()) { s.places.lock().unwrap()[i].names = None; list = None; fresh = false; continue; }
        let Some(l) = &list else { return };
        if !s.seen.load(Acquire) {
            left = true; away = true; if !still && l.read().unwrap().changed.load(Relaxed) && worth(home, c) { let n = put_by(l, home); if let Some(n) = n { list = Some(n.clone()); set(How::Ready, Some(n)); } }
        } else if still { if left && walked.is_none_or(|t| t.elapsed() > (took * 20).clamp(Duration::from_secs(10), AGE)) { fresh = false; continue; } }
        else {
            if tried.is_none_or(|t| t.elapsed() > AGE) && l.read().unwrap().littered(300_000) { let n = put_by(l, home); tried = Some(Instant::now()); if let Some(n) = n { list = Some(n.clone()); set(How::Ready, Some(n)); continue; } }
            match names::follow(l) { Some(new) => if new { s.turn.fetch_add(1, AcqRel); (s.wake)(); },
                // Never one reading right after the other: if the last one was a moment ago, a new one won't help.
                None => if walked.is_some_and(|t| t.elapsed() < AGE) { still = true; set(How::Still, None); } else { fresh = false; continue; } }
        }
        for _ in 0..10 { if s.over.load(Acquire) || gone.stop.load(Acquire) { return; } thread::sleep(Duration::from_millis(100)); }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    /// A drive is taken out and comes back. The letters here belong to no drive, so nothing real is read.
    #[test]
    fn drives_come_and_go() {
        let free: Vec<char> = { let m = unsafe { windows_sys::Win32::Storage::FileSystem::GetLogicalDrives() }; ('D'..='Z').rev().filter(|c| m >> (*c as u8 - b'A') & 1 == 0).take(2).collect() }; let h = Hunt::with(vec![free[0]], Arc::new(|| {}));
        let wait = |n: usize| { for _ in 0..200 { if h.how().len() == n && h.how().iter().all(|x| x.1 == How::Failed) { return; } thread::sleep(Duration::from_millis(10)); } panic!("{:?}", h.how()); }; wait(1); let t = h.s.turn.load(Acquire); now_there(&h.s, &free[..1]); assert_eq!(h.s.turn.load(Acquire), t);
        now_there(&h.s, &free); wait(2); now_there(&h.s, &free[1..]); assert!(h.how().len() == 1 && h.how()[0].0 == free[1] && h.s.turn.load(Acquire) > t); now_there(&h.s, &free); wait(2); now_there(&h.s, &[]); assert!(h.how().is_empty() && !h.busy());
    }
    /// A real stick (KAIDO_LOOK: its letter), only for the throwaway Windows: everything on it is found, it is taken out and comes back with other things on it.
    #[test]
    #[ignore]
    fn a_real_stick() {
        assert_eq!(std::env::var("USERNAME").as_deref(), Ok("WDAGUtilityAccount")); let c = std::env::var("KAIDO_LOOK").unwrap().chars().next().unwrap(); println!("{c}: {:?}", names::formatted(c)); let top = std::path::PathBuf::from(format!("{c}:\\stick")); assert!(letters().contains(&c)); let _ = std::fs::remove_dir_all(&top);
        for i in 0..300 { let d = top.join(format!("set {i}/deep")); std::fs::create_dir_all(&d).unwrap(); for k in 0..5 { std::fs::write(d.join(format!("Item {i} {k}.txt")), "xy").unwrap(); } } std::fs::write(top.join("写真.png"), "x").unwrap();
        let find = |h: &mut Hunt, w: &str| { let a = Ask { words: w.into(), ..Default::default() }; h.ask(&a); for _ in 0..500 { thread::sleep(Duration::from_millis(20)); if h.busy() { continue; } if let Some(g) = h.news() { return g.v.iter().map(|x| { let n = g.lists[x.0 as usize].read().unwrap(); format!("{}\\{} {}", n.folder(x.1), n.name(x.1), n.size(x.1)) }).collect::<Vec<_>>(); } } panic!() };
        let ready = |h: &Hunt, w: How| { for _ in 0..500 { if h.how().iter().any(|x| x.0 == c && x.1 == w) { return; } thread::sleep(Duration::from_millis(20)); } panic!("{:?}", h.how()); };
        let t = Instant::now(); let mut h = Hunt::with(vec![c], Arc::new(|| {})); ready(&h, How::Still); println!("ready in {:.2} s", t.elapsed().as_secs_f64()); assert_eq!(find(&mut h, "stick\\ item").len(), 1500); assert_eq!(find(&mut h, "写真"), [format!("{c}:\\stick\\写真.png 1")]); assert_eq!(find(&mut h, "\"item 7 3\""), [format!("{c}:\\stick\\set 7\\deep\\Item 7 3.txt 2")]);
        now_there(&h.s, &[]); std::fs::write(top.join("lantern.txt"), "x").unwrap(); std::fs::rename(top.join("set 7"), top.join("set 8/set 7")).unwrap(); now_there(&h.s, &[c]); ready(&h, How::Still); assert_eq!(find(&mut h, "lantern").len(), 1); assert_eq!(find(&mut h, "\"item 7 3\"")[0], format!("{c}:\\stick\\set 8\\set 7\\deep\\Item 7 3.txt 2"));
        std::fs::remove_file(top.join("lantern.txt")).unwrap(); h.again(); thread::sleep(Duration::from_millis(1500)); ready(&h, How::Still); assert!(find(&mut h, "lantern").is_empty()); // Duplicates are found there as well.
        for n in ["one.bin", "set 9/two.bin", "set 10/deep/three.bin"] { std::fs::write(top.join(n), vec![7u8; 300_000]).unwrap(); } let l = crate::twins::Live::default(); crate::twins::run(top.to_str().unwrap(), crate::twins::LEAST, &l); let g = l.got.lock().unwrap().take().unwrap(); assert_eq!((g.len(), g[0].v.len()), (1, 3)); println!("all found");
    }
}

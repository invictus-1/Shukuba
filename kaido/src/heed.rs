//! Notices when another program puts something into an open folder, or takes something out. A look at the folder's own time a few times a second:
//! nothing is held open, so nobody is kept from renaming, moving or unplugging what is only being looked at. While the window can't be seen this sleeps.
use crate::{app::*, pics, safe, work::Wake};
use std::{sync::{Arc, Condvar, Mutex}, time::{Duration, Instant, SystemTime}};

const EVERY: Duration = Duration::from_millis(350);
/// A folder that isn't there. Only if that stays so for a while: some programs take one away and put it back at once.
const GONE: i64 = -1;
struct One { path: String, /** When it was read last, in Windows' own count. */ read: Option<i64>, known: Option<i64>, lost: u32, next: Instant, pause: Duration }
#[derive(Default)] struct Shared { v: Vec<One>, told: Vec<String>, rest: bool, over: bool }
pub struct Heed { s: Arc<(Mutex<Shared>, Condvar)>, last: Vec<String>, runs: bool, wake: Wake, /** Off in tests that don't ask for it. */ pub on: bool }

fn far(p: &str) -> bool { p.starts_with(r"\\") }
fn count(t: SystemTime) -> i64 { t.duration_since(SystemTime::UNIX_EPOCH).map_or(0, |d| (d.as_nanos() / 100) as i64 + 116_444_736_000_000_000) }
/// None: it can't be said just now.
fn stamp(p: &str) -> Option<i64> {
    use windows_sys::Win32::{Foundation::*, Storage::FileSystem::*}; let mut d: WIN32_FILE_ATTRIBUTE_DATA = unsafe { std::mem::zeroed() }; let w = safe::wide(p);
    if unsafe { GetFileAttributesExW(w.as_ptr(), GetFileExInfoStandard, &mut d as *mut _ as _) } == 0 { return matches!(unsafe { GetLastError() }, ERROR_FILE_NOT_FOUND | ERROR_PATH_NOT_FOUND).then_some(GONE); }
    // A link has a time of its own. What counts is the folder behind it.
    if d.dwFileAttributes & FILE_ATTRIBUTE_REPARSE_POINT != 0 { return std::fs::metadata(p).ok().map(|m| std::os::windows::fs::MetadataExt::last_write_time(&m) as i64); }
    Some((d.ftLastWriteTime.dwHighDateTime as i64) << 32 | d.ftLastWriteTime.dwLowDateTime as i64)
}
impl One {
    /// True: somebody changed something since it was read.
    fn looks(&mut self, s: Option<i64>) -> bool {
        let Some(s) = s else { return false }; if s == GONE { if self.known == Some(GONE) || far(&self.path) { return false; } self.lost += 1; if self.lost < 3 { return false; } self.known = Some(GONE); return true; } self.lost = 0;
        // Windows' clock for files goes in steps of up to 16 ms. Another computer's clock says nothing here.
        let since = far(&self.path) || self.read.is_none_or(|r| s + 200_000 > r); let new = match self.known { Some(k) => k != s && since, None => !far(&self.path) && self.read.is_some() && since }; self.known = Some(s); new
    }
}
impl Heed {
    pub fn new(wake: Wake) -> Heed { Heed { s: Arc::default(), last: vec![], runs: false, wake, on: !cfg!(test) } }
    /// These can be seen now, and no others.
    pub fn wish(&mut self, v: Vec<String>) {
        if !self.on { return; } let same = v == self.last; let mut g = self.s.0.lock().unwrap(); if same && !g.rest { return; } g.rest = false; g.v.retain(|o| v.contains(&o.path)); g.told.retain(|p| v.contains(p));
        for p in &v { if !g.v.iter().any(|o| o.path == *p) { g.v.push(One { path: p.clone(), read: None, known: None, lost: 0, next: Instant::now(), pause: EVERY }); } } drop(g); self.last = v;
        if !self.runs { self.runs = true; let (s, w) = (self.s.clone(), self.wake.clone()); let _ = std::thread::Builder::new().name("heed".into()).spawn(move || watch(&s, &w)); } self.s.1.notify_all();
    }
    /// It was read, which took this long. One that takes long is read again more rarely while it keeps changing.
    pub fn read(&mut self, p: &str, took: Duration) {
        if !self.on { return; } let at = count(SystemTime::now() - took); let pause = (took * 8).clamp(EVERY, Duration::from_secs(5)); let mut g = self.s.0.lock().unwrap(); g.told.retain(|t| t != p);
        if let Some(o) = g.v.iter_mut().find(|o| o.path == p) { (o.read, o.pause) = (Some(at), pause); o.next = o.next.max(Instant::now() + pause); } else { g.v.push(One { path: p.into(), read: Some(at), known: None, lost: 0, next: Instant::now() + pause, pause }); self.last.clear(); }
    }
    /// The window can't be seen.
    pub fn rest(&mut self) { self.s.0.lock().unwrap().rest = true; }
    pub fn any(&self) -> bool { self.on && !self.s.0.lock().unwrap().told.is_empty() }
    fn take(&mut self) -> Vec<String> { std::mem::take(&mut self.s.0.lock().unwrap().told) }
}
impl Drop for Heed { fn drop(&mut self) { self.s.0.lock().unwrap().over = true; self.s.1.notify_all(); } }
fn watch(s: &(Mutex<Shared>, Condvar), wake: &Wake) {
    safe::calm(); let mut g = s.0.lock().unwrap();
    loop {
        if g.over { return; } if g.rest || g.v.is_empty() { g = s.1.wait(g).unwrap(); continue; }
        let now = Instant::now(); let v: Vec<String> = g.v.iter().filter(|o| o.next <= now).map(|o| o.path.clone()).collect(); drop(g);
        // Never while something is being renamed or deleted.
        let v: Vec<(String, Option<i64>)> = v.into_iter().filter(|_| !pics::held()).map(|p| { let t = stamp(&p); (p, t) }).collect(); g = s.0.lock().unwrap();
        for (p, t) in v { if g.v.iter_mut().find(|o| o.path == p).is_some_and(|o| { o.next = Instant::now() + if far(&o.path) { o.pause.max(Duration::from_secs(2)) } else { EVERY }; o.looks(t) }) && !g.told.contains(&p) { g.told.push(p); } }
        // Said again until somebody has time for it.
        if !g.told.is_empty() && !g.rest { drop(g); wake(); g = s.0.lock().unwrap(); } if g.over { return; } g = s.1.wait_timeout(g, EVERY).unwrap().0;
    }
}
impl App {
    /// Every drawing says what can be seen.
    pub(crate) fn heeding(&mut self) { let mut v = vec![]; if self.page == Page::Folder && self.deep.is_none() { if !self.path.is_empty() { v.push(self.path.clone()); } if let Some(o) = self.pair.far.as_ref().filter(|_| self.both()) { if !o.path.is_empty() && !v.contains(&o.path) { v.push(o.path.clone()); } } } self.heed.wish(v); }
    /// Another program changed an open folder: read it again, unless somebody has the mouse on something just now. Then a little later.
    pub(crate) fn heeded(&mut self) {
        if !self.heed.any() || !self.idle() { return; } for p in self.heed.take() { if p == self.path { self.again_here(); } if self.pair.far.as_ref().is_some_and(|o| o.path == p) { self.over_there(|a| a.again_here()); } }
    }
}

#[cfg(test)]
#[test]
fn notices_what_others_do() {
    let (_g, d) = crate::safe_test::ground("Heed"); let p = d.join("open"); let far = d.join("else"); for x in [&p, &far] { std::fs::create_dir(x).unwrap(); } let s = |p: &std::path::Path| p.to_str().unwrap().to_string();
    let n = Arc::new(std::sync::atomic::AtomicU32::new(0)); let m = n.clone(); let mut h = Heed::new(Arc::new(move || { m.fetch_add(1, std::sync::atomic::Ordering::SeqCst); })); h.on = true;
    let comes = |h: &mut Heed, ms: u64| { let t = Instant::now(); while t.elapsed() < Duration::from_millis(ms) { if h.any() { return h.take(); } std::thread::sleep(Duration::from_millis(5)); } vec![] };
    std::thread::sleep(Duration::from_millis(60)); h.read(&s(&p), Duration::ZERO); h.wish(vec![s(&p)]); assert!(comes(&mut h, 900).is_empty(), "nothing happened"); std::fs::write(far.join("a"), "x").unwrap(); assert!(comes(&mut h, 500).is_empty());
    std::fs::write(p.join("a"), "x").unwrap(); assert_eq!(comes(&mut h, 1500), [s(&p)]); h.read(&s(&p), Duration::ZERO); std::fs::remove_file(p.join("a")).unwrap(); assert_eq!(comes(&mut h, 1500), [s(&p)]);
    // Between reading it and the first look at it.
    let q = d.join("later"); std::fs::create_dir(&q).unwrap(); std::thread::sleep(Duration::from_millis(60)); h.read(&s(&q), Duration::from_millis(1)); std::fs::write(q.join("b"), "x").unwrap(); h.wish(vec![s(&q)]); assert_eq!(comes(&mut h, 1500), [s(&q)]);
    // Said until somebody takes it. Out of sight it sleeps.
    std::fs::write(q.join("c"), "x").unwrap(); std::thread::sleep(Duration::from_millis(1200)); /* A busy drive may tell it later. */ let t = Instant::now(); while !h.any() && t.elapsed() < Duration::from_secs(5) { std::thread::sleep(Duration::from_millis(5)); } assert!(n.load(std::sync::atomic::Ordering::SeqCst) > 3); assert_eq!(comes(&mut h, 10), [s(&q)]); h.read(&s(&q), Duration::ZERO); h.rest(); std::fs::write(q.join("d"), "x").unwrap(); assert!(comes(&mut h, 900).is_empty()); h.wish(vec![s(&q)]); assert_eq!(comes(&mut h, 1500), [s(&q)]);
    // It is never in anybody's way: renamed, and then it is gone.
    std::fs::rename(&q, d.join("moved")).unwrap(); assert_eq!(comes(&mut h, 3000), [s(&q)]);
}

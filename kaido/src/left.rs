//! How much the drives have left, kept right by itself while it can be seen, whoever wrote or deleted something. One thread asks Windows once a second, which answers from
//! its memory. It sleeps while the window can't be seen or no drive is drawn, never touches a hard disk that has gone to sleep, and only wakes the window if something would look different.
use crate::{app::*, list, safe, work::{Drive, Wake}};
use std::{sync::{Arc, Condvar, Mutex}, time::{Duration, Instant}};

const EVERY: Duration = Duration::from_secs(1);
/// Free and all. None: it can't be said just now, so what is shown stays.
type Ask = Arc<dyn Fn(&str) -> Option<(u64, u64)> + Send + Sync>;
struct Shared { /** As they are shown. */ v: Vec<Drive>, /** Somebody sees every byte of it. */ exact: bool, next: Instant, told: Vec<Drive>, rest: bool, over: bool }
pub struct Left { s: Arc<(Mutex<Shared>, Condvar)>, /** Drawn just now. */ pub seen: Vec<String>, runs: bool, wake: Wake, ask: Ask, /** Off in tests that don't ask for it. */ on: bool }

/// What is drawn of a drive: its two sizes, how long the bar is and its colour.
fn drawn(d: &Drive) -> (String, String, u64, bool, bool) { let all = d.all.max(1); (list::size(d.free), list::size(d.all), (d.free as u128 * 500 / all as u128) as u64, d.free < all / 20, d.free < all / 7) }
fn differs(a: &Drive, b: &Drive, exact: bool) -> bool { (a.free, a.all) != (b.free, b.all) && (exact || drawn(a) != drawn(b)) }
/// Whether the disk behind a drive is switched off to save power. Nothing changes on one of those, and asking could start it. Neither handle may read or write.
fn sleeps(at: &str) -> bool {
    use windows_sys::Win32::{Foundation::*, Storage::FileSystem::*, System::{Ioctl::{IOCTL_STORAGE_GET_DEVICE_NUMBER, STORAGE_DEVICE_NUMBER}, IO::DeviceIoControl, Power::GetDevicePowerState}};
    let open = |p: String| unsafe { let h = CreateFileW(safe::wide(&p).as_ptr(), 0, FILE_SHARE_READ | FILE_SHARE_WRITE, std::ptr::null(), OPEN_EXISTING, 0, std::ptr::null_mut()); (h != INVALID_HANDLE_VALUE).then(|| safe::Handle::new(h)) };
    let Some(h) = open(format!(r"\\.\{}", at.trim_end_matches('\\'))) else { return false }; let (mut b, mut n): (STORAGE_DEVICE_NUMBER, u32) = (unsafe { std::mem::zeroed() }, 0);
    if unsafe { DeviceIoControl(h.get(), IOCTL_STORAGE_GET_DEVICE_NUMBER, std::ptr::null(), 0, &mut b as *mut _ as _, size_of_val(&b) as u32, &mut n, std::ptr::null_mut()) } == 0 || b.DeviceType != 7 { return false; }
    let Some(h) = open(format!(r"\\.\PhysicalDrive{}", b.DeviceNumber)) else { return false }; let mut on = 1; unsafe { GetDevicePowerState(h.get(), &mut on) != 0 && on == 0 }
}
fn ask(at: &str) -> Option<(u64, u64)> { if sleeps(at) { return None; } room(at) }
/// None for an empty card reader, or a drive that has gone.
pub fn room(at: &str) -> Option<(u64, u64)> { let (mut free, mut all) = (0, 0); (unsafe { windows_sys::Win32::Storage::FileSystem::GetDiskFreeSpaceExW(safe::wide(at).as_ptr(), &mut free, &mut all, std::ptr::null_mut()) } != 0).then_some((free, all)) }

impl Left {
    pub fn new(wake: Wake) -> Left { Left { s: Arc::new((Mutex::new(Shared { v: vec![], exact: false, next: Instant::now(), told: vec![], rest: false, over: false }), Condvar::new())), seen: vec![], runs: false, wake, ask: Arc::new(ask), on: !cfg!(test) } }
    /// These can be seen now, with these numbers, and no others. New ones are looked at right away.
    fn wish(&mut self, v: Vec<Drive>, exact: bool) {
        if !self.on { return; } let mut g = self.s.0.lock().unwrap(); let same = g.exact == exact && g.v.len() == v.len() && g.v.iter().zip(&v).all(|(a, b)| a.at == b.at); let now = !v.is_empty() && (g.rest || !same); g.told.retain(|t| v.iter().any(|d| d.at == t.at)); (g.v, g.exact, g.rest) = (v, exact, false); if !now { return; } g.next = Instant::now(); drop(g);
        if !self.runs { self.runs = true; let (s, w, a) = (self.s.clone(), self.wake.clone(), self.ask.clone()); let _ = std::thread::Builder::new().name("left".into()).spawn(move || watch(&s, &w, &a)); } self.s.1.notify_all();
    }
    /// Somebody came back to the window.
    pub fn now(&mut self) { let mut g = self.s.0.lock().unwrap(); if g.rest || g.v.is_empty() { return; } g.next = Instant::now(); drop(g); self.s.1.notify_all(); }
    /// The window can't be seen.
    pub fn rest(&mut self) { self.s.0.lock().unwrap().rest = true; }
}
impl Drop for Left { fn drop(&mut self) { self.s.0.lock().unwrap().over = true; self.s.1.notify_all(); } }
fn watch(s: &(Mutex<Shared>, Condvar), wake: &Wake, ask: &Ask) {
    safe::calm(); let mut g = s.0.lock().unwrap();
    loop {
        if g.over { return; } if g.rest || g.v.is_empty() { g = s.1.wait(g).unwrap(); continue; } let now = Instant::now(); if g.next > now { let t = g.next - now; g = s.1.wait_timeout(g, t).unwrap().0; continue; }
        g.next = now + EVERY; let v: Vec<String> = g.v.iter().map(|d| d.at.clone()).collect(); drop(g); let got: Vec<Drive> = v.into_iter().filter_map(|at| ask(&at).map(|(free, all)| Drive { at, free, all })).collect(); g = s.0.lock().unwrap(); let exact = g.exact;
        for d in got { let Some(o) = g.v.iter_mut().find(|o| o.at == d.at) else { continue }; if differs(o, &d, exact) { *o = d.clone(); g.told.retain(|t| t.at != d.at); g.told.push(d); } }
        // Said again until somebody has time for it.
        if !g.told.is_empty() && !g.rest { drop(g); wake(); g = s.0.lock().unwrap(); }
    }
}
impl App {
    /// Every drawing says which drives can be seen: on the left side, and the one whose Properties are open.
    pub(crate) fn lefts(&mut self) {
        let own = self.props_drive(); let seen = std::mem::take(&mut self.left.seen); let v = self.drives.iter().enumerate().filter(|(i, d)| own == Some(*i) || seen.contains(&d.at)).map(|d| d.1.clone()).collect(); self.left.wish(v, own.is_some());
    }
    /// Only the numbers change. Everything stays where it is, so it may happen at any time.
    pub(crate) fn left_came(&mut self) -> bool {
        let v = std::mem::take(&mut self.left.s.0.lock().unwrap().told); let mut any = false; for n in v { if let Some(d) = self.drives.iter_mut().find(|d| d.at == n.at) { *d = n; any = true; } } if any { self.props_left(); } any
    }
    /// The whole list was read again: what was told before is older.
    pub(crate) fn drives_came(&mut self, d: Vec<Drive>) { self.left.s.0.lock().unwrap().told.clear(); self.drives = d; self.props_left(); }
}

#[cfg(test)]
mod tests {
    use super::*; use crate::safe_test::ground; use std::sync::atomic::{AtomicU32, AtomicU64, Ordering::SeqCst};
    const G: u64 = 1 << 30;
    fn made(free: u64) -> (Left, Arc<AtomicU64>, Arc<AtomicU32>, Arc<AtomicU32>) {
        let (f, n, w) = (Arc::new(AtomicU64::new(free)), Arc::new(AtomicU32::new(0)), Arc::new(AtomicU32::new(0))); let (f2, n2, w2) = (f.clone(), n.clone(), w.clone()); let mut l = Left::new(Arc::new(move || { w2.fetch_add(1, SeqCst); })); l.on = true;
        l.ask = Arc::new(move |at| { n2.fetch_add(1, SeqCst); (at != "E:\\").then(|| (f2.load(SeqCst), 900 * G)) }); (l, f, n, w)
    }
    fn until(what: &str, f: impl Fn() -> bool) -> Duration { let t = Instant::now(); while !f() { assert!(t.elapsed() < Duration::from_secs(6), "{what}"); std::thread::sleep(Duration::from_millis(5)); } t.elapsed() }
    fn pause(ms: u64) { std::thread::sleep(Duration::from_millis(ms)); }
    #[test]
    fn a_drive_says_what_it_has_left() {
        let (mut l, f, n, w) = made(400 * G); let d = |at: &str, free| Drive { at: at.into(), free, all: 900 * G }; let told = |l: &Left| l.s.0.lock().unwrap().told.iter().map(|d| (d.at.clone(), d.free)).collect::<Vec<_>>(); let all = vec![d("D:\\", 400 * G), d("E:\\", 7 * G)];
        // Nothing to see, nothing done. Then at once, and nobody is woken while it is right.
        l.wish(vec![], false); pause(200); assert!(!l.runs); l.wish(all.clone(), false); let t = until("the first look", || n.load(SeqCst) >= 2); assert!(t < Duration::from_millis(600), "{t:?}"); pause(1300); assert!(n.load(SeqCst) >= 4); assert_eq!((w.load(SeqCst), told(&l).len()), (0, 0));
        // So little that nobody would see it. More than that is told, and a drive that doesn't answer keeps its number.
        f.store(400 * G - 4096, SeqCst); pause(1300); assert!(w.load(SeqCst) > 0 && told(&l) == [("D:\\".to_string(), 400 * G - 4096)], "399 GB now: {:?}", told(&l)); l.s.0.lock().unwrap().told.clear(); let was = w.load(SeqCst); f.store(400 * G - 8192, SeqCst); pause(1300); assert_eq!((w.load(SeqCst), told(&l).len()), (was, 0));
        f.store(390 * G, SeqCst); until("told", || w.load(SeqCst) > was); assert_eq!(told(&l), [("D:\\".to_string(), 390 * G)]); l.s.0.lock().unwrap().told.clear();
        // Every byte where every byte is shown.
        l.wish(vec![d("D:\\", 390 * G)], true); f.store(390 * G + 4096, SeqCst); until("exactly", || told(&l) == [("D:\\".to_string(), 390 * G + 4096)]); l.s.0.lock().unwrap().told.clear();
        // Out of sight it sleeps. Back again it looks at once, and no longer when no drive is drawn.
        l.rest(); pause(100); let was = n.load(SeqCst); f.store(300 * G, SeqCst); pause(1500); assert_eq!(n.load(SeqCst), was); l.wish(vec![d("D:\\", 390 * G)], true); let t = until("back", || !told(&l).is_empty()); assert!(t < Duration::from_millis(600), "{t:?}");
        l.wish(vec![], false); pause(100); let was = n.load(SeqCst); pause(1500); assert_eq!((n.load(SeqCst), told(&l).len()), (was, 0)); let s = Arc::downgrade(&l.s); drop(l); until("it ends", || s.strong_count() == 0);
    }
    /// In the window: the number changes, and nothing else does.
    #[test]
    fn only_the_number_changes() {
        use crate::{app::side::Group, like::{self, K}}; let (_g, d) = ground("Left"); crate::theme::load(); let out = d.parent().unwrap().parent().unwrap().join("shots"); std::fs::create_dir_all(&out).unwrap(); for i in 0..60 { std::fs::write(d.join(format!("Boat {i:02}.txt")), "x").unwrap(); }
        let (l, f, n, _) = made(400 * G); let mut a = App::new(Arc::new(|| {}), 1.0); a.places = vec![]; let calm = |a: &mut App| { let t = Instant::now(); let mut quiet = Instant::now(); while quiet.elapsed() < Duration::from_millis(80) { if a.news() || a.work.busy() || a.waits.is_some() { quiet = Instant::now(); } assert!(t.elapsed().as_secs() < 20); pause(1); } }; a.go(d.to_str().unwrap()); calm(&mut a);
        a.left = l; a.drives = vec![Drive { at: "D:\\".into(), free: 400 * G, all: 900 * G }]; let none = Mods::default(); let said = |a: &mut App| -> Vec<String> { a.cv.told = Some(vec![]); a.draw(1180, 760); a.cv.told.take().unwrap().into_iter().map(|t| t.1).filter(|s| s.contains(" free")).collect() };
        // Folded away, nobody asks.
        assert!(said(&mut a).is_empty()); pause(300); assert_eq!(n.load(SeqCst), 0); a.act(Act::Group(Group::Drives), none); assert_eq!(said(&mut a), ["400 GB free of 900 GB"]); until("asked", || n.load(SeqCst) > 0);
        // Chosen, scrolled, and a menu open.
        a.act(Act::Row(15), none); a.wheel(-9); a.draw(1180, 760); let r = a.hits.iter().rev().find(|h| h.1 == Act::Row(15)).unwrap().0; a.context(r.x + 200, r.y + 8); a.draw(1180, 760); let whole = |a: &App| (a.scroll, a.sel.clone(), a.at, a.menu.as_ref().map(|m| m.items().len()), a.hits.iter().map(|h| (h.0.x, h.0.y, h.0.w, h.0.h)).collect::<Vec<_>>()); let was = whole(&a); assert!(was.0 > 0 && was.3.is_some()); a.cv.png(&out.join("left 1.png"));
        f.store(120 * G, SeqCst); let t = Instant::now(); while !a.left_came() { assert!(t.elapsed().as_secs() < 6); pause(5); } a.draw(1180, 760); assert!(whole(&a) == was, "something moved"); a.cv.png(&out.join("left 2.png")); a.menu = None; assert_eq!(said(&mut a), ["120 GB free of 900 GB"]);
        // While a name is being written.
        a.act(Act::Rename, none); for c in "Ship".encode_utf16() { a.letter(c); } let word = |a: &App| a.naming.as_ref().unwrap().text.iter().collect::<String>(); let w = word(&a); a.draw(1180, 760); f.store(40 * G, SeqCst); let t = Instant::now(); while !a.left_came() { assert!(t.elapsed().as_secs() < 6); pause(5); } assert_eq!((said(&mut a), word(&a)), (vec!["40.0 GB free of 900 GB".to_string()], w)); a.naming = None;
        // Properties of the drive, to the byte.
        a.draw(1180, 760); a.about("D:\\".into()); a.draw(1180, 760); f.store(40 * G - 4096, SeqCst); let t = Instant::now(); while !a.left_came() { assert!(t.elapsed().as_secs() < 6); pause(5); } let p = a.props.as_ref().unwrap(); let has = |n: u64| p.rows.iter().any(|r| r.1.contains(&list::number(n))); assert!(has(40 * G - 4096) && has(860 * G + 4096) && has(900 * G), "{:?}", p.rows); a.draw(1180, 760); a.cv.png(&out.join("left 3.png"));
        // Out of sight, and hidden in the settings.
        a.props = None; like::set(K::Drives, 1); a.draw(1180, 760); pause(100); let was = n.load(SeqCst); pause(1300); assert_eq!(n.load(SeqCst), was); like::set(K::Drives, 0); a.leaves(); a.work.end(); a.pics.end();
    }
    /// By hand: what one look at the drives of this PC takes. It only reads.
    #[test] #[ignore]
    fn what_a_look_takes() { for c in 'A'..='Z' { let at = format!("{c}:\\"); if !matches!(unsafe { windows_sys::Win32::Storage::FileSystem::GetDriveTypeW(safe::wide(&at).as_ptr()) }, 2 | 3) { continue; } let t = Instant::now(); let s = sleeps(&at); let a = t.elapsed(); let t = Instant::now(); let r = room(&at); println!("{c}: asleep {s} in {a:.1?}, room in {:.1?}, {}", t.elapsed(), r.is_some()); } }
}

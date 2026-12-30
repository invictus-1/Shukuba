//! Finding files on all drives. The list of names is large (about 450 MB for nine million), so it lives in a run of its own of this program, `--find`, which starts
//! with the first letters typed and ends by itself when nobody has asked for a while. The menu stays small, and whatever happens there can't hold it up.
//!
//! The two talk through a pipe that nobody else can see: a question is one line, an answer a length and what was found. If the menu ends, the pipe is shut and this ends too.
//! The kept lists are Kaidō's own files (`names.rs`): whoever comes first makes them, both keep them fresh.
use crate::{disk, names::{self, Ask, Names, Walk}, problem_list::Problem, problems::{self, Detail}};
use std::{io::{BufRead, Read, Write}, os::windows::process::CommandExt, path::PathBuf, process::{Child, ChildStdin, Command, Stdio}, sync::{atomic::{AtomicBool, AtomicU64, Ordering::*}, mpsc::*, Arc, Condvar, Mutex, OnceLock, RwLock}, thread, time::{Duration, Instant}};
use windows_sys::Win32::System::{SystemInformation::*, Threading::*};

pub const FLAG: &str = "--find";
/// How many are sent. More nobody looks through in a Start menu.
pub const MOST: usize = 60;
#[derive(Clone, PartialEq, Debug)]
pub struct Hit { pub name: String, pub folder: String, pub dir: bool }
impl Hit { pub fn path(&self) -> String { format!("{}\\{}", self.folder.trim_end_matches('\\'), self.name) } }
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum How { Ready, /** The kept list is being opened. */ Opening, /** There is no list yet, the drives are being read. So many names so far. */ Reading(u64), Failed }
#[derive(Clone, PartialEq, Debug)]
pub struct Reply { pub id: u32, /** Fit in all. */ pub all: u64, pub how: How, pub hits: Vec<Hit> }

impl Reply {
    fn pack(&self) -> Vec<u8> {
        let mut b = vec![]; b.extend(self.id.to_le_bytes()); b.extend(self.all.to_le_bytes()); let (h, n) = match self.how { How::Ready => (0u8, 0), How::Opening => (1, 0), How::Reading(n) => (2, n), How::Failed => (3, 0) }; b.push(h); b.extend(n.to_le_bytes()); b.extend((self.hits.len() as u32).to_le_bytes());
        for h in &self.hits { b.push(h.dir as u8); for s in [&h.name, &h.folder] { b.extend((s.len() as u32).to_le_bytes()); b.extend(s.as_bytes()); } } b
    }
    fn unpack(mut b: &[u8]) -> Option<Reply> {
        let mut n = |n: usize| -> Option<&[u8]> { let (x, y) = b.split_at_checked(n)?; b = y; Some(x) }; let four = |b: &[u8]| u32::from_le_bytes(b.try_into().unwrap()); let eight = |b: &[u8]| u64::from_le_bytes(b.try_into().unwrap());
        let id = four(n(4)?); let all = eight(n(8)?); let h = n(1)?[0]; let c = eight(n(8)?); let how = match h { 0 => How::Ready, 1 => How::Opening, 2 => How::Reading(c), 3 => How::Failed, _ => return None }; let k = four(n(4)?) as usize; if k > MOST { return None; }
        let mut hits = vec![]; for _ in 0..k { let dir = n(1)?[0] != 0; let mut s = || -> Option<String> { let k = four(n(4)?) as usize; String::from_utf8(n(k)?.to_vec()).ok() }; hits.push(Hit { name: s()?, folder: s()?, dir }); } b.is_empty().then_some(Reply { id, all, how, hits })
    }
}

// ---- in the menu ----

enum Say { Ask(u32, String), /** A helper ended, the one with this number. */ Gone(u64), Stop }
static TELL: OnceLock<Sender<Say>> = OnceLock::new();
/// From here on `ask` works. `heard` gets every answer, on a thread of its own.
pub fn begin(heard: impl Fn(Reply) + Send + Sync + 'static) { let (tx, rx) = channel(); let me = tx.clone(); let _ = TELL.set(tx); thread::spawn(move || client(rx, me, Arc::new(heard))); }
/// Never waits. Whoever types quickly only gets the answer to the last question.
pub fn ask(id: u32, words: &str) { if let Some(t) = TELL.get() { let _ = t.send(Say::Ask(id, words.replace(['\n', '\r', '\t'], " "))); } }
/// Nobody wants files any more: the helper ends.
pub fn stop() { if let Some(t) = TELL.get() { let _ = t.send(Say::Stop); } }

struct Helper { c: Child, to: ChildStdin, n: u64 }
fn client(rx: Receiver<Say>, me: Sender<Say>, heard: Arc<dyn Fn(Reply) + Send + Sync>) {
    let mut h: Option<Helper> = None; let mut count = 0; let mut open: Option<(u32, String)> = None; let answered = Arc::new(AtomicU64::new(u64::MAX)); let mut failed: Vec<Instant> = vec![];
    while let Ok(first) = rx.recv() {
        let mut lot = vec![first]; lot.extend(rx.try_iter());
        for s in lot { match s {
            Say::Ask(i, w) => { open = Some((i, w)); }
            Say::Gone(n) => { if h.as_ref().is_some_and(|h| h.n == n) { let mut x = h.take().unwrap(); let _ = x.c.wait(); let waits = open.as_ref().is_some_and(|o| !o.1.is_empty() && answered.load(SeqCst) != o.0 as u64); if waits { failed.push(Instant::now()); } else { open = None; } } }
            Say::Stop => { open = None; h = None; }
        } }
        let Some((id, w)) = &open else { continue };
        // Nothing to be told: whoever isn't there doesn't have to be woken for that.
        if w.is_empty() && h.is_none() { open = None; continue; }
        failed.retain(|t| t.elapsed() < Duration::from_secs(120)); if failed.len() >= 3 { problems::note(Problem::Names, Detail::None); heard(Reply { id: *id, all: 0, how: How::Failed, hits: vec![] }); open = None; continue; }
        if h.is_none() {
            count += 1; let c = std::env::current_exe().and_then(|p| Command::new(p).arg(FLAG).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).creation_flags(ABOVE_NORMAL_PRIORITY_CLASS).spawn());
            match c { Ok(mut c) => { let (to, mut from) = (c.stdin.take().unwrap(), c.stdout.take().unwrap()); let (me, heard, n, answered) = (me.clone(), heard.clone(), count, answered.clone());
                    thread::spawn(move || { let mut l = [0u8; 4]; while from.read_exact(&mut l).is_ok() { let k = u32::from_le_bytes(l) as usize; if k > 1 << 24 { break; } let mut b = vec![0; k]; if from.read_exact(&mut b).is_err() { break; } let Some(r) = Reply::unpack(&b) else { break }; /* While the drives are still being read there is more to come: if it ends now, another one goes on. */ if !matches!(r.how, How::Reading(_) | How::Opening) { answered.store(r.id as u64, SeqCst); } heard(r); } drop(from); let _ = me.send(Say::Gone(n)); }); h = Some(Helper { c, to, n: count }); }
                Err(e) => { problems::note(Problem::Names, Detail::System(e.raw_os_error().unwrap_or(0))); heard(Reply { id: *id, all: 0, how: How::Failed, hits: vec![] }); open = None; continue; } }
        }
        // If this fails, the helper has just ended, and `Gone` is on its way.
        let _ = h.as_mut().unwrap().to.write_all(format!("{id}\t{w}\n").as_bytes()); if w.is_empty() { open = None; }
    }
}

// ---- the helper ----

/// Kaidō's own folder. A test of Noren never gets to the real one.
pub fn kaido() -> PathBuf { let v = |n: &str| std::env::var_os(n).map(PathBuf::from); v("KAIDO_HOME").or_else(|| v("NOREN_HOME").map(|p| p.join("Kaido"))).unwrap_or_else(|| crate::local().join("Kaido")) }
/// Where the lists are kept: with Kaidō as long as it keeps lists itself, otherwise with us. So the folder of a Kaidō that was taken away never comes back. Asked anew each time.
fn place(kaido: PathBuf, ours: PathBuf) -> PathBuf { if std::fs::read_dir(kaido.join("Names")).is_ok_and(|d| d.flatten().any(|f| f.path().extension().is_some_and(|x| x == "names"))) { kaido } else { ours } }
pub fn lists() -> PathBuf { place(kaido(), crate::home()) }
/// Our own copy is only in the way once Kaidō has one for that drive.
fn only_one(c: char) { if lists() != crate::home() && names::file(&kaido(), c).exists() { let _ = std::fs::remove_file(names::file(&crate::home(), c)); } }
#[derive(Clone, Copy, PartialEq, Debug)]
enum Is { Opening, First, Ready, /** There is a list, and a newer one is being read. */ Older, /** Read once, but nobody says what changed since. */ Still, Failed }
struct Place { is: Is, names: Option<Arc<RwLock<Names>>>, walk: Arc<Walk> }
struct Shared { places: Mutex<Vec<Place>>, /** Grows with every change of a list. */ turn: AtomicU64, q: Mutex<Option<(u32, String)>>, bell: Condvar, asked: Mutex<Instant>, busy: AtomicBool }
impl Shared { /** How long to wait for the bell: nobody has asked for a while, so there is no hurry. */ fn nap(&self) -> Duration { Duration::from_millis(if self.asked.lock().unwrap().elapsed() < LOOK { 100 } else { 1500 }) } }
/// So long after the last question the lists are still followed, and so long the helper stays: with little memory left only for a moment.
const LOOK: Duration = Duration::from_secs(20); const STAY: Duration = Duration::from_secs(120); const BRIEF: Duration = Duration::from_secs(30);
/// How old a kept list may get before it is written again. It is large, and what changed since is learned from the journal in a moment.
const DAY: Duration = Duration::from_secs(24 * 3600);
/// So long a list is believed for a drive that has no journal.
const OLD: Duration = Duration::from_secs(4 * 3600); const AGE: Duration = Duration::from_secs(600);
fn stay() -> Duration { static S: OnceLock<Option<u64>> = OnceLock::new(); if let Some(s) = S.get_or_init(|| std::env::var("NOREN_STAY").ok().and_then(|s| s.parse().ok())) { return Duration::from_secs(*s); } let mut m: MEMORYSTATUSEX = unsafe { std::mem::zeroed() }; m.dwLength = size_of::<MEMORYSTATUSEX>() as u32; if unsafe { GlobalMemoryStatusEx(&mut m) } != 0 && m.dwMemoryLoad >= 90 { BRIEF } else { STAY } }
/// While there is nothing to look through yet, it gives way to everything. For answering it must not wait behind a full PC.
fn pace(s: &Shared) { let first = s.places.lock().unwrap().iter().any(|p| matches!(p.is, Is::First | Is::Older)); unsafe { SetPriorityClass(GetCurrentProcess(), if first { BELOW_NORMAL_PRIORITY_CLASS } else { ABOVE_NORMAL_PRIORITY_CLASS }); } }

pub fn serve() -> ! {
    unsafe { let p = PROCESS_POWER_THROTTLING_STATE { Version: 1, ControlMask: 1, StateMask: 0 }; SetProcessInformation(GetCurrentProcess(), ProcessPowerThrottling, &p as *const _ as _, size_of_val(&p) as u32); }
    let l = std::env::var("NOREN_DRIVES").map(|d| d.chars().collect()).unwrap_or_else(|_| disk::letters());
    let s = Arc::new(Shared { places: Mutex::new(l.iter().map(|_| Place { is: Is::Opening, names: None, walk: Default::default() }).collect()), turn: AtomicU64::new(1), q: Mutex::new(None), bell: Condvar::new(), asked: Mutex::new(Instant::now()), busy: AtomicBool::new(false) });
    for (i, c) in l.into_iter().enumerate() { let s = s.clone(); thread::spawn(move || keep(&s, i, c)); }
    // The menu asks. When it ends, so does this, whatever it is doing.
    { let s = s.clone(); thread::spawn(move || { for l in std::io::stdin().lock().lines() { let Ok(l) = l else { break }; let Some((i, w)) = l.split_once('\t') else { continue }; let Ok(i) = i.parse() else { continue }; *s.asked.lock().unwrap() = Instant::now(); *s.q.lock().unwrap() = Some((i, w.to_string())); s.bell.notify_all(); } std::process::exit(0) }); }
    let mut done: Option<(u32, u64)> = None; let mut sent: Vec<u8> = vec![]; let mut out = std::io::stdout().lock();
    loop {
        let q = { let g = s.q.lock().unwrap(); let turn = s.turn.load(Acquire); let same = g.as_ref().is_none_or(|q| q.1.is_empty() || done == Some((q.0, turn))); let g = if same { { let t = s.nap(); s.bell.wait_timeout(g, t).unwrap().0 } } else { g }; g.clone() };
        let turn = s.turn.load(Acquire); let idle = s.asked.lock().unwrap().elapsed();
        match q { Some((id, w)) if !w.is_empty() && done != Some((id, turn)) && idle < LOOK * 6 => {
                done = Some((id, turn)); let r = answer(&s, id, w).pack(); if r != sent { if out.write_all(&(r.len() as u32).to_le_bytes()).and_then(|_| out.write_all(&r)).and_then(|_| out.flush()).is_err() { std::process::exit(0); } sent = r; } }
            _ => if idle > stay() && !s.busy.load(Acquire) && s.places.lock().unwrap().iter().all(|p| !matches!(p.is, Is::Opening | Is::First | Is::Older)) { let l: Vec<_> = s.places.lock().unwrap().iter().filter_map(|p| p.names.clone()).collect(); for n in l { let n = n.read().unwrap(); n.save_again(&lists(), old(n.letter, DAY) || crate::ear::many(&crate::home(), n.letter)); } std::process::exit(0); } }
    }
}
fn old(c: char, most: Duration) -> bool { std::fs::metadata(names::file(&lists(), c)).and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok()).is_none_or(|t| t > most) }
fn answer(s: &Shared, id: u32, words: String) -> Reply {
    let (lists, how) = { let p = s.places.lock().unwrap(); (p.iter().filter_map(|p| p.names.clone()).collect::<Vec<_>>(), if p.iter().any(|p| p.is == Is::First) { How::Reading(p.iter().filter(|p| p.is == Is::First).map(|p| p.walk.count.load(Relaxed) as u64).sum()) } else if p.iter().any(|p| p.is == Is::Opening) { How::Opening } else if p.iter().all(|p| p.is == Is::Failed) { How::Failed } else { How::Ready }) };
    let g: Vec<_> = lists.iter().map(|l| l.read().unwrap()).collect(); let r: Vec<&Names> = g.iter().map(|g| &**g).collect(); let (v, all) = names::best(&r, &Ask { words, ..Default::default() }, MOST);
    Reply { id, all: all as u64, how, hits: v.into_iter().map(|(d, i)| { let n = r[d as usize]; Hit { name: n.name(i).into(), folder: n.folder(i), dir: n.is_dir(i) } }).collect() }
}
/// Keeps a list and gives it back as it lies on the drive. None: it goes on as it is. One with something still due never takes the place of another.
fn kept_anew(n: &Names) -> Option<Names> { let to = lists(); if n.kept_to() == 0 { n.save_new(&to); return None; } n.anew(&to).ok().flatten() }
/// One drive: its list from last time, what changed since, and then what changes while somebody asks.
fn keep(s: &Shared, i: usize, c: char) {
    let set = |is: Is, n: Option<Arc<RwLock<Names>>>| { { let mut p = s.places.lock().unwrap(); p[i].is = is; if n.is_some() { p[i].names = n; } } s.turn.fetch_add(1, AcqRel); pace(s); s.bell.notify_all(); };
    let mut list = Names::load(&lists(), c).or_else(|| Names::load(&crate::home(), c)).map(|mut n| { let (j, at) = n.upto(); n.hear(crate::ear::noted(&crate::home(), c, j, at)); n }).map(|n| Arc::new(RwLock::new(n))); let mut walked: Option<Instant> = None; let (mut fresh, mut still) = (false, false); let mut anew: Option<Instant> = None;
    if let Some(l) = &list { let n = l.read().unwrap(); fresh = n.follows(); if !fresh && !n.has_journal() && !old(c, OLD) { fresh = true; still = true; } drop(n); set(if still { Is::Still } else if fresh { Is::Ready } else { Is::Older }, Some(l.clone())); }
    loop {
        if !fresh {
            set(if list.is_some() { Is::Older } else { Is::First }, None); let w = s.places.lock().unwrap()[i].walk.clone(); w.count.store(0, Relaxed);
            // How far it is: a sign now and then, for whoever waits for it.
            // With an older list there are answers already, so nobody waits for this.
            let hands = if list.is_some() { 2 } else { 8 }; let over = AtomicBool::new(false); let r = thread::scope(|t| { t.spawn(|| { let mut k = 0; while !over.load(Acquire) { thread::sleep(Duration::from_millis(50)); k += 1; if k % 20 == 0 { s.turn.fetch_add(1, AcqRel); } } }); let r = Names::read(c, &format!("{c}:\\"), &w, hands); over.store(true, Release); r });
            match r {
                Ok(n) => { let n = Arc::new(RwLock::new(n)); set(Is::Older, Some(n.clone())); still = names::follow(&n).is_none(); /* Opened again from the file, it takes hardly any memory. */ let less = kept_anew(&n.read().unwrap()); let n = less.map_or(n, |n| Arc::new(RwLock::new(n))); list = Some(n.clone()); fresh = true; walked = Some(Instant::now()); set(if still { Is::Still } else { Is::Ready }, Some(n)); only_one(c); }
                Err(_) => { set(if list.is_some() { Is::Still } else { Is::Failed }, None); return; }
            }
        }
        let Some(l) = &list else { return };
        if !still && s.asked.lock().unwrap().elapsed() < LOOK {
            s.busy.store(true, Release); let less = { let n = l.read().unwrap(); /* If it didn't work, not again right away: these files are large. */ if n.littered(300_000) && n.kept_to() != 0 && anew.is_none_or(|t| t.elapsed() > AGE) { anew = Some(Instant::now()); kept_anew(&n) } else { None } };
            if let Some(n) = less { let n = Arc::new(RwLock::new(n)); list = Some(n.clone()); set(Is::Ready, Some(n)); }
            else { match names::follow(l) { Some(new) => if new { s.turn.fetch_add(1, AcqRel); s.bell.notify_all(); },
                // Never one reading right after the other: if the last one was a moment ago, a new one won't help.
                None => if walked.is_some_and(|t| t.elapsed() < AGE) { still = true; set(Is::Still, None); } else { fresh = false; } } }
            s.busy.store(false, Release); if !fresh { continue; } for _ in 0..9 { thread::sleep(Duration::from_millis(100)); }
        }
        // Under the same lock as the next question: it can't slip in between looking and waiting.
        let g = s.q.lock().unwrap(); let t = s.nap(); drop(s.bell.wait_timeout(g, t));
    }
}

#[cfg(test)]
mod tests {
    use super::*; use names::tests::{ask as asked, made, read, right};
    /// What the helper does with a list after the first walk: kept, and opened again from there. One that can't go on from there replaces nothing.
    #[test]
    fn a_list_is_kept_and_opened_again() {
        let d = made("again"); std::fs::write(d.join("lighthouse.txt"), "x").unwrap(); let l = RwLock::new(read(&d)); names::follow(&l).unwrap(); let n = l.into_inner().unwrap(); let c = n.letter; let at = names::file(&lists(), c);
        let mut m = kept_anew(&n).expect("opened again"); assert!(m.upto() == n.upto() && m.len() == n.len()); right(&m, &d); let before = std::fs::read(&at).unwrap();
        m.hear(Some((std::iter::once(9).collect(), n.upto().1 + 8))); assert_eq!(m.kept_to(), 0); assert!(kept_anew(&m).is_none()); assert!(!m.save_again(&lists(), true)); assert_eq!(std::fs::read(&at).unwrap(), before, "something was still due");
        // While it is in use a newer one can take its place, and what was open goes on.
        std::fs::write(d.join("lighthouse two.txt"), "x").unwrap(); let l = RwLock::new(Names::load(&lists(), c).unwrap()); names::follow(&l).unwrap(); let q = kept_anew(&l.read().unwrap()).expect("again, while the old one is open"); assert_eq!(asked(&q, "lighthouse"), ["lighthouse two.txt", "lighthouse.txt"]); assert_eq!(asked(&n, "lighthouse"), ["lighthouse.txt"]);
        // Somebody else holds the file and lets nobody change it: the list goes on as it is, nothing half finished stays.
        { use std::os::windows::fs::OpenOptionsExt; drop(m); drop(l); let q2 = q; let _h = std::fs::OpenOptions::new().read(true).share_mode(1).open(&at).unwrap(); assert!(kept_anew(&q2).is_none()); assert_eq!(asked(&q2, "lighthouse").len(), 2); assert!(!at.with_extension("noren").exists() && at.exists()); }
    }
    #[test]
    fn an_answer_arrives_as_it_was_sent() {
        let r = Reply { id: 7, all: 1234567, how: How::Reading(99), hits: vec![Hit { name: "École 写真.png".into(), folder: r"C:\Users\Aya".into(), dir: false }, Hit { name: "Harbour".into(), folder: "D:\\".into(), dir: true }] }; let b = r.pack(); assert_eq!(Reply::unpack(&b), Some(r.clone())); assert_eq!(r.hits[1].path(), r"D:\Harbour"); assert_eq!(r.hits[0].path(), r"C:\Users\Aya\École 写真.png");
        for n in 0..b.len() { assert!(Reply::unpack(&b[..n]).is_none()); } for i in 0..b.len() { let mut c = b.clone(); c[i] ^= 0xff; let _ = Reply::unpack(&c); }
    }
    #[test]
    fn the_lists_go_where_kaido_keeps_its_own() {
        let d = crate::home().join("where"); let (k, o) = (d.join("Kaido"), d.join("Noren")); assert_eq!(place(k.clone(), o.clone()), o, "no Kaidō"); assert!(!k.exists());
        std::fs::create_dir_all(k.join("Names")).unwrap(); assert_eq!(place(k.clone(), o.clone()), o, "Kaidō taken away, or never searched"); std::fs::write(k.join("Names/C.new"), "x").unwrap(); assert_eq!(place(k.clone(), o.clone()), o, "half written");
        std::fs::write(k.join("Names/C.names"), "x").unwrap(); assert_eq!(place(k.clone(), o.clone()), k);
    }
    #[test]
    fn a_test_never_gets_to_the_real_list() { if std::env::var_os("KAIDO_HOME").is_none() && std::env::var_os("NOREN_HOME").is_some() { assert!(kaido().starts_with(crate::home())); } }
}

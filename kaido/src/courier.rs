//! Copying, and moving to another drive. Hikyaku's engine does the work and reads every copy back from the drive.
//!
//! A move is a checked copy first. Only what has arrived whole, and hasn't changed since, goes from its old place into Kaidō's bin.
//! There it is looked at once more, with nobody able to write to it, and then it goes for good, so that a move frees its space (`Do::Settle`).
//! If anything about that isn't sure, it stays in the bin. Only a drive that can't have a bin (FAT32, exFAT) is different: there the
//! originals go at once (`bin::shed`), exactly the files that arrived and were checked, and nothing that came or changed since.
//! A copy never touches its original.
use crate::{words::{self, tr}, bin::{self, Item}, list, problem_list::Problem, problems::{note, Detail}, work::{Do, News, Wake}};
use crate::safe::{settle, Known, Sure, Tally, Why};
use hikyaku::transfer::{self, Conflict, Control, Entry, Job, Mode, Originals, Pending, RecoveryAction};
use std::{collections::{HashMap, HashSet, VecDeque}, fs, path::{Path, PathBuf}, sync::{atomic::{AtomicBool, AtomicUsize, Ordering::*}, mpsc::*, Arc, Mutex}, thread::{self, JoinHandle}, time::{Duration, Instant}};

/// What is to go where. The things may come from several folders.
#[derive(Clone, Debug)]
pub struct Order { pub groups: Vec<(String, Vec<Item>)>, pub to: String, /** A move: it leaves its old place. */ pub gone: bool }
/// Something that isn't finished: interrupted, or some files couldn't be copied.
#[derive(Clone, Debug)]
pub struct Left { id: String, revision: String, pub order: Order, pub files: usize, pub done: usize }
impl Left {
    /// The line at the bottom. What couldn't come along (a link to another place) isn't among the files counted, so all of those can be done and something is still missing.
    pub fn words(&self) -> String {
        let to = crate::app::last(&self.order.to); if self.done >= self.files { return fill!("Not everything could be copied to “{to}”. You can try again.", to = to); }
        fill!("Not everything was copied to “{to}”: {files} done.||so many of so many files", to = to, files = count!("{a} of {n} files", self.files, a = crate::list::number(self.done as u64)))
    }
}
enum Load { New(Order), On(Left), Forget(Left), Look }
/// Files with these names are there already. The engine waits for the answer.
pub struct Clash { pub n: usize, pub first: String, pub gone: bool, pub to: String, pub tell: Tell }
/// Who waits for the answer: the engine, or nobody, and then it begins with it.
pub enum Tell { Engine(Sender<Conflict>), Near(crate::meet::Meet) }
#[derive(Debug)]
pub struct Done { pub order: Order, pub files: usize, pub bytes: u64, pub took: Duration, pub stopped: bool, pub failed: usize, /** The first that failed, and why. */ pub first: Option<(String, String)>, pub skipped: usize, /** Why it ended early. */ pub wrong: Option<String>,
    /** What is new at the destination, for taking it back, each with its mark. Empty if something was there before. */ pub tops: Vec<(Item, u64)>, /** The deletions the originals are in. */ pub batches: Vec<String>, /** Things that stayed where they were, although they were to move. */ pub stayed: usize, /** One that carries something the other drive can't hold. */ pub lacks: Option<String>, /** Gone from a drive without a bin, so nothing can bring them back there. */ pub shed: usize, /** Arrived whole, but their originals couldn't go, or not all of them. */ pub left: usize, /** The same, because something in them is new or different from its copy. */ pub newer: usize, /** Whether anything at all went for good. */ pub went: bool, /** The copies are written down on their drive, so the originals may go for good. */ pub frees: bool }

pub struct Haul { ctl: Arc<Control>, pub to: String, pub gone: bool, pub n: usize, pub paused: AtomicBool, by_hand: AtomicBool, marks: Mutex<VecDeque<(Instant, u64, u64)>>, /** The originals that leave a drive without a bin, and how many files that are. */ shed: Tally, sheds: AtomicUsize }
impl Haul {
    fn new(o: &Order) -> Haul { Haul { ctl: Arc::new(Control::default()), to: o.to.clone(), gone: o.gone, n: o.groups.iter().map(|g| g.1.len()).sum(), paused: AtomicBool::new(false), by_hand: AtomicBool::new(false), marks: Mutex::new(VecDeque::new()), shed: Tally::default(), sheds: AtomicUsize::new(0) } }
    pub fn pause(&self, on: bool) { self.paused.store(on, Release); self.marks.lock().unwrap().clear(); self.ctl.set_paused(on); }
    pub fn stop(&self) { self.by_hand.store(true, Release); self.halt(); }
    fn halt(&self) { self.shed.stop.store(true, Release); self.ctl.stop(); }
    /// Everything has arrived and was checked, only the originals are still leaving.
    pub fn sheds(&self) -> bool { self.sheds.load(Acquire) > 0 }
    /// What is happening, and how much of it is done, from 0 to 1.
    pub fn words(&self) -> (String, f64) {
        let all = self.sheds.load(Acquire); if all > 0 { let n = self.shed.files.load(Relaxed); let s = fill!("Copied and checked. The originals are leaving: {files}", files = count!("{a} of {n} files", all, a = list::number(n))); return (if self.paused.load(Relaxed) { fill!("{s}. Paused", s = s) } else { s }, n as f64 / all as f64); }
        let c = &self.ctl; let what = if self.gone { tr("Moving") } else { tr("Copying") }; let (bytes, all, files) = (c.bytes.load(Relaxed), c.total.load(Relaxed), c.count.load(Relaxed)); let (now, whole) = c.progress(true);
        let ready = c.complete.load(Relaxed) + c.failed.load(Relaxed) + c.skipped.load(Relaxed);
        if c.workers.load(Relaxed) == 0 { return (if files == 0 { fill!("{what}: looking through it", what = what) } else { count!("{what}: {n} files found so far, {all}", files, what = what, all = list::size(all)) }, 0.0); }
        let mut m = self.marks.lock().unwrap(); let t = Instant::now(); if m.back().is_none_or(|x| t - x.0 > Duration::from_millis(100)) { m.push_back((t, bytes, now)); } while m.len() > 2 && t - m[0].0 > Duration::from_secs(4) { m.pop_front(); }
        let part = if whole == 0 { 0.0 } else { now as f64 / whole as f64 }; let mut s = fill!("{what}: {files}, {a} of {all}||how much is copied", what = what, files = count!("{a} of {n} files", files, a = list::number(ready as u64)), a = list::size(bytes.min(all)), all = list::size(all));
        if self.paused.load(Relaxed) { return (fill!("{s}. Paused", s = s), part); } let secs = m.back().unwrap().0.duration_since(m[0].0).as_secs_f64();
        if secs > 1.0 { s = words::list(&[&s, &pace((bytes - m[0].1.min(bytes)) as f64 / secs, (now - m[0].2.min(now)) as f64 / secs, whole.saturating_sub(now))]); } (s, part)
    }
}
/// How fast, and how much longer.
fn pace(bytes: f64, work: f64, left: u64) -> String {
    let s = if bytes >= 1.0 { fill!("{s} a second", s = list::size(bytes as u64)) } else { tr("checking").into() }; let t = if work >= 1.0 { (left as f64 / work).ceil() as u64 } else { 0 }; if t < 2 { return s; }
    words::list(&[&s, &if t < 90 { count!("{n} seconds left", t) } else if t < 5400 { count!("{n} minutes left", (t + 30) / 60) } else { fill!("{h} hours left", h = words::tenth(t as f64 / 3600.0)) }])
}

/// The originals are on their way into the bin. Counts down by itself.
pub struct Busy(Arc<AtomicUsize>);
impl Busy { pub(crate) fn new(n: &Arc<AtomicUsize>) -> Busy { n.fetch_add(1, AcqRel); Busy(n.clone()) } }
impl Drop for Busy { fn drop(&mut self) { self.0.fetch_sub(1, AcqRel); } }

pub struct Courier { settling: Arc<AtomicUsize>, load: Sender<Load>, pub now: Arc<Mutex<Option<Arc<Haul>>>>, waiting: Arc<AtomicUsize>, over: Arc<AtomicBool> }
fn place() -> PathBuf { bin::home().join("Transfers") }

impl Courier {
    pub fn start(tell: Sender<News>, wake: Wake, jobs: Sender<Do>, pending: Arc<AtomicUsize>) -> (Courier, JoinHandle<()>) {
        let (load, todo) = channel::<Load>(); let (now, waiting, over) = (Arc::new(Mutex::new(None)), Arc::new(AtomicUsize::new(0)), Arc::new(AtomicBool::new(false))); let settling = Arc::new(AtomicUsize::new(0)); let c = Courier { settling: settling.clone(), load, now: now.clone(), waiting: waiting.clone(), over: over.clone() };
        let hand = thread::spawn(move || {
            let say = |n: News| { let _ = tell.send(n); wake(); }; let dir = place();
            while let Ok(l) = todo.recv() {
                if over.load(Acquire) { break; }
                match l {
                    Load::Look => {}
                    Load::Forget(l) => { if !matches!(transfer::forget(&dir, &l.id, false), Ok(None)) { note(Problem::Carry, Detail::None); let _ = transfer::forget(&dir, &l.id, true); } }
                    Load::New(o) => { let h = Arc::new(Haul::new(&o)); *now.lock().unwrap() = Some(h.clone()); waiting.fetch_sub(1, AcqRel); if over.load(Acquire) { break; } wake(); let (d, away) = carry(o, None, &h, &dir, &tell, &wake); finish(d, away, &h, &over, &say, &jobs, &pending, &settling); *now.lock().unwrap() = None; }
                    Load::On(l) => { let h = Arc::new(Haul::new(&l.order)); *now.lock().unwrap() = Some(h.clone()); waiting.fetch_sub(1, AcqRel); if over.load(Acquire) { break; } wake(); let (d, away) = carry(l.order.clone(), Some(&l), &h, &dir, &tell, &wake); finish(d, away, &h, &over, &say, &jobs, &pending, &settling); *now.lock().unwrap() = None; }
                }
                say(News::Lefts(lefts(&dir)));
            }
        });
        let _ = c.load.send(Load::Look); (c, hand)
    }
    pub fn give(&self, o: Order) { self.waiting.fetch_add(1, AcqRel); let _ = self.load.send(Load::New(o)); }
    pub fn go_on(&self, l: Left) { self.waiting.fetch_add(1, AcqRel); let _ = self.load.send(Load::On(l)); }
    pub fn forget(&self, l: Left) { let _ = self.load.send(Load::Forget(l)); }
    /// Is there something that can go on? A drive that comes back may bring it.
    pub fn look(&self) { let _ = self.load.send(Load::Look); }
    /// How many wait behind the one that is running.
    pub fn waiting(&self) -> usize { self.waiting.load(Acquire) }
    pub fn haul(&self) -> Option<Arc<Haul>> { self.now.lock().unwrap().clone() }
    pub fn busy(&self) -> bool { self.waiting() > 0 || self.now.lock().unwrap().is_some() || self.settling.load(Acquire) > 0 }
    /// Ends soon. What was running can go on at the next start.
    pub fn end(&self) { self.over.store(true, Release); if let Some(h) = self.haul() { h.halt(); } let _ = self.load.send(Load::Look); }
}
/// Hikyaku's words, with the names things have here.
fn ours(s: &str) -> String { let mut s = s.to_string(); for (theirs, own) in [
    ("The drive was disconnected. Connect it and resume the transfer in Recovery", tr("The drive was disconnected. Connect it again and press “Go on”")), ("The drive is full. Make room and resume the transfer in Recovery", tr("The drive is full. Make room and press “Go on”")),
    ("Something unexpected stopped the transfer. Finished files are complete. Open Recovery to go on.", tr("Something unexpected stopped it. Finished files are complete. Press “Go on”.")), ("Open Recovery and choose the transfer again.", tr("Press “Go on” again.")),
    ("The record changed in the meantime. Open Recovery again and look at it once more.", tr("Its record changed in the meantime. Press “Go on” again.")), ("This transfer isn’t in Recovery any more. Start it again.", tr("It can't go on any more. Start it again."))] { s = s.replace(hikyaku::words::tr(theirs), own); } s }
/// Everything that can go on. Finished ones are forgotten: names of files don't pile up here.
fn lefts(dir: &Path) -> Vec<Left> {
    let Ok(v) = transfer::pending(dir) else { return vec![] }; let mut out = vec![];
    let open: HashSet<&str> = v.iter().map(|p| p.id()).collect(); for e in fs::read_dir(dir).into_iter().flatten().flatten() { let n = e.file_name(); let n = n.to_string_lossy(); if n.ends_with(".job") && !open.contains(&*n) { let _ = transfer::forget(dir, &n, false); } }
    for p in v { if let Pending::Ready { id, revision, job, files, completed, .. } = p { out.push(Left { id, revision, files, done: completed, order: Order { gone: job.originals == Originals::Bin, to: plain(&job.destination), groups: groups(job.sources.iter().map(|p| plain(p))) } }); } } out
}
/// Paths by the folder they are in. Whether each one is a folder isn't known yet.
pub fn groups(v: impl Iterator<Item = String>) -> Vec<(String, Vec<Item>)> {
    let mut out: Vec<(String, Vec<Item>)> = vec![];
    for p in v { let p = p.trim_end_matches('\\'); let Some((d, n)) = p.rsplit_once('\\') else { continue }; if n.is_empty() { continue; } let d = if d.ends_with(':') { format!("{d}\\") } else { d.to_string() }; let i = Item { name: n.into(), dir: false, size: 0 }; match out.iter_mut().find(|g| g.0 == d) { Some(g) => g.1.push(i), None => out.push((d, vec![i])) } } out
}
/// A path as people write it, without the sign for long ones.
fn plain(p: &Path) -> String { crate::safe::plain(&p.to_string_lossy()) }
fn at(d: &str, n: &str) -> String { exact(&format!(r"{}\{n}", d.trim_end_matches('\\'))) }
use crate::safe::far as long;
/// Windows drops a point or a space at the end of a name, and `report.` would become `report`, another file.
fn exact(p: &str) -> String { if p.split('\\').any(|c| c.ends_with(['.', ' '])) { long(p) } else { p.into() } }
/// Where it really is: a drive can be shown as a folder, and a folder as a drive.
fn real(d: &str) -> Option<String> { transfer::resolve_existing(Path::new(&exact(d))).ok().map(|p| plain(&p)) }
fn is_ok(e: &Entry) -> bool { !matches!(e.status.as_str(), "Failed" | "Skipped") }

pub type Away = Vec<(String, Vec<(Item, u64)>)>;
/// Copies, and says what may leave its old place.
fn carry(mut o: Order, on: Option<&Left>, h: &Haul, dir: &Path, tell: &Sender<News>, wake: &Wake) -> (Done, Away) {
    // The same folder by another name, a drive made from a folder for example. Nothing has to move there.
    if let Some(to) = real(&o.to).filter(|_| o.gone && on.is_none()).map(|t| t.to_lowercase()) { let all = o.groups.clone(); o.groups.retain(|g| real(&g.0).is_none_or(|d| d.to_lowercase() != to));
        if o.groups.is_empty() { let n = all.iter().map(|g| g.1.len()).sum(); return (Done { order: Order { groups: all, ..o }, files: 0, bytes: 0, took: Duration::ZERO, stopped: false, failed: 0, first: None, skipped: 0, wrong: Some(tr("It is in this folder already.").into()), tops: vec![], batches: vec![], stayed: n, lacks: None, shed: 0, left: 0, newer: 0, went: false, frees: false }, vec![]); } }
    // Which of them lie on a drive that can't have a bin, and which drive that is, before anything is read.
    let cards: HashMap<String, bin::Card> = if o.gone { o.groups.iter().filter_map(|g| Some((g.0.clone(), crate::safe::exactly(&g.0).ok().and_then(|h| bin::card_in(&h, &g.0)).filter(|c| c.bare && bin::stick(&g.0))?))).collect() } else { HashMap::new() };
    let c = &*h.ctl; let t = Instant::now(); let began = std::time::SystemTime::now(); let sources: Vec<PathBuf> = o.groups.iter().flat_map(|(d, v)| v.iter().map(move |i| PathBuf::from(at(d, &i.name)))).collect();
    let old: HashSet<String> = sources.iter().filter_map(|p| p.file_name()).filter(|n| fs::symlink_metadata(at(&o.to, &n.to_string_lossy())).is_ok()).map(|n| n.to_string_lossy().to_lowercase()).collect();
    let before: HashSet<String> = if on.is_none() { transfer::pending(dir).map_or(HashSet::new(), |v| v.iter().map(|p| p.id().to_string()).collect()) } else { HashSet::new() };
    // What had left before it was interrupted. It isn't "still where it was".
    let gone: HashSet<&PathBuf> = if on.is_some() && o.gone { sources.iter().filter(|p| matches!(fs::symlink_metadata(p), Err(e) if e.kind() == std::io::ErrorKind::NotFound) && p.parent().is_some_and(|d| d.is_dir())).collect() } else { HashSet::new() };
    let r = fs::create_dir_all(dir).and_then(|_| match on {
        Some(l) => transfer::reviewed_action(dir, &l.id, &l.revision, RecoveryAction::Resume, c),
        // The last word is only a note for later: with "Bin" it was a move, and the engine itself never touches an original.
        None => transfer::run_interactive(&Job { sources: sources.clone(), destination: PathBuf::from(exact(&o.to)), mode: Mode::Copy, conflict: Conflict::Ask, algorithm: "BLAKE3".into(), workers: 0, expected: String::new(), originals: if o.gone { Originals::Bin } else { Originals::Keep } }, c, dir, &|rows| {
            let (tx, rx) = channel(); let first = rows.first().and_then(|r| r.target.file_name()).map_or(String::new(), |n| n.to_string_lossy().into_owned());
            let _ = tell.send(News::Clash(Clash { n: rows.len(), first, gone: o.gone, to: o.to.clone(), tell: Tell::Engine(tx) })); wake(); Ok(rx.recv().unwrap_or(Conflict::Ask))
        }),
    });
    let log = std::mem::take(&mut *c.log.lock().unwrap()); 
    // The engine also stops by itself, when the drive is full or gone. Then its reason has to be said.
    let stopped = matches!(&r, Err(e) if h.by_hand.load(Acquire) || e.to_string() == "Stopped");
    // Stopped by hand: nobody wants to go on with it, so its unfinished pieces go. What is finished stays.
    if stopped && h.by_hand.load(Acquire) { if let Ok(v) = transfer::pending(dir) { for p in v { let mine = match on { Some(l) => l.id == p.id(), None => !before.contains(p.id()) }; if mine { let _ = transfer::forget(dir, p.id(), false); } } } }
    let bad = log.iter().find(|e| e.status == "Failed"); if bad.is_some() || (r.is_err() && !stopped) { note(Problem::Carry, match &r { Err(e) => e.raw_os_error().map_or(Detail::None, Detail::System), Ok(_) => Detail::None }); }
    // What was finished before the interruption is read once more, before its originals leave: the drive may have been damaged meanwhile.
    let sure = match on { Some(l) if o.gone && r.is_ok() => { let ok = transfer::recheck(dir, &l.id, c).is_ok(); let again = std::mem::take(&mut *c.log.lock().unwrap()); again_whole(ok, &again) } _ => true };
    if !sure && !c.is_stopped() { note(Problem::Carry, Detail::None); }
    let gap = if on.is_some() && r.is_ok() { missing(&o, &log) } else { (0, None) };
    let good: Vec<&Entry> = log.iter().filter(|e| is_ok(e)).collect(); let tops = if on.is_some() { vec![] } else { tops(&o, &good, &old, log.iter().all(is_ok), began) };
    let (whole, lacks) = if o.gone && r.is_ok() && sure { settled(&o, &log) } else { (vec![], None) };
    let (mut away, mut shed, mut left, mut newer): (Away, usize, usize, usize) = (vec![], 0, 0, 0); let (bare, other): (Vec<_>, Vec<_>) = whole.into_iter().partition(|g| cards.contains_key(&g.0));
    let frees = !other.is_empty() && real(&o.to).is_some_and(|to| firm(&to, &other));
    for (d, v) in other { away.push((d, v.into_iter().map(|w| { let m = w.tree.mark(&w.root); (w.item, m) }).collect())); }
    h.sheds.store(bare.iter().flat_map(|g| &g.1).map(|w| w.tree.files.len()).sum(), Release); if h.sheds() { wake(); }
    // Nothing can bring these back. So the other drive has to have written down everything first, and whatever could be different is read once more.
    let firm = !bare.is_empty() && real(&o.to).is_some_and(|to| firm(&to, &bare));
    let start = began.duration_since(std::time::UNIX_EPOCH).map_or(0, |d| (d.as_nanos() / 100) as u64) + 116_444_736_000_000_000;
    for (d, v) in bare.into_iter().filter(|_| firm) { let hold = || while h.paused.load(Acquire) && !h.shed.stopped() { thread::sleep(Duration::from_millis(50)); };
        let v: Vec<(Item, Known)> = v.into_iter().map(|w| w.known(on.is_some(), start)).collect();
        let r = bin::shed(&d, &v, cards[&d], &h.shed, &hold); shed += r.moved; let k = r.failed.iter().filter(|f| f.1 == Why::Changed).count(); newer += k; left += r.failed.len() - k; for (_, w) in r.failed.iter().filter(|f| !matches!(f.1, Why::Stopped | Why::Part | Why::Changed)).take(1) { note(Problem::Away, Detail::System(w.code() as i32)); } }
    let n: usize = o.groups.iter().map(|g| g.1.len()).sum(); let stayed = if o.gone { n.saturating_sub(away.iter().map(|g| g.1.len()).sum::<usize>() + shed + if r.is_ok() { gone.len() } else { 0 }) } else { 0 }; let went = shed + h.shed.files.load(Relaxed) as usize + h.shed.folders.load(Relaxed) as usize > 0;
    (Done { files: good.len(), bytes: good.iter().map(|e| e.size).sum(), took: t.elapsed(), stopped, lacks, failed: log.iter().filter(|e| e.status == "Failed").count() + gap.0, first: bad.map(|e| (e.source.file_name().unwrap_or_default().to_string_lossy().into_owned(), e.detail.clone())).or(gap.1), skipped: log.iter().filter(|e| e.status == "Skipped").count(), wrong: if sure || c.is_stopped() { r.err().filter(|_| !stopped).map(|e| ours(&e.to_string())) } else { Some(tr("A copy that was finished earlier isn't the same as its original any more.").into()) }, tops, batches: vec![], stayed, shed, left, newer, went, frees, order: o }, away)
}
fn finish(d: Done, away: Away, h: &Haul, over: &AtomicBool, say: &dyn Fn(News), jobs: &Sender<Do>, pending: &AtomicUsize, settling: &Arc<AtomicUsize>) {
    if over.load(Acquire) && h.ctl.is_stopped() { return; }
    if away.is_empty() { say(News::Carried(d)); } else { pending.fetch_add(1, AcqRel); let _ = jobs.send(Do::Settle(d, away, Busy::new(settling))); }
}
fn again_whole(ok: bool, log: &[Entry]) -> bool { ok && log.iter().all(|e| e.status == "Matched") }
/// Whether nothing in it came from somebody else while it was being copied: taking the copy back would take that along.
pub(crate) fn all_ours(root: &str, n: &str, good: &[&Entry], began: std::time::SystemTime) -> bool {
    let late = began.duration_since(std::time::UNIX_EPOCH).map_or(0, |d| (d.as_nanos() / 100) as u64) + 116_444_736_000_000_000 + 20_000_000; let p = PathBuf::from(long(&at(root, n))); let Ok(m) = fs::symlink_metadata(&p) else { return false }; let mut t = Tree::default(); if !walk(&p, &m, &mut t) { return false; }
    let mine: HashMap<String, u64> = good.iter().map(|e| (plain(&e.target).to_lowercase(), e.size)).collect(); t.files.iter().all(|(p, size, time)| *time <= late && mine.get(&plain(p).to_lowercase()) == Some(size))
}
/// What stands at the destination now and wasn't there before. Nothing at all if something went into a folder that was there.
fn tops(o: &Order, good: &[&Entry], old: &HashSet<String>, whole: bool, began: std::time::SystemTime) -> Vec<(Item, u64)> {
    let root = transfer::resolve_existing(Path::new(&o.to)).map_or(o.to.clone(), |p| plain(&p)); let root = root.trim_end_matches('\\').to_lowercase(); let mut seen: HashSet<String> = HashSet::new(); let mut names = vec![];
    for e in good { let p = plain(&e.target); let v: Vec<&str> = p.split('\\').collect(); let k = root.split('\\').count(); if v.len() <= k || v[..k].join("\\").to_lowercase() != root { return vec![]; } let n = v[k]; if old.contains(&n.to_lowercase()) { return vec![]; } if seen.insert(n.to_lowercase()) { names.push(n.to_string()); } }
    // An empty folder leaves no entry behind.
    if whole { for (d, i) in o.groups.iter().flat_map(|g| g.1.iter().map(move |i| (&g.0, i))) { let l = i.name.to_lowercase(); if !old.contains(&l) && !seen.contains(&l) && Path::new(&at(d, &i.name)).is_dir() && Path::new(&at(&o.to, &i.name)).is_dir() { seen.insert(l); names.push(i.name.clone()); } } }
    names.into_iter().map(|n| { let m = fs::symlink_metadata(at(&o.to, &n)).ok()?; let k = mark(&o.to, &n)?; if !all_ours(&root, &n, good, began) { return None; } Some((Item { dir: m.is_dir(), size: if m.is_dir() { 0 } else { m.len() }, name: n }, k)) }).collect::<Option<Vec<_>>>().unwrap_or_default()
}
/// The things whose every file has arrived and is still the same as its copy, each with its mark. Whatever is new or changed since
/// then keeps its whole thing where it is, and so does a file that failed or was left out. Also one that carries what the other drive can't hold.
fn settled(o: &Order, log: &[Entry]) -> (Vec<(String, Vec<Whole>)>, Option<String>) {
    let mut map: HashMap<String, &Entry> = HashMap::new(); let mut stuck: HashSet<String> = HashSet::new();
    let mut stick = |p: &str| { let mut p = p; while stuck.insert(p.to_string()) { match p.rsplit_once('\\') { Some((up, _)) => p = up, None => break } } };
    // Two names that differ only in capitals are one name here, so neither of them is sure.
    for e in log { let p = plain(&e.source).to_lowercase(); if !is_ok(e) || map.contains_key(&p) { stick(&p); } else { map.insert(p, e); } }
    let (mut out, mut lacks): (Vec<(String, Vec<Whole>)>, Option<String>) = (vec![], None); let Some(to) = real(&o.to) else { return (out, lacks) };
    for (d, v) in &o.groups {
        let Some(from) = real(d) else { continue }; let mut w = vec![];
        for i in v { let root = at(&from, &i.name); if stuck.contains(&plain(Path::new(&root)).to_lowercase()) { continue; } let Ok(m) = fs::symlink_metadata(at(d, &i.name)) else { continue }; let mut t = Tree::default(); let root = PathBuf::from(long(&root)); if !walk(&root, &m, &mut t) { continue; }
            let there = |p: &Path| map.get(&plain(p).to_lowercase()).map(|e| &e.target); let bare = AtomicBool::new(false);
            let n = t.files.len().div_ceil(8).max(1); let same = thread::scope(|s| t.files.chunks(n).map(|c| { let (there, bare) = (&there, &bare); s.spawn(move || c.iter().all(|(p, size, time)| there(p).is_some_and(|e| fs::symlink_metadata(e).is_ok_and(|m| m.is_file() && m.len() == *size && near(&m, *time)) && { let k = holds(p, e); if k == Some(false) { bare.store(true, Release); } k == Some(true) }))) }).collect::<Vec<_>>().into_iter().all(|h| h.join().unwrap_or(false)));
            // What is attached to a folder isn't copied at all.
            let dirs: Vec<_> = t.dirs.iter().map(|d| extras(d)).collect(); if bare.load(Acquire) || dirs.iter().flatten().any(|d| !d.is_empty()) { lacks.get_or_insert(i.name.clone()); continue; }
            // A file may have a folder's name over there, and an empty folder leaves no word about that.
            let goal = PathBuf::from(long(&at(&to, &i.name))); let same = same && dirs.iter().all(|d| d.is_some()) && t.dirs.iter().all(|d| d.strip_prefix(&root).is_ok_and(|r| if r.as_os_str().is_empty() { goal.is_dir() } else { goal.join(r).is_dir() }));
            if same { let over = t.files.iter().filter_map(|f| there(&f.0).cloned()).collect(); w.push(Whole { item: Item { name: i.name.clone(), dir: m.is_dir(), size: if m.is_dir() { 0 } else { m.len() } }, tree: t, root, over }); } }
        if !w.is_empty() { out.push((d.clone(), w)); }
    } (out, lacks)
}
/// One thing that has arrived whole: what is in it, and where each of its files is now.
struct Whole { item: Item, tree: Tree, root: PathBuf, over: Vec<PathBuf> }
impl Whole {
    /// Which files are read once more before they go: all of them if it was begun earlier (`every`). Else those that somebody may have saved again since they were read,
    /// because a stick writes down the time only in steps of two seconds, and size and time could still be the same.
    fn known(self, every: bool, began: u64) -> (Item, Known) {
        let r = |p: &Path| p.strip_prefix(&self.root).unwrap_or(p).to_string_lossy().into_owned(); let read = |t: u64, e: &Path| every || t + 100_000_000 >= began || { use std::os::windows::fs::MetadataExt; !fs::symlink_metadata(e).is_ok_and(|m| m.last_write_time() == t) };
        let k = self.tree.files.iter().zip(&self.over).map(|((p, size, time), e)| { let e = PathBuf::from(long(&plain(e))); (r(p), Some(Sure { size: *size, time: *time, copy: read(*time, &e).then_some(e) })) }).chain(self.tree.dirs.iter().map(|d| (r(d), None))).collect(); (self.item, k)
    }
}
/// Whether the names of everything that arrived are on the drive over there, not only in Windows' memory. Each file's content is already: the engine sees to that.
/// An old kind of drive only writes down its folders when it is asked about its very top, others when they are asked about anything on them.
fn firm(to: &str, bare: &[(String, Vec<Whole>)]) -> bool {
    let of = |p: &str| crate::safe::exactly(p).ok().and_then(|h| crate::safe::volume(&h)); let all = || bare.iter().flat_map(|g| &g.1);
    if !to.starts_with(r"\\") { let (Some(k), top) = (of(to), to.get(..3).unwrap_or(to)) else { return false }; if matches!(k.1.as_str(), "FAT" | "FAT32" | "exFAT") { return of(top).is_some_and(|t| t == k) && settle(Path::new(top)); } }
    all().flat_map(|w| w.over.iter().map(|p| PathBuf::from(plain(p)))).take(20).chain(all().map(|w| PathBuf::from(at(to, &w.item.name))).take(20)).chain([PathBuf::from(to)]).any(|p| settle(&p))
}
/// What a finished "Go on" doesn't know: the notebook only has the files that could be read at the very beginning.
fn missing(o: &Order, log: &[Entry]) -> (usize, Option<(String, String)>) {
    let known: HashSet<String> = log.iter().map(|e| plain(&e.source).to_lowercase()).collect(); let (mut n, mut first) = (0, None); let mut add = |s: String| { n += 1; first.get_or_insert((s, tr("It was never copied: a link, something that can't be read, or it came later. Copy it again.").to_string())); };
    for (d, v) in &o.groups { let Some(from) = real(d) else { continue }; for i in v { let root = PathBuf::from(long(&at(&from, &i.name))); let Ok(m) = fs::symlink_metadata(&root) else { continue }; let mut t = Tree::default(); if !walk(&root, &m, &mut t) { add(i.name.clone()); } for f in &t.files { if !known.contains(&plain(&f.0).to_lowercase()) { add(f.0.file_name().unwrap_or_default().to_string_lossy().into_owned()); } } } }
    (n, first)
}
/// The other drive's clock may be coarser. Then its time is a round one: whole two seconds on old sticks, hundredths on newer ones.
fn near(m: &fs::Metadata, t: u64) -> bool { use std::os::windows::fs::MetadataExt; let n = m.last_write_time(); let d = n.abs_diff(t); d == 0 || d <= 20_000_000 && n % 20_000_000 == 0 || d <= 100_000 && n % 100_000 == 0 }

/// What is attached to a file or folder beside its content, with its size. The note that it came from the internet doesn't count.
/// None: Windows didn't say, a scanner holds it for example. That is not the same as nothing, so whoever asks leaves it where it is.
pub(crate) fn extras(p: &Path) -> Option<Vec<(String, i64)>> { let end = Instant::now() + Duration::from_secs(2); loop { match extras_now(p) { Ok(v) => return Some(v), Err(_) if Instant::now() < end => thread::sleep(Duration::from_millis(50)), Err(_) => return None } } }
fn extras_now(p: &Path) -> Result<Vec<(String, i64)>, u32> { unsafe {
    use windows_sys::Win32::{Foundation::*, Storage::FileSystem::{FindClose, FindFirstStreamW, FindNextStreamW, FindStreamInfoStandard, WIN32_FIND_STREAM_DATA}};
    // The end of the list, or a drive that knows no such thing.
    let over = |e: u32| matches!(e, ERROR_HANDLE_EOF | ERROR_INVALID_PARAMETER | ERROR_INVALID_FUNCTION | ERROR_NOT_SUPPORTED);
    let mut b: WIN32_FIND_STREAM_DATA = std::mem::zeroed(); let h = FindFirstStreamW(crate::safe::wide(&p.to_string_lossy()).as_ptr(), FindStreamInfoStandard, &mut b as *mut _ as _, 0); let mut v = vec![]; if h == INVALID_HANDLE_VALUE { let e = GetLastError(); return if over(e) { Ok(v) } else { Err(e) }; }
    loop { let n = b.cStreamName.iter().position(|c| *c == 0).unwrap_or(b.cStreamName.len()); let s = String::from_utf16_lossy(&b.cStreamName[..n]); if s != "::$DATA" && !s.eq_ignore_ascii_case(":Zone.Identifier:$DATA") { v.push((s, b.StreamSize)); } if FindNextStreamW(h, &mut b as *mut _ as _) == 0 { let e = GetLastError(); FindClose(h); return if over(e) { Ok(v) } else { Err(e) }; } }
} }
/// Whether everything attached arrived as well. None: nobody knows.
fn holds(from: &Path, to: &Path) -> Option<bool> { let a = extras(from)?; if a.is_empty() { return Some(true); } let b = extras(to)?; Some(a.iter().all(|x| b.contains(x))) }
#[cfg(test)] pub fn attached(p: &Path) -> Option<usize> { extras(p).map(|v| v.len()) }

/// Everything in something: the files with size and time, and the folders.
#[derive(Default)]
struct Tree { files: Vec<(PathBuf, u64, u64)>, dirs: Vec<PathBuf> }
impl Tree {
    /// One number for all of it. Another file, name, size or time makes another number.
    fn mark(&self, root: &Path) -> u64 { use std::hash::{DefaultHasher, Hash, Hasher}; let one = |p: &Path, x: (u64, u64, bool)| { let mut h = DefaultHasher::new(); p.strip_prefix(root).unwrap_or(p).hash(&mut h); x.hash(&mut h); h.finish() }; self.files.iter().map(|f| one(&f.0, (f.1, f.2, false))).chain(self.dirs.iter().map(|d| one(d, (0, 0, true)))).fold(1, u64::wrapping_add) }
}
/// The mark of what stands there now. None if it can't be read whole.
pub fn mark(d: &str, n: &str) -> Option<u64> { let root = PathBuf::from(long(&at(&real(d)?, n))); let m = fs::symlink_metadata(&root).ok()?; let mut t = Tree::default(); walk(&root, &m, &mut t).then(|| t.mark(&root)) }
/// The same for what is about to go for good. Each file is asked itself, because a folder's list can be behind, and not while somebody may still be writing to it: then there is no mark.
pub fn mark_alone(d: &str, n: &str) -> Option<u64> {
    use std::os::windows::fs::{MetadataExt, OpenOptionsExt}; use windows_sys::Win32::Storage::FileSystem::*; let root = PathBuf::from(long(&at(d, n))); let m = fs::symlink_metadata(&root).ok()?; let mut t = Tree::default(); if !walk(&root, &m, &mut t) { return None; }
    let end = Instant::now() + Duration::from_secs(2); let one = |f: &mut (PathBuf, u64, u64)| loop { match fs::OpenOptions::new().access_mode(DELETE | FILE_READ_ATTRIBUTES).share_mode(FILE_SHARE_READ | FILE_SHARE_DELETE).custom_flags(FILE_FLAG_OPEN_REPARSE_POINT).open(&f.0).and_then(|h| h.metadata()) { Ok(m) => { (f.1, f.2) = (m.len(), m.last_write_time()); return m.is_file(); } Err(_) if Instant::now() < end => thread::sleep(Duration::from_millis(50)), Err(_) => return false } };
    let k = t.files.len().div_ceil(8).max(1); let all = thread::scope(|s| t.files.chunks_mut(k).map(|c| { let one = &one; s.spawn(move || c.iter_mut().all(one)) }).collect::<Vec<_>>().into_iter().all(|h| h.join().unwrap_or(false))); all.then(|| t.mark(&root))
}
/// Whether all of it still stands where it was copied to.
pub fn arrived(o: &Order) -> bool { o.groups.iter().flat_map(|g| &g.1).all(|i| fs::symlink_metadata(at(&o.to, &i.name)).is_ok()) }
/// False if something can't be read or is a link.
fn walk(p: &Path, m: &fs::Metadata, out: &mut Tree) -> bool {
    use std::os::windows::fs::MetadataExt; if m.file_type().is_symlink() { return false; } if !m.is_dir() { out.files.push((p.into(), m.len(), m.last_write_time())); return true; }
    let mut dirs = vec![p.to_path_buf()]; while let Some(d) = dirs.pop() { let Ok(r) = fs::read_dir(&d) else { return false }; for e in r { let Ok(e) = e else { return false }; let Ok(m) = e.metadata() else { return false }; if m.file_type().is_symlink() { return false; } if m.is_dir() { dirs.push(e.path()); } else { out.files.push((e.path(), m.len(), m.last_write_time())); } } out.dirs.push(d); } true
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn paths_by_folder() {
        let g = groups([r"C:\a\b.txt", r"C:\a\c", r"D:\x.png", r"C:\", r"\\srv\s\f.txt"].map(String::from).into_iter()); let v: Vec<(&str, Vec<&str>)> = g.iter().map(|g| (g.0.as_str(), g.1.iter().map(|i| i.name.as_str()).collect())).collect();
        assert_eq!(v, [(r"C:\a", vec!["b.txt", "c"]), (r"D:\", vec!["x.png"]), (r"\\srv\s", vec!["f.txt"])]); assert_eq!(plain(Path::new(r"\\?\UNC\srv\s\f")), r"\\srv\s\f"); assert_eq!(plain(Path::new(r"\\?\C:\a")), r"C:\a");
    }
    #[test]
    fn what_is_left_in_words() { let l = |files, done| Left { id: String::new(), revision: String::new(), files, done, order: Order { groups: vec![], to: r"V:\Own".into(), gone: true } }.words(); assert_eq!(l(1, 1), "Not everything could be copied to “Own”. You can try again."); assert_eq!(l(4, 1), "Not everything was copied to “Own”: 1 of 4 files done."); }
    /// Nothing in Kaidō is called Recovery. This finds a sentence of the engine that has changed.
    #[test]
    fn no_words_from_elsewhere() { for f in ["transfer.rs", "journal.rs", "engine.rs"] { let s = std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../飛脚/src").join(f)).unwrap(); for l in s.lines().filter(|l| l.contains("Recovery") && l.contains('"') && !l.contains("RecoveryAction") && !l.contains("ignore =")) { let t = ours(l); if !l.contains("focus at") && !l.contains("check(") { assert!(!t.contains("Recovery"), "{f}: {t}"); } } } }
    #[test]
    fn speed_in_words() { assert_eq!(pace(1e9, 2e9, 20_000_000_000), format!("{} a second, 10 seconds left", list::size(1_000_000_000))); assert_eq!(pace(0.0, 1e6, 600_000_000), "checking, 10 minutes left"); assert_eq!(pace(5.0, 0.0, 9), format!("{} a second", list::size(5))); }
    /// The engine speaks the same language, and still never sends anybody to a page that isn't here.
    #[test]
    fn their_words_in_every_language() { for (h, l) in hikyaku::words::Lang::ALL.into_iter().zip(words::Lang::ALL) { assert_eq!(h.tag(), l.tag()); hikyaku::words::set(h); words::set(l);
        for (k, own) in [("The drive was disconnected. Connect it and resume the transfer in Recovery", tr("The drive was disconnected. Connect it again and press “Go on”")), ("The drive is full. Make room and resume the transfer in Recovery", tr("The drive is full. Make room and press “Go on”"))] { let said = hikyaku::words::tr(k); assert_eq!(ours(said), own); assert!(own.contains(tr("Go on")), "{own}"); } } hikyaku::words::set(hikyaku::words::Lang::En); }
}

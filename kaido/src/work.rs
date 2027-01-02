//! What happens behind the window, so that it never waits: one thread for the bin, one that frees the space, short ones for looking.
use crate::{bin::{self, *}, courier::{self, Clash, Courier, Left, Tell}, meet::{self, Meet, Met, Move}, list::{self, By, Row}, problem_list::Problem, problems::{note, Detail}, room::{self, Gauge, Room}, safe::{self, Tally, Why}, shift::{self, Shifted}};
use std::{collections::HashSet, sync::{atomic::{AtomicBool, AtomicUsize, Ordering::*}, mpsc::*, Arc, Mutex, OnceLock}, thread::{self, JoinHandle}, time::{Duration, Instant}};
use windows_sys::Win32::Storage::FileSystem::*;

pub enum Do { /** Into the bin; for good if `good`. */ Away { from: String, items: Vec<Item>, good: bool, /** For good only from the drive that was asked about. */ card: Option<bin::Card>, wait: Option<JoinHandle<()>> }, Back(Batch), /** Duplicates, from many folders at once, and all of them back again. */ Twins(Vec<crate::twins::Group>), Backs(Vec<Batch>), Give(Vec<Batch>, /** Who still counts them for the question. */ Option<JoinHandle<()>>), /** A new place or name, or that taken back. */ Shift { from: String, to: String, v: Vec<(Item, String)>, undo: bool }, /** To where the names are taken, and that taken back. */ Meet(Meet, bool), Part(Vec<Item>, Vec<Move>, Vec<String>), Make(String), Unmake(String, String), /** A new file of a kind, and that one into the bin again unless somebody worked on it. */ Blank(String, Arc<crate::kin::Blank>), Unblank(String, String, u64), /** Copied and checked: what was to move leaves its old place, into the bin. */ Settle(courier::Done, courier::Away, courier::Busy), /** Copies into the bin again. What was moved comes back first. */ Uncarry { batches: Vec<Batch>, to: String, tops: Vec<(Item, u64)> }, /** The history of the bin, what is over. */ Forget, Tell }
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Did { Away, Good, /** On a drive without a bin. */ Burnt, Back, Give }
#[derive(Clone)]
pub struct Drive { pub at: String, pub free: u64, pub all: u64 }
pub enum News { Listed(u64, Result<(String, Vec<Row>, Option<Why>), Why>, Option<bin::Card>), Did(Did, Report, Duration), Twins(crate::twins::Ended), Bin(Vec<Batch>), Drives(Vec<Drive>), /** Something was freed, or not all of it could be. */ Freed { left: u64, /** What is gone, but still open in another program: how many, and how much. */ open: (u64, u64), /** After a move, which has said all there is to say. */ quiet: bool }, Unopened, /** Noren was asked to pin this or to take it off, and whether it did. */ Pinned(String, crate::pins::Place, bool, bool), Shifted { from: String, to: String, r: Shifted, undo: bool, v: Vec<Item> }, /** Put together with what was there, or taken apart again. */ Met { to: String, m: Met, undo: bool }, /** One folder got the name of another. */ Join(Meet), /** Of what was cut or copied, these are gone. */ Lost(HashSet<String>), Made(String, Result<String, Why>), Unmade(Result<(), Why>), Blank(String, Result<(String, u64), Why>), Unblank(Result<(), Why>), /** From the programs behind the right button. */ Others(crate::others::Said), Clash(Clash), Carried(courier::Done), /** What isn't finished and can go on. */ Lefts(Vec<Left>), Uncarried(bool, Result<(), Why>), Seen(String, crate::look::Seen), /** The key for "Save as" was pressed, for this folder. */ Saved(String, crate::saveas::How) }
/// What is being freed right now.
#[derive(Clone)]
pub struct Freeing { pub t: Arc<Tally>, pub all: Option<(u64, u64)> }

pub type Wake = Arc<dyn Fn() + Send + Sync>;
/// To be deleted for good, on a drive that can't have a bin. `all`: how much that is, if it was counted to the end.
pub struct Burn { pub from: String, pub items: Vec<Item>, pub card: bin::Card, pub all: Option<(u64, u64)>, pub wait: Option<JoinHandle<()>> }
/// Counted for a question: what it is, and then how much space that gives back.
#[derive(Clone, Default)]
pub struct Weighed { pub t: Arc<Tally>, pub done: Arc<AtomicBool>, pub room: Arc<OnceLock<Room>> }
pub struct Work { burns: Sender<Option<Burn>>, burnt: Arc<AtomicUsize>, /** What is being deleted for good right now. */ pub burning: Arc<Mutex<Option<Freeing>>>, pub courier: Courier, /** The menus of other programs. */ pub others: Sender<crate::others::Ask>, pub news: Receiver<News>, tell: Sender<News>, wake: Wake, jobs: Sender<Do>, pending: Arc<AtomicUsize>, counting: Arc<Mutex<Option<Arc<Tally>>>>, moving: Arc<Tally>, sweep: Sender<()>, pub freeing: Arc<Mutex<Option<Freeing>>>, pub paused: Arc<AtomicBool>, over: Arc<AtomicBool>, hands: Vec<JoinHandle<()>> }

fn wrong(p: Problem, w: Why) { note(p, match w.code() { 0 => Detail::None, c => Detail::System(c as i32) }); }

impl Work {
    pub fn start(wake: Wake) -> Work {
        let (tell, news) = channel(); let (jobs, todo) = channel::<Do>(); let (sweep, go) = channel::<()>();
        let (pending, counting, moving) = (Arc::new(AtomicUsize::new(0)), Arc::new(Mutex::new(None::<Arc<Tally>>)), Arc::new(Tally::default()));
        // Two workers send the list of the bin. Reading and sending is one step, so an older list never arrives after a newer one.
        let lists = Arc::new(Mutex::new(())); let (freeing, paused, over) = (Arc::new(Mutex::new(None::<Freeing>)), Arc::new(AtomicBool::new(false)), Arc::new(AtomicBool::new(false)));
        let mut hands = vec![];
        { // the bin
            let (lists, tell, wake, pending, counting, moving, over, sweep) = (lists.clone(), tell.clone(), wake.clone(), pending.clone(), counting.clone(), moving.clone(), over.clone(), sweep.clone()); let freeing = freeing.clone();
            hands.push(thread::spawn(move || {
                let say = |n: News| { let _ = tell.send(n); wake(); };
                // What isn't counted yet: how many files first, and with `true` how much space that is.
                let mut uncounted: Vec<(Batch, bool)> = vec![];
                loop {
                    // With nothing to do, it counts what is in the bin. The next job comes first, always: an open folder can't be moved.
                    let job = match todo.try_recv() { Ok(j) => j, Err(TryRecvError::Disconnected) => break, Err(TryRecvError::Empty) => {
                        // How much space that is takes longer, and the drive belongs to whatever is being deleted.
                        if uncounted.last().is_some_and(|b| b.1) && freeing.lock().unwrap().is_some() { match todo.recv_timeout(Duration::from_millis(200)) { Ok(j) => j, Err(RecvTimeoutError::Timeout) => continue, Err(_) => break } } else {
                        if let Some((b, room)) = uncounted.pop() {
                            let t = Arc::new(Tally::default()); *counting.lock().unwrap() = Some(t.clone());
                            if pending.load(Acquire) == 0 && !(room && freeing.lock().unwrap().is_some()) { if room { bin::weigh_one(&b, &t); } else { bin::measure(&b, &t); } } else { t.stop.store(true, Release); }
                            *counting.lock().unwrap() = None;
                            if t.stopped() { uncounted.push((b, room)); } else if uncounted.last().is_none_or(|n| n.1 != room) { let _hold = lists.lock().unwrap(); say(News::Bin(bin::all())); }
                            continue;
                        }
                        match todo.recv() { Ok(j) => j, Err(_) => break } }
                    } };
                    if over.load(Acquire) { break; }
                    let t = Instant::now(); let (mut then, mut free) = (None, false);
                    let done = match job {
                        Do::Away { from, items, good, card, wait } => {
                            if let Some(w) = wait { let _ = w.join(); }
                            let quiet = crate::pics::hold(); let mut r = if good && card.is_some_and(|c| !bin::same(&from, c)) { Report { failed: items.iter().map(|i| (i.name.clone(), Why::Changed)).collect(), ..Default::default() } } else { bin::away_as(&from, &items, &moving, good) }; drop(quiet);
                            let d = t.elapsed();
                            for (_, w) in r.failed.iter().filter(|f| !matches!(f.1, Why::Lock(_) | Why::Cloud | Why::NotThere | Why::Stopped)).take(3) { wrong(Problem::Away, *w); }
                            if good && r.moved > 0 { if let Some(b) = bin::all().into_iter().find(|b| b.id == r.id) { match bin::give_up(&b) { Ok(()) => { let _ = sweep.send(()); } Err(w) => { wrong(Problem::Free, w); r.failed.push((String::new(), w)); } } } else { r.failed.push((String::new(), Why::Changed)); } }
                            Some(News::Did(if good { Did::Good } else { Did::Away }, r, d))
                        }
                        Do::Back(b) => { let r = bin::back(&b); for (_, w) in r.failed.iter().filter(|f| f.1 != Why::Taken).take(3) { wrong(Problem::Back, *w); } Some(News::Did(Did::Back, r, t.elapsed())) }
                        Do::Twins(v) => { let quiet = crate::pics::hold(); let r = crate::twins::away(&v, &moving); drop(quiet); if let Some(w) = r.why.filter(|w| !matches!(w, Why::Lock(_) | Why::Cloud | Why::NotThere | Why::Stopped)) { wrong(Problem::Away, w); } Some(News::Twins(r)) }
                        Do::Backs(v) => { let mut r = Report::default(); for b in &v { let mut x = bin::back(b); r.moved += x.moved; r.made |= x.made; r.failed.append(&mut x.failed); r.lost.append(&mut x.lost); } for (_, w) in r.failed.iter().filter(|f| f.1 != Why::Taken).take(3) { wrong(Problem::Back, *w); } Some(News::Did(Did::Back, r, t.elapsed())) }
                        Do::Give(v, wait) => { if let Some(w) = wait { let _ = w.join(); } let mut r = Report::default(); for b in &v { match bin::give_up(b) { Ok(()) => r.moved += 1, Err(w) => { wrong(Problem::Free, w); r.failed.push((b.items[0].name.clone(), w)); } } } let _ = sweep.send(()); Some(News::Did(Did::Give, r, t.elapsed())) }
                        Do::Shift { from, to, v, undo } => { let quiet = crate::pics::hold(); let mut r = shift::shift(&from, &to, &v); let mut met = None;
                            // Its name is taken over there. Folders become one, and only files that meet another of the same name are asked about.
                            if !undo && r.failed.iter().any(|f| f.1 == Why::Taken) && !r.failed.iter().any(|f| f.1 == Why::OtherDrive) {
                                let names: HashSet<&str> = r.failed.iter().filter(|f| f.1 == Why::Taken).map(|f| f.0.as_str()).collect(); let m = Meet { from: from.clone(), to: to.clone(), v: v.iter().filter(|x| names.contains(x.0.name.as_str())).cloned().collect() };
                                if from != to { r.failed.retain(|f| f.1 != Why::Taken); let (n, first) = meet::clashes(&m); if n > 0 { then = Some(News::Clash(Clash { n, first, gone: true, to: to.clone(), tell: Tell::Near(m) })); } else { let mut x = meet::meet(&m, false); x.what = v.iter().map(|x| x.0.clone()).collect(); x.failed.append(&mut r.failed); if !r.done.is_empty() { x.moves.insert(0, (from.clone(), to.clone(), std::mem::take(&mut r.done))); } met = Some(x); } }
                                else if v.len() == 1 && v[0].0.dir && meet::is_folder(&from, &v[0].0.name) && meet::is_folder(&to, &v[0].1) { r.failed.clear(); then = Some(News::Join(m)); }
                            }
                            drop(quiet); for (_, w) in r.failed.iter().chain(met.iter().flat_map(|m| &m.failed)).filter(|f| matches!(f.1, Why::Denied | Why::InUse | Why::Other(_))).take(3) { wrong(Problem::Shift, *w); }
                            if let Some(m) = met { Some(News::Met { to, m, undo }) } else if then.is_some() && r.done.is_empty() && r.failed.is_empty() { None } else { Some(News::Shifted { from, to, r, undo, v: v.into_iter().map(|x| x.0).collect() }) } }
                        Do::Meet(m, both) => { let quiet = crate::pics::hold(); let r = meet::meet(&m, both); drop(quiet); for (_, w) in r.failed.iter().filter(|f| matches!(f.1, Why::Denied | Why::InUse | Why::Other(_))).take(3) { wrong(Problem::Shift, *w); } Some(News::Met { to: m.to, m: r, undo: false }) }
                        Do::Part(what, moves, gone) => { let quiet = crate::pics::hold(); let r = meet::part(what, &moves, &gone); drop(quiet); for (_, w) in r.failed.iter().filter(|f| matches!(f.1, Why::Denied | Why::InUse | Why::Other(_))).take(3) { wrong(Problem::Shift, *w); } Some(News::Met { to: moves.first().map_or(String::new(), |m| m.0.clone()), m: r, undo: true }) }
                        Do::Make(d) => { let r = shift::make(&d); if let Err(w @ (Why::Denied | Why::Other(_))) = r { wrong(Problem::Shift, w); } Some(News::Made(d, r)) }
                        Do::Blank(d, b) => { let r = crate::kin::make(&d, &b).and_then(|n| courier::mark(&d, &n).ok_or(Why::NotThere).map(|m| (n, m))); if let Err(w @ (Why::Denied | Why::Other(_))) = r { wrong(Problem::Shift, w); } Some(News::Blank(d, r)) }
                        Do::Unblank(d, n, m) => Some(News::Unblank(if courier::mark(&d, &n) != Some(m) { Err(Why::Since) } else { bin::away(&d, &[Item { name: n, dir: false, size: 0 }], &moving).failed.first().map_or(Ok(()), |f| Err(f.1)) })),
                        Do::Unmake(d, n) => Some(News::Unmade(shift::unmake(&d, &n))),
                        Do::Settle(mut d, away, _busy) => { let quiet = crate::pics::hold(); let mut put = vec![]; for (from, items) in away {
                            // It may have waited here for a while. What changed in that time stays.
                            let n = items.len(); let marks: Vec<(Item, u64)> = items.into_iter().filter(|(i, m)| courier::mark(&from, &i.name) == Some(*m)).collect(); let items: Vec<Item> = marks.iter().map(|i| i.0.clone()).collect(); d.stayed += n - items.len(); if items.is_empty() { continue; } let r = bin::away(&from, &items, &moving); d.stayed += r.failed.len(); if r.moved > 0 { d.batches.push(r.id.clone()); put.push((r.id, marks.into_iter().filter(|m| !r.failed.iter().any(|f| f.0 == m.0.name)).collect::<Vec<_>>())); } for (_, w) in r.failed.iter().take(1) { wrong(Problem::Away, *w); } }
                            // A move frees its space. But only what is exactly what was copied, with nobody writing to it, and if the copies are there and written down. The rest stays in the bin.
                            if d.frees && !put.is_empty() && courier::arrived(&d.order) { let all = bin::all(); for (id, marks) in &put { let Some(b) = all.iter().find(|b| b.id == *id).filter(|b| bin::as_marked(b, marks)) else { continue }; match bin::let_go(b) { Ok(()) => { d.shed += marks.len(); d.went = true; d.batches.retain(|i| i != id); free = true; } Err(w) => wrong(Problem::Free, w) } } }
                            drop(quiet); Some(News::Carried(d)) }
                        Do::Uncarry { batches, to, tops } => {
                            // Somebody may have worked on the copies, or put something else under that name. Then nothing is touched.
                            let since = tops.iter().any(|(i, m)| courier::mark(&to, &i.name) != Some(*m)); let tops: Vec<Item> = tops.into_iter().map(|t| t.0).collect(); let r = if since { Err(Why::Since) } else { batches.iter().try_for_each(|b| bin::back(b).failed.first().map_or(Ok(()), |f| Err(f.1))).and_then(|_| if tops.is_empty() { Ok(()) } else { bin::away(&to, &tops, &moving).failed.first().map_or(Ok(()), |f| Err(f.1)) }) }; if let Err(w) = r { if w != Why::Since { wrong(Problem::Back, w); } } Some(News::Uncarried(!batches.is_empty(), r)) }
                        Do::Forget => { bin::forget_past(); None }
                        Do::Tell => None
                    };
                    let hold = lists.lock().unwrap(); let all = bin::all();
                    uncounted = all.iter().filter(|b| b.state == State::Here && b.room.is_none()).rev().map(|b| (b.clone(), true)).collect(); uncounted.extend(all.iter().filter(|b| b.state == State::Here && b.sum.is_none()).rev().map(|b| (b.clone(), false)));
                    // The bin first: whoever hears that it is done must never put back an older thing instead.
                    say(News::Bin(all)); drop(hold); if let Some(d) = done { say(d); } if let Some(d) = then { say(d); } if free { let _ = sweep.send(()); } say(News::Drives(drives())); pending.fetch_sub(1, AcqRel); wake();
                }
            }));
        }
        let (burns, to_burn) = channel::<Option<Burn>>(); let (burnt, burning) = (Arc::new(AtomicUsize::new(0)), Arc::new(Mutex::new(None::<Freeing>)));
        { // deleting on a drive without a bin: a slow stick takes minutes, and nothing else has to wait for it
            let (lists, tell, wake, burning, burnt, over) = (lists.clone(), tell.clone(), wake.clone(), burning.clone(), burnt.clone(), over.clone());
            hands.push(thread::spawn(move || while let Ok(Some(b)) = to_burn.recv() {
                if let Some(w) = b.wait { let _ = w.join(); } let t = Arc::new(Tally::default()); *burning.lock().unwrap() = Some(Freeing { t: t.clone(), all: b.all }); if over.load(Acquire) { t.stop.store(true, Release); } wake();
                let start = Instant::now(); let r = bin::burn(&b.from, &b.items, b.card, &t); *burning.lock().unwrap() = None; for (_, w) in r.failed.iter().filter(|f| !matches!(f.1, Why::Lock(_) | Why::NotThere | Why::Stopped | Why::Part)).take(3) { wrong(Problem::Away, *w); }
                { let _hold = lists.lock().unwrap(); let _ = tell.send(News::Bin(bin::all())); } let _ = tell.send(News::Did(Did::Burnt, r, start.elapsed())); let _ = tell.send(News::Drives(drives())); burnt.fetch_sub(1, AcqRel); wake();
            }));
        }
        { // freeing the space
            let (lists, tell, wake, freeing, paused, over, counting, pending, jobs) = (lists.clone(), tell.clone(), wake.clone(), freeing.clone(), paused.clone(), over.clone(), counting.clone(), pending.clone(), jobs.clone());
            hands.push(thread::spawn(move || {
                let mut tried: HashSet<String> = HashSet::new();
                // Gone, but still open in another program: the space comes back when that lets go. So it is asked again, soon at first and then less and less often.
                let mut open: Vec<(String, String, Vec<(u64, u64)>)> = vec![]; let mut rest = Duration::from_secs(1);
                loop {
                    // What couldn't be deleted is tried again at the next start, not over and over.
                    while !over.load(Acquire) && !paused.load(Acquire) {
                        let Some((p, n)) = bin::waiting().into_iter().find(|x| !tried.contains(&x.1)) else { break };
                        let t = Arc::new(Tally::default());
                        *freeing.lock().unwrap() = Some(Freeing { t: t.clone(), all: bin::all().into_iter().find(|b| n.starts_with(&b.id)).and_then(|b| b.sum) });
                        if over.load(Acquire) || paused.load(Acquire) { t.stop.store(true, Release); }
                        if let Some(c) = &*counting.lock().unwrap() { c.stop.store(true, Release); }
                        wake();
                        let e = bin::end(&p, &n, &t); let gone = e.gone; if gone && !e.open.is_empty() { open.push((p.clone(), n.trim_end_matches(".going").into(), e.open)); rest = Duration::from_secs(1); }
                        *freeing.lock().unwrap() = None;
                        if !gone && !t.stopped() { tried.insert(n); note(Problem::Free, Detail::None); }
                        if !t.stopped() { let _ = tell.send(News::Freed { left: if gone { 0 } else { t.failed.load(Relaxed).max(1) }, open: open.iter().flat_map(|o| &o.2).fold((0, 0), |a, f| (a.0 + 1, a.1 + f.1)), quiet: e.moved }); }
                        { let _hold = lists.lock().unwrap(); let _ = tell.send(News::Bin(bin::all())); } let _ = tell.send(News::Drives(drives())); wake();
                        // A file may have had its last other name in there. Whoever shared it is counted again.
                        if bin::unsure() { pending.fetch_add(1, AcqRel); let _ = jobs.send(Do::Tell); }
                    }
                    if over.load(Acquire) { break; }
                    if open.is_empty() { if go.recv().is_err() { break; } continue; }
                    match go.recv_timeout(rest) { Ok(()) => {} Err(RecvTimeoutError::Disconnected) => break, Err(RecvTimeoutError::Timeout) => {
                        rest = (rest * 2).min(Duration::from_secs(300)); let mut less = false;
                        open.retain_mut(|(p, id, v)| { let Ok(on) = safe::exactly(p) else { return true }; let now = room::still(&on, v); if now.len() < v.len() { bin::freed(id, &now); less = true; *v = now; } !v.is_empty() });
                        if less { { let _hold = lists.lock().unwrap(); let _ = tell.send(News::Bin(bin::all())); } let _ = tell.send(News::Drives(drives())); wake(); }
                    } }
                }
            }));
        }
        let (courier, hand) = Courier::start(tell.clone(), wake.clone(), jobs.clone(), pending.clone()); hands.push(hand); let (others, hand) = crate::others::start(tell.clone(), wake.clone()); hands.push(hand);
        Work { burns, burnt, burning, courier, others, news, tell, wake, jobs, pending, counting, moving, sweep, freeing, paused, over, hands }
    }
    /// Something is being moved or copied, or waits for its turn.
    pub fn at_work(&self) -> bool { self.busy() || self.courier.busy() || self.burns() }
    /// Something is being deleted for good, or waits for that.
    pub fn burns(&self) -> bool { self.burnt.load(Acquire) > 0 }
    pub fn burn(&self, b: Burn) { self.burnt.fetch_add(1, AcqRel); let _ = self.burns.send(Some(b)); }
    pub fn quench(&self) { if let Some(f) = &*self.burning.lock().unwrap() { f.t.stop.store(true, Release); } }
    pub fn give(&self, d: Do) { self.pending.fetch_add(1, AcqRel); if let Some(t) = &*self.counting.lock().unwrap() { t.stop.store(true, Release); } let _ = self.jobs.send(d); }
    pub fn look(&self, ticket: u64, path: String, by: By, down: bool) { let (tell, wake) = (self.tell.clone(), self.wake.clone()); thread::spawn(move || { let (r, card) = match list::read_on(&path) { Ok((mut x, c)) => { list::sort(&mut x.1, by, down); (Ok(x), c) } Err(w) => (Err(w), None) }; match &r { Err(w) if !matches!(w, Why::Denied | Why::NotThere) => wrong(Problem::Look, *w), Ok((_, _, Some(w))) => wrong(Problem::Look, *w), _ => {} } let _ = tell.send(News::Listed(ticket, r, card)); wake(); }); }
    /// Whether a job for the bin is waiting or being done.
    pub fn busy(&self) -> bool { self.pending.load(Acquire) > 0 }
    /// Somebody looks into the bin. What shares its files with others is counted again: those may have gone meanwhile.
    pub fn look_again(&self) { if bin::unsure() { self.give(Do::Tell); } }
    /// Counts what is about to leave the bin for good, all of it together, for the question.
    pub fn weigh_bin(&self, v: Vec<Batch>) -> (Weighed, JoinHandle<()>) { let w = Weighed::default(); let (x, wake) = (w.clone(), self.wake.clone()); (w, thread::spawn(move || { if let Some(r) = bin::weigh(&v, &x.t) { let _ = x.room.set(r); wake(); } })) }
    /// Counts what someone is about to delete, for the question. How much space that gives back only matters if it goes for `good`.
    pub fn weigh(&self, from: String, items: Vec<Item>, good: bool) -> (Weighed, JoinHandle<()>) {
        let w = Weighed::default(); let (x, wake) = (w.clone(), self.wake.clone()); let (t2, d2) = (w.t.clone(), w.done.clone());
        (w, thread::spawn(move || {
            let Ok(h) = safe::exactly(&from) else { return };
            let o = room::Once::on(&h); for i in &items { if t2.stopped() { return; } if i.dir { if let Ok(x) = safe::child_dir(&h, &i.name) { safe::count(x, &t2, &o); } } else { let (size, disk) = o.size(&h, &i.name.encode_utf16().collect::<Vec<_>>(), i.size); t2.files.fetch_add(1, Relaxed); t2.disk.fetch_add(disk, Relaxed); t2.bytes.fetch_add(size, Relaxed); } }
            d2.store(true, Release); wake(); if !good { return; }
            let r = match Gauge::on(&h) { None => Room { mute: true, ..Default::default() }, Some(g) => { bin::weigh_in(&h, &items.iter().map(|i| (i.name.clone(), i.dir)).collect::<Vec<_>>(), &t2, &g); g.would() } }; if !t2.stopped() { let _ = x.room.set(r); wake(); }
        }))
    }
    /// A page of the suite, in the browser.
    pub fn web(&self, page: String) { if !page.starts_with("https://github.com/") { return; } #[cfg(not(test))] thread::spawn(move || unsafe {
        use windows_sys::Win32::{System::Com::*, UI::{Shell::ShellExecuteW, WindowsAndMessaging::SW_SHOWNORMAL}}; CoInitializeEx(std::ptr::null(), COINIT_APARTMENTTHREADED as u32);
        let r = ShellExecuteW(std::ptr::null_mut(), std::ptr::null(), safe::wide(&page).as_ptr(), std::ptr::null(), std::ptr::null(), SW_SHOWNORMAL) as isize; if r <= 32 { note(Problem::Shell, Detail::System(r as i32)); } CoUninitialize(); }); }
    pub fn open(&self, path: String) { let (tell, wake) = (self.tell.clone(), self.wake.clone()); thread::spawn(move || unsafe {
        use windows_sys::Win32::{System::Com::*, UI::{Shell::ShellExecuteW, WindowsAndMessaging::SW_SHOWNORMAL}};
        CoInitializeEx(std::ptr::null(), COINIT_APARTMENTTHREADED as u32);
        let dir = path.rsplit_once('\\').map_or("C:\\".to_string(), |x| format!("{}\\", x.0));
        let r = ShellExecuteW(std::ptr::null_mut(), std::ptr::null(), safe::wide(&path).as_ptr(), std::ptr::null(), safe::wide(&dir).as_ptr(), SW_SHOWNORMAL) as isize;
        if r <= 32 { note(Problem::Shell, Detail::System(r as i32)); let _ = tell.send(News::Unopened); wake(); }
        CoUninitialize();
    }); }
    fn aside(&self, f: impl FnOnce() -> i32 + Send + 'static) { let (tell, wake) = (self.tell.clone(), self.wake.clone()); thread::spawn(move || unsafe {
        use windows_sys::Win32::System::Com::*; CoInitializeEx(std::ptr::null(), COINIT_APARTMENTTHREADED as u32); let e = f(); if e != 0 { note(Problem::Shell, Detail::System(e)); let _ = tell.send(News::Unopened); wake(); } CoUninitialize();
    }); }
    /// Windows' own question: which program should open it?
    pub fn open_with(&self, path: String) { self.aside(move || unsafe {
        use windows_sys::Win32::UI::Shell::*; let p = safe::wide(&path); let r = SHOpenWithDialog(std::ptr::null_mut(), &OPENASINFO { pcszFile: p.as_ptr(), pcszClass: std::ptr::null(), oaifInFlags: OAIF_ALLOW_REGISTRATION | OAIF_EXEC });
        // Somebody thought better of it.
        if r >= 0 || r as u32 == 0x800704c7 { 0 } else { r }
    }); }
    /// Windows' terminal in this folder, or its older window if there is none.
    pub fn terminal(&self, dir: String) { self.aside(move || unsafe {
        use windows_sys::Win32::UI::{Shell::ShellExecuteW, WindowsAndMessaging::SW_SHOWNORMAL}; let d = safe::wide(&dir); let mut r = 0;
        for (p, a) in [("wt.exe", "-d ."), ("powershell.exe", "-NoLogo")] { r = ShellExecuteW(std::ptr::null_mut(), std::ptr::null(), safe::wide(p).as_ptr(), safe::wide(a).as_ptr(), d.as_ptr(), SW_SHOWNORMAL) as isize as i32; if r > 32 { return 0; } } r.max(1)
    }); }
    /// With the rights of an administrator. Windows asks first, and "no" is no fault.
    /// Noren does it. It can take a moment, and nothing here waits for it.
    pub fn pin(&self, p: String, w: crate::pins::Place, on: bool) { let (tell, wake) = (self.tell.clone(), self.wake.clone()); thread::spawn(move || { let ok = crate::pins::set(&p, w, on); let _ = tell.send(News::Pinned(p, w, on, ok)); wake(); }); }
    pub fn as_admin(&self, path: String) { self.verb(path, "runas", None); }
    /// A picture of a disc as a drive of its own, by Windows.
    pub fn mount(&self, path: String) { self.verb(path, "mount", Some("Windows.IsoFile")); }
    fn verb(&self, path: String, verb: &'static str, class: Option<&'static str>) { self.aside(move || unsafe {
        use windows_sys::Win32::{Foundation::GetLastError, UI::{Shell::*, WindowsAndMessaging::SW_SHOWNORMAL}}; let dir = path.rsplit_once('\\').map_or("C:\\".to_string(), |x| format!("{}\\", x.0)); let (p, d, v, c) = (safe::wide(&path), safe::wide(&dir), safe::wide(verb), class.map(safe::wide)); let mut i: SHELLEXECUTEINFOW = std::mem::zeroed(); i.cbSize = size_of::<SHELLEXECUTEINFOW>() as u32;
        /* No window of Windows' about a fault, Kaidō says it itself. */ i.fMask = 0x400 | 0x100; i.nShow = SW_SHOWNORMAL; i.lpFile = p.as_ptr(); i.lpDirectory = d.as_ptr(); i.lpVerb = v.as_ptr(); if let Some(c) = &c { i.fMask |= SEE_MASK_CLASSNAME; i.lpClass = c.as_ptr(); }
        if ShellExecuteExW(&mut i) != 0 { 0 } else { match GetLastError() { 1223 => 0, e => e.max(1) as i32 } }
    }); }
    /// The picture behind the desktop.
    pub fn paper(&self, path: String) { self.aside(move || unsafe { use windows_sys::Win32::{Foundation::GetLastError, UI::WindowsAndMessaging::*}; let p = safe::wide(&path); if SystemParametersInfoW(SPI_SETDESKWALLPAPER, 0, p.as_ptr() as _, SPIF_UPDATEINIFILE | SPIF_SENDCHANGE) != 0 { 0 } else { GetLastError().max(1) as i32 } }); }
    /// False: another one is still on its way there.
    /** Into the window in front, or into `top`. */ pub fn save_as(&self, folder: String, top: isize) -> bool { let (tell, wake) = (self.tell.clone(), self.wake.clone()); let f = folder.clone(); crate::saveas::go(folder, top, move |h| { let _ = tell.send(News::Saved(f, h)); wake(); }) }
    pub fn peek(&self, path: String, dir: bool, attr: u32) { let (tell, wake) = (self.tell.clone(), self.wake.clone()); thread::spawn(move || { let s = crate::look::into(&path, dir, attr); let _ = tell.send(News::Seen(path, s)); wake(); }); }
    pub fn drives(&self) { let (tell, wake) = (self.tell.clone(), self.wake.clone()); thread::spawn(move || { let _ = tell.send(News::Drives(drives())); wake(); }); }
    pub fn pause(&self, on: bool) { self.paused.store(on, Release); if on { if let Some(f) = &*self.freeing.lock().unwrap() { f.t.stop.store(true, Release); } } else { let _ = self.sweep.send(()); } }
    /// Ends everything soon. What isn't done goes on at the next start.
    /// Which of these aren't there any more. A drive may sleep, so nobody waits for the answer. Another PC isn't asked.
    pub fn missing(&self, v: Vec<String>) { let (tell, wake) = (self.tell.clone(), self.wake.clone()); thread::spawn(move || { safe::calm(); let gone = v.into_iter().filter(|p| !p.starts_with(r"\\") && std::fs::symlink_metadata(safe::far(p)).is_err_and(|e| matches!(Why::of(e.raw_os_error().unwrap_or(0) as u32), Why::NotThere | Why::NoDrive))).map(|p| p.to_lowercase()).collect(); let _ = tell.send(News::Lost(gone)); wake(); }); }
    pub fn end(&mut self) {
        self.over.store(true, Release); self.moving.stop.store(true, Release); self.courier.end();
        if let Some(t) = &*self.counting.lock().unwrap() { t.stop.store(true, Release); }
        if let Some(f) = &*self.freeing.lock().unwrap() { f.t.stop.store(true, Release); }
        self.quench(); let _ = self.burns.send(None);
        let _ = self.sweep.send(()); let _ = self.jobs.send(Do::Tell); let _ = self.others.send(crate::others::Ask::End);
        let t = Instant::now(); while t.elapsed() < Duration::from_secs(5) && self.hands.iter().any(|h| !h.is_finished()) { thread::sleep(Duration::from_millis(5)); }
    }
}
fn drives() -> Vec<Drive> { unsafe { let m = GetLogicalDrives(); (0..26u8).filter(|i| m >> i & 1 == 1).filter_map(|i| { let at = format!("{}:\\", (b'A' + i) as char); let w = safe::wide(&at); if !matches!(GetDriveTypeW(w.as_ptr()), 2 | 3) { return None; } let (free, all) = crate::app::left::room(&at)?; Some(Drive { at, free, all }) }).collect() } }

//! Files that are there more than once. First by their size, then by how they begin and end, and what is still alike then by every byte.
//! It only reads. Links aren't followed, and what is only in the cloud isn't fetched. Two names of one file are one file.
use crate::{bin, safe::{self, DIR}, space::HANDS, work::Wake};
use std::{collections::{HashMap, HashSet}, fs::File, io::{Read, Seek, SeekFrom}, os::windows::{fs::OpenOptionsExt, io::AsRawHandle}, sync::{atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering::*}, Arc, Mutex}, thread, time::{Duration, Instant}};
use windows_sys::Win32::{Foundation::CloseHandle, Storage::FileSystem::*, System::{Ioctl::*, IO::DeviceIoControl}};

/// One of several that are alike. `on`: chosen, to go into the bin.
#[derive(Clone, Debug)]
pub struct One { pub path: String, pub time: i64, pub on: bool }
/// Files with the same contents, the oldest first.
#[derive(Clone, Debug)]
pub struct Group { pub size: u64, pub v: Vec<One> }
impl Group { /** What there is to gain. */ pub fn spare(&self) -> u64 { self.size * (self.v.len() as u64 - 1) } }
/// How far it is.
#[derive(Default)]
pub struct Live { pub files: AtomicU64, pub shut: AtomicU64, /** What is to be read, and what has been. */ pub all: AtomicU64, pub read: AtomicU64, pub stop: AtomicBool, pub done: AtomicBool, pub took: AtomicU64, pub got: Mutex<Option<Vec<Group>>>, /** The drive that is looked through. */ pub card: Mutex<Option<crate::bin::Card>> }
/// Small ones are left out unless somebody wants them: there are very many, and they hold little.
pub const LEAST: u64 = 100 * 1024;
const PART: usize = 64 * 1024;

pub fn find(top: String, least: u64, wake: Wake) -> Arc<Live> { let l = Arc::new(Live::default()); let m = l.clone(); thread::spawn(move || { *m.card.lock().unwrap() = crate::safe::exactly(&top).ok().and_then(|h| crate::bin::card_in(&h, &top)); run(&top, least, &m); wake(); }); l }

struct Seen { size: u64, time: i64, dir: u32, at: u32, len: u16 }
#[derive(Default)]
struct All { dirs: Vec<String>, names: Vec<u8>, v: Vec<Seen> }
impl All { fn path(&self, s: &Seen) -> String { format!(r"{}\{}", self.dirs[s.dir as usize], std::str::from_utf8(&self.names[s.at as usize..s.at as usize + s.len as usize]).unwrap_or("")) } }

/// A drive with a head that has to move reads one file after the other, everything else many at once.
fn hands(top: &str) -> usize { if turns(top) { 1 } else { HANDS.load(Relaxed).min(8) } }
fn turns(top: &str) -> bool { if top.as_bytes().get(1) != Some(&b':') { return true; } unsafe {
    let h = CreateFileW(safe::wide(&format!(r"\\.\{}", &top[..2])).as_ptr(), 0, FILE_SHARE_READ | FILE_SHARE_WRITE, std::ptr::null(), OPEN_EXISTING, 0, std::ptr::null_mut()); if h as isize == -1 { return false; }
    let q = STORAGE_PROPERTY_QUERY { PropertyId: StorageDeviceSeekPenaltyProperty, QueryType: PropertyStandardQuery, AdditionalParameters: [0] }; let mut d: DEVICE_SEEK_PENALTY_DESCRIPTOR = std::mem::zeroed(); let mut n = 0;
    let ok = DeviceIoControl(h, IOCTL_STORAGE_QUERY_PROPERTY, &q as *const _ as _, size_of_val(&q) as u32, &mut d as *mut _ as _, size_of_val(&d) as u32, &mut n, std::ptr::null_mut()); CloseHandle(h); ok != 0 && d.IncursSeekPenalty
} }
/// Does something with each of them, several at a time. In the end they lie in the same order.
fn each<T: Sync, U: Send>(v: &[T], hands: usize, l: &Live, f: impl Fn(&T) -> Option<U> + Sync) -> Vec<Option<U>> {
    let next = AtomicUsize::new(0); let out: Vec<Mutex<Option<U>>> = v.iter().map(|_| Mutex::new(None)).collect(); thread::scope(|s| for _ in 0..hands.min(v.len()) { s.spawn(|| { safe::calm(); while !l.stop.load(Relaxed) { let i = next.fetch_add(1, Relaxed); let Some(x) = v.get(i) else { break }; *out[i].lock().unwrap() = f(x); } }); }); out.into_iter().map(|m| m.into_inner().unwrap()).collect()
}
struct Known { which: usize, /** Only of a file with several names: some drives give all files the same number. */ id: Option<(u32, u64)>, sum: [u8; 32] }
fn open(p: &str) -> Option<File> { std::fs::OpenOptions::new().read(true).share_mode(7).custom_flags(FILE_FLAG_SEQUENTIAL_SCAN | FILE_FLAG_OPEN_NO_RECALL).open(/* The very name: Windows would leave out a dot or a space at its end. */ safe::far(p)).ok() }
fn told(f: &File) -> Option<(Option<(u32, u64)>, u64, i64)> { unsafe { let mut i: BY_HANDLE_FILE_INFORMATION = std::mem::zeroed(); (GetFileInformationByHandle(f.as_raw_handle() as _, &mut i) != 0).then(|| ((i.nNumberOfLinks > 1).then_some((i.dwVolumeSerialNumber, (i.nFileIndexHigh as u64) << 32 | i.nFileIndexLow as u64)), (i.nFileSizeHigh as u64) << 32 | i.nFileSizeLow as u64, (i.ftLastWriteTime.dwHighDateTime as i64) << 32 | i.ftLastWriteTime.dwLowDateTime as i64)) } }
/// The first and the last part. A file that fits into both is read as a whole.
fn ends(p: &str, s: &Seen, which: usize) -> Option<Known> { let mut f = open(p)?; let (id, size, time) = told(&f)?; if size != s.size || time != s.time { return None; } let whole = size <= 2 * PART as u64; let mut b = vec![0u8; if whole { size as usize } else { 2 * PART }]; if whole { f.read_exact(&mut b).ok()?; } else { f.read_exact(&mut b[..PART]).ok()?; f.seek(SeekFrom::End(-(PART as i64))).ok()?; f.read_exact(&mut b[PART..]).ok()?; } Some(Known { which, id, sum: *blake3::hash(&b).as_bytes() }) }
/// Every byte. Somebody who writes to it meanwhile makes it another file.
fn whole(p: &str, s: &Seen, l: &Live) -> Option<[u8; 32]> { let mut f = open(p)?; let mut h = blake3::Hasher::new(); let mut b = vec![0u8; 1 << 20]; let mut n = 0u64; loop { if l.stop.load(Relaxed) { return None; } let k = f.read(&mut b).ok()?; if k == 0 { break; } h.update(&b[..k]); n += k as u64; l.read.fetch_add(k as u64, Relaxed); } let (_, size, time) = told(&f)?; (n == s.size && size == s.size && time == s.time).then(|| *h.finalize().as_bytes()) }

pub fn run(top: &str, least: u64, l: &Live) {
    let t = Instant::now(); let r = search(top, least.max(1), l); if !l.stop.load(Relaxed) { *l.got.lock().unwrap() = Some(r); } l.took.store(t.elapsed().as_millis() as u64, Relaxed); l.done.store(true, Release);
}
fn search(top: &str, least: u64, l: &Live) -> Vec<Group> {
    // Written as on the drive. The bin takes nothing from a folder that is called otherwise.
    let top = top.trim_end_matches('\\'); let real = safe::look(&if top.len() == 2 { format!("{top}\\") } else { top.into() }).and_then(|h| safe::real(&h)).unwrap_or_else(|_| top.into()); let top = real.as_str();
    let all = Mutex::new(All::default()); let q = Mutex::new(vec![top.trim_end_matches('\\').to_string()]); let open = AtomicUsize::new(1);
    thread::scope(|s| for _ in 0..HANDS.load(Relaxed) { s.spawn(|| { safe::calm(); let mut idle = 0; while open.load(Acquire) > 0 && !l.stop.load(Relaxed) {
        let Some(p) = q.lock().unwrap().pop() else { idle += 1; if idle < 50 { thread::yield_now(); } else { thread::sleep(Duration::from_micros(100)); } continue }; idle = 0; let (mut dirs, mut own, mut n) = (vec![], vec![], 0u64);
        // Where nothing may be deleted there is nothing to find: Windows' folders, installed programs, and the bins.
        let shut = p.len() > 2 && matches!(bin::may(&format!(r"{p}\x\x")), Err(safe::Why::Lock(_))); if !shut { let r = safe::look(&if p.len() == 2 { format!("{p}\\") } else { p.clone() }).and_then(|h| safe::list(&h, |e| {
            let Ok(name) = String::from_utf16(e.name) else { return }; if safe::is_link(e.attr, e.tag) { return; } if e.attr & DIR != 0 { if !(p.len() == 2 && (name.starts_with('$') || name.eq_ignore_ascii_case("System Volume Information"))) { dirs.push(format!(r"{p}\{name}")); } return; }
            n += 1; if e.size >= least && e.attr & 0x0044_1000 == 0 { own.push((name, e.size, e.time)); } })); if r.is_err() { l.shut.fetch_add(1, Relaxed); } }
        l.files.fetch_add(n, Relaxed); if !own.is_empty() { let mut a = all.lock().unwrap(); let dir = a.dirs.len() as u32; a.dirs.push(p); for (n, size, time) in own { let at = a.names.len(); if at + n.len() > u32::MAX as usize { break; } a.names.extend(n.as_bytes()); a.v.push(Seen { size, time, dir, at: at as u32, len: n.len() as u16 }); } }
        open.fetch_add(dirs.len(), AcqRel); q.lock().unwrap().extend(dirs); open.fetch_sub(1, AcqRel);
    } }); });
    let mut a = all.into_inner().unwrap(); a.v.sort_by_key(|s| (std::cmp::Reverse(s.size), s.dir, s.at)); let a = a; let mut v: Vec<usize> = vec![]; let mut i = 0; while i < a.v.len() { let mut j = i + 1; while j < a.v.len() && a.v[j].size == a.v[i].size { j += 1; } if j - i > 1 { v.extend(i..j); } i = j; }
    let hands = hands(top); let part = |i: &usize| a.v[*i].size.min(2 * PART as u64); l.all.store(v.iter().map(part).sum(), Relaxed); let k: Vec<Known> = each(&v, hands, l, |i| { let r = ends(&a.path(&a.v[*i]), &a.v[*i], *i); l.read.fetch_add(part(i), Relaxed); r }).into_iter().flatten().collect(); if l.stop.load(Relaxed) { return vec![]; }
    let mut g: HashMap<(u64, [u8; 32]), Vec<usize>> = HashMap::new(); let mut had = HashSet::new(); for k in k { if k.id.is_none_or(|i| had.insert(i)) { g.entry((a.v[k.which].size, k.sum)).or_default().push(k.which); } } g.retain(|_, v| v.len() > 1);
    let (mut out, large): (Vec<_>, Vec<_>) = g.into_iter().partition(|g| g.0.0 <= 2 * PART as u64); let mut w: Vec<usize> = large.into_iter().flat_map(|g| g.1).collect(); w.sort(); l.all.fetch_add(w.iter().map(|i| a.v[*i].size).sum(), Relaxed);
    let sums = each(&w, hands, l, |i| whole(&a.path(&a.v[*i]), &a.v[*i], l)); let mut g: HashMap<(u64, [u8; 32]), Vec<usize>> = HashMap::new(); for (i, s) in w.into_iter().zip(sums) { if let Some(s) = s { g.entry((a.v[i].size, s)).or_default().push(i); } } out.extend(g.into_iter().filter(|g| g.1.len() > 1));
    let mut out: Vec<Group> = out.into_iter().map(|(k, v)| { let mut v: Vec<One> = v.into_iter().map(|i| One { path: a.path(&a.v[i]), time: a.v[i].time, on: false }).collect(); v.sort_by(|a, b| (a.time, a.path.len(), &a.path).cmp(&(b.time, b.path.len(), &b.path))); Group { size: k.0, v } }).collect(); out.sort_by(|a, b| (b.spare(), &a.v[0].path).cmp(&(a.spare(), &b.v[0].path))); out
}
/// Still as it was read, and one that stays is too.
fn may_go(g: &Group, o: &One) -> bool { let same = |o: &One| safe::facts(&o.path).is_some_and(|f| f.size == g.size && f.changed == o.time && !f.link && f.attr & DIR == 0); o.on && same(o) && g.v.iter().any(|x| !x.on && same(x)) }
/// What became of those that were chosen.
#[derive(Default)]
pub struct Ended { pub moved: usize, pub stay: usize, pub why: Option<safe::Why>, /** Their places in the bin, one for every folder. */ pub ids: Vec<String>, pub gone: HashSet<String> }
/// Into the bin, folder by folder. Each is looked at right before it goes: it may have waited here for a while.
pub fn away(v: &[Group], stop: &safe::Tally) -> Ended {
    let mut by: Vec<(String, Vec<(&Group, &One)>)> = vec![]; let mut at: HashMap<String, usize> = HashMap::new(); for g in v { for o in g.v.iter().filter(|o| o.on) { let Some(d) = crate::app::parent(&o.path) else { continue }; let i = *at.entry(d.clone()).or_insert_with(|| { by.push((d, vec![])); by.len() - 1 }); by[i].1.push((g, o)); } }
    let mut r = Ended::default(); for (d, v) in by { let go: Vec<&(&Group, &One)> = v.iter().filter(|x| may_go(x.0, x.1)).collect(); r.stay += v.len() - go.len(); if go.is_empty() { continue; }
        let items: Vec<bin::Item> = go.iter().map(|x| bin::Item { name: crate::app::last(&x.1.path).into(), dir: false, size: x.0.size }).collect(); let b = bin::away(&d, &items, stop); r.moved += b.moved; r.stay += b.failed.len(); if let (None, Some(f)) = (r.why, b.failed.first()) { r.why = Some(f.1); }
        if b.moved > 0 { r.ids.push(b.id); let not: HashSet<&str> = b.failed.iter().map(|f| f.0.as_str()).collect(); r.gone.extend(go.iter().zip(&items).filter(|x| !not.contains(x.1.name.as_str())).map(|x| x.0.1.path.clone())); } } r
}

#[cfg(test)]
mod tests {
    use super::*; use crate::safe_test::ground; use std::fs;
    #[test]
    fn only_what_is_the_same_byte_for_byte() {
        let (_g, d) = ground("twins"); for n in ["a", "b", r"b\深い"] { fs::create_dir_all(d.join(n)).unwrap(); } let big: Vec<u8> = (0..3_000_000u32).map(|i| (i.wrapping_mul(2_654_435_761) >> 13) as u8).collect(); let put = |n: &str, b: &[u8]| fs::write(d.join(n), b).unwrap();
        put(r"a\one.bin", &big); put(r"b\two.bin", &big); put(r"b\深い\three.bin", &big); let mut m = big.clone(); m[1_500_000] ^= 1; put(r"a\middle.bin", &m); let s = &big[..120_000]; put(r"a\s1", s); put(r"b\s2", s); let mut s = s.to_vec(); s[70_000] ^= 1; put(r"b\s3", &s); put(r"a\t1", b"tiny"); put(r"b\t2", b"tiny"); put(r"a\none", b""); put(r"b\none", b"");
        fs::hard_link(d.join(r"a\one.bin"), d.join(r"a\another name.bin")).unwrap(); fs::hard_link(d.join(r"a\middle.bin"), d.join(r"b\only one.bin")).unwrap(); assert!(std::process::Command::new("cmd").args(["/c", "mklink", "/J"]).arg(d.join(r"b\round")).arg(&d).output().unwrap().status.success());
        let top = d.to_str().unwrap(); let look = |least| { let l = Live::default(); run(top, least, &l); let g = l.got.lock().unwrap().take().unwrap(); assert_eq!(l.read.load(Relaxed), l.all.load(Relaxed)); (g, l.files.load(Relaxed)) }; let (g, n) = look(LEAST); assert_eq!(n, 13); assert_eq!(g.iter().map(|g| (g.size, g.v.len())).collect::<Vec<_>>(), [(3_000_000, 3), (120_000, 2)]);
        assert!(g[0].v.iter().all(|o| !["middle.bin", "only one.bin"].contains(&o.path.rsplit('\\').next().unwrap())) && g[0].spare() == 6_000_000); let (g, _) = look(1); assert_eq!((g.len(), g[2].size), (3, 4));
        let sure = |v: &[Group]| { let (mut go, mut stay) = (vec![], 0); for g in v { for o in g.v.iter().filter(|o| o.on) { if may_go(g, o) { go.push(o.path.clone()); } else { stay += 1; } } } (go, stay) };
        // Before they go: what was changed stays, and so do all of them when the one that was to stay is gone.
        let mut v = look(LEAST).0; v[0].v[1].on = true; v[0].v[2].on = true; v[1].v[0].on = true; assert_eq!(sure(&v), (vec![v[0].v[1].path.clone(), v[0].v[2].path.clone(), v[1].v[0].path.clone()], 0)); fs::write(&v[0].v[2].path, "other").unwrap(); fs::remove_file(&v[1].v[1].path).unwrap(); assert_eq!(sure(&v), (vec![v[0].v[1].path.clone()], 2)); fs::remove_file(&v[0].v[0].path).unwrap(); assert_eq!(sure(&v), (vec![], 3));
        // A dot at the end is another name, and a folder asked for in other letters is still that folder.
        let far = |n: &str| safe::far(d.join("dots").join(n).to_str().unwrap()); fs::create_dir(d.join("dots")).unwrap(); fs::write(far("report"), "one thing").unwrap(); fs::write(far("report."), "or others").unwrap(); let l = Live::default(); run(&d.join("DOTS").to_str().unwrap().to_uppercase(), 1, &l); assert!(l.got.lock().unwrap().take().unwrap().is_empty()); fs::write(far("again."), "or others").unwrap(); let l = Live::default(); run(&d.join("DOTS").to_str().unwrap().to_uppercase(), 1, &l); let g = l.got.lock().unwrap().take().unwrap(); assert_eq!(g[0].v.len(), 2); assert!(g[0].v.iter().all(|o| o.path.starts_with(d.join("dots").to_str().unwrap()))); for n in ["report.", "again."] { fs::remove_file(far(n)).unwrap(); }
        // Stopped: nothing is said to be found.
        let l = Live::default(); l.stop.store(true, Relaxed); run(top, 1, &l); assert!(l.got.lock().unwrap().is_none() && l.done.load(Relaxed));
    }
}

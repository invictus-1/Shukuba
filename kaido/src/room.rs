//! How much of a drive really comes back when something is deleted. Not how long the files are: what they take up there, with everything attached to them.
//! A file can have several names (hard links), in other folders or in another deletion too. Its space comes back with the last of them, so it counts once, and only if all its names go.
//! Nothing here is ever guessed: what couldn't be read makes it "at least", and a drive that doesn't say gets no number.
use crate::safe::{self, erase, is_link, Handle, Res, Tally};
use crate::words::tr;
use std::{collections::{HashMap, HashSet}, ffi::c_void, mem::{size_of, zeroed}, ptr::{null, null_mut}, sync::{atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering::*}, Mutex}, thread, time::Duration};
use windows_sys::{Wdk::{Foundation::OBJECT_ATTRIBUTES, Storage::FileSystem::{FileStatInformation, NtQueryInformationByName, NtQueryInformationFile, FILE_STAT_INFORMATION}}, Win32::{Foundation::*, Storage::FileSystem::*, System::IO::IO_STATUS_BLOCK}};

#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct Room { /** So much is free afterwards. */ pub back: u64, /** Files that keep another name elsewhere, so nothing of them comes back. */ pub shared: u64, /** What couldn't be read. */ pub unread: u64, /** Deleted, but another program still has them open: how many, and how much. */ pub open: u64, pub held: u64, /** How often deleting it was broken off and everything until then noted. */ pub parts: u64, /** This drive can't tell. */ pub mute: bool }
impl Room {
    pub fn line(&self) -> String { format!("{} {} {} {} {} {} {}", self.back, self.shared, self.unread, self.open, self.held, self.parts, self.mute as u8) }
    pub fn of(s: &str) -> Option<Room> { let v: Vec<u64> = s.split_whitespace().map(|n| n.parse().ok()).collect::<Option<_>>()?; let [back, shared, unread, open, held, parts, mute] = v[..] else { return None }; Some(Room { back, shared, unread, open, held, parts, mute: mute != 0 }) }
    /// Worth a word beside the size. Every file takes whole pieces of a drive, so there is always a little difference.
    pub fn differs(&self, size: u64) -> bool { let d = self.back.abs_diff(size); d >= 1 << 20 && d >= self.back.max(size) / 100 }
    /// Beside the size, in the list of the bin and in the history.
    pub fn beside(&self, size: u64, gone: bool) -> Option<String> { let a = crate::list::size(self.back); if self.mute { None } else if self.unread > 0 { Some(if gone { crate::fill!("freed at least {a}", a = a) } else { crate::fill!("frees at least {a}", a = a) }) } else { self.differs(size).then(|| if gone { crate::fill!("freed {a}", a = a) } else { crate::fill!("frees {a}", a = a) }) } }
    /// In the question before it.
    pub fn told(&self) -> Option<String> {
        if self.mute { return None; } let a = crate::list::size(self.back);
        let s = if self.unread > 0 { crate::fill!("That frees at least {a}. Not everything could be read.", a = a) } else if self.back == 0 { tr("That frees no space worth mentioning.").into() } else { crate::fill!("That frees {a} on the drive.", a = a) };
        Some(if self.shared > 0 { crate::words::sentences(&[&s, tr("Some of these files are also somewhere else on the drive and stay there.")]) } else { s })
    }
}

/// How often a file has a name, what it takes up, and its own number, which is never given to another one. Windows answers for the file itself: what a folder says about it can be old, and is wrong for one with several names.
/// All three with one question: it is asked for every file that is deleted.
fn links(h: &Handle) -> Option<(u32, u64, u64)> { unsafe { let (mut i, mut io): (FILE_STAT_INFORMATION, IO_STATUS_BLOCK) = (zeroed(), zeroed()); (NtQueryInformationFile(h.get(), &mut io, &mut i as *mut _ as *mut c_void, size_of::<FILE_STAT_INFORMATION>() as u32, FileStatInformation) >= 0).then_some((i.NumberOfLinks, i.AllocationSize as u64, i.FileId as u64)).or_else(|| {
    // The first Windows 10 doesn't know that question yet, and is asked twice.
    let (mut s, mut b): (FILE_STANDARD_INFO, BY_HANDLE_FILE_INFORMATION) = (zeroed(), zeroed()); (GetFileInformationByHandleEx(h.get(), FileStandardInfo, &mut s as *mut _ as *mut c_void, size_of::<FILE_STANDARD_INFO>() as u32) != 0 && GetFileInformationByHandle(h.get(), &mut b) != 0).then(|| (s.NumberOfLinks, s.AllocationSize as u64, (b.nFileIndexHigh as u64) << 32 | b.nFileIndexLow as u64)) }) } }
/// The same for a file in an open folder, without opening it, and then how long it is: that takes a few millionths of a second. Parts that are attached to it aren't in it.
pub fn by_name(dir: &Handle, name: &[u16]) -> Option<(u32, u64, u64, u64)> { unsafe {
    let n = (name.len() * 2).min(65534) as u16; let u = UNICODE_STRING { Length: n, MaximumLength: n, Buffer: name.as_ptr() as *mut u16 }; let a = OBJECT_ATTRIBUTES { Length: size_of::<OBJECT_ATTRIBUTES>() as u32, RootDirectory: dir.get(), ObjectName: &u, Attributes: 0x40, SecurityDescriptor: null_mut(), SecurityQualityOfService: null_mut() };
    let (mut i, mut io): (FILE_STAT_INFORMATION, IO_STATUS_BLOCK) = (zeroed(), zeroed()); (NtQueryInformationByName(&a, &mut io, &mut i as *mut _ as *mut c_void, size_of::<FILE_STAT_INFORMATION>() as u32, FileStatInformation) >= 0).then_some((i.NumberOfLinks, i.AllocationSize as u64, i.FileId as u64, i.EndOfFile as u64))
} }
/// In what pieces a drive gives out its space. None: this drive doesn't say what a file shares with others. FAT knows no numbers, another PC isn't asked, and on ReFS files can share their insides without anyone saying so.
pub fn unit(h: &Handle) -> Option<u64> { unsafe {
    if safe::volume(h)?.1 != "NTFS" { return None; } let p = safe::real(h).ok()?; if p.as_bytes().get(1) != Some(&b':') { return None; } let root = safe::wide(&format!("{}\\", &p[..2])); if !matches!(GetDriveTypeW(root.as_ptr()), 2 | 3) { return None; }
    let (mut a, mut b) = (0, 0); (GetDiskFreeSpaceW(root.as_ptr(), &mut a, &mut b, null_mut(), null_mut()) != 0 && a > 0 && b > 0).then_some(a as u64 * b as u64)
} }
/// What lies in the drive's own list instead of in pieces of the drive takes up nothing.
pub fn whole(n: u64, unit: u64) -> u64 { if n % unit == 0 { n } else { 0 } }
enum There { Gone, Open, Named, Unknown }
/// Whether the file with this number is still on the drive. Once its name is gone it stays there as long as any program has it open.
fn there(on: &Handle, id: u64) -> There { unsafe {
    let d = FILE_ID_DESCRIPTOR { dwSize: size_of::<FILE_ID_DESCRIPTOR>() as u32, Type: FileIdType, Anonymous: FILE_ID_DESCRIPTOR_0 { FileId: id as i64 } };
    let h = OpenFileById(on.get(), &d, FILE_READ_ATTRIBUTES, FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE, null(), FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT);
    if h == INVALID_HANDLE_VALUE { return if matches!(GetLastError(), ERROR_INVALID_PARAMETER | ERROR_FILE_NOT_FOUND) { There::Gone } else { There::Unknown }; }
    match links(&Handle::new(h)) { Some((0, ..)) => There::Open, Some(_) => There::Named, None => There::Unknown }
} }
/// Which of these another program still has open. Nobody knows: then it stays among them.
pub fn still(on: &Handle, v: &[(u64, u64)]) -> Vec<(u64, u64)> { v.iter().filter(|f| matches!(there(on, f.0), There::Open | There::Unknown)).copied().collect() }

/// How long the files are, each of them once, under how many names it may be met.
pub struct Once { unit: Option<u64>, met: Mutex<HashSet<u64>> }
impl Once {
    pub fn on(h: &Handle) -> Once { Once { unit: unit(h), met: Default::default() } }
    /// What this one adds: how long it is, and what it takes up on the drive. A file can claim to be far longer than the whole drive and take up nothing.
    /// A folder can say something old about a file with several names, so the file is asked itself. Where nobody can tell what it takes up, that is as much as it is long.
    pub fn size(&self, dir: &Handle, name: &[u16], said: u64) -> (u64, u64) { match self.unit.and_then(|u| Some((u, by_name(dir, name)?))) { None => (said, said), Some((u, (n, took, id, z))) => if n > 1 && !self.met.lock().unwrap().insert(id) { (0, 0) } else { (z, whole(took, u)) } } }
}
/// Adds up, from many threads at once, either what would come back or what does.
pub struct Gauge { on: Handle, /** Files get space in pieces of this size. What is smaller lies in the drive's own list, and frees nothing. */ unit: u64, back: AtomicU64, unread: AtomicU64, /** Files with several names: how many of them were seen, how many there are, and what it takes up. */ many: Mutex<HashMap<u64, (u32, u32, u64)>>, /** Of those, the ones whose length is counted already. */ met: Mutex<HashSet<u64>>, several: AtomicBool, /** Deleted, by number. */ gone: Mutex<Vec<(u64, u64)>>, turns: [Mutex<()>; 64] }
impl Gauge {
    /// None: this drive can't tell.
    pub fn on(h: &Handle) -> Option<Gauge> { Some(Gauge { on: safe::again(h).ok()?, unit: unit(h)?, back: AtomicU64::new(0), unread: AtomicU64::new(0), many: Default::default(), met: Default::default(), several: AtomicBool::new(false), gone: Default::default(), turns: std::array::from_fn(|_| Mutex::new(())) }) }
    fn whole(&self, n: u64) -> u64 { whole(n, self.unit) }
    /// Everything a file holds: its content and what else is attached to it.
    fn takes(&self, h: &Handle, tag: u32) -> Option<(u32, u64, u64)> { unsafe {
        // A server can keep the content of such a file elsewhere, together with that of others.
        if tag == 0x8000_0013 { return None; }
        let (n, _, id) = links(h)?; let mut b = [0u64; 128]; let mut more = vec![]; let mut p = &mut b[..];
        loop { if GetFileInformationByHandleEx(h.get(), FileStreamInfo, p.as_mut_ptr() as *mut c_void, (p.len() * 8) as u32) != 0 { break; } match GetLastError() { ERROR_HANDLE_EOF => return Some((n, 0, id)), ERROR_MORE_DATA | ERROR_INSUFFICIENT_BUFFER if more.len() < 1 << 17 => { more = vec![0u64; (more.len() * 4).max(8192)]; p = &mut more[..]; } _ => return None } }
        let mut at = p.as_ptr() as *const u8; let mut sum = 0; loop { let i = &*(at as *const FILE_STREAM_INFO); sum += self.whole(i.StreamAllocationSize as u64); if i.NextEntryOffset == 0 { return Some((n, sum, id)); } at = at.add(i.NextEntryOffset as usize); }
    } }
    pub fn missed(&self) { self.unread.fetch_add(1, Relaxed); }
    /// One that would go.
    pub fn look(&self, h: &Handle, attr: u32, tag: u32) {
        if is_link(attr, tag) { return; } let Some((n, room, i)) = self.takes(h, tag) else { return self.missed() }; if room == 0 { return; } if n <= 1 { self.back.fetch_add(room, Relaxed); return; }
        self.many.lock().unwrap().entry(i).or_insert((0, n, room)).0 += 1;
    }
    /// What the list of a large folder takes up, and the folder's number.
    pub fn lists(&self, h: &Handle) -> (u64, u64) { links(h).map_or((0, 0), |l| (l.2, self.whole(l.1))) }
    pub fn dir(&self, l: (u64, u64), gone: bool) { if l.1 > 0 { if gone { self.gone.lock().unwrap().push(l); } else { self.back.fetch_add(l.1, Relaxed); } } }
    /// Deletes an open file, and notes what that gives back. Whatever can't be found out about it, it is deleted all the same.
    /// Gives back how long it is: nothing if it went under another name before. `said`: what its folder said.
    pub fn erase(&self, h: &Handle, attr: u32, tag: u32, said: u64) -> Res<u64> {
        if is_link(attr, tag) { return erase(h).map(|_| said); } let Some((mut n, room, i)) = self.takes(h, tag) else { return erase(h).map(|_| { self.missed(); said }) };
        // The last of several names looks like the only one.
        let mut size = said; if n > 1 { self.several.store(true, Release); } if self.several.load(Acquire) { let mut z = 0; if n > 1 && unsafe { GetFileSizeEx(h.get(), &mut z) } != 0 { size = z as u64; } let mut m = self.met.lock().unwrap_or_else(|e| e.into_inner()); if m.contains(&i) { size = 0; } else if n > 1 { m.insert(i); } }
        if room == 0 { return erase(h).map(|_| size); }
        // Two names of one file can go in the same moment, and only one of them is the last.
        let _turn = (n > 1).then(|| self.turns[i as usize % 64].lock().unwrap_or_else(|e| e.into_inner())); if n > 1 { n = links(h).map_or(n, |l| l.0); }
        erase(h)?; if n <= 1 { self.gone.lock().unwrap().push((i, room)); } Ok(size)
    }
    /// What would come back, once all of it was looked at.
    pub fn would(&self) -> Room { let m = self.many.lock().unwrap(); let (all, some): (Vec<(u32, u32, u64)>, Vec<_>) = m.values().partition(|f| f.0 >= f.1); Room { back: self.back.load(Relaxed) + all.iter().map(|f| f.2).sum::<u64>(), shared: some.len() as u64, unread: self.unread.load(Relaxed), ..Default::default() } }
    /// What did come back, after deleting: each file is asked for once more, by its number. A virus scanner may hold one for a moment. Also says which are still open somewhere.
    pub fn did(&self, over: &dyn Fn() -> bool) -> (Room, Vec<(u64, u64)>) {
        let mut todo = std::mem::take(&mut *self.gone.lock().unwrap()); let (back, unread, late) = (AtomicU64::new(self.back.load(Relaxed)), AtomicU64::new(self.unread.load(Relaxed)), Mutex::new(vec![]));
        for round in 0..4 { let next = AtomicUsize::new(0); let v = &todo;
            let work = || loop { let i = next.fetch_add(256, Relaxed); if i >= v.len() { break; } for f in &v[i..(i + 256).min(v.len())] { match there(&self.on, f.0) { There::Gone => { back.fetch_add(f.1, Relaxed); } There::Open => late.lock().unwrap().push(*f), There::Named => {} There::Unknown => { unread.fetch_add(1, Relaxed); } } } };
            if v.len() < 512 { work(); } else { thread::scope(|s| for _ in 0..8 { s.spawn(work); }); }
            todo = std::mem::take(&mut *late.lock().unwrap()); if todo.is_empty() || round == 3 || over() { break; } thread::sleep(Duration::from_millis(100));
        }
        (Room { back: back.into_inner(), unread: unread.into_inner(), open: todo.len() as u64, held: todo.iter().map(|f| f.1).sum(), ..Default::default() }, todo)
    }
}
/// Looks at everything in a folder, for `Gauge::would`. Changes nothing, and adds nothing to the tally: that only says when to stop.
pub fn weigh(top: Handle, t: &Tally, g: &Gauge) { let l = g.lists(&top); g.dir(l, false); safe::through(top, 8, t, false, Some(g), None) }

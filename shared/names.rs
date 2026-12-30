//! Every name on a drive, in one block of memory, so that finding is one pass over it.
//!
//! **No permission is needed for any of it.** The folders are walked once; after that Windows' journal of changes says which folders
//! changed since. An ordinary program gets no names from the journal, only the number of the folder, and that folder is read again.
//! The list is kept in Kaidō's own folder and never leaves this PC. Only names, sizes and dates are read, no file is ever opened.
//!
//! **Kaidō and Noren both take in this file.** It needs `crate::list` (kinds of files) and `crate::safe` (opening folders) from each of them.
//! The kept list isn't read into the memory: the file itself is looked into (`kept.rs`), so both programs share what Windows holds of it anyway,
//! and only what changed since lies in the memory. If the format changes, its first line changes too.
use crate::{kept::{self, Col, Map}, list::{self, Sort}, safe::{self, Handle, Why, DIR}};
use std::{collections::{HashMap, HashSet}, ffi::c_void, fs, path::PathBuf, ptr::{null, null_mut}, sync::{atomic::{AtomicBool, AtomicUsize, Ordering::*}, Mutex, RwLock}, thread, time::Duration};
use windows_sys::Win32::{Foundation::*, Storage::FileSystem::*, System::{Ioctl::*, IO::DeviceIoControl}};

pub const NONE: u32 = u32::MAX;
/// Its small letters aren't found by the quick way, É for example.
const SLOW: u32 = 1 << 23; const ATTR: u32 = SLOW - 1;
const OWN: u32 = FILE_ATTRIBUTE_HIDDEN | FILE_ATTRIBUTE_SYSTEM;
/// More than this is never kept: a limit for the memory.
const MOST: usize = 30_000_000;

/// Things, one after the other. Each vector holds one fact about all of them.
#[derive(Default)]
struct Things { /** The names, each with a zero behind it. */ text: Col<u8>, off: Col<u32>, dir: Col<u32>, size: Col<u64>, /** Seconds since 1980. */ time: Col<u32>, /** Attributes, and the sort of file above them. */ attr: Col<u32> }
#[derive(Default)]
pub struct Names {
    pub letter: char, /** Which journal, and how far it has been read. A drive without one: 0, and the number it got when it was formatted. */ journal: u64, at: i64, /** Folders in which something changed before `at`, still to be read again. */ due: HashSet<u64>, t: Things,
    // The folders. 0 is the top.
    id: Col<u64>, up: Col<u32>, /** Its own line among the things. */ own: Col<u32>, first: Col<u32>, count: Col<u32>, gone: Vec<bool>,
    // Made from the rest.
    /** The folders in the order of their numbers on the drive, */ nums: Vec<u32>, /** and those that came since. */ of: HashMap<u64, u32, std::hash::BuildHasherDefault<Quick>>, void: Vec<u64>, voids: usize, slow: Vec<u32>, /** Not there any more, or above it something isn't. */ dead: Vec<bool>, /** Belongs to Windows or a program: comes last. */ quiet: Vec<bool>, /** Folders came, went or moved. */ shaken: bool, /** Not kept yet. */ pub changed: AtomicBool,
    /** Folders that were damaged when the drive was walked: what is in them is missing here. Kept in a small file of its own beside the list. */ pub torn: Vec<String>,
}

/// Puts the numbers of folders in order. They come from the drive itself, so nobody has to be kept out by a slower way.
#[derive(Default)]
struct Quick(u64);
impl std::hash::Hasher for Quick { fn finish(&self) -> u64 { self.0 } fn write(&mut self, b: &[u8]) { for c in b { self.write_u64(*c as u64); } } fn write_u64(&mut self, n: u64) { let x = (self.0 ^ n).wrapping_mul(0x9e37_79b9_7f4a_7c15); self.0 = x ^ x >> 32; } }
const EPOCH: i64 = 119_600_064_000_000_000;
fn short(t: i64) -> u32 { ((t - EPOCH) / 10_000_000).clamp(0, u32::MAX as i64) as u32 }
fn long(t: u32) -> i64 { if t == 0 { 0 } else { t as i64 * 10_000_000 + EPOCH } }
fn sort_id(s: Sort) -> u32 { s as u32 }

/// One thing in a folder, with its number on the drive.
struct Line<'a> { name: &'a [u16], id: u64, size: u64, time: i64, attr: u32, tag: u32 }
fn list(h: &Handle, mut each: impl FnMut(Line)) -> Result<(), Why> { unsafe {
    thread_local! { static B: std::cell::RefCell<Vec<u64>> = std::cell::RefCell::new(vec![0u64; 16384]); }
    B.with_borrow_mut(|b| { let mut first = true; let mut plain = false; loop {
        if safe::broken(h, first) { return Err(Why::Torn(1392)); }
        let what = match (plain, first) { (false, true) => FileIdBothDirectoryRestartInfo, (false, false) => FileIdBothDirectoryInfo, (true, true) => FileFullDirectoryRestartInfo, (true, false) => FileFullDirectoryInfo };
        if GetFileInformationByHandleEx(h.get(), what, b.as_mut_ptr() as *mut c_void, b.len() as u32 * 8) == 0 { match GetLastError() { ERROR_NO_MORE_FILES => return Ok(()), ERROR_FILE_NOT_FOUND if first => return Ok(()),
            // Not every way of formatting a drive has numbers for its files. Then without them.
            ERROR_INVALID_PARAMETER | ERROR_INVALID_FUNCTION | ERROR_NOT_SUPPORTED | ERROR_INVALID_LEVEL if first && !plain => { plain = true; continue; } _ => return Err(Why::last()) } }
        first = false; let mut p = b.as_ptr() as *const u8;
        // The first fields of both are the same.
        const _: () = assert!(std::mem::offset_of!(FILE_ID_BOTH_DIR_INFO, EaSize) == std::mem::offset_of!(FILE_FULL_DIR_INFO, EaSize)); let at = if plain { std::mem::offset_of!(FILE_FULL_DIR_INFO, FileName) } else { std::mem::offset_of!(FILE_ID_BOTH_DIR_INFO, FileName) };
        loop {
            let i = &*(p as *const FILE_FULL_DIR_INFO); let name = std::slice::from_raw_parts(p.add(at) as *const u16, i.FileNameLength as usize / 2); let id = if plain { 0 } else { (*(p as *const FILE_ID_BOTH_DIR_INFO)).FileId as u64 };
            if name != [46] && name != [46, 46] { each(Line { name, id, size: i.EndOfFile as u64, time: i.LastWriteTime, attr: i.FileAttributes, tag: if i.FileAttributes & FILE_ATTRIBUTE_REPARSE_POINT != 0 { i.EaSize } else { 0 } }); }
            if i.NextEntryOffset == 0 { break; } p = p.add(i.NextEntryOffset as usize);
        }
    } })
} }

impl Things {
    #[inline]
    fn len(&self) -> usize { self.off.len() }
    /// The end of its name, without the zero.
    fn end(&self, i: usize) -> usize { (if i + 1 < self.off.len() { self.off[i + 1] as usize } else { self.text.len() }) - 1 }
    fn name(&self, i: usize) -> &[u8] { self.text.part(self.off[i] as usize, self.end(i)) }
    /// Takes a line in. False if it is one that is never shown, or if there is no more room.
    fn add(&mut self, dir: u32, l: &Line) -> bool {
        if l.attr & OWN == OWN || l.name.is_empty() || dir == 0 && l.attr & DIR != 0 && l.name.iter().copied().eq(".kaido".encode_utf16()) || self.text.len() + l.name.len() * 3 + 1 > u32::MAX as usize { return false; }
        let from = self.text.len(); let mut ascii = true;
        // Nearly every name is plain, and that goes far quicker.
        if l.name.iter().all(|c| *c < 128 && *c > 0) { self.text.more().extend(l.name.iter().map(|c| *c as u8)); } else { ascii = false; for c in char::decode_utf16(l.name.iter().copied()) { let c = c.ok().filter(|c| *c != '\0').unwrap_or('\u{fffd}'); self.text.more().extend_from_slice(c.encode_utf8(&mut [0; 4]).as_bytes()); } } let to = self.text.len();
        let mut slow = 0; let link = safe::is_link(l.attr, l.tag);
        let kind = if l.attr & DIR != 0 { Sort::Folder } else { let n = self.text.part(from, to); let mut b = [0u8; 12]; match n.iter().rposition(|c| *c == b'.').filter(|p| *p > 0 && n.len() - p - 1 <= 12) { Some(p) => { let e = &n[p + 1..]; b[..e.len()].copy_from_slice(e); b.make_ascii_lowercase(); list::sort_of(std::str::from_utf8(&b[..e.len()]).unwrap_or("")) } None => Sort::Other } };
        if !ascii { let s = std::str::from_utf8(self.text.part(from, to)).unwrap_or(""); if s.chars().any(|c| !c.is_ascii() && c.to_lowercase().ne([c])) { slow = SLOW; } }
        self.text.push(0); self.off.push(from as u32); self.dir.push(dir); self.size.push(l.size); self.time.push(short(l.time)); self.attr.push(l.attr & (ATTR & !FILE_ATTRIBUTE_REPARSE_POINT) | if link { FILE_ATTRIBUTE_REPARSE_POINT } else { 0 } | slow | sort_id(kind) << 24); true
    }
    /// Puts others behind its own.
    fn join(&mut self, o: Things) -> Option<u32> { let (n, t) = (self.len() as u32, self.text.len()); if t + o.text.len() > u32::MAX as usize { return None; } self.off.more().extend(o.off.iter().map(|x| x + t as u32)); self.text.join(o.text); self.dir.join(o.dir); self.size.join(o.size); self.time.join(o.time); self.attr.join(o.attr); Some(n) }
}

// ---- the journal ----

pub(crate) fn top_of(letter: char) -> Result<Handle, u32> { unsafe { let h = CreateFileW(safe::wide(&format!(r"\\?\{letter}:\")).as_ptr(), FILE_TRAVERSE | FILE_READ_ATTRIBUTES | SYNCHRONIZE, FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE, null(), OPEN_EXISTING, FILE_FLAG_BACKUP_SEMANTICS, null_mut()); if h == INVALID_HANDLE_VALUE { Err(GetLastError()) } else { Ok(Handle::new(h)) } } }
pub(crate) fn journal(h: &Handle) -> Option<USN_JOURNAL_DATA_V0> { unsafe { let mut j: USN_JOURNAL_DATA_V0 = std::mem::zeroed(); let mut n = 0; (DeviceIoControl(h.get(), FSCTL_QUERY_USN_JOURNAL, null(), 0, &mut j as *mut _ as _, size_of::<USN_JOURNAL_DATA_V0>() as u32, &mut n, null_mut()) != 0).then_some(j) } }
const NAMES: u32 = USN_REASON_FILE_CREATE | USN_REASON_FILE_DELETE | USN_REASON_RENAME_OLD_NAME | USN_REASON_RENAME_NEW_NAME | USN_REASON_HARD_LINK_CHANGE;
const SIZES: u32 = USN_REASON_DATA_EXTEND | USN_REASON_DATA_TRUNCATION | USN_REASON_DATA_OVERWRITE;
/// The folders in which something changed since `at`. None: the journal doesn't reach back that far any more.
pub(crate) fn since(h: &Handle, id: u64, at: &mut i64) -> Option<HashSet<u64>> { unsafe {
    let mut v = HashSet::new(); let mut b = vec![0u64; 32768];
    loop {
        let r = READ_USN_JOURNAL_DATA_V0 { StartUsn: *at, ReasonMask: NAMES | SIZES, ReturnOnlyOnClose: 0, Timeout: 0, BytesToWaitFor: 0, UsnJournalID: id }; let mut n = 0;
        if DeviceIoControl(h.get(), FSCTL_READ_UNPRIVILEGED_USN_JOURNAL, &r as *const _ as _, size_of::<READ_USN_JOURNAL_DATA_V0>() as u32, b.as_mut_ptr() as _, b.len() as u32 * 8, &mut n, null_mut()) == 0 { return None; }
        let n = n as usize; if n < 8 { return None; } let next = b[0] as i64; let p = b.as_ptr() as *const u8; let mut i = 8;
        while i + size_of::<USN_RECORD_V2>() <= n { let r = &*(p.add(i) as *const USN_RECORD_V2); if r.RecordLength < 60 { break; } if r.MajorVersion == 2 { v.insert(r.ParentFileReferenceNumber); } i += r.RecordLength as usize; }
        if next <= *at || n == 8 { *at = next.max(*at); return Some(v); } *at = next;
    }
} }

/// The number a drive got when it was formatted. 0 if there is none.
/// Whether it is still the drive with this journal, or without one the drive with this number.
fn same_drive(letter: char, journal_id: u64, number: i64) -> bool { if journal_id == 0 { serial(letter) == number } else { top_of(letter).ok().as_ref().and_then(journal).is_some_and(|j| j.UsnJournalID == journal_id) } }
fn serial(letter: char) -> i64 { let mut n = 0; unsafe { GetVolumeInformationW(safe::wide(&format!("{letter}:\\")).as_ptr(), null_mut(), 0, &mut n, null_mut(), null_mut(), null_mut(), 0) }; n as i64 }
/// How a drive is formatted, if its names can be listed: in or on this PC, not one of another PC, not a disc. USB sticks mostly have exFAT or FAT32.
pub fn formatted(letter: char) -> Option<String> { unsafe { let p = safe::wide(&format!("{letter}:\\")); if !matches!(GetDriveTypeW(p.as_ptr()), 2 | 3) { return None; } let mut n = [0u16; 32]; if GetVolumeInformationW(p.as_ptr(), null_mut(), 0, null_mut(), null_mut(), null_mut(), n.as_mut_ptr(), 32) == 0 { return None; } let s = String::from_utf16_lossy(&n).trim_end_matches('\0').to_string(); ["NTFS", "ReFS", "exFAT", "FAT32", "FAT"].contains(&s.as_str()).then_some(s) } }

/// How far the first walk is.
#[derive(Default)]
pub struct Walk { pub count: AtomicUsize, pub stop: AtomicBool }
#[derive(Debug, PartialEq, Clone, Copy)]
pub enum Not { Stopped, /** The drive was taken out meanwhile. */ Gone, /** Too many names. */ Full, Code(u32) }

impl Names {
    /// Walks a whole drive, or for the tests everything below one folder.
    pub fn read(letter: char, top: &str, w: &Walk, hands: usize) -> Result<Names, Not> {
        let mut n = Names { letter, ..Default::default() }; let h = safe::follow(top).map_err(|e| Not::Code(e.code()))?;
        if let Some(j) = top_of(letter).ok().as_ref().and_then(journal) { n.journal = j.UsnJournalID; n.at = j.NextUsn; } else { n.at = serial(letter); }
        struct Dirs { id: Vec<u64>, up: Vec<u32>, todo: Vec<(u32, String)> } let dirs = Mutex::new(Dirs { id: vec![number(&h)], up: vec![0], todo: vec![(0, top.trim_end_matches('\\').to_string())] });
        let (open, full) = (AtomicUsize::new(1), AtomicBool::new(false)); let torn = Mutex::new(vec![]); let missed = Mutex::new(vec![]);
        // The journal only holds so much, and on a busy PC the first walk can take longer than that. So it is listened to all the while.
        let (id, from) = (n.journal, n.at); let mut heard = None;
        let parts: Vec<(Things, Vec<(u32, u32)>, Vec<(u32, u32, u32)>)> = thread::scope(|s| { let ear = s.spawn(|| {
            if id == 0 { return None; } let h = top_of(letter).ok()?; let (mut v, mut at) = (HashSet::new(), from);
            loop { for _ in 0..25 { if open.load(Acquire) == 0 || w.stop.load(Relaxed) { return Some((v, at)); } thread::sleep(Duration::from_millis(20)); } v.extend(since(&h, id, &mut at)?); }
        }); let hs: Vec<_> = (0..hands).map(|_| s.spawn(|| {
            safe::calm(); let (mut t, mut kids, mut spans) = (Things::default(), vec![], vec![]); let mut new: Vec<(u32, u64, String)> = vec![];
            while open.load(Acquire) > 0 && !w.stop.load(Relaxed) {
                let Some((d, p)) = dirs.lock().unwrap().todo.pop() else { thread::sleep(Duration::from_micros(200)); continue }; let from = t.len();
                let r = names_of(&if d == 0 { format!("{p}\\") } else { p.clone() }).and_then(|h| list(&h, |l| if t.add(d, &l) && l.attr & DIR != 0 && !safe::is_link(l.attr, l.tag) { if let Ok(n) = String::from_utf16(l.name) { new.push((t.len() as u32 - 1, l.id, format!(r"{p}\{n}"))); } })); /* It may be called something else by now, or be somewhere else. Then it is asked for by its number afterwards. */ if let Err(e) = r { if e.torn() { torn.lock().unwrap().push(p.clone()); } else if id != 0 { missed.lock().unwrap().push(dirs.lock().unwrap().id[d as usize]); } }
                spans.push((d, from as u32, (t.len() - from) as u32)); if w.count.fetch_add(t.len() - from, Relaxed) > MOST { full.store(true, Relaxed); w.stop.store(true, Relaxed); }
                let mut q = dirs.lock().unwrap(); open.fetch_add(new.len(), AcqRel); for (e, id, p) in new.drain(..) { let k = q.id.len() as u32; q.id.push(id); q.up.push(d); kids.push((e, k)); q.todo.push((k, p)); } drop(q); open.fetch_sub(1, AcqRel);
            } (t, kids, spans)
        })).collect(); let r = hs.into_iter().map(|h| h.join().unwrap_or_default()).collect(); heard = ear.join().unwrap_or(None); r });
        if let Some((v, at)) = heard { n.due = v; n.at = at; } n.due.extend(missed.into_inner().unwrap());
        // With the drive gone every folder looks empty. That is no list.
        if !same_drive(letter, id, from) { return Err(Not::Gone); }
        if full.load(Relaxed) { return Err(Not::Full); } if w.stop.load(Relaxed) { return Err(Not::Stopped); }
        let d = dirs.into_inner().unwrap(); let k = d.id.len(); n.id = /* Without a journal nobody asks for a folder by its number, and some drives have none. */ if n.journal == 0 { (1..=k as u64).collect::<Vec<_>>() } else { d.id }.into(); n.up = d.up.into(); n.own = vec![NONE; k].into(); n.first = vec![0; k].into(); n.count = vec![0; k].into(); n.gone = vec![false; k];
        for (t, kids, spans) in parts { let from = n.t.join(t).ok_or(Not::Full)?; for (e, k) in kids { n.own.set(k as usize, from + e); } for (d, a, c) in spans { n.first.set(d as usize, from + a); n.count.set(d as usize, c); } }
        n.torn = torn.into_inner().unwrap(); n.torn.sort(); n.made(); n.changed.store(true, Relaxed); Ok(n)
    }
    /// What follows from the rest.
    fn made(&mut self) { let mut v: Vec<(u64, u32)> = self.id.iter().enumerate().map(|(i, d)| (*d, i as u32)).collect(); v.sort_unstable(); self.nums = v.into_iter().map(|x| x.1).collect(); self.of = Default::default(); self.void = vec![0; self.t.len().div_ceil(64)]; self.voids = 0; self.slow = self.t.attr.iter().enumerate().filter(|a| a.1 & SLOW != 0).map(|a| a.0 as u32).collect(); self.sense(); }
    /// Which folder has this number on the drive.
    fn at_number(&self, id: u64) -> Option<u32> { self.of.get(&id).copied().or_else(|| { let i = self.nums.partition_point(|k| self.id[*k as usize] < id); self.nums.get(i).copied().filter(|k| self.id[*k as usize] == id) }) }
    /// Which folders are there, and which are Windows' or a program's own.
    fn sense(&mut self) {
        let n = self.id.len(); let (mut dead, mut quiet, mut known) = (vec![false; n], vec![false; n], vec![false; n]); known[0] = true; let mut way = vec![];
        for i in 0..n { let mut d = i; while !known[d] { way.push(d); known[d] = true; d = self.up[d] as usize; }
            while let Some(x) = way.pop() { let u = self.up[x] as usize; dead[x] = dead[u] || self.gone[x] || self.own[x] == NONE; quiet[x] = quiet[u] || { let o = self.own[x]; o != NONE && still(self.t.name(o as usize), u == 0) }; } }
        self.dead = dead; self.quiet = quiet;
    }
    /// How many things there are.
    pub fn len(&self) -> usize { self.t.len() - self.voids }
    fn is_void(&self, i: usize) -> bool { self.void[i / 64] >> (i % 64) & 1 != 0 }
    pub fn there(&self, i: u32) -> bool { let i = i as usize; !self.is_void(i) && !self.dead[self.t.dir[i] as usize] }
    pub fn name(&self, i: u32) -> &str { std::str::from_utf8(self.t.name(i as usize)).unwrap_or("") }
    pub fn size(&self, i: u32) -> u64 { self.t.size[i as usize] }
    pub fn time(&self, i: u32) -> i64 { long(self.t.time[i as usize]) }
    pub fn attr(&self, i: u32) -> u32 { self.t.attr[i as usize] & ATTR }
    pub fn is_dir(&self, i: u32) -> bool { self.t.attr[i as usize] & DIR != 0 }
    pub fn is_link(&self, i: u32) -> bool { self.t.attr[i as usize] & FILE_ATTRIBUTE_REPARSE_POINT != 0 }
    /// The folder it is in, such as C:\Users\Aya.
    pub fn folder(&self, i: u32) -> String { self.way(self.t.dir[i as usize]) }
    fn way(&self, mut d: u32) -> String { let mut v = vec![]; while d != 0 && v.len() < 400 { let o = self.own[d as usize]; if o == NONE { break; } v.push(self.name(o)); d = self.up[d as usize]; } let mut s = format!("{}:\\", self.letter); for (i, n) in v.iter().rev().enumerate() { if i > 0 { s.push('\\'); } s.push_str(n); } s }

    // ---- staying fresh ----

    /// Puts in what was read of some folders. Gives those that are new, to be read too. Quick: it holds up everybody who looks at the list.
    fn put(&mut self, parts: Vec<Part>) -> Vec<(u32, u64)> {
        let mut todo = vec![];
        for Part { d, t, dirs } in parts {
            let (a, c) = (self.first[d as usize] as usize, self.count[d as usize] as usize); self.changed.store(true, Relaxed);
            // The same as before is the most common of all: a file that was written to and closed.
            if c == t.len() && (0..c).all(|i| self.t.name(a + i) == t.name(i) && self.t.attr[a + i] == t.attr[i]) && dirs.iter().all(|(e, id)| self.at_number(*id).is_some_and(|k| self.own[k as usize] == a as u32 + e && !self.gone[k as usize])) { for i in 0..c { self.t.size.set(a + i, t.size[i]); self.t.time.set(a + i, t.time[i]); } continue; }
            for i in a..a + c { if !self.is_void(i) { self.void[i / 64] |= 1 << (i % 64); self.voids += 1; if self.t.attr[i] & DIR != 0 { self.shaken = true; } } } if !dirs.is_empty() { self.shaken = true; }
            for i in 0..t.len() { if t.attr[i] & SLOW != 0 { self.slow.push((self.t.len() + i) as u32); } }
            let n = t.len(); let Some(from) = self.t.join(t) else { return vec![] }; self.void.resize(self.t.len().div_ceil(64), 0); self.first.set(d as usize, from); self.count.set(d as usize, n as u32);
            for (e, id) in dirs { match self.at_number(id) { Some(k) => { let was = self.gone[k as usize]; self.up.set(k as usize, d); self.own.set(k as usize, from + e); self.gone[k as usize] = false; if was { todo.push((k, id)); } } None => { let k = self.id.len() as u32; self.id.push(id); self.up.push(d); self.own.push(from + e); self.first.push(0); self.count.push(0); self.gone.push(false); self.dead.push(true); self.quiet.push(false); self.of.insert(id, k); todo.push((k, id)); } } }
        } todo
    }
    /// What belonged to a folder that isn't listed there any more is gone, unless it turned up elsewhere.
    fn lost(&mut self) { if !std::mem::take(&mut self.shaken) { return; } for k in 1..self.id.len() { let o = self.own[k]; if !self.gone[k] && (o == NONE || self.is_void(o as usize)) { self.gone[k] = true; } } self.sense(); }
    pub fn has_journal(&self) -> bool { self.journal != 0 }
    /// Whether what happened since can still be learned.
    pub fn follows(&self) -> bool { self.journal != 0 && top_of(self.letter).ok().as_ref().and_then(journal).is_some_and(|j| j.UsnJournalID == self.journal && self.at >= j.FirstUsn && self.at <= j.NextUsn) }
    /// How many folders are still to be read again.
    #[cfg(test)]
    pub fn waiting(&self) -> usize { self.due.len() }
    /// Which journal it goes by, and how far that has been read.
    pub fn upto(&self) -> (u64, i64) { (self.journal, self.at) }
    /// Takes over what was heard while nobody searched, so it goes on from there.
    pub fn hear(&mut self, h: Option<(HashSet<u64>, i64)>) { if !self.due.is_empty() { return; } if let Some((v, at)) = h { self.due.extend(v); self.at = at; } }
    /// Another drive may have come under the same letter: then this is the list of the other one.
    pub fn belongs(&self) -> bool { self.journal != 0 && top_of(self.letter).is_err() || same_drive(self.letter, self.journal, self.at) }
    // ---- kept on the drive ----

    /// Once too much in it is only left over from before, it is worth keeping it and opening it again (`anew`).
    pub fn littered(&self, most: usize) -> bool { self.voids >= self.len() / 3 + most }
    /// Keeps it and opens it again: what was in the memory lies on the drive then, and what is gone takes no room any more. None if that didn't work, and the old one goes on.
    /// Numbers of things and folders change.
    pub fn anew(&self, home: &std::path::Path) -> std::io::Result<Option<Names>> { self.save(home)?; if !self.due.is_empty() { return Ok(None); } Ok(Names::load(home, self.letter).filter(|n| n.upto() == self.upto() && n.len() == (0..self.id.len()).filter(|d| !self.dead[*d]).map(|d| self.count[d] as usize).sum::<usize>())) }
    /// What is still due isn't kept, so such a list can't go on from there: it says 0.
    pub fn kept_to(&self) -> i64 { if self.due.is_empty() { self.at } else { 0 } }
    pub fn save(&self, home: &std::path::Path) -> std::io::Result<()> {
        self.write(home)?; self.changed.store(false, Relaxed);
        let p = file(home, self.letter).with_extension("torn"); if self.torn.is_empty() { let _ = fs::remove_file(p); } else { let _ = fs::write(p, self.torn.join("\n")); } Ok(())
    }
    /// Folder by folder, only what is there. Nothing of it is put together in the memory first.
    fn write(&self, home: &std::path::Path) -> std::io::Result<()> {
        let mut to = vec![NONE; self.id.len()]; let mut live = vec![]; let (mut n, mut text) = (0u32, 0usize); let mut begin = vec![];
        for d in 0..self.id.len() { if self.dead[d] { continue; } to[d] = live.len() as u32; live.push(d); begin.push(n); let (a, c) = (self.first[d] as usize, self.count[d] as usize); n += c as u32; if c > 0 { text += self.t.end(a + c - 1) + 1 - self.t.off[a] as usize; } }
        // Its own line has moved with the folder it is in.
        let own = |d: usize| { let (o, u) = (self.own[d], self.up[d] as usize); if d == 0 || o == NONE || to[u] == NONE || o < self.first[u] || o >= self.first[u] + self.count[u] { NONE } else { begin[to[u] as usize] + o - self.first[u] } };
        let p = file(home, self.letter); fs::create_dir_all(p.parent().unwrap())?; let q = p.with_extension(env!("CARGO_PKG_NAME")); let mut f = kept::Out::new(&q)?; let (n, d) = (n as usize, live.len());
        f.part(MAGIC)?; f.part(raw(&[self.letter as u64, self.journal, self.kept_to() as u64, text as u64, n as u64, d as u64]))?; let span = |d: usize| (self.first[d] as usize, (self.first[d] + self.count[d]) as usize);
        f.begin(n * 8); for d in &live { let (a, b) = span(*d); f.put(raw(self.t.size.part(a, b)))?; } f.end()?;
        f.begin(d * 8); for d in &live { f.put(raw(&[self.id[*d]]))?; } f.end()?;
        f.begin(n * 4); let mut at = 0u32; for d in &live { let (a, b) = span(*d); if a == b { continue; } let from = self.t.off[a]; for o in self.t.off.part(a, b) { f.put(raw(&[o - from + at]))?; } at += self.t.end(b - 1) as u32 + 1 - from; } f.end()?;
        f.begin(n * 4); for (k, d) in live.iter().enumerate() { for _ in 0..self.count[*d] { f.put(raw(&[k as u32]))?; } } f.end()?;
        for v in [&self.t.time, &self.t.attr] { f.begin(n * 4); for d in &live { let (a, b) = span(*d); f.put(raw(v.part(a, b)))?; } f.end()?; }
        f.begin(d * 4); for x in &live { f.put(raw(&[to[self.up[*x] as usize]]))?; } f.end()?; f.begin(d * 4); for x in &live { f.put(raw(&[own(*x)]))?; } f.end()?; f.part(raw(&begin))?; f.begin(d * 4); for x in &live { f.put(raw(&[self.count[*x]]))?; } f.end()?;
        f.begin(text); for d in &live { let (a, b) = span(*d); if a < b { f.put(self.t.text.part(self.t.off[a] as usize, self.t.end(b - 1) + 1))?; } } f.end()?;
        f.close().and_then(|_| kept::put(&q, &p)).inspect_err(|_| { let _ = fs::remove_file(&q); })
    }
    /// The kept list. None if there is none, if it is another drive's, or if anything about it is wrong: then the drive is walked again.
    pub fn load(home: &std::path::Path, letter: char) -> Option<Names> {
        let mut f = Map::open(&file(home, letter))?; const HEAD: usize = MAGIC.len() + 48; let all = f.len(); if all < HEAD + 8 { return None; }
        let (n, d, text, journal, at) = { let m = f.all()?; if !m.starts_with(MAGIC) { return None; } let h: Vec<u64> = back(&m[MAGIC.len()..HEAD]); if h[0] != letter as u64 { return None; } let (text, n, d) = (h[3] as usize, h[4] as usize, h[5] as usize); if text > u32::MAX as usize || n > 2 * MOST || d > n + 1 || d == 0 { return None; }
            if all != HEAD + n * 24 + d * 24 + text + 8 { return None; }
            let mut sum = Sum::new(); let mut i = 0; for k in [MAGIC.len(), 48, n * 8, d * 8, n * 4, n * 4, n * 4, n * 4, d * 4, d * 4, d * 4, d * 4, text] { sum.add(&m[i..i + k]); i += k; } if sum.0.to_le_bytes() != m[i..] { return None; } (n, d, text, h[1], h[2] as i64) };
        let mut i = HEAD; let mut next = |k: usize| { let a = i; i += k; a }; let (size, id, off, dir, time, attr, up, own, first, count, words) = (next(n * 8), next(d * 8), next(n * 4), next(n * 4), next(n * 4), next(n * 4), next(d * 4), next(d * 4), next(d * 4), next(d * 4), next(text));
        // What may change afterwards is copied by Windows, page by page, in the moment something is written there. The file stays as it is.
        f.own(size, n * 8)?; f.own(time, n * 4)?; f.own(up, d * 16)?; let f = std::sync::Arc::new(f);
        let t = Things { text: Col::of(&f, words, text)?, off: Col::of(&f, off, n)?, dir: Col::of(&f, dir, n)?, size: Col::of(&f, size, n)?, time: Col::of(&f, time, n)?, attr: Col::of(&f, attr, n)? };
        let mut s = Names { letter, journal, at, t, id: Col::of(&f, id, d)?, up: Col::of(&f, up, d)?, own: Col::of(&f, own, d)?, first: Col::of(&f, first, d)?, count: Col::of(&f, count, d)?, gone: vec![false; d], ..Default::default() };
        // The sum was right, so this is what was written. Still nothing may lead outside, whatever wrote it.
        { let (off, text) = (s.t.off.part(0, n), s.t.text.part(0, text)); let good = off.windows(2).all(|w| w[0] < w[1]) && off.first().is_none_or(|o| *o == 0) && off.last().is_none_or(|o| (*o as usize) < text.len()) && (n == 0) == text.is_empty() && text.last().is_none_or(|x| *x == 0) && off.iter().skip(1).all(|o| text[*o as usize - 1] == 0) && s.t.dir.iter().all(|x| (*x as usize) < d) && s.up.iter().enumerate().all(|(i, x)| (*x as usize) < d && (i == 0) == (*x as usize == i)) && s.own.iter().all(|x| *x == NONE || (*x as usize) < n) && s.first.iter().zip(s.count.iter()).all(|(a, c)| *a as usize + *c as usize <= n) && std::str::from_utf8(text).is_ok(); if !good { return None; } }
        if !s.whole() || !s.belongs() { return None; } s.made(); s.torn = fs::read_to_string(file(home, letter).with_extension("torn")).map_or(vec![], |t| t.lines().map(String::from).collect()); Some(s)
    }
    /// Every folder leads up to the top, never in a circle.
    fn whole(&self) -> bool { let mut ok = vec![0u8; self.up.len()]; ok[0] = 2; let mut way = vec![]; for i in 0..ok.len() { let mut d = i; while ok[d] == 0 { ok[d] = 1; way.push(d); d = self.up[d] as usize; } if ok[d] == 1 { return false; } for x in way.drain(..) { ok[x] = 2; } } true }
}
/// Opens a folder only to read the names in it. A link is opened as itself, and then there is nothing in it.
fn names_of(p: &str) -> Result<Handle, Why> { unsafe { let h = CreateFileW(safe::wide(&format!(r"\\?\{p}")).as_ptr(), FILE_LIST_DIRECTORY | SYNCHRONIZE, FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE, null(), OPEN_EXISTING, FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT, null_mut()); if h == INVALID_HANDLE_VALUE { Err(Why::last()) } else { Ok(Handle::new(h)) } } }
/// Opens a folder by its number, only to read the names in it. `at` is anything open on the same drive.
fn by_number(at: &Handle, id: u64) -> Option<Handle> { unsafe {
    let mut d: FILE_ID_DESCRIPTOR = std::mem::zeroed(); d.dwSize = size_of::<FILE_ID_DESCRIPTOR>() as u32; d.Type = FileIdType; d.Anonymous.FileId = id as i64;
    let h = OpenFileById(at.get(), &d, FILE_LIST_DIRECTORY | FILE_READ_ATTRIBUTES | SYNCHRONIZE, FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE, null(), FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT); (h != INVALID_HANDLE_VALUE).then(|| Handle::new(h))
} }
/// One folder as it is now.
struct Part { d: u32, t: Things, dirs: Vec<(u32, u64)> }
/// Reads folders again, by their numbers: with many changes at once a path may be another one already. What can't be opened is left as it was; if it is gone, the folder it was in says so.
fn fetch(at: &Handle, v: &[(u32, u64)]) -> Vec<Part> { v.iter().filter_map(|&(d, id)| { let h = by_number(at, id)?; let mut t = Things::default(); let mut dirs = vec![]; list(&h, |l| if t.add(d, &l) && l.attr & DIR != 0 && !safe::is_link(l.attr, l.tag) { dirs.push((t.len() as u32 - 1, l.id)); }).ok()?; Some(Part { d, t, dirs }) }).collect() }
/// Brings a list up to date. True if something is different. None: the journal doesn't reach back that far, so the drive has to be walked again.
/// The drive is only read while nobody has to wait for the list.
pub fn follow(l: &RwLock<Names>) -> Option<bool> {
    let (letter, id, mut at) = { let n = l.read().unwrap(); (n.letter, n.journal, n.at) }; let h = top_of(letter).ok()?; let mut v = since(&h, id, &mut at)?; v.extend(l.read().unwrap().due.iter()); let mut todo: Vec<(u32, u64)> = { let n = l.read().unwrap(); v.iter().filter_map(|d| Some((n.at_number(*d)?, *d))).collect() };
    let any = !todo.is_empty(); while !todo.is_empty() {
        // Few folders are read right here, many by several threads.
        let many = todo.len() > 512; let some = todo.split_off(todo.len().saturating_sub(if many { 1024 } else { 64 }));
        let p = if many { thread::scope(|s| { let t: Vec<_> = some.chunks(128).map(|c| { let h = &h; s.spawn(move || { safe::calm(); fetch(h, c) }) }).collect(); t.into_iter().flat_map(|t| t.join().unwrap_or_default()).collect() }) } else { fetch(&h, &some) };
        let new = l.write().unwrap().put(p); todo.extend(new);
    }
    // Taken out while it was read: what is still due stays due.
    if any && !same_drive(letter, id, 0) { return None; } let mut n = l.write().unwrap(); n.lost(); n.at = at; n.due.clear(); Some(any)
}
/// The number of an open folder on its drive.
fn number(h: &Handle) -> u64 { unsafe { let mut i: BY_HANDLE_FILE_INFORMATION = std::mem::zeroed(); if GetFileInformationByHandle(h.get(), &mut i) == 0 { 0 } else { (i.nFileIndexHigh as u64) << 32 | i.nFileIndexLow as u64 } } }
/// Folders whose contents people rarely look for.
fn still(n: &[u8], top: bool) -> bool { let is = |s: &str| n.eq_ignore_ascii_case(s.as_bytes()); if top && ["Windows", "Program Files", "Program Files (x86)", "ProgramData", "Windows.old", "$WinREAgent", "Recovery"].iter().any(|s| is(s)) { return true; } n.first() == Some(&b'.') || ["AppData", "node_modules", "__pycache__", "target"].iter().any(|s| is(s)) }
pub(crate) const MAGIC: &[u8] = b"Kaido names 1\n\0\0";
pub fn file(home: &std::path::Path, c: char) -> PathBuf { home.join("Names").join(format!("{c}.names")) }
pub(crate) fn raw<T: Copy>(v: &[T]) -> &[u8] { unsafe { std::slice::from_raw_parts(v.as_ptr() as *const u8, std::mem::size_of_val(v)) } }
pub(crate) fn back<T: Copy + Default>(b: &[u8]) -> Vec<T> { let n = b.len() / size_of::<T>(); let mut v = vec![T::default(); n]; unsafe { std::ptr::copy_nonoverlapping(b.as_ptr(), v.as_mut_ptr() as *mut u8, n * size_of::<T>()); } v }
/// Tells a damaged file. Not a lock against anybody.
pub(crate) struct Sum(pub u64);
impl Sum { pub fn new() -> Sum { Sum(0x9e37_79b9_7f4a_7c15) } pub fn add(&mut self, b: &[u8]) { self.begin(b.len()); let w = b.len() & !7; self.words(&b[..w]); self.rest(&b[w..]); }
    /// The same in pieces: how much there will be, then whole words, and at the end what is less than one.
    pub fn begin(&mut self, n: usize) { self.0 ^= n as u64; } pub fn words(&mut self, b: &[u8]) { let mut s = self.0; for x in b.as_chunks::<8>().0 { s = (s ^ u64::from_le_bytes(*x)).wrapping_mul(0x9fb2_1c65_1e98_df25).rotate_left(29); } self.0 = s; } pub fn rest(&mut self, b: &[u8]) { for x in b { self.0 = (self.0 ^ *x as u64).wrapping_mul(0x9fb2_1c65_1e98_df25).rotate_left(29); } } }

// ---- finding ----

#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub enum Kinds { #[default] All, Folders, Pictures, Films, Sounds, Texts, Programs, Packed }
impl Kinds { fn has(self, attr: u32) -> bool { let k = attr >> 24; let is = |s: &[Sort]| s.iter().any(|x| sort_id(*x) == k); match self { Kinds::All => true, Kinds::Folders => attr & DIR != 0, Kinds::Pictures => is(&[Sort::Picture]), Kinds::Films => is(&[Sort::Film]), Kinds::Sounds => is(&[Sort::Sound]), Kinds::Texts => is(&[Sort::Text]), Kinds::Programs => is(&[Sort::Program]), Kinds::Packed => is(&[Sort::Packed]) } } }
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub enum Order { /** What fits best, the newest first. */ #[default] Best, Name, Kind, Time, Size }
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Ask { pub words: String, pub kinds: Kinds, /** Only below this folder. */ pub below: Option<String>, pub order: Order, pub down: bool }
enum Word { In(Vec<u8>), /** One of these endings. */ End(Vec<Vec<u8>>), /** Somewhere in the whole path. */ Way(String) }
/// Words with a space between them. In quotation marks they belong together.
fn words(s: &str) -> Vec<Word> {
    let s = s.to_lowercase(); let mut v = vec![]; let mut put = |w: &str, plain: bool| { if w.is_empty() { return; } if w.contains('\\') || w.contains('/') { return v.push(Word::Way(w.replace('/', "\\"))); }
        if plain { let e: Vec<&str> = w.split([',', ';']).map(|x| x.strip_prefix('*').unwrap_or(x)).filter(|x| !x.is_empty()).collect(); if !e.is_empty() && e.iter().all(|x| x.len() > 1 && x.starts_with('.') && !x[1..].contains('*')) { return v.push(Word::End(e.iter().map(|x| x.as_bytes().to_vec()).collect())); } for x in w.split('*').filter(|x| !x.is_empty()) { v.push(Word::In(x.as_bytes().to_vec())); } } else { v.push(Word::In(w.as_bytes().to_vec())); } };
    for (i, p) in s.split('"').enumerate() { if i % 2 == 1 { put(p, false); } else { for w in p.split_whitespace() { put(w, true); } } } v
}
fn low(c: u8) -> u8 { c.to_ascii_lowercase() }
fn same(a: &[u8], w: &[u8]) -> bool { a.len() == w.len() && a.iter().zip(w).all(|(a, b)| low(*a) == *b) }
fn within(n: &[u8], w: &[u8]) -> bool { let mut f = false; seek(n, w, &mut |_| { f = true; n.len() }); f }
/// Goes through a text for a word in small letters, 16 letters at a time. `hit` says where to go on.
fn seek(t: &[u8], w: &[u8], hit: &mut impl FnMut(usize) -> usize) {
    use std::arch::x86_64::*; let k = w.len(); if k == 0 || t.len() < k { return; } let last = t.len() - k; let mut i = 0;
    // SAFETY: SSE2 is part of every 64-bit PC, and nothing is read behind `last + k`.
    unsafe {
        let (a, z) = (_mm_set1_epi8(w[0] as i8), _mm_set1_epi8(w[k - 1] as i8)); let (lo, hi, bit) = (_mm_set1_epi8(b'A' as i8 - 1), _mm_set1_epi8(b'Z' as i8 + 1), _mm_set1_epi8(0x20));
        let fold = |x| _mm_or_si128(x, _mm_and_si128(_mm_and_si128(_mm_cmpgt_epi8(x, lo), _mm_cmplt_epi8(x, hi)), bit)); let p = t.as_ptr();
        while i + 15 <= last {
            let (x, y) = (fold(_mm_loadu_si128(p.add(i) as _)), fold(_mm_loadu_si128(p.add(i + k - 1) as _))); let mut m = _mm_movemask_epi8(_mm_and_si128(_mm_cmpeq_epi8(x, a), _mm_cmpeq_epi8(y, z))) as u32; let mut next = i + 16;
            while m != 0 { let at = i + m.trailing_zeros() as usize; m &= m - 1; if same(&t[at..at + k], w) { let to = hit(at).max(at + 1); if to >= i + 16 { next = to; break; } m &= u32::MAX << (to - i); } } i = next;
        }
    }
    while i <= last { if low(t[i]) == w[0] && same(&t[i..i + k], w) { i = hit(i).max(i + 1); } else { i += 1; } }
}

impl Names {
    /// Everything that fits, in no order.
    pub fn find(&self, a: &Ask) -> Vec<u32> {
        let words = words(&a.words); if words.is_empty() && a.kinds == Kinds::All { return vec![]; } let n = self.t.len(); if n == 0 { return vec![]; }
        // A folder to stay in: which folders are below it.
        let inside: Option<Vec<bool>> = match &a.below { Some(p) => { let Some(top) = self.number_of(p) else { return vec![] }; let mut v = vec![false; self.id.len()]; let mut known = v.clone(); v[top as usize] = true; known[top as usize] = true; known[0] = true; let mut way = vec![]; for i in 0..v.len() { let mut d = i; while !known[d] { known[d] = true; way.push(d); d = self.up[d] as usize; } let on = v[d]; for x in way.drain(..) { v[x] = on; } } Some(v) } None => None };
        // Folders whose own path has it, so the things in them do too.
        let ways: Vec<(&str, Vec<bool>)> = words.iter().filter_map(|w| if let Word::Way(s) = w { let n = self.id.len(); let part = n.div_ceil(12).max(5000); Some((s.as_str(), thread::scope(|t| { let h: Vec<_> = (0..n).step_by(part).map(|a| t.spawn(move || (a..(a + part).min(n)).map(|d| !self.dead[d] && format!("{}\\", self.way(d as u32).trim_end_matches('\\')).to_lowercase().contains(s.as_str())).collect::<Vec<bool>>())).collect(); h.into_iter().flat_map(|h| h.join().unwrap_or_default()).collect() }))) } else { None }).collect();
        let fits = |i: usize, but: usize, low: Option<&str>| -> bool { let at = self.t.attr[i]; if !a.kinds.has(at) || !self.there(i as u32) || inside.as_ref().is_some_and(|v| !v[self.t.dir[i] as usize]) { return false; } let n = low.map_or(self.t.name(i), |l| l.as_bytes()); let mut k = 0;
            words.iter().enumerate().all(|(j, w)| match w { Word::In(w) => j == but || within(n, w), Word::End(v) => at & DIR == 0 && v.iter().any(|e| n.len() > e.len() && same(&n[n.len() - e.len()..], e)), Word::Way(s) => { let f = &ways[k]; k += 1; f.1[self.t.dir[i] as usize] || format!("{}\\{}", self.folder(i as u32).trim_end_matches('\\'), self.name(i as u32)).to_lowercase().contains(s) } }) };
        // The longest word is looked for; whatever has it is asked about the others.
        let main = words.iter().enumerate().filter_map(|(j, w)| if let Word::In(w) = w { Some((w.len(), j)) } else { None }).max().map(|x| x.1);
        let (key, but): (Option<&[u8]>, usize) = match (main, words.iter().find_map(|w| match w { Word::End(v) if v.len() == 1 => Some(&v[0][..]), _ => None })) { (Some(j), _) => (if let Word::In(w) = &words[j] { Some(w) } else { None }, j), (None, Some(e)) => (Some(e), usize::MAX), _ => (None, usize::MAX) };
        let hands = thread::available_parallelism().map_or(4, |x| x.get()).clamp(1, 12); let part = n.div_ceil(hands).max(20_000);
        let mut v: Vec<u32> = thread::scope(|s| { let fits = &fits; let cut = self.t.off.kept(); /* What lies in the file and what came since are two texts. */ let hs: Vec<_> = (0..cut).step_by(part).map(|a| (a, (a + part).min(cut))).chain((cut..n).step_by(part).map(|a| (a, (a + part).min(n)))).map(|(a, b)| s.spawn(move || { let mut v = vec![];
            match key { Some(w) => { let from = self.t.off[a] as usize; let to = self.t.end(b - 1); let mut i = a; seek(self.t.text.part(from, to), w, &mut |p| { let p = from + p; 
                    // From name to name in growing steps: the next one that fits is mostly near.
                    let mut step = 1; while i + step < b && self.t.off[i + step] as usize <= p { i += step; step *= 2; } while step > 0 { if i + step < b && self.t.off[i + step] as usize <= p { i += step; } step /= 2; }
                    // An ending may come more than once in a name: `fits` looks at the end itself.
                    if self.t.attr[i] & SLOW == 0 && fits(i, but, None) { v.push(i as u32); } self.t.end(i) - from }); }
                None => for i in a..b { if self.t.attr[i] & SLOW == 0 && fits(i, but, None) { v.push(i as u32); } } } v })).collect(); hs.into_iter().flat_map(|h| h.join().unwrap_or_default()).collect() });
        v.extend(self.slow.iter().filter(|i| fits(**i as usize, usize::MAX, Some(&self.name(**i).to_lowercase())))); v
    }
    fn number_of(&self, p: &str) -> Option<u32> { let p = p.trim_end_matches('\\'); let mut c = p.split('\\'); if !c.next()?.eq_ignore_ascii_case(&format!("{}:", self.letter)) { return None; } let mut d = 0u32; for n in c { let (a, k) = (self.first[d as usize], self.count[d as usize]); let e = (a..a + k).find(|i| self.is_dir(*i) && self.name(*i).to_lowercase() == n.to_lowercase())?; d = (0..self.id.len() as u32).find(|x| self.own[*x as usize] == e)?; } Some(d) }
    /// A number that puts things in order: small ones come first.
    pub fn rank(&self, i: u32, a: &Ask, first: &[u8]) -> u128 {
        let k = i as usize; let n = self.t.name(k); let start = |n: &[u8]| { let mut b = [0u8; 16]; for (x, y) in b.iter_mut().zip(n) { *x = low(*y); } u128::from_be_bytes(b) };
        match a.order {
            Order::Best => { let stem = if self.t.attr[k] & DIR != 0 { n.len() } else { n.iter().rposition(|c| *c == b'.').filter(|p| *p > 0).unwrap_or(n.len()) }; let f = first.len(); let fit = if f == 0 { 3 } else if same(&n[..stem], first) || same(n, first) { 0 } else if n.len() >= f && same(&n[..f], first) { 1 } else { let mut at = 3; seek(n, first, &mut |p| if p > 0 && !n[p - 1].is_ascii_alphanumeric() { at = 2; n.len() } else { p + 1 }); at }; (self.quiet[self.t.dir[k] as usize] as u128) << 40 | (fit as u128) << 33 | (u32::MAX - self.t.time[k]) as u128 }
            Order::Name => start(n) , Order::Kind => if self.t.attr[k] & DIR != 0 { 0 } else { n.iter().rposition(|c| *c == b'.').map_or(1 << 64, |p| start(&n[p + 1..])) >> 64 << 64 | start(n) >> 64 }, Order::Time => self.t.time[k] as u128, Order::Size => if self.t.attr[k] & DIR != 0 { 0 } else { self.t.size[k] as u128 + 1 }
        }
    }
}
/// Finds on all drives and puts it in order. The first number says on which one.
pub fn find(all: &[&Names], a: &Ask) -> Vec<(u8, u32)> {
    let first = words(&a.words).into_iter().find_map(|w| if let Word::In(w) = w { Some(w) } else { None }).unwrap_or_default(); let mut v: Vec<(u128, u8, u32)> = vec![];
    for (d, n) in all.iter().enumerate() { let f = n.find(a); let part = f.len().div_ceil(8).max(20_000); let r: Vec<Vec<(u128, u8, u32)>> = thread::scope(|s| { let first = &first; let hs: Vec<_> = f.chunks(part).map(|c| s.spawn(move || c.iter().map(|i| (n.rank(*i, a, first), d as u8, *i)).collect::<Vec<_>>())).collect(); hs.into_iter().map(|h| h.join().unwrap_or_default()).collect() }); for x in r { v.extend(x); } }
    let down = a.down; let name = |x: &(u128, u8, u32)| all[x.1 as usize].t.name(x.2 as usize);
    match a.order { Order::Name | Order::Kind => {
        // Each hand puts a part in order, then the parts are merged: `sort_by` sees that they are in order already.
        let by = |x: &(u128, u8, u32), y: &(u128, u8, u32)| { let o = x.0.cmp(&y.0).then_with(|| name(x).iter().map(|c| low(*c)).cmp(name(y).iter().map(|c| low(*c)))).then(x.1.cmp(&y.1)).then(x.2.cmp(&y.2)); if down { o.reverse() } else { o } };
        let part = v.len().div_ceil(8).max(5000); thread::scope(|s| for c in v.chunks_mut(part) { s.spawn(|| c.sort_unstable_by(by)); }); v.sort_by(by); } _ => { if down { for x in v.iter_mut() { x.0 = !x.0; } } v.sort_unstable(); } }
    v.into_iter().map(|x| (x.1, x.2)).collect()
}

// ---- Noren's ways ----

/// The `most` that fit best, and how many fit in all. Only those few are put in order, so that a single letter with a million finds is quick as well.
#[allow(dead_code)]
pub fn best(all: &[&Names], a: &Ask, most: usize) -> (Vec<(u8, u32)>, usize) {
    let first = words(&a.words).into_iter().find_map(|w| if let Word::In(w) = w { Some(w) } else { None }).unwrap_or_default(); let mut v: Vec<(u128, u8, u32)> = vec![]; let mut n = 0;
    for (d, l) in all.iter().enumerate() {
        let f = l.find(a); n += f.len(); let part = f.len().div_ceil(8).max(20_000);
        let few = |c: &[u32]| { let mut v: Vec<(u128, u8, u32)> = c.iter().map(|i| (l.rank(*i, a, &first), d as u8, *i)).collect(); if v.len() > most { v.select_nth_unstable(most); v.truncate(most); } v };
        if f.len() <= part { v.extend(few(&f)); } else { let r: Vec<_> = thread::scope(|s| { let hs: Vec<_> = f.chunks(part).map(|c| s.spawn(|| few(c))).collect(); hs.into_iter().map(|h| h.join().unwrap_or_default()).collect() }); for x in r { v.extend(x); } }
    }
    v.sort_unstable(); v.truncate(most); (v.into_iter().map(|x| (x.1, x.2)).collect(), n)
}

/// Which journal the kept list belongs to, and how far it had been read. Only its beginning is looked at, and it is closed at once.
#[allow(dead_code)]
fn kept_at(home: &std::path::Path, letter: char) -> Option<(u64, i64)> { use std::io::Read; let mut b = [0u8; 40]; fs::File::open(file(home, letter)).ok()?.read_exact(&mut b).ok()?; let n = |i: usize| u64::from_le_bytes(b[i..i + 8].try_into().unwrap()); (b.starts_with(MAGIC) && n(16) == letter as u64).then(|| (n(24), n(32) as i64)) }
/// Whether a list that was followed for a while is worth writing again. `kept`: what lies there, `now`: ours, `room`: how much the journal holds.
#[allow(dead_code)]
fn worth(kept: Option<(u64, i64)>, now: (u64, i64), room: u64, old: bool) -> bool { match kept { None => true, Some(k) if k.0 != now.0 => true, Some(k) => k.1 < now.1 && (old || (now.1 - k.1) as u64 > room / 2) } }
#[allow(dead_code)]
impl Names {
    /// Straight after the drive was read. A list with something still due can't go on from there, so it never takes the place of another.
    pub fn save_new(&self, home: &std::path::Path) -> bool { (self.due.is_empty() || !file(home, self.letter).exists()) && self.save(home).is_ok() }
    /// Before the end. These files are large, so: only what follows a journal, is complete and newer than what lies there, and only if that is `old` or the journal is about to drop its place.
    pub fn save_again(&self, home: &std::path::Path, old: bool) -> bool {
        if self.journal == 0 || !self.due.is_empty() || !self.changed.load(Relaxed) || !self.follows() { return false; } let Some(j) = top_of(self.letter).ok().as_ref().and_then(journal) else { return false };
        worth(kept_at(home, self.letter), (self.journal, self.at), j.MaximumSize, old) && self.save(home).is_ok()
    }
}

#[cfg(test)]
#[path = "names_test.rs"]
pub mod tests;

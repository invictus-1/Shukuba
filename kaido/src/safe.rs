//! Every file and folder is opened as itself, and from then on it is that one thing: what is moved or deleted is what was looked at.
//! A folder is opened through the folder it is in, never again by its path, so a link that somebody puts there in between leads nowhere.
use std::{collections::BinaryHeap, ffi::c_void, ptr::{null, null_mut}, sync::{atomic::{AtomicBool, AtomicIsize, AtomicU64, AtomicUsize, Ordering::*}, Arc, Mutex}, thread, time::Duration};
use crate::room::{Gauge, Once};
use windows_sys::{
    Wdk::{Foundation::OBJECT_ATTRIBUTES, Storage::FileSystem::{NtCreateFile, NtSetInformationFile, FILE_CREATE, FILE_DIRECTORY_FILE, FILE_OPEN, FILE_OPEN_FOR_BACKUP_INTENT, FILE_OPEN_REPARSE_POINT, FILE_SYNCHRONOUS_IO_NONALERT}},
    Win32::{Foundation::*, Storage::FileSystem::*, System::IO::IO_STATUS_BLOCK},
};

/// Why something was left alone.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Why { NotThere, /** Its drive was pulled out. */ NoDrive, Taken, InUse, Denied, OtherDrive, /** Not what it was when it was listed. */ Changed, /** Worked on since it was copied. */ Since, Link, /** The path leads somewhere else. */ Elsewhere, /** Never touched, and what it is. */ Lock(&'static str), NoBin, /** Some of a folder is gone and some isn't. */ Part, /** A folder into itself. */ Inside, /** Some of it lies only in a cloud, and here is only a stand-in. */ Cloud, Stopped, /** Windows can't read it any more: the drive or its lists are damaged there. Never the same as empty or gone. */ Torn(u32), Other(u32) }
impl Why {
    pub fn of(code: u32) -> Why { match code {
        ERROR_FILE_NOT_FOUND | ERROR_PATH_NOT_FOUND | ERROR_DELETE_PENDING => Why::NotThere, ERROR_ALREADY_EXISTS | ERROR_FILE_EXISTS => Why::Taken,
        ERROR_SHARING_VIOLATION | ERROR_LOCK_VIOLATION | ERROR_USER_MAPPED_FILE => Why::InUse, ERROR_ACCESS_DENIED | ERROR_PRIVILEGE_NOT_HELD => Why::Denied, ERROR_NOT_SAME_DEVICE => Why::OtherDrive,
        // Not a drive, not ready, no such device, removed, the volume changed, not connected.
        15 | 21 | 55 | 433 | 1006 | 1167 => Why::NoDrive,
        // A sum that is wrong, a place on the drive that can't be found or read, the hardware, the drive's kind isn't recognized, the device, a damaged file or folder, a damaged drive.
        23 | 27 | 30 | 483 | 1005 | 1117 | 1392 | 1393 => Why::Torn(code), c => Why::Other(c) } }
    pub fn torn(self) -> bool { matches!(self, Why::Torn(_)) }
    pub fn last() -> Why { Why::of(unsafe { GetLastError() }) }
    fn nt(s: NTSTATUS) -> Why { Why::of(unsafe { RtlNtStatusToDosError(s) }) }
    pub fn code(self) -> u32 { match self { Why::Other(c) | Why::Torn(c) => c, Why::NotThere => 2, Why::NoDrive => 433, Why::Denied => 5, Why::InUse => 32, Why::Taken => 183, Why::OtherDrive => 17, _ => 0 } }
}
pub type Res<T> = Result<T, Why>;

pub fn wide(s: &str) -> Vec<u16> { s.encode_utf16().chain([0]).collect() }
/// With the sign for long paths, Windows takes a path as it stands. A folder on another PC has a sign of its own.
pub fn far(p: &str) -> String { if p.starts_with(r"\\?\") { p.into() } else if let Some(r) = p.strip_prefix(r"\\") { format!(r"\\?\UNC\{r}") } else { format!(r"\\?\{p}") } }
/// A path as people write it, without that sign.
pub fn plain(s: &str) -> String { if let Some(r) = s.strip_prefix(r"\\?\UNC\") { format!(r"\\{r}") } else { s.strip_prefix(r"\\?\").unwrap_or(s).into() } }
fn long(s: &str) -> Vec<u16> { wide(&far(s)) }

/// Something open. It can be closed before its owner ends.
pub struct Handle(AtomicIsize);
impl Handle {
    pub(crate) fn new(h: HANDLE) -> Handle { Handle(AtomicIsize::new(h as isize)) }
    pub(crate) fn get(&self) -> HANDLE { self.0.load(Acquire) as HANDLE }
    pub fn close(&self) { let h = self.0.swap(0, AcqRel); if h != 0 { unsafe { CloseHandle(h as HANDLE); } } }
}
impl Drop for Handle { fn drop(&mut self) { self.close(); } }

const SHARE: u32 = FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE;
const LOOK: u32 = FILE_LIST_DIRECTORY | FILE_TRAVERSE | FILE_READ_ATTRIBUTES | SYNCHRONIZE;
pub const DIR: u32 = FILE_ATTRIBUTE_DIRECTORY;
/// A reparse point that stands for something elsewhere: a junction, a symbolic link, a mounted drive. Others, such as cloud files, are the thing itself.
pub fn is_link(attr: u32, tag: u32) -> bool { attr & FILE_ATTRIBUTE_REPARSE_POINT != 0 && tag & 0x2000_0000 != 0 }

/// Attributes, and the kind of reparse point. Drives with FAT or exFAT have none and don't know that question (error 87): the attributes alone say so.
pub fn kind(h: &Handle) -> Res<(u32, u32)> { unsafe { let mut i: FILE_ATTRIBUTE_TAG_INFO = std::mem::zeroed(); if GetFileInformationByHandleEx(h.get(), FileAttributeTagInfo, &mut i as *mut _ as *mut c_void, 8) == 0 {
    let w = Why::last(); let mut b: BY_HANDLE_FILE_INFORMATION = std::mem::zeroed(); return if matches!(w.code(), ERROR_INVALID_FUNCTION | ERROR_NOT_SUPPORTED | ERROR_INVALID_PARAMETER) && GetFileInformationByHandle(h.get(), &mut b) != 0 && b.dwFileAttributes & FILE_ATTRIBUTE_REPARSE_POINT == 0 { Ok((b.dwFileAttributes, 0)) } else { Err(w) };
} Ok((i.FileAttributes, i.ReparseTag)) } }
/// Where it really is, such as C:\Users\Aya\Desktop.
pub fn real(h: &Handle) -> Res<String> { unsafe {
    let mut b = vec![0u16; 32768];
    let n = GetFinalPathNameByHandleW(h.get(), b.as_mut_ptr(), b.len() as u32, 0) as usize;
    if n == 0 || n >= b.len() { return Err(Why::last()); }
    let s = String::from_utf16(&b[..n]).map_err(|_| Why::Other(123))?;
    Ok(plain(&s))
} }
/// Opens a folder by its path, wherever that leads. Only for looking around.
pub fn follow(path: &str) -> Res<Handle> { open(path, 0) }
/// The number of the drive that something open lies on, and how it is formatted.
pub fn volume(h: &Handle) -> Option<(u32, String)> { unsafe { let (mut n, mut f) = (0, [0u16; 32]); (GetVolumeInformationByHandleW(h.get(), null_mut(), 0, &mut n, null_mut(), null_mut(), f.as_mut_ptr(), 32) != 0).then(|| (n, String::from_utf16_lossy(&f).trim_end_matches('\0').to_string())) } }
/// Whether this drive is NTFS and on this PC, so that its table can be read.
pub fn has_table(c: char) -> bool { unsafe { let p = wide(&format!("{c}:\\")); if !matches!(GetDriveTypeW(p.as_ptr()), 2 | 3) { return false; } let mut n = [0u16; 32]; GetVolumeInformationW(p.as_ptr(), null_mut(), 0, null_mut(), null_mut(), null_mut(), n.as_mut_ptr(), 32) != 0 && String::from_utf16_lossy(&n).trim_end_matches('\0') == "NTFS" } }
/// When something was made and changed, and what else is noted about it. A link isn't followed.
pub struct Facts { pub size: u64, pub made: i64, pub changed: i64, pub attr: u32, pub link: bool }
pub fn facts(path: &str) -> Option<Facts> { unsafe { let mut d: WIN32_FILE_ATTRIBUTE_DATA = std::mem::zeroed(); if GetFileAttributesExW(long(path).as_ptr(), GetFileExInfoStandard, &mut d as *mut _ as *mut c_void) == 0 { return None; } let t = |f: FILETIME| (f.dwHighDateTime as i64) << 32 | f.dwLowDateTime as i64; let mut tag = 0; if d.dwFileAttributes & FILE_ATTRIBUTE_REPARSE_POINT != 0 { let mut w: WIN32_FIND_DATAW = std::mem::zeroed(); let h = FindFirstFileW(long(path).as_ptr(), &mut w); if h != INVALID_HANDLE_VALUE { tag = w.dwReserved0; FindClose(h); } } Some(Facts { size: (d.nFileSizeHigh as u64) << 32 | d.nFileSizeLow as u64, made: t(d.ftCreationTime), changed: t(d.ftLastWriteTime), attr: d.dwFileAttributes, link: is_link(d.dwFileAttributes, tag) }) } }
/// Opens a folder only to read the names in it. Never through a link.
pub fn look(path: &str) -> Res<Handle> { let h = open(path, FILE_FLAG_OPEN_REPARSE_POINT)?; let (a, t) = kind(&h)?; if is_link(a, t) { Err(Why::Link) } else { Ok(h) } }
fn open(path: &str, more: u32) -> Res<Handle> { unsafe {
    let h = CreateFileW(long(path).as_ptr(), LOOK, SHARE, null(), OPEN_EXISTING, FILE_FLAG_BACKUP_SEMANTICS | more, null_mut());
    if h == INVALID_HANDLE_VALUE { return Err(Why::last()); }
    Ok(Handle::new(h))
} }
/// Opens a folder and makes sure that it is exactly the one that was meant: no link, and no link on the way there.
pub fn exactly(path: &str) -> Res<Handle> {
    let h = open(path, FILE_FLAG_OPEN_REPARSE_POINT)?;
    let (a, t) = kind(&h)?;
    if is_link(a, t) { return Err(Why::Link); }
    if a & DIR == 0 { return Err(Why::Changed); }
    if real(&h)?.trim_end_matches('\\') != path.trim_end_matches('\\') { return Err(Why::Elsewhere); }
    Ok(h)
}
/// Which cloud's folder this lies in, OneDrive's for example. None: in none.
pub fn cloud(path: &str) -> Option<i64> {
    use windows_sys::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryExW, LOAD_LIBRARY_SEARCH_SYSTEM32}; type Ask = unsafe extern "system" fn(*const u16, i32, *mut std::ffi::c_void, u32, *mut u32) -> i32; static ASK: std::sync::OnceLock<Option<Ask>> = std::sync::OnceLock::new();
    let ask = (*ASK.get_or_init(|| unsafe { let l = LoadLibraryExW(wide("cldapi.dll").as_ptr(), null_mut(), LOAD_LIBRARY_SEARCH_SYSTEM32); if l.is_null() { return None; } GetProcAddress(l, c"CfGetSyncRootInfoByPath".as_ptr() as _).map(|f| std::mem::transmute::<unsafe extern "system" fn() -> isize, Ask>(f)) }))?;
    let (mut id, mut n) = (0i64, 0u32); (unsafe { ask(wide(path).as_ptr(), 0, &mut id as *mut i64 as _, 8, &mut n) } >= 0).then_some(id)
}
/// Which of these folders in `from` would leave their cloud with stand-ins in them, on the way to `to` (None: into the bin). Asking costs 0.2 ms, so it is asked about the folder around them first, and about the rest side by side.
pub fn torn(from: &str, dirs: &[&str], to: Option<&str>) -> Vec<bool> {
    if dirs.is_empty() { return vec![]; } let (around, goal) = (cloud(from), to.and_then(cloud)); if around.is_some() && around == goal { return vec![false; dirs.len()]; }
    let one = |n: &str| { let p = format!(r"{}\{n}", from.trim_end_matches('\\')); around.or_else(|| cloud(&p)).is_some_and(|c| Some(c) != goal) && stands_in(&p) };
    let part = dirs.len().div_ceil(8).max(4); std::thread::scope(|s| { let v: Vec<_> = dirs.chunks(part).map(|d| s.spawn(move || d.iter().map(|n| one(n)).collect::<Vec<_>>())).collect(); v.into_iter().flat_map(|h| h.join().unwrap()).collect() })
}
/// Whether there is a stand-in in a folder: a file whose content lies only in a cloud. Out of the cloud's folder it would be worth nothing once the cloud forgets it.
pub fn stands_in(path: &str) -> bool {
    use std::os::windows::fs::MetadataExt; let mut todo = vec![std::path::PathBuf::from(if path.starts_with(r"\\") { path.to_string() } else { format!(r"\\?\{path}") })];
    while let Some(d) = todo.pop() { for e in std::fs::read_dir(d).into_iter().flatten().flatten() { let Ok(m) = e.metadata() else { continue }; if m.file_attributes() & crate::look::AWAY != 0 { return true; } if m.is_dir() && !m.file_type().is_symlink() { todo.push(e.path()); } } } false
}
/// Opens what lies in an open folder, as itself.
fn within(dir: &Handle, name: &[u16], access: u32, how: u32, more: u32) -> Res<Handle> { within_as(dir, name, access, SHARE, how, more) }
fn within_as(dir: &Handle, name: &[u16], access: u32, share: u32, how: u32, more: u32) -> Res<Handle> { unsafe {
    if name.is_empty() || name.contains(&(b'\\' as u16)) || name.contains(&(b'/' as u16)) || name == [46] || name == [46, 46] { return Err(Why::Changed); }
    let n = UNICODE_STRING { Length: name.len() as u16 * 2, MaximumLength: name.len() as u16 * 2, Buffer: name.as_ptr() as *mut u16 };
    let o = OBJECT_ATTRIBUTES { Length: size_of::<OBJECT_ATTRIBUTES>() as u32, RootDirectory: dir.get(), ObjectName: &n, Attributes: 0, SecurityDescriptor: null(), SecurityQualityOfService: null() };
    let (mut h, mut io): (HANDLE, IO_STATUS_BLOCK) = (null_mut(), std::mem::zeroed());
    let s = NtCreateFile(&mut h, access | SYNCHRONIZE | FILE_READ_ATTRIBUTES, &o, &mut io, null(), 0, share, how, FILE_OPEN_REPARSE_POINT | FILE_SYNCHRONOUS_IO_NONALERT | FILE_OPEN_FOR_BACKUP_INTENT | more, null(), 0);
    if s < 0 { return Err(Why::nt(s)); }
    Ok(Handle::new(h))
} }
pub fn child(dir: &Handle, name: &str) -> Res<Handle> { within(dir, &name.encode_utf16().collect::<Vec<_>>(), DELETE, FILE_OPEN, 0) }
pub fn child_dir(dir: &Handle, name: &str) -> Res<Handle> { let h = within(dir, &name.encode_utf16().collect::<Vec<_>>(), DELETE | LOOK, FILE_OPEN, FILE_DIRECTORY_FILE)?; let (a, t) = kind(&h)?; if is_link(a, t) { Err(Why::Link) } else { Ok(h) } }
/// A new folder. Fails if something of that name is there.
pub fn new_dir(dir: &Handle, name: &str) -> Res<Handle> { within(dir, &name.encode_utf16().collect::<Vec<_>>(), DELETE | LOOK, FILE_CREATE, FILE_DIRECTORY_FILE) }

/// Gives an open thing a new place on the same drive. Never replaces anything.
pub fn put(h: &Handle, dir: &Handle, name: &str) -> Res<()> { unsafe {
    let n: Vec<u16> = name.encode_utf16().collect();
    // Room for FILE_RENAME_INFORMATION and the name behind it, on a border of 8.
    let mut b = vec![0u64; (20 + n.len() * 2 + 2).div_ceil(8).max(3)];
    let p = b.as_mut_ptr() as *mut u8;
    *(p.add(8) as *mut isize) = dir.get() as isize;
    *(p.add(16) as *mut u32) = n.len() as u32 * 2;
    std::ptr::copy_nonoverlapping(n.as_ptr() as *const u8, p.add(20), n.len() * 2);
    let mut io: IO_STATUS_BLOCK = std::mem::zeroed();
    let s = NtSetInformationFile(h.get(), &mut io, p as *const c_void, (b.len() * 8) as u32, 10);
    if s < 0 { Err(Why::nt(s)) } else { Ok(()) }
} }
/// Deletes the open thing itself. A folder has to be empty.
pub fn erase(h: &Handle) -> Res<()> { unsafe {
    let i = FILE_DISPOSITION_INFO_EX { Flags: FILE_DISPOSITION_FLAG_DELETE | FILE_DISPOSITION_FLAG_POSIX_SEMANTICS | FILE_DISPOSITION_FLAG_IGNORE_READONLY_ATTRIBUTE };
    let ok = SetFileInformationByHandle(h.get(), FileDispositionInfoEx, &i as *const _ as *const c_void, 4) != 0;
    // Sticks with FAT or exFAT, and many a network drive, only know the old way.
    let ok = ok || matches!(GetLastError(), ERROR_INVALID_FUNCTION | ERROR_NOT_SUPPORTED | ERROR_INVALID_PARAMETER) && { let i = FILE_DISPOSITION_INFO { DeleteFile: true as _ }; let go = || SetFileInformationByHandle(h.get(), FileDispositionInfo, &i as *const _ as *const c_void, size_of::<FILE_DISPOSITION_INFO>() as u32) != 0;
        // And that way minds the mark "read-only".
        go() || GetLastError() == ERROR_ACCESS_DENIED && kind(h).is_ok_and(|k| k.0 & FILE_ATTRIBUTE_READONLY != 0 && real(h).is_ok_and(|p| SetFileAttributesW(long(&p).as_ptr(), k.0 & !FILE_ATTRIBUTE_READONLY) != 0)) && go() };
    let r = if ok { Ok(()) } else { Err(Why::last()) };
    h.close();
    r
} }

pub struct Entry<'a> { pub name: &'a [u16], pub size: u64, /** What it takes up on the drive. */ pub disk: u64, pub time: i64, /** Made, and opened last. */ pub made: i64, pub seen: i64, pub attr: u32, pub tag: u32, /** The file's own number on its drive, if it was asked for. */ pub id: u64 }
/// Only for tests: a folder with this at the end of its name can't be read, or only its first part.
#[cfg(test)]
pub fn broken(h: &Handle, first: bool) -> bool { real(h).is_ok_and(|p| p.ends_with("(torn)") && first || p.ends_with("(half torn)") && !first) }
#[cfg(not(test))]
pub fn broken(_: &Handle, _: bool) -> bool { false }
/// What is in an open folder.
pub fn list(h: &Handle, mut each: impl FnMut(Entry)) -> Res<()> { unsafe {
    let mut b = vec![0u64; 8192];
    let mut what = FileFullDirectoryRestartInfo;
    loop {
        if broken(h, what == FileFullDirectoryRestartInfo) { return Err(Why::Torn(1392)); }
        if GetFileInformationByHandleEx(h.get(), what, b.as_mut_ptr() as *mut c_void, 65536) == 0 { return match GetLastError() { ERROR_NO_MORE_FILES => Ok(()), ERROR_FILE_NOT_FOUND if what == FileFullDirectoryRestartInfo => Ok(()), c => Err(Why::of(c)) }; }
        what = FileFullDirectoryInfo;
        let mut p = b.as_ptr() as *const u8;
        loop {
            let i = &*(p as *const FILE_FULL_DIR_INFO);
            let name = std::slice::from_raw_parts(p.add(std::mem::offset_of!(FILE_FULL_DIR_INFO, FileName)) as *const u16, i.FileNameLength as usize / 2);
            if name != [46] && name != [46, 46] { each(Entry { name, size: i.EndOfFile as u64, disk: i.AllocationSize as u64, time: i.LastWriteTime, made: i.CreationTime, seen: i.LastAccessTime, attr: i.FileAttributes, tag: if i.FileAttributes & FILE_ATTRIBUTE_REPARSE_POINT != 0 { i.EaSize } else { 0 }, id: 0 }); }
            if i.NextEntryOffset == 0 { break; }
            p = p.add(i.NextEntryOffset as usize);
        }
    }
} }
/// The same with the number of each file, for drives with NTFS.
pub fn list_known(h: &Handle, mut each: impl FnMut(Entry)) -> Res<()> { unsafe {
    let mut b = vec![0u64; 8192]; let mut what = FileIdExtdDirectoryRestartInfo;
    loop {
        if broken(h, what == FileIdExtdDirectoryRestartInfo) { return Err(Why::Torn(1392)); }
        if GetFileInformationByHandleEx(h.get(), what, b.as_mut_ptr() as *mut c_void, 65536) == 0 { return match GetLastError() { ERROR_NO_MORE_FILES => Ok(()), ERROR_FILE_NOT_FOUND if what == FileIdExtdDirectoryRestartInfo => Ok(()), c => Err(Why::of(c)) }; }
        what = FileIdExtdDirectoryInfo; let mut p = b.as_ptr() as *const u8;
        loop {
            let i = &*(p as *const FILE_ID_EXTD_DIR_INFO); let name = std::slice::from_raw_parts(p.add(std::mem::offset_of!(FILE_ID_EXTD_DIR_INFO, FileName)) as *const u16, i.FileNameLength as usize / 2);
            if name != [46] && name != [46, 46] { each(Entry { name, size: i.EndOfFile as u64, disk: i.AllocationSize as u64, time: i.LastWriteTime, made: i.CreationTime, seen: i.LastAccessTime, attr: i.FileAttributes, tag: if i.FileAttributes & FILE_ATTRIBUTE_REPARSE_POINT != 0 { i.ReparsePointTag } else { 0 }, id: u64::from_le_bytes(i.FileId.Identifier[..8].try_into().unwrap()) }); }
            if i.NextEntryOffset == 0 { break; } p = p.add(i.NextEntryOffset as usize);
        }
    }
} }

/// How far something is, for the window to show while it runs.
#[derive(Default)]
pub struct Tally { pub files: AtomicU64, pub bytes: AtomicU64, /** What those take up on the drive, if it was only counted. */ pub disk: AtomicU64, pub folders: AtomicU64, pub links: AtomicU64, pub failed: AtomicU64, pub stop: AtomicBool }
impl Tally {
    pub fn stopped(&self) -> bool { self.stop.load(Relaxed) }
    fn add(&self, a: u32, t: u32, size: u64) { if is_link(a, t) { self.links.fetch_add(1, Relaxed); } else if a & DIR != 0 { self.folders.fetch_add(1, Relaxed); } else { self.files.fetch_add(1, Relaxed); self.bytes.fetch_add(size, Relaxed); } }
}

/// A folder on the way. It counts what is still in it: whoever takes out the last thing removes the folder, and so on upwards.
struct Dir { h: Handle, /** Its number and what its list takes up, if that is asked for. */ lists: (u64, u64), up: Option<Arc<Dir>>, left: AtomicUsize, /** Something in it stayed. */ kept: AtomicBool }
enum Job { Look(Arc<Dir>, Vec<u16>), Files(Arc<Dir>, Vec<(Vec<u16>, u64, u32, u32)>) }

/// Pictures, documents and the like. Virus scanners look at each of them before it may go, one after the other, however many hands there are.
/// So they get a line of their own, and nothing else waits behind them. This only says what goes first: a wrong guess does no harm.
fn watched(name: &[u16]) -> bool {
    let Some(i) = name.iter().rposition(|c| *c == b'.' as u16) else { return false }; let e = &name[i + 1..]; if e.is_empty() || e.len() > 5 { return false; }
    let mut b = [0u8; 5]; for (b, c) in b.iter_mut().zip(e) { if *c > 127 { return false; } *b = (*c as u8).to_ascii_lowercase(); }
    matches!(&b[..e.len()], b"png" | b"jpg" | b"jpeg" | b"gif" | b"bmp" | b"tif" | b"tiff" | b"heic" | b"psd" | b"ai" | b"svg" | b"raw" | b"txt" | b"rtf" | b"pdf" | b"doc" | b"docx" | b"docm" | b"dot" | b"dotx" | b"xls" | b"xlsx" | b"xlsm" | b"csv" | b"ppt" | b"pptx" | b"odt" | b"ods" | b"odp" | b"zip" | b"rar" | b"7z" | b"mp3" | b"wav" | b"mp4" | b"mov" | b"avi" | b"xml" | b"html" | b"htm" | b"css" | b"js" | b"py" | b"cpp" | b"c" | b"h" | b"bin" | b"db")
}
/// Files that have to wait for a scanner, the largest first.
struct Slow { most: u64, d: Arc<Dir>, v: Vec<(Vec<u16>, u64, u32, u32)> }
impl PartialEq for Slow { fn eq(&self, o: &Slow) -> bool { self.most == o.most } }
impl Eq for Slow {}
impl PartialOrd for Slow { fn partial_cmp(&self, o: &Slow) -> Option<std::cmp::Ordering> { Some(self.cmp(o)) } }
impl Ord for Slow { fn cmp(&self, o: &Slow) -> std::cmp::Ordering { self.most.cmp(&o.most) } }
/// Every one that waits keeps its folder open, so there is a limit to how many may.
const WAITING: usize = 50_000;

/// Goes through everything in `top` with many threads at once, and deletes it if `delete`. `top` itself goes last. Links are deleted and never followed.
/// With a gauge it also finds out how much space that gives back; without `delete` it then only looks, and adds nothing to the tally.
pub(crate) fn through(top: Handle, threads: usize, t: &Tally, delete: bool, g: Option<&Gauge>, o: Option<&Once>) {
    let weigh = if delete { None } else { g }; let size = |h: &Handle| g.map_or((0, 0), |g| g.lists(h)); let lost = || if let Some(g) = weigh { g.missed(); } else { t.failed.fetch_add(1, Relaxed); };
    let q = Mutex::new(Vec::<Job>::new()); let later = Mutex::new(BinaryHeap::<Slow>::new());
    let open = AtomicUsize::new(1);
    let less = |d: Arc<Dir>, n: usize| {
        let (mut d, mut n) = (d, n);
        while d.left.fetch_sub(n, AcqRel) == n {
            let mut kept = d.kept.load(Acquire);
            if delete && !kept && !t.stopped() { if erase(&d.h).is_err() { t.failed.fetch_add(1, Relaxed); kept = true; } else if d.up.is_some() { t.folders.fetch_add(1, Relaxed); if let Some(g) = g { g.dir(d.lists, true); } } }
            d.h.close();
            let Some(u) = d.up.clone() else { break };
            if kept { u.kept.store(true, Release); }
            (d, n) = (u, 1);
        }
    };
    let look = |d: Arc<Dir>| {
        let (mut jobs, mut files) = (vec![], vec![]);
        let r = list(&d.h, |e| if e.attr & DIR != 0 && !is_link(e.attr, e.tag) { jobs.push(Job::Look(d.clone(), e.name.to_vec())); } else if delete || weigh.is_some() { files.push((e.name.to_vec(), e.size, e.attr, e.tag)); } else { let (size, disk) = o.filter(|_| !is_link(e.attr, e.tag)).map_or((e.size, 0), |o| o.size(&d.h, e.name, e.size)); t.disk.fetch_add(disk, Relaxed); t.add(e.attr, e.tag, size); });
        if r.is_err() { lost(); d.kept.store(true, Release); }
        d.left.fetch_add(jobs.len() + files.len(), AcqRel);
        let mut slow: Vec<_> = if delete && later.lock().unwrap().len() < WAITING { let (s, f) = files.into_iter().partition(|f| watched(&f.0)); files = f; s } else { vec![] };
        slow.sort_unstable_by_key(|f| f.1); let mut wait = vec![]; while !slow.is_empty() { let v = slow.split_off(slow.len().saturating_sub(4)); wait.push(Slow { most: v.last().map_or(0, |f| f.1), d: d.clone(), v }); }
        while !files.is_empty() { let rest = files.split_off(files.len().min(64)); jobs.push(Job::Files(d.clone(), std::mem::replace(&mut files, rest))); }
        open.fetch_add(jobs.len() + wait.len(), AcqRel);
        q.lock().unwrap().extend(jobs); if !wait.is_empty() { later.lock().unwrap().extend(wait); }
        less(d, 1);
    };
    look(Arc::new(Dir { h: top, lists: (0, 0), up: None, left: AtomicUsize::new(1), kept: AtomicBool::new(false) }));
    open.fetch_sub(1, AcqRel);
    let (q, later, open, look, less, size, lost) = (&q, &later, &open, &look, &less, &size, &lost);
    thread::scope(|s| for hand in 0..threads { s.spawn(move || { let mut idle = 0;
        while open.load(Acquire) > 0 && !t.stopped() {
            // Two hands look after those that wait. The others only when nothing else is left.
            let one = || q.lock().unwrap().pop(); let two = || later.lock().unwrap().pop().map(|s| Job::Files(s.d, s.v));
            let Some(j) = (if hand < 2 { two().or_else(one) } else { one().or_else(|| if idle > 20 { two() } else { None }) }) else { idle += 1; thread::sleep(Duration::from_micros(200)); continue }; idle = 0;
            match j {
                Job::Look(up, name) => match within(&up.h, &name, if delete { DELETE | LOOK } else { LOOK }, FILE_OPEN, FILE_DIRECTORY_FILE).and_then(|h| { let (a, g) = kind(&h)?; if is_link(a, g) { Err(Why::Link) } else { Ok(h) } }) {
                    Ok(h) => { let lists = size(&h); if let Some(g) = weigh { g.dir(lists, false); } else if !delete { t.folders.fetch_add(1, Relaxed); } look(Arc::new(Dir { h, lists, up: Some(up), left: AtomicUsize::new(1), kept: AtomicBool::new(false) })); }
                    Err(_) => { lost(); up.kept.store(true, Release); less(up, 1); }
                },
                Job::Files(d, v) => { let n = v.len(); for (name, size, a, k) in v {
                    if t.stopped() { d.kept.store(true, Release); break; }
                    if let Some(w) = weigh { match within(&d.h, &name, 0, FILE_OPEN, 0) { Ok(h) => w.look(&h, a, k), Err(_) => w.missed() } continue; }
                    if let Ok(size) = within(&d.h, &name, DELETE, FILE_OPEN, 0).and_then(|h| match g { Some(g) => g.erase(&h, a, k, size), None => erase(&h).map(|_| size) }) { t.add(a, k, size); } else { t.failed.fetch_add(1, Relaxed); d.kept.store(true, Release); }
                } less(d, n); }
            }
            open.fetch_sub(1, AcqRel);
        }
    }); });
}
/// Work behind the scenes gives way to whatever the person does.
pub fn calm() { use windows_sys::Win32::System::Threading::*; unsafe { SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_BELOW_NORMAL); } }
/// A file that may leave: what it was when its copy was looked at, and that copy, if both have to be read once more.
#[derive(Clone)]
pub struct Sure { pub size: u64, pub time: u64, pub copy: Option<std::path::PathBuf> }
/// What may leave, by its way inside its folder. None is a folder.
pub type Known = std::collections::HashMap<String, Option<Sure>>;
/// Deletes one file for good if it is still the one that is meant. While it is looked at nobody can write to it, and the same handle deletes it.
pub fn shed_file(dir: &Handle, name: &[u16], is: &Sure, t: &Tally, hold: &dyn Fn()) -> Res<()> {
    let h = within_as(dir, name, DELETE | if is.copy.is_some() { FILE_READ_DATA } else { 0 }, FILE_SHARE_READ | FILE_SHARE_DELETE, FILE_OPEN, 0)?; let mut b: BY_HANDLE_FILE_INFORMATION = unsafe { std::mem::zeroed() }; if unsafe { GetFileInformationByHandle(h.get(), &mut b) } == 0 { return Err(Why::last()); }
    let two = |a: u32, b: u32| (a as u64) << 32 | b as u64; if b.dwFileAttributes & (DIR | FILE_ATTRIBUTE_REPARSE_POINT) != 0 || (two(b.nFileSizeHigh, b.nFileSizeLow), two(b.ftLastWriteTime.dwHighDateTime, b.ftLastWriteTime.dwLowDateTime)) != (is.size, is.time) { return Err(Why::Changed); }
    if let Some(c) = &is.copy { alike(&h, c, t, hold)?; } erase(&h)?; t.files.fetch_add(1, Relaxed); t.bytes.fetch_add(is.size, Relaxed); Ok(())
}
/// Whether an open file has the same content as its copy, byte by byte. Can be paused and stopped at any point.
fn alike(h: &Handle, copy: &std::path::Path, t: &Tally, hold: &dyn Fn()) -> Res<()> {
    use std::{io::Read, os::windows::io::FromRawHandle}; let no = |e: std::io::Error| Why::of(e.raw_os_error().unwrap_or(0) as u32);
    // Only borrowed: the handle stays with whoever opened it.
    let mut a = std::mem::ManuallyDrop::new(unsafe { std::fs::File::from_raw_handle(h.get() as _) }); let mut b = std::fs::File::open(copy).map_err(|e| match no(e) { Why::NotThere => Why::Changed, w => w })?; let (mut x, mut y) = (vec![0u8; 1 << 20], vec![0u8; 1 << 20]);
    loop { hold(); if t.stopped() { return Err(Why::Stopped); } let n = a.read(&mut x).map_err(no)?; if n == 0 { return if b.read(&mut y[..1]).map_err(no)? == 0 { Ok(()) } else { Err(Why::Changed) }; } if b.read_exact(&mut y[..n]).is_err() || x[..n] != y[..n] { return Err(Why::Changed); } }
}
/// Deletes for good what is known in a folder, and the folder itself once it is empty. Whatever else is in there stays, with every folder around it. `hold` waits as long as somebody paused it.
pub fn shed(up: &Handle, name: &[u16], at: &str, known: &Known, t: &Tally, hold: &dyn Fn()) -> Res<()> {
    let start = std::time::Instant::now(); let mut begun = false;
    loop { match within(up, name, DELETE | LOOK, FILE_OPEN, FILE_DIRECTORY_FILE).and_then(|h| { let (a, g) = kind(&h)?; if is_link(a, g) { Err(Why::Link) } else { Ok(h) } }) {
        Err(Why::NotThere) if begun => return Ok(()), Err(w) => if !patient(w, start, t) { return Err(w); },
        // On a stick a file goes only when the last one who looks at it lets go, and so long its folder isn't empty. What a file in it had to wait for has been waited for already.
        Ok(h) => { begun = true; match shed_in(h, at, known, t, hold) { Err(w @ Why::Other(ERROR_DIR_NOT_EMPTY)) => if !patient(w, start, t) { return Err(Why::InUse); }, r => return r } } } }
}
fn shed_in(top: Handle, at: &str, known: &Known, t: &Tally, hold: &dyn Fn()) -> Res<()> {
    // What is new or different counts most: whoever hears about it has to know that it isn't in the copy.
    let mut kept: Option<Why> = None; let mut keep = |w: Why| if kept.is_none() || w == Why::Changed { kept = Some(w); };
    let (mut dirs, mut files) = (vec![], vec![]); list(&top, |e| if is_link(e.attr, e.tag) { keep(Why::Changed); } else if e.attr & DIR != 0 { dirs.push(e.name.to_vec()); } else { files.push(e.name.to_vec()); })?;
    let way = |n: &[u16]| { let n = String::from_utf16(n).ok()?; Some(if at.is_empty() { n } else { format!(r"{at}\{n}") }) };
    for n in files { hold(); if t.stopped() { return Err(Why::Stopped); } let start = std::time::Instant::now(); let Some(Some(is)) = way(&n).and_then(|w| known.get(&w)) else { keep(Why::Changed); continue };
        while let Err(w) = shed_file(&top, &n, is, t, hold) { match w { Why::NoDrive | Why::Stopped => return Err(w), Why::NotThere => break, w if patient(w, start, t) => {} w => { keep(w); break; } } } }
    for n in dirs { let Some(w) = way(&n).filter(|w| matches!(known.get(w), Some(None))) else { keep(Why::Changed); continue }; match shed(&top, &n, &w, known, t, hold) { Ok(()) | Err(Why::NotThere) => {} Err(w @ (Why::Stopped | Why::NoDrive)) => return Err(w), Err(w) => keep(w) } }
    if let Some(w) = kept { return Err(w); } erase(&top)?; t.folders.fetch_add(1, Relaxed); Ok(())
}
/// Has Windows write down what it still keeps in memory about a file or folder. On NTFS that brings along every name given before it.
pub fn settle(p: &std::path::Path) -> bool { unsafe { let h = CreateFileW(long(&p.to_string_lossy()).as_ptr(), GENERIC_WRITE, SHARE, null(), OPEN_EXISTING, FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT, null_mut()); if h == INVALID_HANDLE_VALUE { return false; } let h = Handle::new(h); FlushFileBuffers(h.get()) != 0 } }
/// A virus scanner or the search may hold something for a moment. But where many files are in use for good, a program running from there for example, waiting for each would take minutes.
pub fn patient(w: Why, start: std::time::Instant, t: &Tally) -> bool { if !matches!(w, Why::Other(ERROR_DIR_NOT_EMPTY) | Why::Denied | Why::InUse) || t.stopped() || t.failed.load(Relaxed) >= 5 { return false; } if start.elapsed().as_secs() < 2 { thread::sleep(Duration::from_millis(100)); return true; } t.failed.fetch_add(1, Relaxed); false }
/// Deletes an open folder with everything in it, for good. Only `bin.rs` calls this, for what lies in our own bin, and on a drive without one for what somebody was asked about.
pub(crate) fn sweep(top: Handle, t: &Tally, g: Option<&Gauge>) { let n = AT_ONCE.load(Relaxed); large_first(&top, n, t, g); through(top, n, t, true, g, None) }
/// Files from this size on go first, the largest at the very beginning: most of the space is free long before the last small file is gone.
const LARGE: u64 = 1 << 20;
fn large_first(top: &Handle, threads: usize, t: &Tally, g: Option<&Gauge>) {
    type Large = (Arc<Handle>, Vec<u16>, u64, u32, u32);
    let (q, found, open) = (Mutex::new(Vec::<(Arc<Handle>, Vec<u16>)>::new()), Mutex::new(Vec::<Large>::new()), AtomicUsize::new(0));
    // Each folder is opened through the one it is in, as everywhere here. Only those with large files stay open.
    let look = |h: Arc<Handle>| { let (mut dirs, mut large) = (vec![], vec![]); let _ = list(&h, |e| if is_link(e.attr, e.tag) {} else if e.attr & DIR != 0 { dirs.push((h.clone(), e.name.to_vec())); } else if e.size >= LARGE && !watched(e.name) { large.push((h.clone(), e.name.to_vec(), e.size, e.attr, e.tag)); }); open.fetch_add(dirs.len(), AcqRel); q.lock().unwrap().extend(dirs); found.lock().unwrap().extend(large); };
    let Ok(own) = again(top) else { return }; look(Arc::new(own));
    thread::scope(|s| for _ in 0..8 { s.spawn(|| while open.load(Acquire) > 0 && !t.stopped() { let Some((up, name)) = q.lock().unwrap().pop() else { thread::sleep(Duration::from_micros(200)); continue }; if let Ok(h) = within(&up, &name, LOOK, FILE_OPEN, FILE_DIRECTORY_FILE) { if kind(&h).is_ok_and(|k| !is_link(k.0, k.1)) { look(Arc::new(h)); } } open.fetch_sub(1, AcqRel); }); });
    let mut v = found.into_inner().unwrap(); v.sort_unstable_by_key(|l| l.2); let v = Mutex::new(v);
    // What doesn't work here is tried once more, and counted, when its folder has its turn.
    thread::scope(|s| for _ in 0..threads { s.spawn(|| while !t.stopped() { let Some((h, name, size, a, k)) = v.lock().unwrap().pop() else { break }; if let Ok(size) = within(&h, &name, DELETE, FILE_OPEN, 0).and_then(|f| match g { Some(g) => g.erase(&f, a, k, size), None => erase(&f).map(|_| size) }) { t.add(a, k, size); } }); });
}
/// The same open folder once more.
pub(crate) fn again(h: &Handle) -> Res<Handle> { unsafe { let me = windows_sys::Win32::System::Threading::GetCurrentProcess(); let mut n: HANDLE = null_mut(); if DuplicateHandle(me, h.get(), me, &mut n, 0, 0, DUPLICATE_SAME_ACCESS) == 0 { return Err(Why::last()); } Ok(Handle::new(n)) } }
/// How many files are deleted at once.
pub static AT_ONCE: AtomicUsize = AtomicUsize::new(16);
/// Counts what is in an open folder. Changes nothing.
pub fn count(top: Handle, t: &Tally, o: &Once) { through(top, 8, t, false, None, Some(o)) }

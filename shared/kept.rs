//! A kept list that is used where it lies: Windows shows the file as if it were memory, and lets go of it again when others need the room.
//! Two programs that look into the same file share it. Nobody can write into it meanwhile; a new list takes its place, see `put`.
use crate::names::Sum;
use std::{fs, io::{self, Write}, ops::Index, os::windows::{fs::OpenOptionsExt, io::AsRawHandle}, path::Path, ptr::null, sync::Arc};
use windows_sys::Win32::{Foundation::*, Storage::FileSystem::{FILE_SHARE_DELETE, FILE_SHARE_READ}, System::Memory::*};

pub struct Map { /** Held open, so that nobody writes into it. */ _f: fs::File, h: isize, len: usize, /** Where it can be read from, */ base: usize, /** and parts of it that may be changed, without the file changing: from, how long, where. */ own: Vec<(usize, usize, usize)>, views: Vec<usize> }
/// Views begin at multiples of this.
const STEP: usize = 65_536;
impl Map {
    pub fn open(p: &Path) -> Option<Map> { unsafe {
        let open = || fs::File::options().read(true).share_mode(FILE_SHARE_READ | FILE_SHARE_DELETE).open(p);
        // Between two moments of `put` there is no file for a blink.
        let f = match open() { Ok(f) => f, Err(e) if e.kind() == io::ErrorKind::NotFound && olds(p).next().is_some() => { std::thread::sleep(std::time::Duration::from_millis(40)); open().ok()? } Err(_) => return None };
        let len = f.metadata().ok()?.len() as usize; if len == 0 { return None; } let h = CreateFileMappingW(f.as_raw_handle(), null(), PAGE_READONLY, 0, 0, null()); if h.is_null() { return None; }
        let mut m = Map { _f: f, h: h as isize, len, base: 0, own: vec![], views: vec![] }; m.base = m.view(0, len, FILE_MAP_READ)?;
        // All of it is looked at once, so it is fetched in large pieces. Only a help: without it the same happens a little slower.
        PrefetchVirtualMemory(windows_sys::Win32::System::Threading::GetCurrentProcess(), 1, &WIN32_MEMORY_RANGE_ENTRY { VirtualAddress: m.base as _, NumberOfBytes: len }, 0); Some(m)
    } }
    fn view(&mut self, from: usize, len: usize, how: FILE_MAP) -> Option<usize> { let g = from / STEP * STEP; let v = unsafe { MapViewOfFile(self.h as HANDLE, how, (g as u64 >> 32) as u32, g as u32, len + from - g) }.Value as usize; if v == 0 { return None; } self.views.push(v); Some(v + from - g) }
    pub fn len(&self) -> usize { self.len }
    pub fn all(&self) -> Option<&[u8]> { Some(unsafe { std::slice::from_raw_parts(self.base as *const u8, self.len) }) }
    /// From now on this part may be changed. Only the pages that are, take memory.
    pub fn own(&mut self, from: usize, len: usize) -> Option<()> { if len > 0 { let v = self.view(from, len, FILE_MAP_COPY)?; self.own.push((from, len, v)); } Some(()) }
}
impl Drop for Map { fn drop(&mut self) { unsafe { for v in &self.views { UnmapViewOfFile(MEMORY_MAPPED_VIEW_ADDRESS { Value: *v as _ }); } CloseHandle(self.h as HANDLE); } } }

/// One fact about many: the first ones lie in the file, those that came since in the memory.
pub struct Col<T: Copy> { at: *mut T, n: usize, own: bool, more: Vec<T>, _keep: Option<Arc<Map>> }
// SAFETY: like a Vec: whoever changes it holds it alone, and `_keep` holds the file as long as `at` is used.
unsafe impl<T: Copy + Send> Send for Col<T> {} unsafe impl<T: Copy + Sync> Sync for Col<T> {}
impl<T: Copy> Default for Col<T> { fn default() -> Self { vec![].into() } }
impl<T: Copy> From<Vec<T>> for Col<T> { fn from(more: Vec<T>) -> Self { Col { at: std::ptr::NonNull::dangling().as_ptr(), n: 0, own: false, more, _keep: None } } }
impl<T: Copy> Col<T> {
    /// `n` of them from this place in the file on. Only for plain numbers: any bytes are one.
    pub fn of(m: &Arc<Map>, from: usize, n: usize) -> Option<Col<T>> {
        let long = n * size_of::<T>(); if n == 0 { return Some(Col::default()); } if from + long > m.len { return None; } let own = m.own.iter().find(|o| from >= o.0 && from + long <= o.0 + o.1); let at = own.map_or(m.base + from, |o| o.2 + from - o.0); if !at.is_multiple_of(align_of::<T>()) { return None; }
        Some(Col { at: at as *mut T, n, own: own.is_some(), more: vec![], _keep: Some(m.clone()) })
    }
    #[inline]
    pub fn len(&self) -> usize { self.n + self.more.len() }
    /// How many of them lie in the file.
    pub fn kept(&self) -> usize { self.n }
    fn old(&self) -> &[T] { unsafe { std::slice::from_raw_parts(self.at, self.n) } }
    pub fn iter(&self) -> impl Iterator<Item = &T> { self.old().iter().chain(&self.more) }
    /// Those from `a` up to `b`. They never lie in both places: what belongs together came together.
    #[inline]
    pub fn part(&self, a: usize, b: usize) -> &[T] { if b <= self.n { &self.old()[a..b] } else { &self.more[a - self.n..b - self.n] } }
    pub fn push(&mut self, x: T) { self.more.push(x); }
    pub fn more(&mut self) -> &mut Vec<T> { &mut self.more }
    pub fn join(&mut self, o: Col<T>) { if o.n == 0 && self.more.is_empty() { self.more = o.more; } else { self.more.extend(o.iter()); } }
    /// Changes one. If it is the same already, nothing is touched, so nothing is copied.
    pub fn set(&mut self, i: usize, x: T) where T: PartialEq { if i >= self.n { self.more[i - self.n] = x; } else if self.old()[i] != x { assert!(self.own); unsafe { self.at.add(i).write(x); } } }
}
impl<T: Copy> Index<usize> for Col<T> { type Output = T; #[inline] fn index(&self, i: usize) -> &T { if i < self.n { unsafe { &*self.at.add(i) } } else { &self.more[i - self.n] } } }

/// Writes a list in parts, with a sum over all of them at the end.
pub struct Out { f: fs::File, b: Vec<u8>, sum: Sum, left: usize }
impl Out {
    pub fn new(p: &Path) -> io::Result<Out> { Ok(Out { f: fs::File::create(p)?, b: Vec::with_capacity(1 << 20 | 4096), sum: Sum::new(), left: 0 }) }
    pub fn begin(&mut self, n: usize) { self.left = n; self.sum.begin(n); }
    #[inline]
    pub fn put(&mut self, b: &[u8]) -> io::Result<()> { self.left = self.left.checked_sub(b.len()).ok_or(io::ErrorKind::InvalidData)?; self.b.extend_from_slice(b); if self.b.len() >= 1 << 20 { self.go()?; } Ok(()) }
    fn go(&mut self) -> io::Result<()> { let w = self.b.len() & !7; self.sum.words(&self.b[..w]); self.f.write_all(&self.b[..w])?; self.b.drain(..w); Ok(()) }
    pub fn end(&mut self) -> io::Result<()> { if self.left != 0 { return Err(io::ErrorKind::InvalidData.into()); } self.go()?; self.sum.rest(&self.b); self.f.write_all(&self.b)?; self.b.clear(); Ok(()) }
    pub fn part(&mut self, b: &[u8]) -> io::Result<()> { self.begin(b.len()); self.put(b)?; self.end() }
    pub fn close(mut self) -> io::Result<()> { let s = self.sum.0; self.f.write_all(&s.to_le_bytes()) }
}

/// Lists that were still in use when a newer one came.
fn olds(p: &Path) -> impl Iterator<Item = std::path::PathBuf> { let own = p.with_extension("old-"); let own = own.file_name().unwrap_or_default().to_string_lossy().to_string(); fs::read_dir(p.parent().unwrap_or(p)).into_iter().flatten().flatten().filter(move |e| e.file_name().to_string_lossy().starts_with(&own)).map(|e| e.path()) }
/// Puts a new list in the place of the old one. One that is in use can't be written over, but it can be called something else; it goes away once nobody uses it any more.
pub fn put(new: &Path, p: &Path) -> io::Result<()> {
    static K: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    let r = fs::rename(new, p).or_else(|_| { let old = p.with_extension(format!("old-{}-{}", std::process::id(), K.fetch_add(1, std::sync::atomic::Ordering::Relaxed))); fs::rename(p, &old)?; fs::rename(new, p).inspect_err(|_| { let _ = fs::rename(&old, p); }) });
    sweep(p); r
}
/// What is still in use stays until the next time.
pub fn sweep(p: &Path) { for o in olds(p) { let _ = fs::remove_file(o); } }

//! Reads a drive's own table of files (the MFT) from front to back, instead of walking through its folders. Only reading.
//! Windows allows that to administrators only, so it runs in a helper of its own (see `helper.rs`), which does nothing else.
use crate::safe::{self, Handle};
use std::{ffi::c_void, ptr::{null, null_mut}, sync::atomic::{AtomicUsize, Ordering::*}, thread};
use windows_sys::Win32::{Foundation::*, Storage::FileSystem::*, System::{Ioctl::*, IO::{DeviceIoControl, OVERLAPPED}}};

/// What is known about one thing in the table. Large entries are spread over several records: then `base` says which one they belong to, and the parts are added up.
#[derive(Default, Debug, PartialEq, Clone)]
pub struct Found { pub rec: u32, pub up: u32, pub size: u64, pub disk: u64, /** The drive's own lists of what is in a folder. */ pub lists: u64, pub dir: bool, pub link: bool, /** Only a part of `rec`. */ pub part: bool, /** More parts follow elsewhere. */ pub more: bool, pub names: u16, pub name: String, /** Its other names, and the folders they are in. */ pub also: Vec<(u32, String)> }
pub const ROOT: u32 = 5;
/// Its list of broken places claims to be as large as the drive.
const BROKEN: u32 = 8;

fn n2(b: &[u8], i: usize) -> Option<u16> { Some(u16::from_le_bytes(b.get(i..i + 2)?.try_into().ok()?)) }
fn n4(b: &[u8], i: usize) -> Option<u32> { Some(u32::from_le_bytes(b.get(i..i + 4)?.try_into().ok()?)) }
fn n8(b: &[u8], i: usize) -> Option<u64> { Some(u64::from_le_bytes(b.get(i..i + 8)?.try_into().ok()?)) }

/// The last two bytes of every 512 are kept elsewhere in the record. Puts them back. False if the record isn't whole.
fn mend(b: &mut [u8]) -> bool {
    let (Some(at), Some(n)) = (n2(b, 4), n2(b, 6)) else { return false }; let (at, n) = (at as usize, n as usize);
    if n < 2 || (n - 1) * 512 > b.len() || at + n * 2 > b.len() { return false; } let mark = [b[at], b[at + 1]];
    for i in 1..n { let end = i * 512 - 2; if b[end..end + 2] != mark { return false; } let (x, y) = (b[at + i * 2], b[at + i * 2 + 1]); b[end] = x; b[end + 1] = y; } true
}
/// Whether a stream has this name.
fn called(a: &[u8], name: &str) -> bool { let at = n2(a, 0x0A).unwrap_or(0) as usize; a.get(at..at + a[9] as usize * 2).is_some_and(|b| b.chunks_exact(2).map(|x| u16::from_le_bytes([x[0], x[1]])).eq(name.encode_utf16())) }
/// Reads one record. `Err` if it is damaged, `Ok(None)` if it isn't in use.
pub fn record(rec: u32, b: &mut [u8]) -> Result<Option<Found>, ()> {
    if b.get(..4) != Some(b"FILE") { return if b.iter().take(4).all(|x| *x == 0) { Ok(None) } else { Err(()) }; }
    let flags = n2(b, 0x16).ok_or(())?; if flags & 1 == 0 { return Ok(None); } if !mend(b) { return Err(()); }
    let base = n8(b, 0x20).ok_or(())? & 0xffff_ffff_ffff; let mut f = Found { rec: if base == 0 { rec } else { base as u32 }, part: base != 0, dir: flags & 2 != 0, ..Default::default() };
    if f.rec == BROKEN { return Ok(None); } let end = (n4(b, 0x18).ok_or(())? as usize).min(b.len()); let mut at = n2(b, 0x14).ok_or(())? as usize; let mut best = 9;
    while at + 8 <= end {
        let kind = n4(b, at).ok_or(())?; if kind == u32::MAX { break; } let len = n4(b, at + 4).ok_or(())? as usize; if len < 0x18 || at + len > end { return Err(()); } let a = &b[at..at + len]; at += len;
        let named = a[9] != 0;
        if a[8] != 0 {
            // Outside the record. Only the first piece of a stream says how large the whole is.
            if n8(a, 0x10).ok_or(())? != 0 { continue; } // How much a pressed one or one with holes really takes stands behind the usual head. In all others a stream's name begins at that very place, so only its marks may decide.
            let took = if n2(a, 0x0C).ok_or(())? & 0x80FF != 0 { n8(a, 0x40) } else { n8(a, 0x28) }.ok_or(())?;
            // What somebody attached to a file is counted apart, as in the folders, which know nothing of it. Only what Windows pressed has its content in such a part.
            if kind == 0x80 && named && !called(a, "WofCompressedData") { f.lists += took; } else if kind == 0x80 { f.disk += took; if !named { f.size = n8(a, 0x30).ok_or(())?; } } else { f.lists += took; }
        } else {
            let (n, from) = (n4(a, 0x10).ok_or(())? as usize, n2(a, 0x14).ok_or(())? as usize); let c = a.get(from..from + n).ok_or(())?;
            match kind {
                0x20 => f.more = true, 0x80 if !named => f.size = n as u64, 0xC0 => f.link = safe::is_link(FILE_ATTRIBUTE_REPARSE_POINT, n4(c, 0).ok_or(())?),
                0x30 => { let (l, sort) = (*c.get(0x40).ok_or(())? as usize, *c.get(0x41).ok_or(())?); if sort == 2 { continue; } f.names = f.names.saturating_add(1); let rank = if sort == 0 { 1 } else { 0 };
                    let up = (n8(c, 0).ok_or(())? & 0xffff_ffff_ffff) as u32; let w: Vec<u16> = c.get(0x42..0x42 + l * 2).ok_or(())?.chunks_exact(2).map(|x| u16::from_le_bytes([x[0], x[1]])).collect(); let name = String::from_utf16_lossy(&w);
                    if rank < best { best = rank; let old = (std::mem::replace(&mut f.up, up), std::mem::replace(&mut f.name, name)); if f.names > 1 { f.also.push(old); } } else { f.also.push((up, name)); } }
                _ => {}
            }
        }
        if kind == 0x20 { f.more = true; }
    }
    Ok(Some(f))
}

fn volume(letter: char, how: u32) -> Result<Handle, u32> { unsafe { let h = CreateFileW(safe::wide(&format!(r"\\.\{letter}:")).as_ptr(), GENERIC_READ, FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE, null(), OPEN_EXISTING, how, null_mut()); if h == INVALID_HANDLE_VALUE { Err(GetLastError()) } else { Ok(Handle::new(h)) } } }
fn ask(h: &Handle, what: u32, give: &[u8], b: &mut [u64]) -> Result<(usize, bool), u32> { unsafe { let mut n = 0; let ok = DeviceIoControl(h.get(), what, if give.is_empty() { null() } else { give.as_ptr() as *const c_void }, give.len() as u32, b.as_mut_ptr() as *mut c_void, b.len() as u32 * 8, &mut n, null_mut()) != 0; let e = GetLastError(); if ok { Ok((n as usize, false)) } else if e == ERROR_MORE_DATA { Ok((n as usize, true)) } else { Err(e) } } }

/// Where the table lies: pieces of (place on the drive, length), in bytes.
fn pieces(letter: char, cluster: u64) -> Result<Vec<(u64, u64)>, u32> {
    let h = unsafe { let h = CreateFileW(safe::wide(&format!(r"\\.\{letter}:\$MFT")).as_ptr(), FILE_READ_ATTRIBUTES | SYNCHRONIZE, FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE, null(), OPEN_EXISTING, 0, null_mut()); if h == INVALID_HANDLE_VALUE { return Err(GetLastError()); } Handle::new(h) };
    let (mut v, mut from) = (vec![], 0u64); let mut b = vec![0u64; 8192];
    loop { let (_, more) = ask(&h, FSCTL_GET_RETRIEVAL_POINTERS, &from.to_le_bytes(), &mut b)?; let n = b[0] as u32 as usize; let mut at = b[1]; if n == 0 || at != from { return Err(ERROR_INVALID_DATA); }
        for i in 0..n { let (next, place) = (b[2 + i * 2], b[3 + i * 2]); if place == u64::MAX || next <= at { return Err(ERROR_INVALID_DATA); } v.push((place * cluster, (next - at) * cluster)); at = next; } from = at; if !more { return Ok(v); } }
}
/// How far it is, and what couldn't be read.
#[derive(Default)]
pub struct Sum { pub records: u64, pub damaged: u64 }
/// Goes through the whole table with many hands at once, and gives each what it found. Every record is read, or it says that it couldn't.
pub fn read(letter: char, hands: usize, give: &(impl Fn(&[Found]) -> bool + Sync)) -> Result<Sum, u32> {
    const CHUNK: u64 = 4 << 20; let h = volume(letter, 0)?; let mut b = [0u64; 32]; ask(&h, FSCTL_GET_NTFS_VOLUME_DATA, &[], &mut b)?; let d = unsafe { &*(b.as_ptr() as *const NTFS_VOLUME_DATA_BUFFER) };
    let (cluster, size, valid) = (d.BytesPerCluster as u64, d.BytesPerFileRecordSegment as u64, d.MftValidDataLength as u64); if size < 512 || size > 65536 || cluster == 0 { return Err(ERROR_INVALID_DATA); }
    let (mut jobs, mut at) = (vec![], 0u64);
    for (place, len) in pieces(letter, cluster)? { if at >= valid { break; } if len % size != 0 { return Err(ERROR_NOT_SUPPORTED); } let len = len.min(valid - at); let mut i = 0; while i < len { let n = CHUNK.min(len - i); jobs.push((place + i, n, at + i)); i += n; } at += len; }
    // The whole table or nothing: half of it would look like an answer.
    if at < valid { return Err(ERROR_INVALID_DATA); }
    let (next, bad, wrong) = (AtomicUsize::new(0), AtomicUsize::new(0), AtomicUsize::new(0)); let jobs = &jobs;
    thread::scope(|s| for _ in 0..hands { s.spawn(|| {
        let v = match volume(letter, FILE_FLAG_NO_BUFFERING) { Ok(v) => v, Err(e) => { wrong.store(e as usize, Relaxed); return; } }; let layout = std::alloc::Layout::from_size_align(CHUNK as usize, 4096).unwrap(); let p = unsafe { std::alloc::alloc_zeroed(layout) }; if p.is_null() { wrong.store(ERROR_NOT_ENOUGH_MEMORY as usize, Relaxed); return; } let b = unsafe { std::slice::from_raw_parts_mut(p, CHUNK as usize) };
        while wrong.load(Relaxed) == 0 { let Some(&(place, n, first)) = jobs.get(next.fetch_add(1, Relaxed)) else { break };
            let mut o: OVERLAPPED = unsafe { std::mem::zeroed() }; o.Anonymous.Anonymous.Offset = place as u32; o.Anonymous.Anonymous.OffsetHigh = (place >> 32) as u32; let ask = n.next_multiple_of(4096) as u32; let mut got = 0; if unsafe { ReadFile(v.get(), b.as_mut_ptr(), ask, &mut got, &mut o) } == 0 || (got as u64) < n { wrong.store(unsafe { GetLastError() }.max(1) as usize, Relaxed); break; }
            let mut out = Vec::with_capacity(4096); for (i, r) in b[..n as usize].chunks_exact_mut(size as usize).enumerate() { match record((first / size) as u32 + i as u32, r) { Ok(Some(f)) => out.push(f), Ok(None) => {} Err(()) => { bad.fetch_add(1, Relaxed); } } }
            if !give(&out) { wrong.store(ERROR_CANCELLED as usize, Relaxed); }
        }
        unsafe { std::alloc::dealloc(p, layout) };
    }); });
    match wrong.load(Relaxed) { 0 => Ok(Sum { records: valid / size, damaged: bad.load(Relaxed) as u64 }), e => Err(e as u32) }
}

#[cfg(test)]
pub mod tests {
    use super::*;
    /// Makes a record as NTFS writes it.
    pub fn made(flags: u16, base: u64, attrs: &[Vec<u8>]) -> Vec<u8> {
        let mut b = vec![0u8; 1024]; b[..4].copy_from_slice(b"FILE"); b[4] = 0x30; b[6] = 3; b[0x14] = 0x38; b[0x16..0x18].copy_from_slice(&flags.to_le_bytes()); b[0x20..0x28].copy_from_slice(&base.to_le_bytes()); let mut at = 0x38; for a in attrs { b[at..at + a.len()].copy_from_slice(a); at += a.len(); } b[at..at + 4].fill(0xff); b[0x18..0x1c].copy_from_slice(&(at as u32 + 8).to_le_bytes());
        b[0x30] = 7; for i in 1..3 { let e = i * 512 - 2; let (x, y) = (b[e], b[e + 1]); b[0x30 + i * 2] = x; b[0x31 + i * 2] = y; b[e] = 7; b[e + 1] = 0; } b
    }
    pub fn inside(kind: u32, named: bool, c: &[u8]) -> Vec<u8> { let len = (0x18 + c.len()).next_multiple_of(8); let mut a = vec![0u8; len]; a[..4].copy_from_slice(&kind.to_le_bytes()); a[4..8].copy_from_slice(&(len as u32).to_le_bytes()); a[9] = named as u8; a[0x10..0x14].copy_from_slice(&(c.len() as u32).to_le_bytes()); a[0x14] = 0x18; a[0x18..0x18 + c.len()].copy_from_slice(c); a }
    pub fn outside(kind: u32, named: bool, first: u64, took: u64, real: u64, sparse: Option<u64>) -> Vec<u8> { stream(kind, if named { "second one" } else { "" }, first, took, real, sparse) }
    pub fn stream(kind: u32, name: &str, first: u64, took: u64, real: u64, sparse: Option<u64>) -> Vec<u8> { let h = if sparse.is_some() { 0x48 } else { 0x40 }; let w: Vec<u8> = name.encode_utf16().flat_map(|c| c.to_le_bytes()).collect(); let runs = (h + w.len()).next_multiple_of(8); let mut a = vec![0u8; runs + 8]; a[h..h + w.len()].copy_from_slice(&w); a[0x0A] = h as u8; if sparse.is_some() { a[0x0D] = 0x80; } a[..4].copy_from_slice(&kind.to_le_bytes()); let n = a.len() as u32; a[4..8].copy_from_slice(&n.to_le_bytes()); a[8] = 1; a[9] = (w.len() / 2) as u8; a[0x10..0x18].copy_from_slice(&first.to_le_bytes()); a[0x20] = runs as u8; a[0x28..0x30].copy_from_slice(&took.to_le_bytes()); a[0x30..0x38].copy_from_slice(&real.to_le_bytes()); if let Some(s) = sparse { a[0x40..0x48].copy_from_slice(&s.to_le_bytes()); } a }
    pub fn name(up: u64, sort: u8, n: &str) -> Vec<u8> { let w: Vec<u8> = n.encode_utf16().flat_map(|c| c.to_le_bytes()).collect(); let mut c = vec![0u8; 0x42]; c[..8].copy_from_slice(&(up | 3 << 48).to_le_bytes()); c[0x40] = (w.len() / 2) as u8; c[0x41] = sort; c.extend(w); inside(0x30, false, &c) }
    #[test]
    fn records_are_read_right() {
        let r = |mut b: Vec<u8>| record(77, &mut b);
        // A file with a short name, two real ones and a second stream; each counted once.
        let f = r(made(1, 0, &[name(40, 2, "HARBOU~1.PNG"), name(40, 1, "Harbour 写真.png"), name(41, 0, "again.png"), outside(0x80, false, 0, 8192, 5000, None), outside(0x80, true, 0, 4096, 10, None)])).unwrap().unwrap(); assert_eq!(f, Found { rec: 77, up: 40, size: 5000, disk: 8192, lists: 4096, names: 2, name: "Harbour 写真.png".into(), also: vec![(41, "again.png".into())], ..Default::default() });
        // Sparse: what it takes up, not what it claims. A later piece says nothing about the size.
        let f = r(made(1, 0, &[name(5, 1, "disk.vhdx"), outside(0x80, false, 0, 1 << 40, 1 << 40, Some(65536)), outside(0x80, false, 900, 7, 7, None)])).unwrap().unwrap(); assert_eq!((f.size, f.disk), (1 << 40, 65536));
        // Windows' own pressing ("CompactOS"): the file itself is one hole, its content lies in a named stream. On a drive with programs that is every second file.
        let f = r(made(1, 0, &[name(5, 1, "tool.exe"), outside(0x80, false, 0, 1 << 20, 1_000_000, Some(0)), stream(0x80, "WofCompressedData", 0, 409_600, 408_000, None)])).unwrap().unwrap(); assert_eq!((f.size, f.disk), (1_000_000, 409_600));
        // Small ones lie in the table itself. A folder, a link, and a part of something else.
        let f = r(made(1, 0, &[name(5, 3, "a.txt"), inside(0x80, false, b"words")])).unwrap().unwrap(); assert_eq!((f.size, f.disk, f.up), (5, 0, 5)); let f = r(made(3, 0, &[name(5, 1, "Maps"), outside(0xA0, true, 0, 4096, 4096, None)])).unwrap().unwrap(); assert!(f.dir && f.lists == 4096 && f.disk == 0);
        let f = r(made(3, 0, &[name(5, 1, "way"), inside(0xC0, false, &0xA000_0003u32.to_le_bytes())])).unwrap().unwrap(); assert!(f.link); let f = r(made(1, 60 | 2 << 48, &[outside(0x80, false, 0, 4096, 4000, None)])).unwrap().unwrap(); assert!(f.part && f.rec == 60 && f.size == 4000); assert!(r(made(1, 0, &[inside(0x20, false, &[0; 32]), name(5, 1, "x")])).unwrap().unwrap().more);
        // Not in use, torn, cut off, nonsense.
        assert_eq!(r(made(0, 0, &[name(5, 1, "gone")])), Ok(None)); assert_eq!(r(vec![0; 1024]), Ok(None)); let mut b = made(1, 0, &[name(5, 1, "torn")]); b[510] = 9; assert_eq!(r(b), Err(())); let mut b = made(1, 0, &[name(5, 1, "long")]); b[0x3c] = 0xff; b[0x3d] = 0xff; assert_eq!(r(b), Err(()));
        let mut x = 0x2545_f491_4f6c_dd1du64; for _ in 0..20_000 { let mut b = made(1, 0, &[name(40, 1, "Harbour.png"), outside(0x80, false, 0, 8192, 5000, Some(9)), inside(0x80, true, b"abc")]); for _ in 0..4 { x ^= x << 13; x ^= x >> 7; x ^= x << 17; let i = (x % 400) as usize; if i >= 4 { b[i] = (x >> 32) as u8; } } let _ = record(1, &mut b); }
    }
}

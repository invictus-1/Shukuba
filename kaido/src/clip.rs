//! Files on Windows' clipboard, so that things can be copied here and pasted in another program, and the other way round.
use crate::safe::wide;
use std::sync::atomic::{AtomicU32, Ordering::*};
use windows_sys::Win32::{Foundation::HWND, System::{DataExchange::*, Memory::*}};

const FILES: u32 = 15;
/// The state of the clipboard after Kaidō wrote to it. Any other number: somebody else did.
static OURS: AtomicU32 = AtomicU32::new(0);
fn effect() -> u32 { unsafe { RegisterClipboardFormatW(wide("Preferred DropEffect").as_ptr()) } }

/// The list as Windows wants it: where it begins, a point, two switches, then every path, and an empty one.
pub fn pack(v: &[String]) -> Vec<u8> { let mut b = vec![]; for n in [20u32, 0, 0, 0, 1] { b.extend(n.to_le_bytes()); } for p in v { b.extend(p.encode_utf16().chain([0]).flat_map(u16::to_le_bytes)); } b.extend([0, 0]); b }
pub fn unpack(b: &[u8]) -> Vec<String> {
    let n = |i: usize| b.get(i..i + 4).map_or(0, |x| u32::from_le_bytes(x.try_into().unwrap())); let at = n(0) as usize; if at < 20 || at >= b.len() || n(16) == 0 { return vec![]; }
    let w: Vec<u16> = b[at..].chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect(); w.split(|c| *c == 0).take_while(|s| !s.is_empty()).map(String::from_utf16_lossy).collect()
}
unsafe fn write(f: u32, b: &[u8]) -> bool { unsafe { let g = GlobalAlloc(GMEM_MOVEABLE, b.len()); if g.is_null() { return false; } let p = GlobalLock(g) as *mut u8; if p.is_null() { return false; } std::ptr::copy_nonoverlapping(b.as_ptr(), p, b.len()); GlobalUnlock(g); !SetClipboardData(f, g).is_null() } }
unsafe fn read(f: u32) -> Option<Vec<u8>> { unsafe { let g = GetClipboardData(f); if g.is_null() { return None; } let p = GlobalLock(g) as *const u8; if p.is_null() { return None; } let v = std::slice::from_raw_parts(p, GlobalSize(g)).to_vec(); GlobalUnlock(g); Some(v) } }
unsafe fn open(h: HWND) -> bool { unsafe { for _ in 0..5 { if OpenClipboard(h) != 0 { return true; } std::thread::sleep(std::time::Duration::from_millis(8)); } false } }

pub fn put(h: HWND, v: &[String], copy: bool) -> bool { unsafe { if !open(h) { return false; } EmptyClipboard(); let ok = write(FILES, &pack(v)) && write(effect(), &(if copy { 5u32 } else { 2 }).to_le_bytes()); CloseClipboard(); OURS.store(GetClipboardSequenceNumber(), Release); ok } }
/// What another program put there: the paths, and whether they are to be copied, if it says so. None if it was Kaidō, or if there are no files.
pub fn theirs(h: HWND) -> Option<(Vec<String>, Option<bool>)> { unsafe { if ours() || IsClipboardFormatAvailable(FILES) == 0 || !open(h) { return None; } let (a, b) = (read(FILES), read(effect())); CloseClipboard(); let v = unpack(&a?); let e = b.and_then(|b| b.get(..4).map(|x| u32::from_le_bytes(x.try_into().unwrap()))); (!v.is_empty()).then_some((v, e.map(|e| e & 1 != 0 || e & 2 == 0))) } }
pub fn ours() -> bool { unsafe { GetClipboardSequenceNumber() == OURS.load(Acquire) } }
/// After a move: what was there isn't there any more.
pub fn clear(h: HWND) { unsafe { if open(h) { EmptyClipboard(); CloseClipboard(); OURS.store(GetClipboardSequenceNumber(), Release); } } }
pub fn listen(h: HWND) { unsafe { AddClipboardFormatListener(h); } }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn there_and_back() { let v = vec![r"C:\a b\ü.txt".to_string(), r"D:\街道".into()]; assert_eq!(unpack(&pack(&v)), v); for b in [vec![], vec![0; 19], vec![255; 40], pack(&[])] { assert!(unpack(&b).is_empty()); } let mut b = pack(&v); b.truncate(b.len() - 9); assert_eq!(unpack(&b).len(), 2); }
}

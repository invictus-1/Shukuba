//! The helper that reads a drive's own table. Windows asks before it starts, because only an administrator may do that.
//! It is this same program, started with `--read-drives`. It knows one thing only: it is given a drive letter and answers with names and sizes.
//! It never writes to a drive, opens no file, and ends as soon as Kaidō does.
use crate::{ntfs::{self, Found}, safe::{self, Handle}};
use std::{ptr::{null, null_mut}, sync::Mutex};
use windows_sys::Win32::{Foundation::*, Security::{Authorization::*, *}, Storage::FileSystem::*, System::{IO::*, Pipes::*, Threading::*}, UI::Shell::*};

const MOST: usize = 64 << 20;
/// Why it didn't work. `No`: the person said no.
#[derive(Debug, PartialEq, Clone, Copy)]
pub enum Not { No, Code(u32) }
struct Line { pipe: Handle, child: Handle, event: Handle }
static LINE: Mutex<Option<Line>> = Mutex::new(None);
pub fn ready() -> bool { LINE.try_lock().is_ok_and(|l| l.as_ref().is_some_and(|l| unsafe { WaitForSingleObject(l.child.get(), 0) } == WAIT_TIMEOUT)) }

// ---- the side of Kaidō ----

impl Line {
    /// Waits for what was begun, for as long as the helper lives.
    fn done(&self, ok: i32, o: &mut OVERLAPPED, most: u32) -> Result<u32, u32> { unsafe {
        if ok == 0 { match GetLastError() { ERROR_IO_PENDING => {} ERROR_PIPE_CONNECTED => return Ok(0), e => return Err(e) } let two = [self.event.get(), self.child.get()]; if WaitForMultipleObjects(2, two.as_ptr(), 0, most) != WAIT_OBJECT_0 { CancelIoEx(self.pipe.get(), o); let mut n = 0; GetOverlappedResult(self.pipe.get(), o, &mut n, 1); return Err(ERROR_BROKEN_PIPE); } }
        let mut n = 0; if GetOverlappedResult(self.pipe.get(), o, &mut n, 1) == 0 { Err(GetLastError()) } else { Ok(n) }
    } }
    fn over(&self) -> OVERLAPPED { unsafe { let mut o: OVERLAPPED = std::mem::zeroed(); o.hEvent = self.event.get(); ResetEvent(o.hEvent); o } }
    fn read(&self, b: &mut [u8]) -> Result<(), u32> { let mut at = 0; while at < b.len() { let mut o = self.over(); let ok = unsafe { ReadFile(self.pipe.get(), b[at..].as_mut_ptr(), (b.len() - at) as u32, null_mut(), &mut o) }; let n = self.done(ok, &mut o, INFINITE)?; if n == 0 { return Err(ERROR_BROKEN_PIPE); } at += n as usize; } Ok(()) }
    fn write(&self, b: &[u8]) -> Result<(), u32> { let mut o = self.over(); let ok = unsafe { WriteFile(self.pipe.get(), b.as_ptr(), b.len() as u32, null_mut(), &mut o) }; if self.done(ok, &mut o, 10_000)? as usize == b.len() { Ok(()) } else { Err(ERROR_BROKEN_PIPE) } }
}
/// A line that only this person and administrators can take, under a name nobody can guess.
fn pipe() -> Result<(String, Handle), u32> { unsafe {
    let mut r = [0u8; 16]; if BCryptGenRandom(null_mut(), r.as_mut_ptr(), 16, 2) != 0 { return Err(ERROR_GEN_FAILURE); } let name = format!("Kaido-{}", r.iter().map(|b| format!("{b:02x}")).collect::<String>());
    let mut d = null_mut(); let who = safe::wide(&format!("D:P(A;;GA;;;{})(A;;GA;;;BA)", crate::bin::who().ok_or(ERROR_GEN_FAILURE)?)); if ConvertStringSecurityDescriptorToSecurityDescriptorW(who.as_ptr(), 1, &mut d, null_mut()) == 0 { return Err(GetLastError()); }
    let a = SECURITY_ATTRIBUTES { nLength: size_of::<SECURITY_ATTRIBUTES>() as u32, lpSecurityDescriptor: d, bInheritHandle: 0 };
    let h = CreateNamedPipeW(safe::wide(&format!(r"\\.\pipe\{name}")).as_ptr(), PIPE_ACCESS_DUPLEX | FILE_FLAG_FIRST_PIPE_INSTANCE | FILE_FLAG_OVERLAPPED, PIPE_TYPE_BYTE | PIPE_READMODE_BYTE | PIPE_WAIT | PIPE_REJECT_REMOTE_CLIENTS, 1, 1 << 20, 8 << 20, 0, &a); let e = GetLastError(); LocalFree(d as _);
    if h == INVALID_HANDLE_VALUE { Err(e) } else { Ok((name, Handle::new(h))) }
} }
#[link(name = "bcrypt")] unsafe extern "system" { fn BCryptGenRandom(a: *mut std::ffi::c_void, b: *mut u8, n: u32, f: u32) -> i32; }
fn begin() -> Result<Line, Not> { unsafe {
    let code = |e| if e == ERROR_CANCELLED { Not::No } else { Not::Code(e) }; let (name, pipe) = pipe().map_err(Not::Code)?; let exe = std::env::current_exe().map_err(|_| Not::Code(ERROR_FILE_NOT_FOUND))?;
    let (exe, verb, args) = (safe::wide(&exe.to_string_lossy()), safe::wide("runas"), safe::wide(&format!("--read-drives {name} {}", GetCurrentProcessId())));
    let mut i: SHELLEXECUTEINFOW = std::mem::zeroed(); i.cbSize = size_of::<SHELLEXECUTEINFOW>() as u32; i.fMask = SEE_MASK_NOCLOSEPROCESS | SEE_MASK_NOASYNC | SEE_MASK_FLAG_NO_UI; i.lpVerb = verb.as_ptr(); i.lpFile = exe.as_ptr(); i.lpParameters = args.as_ptr();
    if ShellExecuteExW(&mut i) == 0 { return Err(code(GetLastError())); } if i.hProcess.is_null() { return Err(Not::Code(ERROR_GEN_FAILURE)); }
    let l = Line { pipe, child: Handle::new(i.hProcess), event: Handle::new(CreateEventW(null(), 1, 0, null())) };
    let mut o = l.over(); let ok = ConnectNamedPipe(l.pipe.get(), &mut o); l.done(ok, &mut o, 20_000).map_err(Not::Code)?;
    // It has to be the one that was just started, and nobody else.
    let mut id = 0; if GetNamedPipeClientProcessId(l.pipe.get(), &mut id) == 0 || id != GetProcessId(l.child.get()) { return Err(Not::Code(ERROR_ACCESS_DENIED)); }
    Ok(l)
} }
/// Has a drive read. `take` gets everything that was found, in no particular order.
pub fn read(letter: char, mut take: impl FnMut(Found)) -> Result<ntfs::Sum, Not> {
    let mut g = LINE.lock().unwrap_or_else(|e| e.into_inner()); if g.as_ref().is_none_or(|l| unsafe { WaitForSingleObject(l.child.get(), 0) } != WAIT_TIMEOUT) { *g = None; *g = Some(begin()?); }
    let r = (|| { let l = g.as_ref().unwrap(); l.write(&[letter as u8])?; let mut b = vec![];
        loop { let mut h = [0u8; 4]; l.read(&mut h)?; let n = u32::from_le_bytes(h) as usize; if n == 0 { let mut e = [0u8; 20]; l.read(&mut e)?; let w = |i: usize| u64::from_le_bytes(e[i..i + 8].try_into().unwrap()); let c = u32::from_le_bytes(e[16..].try_into().unwrap()); return Ok(if c == 0 { Ok(ntfs::Sum { records: w(0), damaged: w(8) }) } else { Err(c) }); } if n > MOST { return Err(ERROR_INVALID_DATA); } b.resize(n, 0); l.read(&mut b)?; let mut at = 0; while at < n { let (f, m) = unpack(&b[at..]).ok_or(ERROR_INVALID_DATA)?; at += m; take(f); } } })();
    match r { Ok(Ok(s)) => Ok(s), Ok(Err(c)) => Err(Not::Code(c)), Err(c) => { *g = None; Err(Not::Code(c)) } }
}

// ---- how it is written down on the way ----

fn pack(f: &Found, o: &mut Vec<u8>) { let n = f.name.as_bytes(); o.extend(f.rec.to_le_bytes()); o.extend(f.up.to_le_bytes()); o.extend(f.size.to_le_bytes()); o.extend(f.disk.to_le_bytes()); o.extend((f.lists.min(u32::MAX as u64) as u32).to_le_bytes()); o.push(f.dir as u8 | (f.link as u8) << 1 | (f.part as u8) << 2 | (f.more as u8) << 3); o.push(0); o.extend((n.len() as u16).to_le_bytes()); o.extend(n); o.extend(f.names.to_le_bytes()); o.extend((f.also.len() as u16).to_le_bytes()); for (up, n) in &f.also { o.extend(up.to_le_bytes()); o.extend((n.len() as u16).to_le_bytes()); o.extend(n.as_bytes()); } }
fn unpack(b: &[u8]) -> Option<(Found, usize)> { let four = |i: usize| Some(u32::from_le_bytes(b.get(i..i + 4)?.try_into().ok()?)); let eight = |i: usize| Some(u64::from_le_bytes(b.get(i..i + 8)?.try_into().ok()?)); let n = u16::from_le_bytes(b.get(30..32)?.try_into().ok()?) as usize; let k = b[28];
    let two = |i: usize| Some(u16::from_le_bytes(b.get(i..i + 2)?.try_into().ok()?)); let text = |i: usize, n: usize| Some(std::str::from_utf8(b.get(i..i + n)?).ok()?.to_string()); let mut at = 36 + n; let mut also = vec![]; for _ in 0..two(34 + n)? { let l = two(at + 4)? as usize; also.push((four(at)?, text(at + 6, l)?)); at += 6 + l; }
    Some((Found { rec: four(0)?, up: four(4)?, size: eight(8)?, disk: eight(16)?, lists: four(24)? as u64, dir: k & 1 != 0, link: k & 2 != 0, part: k & 4 != 0, more: k & 8 != 0, names: two(32 + n)?, name: text(32, n)?, also }, at)) }

// ---- the side of the helper ----

/// The helper itself. `None`: this start wasn't meant for it.
pub fn serve() -> Option<()> {
    let mut a = std::env::args().skip(1); if a.next().as_deref() != Some("--read-drives") { return None; }
    let (Some(name), Some(from)) = (a.next(), a.next().and_then(|n| n.parse::<u32>().ok())) else { return Some(()) }; if name.len() != 38 || !name.starts_with("Kaido-") || !name[6..].bytes().all(|b| b.is_ascii_hexdigit()) { return Some(()); }
    unsafe {
        // SECURITY_IDENTIFICATION: whoever is at the other end can't borrow the helper's rights.
        let h = CreateFileW(safe::wide(&format!(r"\\.\pipe\{name}")).as_ptr(), GENERIC_READ | GENERIC_WRITE, 0, null(), OPEN_EXISTING, SECURITY_SQOS_PRESENT | SECURITY_IDENTIFICATION, null_mut()); if h == INVALID_HANDLE_VALUE { return Some(()); } let h = Handle::new(h);
        let mut id = 0; if GetNamedPipeServerProcessId(h.get(), &mut id) == 0 || id != from || image(id).is_none() || image(id) != image(GetCurrentProcessId()) { return Some(()); }
        let write = |b: &[u8]| { let mut at = 0; while at < b.len() { let mut n = 0; if WriteFile(h.get(), b[at..].as_ptr(), (b.len() - at) as u32, &mut n, null_mut()) == 0 || n == 0 { return false; } at += n as usize; } true };
        loop {
            let mut c = [0u8; 1]; let mut n = 0; if ReadFile(h.get(), c.as_mut_ptr(), 1, &mut n, null_mut()) == 0 || n != 1 { return Some(()); }
            let one = Mutex::new(()); let give = |v: &[Found]| { if v.is_empty() { return true; } let mut o = vec![0; 4]; for f in v { pack(f, &mut o); } let n = o.len() as u32 - 4; o[..4].copy_from_slice(&n.to_le_bytes()); let _g = one.lock().unwrap(); write(&o) };
            let r = if c[0].is_ascii_uppercase() { ntfs::read(c[0] as char, 8, &give) } else { Err(ERROR_INVALID_DRIVE) };
            let (s, e) = match r { Ok(s) => (s, 0), Err(e) => (ntfs::Sum::default(), e.max(1)) }; let mut o = vec![0; 4]; o.extend(s.records.to_le_bytes()); o.extend(s.damaged.to_le_bytes()); o.extend(e.to_le_bytes()); if !write(&o) { return Some(()); }
        }
    }
}
/// Which program a process is.
fn image(id: u32) -> Option<String> { unsafe { let p = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, id); if p.is_null() { return None; } let p = Handle::new(p); let mut b = vec![0u16; 32768]; let mut n = b.len() as u32; if QueryFullProcessImageNameW(p.get(), 0, b.as_mut_ptr(), &mut n) == 0 { return None; } Some(String::from_utf16_lossy(&b[..n as usize]).to_lowercase()) } }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn what_is_sent_arrives_whole() {
        let v = [Found { rec: 4_000_000_000, up: 5, size: 1 << 50, disk: 77, lists: 4096, dir: true, link: false, part: false, more: true, names: 2, name: "写真 of the harbour.png".into(), also: vec![(7, "写真".into()), (4_000_000_000, String::new())] }, Found { link: true, part: true, ..Default::default() }]; let mut b = vec![]; for f in &v { pack(f, &mut b); }
        let (a, n) = unpack(&b).unwrap(); assert_eq!(a, v[0]); let (c, m) = unpack(&b[n..]).unwrap(); assert_eq!((c, n + m), (v[1].clone(), b.len())); for i in 0..n { assert!(unpack(&b[..i]).is_none()); } let mut b = b; b[33] = 0xff; assert!(unpack(&b).is_none());
    }
}

//! The doorman: a second, tiny run of the same program. It starts the menu, starts it again if it ends by itself or hangs, and gives up after three
//! times in two minutes. Then nothing of Noren runs, and all is Windows' own until the next sign-in.
//!
//! **Noren changes nothing in Windows but one thing:** that it starts after signing in, with an entry and a task (`early.rs`), and only once somebody switches it on. If the program
//! is gone, Windows passes over that entry.
use crate::{home, wide};
use std::{os::windows::process::CommandExt, path::{Path, PathBuf}, process::Command, ptr::{null, null_mut}, time::{Duration, Instant, SystemTime, UNIX_EPOCH}};
use windows_sys::Win32::{Foundation::*, System::{Registry::*, Threading::*}, UI::WindowsAndMessaging::*};

/// How often it may go wrong within `SOON`, and how long a window has to answer (asked twice) and to be there at all.
const TRIES: usize = 3; const SOON: u64 = 120; const ANSWER: u32 = 2500; const IN_TIME: Duration = Duration::from_secs(15);
const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run"; const NAME: &str = "Noren"; pub const QUIET: &str = "--quiet";
fn me() -> PathBuf { std::env::current_exe().unwrap_or_default() }

/// Something went wrong just now. True if that was once too often. Both programs write into the same list; each also counts for itself, in case nothing can be written.
pub fn failed() -> bool {
    static MINE: std::sync::Mutex<Vec<Instant>> = std::sync::Mutex::new(vec![]); let mine = { let mut m = MINE.lock().unwrap_or_else(|e| e.into_inner()); m.push(Instant::now()); m.retain(|x| x.elapsed().as_secs() < SOON); m.len() };
    let t = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs()); let f = home().join("ended.txt");
    let mut v: Vec<u64> = std::fs::read_to_string(&f).unwrap_or_default().lines().filter_map(|l| l.parse().ok()).filter(|x| *x <= t && t - x < SOON).collect(); v.push(t);
    let _ = std::fs::write(&f, v.iter().map(|x| format!("{x}\n")).collect::<String>()); v.len() >= TRIES || mine >= TRIES
}
fn give_up() { crate::bar::leave(); let _ = std::fs::write(home().join("gave up.txt"), "1"); let _ = std::fs::remove_file(home().join("ended.txt")); crate::button::end(); explorer(); }
/// Whether it gave up since the last time somebody was told.
pub fn gave_up() -> bool { std::fs::remove_file(home().join("gave up.txt")).is_ok() }
/// Without Explorer there would be no menu and no taskbar at all. So it is started if nobody is the desktop.
fn explorer() { unsafe {
    let t = Instant::now(); while GetShellWindow().is_null() { if t.elapsed() > Duration::from_secs(3) { let w = PathBuf::from(std::env::var_os("SystemRoot").unwrap_or(r"C:\Windows".into())); let _ = Command::new(w.join("explorer.exe")).current_dir(&w).spawn(); return; } std::thread::sleep(Duration::from_millis(100)); }
} }

/// The menu that runs: its number and a handle to it.
struct Other { id: u32, h: HANDLE, since: Instant }
impl Drop for Other { fn drop(&mut self) { unsafe { CloseHandle(self.h); } } }
fn open(id: u32) -> Option<Other> { unsafe {
    let h = OpenProcess(PROCESS_SYNCHRONIZE | PROCESS_TERMINATE | PROCESS_QUERY_LIMITED_INFORMATION, 0, id); if h.is_null() { return None; } let o = Other { id, h, since: Instant::now() };
    // Numbers are used again: it has to be this very program. Both names from Windows, for the way it was started may lead through a folder that lies somewhere else.
    image(h).is_some_and(|i| image(GetCurrentProcess()).is_some_and(|m| m.eq_ignore_ascii_case(&i))).then_some(o)
} }
unsafe fn image(h: HANDLE) -> Option<String> { unsafe { let mut b = vec![0u16; 32768]; let mut n = b.len() as u32; (QueryFullProcessImageNameW(h, 0, b.as_mut_ptr(), &mut n) != 0).then(|| String::from_utf16_lossy(&b[..n as usize])) } }
fn start(args: &[&str]) -> Option<Other> { let c = Command::new(me()).args(args).creation_flags(ABOVE_NORMAL_PRIORITY_CLASS).spawn().ok()?; open(c.id()) }
unsafe extern "system" fn its(h: HWND, l: LPARAM) -> i32 { unsafe { let f = &mut *(l as *mut (u32, HWND)); let mut p = 0; GetWindowThreadProcessId(h, &mut p); let mut c = [0u16; 8]; let n = GetClassNameW(h, c.as_mut_ptr(), 8); if p == f.0 && n >= 6 && String::from_utf16_lossy(&c[..6]) == "Noren-" { f.1 = h; 0 } else { 1 } } }
fn answers(o: &Other) -> bool { unsafe {
    // Right after signing in everything is slow, and it makes its first picture before it listens.
    if o.since.elapsed() < IN_TIME { return true; }
    let mut f: (u32, HWND) = (o.id, null_mut()); EnumWindows(Some(its), &mut f as *mut _ as LPARAM); if f.1.is_null() { return false; }
    let mut r = 0; SendMessageTimeoutW(f.1, WM_NULL, 0, 0, SMTO_BLOCK, ANSWER, &mut r) != 0
} }
/// Only one doorman and one menu for each home.
/// Kept until the program ends. Somebody else's is let go again, otherwise it would never count as free.
pub fn first(role: &str) -> bool { unsafe { let m = CreateMutexW(null(), 1, wide(&format!("Local\\{}-{role}", crate::class())).as_ptr()); let had = GetLastError() == ERROR_ALREADY_EXISTS; if had && !m.is_null() { CloseHandle(m); } !had } }

/// The doorman's whole life. `menu` is one that runs already, whose doorman was lost.
pub fn watch(menu: Option<u32>, quiet: bool) { unsafe {
    if !first("door") { return; }
    crate::button::begin(); crate::bar::first_of_all();
    let id = std::process::id().to_string(); let mut args = vec!["--menu", &id]; if quiet { args.push(QUIET); }
    let Some(mut m) = (match menu { Some(i) => open(i), None => start(&args) }) else { return };
    loop {
        match WaitForSingleObject(m.h, 2000) {
            WAIT_TIMEOUT => { crate::bar::rescue(); if !answers(&m) && !answers(&m) { TerminateProcess(m.h, 9); WaitForSingleObject(m.h, 3000); } }
            WAIT_OBJECT_0 => {
                let mut c = 1; GetExitCodeProcess(m.h, &mut c); if c == 0 { return; }
                if failed() { give_up(); return; }
                // Whoever ends both ends this one meanwhile.
                std::thread::sleep(Duration::from_millis(300)); match start(&["--menu", &id, QUIET]) { Some(n) => m = n, None => { give_up(); return; } }
            }
            _ => return,
        }
    }
} }
/// The other way round: the menu looks after its doorman, by the same rule of three.
pub fn look_after(door: u32) { std::thread::spawn(move || unsafe {
    let id = std::process::id().to_string(); let mut d = open(door);
    loop { if let Some(o) = &d { WaitForSingleObject(o.h, INFINITE); } std::thread::sleep(Duration::from_millis(300)); if failed() { return; } d = start(&["--door", &id]); if d.is_none() { return; } }
}); }

// ---- starting with Windows ----

/// What the entry says, if there is one.
fn entry() -> Option<String> { unsafe { let mut b = vec![0u16; 4096]; let mut n = b.len() as u32 * 2; (RegGetValueW(HKEY_CURRENT_USER, wide(RUN).as_ptr(), wide(NAME).as_ptr(), RRF_RT_REG_SZ, null_mut(), b.as_mut_ptr() as _, &mut n) == 0).then(|| String::from_utf16_lossy(&b[..(n as usize / 2).saturating_sub(1)])) } }
fn line(exe: &Path) -> String { format!("\"{}\" {QUIET}", exe.display()) }
/// Whether there is one, of any Noren.
pub fn is_listed() -> bool { entry().is_some() }
pub fn leads_to(exe: &Path) -> bool { entry().is_some_and(|e| e.eq_ignore_ascii_case(&line(exe))) }
pub fn with_windows() -> bool { leads_to(&me()) && !crate::early::held() }
pub fn list(exe: &Path, on: bool) -> Result<(), u32> { unsafe {
    let r = if on { let v = wide(&line(exe)); RegSetKeyValueW(HKEY_CURRENT_USER, wide(RUN).as_ptr(), wide(NAME).as_ptr(), REG_SZ, v.as_ptr() as _, v.len() as u32 * 2) } else { RegDeleteKeyValueW(HKEY_CURRENT_USER, wide(RUN).as_ptr(), wide(NAME).as_ptr()) };
    if r == 0 || !on && r == ERROR_FILE_NOT_FOUND { Ok(()) } else { Err(r) }
} }
/// Together with the task that lets it come sooner. That one may fail: then the entry does it, only later.
pub fn set_with_windows(on: bool) -> Result<(), u32> { let r = list(&me(), on); if r.is_ok() { if on { crate::early::allow(); } crate::early::set(&me(), &home(), on, crate::early::Ask::Yes); } r }

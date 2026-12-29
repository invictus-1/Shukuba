//! Started right after signing in. Windows starts the programs of its list one after the other, and the last of them may wait most of a minute: too long for a Start
//! menu and a taskbar. A task of Windows' own Task Scheduler doesn't stand in that line.
//!
//! The entry in the list (`door.rs`) stays and is what counts: without it, or if somebody switched it off in Windows' settings, a start by the task ends at once. So
//! the task can only make Noren come sooner, never keep it. If the task isn't allowed or fails, the entry does it as before; whichever comes second ends by itself.
//!
//! The task starts Noren with this person's ordinary rights, only at this person's sign-in, and has no end time. It stands in the Task Scheduler as "Noren" with the number of the person's account.
use crate::{door, home, wide};
use std::{path::Path, ptr::{null, null_mut}, time::{Duration, Instant}};
use windows::{core::BSTR, Win32::{System::{Com::*, TaskScheduler::*, Variant::VARIANT}}};
use windows_sys::Win32::{Foundation::*, Security::{Authorization::ConvertSidToStringSidW, *}, System::{Registry::*, Threading::*}, UI::{Shell::*, WindowsAndMessaging::*}};

/// How the task starts it, and how it is started to make the task with an administrator's rights.
pub const FLAG: &str = "--early"; pub const MAKE: &str = "--early-task"; const NAME: &str = "Noren";
/// Each person at this PC has a task of their own. The first ones, of 0.16.3, were all called the same.
fn name(sid: &str) -> String { format!("{NAME} {sid}") }
/// Where Windows notes what somebody switched off in its own list.
const HELD: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run";
/// Somebody said no to Windows' question. It isn't asked again by an update, only by the switch.
fn no_mark(home: &Path) -> std::path::PathBuf { home.join("early no.txt") }

fn who() -> Option<String> { unsafe {
    let mut t = null_mut(); if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut t) == 0 { return None; } let mut b = [0u64; 64]; let mut n = 0; let ok = GetTokenInformation(t, TokenUser, b.as_mut_ptr() as _, 512, &mut n) != 0; CloseHandle(t); if !ok { return None; }
    let mut p = null_mut(); if ConvertSidToStringSidW((*(b.as_ptr() as *const TOKEN_USER)).User.Sid, &mut p) == 0 { return None; } let s = windows::core::PWSTR(p).to_string().ok(); LocalFree(p as _); s
} }
fn is_sid(s: &str) -> bool { s.len() < 190 && s.strip_prefix("S-1-").is_some_and(|r| !r.is_empty() && r.split('-').all(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))) }
fn safe(s: &str) -> String { s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;") }
fn task(exe: &Path, sid: &str) -> String {
    // Priority 4 is the ordinary one: left out, Windows would run it slower than everything else.
    format!(r#"<?xml version="1.0" encoding="UTF-16"?><Task version="1.2" xmlns="http://schemas.microsoft.com/windows/2004/02/mit/task"><RegistrationInfo><Author>Noren</Author><Description>Starts Noren, the Start menu, right after signing in. Noren's own switch "Start with Windows" takes it away.</Description></RegistrationInfo><Triggers><LogonTrigger><Enabled>true</Enabled><UserId>{sid}</UserId></LogonTrigger></Triggers><Principals><Principal id="Author"><UserId>{sid}</UserId><LogonType>InteractiveToken</LogonType><RunLevel>LeastPrivilege</RunLevel></Principal></Principals><Settings><MultipleInstancesPolicy>IgnoreNew</MultipleInstancesPolicy><DisallowStartIfOnBatteries>false</DisallowStartIfOnBatteries><StopIfGoingOnBatteries>false</StopIfGoingOnBatteries><ExecutionTimeLimit>PT0S</ExecutionTimeLimit><Priority>4</Priority></Settings><Actions Context="Author"><Exec><Command>{}</Command><Arguments>{FLAG}</Arguments></Exec></Actions></Task>"#, safe(&exe.to_string_lossy()))
}
/// Work with the Task Scheduler, on a thread of its own.
fn there<T: Send + 'static>(f: impl FnOnce(ITaskFolder) -> windows::core::Result<T> + Send + 'static) -> Result<T, u32> { std::thread::spawn(move || unsafe {
    let c = CoInitializeEx(None, COINIT_MULTITHREADED); let go = || { let s: ITaskService = CoCreateInstance(&TaskScheduler, None, CLSCTX_INPROC_SERVER)?; let e = VARIANT::default(); s.Connect(&e, &e, &e, &e)?; f(s.GetFolder(&BSTR::from("\\"))?) }; let r = go().map_err(|e| e.code().0 as u32); if c.is_ok() { CoUninitialize(); } r
}).join().unwrap_or(Err(1)) }
fn kept(n: String) -> Option<String> { there(move |f| unsafe { f.GetTask(&BSTR::from(n))?.Xml().map(|x| x.to_string()) }).ok() }
fn is_ours(xml: &str, exe: &Path) -> bool { let x = xml.to_lowercase(); x.contains(&format!("<command>{}</command>", safe(&exe.to_string_lossy()).to_lowercase())) && x.contains(&format!("<arguments>{FLAG}</arguments>")) }
/// `open`: made by an administrator, the person it is for may still change it and take it away.
fn make(exe: &Path, sid: &str, open: bool) -> Result<(), u32> { let (x, n) = (task(exe, sid), name(sid)); let d = open.then(|| format!("D:(A;;FA;;;BA)(A;;FA;;;SY)(A;;FA;;;{sid})")); there(move |f| unsafe { let e = VARIANT::default(); let d = d.map_or_else(VARIANT::default, |d| VARIANT::from(BSTR::from(d))); f.RegisterTask(&BSTR::from(n), &BSTR::from(x), TASK_CREATE_OR_UPDATE.0, &e, &e, TASK_LOGON_INTERACTIVE_TOKEN, &d).map(|_| ()) }) }
fn away(n: String) -> Result<(), u32> { match there(move |f| unsafe { f.DeleteTask(&BSTR::from(n), 0) }) { Err(0x8007_0002) => Ok(()), r => r } }

/// Switches it on or off for the Noren at `exe`. `ask`: Windows may ask for an administrator. True if it is as wanted now.
pub fn set(exe: &Path, home: &Path, on: bool, ask: Ask) -> bool {
    if cfg!(test) { return false; } let Some(sid) = who() else { return false }; if kept(NAME.into()).is_some_and(|x| x.contains(FLAG) && x.contains(&sid)) { let _ = away(NAME.into()); }
    let n = name(&sid); let has = kept(n.clone()); if !on { let _ = std::fs::remove_file(no_mark(home)); return match has { Some(x) if x.contains(FLAG) => away(n).is_ok(), _ => true }; }
    if has.as_deref().is_some_and(|x| is_ours(x, exe)) { return true; } if make(exe, &sid, false).is_ok() { return true; }
    if ask == Ask::Never || ask == Ask::Once && no_mark(home).exists() { return false; }
    if raised(exe, &format!("{MAKE} {sid}")) && kept(n).is_some_and(|x| is_ours(&x, exe)) { let _ = std::fs::remove_file(no_mark(home)); return true; } let _ = std::fs::create_dir_all(home); let _ = std::fs::write(no_mark(home), "1"); false
}
/// Takes the task away if it starts the Noren at `exe`.
pub fn forget(exe: &Path, home: &Path) { if cfg!(test) { return; } if let Some(s) = who() { if [name(&s), NAME.into()].into_iter().any(|n| kept(n).is_some_and(|x| is_ours(&x, exe))) { set(exe, home, false, Ask::Never); } } }
#[derive(Clone, Copy, PartialEq)]
pub enum Ask { Never, /** Not if somebody said no before. */ Once, Yes }
/// Runs it with an administrator's rights, if somebody allows it, and waits for its end.
fn raised(exe: &Path, args: &str) -> bool { unsafe {
    let c = windows_sys::Win32::System::Com::CoInitializeEx(null(), 2 | 4); let (f, v, a) = (wide(&exe.to_string_lossy()), wide("runas"), wide(args)); let mut i: SHELLEXECUTEINFOW = std::mem::zeroed(); i.cbSize = size_of::<SHELLEXECUTEINFOW>() as u32; i.fMask = SEE_MASK_NOCLOSEPROCESS | SEE_MASK_FLAG_NO_UI | 0x100; i.hwnd = GetForegroundWindow(); i.lpFile = f.as_ptr(); i.lpVerb = v.as_ptr(); i.lpParameters = a.as_ptr(); i.nShow = SW_HIDE;
    let mut r = 1; if ShellExecuteExW(&mut i) != 0 && !i.hProcess.is_null() { WaitForSingleObject(i.hProcess, 30_000); GetExitCodeProcess(i.hProcess, &mut r); CloseHandle(i.hProcess); } if c >= 0 { windows_sys::Win32::System::Com::CoUninitialize(); } r == 0
} }
/// The run with an administrator's rights: makes this one task for the person who asked, and nothing else.
pub fn make_for(sid: Option<&String>) -> i32 { let Some(s) = sid.filter(|s| is_sid(s)) else { return 1 }; make(&std::env::current_exe().unwrap_or_default(), s, true).map_or(1, |()| 0) }

/// Whether somebody switched the entry off in Windows' settings: then its first number is odd.
pub fn held() -> bool { unsafe { let mut b = [0u8; 64]; let mut n = 64; RegGetValueW(HKEY_CURRENT_USER, wide(HELD).as_ptr(), wide(NAME).as_ptr(), RRF_RT_REG_BINARY, null_mut(), b.as_mut_ptr() as _, &mut n) == 0 && n > 0 && b[0] & 1 == 1 } }
/// Somebody switched it on here: then Windows' note that it was off has had its day.
pub fn allow() { if !cfg!(test) && held() { unsafe { RegDeleteKeyValueW(HKEY_CURRENT_USER, wide(HELD).as_ptr(), wide(NAME).as_ptr()); } } }
/// Started by the task: waits until the desktop and Windows' taskbar are there, for everything of ours leans on them. False: it isn't wanted, or they don't come.
pub fn wait() -> bool { if !door::with_windows() { return false; } let t = Instant::now(); while unsafe { GetShellWindow().is_null() || FindWindowW(wide("Shell_TrayWnd").as_ptr(), null()).is_null() } { if t.elapsed() > Duration::from_secs(120) { return false; } std::thread::sleep(Duration::from_millis(100)); }
    if let Some(f) = std::env::var_os("NOREN_LOG") { use std::io::Write; if let Ok(mut f) = std::fs::OpenOptions::new().append(true).create(true).open(f) { let _ = writeln!(f, "early\tafter {} ms", t.elapsed().as_millis()); } } let _ = home(); true }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_task_says_what_it_should() {
        let e = Path::new(r"C:\Quay & Sons\Noren.exe"); let x = task(e, "S-1-5-21-1-2-3-1001"); assert!(is_ours(&x, e) && is_ours(&x, Path::new(r"c:\quay & sons\NOREN.exe")) && !is_ours(&x, Path::new(r"C:\Noren.exe"))); assert!(x.contains("LeastPrivilege") && x.contains("PT0S") && x.contains("<Priority>4<") && x.contains("Quay &amp; Sons") && x.matches("S-1-5-21-1-2-3-1001").count() == 2);
        assert!(who().is_some_and(|s| is_sid(&s))); for s in ["", "S-1-", "S-1-5-", "S-1-5-21)(A;;FA;;;WD", "x", "S-1-5-2 1"] { assert!(!is_sid(s), "{s}"); }
    }
    /// A test never reaches the real list of tasks.
    #[test]
    fn a_test_makes_no_task() { assert!(!set(Path::new(r"C:\x.exe"), &crate::home(), true, Ask::Yes)); }
}

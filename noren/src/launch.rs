//! Starting things. Every start has a thread of its own, so that a slow one holds up nothing. Programs are started by us and not through Windows' shell:
//! six times quicker on a full PC (measured 2026-12-25), and it needs no Explorer.
use crate::{apps::How, wide};
use std::{path::Path, ptr::{null, null_mut}, sync::Mutex};
use windows_sys::Win32::{Foundation::*, Security::*, System::{Environment::*, Threading::*}};

/// The surroundings a new program gets: fresh from Windows, and not what Noren itself was started with. Made anew when Windows says they changed.
static AROUND: Mutex<Option<Vec<u16>>> = Mutex::new(None);
pub fn around() { unsafe {
    let mut t = null_mut(); if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY | TOKEN_DUPLICATE, &mut t) == 0 { return; }
    let mut p = null_mut(); if CreateEnvironmentBlock(&mut p, t, 0) != 0 { let q = p as *const u16; let mut n = 0; while n < 1 << 20 && !(*q.add(n) == 0 && *q.add(n + 1) == 0) { n += 1; } let v = std::slice::from_raw_parts(q, n + 2).to_vec(); ours(&v); *AROUND.lock().unwrap() = Some(v); DestroyEnvironmentBlock(p); }
    CloseHandle(t);
} }
/// The same for this program itself: what Windows' shell starts, and our helpers, get theirs from here.
fn ours(v: &[u16]) { for l in v.split(|c| *c == 0).filter(|l| !l.is_empty()) { if let Some(i) = l.iter().skip(1).position(|c| *c == b'=' as u16) { let (n, t) = (l[..i + 1].iter().copied().chain([0]).collect::<Vec<_>>(), l[i + 2..].iter().copied().chain([0]).collect::<Vec<_>>()); if n[0] != b'=' as u16 { unsafe { SetEnvironmentVariableW(n.as_ptr(), t.as_ptr()); } } } } }
/// Windows' own number for what went wrong.
pub fn start(h: &How, admin: bool) -> Result<(), u32> { match h {
    How::Direct { exe, args, link, .. } if admin && link.is_empty() => shell_with(exe, args, true),
    _ if admin => shell(&match h { How::Direct { link, .. } => link.clone(), How::Shell(s) => s.clone(), How::Store(id) => format!(r"shell:AppsFolder\{id}") }, true),
    How::Direct { exe, args, dir, show, link } => match direct(exe, args, dir, *show, link) { Err(ERROR_ELEVATION_REQUIRED) => shell(link, false), r => r },
    How::Shell(s) => shell(s, false),
    How::Store(id) => store(id),
} }
/// Whether Windows can run it as administrator. Of the Store's apps only those that are ordinary programs inside, such as Terminal: the others have no such way.
pub fn may_admin(h: &How) -> bool { if matches!(h, How::Shell(s) if s == crate::apps::BIN) { return false; } let How::Store(id) = h else { return true }; static KNOWN: Mutex<Option<std::collections::HashMap<String, bool>>> = Mutex::new(None); let mut k = KNOWN.lock().unwrap_or_else(|e| e.into_inner()); let k = k.get_or_insert_default(); if let Some(b) = k.get(id) { return *b; } let b = manifest(id).is_some_and(|m| ordinary(&m, id.split_once('!').map_or("", |x| x.1))); k.insert(id.clone(), b); b }
/// What a Store app says about itself.
fn manifest(id: &str) -> Option<String> { unsafe {
    use windows_sys::Win32::Storage::Packaging::Appx::*; let family = wide(id.split_once('!')?.0); let (mut n, mut len) = (0u32, 0u32); FindPackagesByPackageFamily(family.as_ptr(), 0x10, &mut n, null_mut(), &mut len, null_mut(), null_mut()); if n == 0 || len == 0 || len > 1 << 16 { return None; }
    let (mut v, mut b) = (vec![null_mut(); n as usize], vec![0u16; len as usize]); if FindPackagesByPackageFamily(family.as_ptr(), 0x10, &mut n, v.as_mut_ptr(), &mut len, b.as_mut_ptr(), null_mut()) != 0 || n == 0 { return None; }
    let mut p = [0u16; 1024]; let mut k = 1024; if GetPackagePathByFullName(v[0], &mut k, p.as_mut_ptr()) != 0 || k < 2 { return None; } let f = Path::new(&String::from_utf16_lossy(&p[..k as usize - 1])).join("AppxManifest.xml"); if std::fs::metadata(&f).ok()?.len() > 4 << 20 { return None; } Some(String::from_utf8_lossy(&std::fs::read(f).ok()?).into_owned())
} }
/// The app with this name in there is an ordinary program.
fn ordinary(m: &str, app: &str) -> bool { m.split("<Application ").skip(1).filter_map(|t| t.split_once('>')).any(|(t, _)| t.contains(&format!("Id=\"{app}\"")) && !t.contains(&format!(":Id=\"{app}\"")) && ["\"Windows.FullTrustApplication\"", "TrustLevel=\"mediumIL\""].iter().any(|x| t.contains(x))) }
fn direct(exe: &str, args: &str, dir: &str, show: u16, link: &str) -> Result<(), u32> { unsafe {
    let mut line = wide(&if args.is_empty() { format!("\"{exe}\"") } else { format!("\"{exe}\" {args}") }); let e = wide(exe);
    let d = if !dir.is_empty() && Path::new(dir).is_dir() { dir.into() } else { Path::new(exe).parent().map(|p| p.to_string_lossy().into_owned()).unwrap_or_default() }; let d = wide(&d);
    // The shortcut's name goes along, as Explorer does it: by that the taskbar knows which pinned one it belongs to.
    let mut t = wide(link); let mut s: STARTUPINFOW = std::mem::zeroed(); s.cb = size_of::<STARTUPINFOW>() as u32; s.dwFlags = STARTF_USESHOWWINDOW | if link.is_empty() { 0 } else { STARTF_TITLEISLINKNAME }; s.wShowWindow = show; if !link.is_empty() { s.lpTitle = t.as_mut_ptr(); }
    let around_ = AROUND.lock().unwrap().clone(); let mut p: PROCESS_INFORMATION = std::mem::zeroed();
    let ok = CreateProcessW(e.as_ptr(), line.as_mut_ptr(), null(), null(), 0, CREATE_UNICODE_ENVIRONMENT | CREATE_DEFAULT_ERROR_MODE | NORMAL_PRIORITY_CLASS, around_.as_ref().map_or(null(), |a| a.as_ptr() as _), d.as_ptr(), &s, &mut p);
    if ok == 0 { return Err(GetLastError()); }
    windows_sys::Win32::UI::WindowsAndMessaging::AllowSetForegroundWindow(p.dwProcessId); CloseHandle(p.hThread); CloseHandle(p.hProcess); Ok(())
} }
/// A program of ours, with its words. One that asks for more rights goes through Windows' question.
pub fn run(exe: &str, args: &str) -> Result<(), u32> { match direct(exe, args, "", 1, "") { Err(ERROR_ELEVATION_REQUIRED) => shell_with(exe, args, false), r => r } }
/// A document, a folder, a place, a setting: Windows' shell knows who opens it.
pub fn shell(what: &str, admin: bool) -> Result<(), u32> { shell_with(what, "", admin) }
fn shell_with(what: &str, args: &str, admin: bool) -> Result<(), u32> { unsafe {
    use windows_sys::Win32::UI::Shell::*;
    let com = windows_sys::Win32::System::Com::CoInitializeEx(null(), 2 | 4); let (f, v, a) = (wide(what), wide("runas"), wide(args));
    let disk = what.as_bytes().get(1) == Some(&b':') || what.starts_with(r"\\");
    // It begins in the folder it lies in, as with a double click. And a folder, or a file without an ending, is meant itself: by its name alone Windows would take "setup.exe" beside it.
    let d = wide(&if disk { Path::new(what).parent().map(|p| p.to_string_lossy().into_owned()).unwrap_or_default() } else { String::new() }); let mut id = null_mut(); if disk && (Path::new(what).extension().is_none() || Path::new(what).is_dir()) { SHParseDisplayName(f.as_ptr(), null_mut(), &mut id, 0, null_mut()); }
    let mut i: SHELLEXECUTEINFOW = std::mem::zeroed(); i.cbSize = size_of::<SHELLEXECUTEINFOW>() as u32; i.fMask = 0x100 | 0x400; if id.is_null() { i.lpFile = f.as_ptr(); } else { i.fMask |= SEE_MASK_IDLIST; i.lpIDList = id as _; } if d.len() > 1 { i.lpDirectory = d.as_ptr(); } i.nShow = 1; if !args.is_empty() { i.lpParameters = a.as_ptr(); } if admin { i.lpVerb = v.as_ptr(); }
    let r = if ShellExecuteExW(&mut i) != 0 { Ok(()) } else { Err(GetLastError()) }; if !id.is_null() { ILFree(id); }
    if com >= 0 { windows_sys::Win32::System::Com::CoUninitialize(); }
    // Somebody said no to Windows' question. That isn't a failure.
    if r == Err(ERROR_CANCELLED) { Ok(()) } else { r }
} }
fn store(id: &str) -> Result<(), u32> { unsafe {
    use windows::{core::HSTRING, Win32::{System::Com::*, UI::Shell::*}};
    let com = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
    let r = CoCreateInstance::<_, IApplicationActivationManager>(&ApplicationActivationManager, None, CLSCTX_LOCAL_SERVER).and_then(|m| { let _ = CoAllowSetForegroundWindow(&m, None); m.ActivateApplication(&HSTRING::from(id), &HSTRING::new(), ACTIVATEOPTIONS(0)) }).map(|_| ()).map_err(|e| e.code().0 as u32);
    if com.is_ok() { CoUninitialize(); } r
} }
/// The folder a program lies in, with it chosen.
pub fn show(h: &How) -> Result<(), u32> { let p = match h { How::Direct { exe, .. } => exe, How::Shell(s) if !s.starts_with("shell:") => s, _ => return shell("shell:AppsFolder", false) }; shell(&Path::new(p).parent().map(|p| p.to_string_lossy().into_owned()).unwrap_or_default(), false) }

// ---- lock, sleep, restart, shut down ----

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Power { Lock, Sleep, SignOut, Restart, ShutDown, /** Not the PC: Windows' Recycle Bin is emptied. It is asked about in the same way. */ Bin }
/// The right to do it is there for everybody, but switched off until asked for.
fn may() -> bool { unsafe {
    let mut t = null_mut(); if OpenProcessToken(GetCurrentProcess(), TOKEN_ADJUST_PRIVILEGES | TOKEN_QUERY, &mut t) == 0 { return false; }
    let mut p: TOKEN_PRIVILEGES = std::mem::zeroed(); p.PrivilegeCount = 1; p.Privileges[0].Attributes = SE_PRIVILEGE_ENABLED;
    let ok = LookupPrivilegeValueW(null(), wide("SeShutdownPrivilege").as_ptr(), &mut p.Privileges[0].Luid) != 0 && AdjustTokenPrivileges(t, 0, &p, 0, null_mut(), null_mut()) != 0 && GetLastError() == 0; CloseHandle(t); ok
} }
/// Somebody else is signed in at this PC too: Windows says no, so that nothing of theirs is lost, and that stays so.
pub const OTHERS: u32 = 1191;
/// Empties Windows' Recycle Bin on every drive, for good. Whoever calls it has asked before: Windows doesn't ask again. One that is empty already is no fault.
fn empty() -> Result<(), u32> { unsafe {
    use windows_sys::Win32::{System::Com::*, UI::Shell::*}; CoInitializeEx(null(), COINIT_APARTMENTTHREADED as u32); let r = SHEmptyRecycleBinW(null_mut(), null(), SHERB_NOCONFIRMATION); let left = r < 0 && crate::apps::bin_full(); crate::log("bin emptied", &[r as i64, left as i64]); CoUninitialize(); if left { Err(r as u32) } else { Ok(()) }
} }
/// Programs are asked to close, never forced: what isn't saved can still be saved.
pub fn power(p: Power) -> Result<(), u32> { unsafe {
    if p == Power::Bin { return empty(); }
    use windows_sys::Win32::System::{Power::SetSuspendState, Shutdown::*};
    if p != Power::Lock && !may() { return Err(ERROR_PRIVILEGE_NOT_HELD); }
    // The way Windows' own `shutdown` goes. `ExitWindowsEx` never came back from shutting down in the throwaway Windows, with any numbers (`box-test.py <name> exits-8`), so it is only the second try.
    let end = |how: u32, old: u32| { let c = InitiateShutdownW(null(), null(), 0, how, SHTDN_REASON_FLAG_PLANNED); if c == 0 { 1 } else if c == OTHERS { SetLastError(c); 0 } else { ExitWindowsEx(old, SHTDN_REASON_FLAG_PLANNED) } };
    let ok = match p { Power::Lock => LockWorkStation(), Power::Sleep => SetSuspendState(false, false, false) as i32, Power::SignOut => ExitWindowsEx(EWX_LOGOFF, SHTDN_REASON_FLAG_PLANNED), Power::Restart => end(SHUTDOWN_RESTART, EWX_REBOOT), Power::ShutDown => end(SHUTDOWN_POWEROFF | SHUTDOWN_HYBRID, EWX_POWEROFF | EWX_HYBRID_SHUTDOWN), Power::Bin => 1 };
    if ok == 0 { Err(GetLastError()) } else { Ok(()) }
} }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn who_can_be_run_as_administrator() {
        let m = r#"<Package><Identity Name="Lamp" /><Applications><Application Id="App" Executable="lamp.exe" EntryPoint="Windows.FullTrustApplication"><x:VisualElements DisplayName="Lamp"/></Application>
            <Application Id="Look" Executable="look.exe" EntryPoint="Lamp.Look"><Extension EntryPoint="Windows.FullTrustApplication" /></Application><Application Id="New" Executable="new.exe" uap10:RuntimeBehavior="packagedClassicApp" uap10:TrustLevel="mediumIL"></Application></Applications></Package>"#;
        assert!(ordinary(m, "App") && ordinary(m, "New")); assert!(!ordinary(m, "Look") && !ordinary(m, "Ap") && !ordinary(m, "") && !ordinary("", "App") && !ordinary("<Application Id=\"App\"", "App"));
        assert!(may_admin(&How::Shell(r"C:\made up\a.lnk".into()))); for id in ["Made.Up_1234567890abc!App", "no mark", "!", ""] { assert!(!may_admin(&How::Store(id.into())), "{id}"); }
    }
    /// What this PC's own say. Only looks.
    #[test]
    #[ignore]
    fn windows_own_ones() { for id in ["Microsoft.WindowsTerminal_8wekyb3d8bbwe!App", "Microsoft.WindowsCalculator_8wekyb3d8bbwe!App", "Microsoft.WindowsNotepad_8wekyb3d8bbwe!App", "Microsoft.Paint_8wekyb3d8bbwe!App"] { let t = std::time::Instant::now(); let b = may_admin(&How::Store(id.into())); println!("{id}: {b}, {:.1} ms", t.elapsed().as_secs_f64() * 1e3); } }
}

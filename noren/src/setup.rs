//! Installs and removes Noren, only for this Windows account and without an administrator. The setup is Noren's own file: called "Noren Setup …" it opens
//! `welcome.rs`, and installing copies that same file. Nothing is downloaded, and nothing starts with Windows unless somebody ticks it. The rules are Kaidō's
//! (`街道/src/setup.rs`): the new file is proven before the old one goes, only our own things are taken away, a link in place of a folder stops everything.
//!
//! Kaidō's lists of names are never touched, only what a run of Noren left half written beside them.
//! `--silent` works without a window and answers with its exit code.
use crate::{door, wide, words::tr};
use std::{fs, io, os::windows::fs::OpenOptionsExt, path::{Path, PathBuf}, ptr::{null, null_mut}, time::{Duration, Instant}};
use windows::{core::{Interface, PCWSTR}, Win32::{System::Com::*, UI::Shell::{IShellLinkW, ShellLink, SLGP_RAWPATH}}};
use windows_sys::Win32::{Foundation::*, Security::*, System::{Diagnostics::ToolHelp::*, Registry::*, Threading::*}, UI::{Shell::{FOLDERID_LocalAppData, FOLDERID_Programs}, WindowsAndMessaging::*}};

pub const VERSION: &str = env!("CARGO_PKG_VERSION");
const EXE: &str = "Noren.exe"; const BACK: &str = "Back to Windows.cmd"; const LISTED: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall\Noren";

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Mode { Install, Remove }
/// Whether this start is the setup's: by its argument, or by its name.
pub fn mode(args: &[String], exe: &Path) -> Option<Mode> { let has = |s: &str| args.iter().any(|a| a == s); if has("--uninstall") { Some(Mode::Remove) } else if has("--setup") || exe.file_stem().is_some_and(|s| s.to_string_lossy().to_lowercase().contains("setup")) { Some(Mode::Install) } else { None } }

/// Where everything goes. One value holds all of it, so that a test never reaches the real one.
#[derive(Clone)]
pub struct Place { pub program: PathBuf, pub home: PathBuf, /** Kaidō's, where lists of names may lie. */ other: PathBuf, menu: PathBuf }
impl Place {
    pub fn get() -> Option<Place> { let f = |id| crate::apps::known(id).filter(|p| p.is_absolute()); let local = f(&FOLDERID_LocalAppData)?; Some(Place { program: local.join(r"Programs\Noren"), home: crate::home(), other: local.join("Kaido"), menu: f(&FOLDERID_Programs)?.join("Noren.lnk") }) }
    pub fn exe(&self) -> PathBuf { self.program.join(EXE) }
    fn fresh(&self) -> PathBuf { self.program.join("Noren.new.exe") }
    /// The version that is there. Empty if it is there and Windows' list doesn't know it.
    pub fn installed(&self) -> Option<String> { self.exe().is_file().then(|| read("DisplayVersion").unwrap_or_default()) }
    /// A link in place of one of these could lead our work somewhere else.
    fn plain(&self) -> bool { [&self.program, &self.exe(), &self.fresh(), &self.program.join(BACK), &self.home, &self.menu].into_iter().all(|p| match fs::symlink_metadata(p) { Ok(m) => !m.file_type().is_symlink(), Err(e) => e.kind() == io::ErrorKind::NotFound }) }
}
#[derive(Debug, PartialEq, Clone)]
pub enum Stop { /** It runs and doesn't end. */ Open, Newer, Link, Windows(i32), /** Removing: Windows doesn't let go of the program. */ Held(i32) }
impl Stop {
    fn code(&self) -> i32 { match self { Stop::Windows(_) | Stop::Held(_) => 1, Stop::Open => 2, Stop::Newer => 3, Stop::Link => 4 } }
    pub fn text(&self) -> String { match self {
        Stop::Open => tr("Noren doesn't close. Try again in a moment.").into(), Stop::Newer => tr("A newer Noren is installed already. Remove it first if you really want this older one.").into(),
        Stop::Link => tr("Noren's folder or shortcut is a link to somewhere else, so nothing was changed.").into(), Stop::Windows(c) => crate::fill!("Windows didn't allow it (error {c}). Nothing was changed.", c = c), Stop::Held(c) => crate::fill!("Windows holds on to the program (error {c}). Noren is still there. Try again in a moment.", c = c) } }
}
fn no(e: io::Error) -> Stop { Stop::Windows(e.raw_os_error().unwrap_or(0)) }
/// A scanner may hold a new file for a moment.
fn patient<T>(mut work: impl FnMut() -> io::Result<T>) -> io::Result<T> { let end = Instant::now() + Duration::from_secs(5); loop { match work() { Err(e) if matches!(e.raw_os_error(), Some(5 | 32 | 33)) && Instant::now() < end => std::thread::sleep(Duration::from_millis(100)), r => return r } } }
fn gone(p: &Path) -> io::Result<()> { patient(|| match fs::remove_file(p) { Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()), r => r }) }
fn numbers(v: &str) -> Vec<u32> { v.split(['.', '-']).map_while(|n| n.parse().ok()).collect() }

// ---- Windows' list of apps ----

fn read(name: &str) -> Option<String> { if cfg!(test) { return None; } unsafe { let mut b = [0u16; 512]; let mut n = 1024; (RegGetValueW(HKEY_CURRENT_USER, wide(LISTED).as_ptr(), wide(name).as_ptr(), RRF_RT_REG_SZ, null_mut(), b.as_mut_ptr() as _, &mut n) == 0).then(|| String::from_utf16_lossy(&b[..(n as usize / 2).saturating_sub(1)])) } }
fn list(p: &Place) -> bool {
    if cfg!(test) { return true; } let exe = p.exe(); let k = wide(LISTED); let out = format!("\"{}\" --uninstall", exe.display());
    let s = |n: &str, v: &str| { let v = wide(v); unsafe { RegSetKeyValueW(HKEY_CURRENT_USER, k.as_ptr(), wide(n).as_ptr(), REG_SZ, v.as_ptr() as _, v.len() as u32 * 2) == 0 } }; let d = |n: &str, v: u32| unsafe { RegSetKeyValueW(HKEY_CURRENT_USER, k.as_ptr(), wide(n).as_ptr(), REG_DWORD, &v as *const _ as _, 4) == 0 };
    [("DisplayName", "Noren"), ("DisplayVersion", VERSION), ("Publisher", "invictus-1"), ("DisplayIcon", &exe.display().to_string()), ("InstallLocation", &p.program.display().to_string()), ("UninstallString", &out), ("QuietUninstallString", &format!("{out} --silent"))].iter().fold(true, |a, (n, v)| s(n, v) && a) & d("EstimatedSize", fs::metadata(&exe).map_or(0, |m| m.len().div_ceil(1024) as u32)) & d("NoModify", 1) & d("NoRepair", 1)
}

// ---- the shortcut ----

/// COM wants a thread of its own.
fn com<T: Send + 'static>(f: impl FnOnce() -> windows::core::Result<T> + Send + 'static) -> Option<T> { std::thread::spawn(move || unsafe { if CoInitializeEx(None, COINIT_APARTMENTTHREADED).is_err() { return None; } let r = f().ok(); CoUninitialize(); r }).join().ok().flatten() }
fn link(p: &Place, at: &Path) -> bool {
    // One of that name that leads to something else is somebody's own.
    if at.is_file() && !leads(at).is_some_and(|t| t.rsplit('\\').next().is_some_and(|f| f.starts_with("noren") && f.ends_with(".exe"))) { return true; }
    if let Some(d) = at.parent() { let _ = fs::create_dir_all(d); } let (at, exe, dir, about) = (wide(&at.to_string_lossy()), wide(&p.exe().to_string_lossy()), wide(&p.program.to_string_lossy()), wide(tr("A quick Start menu, for the Windows key and the Start button"))); /* The shortcut stays red: Windows' own Start keeps the first picture it ever saw of one. */ let sign = 0;
    com(move || unsafe { let l: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?; l.SetPath(PCWSTR(exe.as_ptr()))?; l.SetWorkingDirectory(PCWSTR(dir.as_ptr()))?; l.SetDescription(PCWSTR(about.as_ptr()))?; l.SetIconLocation(PCWSTR(exe.as_ptr()), sign)?; l.cast::<IPersistFile>()?.Save(PCWSTR(at.as_ptr()), true) }).is_some()
}
/// Where a shortcut leads, in small letters.
fn leads(at: &Path) -> Option<String> { let a = wide(&at.to_string_lossy()); com(move || unsafe { let l: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?; l.cast::<IPersistFile>()?.Load(PCWSTR(a.as_ptr()), STGM_READ)?; let mut b = [0u16; 1024]; l.GetPath(&mut b, null_mut(), SLGP_RAWPATH.0 as u32)?; let n = b.iter().position(|c| *c == 0).unwrap_or(0); Ok(String::from_utf16_lossy(&b[..n]).to_lowercase()) }) }
/// Only a shortcut to this program goes.
fn unlink(p: &Place, at: &Path) { if at.is_file() && leads(at) == Some(p.exe().to_string_lossy().to_lowercase()) { let _ = gone(at); } }

// ---- a Noren that runs ----

/// Every program that runs, by its number and the name of its file.
fn running() -> Vec<(u32, String)> { unsafe {
    let s = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0); if s == INVALID_HANDLE_VALUE { return vec![]; } let mut e: PROCESSENTRY32W = std::mem::zeroed(); e.dwSize = size_of::<PROCESSENTRY32W>() as u32; let mut v = vec![]; let mut ok = Process32FirstW(s, &mut e);
    while ok != 0 { let n = e.szExeFile.iter().position(|c| *c == 0).unwrap_or(0); v.push((e.th32ProcessID, String::from_utf16_lossy(&e.szExeFile[..n]).to_lowercase())); ok = Process32NextW(s, &mut e); } CloseHandle(s); v
} }
/// Another Start menu that wants the same key.
pub fn rival() -> Option<&'static str> { if cfg!(test) { return None; } let v = running(); [("start11", "Start11"), ("startmenu.exe", "Open-Shell")].into_iter().find(|(p, _)| v.iter().any(|x| x.1.starts_with(p))).map(|x| x.1) }
fn path_of(id: u32) -> Option<PathBuf> { unsafe { let p = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, id); if p.is_null() { return None; } let mut b = vec![0u16; 32768]; let mut n = b.len() as u32; let ok = QueryFullProcessImageNameW(p, 0, b.as_mut_ptr(), &mut n) != 0; CloseHandle(p); ok.then(|| PathBuf::from(String::from_utf16_lossy(&b[..n as usize]))) } }
/// The same file, also if one of them leads there through a folder that lies somewhere else.
fn same(a: &Path, b: &Path) -> bool { a.to_string_lossy().to_lowercase() == b.to_string_lossy().to_lowercase() || matches!((fs::canonicalize(a), fs::canonicalize(b)), (Ok(a), Ok(b)) if a == b) }
/// The menu that runs, from wherever it was started: only one can have the key.
fn menu() -> Option<(HWND, u32)> { let h = unsafe { FindWindowW(wide(&crate::class()).as_ptr(), null()) }; let mut id = 0; if h.is_null() { return None; } unsafe { GetWindowThreadProcessId(h, &mut id); } Some((h, id)) }
/// All runs of the one at `exe`, and of the one whose menu is there: menu, doorman, helper. Never this one.
fn runs_of(exe: &Path, other: Option<&Path>) -> Vec<u32> { let me = std::process::id(); let of = |p: &Path| p.file_name().map(|n| n.to_string_lossy().to_lowercase()).unwrap_or_default(); let names = [of(exe), other.map(of).unwrap_or_default()]; running().into_iter().filter(|(id, n)| *id != me && names.contains(n)).filter(|(id, _)| path_of(*id).is_some_and(|p| same(&p, exe) || other.is_some_and(|o| same(&p, o)))).map(|x| x.0).collect() }
/// Asks it to end, and waits until all of it has. True if one was running. The taskbar is asked too: it may still be there when the menu has given up. If something of it
/// doesn't end, what was asked to leave comes back.
fn end(p: &Place) -> Result<bool, Stop> { if cfg!(test) { return Ok(false); } unsafe {
    let m = menu(); let other = m.and_then(|m| path_of(m.1)).filter(|o| !same(o, &p.exe())); let left = || runs_of(&p.exe(), other.as_deref()); if left().is_empty() { return Ok(false); }
    // Asked again and again: a taskbar that only just starts doesn't hear the first time, and the one of 1.0.1 and before may be started once more by its watcher while it ends.
    let end = Instant::now() + Duration::from_secs(30); while Instant::now() < end { if let Some((h, _)) = menu() { PostMessageW(h, crate::LEAVE, 0, 0); } crate::bar::leave(); let next = (Instant::now() + Duration::from_millis(700)).min(end);
        let v = left(); if v.is_empty() { break; } for id in v { let h = OpenProcess(PROCESS_SYNCHRONIZE, 0, id); if !h.is_null() { WaitForSingleObject(h, next.saturating_duration_since(Instant::now()).as_millis() as u32); CloseHandle(h); } } }
    if runs_of(&p.exe(), other.as_deref()).is_empty() { Ok(true) } else { if m.is_some() { begin(p); } Err(Stop::Open) }
} }
/// Starts it without opening the menu.
pub fn begin(p: &Place) -> bool { std::process::Command::new(p.exe()).arg(door::QUIET).current_dir(&p.program).spawn().is_ok() }
/// Opens its menu. While the setup is in front it may hand that on.
pub fn open(p: &Place) { if let Some((h, id)) = menu() { unsafe { AllowSetForegroundWindow(id); PostMessageW(h, crate::OPEN, 0, 0); } } else { let _ = std::process::Command::new(p.exe()).current_dir(&p.program).spawn(); } }

// ---- the work ----

pub struct Installed { /** One was running before. */ pub ran: bool, /** The shortcut and the entry in Windows' list are there. */ pub whole: bool }
/// Writes a file beside its place and reads it back. Nobody may change ours while it is read.
fn stage(p: &Place, me: &Path) -> io::Result<()> {
    let to = p.fresh(); gone(&to)?; let mut mine = vec![]; io::Read::read_to_end(&mut fs::OpenOptions::new().read(true).share_mode(1).open(me)?, &mut mine)?;
    { let mut f = fs::File::create_new(&to)?; io::Write::write_all(&mut f, &mine)?; f.sync_all()?; } if patient(|| fs::read(&to))? != mine { return Err(io::Error::from_raw_os_error(ERROR_CRC as i32)); } Ok(())
}
/// `start`: whether it starts with Windows from now on. None leaves that as it is.
pub fn install(p: &Place, me: &Path, start: Option<bool>) -> Result<Installed, Stop> {
    if !p.plain() { return Err(Stop::Link); } if p.installed().is_some_and(|v| numbers(&v) > numbers(VERSION)) { return Err(Stop::Newer); }
    let first = !p.program.exists(); fs::create_dir_all(&p.program).map_err(no)?;
    // The old one runs until the new one lies ready and is proven. Then one step: the old one or the new one is there, never neither.
    let r = stage(p, me).map_err(no).and_then(|()| { let ran = end(p)?; patient(|| fs::rename(p.fresh(), p.exe())).map_err(|e| { if ran { begin(p); } if matches!(e.raw_os_error(), Some(5 | 32)) { Stop::Open } else { no(e) } })?; Ok(ran) });
    let ran = match r { Ok(v) => v, Err(e) => { let _ = gone(&p.fresh()); if first { let _ = fs::remove_dir(&p.program); } return Err(e); } };
    let mut whole = fs::write(p.program.join(BACK), include_bytes!("../Back to Windows.cmd")).is_ok(); whole &= list(p); whole &= link(p, &p.menu);
    // An entry of another Noren, one to try out for example, would lead to nothing once that one is thrown away.
    if !cfg!(test) { let on = start.unwrap_or_else(door::is_listed); if on { whole &= door::list(&p.exe(), true).is_ok(); if start.is_some() { crate::early::allow(); } crate::early::set(&p.exe(), &p.home, true, if start.is_some() { crate::early::Ask::Once } else { crate::early::Ask::Never }); } else if start.is_some() { whole &= door::list(&p.exe(), false).is_ok(); crate::early::set(&p.exe(), &p.home, false, crate::early::Ask::Never); } } Ok(Installed { ran, whole })
}
/// Takes the program away, and what is made anew any time. `everything`: what is pinned, the picture and the settings too.
pub fn remove(p: &Place, everything: bool) -> Result<(), Stop> {
    if !p.plain() { return Err(Stop::Link); } let ran = end(p)?;
    // Ended by force before, Noren's taskbar may have left Windows' own hidden. Nobody could bring it back once the program is gone.
    if !cfg!(test) { crate::bar::rescue(); }
    aside(p).map_err(|e| { if ran { begin(p); } Stop::Held(e.raw_os_error().unwrap_or(0)) })?; if !cfg!(test) { if door::leads_to(&p.exe()) { let _ = door::list(&p.exe(), false); } /* The task goes by itself, also if somebody took the entry away before. */ crate::early::forget(&p.exe(), &p.home); unsafe { RegDeleteTreeW(HKEY_CURRENT_USER, wide(LISTED).as_ptr()); } }
    unlink(p, &p.menu); let _ = gone(&p.fresh()); let _ = gone(&p.program.join(BACK)); let _ = fs::remove_dir(&p.program);
    // Kaidō's lists stay. Only a file of ours that was half written goes from there.
    if let Ok(v) = fs::read_dir(p.other.join("Names")) { for f in v.flatten() { if f.path().extension().is_some_and(|e| e == "noren") && f.file_type().is_ok_and(|t| t.is_file()) { let _ = gone(&f.path()); } } }
    for d in ["Names"].iter().chain(if everything { &["Problems", "Pinned"][..] } else { &[] }) { clear(&p.home.join(d)); } for f in ["apps.bin", "apps.new", "ended.txt", "gave up.txt", "speed.txt", "early no.txt", "bar hidden.txt", "Licences.txt"] { let _ = gone(&p.home.join(f)); }
    if everything { for f in ["set.txt", "set.new", "asked.txt", "asked.new", "pins.txt", "pins.new", "pins.old", "behind.bin", "behind.new", "bar on.txt", "bar pinned.txt", "bar pinned.new", "bar pins.txt", "bar signs.txt", "bar signs.new", "bar trouble.txt", "bar marks.bin", "bar windows.txt", "weather.txt"] { let _ = gone(&p.home.join(f)); } } let _ = fs::remove_dir(&p.home); Ok(())
}
/// One of our own folders with only files in it. Never through a link.
fn clear(d: &Path) { if fs::symlink_metadata(d).is_ok_and(|m| m.is_dir()) { if let Ok(v) = fs::read_dir(d) { for f in v.flatten() { if f.file_type().is_ok_and(|t| t.is_file()) { let _ = gone(&f.path()); } } } let _ = fs::remove_dir(d); } }
/// A running program can't be deleted, but it can be moved. Windows clears its folder for temporary files itself.
fn aside(p: &Place) -> io::Result<()> { let exe = p.exe(); if fs::remove_file(&exe).is_ok() || !exe.exists() { return Ok(()); } let n = format!("noren-removed-{}.tmp", std::process::id()); patient(|| fs::rename(&exe, std::env::temp_dir().join(&n)).or_else(|_| fs::rename(&exe, p.program.with_file_name(&n)))) }

/// Started with "Run as administrator" while the person's other programs have fewer rights. Nothing here needs them.
fn raised() -> bool { unsafe { let mut t = null_mut(); if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut t) == 0 { return false; } let (mut k, mut n) = (0i32, 0); let ok = GetTokenInformation(t, TokenElevationType, &mut k as *mut _ as _, 4, &mut n) != 0; CloseHandle(t); ok && k == TokenElevationTypeFull } }
fn tell(s: &str) { unsafe { MessageBoxW(null_mut(), wide(s).as_ptr(), wide("Noren").as_ptr(), MB_OK | MB_ICONWARNING); } }
/// The colours as they are kept, and the language.
fn kept() { let s = fs::read_to_string(crate::home().join("set.txt")).unwrap_or_default(); crate::words::load(&s); crate::theme::load(&s); crate::theme::wear(crate::theme::named(s.lines().find_map(|l| l.strip_prefix("colours=")).unwrap_or_default())); }
/// Writes down the chosen colours and leaves everything else in that file as it is.
pub fn colours(home: &Path) { let f = home.join("set.txt"); let s = fs::read_to_string(&f).unwrap_or_default(); let mut v: Vec<&str> = s.lines().filter(|l| !l.starts_with("colours=")).collect(); let c = format!("colours={}", crate::theme::now().name); v.push(&c); let _ = fs::create_dir_all(home); crate::apps::write(&f, (v.join("\n") + "\n").as_bytes()); }

/// Runs the setup and returns its exit code. None: this start isn't the setup's.
pub fn run() -> Option<i32> {
    let args: Vec<String> = std::env::args_os().skip(1).map(|a| a.to_string_lossy().into_owned()).collect(); let me = std::env::current_exe().ok()?; let mode = mode(&args, &me)?; let quiet = args.iter().any(|a| a == "--silent"); kept();
    let refuse = |s: &str, c| { if !quiet { tell(s); } Some(c) }; if raised() { return refuse(tr("Noren is only for your own Windows account and needs no administrator. Open this file with a double click."), 6); }
    let Some(p) = Place::get() else { return refuse(tr("Windows didn't say where your programs belong."), 1) }; if !door::first("setup") { return refuse(tr("Noren's setup is open already."), 7); }
    if quiet { return Some(match mode { Mode::Install => install(&p, &me, None).map(|d| { if d.ran { begin(&p); } }), Mode::Remove => remove(&p, false) }.map_or_else(|e| e.code(), |()| 0)); }
    Some(crate::welcome::show(mode, p, me))
}

#[cfg(test)]
mod tests {
    use super::*;
    fn made_up(n: &str) -> (PathBuf, Place) { let b = crate::home().join(n); fs::create_dir_all(&b).unwrap(); let p = Place { program: b.join("Programs").join("Noren"), home: b.join("Noren"), other: b.join("Kaido"), menu: b.join("Menu").join("Noren.lnk") }; (b, p) }
    #[test]
    fn a_name_or_a_word_makes_it_the_setup() {
        let m = |a: &[&str], e: &str| mode(&a.iter().map(|s| s.to_string()).collect::<Vec<_>>(), Path::new(e)); assert_eq!(m(&[], r"C:\d\Noren Setup 0.5.0.exe"), Some(Mode::Install)); assert_eq!(m(&["--uninstall"], r"C:\p\Noren.exe"), Some(Mode::Remove)); assert_eq!(m(&[], r"C:\Setups\Noren.exe"), None); assert_eq!(m(&["--menu", "12"], r"C:\p\Noren.exe"), None);
        assert!(numbers("1.10.0") > numbers("1.9.9") && numbers("1.0") < numbers("1.0.1"));
    }
    #[test]
    fn puts_in_and_takes_out_only_its_own() {
        let (b, p) = made_up("setup"); let me = b.join("Noren Setup.exe"); fs::write(&me, b"made up, one").unwrap(); let r = install(&p, &me, None).unwrap(); assert!(!r.ran && r.whole); assert_eq!(fs::read(p.exe()).unwrap(), b"made up, one"); assert!(p.menu.is_file() && p.program.join(BACK).is_file() && !p.fresh().exists());
        fs::write(&me, b"made up, two").unwrap(); install(&p, &me, None).unwrap(); assert_eq!(fs::read(p.exe()).unwrap(), b"made up, two");
        // What isn't ours stays: a file somebody put there, a shortcut to something else, Kaidō's lists.
        fs::write(p.program.join("mine.txt"), "x").unwrap(); for (h, d, f) in [(&p.home, "Names", "C.names"), (&p.home, "Names", "C.noren"), (&p.home, "Problems", "a"), (&p.other, "Names", "C.names"), (&p.other, "Names", "D.noren")] { fs::create_dir_all(h.join(d)).unwrap(); fs::write(h.join(d).join(f), "x").unwrap(); }
        for f in ["bar pinned.txt", "bar signs.txt", "bar on.txt", "weather.txt"] { fs::write(p.home.join(f), "1").unwrap(); } fs::write(p.home.join("set.txt"), "key=0\ncolours=Pine\nlanguage=de\n").unwrap(); crate::theme::wear(crate::theme::named("Umi")); colours(&p.home); assert_eq!(fs::read_to_string(p.home.join("set.txt")).unwrap(), "key=0\nlanguage=de\ncolours=Umi\n"); for f in ["pins.txt", "behind.bin", "apps.bin", "speed.txt"] { fs::write(p.home.join(f), "x").unwrap(); }
        remove(&p, false).unwrap(); let is = |s: &str| p.home.join(s).exists(); assert!(!p.exe().exists() && !p.menu.exists() && p.program.join("mine.txt").exists() && !p.program.join(BACK).exists()); assert!(!is("Names") && !is("apps.bin") && !is("speed.txt") && is("Problems") && is("set.txt") && is("pins.txt") && is("behind.bin")); assert!(p.other.join(r"Names\C.names").exists() && !p.other.join(r"Names\D.noren").exists());
        let other = b.join("elsewhere.exe"); fs::write(&other, "x").unwrap(); let (t, a) = (wide(&other.to_string_lossy()), wide(&p.menu.to_string_lossy())); com(move || unsafe { let l: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?; l.SetPath(PCWSTR(t.as_ptr()))?; l.cast::<IPersistFile>()?.Save(PCWSTR(a.as_ptr()), true) }).unwrap();
        install(&p, &me, None).unwrap(); assert_eq!(leads(&p.menu), Some(other.to_string_lossy().to_lowercase())); remove(&p, true).unwrap(); assert!(p.menu.exists() && !p.home.exists());
    }
    #[test]
    fn a_link_stops_it() {
        let (b, p) = made_up("linked"); let me = b.join("Setup.exe"); fs::write(&me, "x").unwrap(); let to = b.join("elsewhere"); fs::create_dir_all(&to).unwrap(); fs::create_dir_all(p.program.parent().unwrap()).unwrap(); let ok = std::process::Command::new("cmd").args(["/c", "mklink", "/J"]).arg(&p.program).arg(&to).output().unwrap().status.success(); assert!(ok);
        assert_eq!(install(&p, &me, None).err(), Some(Stop::Link)); assert_eq!(remove(&p, true), Err(Stop::Link)); assert_eq!(fs::read_dir(&to).unwrap().count(), 0); fs::remove_dir(&p.program).unwrap();
        assert!(matches!(install(&p, &b.join("not there.exe"), None), Err(Stop::Windows(2)))); assert!(!p.program.exists());
    }
}

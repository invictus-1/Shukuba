//! Installs and removes Kaidō, only for this Windows account and without an administrator. The setup is Kaidō's own file: called
//! "Kaido Setup …" it opens `doorway.rs`, and installing copies that same file. Nothing is downloaded, nothing starts with Windows unless
//! somebody switched that on in Kaidō, and nothing is started unseen. The rules are Hikyaku's (`../../飛脚/src/setup.rs`): the new file is proven before the old one goes, only our
//! own things are taken away, a link in place of a folder stops everything.
//!
//! Removing never touches what somebody deleted but still has in Kaidō's bin, nor a copy that isn't finished: those stay, with their lists.
//! `--silent` works without a window and answers with its exit code.
use crate::{journey::KINDS, bin, place, safe::wide, words::tr};
use std::{fs, io, os::windows::fs::OpenOptionsExt, path::{Path, PathBuf}, ptr::{null, null_mut}, time::{Duration, Instant}};
use windows::{core::{Interface, PCWSTR}, Win32::{System::Com::*, UI::Shell::{IShellLinkW, ShellLink, SLGP_RAWPATH}}};
use windows_sys::Win32::{Foundation::*, Security::*, System::{Registry::*, Threading::*}, UI::{Shell::*, WindowsAndMessaging::*}};

pub const VERSION: &str = env!("CARGO_PKG_VERSION");
pub const EXE: &str = "Kaido.exe"; const BACK: &str = "Back to Windows.cmd"; const LOGO: &str = "Logo"; const LISTED: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall\Kaido";

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Mode { Install, Remove }
/// Whether this start is the setup's: by its argument, or by its name.
pub fn mode(args: &[String], exe: &Path) -> Option<Mode> { let has = |s: &str| args.iter().any(|a| a == s); if has("--uninstall") { Some(Mode::Remove) } else if has("--setup") || exe.file_stem().is_some_and(|s| s.to_string_lossy().to_lowercase().contains("setup")) { Some(Mode::Install) } else { None } }

/// Where everything goes. One value holds all of it, so that a test never reaches the real one.
#[derive(Clone)]
pub struct Place { pub program: PathBuf, pub home: PathBuf, menu: PathBuf, desktop: Option<PathBuf> }
impl Place {
    pub fn get() -> Option<Place> { let f = |id| bin::known(id).map(PathBuf::from).filter(|p| p.is_absolute()); Some(Place { program: f(&FOLDERID_LocalAppData)?.join(r"Programs\Kaido"), home: bin::home().clone(), menu: f(&FOLDERID_Programs)?.join("Kaidō.lnk"), desktop: f(&FOLDERID_Desktop).map(|d| d.join("Kaidō.lnk")) }) }
    pub fn exe(&self) -> PathBuf { self.program.join(EXE) }
    fn fresh(&self) -> PathBuf { self.program.join("Kaido.new.exe") }
    /// The version that is there. Empty if it is there and Windows' list doesn't know it.
    pub fn installed(&self) -> Option<String> { self.exe().is_file().then(|| read("DisplayVersion").unwrap_or_default()) }
    /// The picture it was put there with. One from before there were several had the first.
    pub fn picture(&self) -> Option<u8> { self.installed().map(|_| read(PICTURE).and_then(|s| s.parse().ok()).filter(|k| *k < KINDS).unwrap_or(0)) }
    pub fn on_desktop(&self) -> bool { self.desktop.as_ref().is_some_and(|d| d.is_file()) }
    /// A link in place of one of these could lead our work somewhere else. (A file that OneDrive keeps isn't one.)
    fn plain(&self) -> bool { [&self.program, &self.exe(), &self.fresh(), &self.program.join(BACK), &self.home, &self.menu].into_iter().chain(self.desktop.as_ref()).all(|p| match fs::symlink_metadata(p) { Ok(m) => !m.file_type().is_symlink(), Err(e) => e.kind() == io::ErrorKind::NotFound }) }
}
#[derive(Debug, PartialEq, Clone)]
pub enum Stop { /** It is open and doesn't close, a copy runs for example. */ Open, Newer, Link, Windows(i32), /** Removing: Windows doesn't let go of the program. */ Held(i32) }
impl Stop {
    fn code(&self) -> i32 { match self { Stop::Windows(_) | Stop::Held(_) => 1, Stop::Open => 2, Stop::Newer => 3, Stop::Link => 4 } }
    pub fn text(&self) -> String { match self {
        Stop::Open => tr("Kaidō is still open. Let its copying finish or stop it, close the window, then try again.").into(), Stop::Newer => tr("A newer Kaidō is installed already. Remove it first if you really want this older one.").into(),
        Stop::Link => tr("Kaidō's folder or shortcut is a link to somewhere else, so nothing was changed.").into(), Stop::Windows(c) => crate::fill!("Windows didn't allow it (error {c}). Nothing was changed.", c = c), Stop::Held(c) => crate::fill!("Windows holds on to the program (error {c}). Kaidō is still there, and folders open in Explorer. Try again in a moment.", c = c) } }
}
fn no(e: io::Error) -> Stop { Stop::Windows(e.raw_os_error().unwrap_or(0)) }
/// A scanner may hold a new file for a moment.
fn patient<T>(mut work: impl FnMut() -> io::Result<T>) -> io::Result<T> { let end = Instant::now() + Duration::from_secs(5); loop { match work() { Err(e) if matches!(e.raw_os_error(), Some(5 | 32 | 33)) && Instant::now() < end => std::thread::sleep(Duration::from_millis(100)), r => return r } } }
fn gone(p: &Path) -> io::Result<()> { patient(|| match fs::remove_file(p) { Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()), r => r }) }
fn numbers(v: &str) -> Vec<u32> { v.split(['.', '-']).map_while(|n| n.parse().ok()).collect() }

/// The pictures take turns: each time the one after the last, on a new PC any of them. The way back is through the one it came with.
pub fn turn(mode: Mode, last: Option<u8>, any: u64) -> u8 { match (mode, last) { (Mode::Remove, l) => l.unwrap_or(0), (_, Some(l)) => (l + 1) % KINDS, _ => (any % KINDS as u64) as u8 } }

// ---- Windows' list of apps ----

const PICTURE: &str = "Picture";
/// Kept in Kaidō's own entry, so it goes with it.
pub fn showed(kind: u8) { if cfg!(test) { return; } let v = wide(&kind.to_string()); unsafe { RegSetKeyValueW(HKEY_CURRENT_USER, wide(LISTED).as_ptr(), wide(PICTURE).as_ptr(), REG_SZ, v.as_ptr() as _, v.len() as u32 * 2); } }

fn read(name: &str) -> Option<String> { if cfg!(test) { return None; } unsafe { let mut b = [0u16; 512]; let mut n = 1024; (RegGetValueW(HKEY_CURRENT_USER, wide(LISTED).as_ptr(), wide(name).as_ptr(), RRF_RT_REG_SZ, null_mut(), b.as_mut_ptr() as _, &mut n) == 0).then(|| String::from_utf16_lossy(&b[..(n as usize / 2).saturating_sub(1)])) } }
fn list(p: &Place) -> bool {
    if cfg!(test) { return true; } let exe = p.exe(); let k = wide(LISTED); let out = format!("\"{}\" --uninstall", exe.display());
    let s = |n: &str, v: &str| { let v = wide(v); unsafe { RegSetKeyValueW(HKEY_CURRENT_USER, k.as_ptr(), wide(n).as_ptr(), REG_SZ, v.as_ptr() as _, v.len() as u32 * 2) == 0 } }; let d = |n: &str, v: u32| unsafe { RegSetKeyValueW(HKEY_CURRENT_USER, k.as_ptr(), wide(n).as_ptr(), REG_DWORD, &v as *const _ as _, 4) == 0 };
    [("DisplayName", "Kaidō"), ("DisplayVersion", VERSION), ("Publisher", "invictus-1"), ("DisplayIcon", &exe.display().to_string()), ("InstallLocation", &p.program.display().to_string()), ("UninstallString", &out), ("QuietUninstallString", &format!("{out} --silent"))].iter().fold(true, |a, (n, v)| s(n, v) && a) & d("EstimatedSize", fs::metadata(&exe).map_or(0, |m| m.len().div_ceil(1024) as u32)) & d("NoModify", 1) & d("NoRepair", 1)
}

// ---- shortcuts ----

/// COM wants a thread of its own.
fn com<T: Send + 'static>(f: impl FnOnce() -> windows::core::Result<T> + Send + 'static) -> Option<T> { std::thread::spawn(move || unsafe { if CoInitializeEx(None, COINIT_APARTMENTTHREADED).is_err() { return None; } let r = f().ok(); CoUninitialize(); r }).join().ok().flatten() }
fn link(p: &Place, at: &Path) -> bool {
    // One of that name that leads to something else is somebody's own.
    if at.is_file() && !leads(at).is_some_and(|t| t.rsplit('\\').next().is_some_and(|f| f.starts_with("kaid") && f.ends_with(".exe"))) { return true; }
    if let Some(d) = at.parent() { let _ = fs::create_dir_all(d); } let (at, exe, dir, about) = (wide(&at.to_string_lossy()), wide(&p.exe().to_string_lossy()), wide(&p.program.to_string_lossy()), wide(tr("Opens folders at once, deletes without waiting, finds every file")));
    com(move || unsafe { let l: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?; l.SetPath(PCWSTR(exe.as_ptr()))?; l.SetWorkingDirectory(PCWSTR(dir.as_ptr()))?; l.SetDescription(PCWSTR(about.as_ptr()))?; l.cast::<IPersistFile>()?.Save(PCWSTR(at.as_ptr()), true) }).is_some()
}
/// The logo as a file, for a theme other than the green one, which the program file has already. Each theme has a file of its own: Windows remembers a picture by its place.
fn logo(p: &Place) -> Option<PathBuf> {
    let t = crate::theme::index(); if t == crate::mark::GREEN { return None; } let d = p.home.join(LOGO); fs::create_dir_all(&d).ok()?; if !fs::symlink_metadata(&d).ok()?.is_dir() { return None; }
    let at = d.join(format!("{}.ico", crate::theme::ALL[t].name)); let b = crate::mark::file(t, &[16, 20, 24, 32, 40, 48, 64, 96, 128, 256]); if !fs::read(&at).is_ok_and(|o| o == b) { fs::write(&at, &b).ok()?; } Some(at)
}
/// Our own shortcut on the desktop gets the logo in the theme's colours. The one in Start stays green: Windows keeps the first picture it saw there.
fn dye(p: &Place) -> bool {
    static ONE: std::sync::Mutex<()> = std::sync::Mutex::new(()); let _one = ONE.lock().unwrap_or_else(|e| e.into_inner()); let exe = p.exe(); let me = exe.to_string_lossy().to_lowercase();
    let Some(at) = p.desktop.as_ref().filter(|at| at.is_file() && leads(at).as_deref() == Some(&me)) else { return false };
    paint(at, &logo(p).unwrap_or_else(|| exe.clone()), &exe)
}
/// Another picture for a shortcut. True if it had another one before.
fn paint(at: &Path, of: &Path, exe: &Path) -> bool {
    let green = of == exe; let of = wide(&of.to_string_lossy()); let at = wide(&at.to_string_lossy()); com(move || unsafe {
        let l: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?; let f = l.cast::<IPersistFile>()?; f.Load(PCWSTR(at.as_ptr()), STGM_READWRITE)?; let (mut b, mut n) = ([0u16; 1024], 0); l.GetIconLocation(&mut b, &mut n)?; let k = b.iter().position(|c| *c == 0).unwrap_or(0); if b[..k] == of[..of.len() - 1] || green && k == 0 { return Ok(false); }
        l.SetIconLocation(PCWSTR(of.as_ptr()), 0)?; f.Save(PCWSTR(at.as_ptr()), true)?; SHChangeNotify(SHCNE_UPDATEITEM as i32, SHCNF_PATHW | SHCNF_FLUSHNOWAIT, at.as_ptr() as _, null_mut()); Ok(true) }) == Some(true)
}
/// The one that somebody pinned to the taskbar keeps the picture it was pinned with, so ours gets the theme's, as a browser does it for its profiles.
/// Only a pin that leads to this very program, or to one it takes the place of.
fn dye_pins(p: &Place, dir: &Path, me: &Path) -> usize {
    let low = me.to_string_lossy().to_lowercase(); let all: Vec<PathBuf> = fs::read_dir(dir).into_iter().flatten().flatten().map(|e| e.path()).filter(|q| q.extension().is_some_and(|x| x.eq_ignore_ascii_case("lnk")) && fs::symlink_metadata(q).is_ok_and(|m| m.is_file() && m.len() < 65536)).collect();
    let mut v: Vec<&PathBuf> = all.iter().filter(|q| leads(q).as_deref() == Some(&low)).collect(); let mut new = 0;
    // A newer Kaidō takes the place of the one before it, as an update would: otherwise the pin starts the old one for ever.
    if v.is_empty() { if let Some(q) = all.iter().find(|q| leads(q).is_some_and(|t| older(Path::new(&t), p, me))) { if repoint(q, me) { v.push(q); new = 1; } } }
    if v.is_empty() { return 0; } let of = logo(p).unwrap_or_else(|| me.into()); let two = twin(p); v.iter().filter(|q| { let s = shown(q); /* Its double is just as right. */ !(s.is_some() && s.as_deref() == two.as_deref()) && paint(q, &of, me) }).count().max(new)
}
/// The same picture in a second file.
fn twin(p: &Place) -> Option<PathBuf> { let d = p.home.join(LOGO); fs::create_dir_all(&d).ok()?; if !fs::symlink_metadata(&d).ok()?.is_dir() { return None; } let t = crate::theme::index(); let at = d.join(format!("{} 2.ico", crate::theme::ALL[t].name)); let b = crate::mark::file(t, &[16, 20, 24, 32, 40, 48, 64, 96, 128, 256]); if !fs::read(&at).is_ok_and(|o| o == b) { fs::write(&at, &b).ok()?; } Some(at) }
/// The file a shortcut has its picture from.
fn shown(at: &Path) -> Option<PathBuf> { let at = wide(&at.to_string_lossy()); com(move || unsafe { let l: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?; l.cast::<IPersistFile>()?.Load(PCWSTR(at.as_ptr()), STGM_READ)?; let (mut b, mut n) = ([0u16; 1024], 0); l.GetIconLocation(&mut b, &mut n)?; let k = b.iter().position(|c| *c == 0).unwrap_or(0); Ok(PathBuf::from(String::from_utf16_lossy(&b[..k]))) }) }
/// This program is a Kaidō that isn't newer than this one, or was one and is gone. Of two that are just as new, whoever opens one wants that one, as with
/// the window. The one that is installed is never pushed aside by a trial.
fn older(it: &Path, p: &Place, me: &Path) -> bool {
    let low = |p: &Path| p.to_string_lossy().to_lowercase(); let name = it.file_name().map(|n| n.to_string_lossy().to_lowercase()).unwrap_or_default(); if !name.starts_with("kaido") || name.contains("setup") || low(it) == low(&p.exe()) && low(me) != low(&p.exe()) { return false; }
    /* A drive that isn't there says nothing about the file. */ if !it.exists() { return it.ancestors().last().is_some_and(|d| d.exists()); } matches!((made_as(it), made_as(me)), (Some((a, v)), Some((b, w))) if a == b && a.starts_with("Kaid") && v <= w)
}
/// Another program is a Kaidō too, and from after this one.
pub fn newer(it: &Path, me: &Path) -> bool { matches!((made_as(it), made_as(me)), (Some((a, v)), Some((b, w))) if a == b && a.starts_with("Kaid") && v > w) }
/// What a program calls itself, and its version.
fn made_as(at: &Path) -> Option<(String, [u16; 4])> { use windows_sys::Win32::Storage::FileSystem::*; unsafe {
    let f = wide(&at.to_string_lossy()); let n = GetFileVersionInfoSizeW(f.as_ptr(), null_mut()); if n == 0 || n > 1 << 20 { return None; } let mut b = vec![0u8; n as usize]; if GetFileVersionInfoW(f.as_ptr(), 0, n, b.as_mut_ptr() as _) == 0 { return None; }
    let ask = |k: &str| { let (mut p, mut n) = (null_mut(), 0u32); (VerQueryValueW(b.as_ptr() as _, wide(k).as_ptr(), &mut p, &mut n) != 0 && !p.is_null() && n > 0).then_some((p, n as usize)) };
    let (v, n) = ask("\\")?; if n < size_of::<VS_FIXEDFILEINFO>() { return None; } let v = std::ptr::read_unaligned(v as *const VS_FIXEDFILEINFO); let (t, _) = ask(r"\VarFileInfo\Translation").filter(|t| t.1 >= 4)?; let t = std::ptr::read_unaligned(t as *const [u16; 2]);
    let (s, n) = ask(&format!(r"\StringFileInfo\{:04x}{:04x}\ProductName", t[0], t[1]))?; let s = String::from_utf16_lossy(std::slice::from_raw_parts(s as *const u16, n)); Some((s.trim_end_matches('\0').into(), [(v.dwFileVersionMS >> 16) as u16, v.dwFileVersionMS as u16, (v.dwFileVersionLS >> 16) as u16, v.dwFileVersionLS as u16]))
} }
/// A shortcut leads to another program from now on, everything else about it stays.
fn repoint(at: &Path, to: &Path) -> bool { let a = wide(&at.to_string_lossy()); let t = wide(&to.to_string_lossy()); let d = wide(&to.parent().unwrap_or(to).to_string_lossy()); com(move || unsafe {
    let l: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?; let f = l.cast::<IPersistFile>()?; f.Load(PCWSTR(a.as_ptr()), STGM_READWRITE)?; l.SetPath(PCWSTR(t.as_ptr()))?; l.SetWorkingDirectory(PCWSTR(d.as_ptr()))?; f.Save(PCWSTR(a.as_ptr()), true)?; SHChangeNotify(SHCNE_UPDATEITEM as i32, SHCNF_PATHW | SHCNF_FLUSHNOWAIT, a.as_ptr() as _, null_mut()); Ok(()) }).is_some() }
/// What is pinned changed since the last look. Costs one question to Windows, so it can be asked whenever Kaidō comes to the front.
pub fn pinned_anew() -> bool { static LAST: std::sync::Mutex<Option<std::time::SystemTime>> = std::sync::Mutex::new(None); let now = pins().and_then(|d| fs::metadata(d).ok()).and_then(|m| m.modified().ok()); let mut l = LAST.lock().unwrap_or_else(|e| e.into_inner()); let new = *l != now; *l = now; new }
fn pins() -> Option<PathBuf> { bin::known(&FOLDERID_UserPinned).map(|d| PathBuf::from(d).join("TaskBar")) }
pub fn am_installed() -> bool { matches!((Place::get(), std::env::current_exe()), (Some(p), Ok(me)) if me.to_string_lossy().to_lowercase() == p.exe().to_string_lossy().to_lowercase()) }
/// The theme changed, or something was pinned. Only the Kaidō that is installed has a shortcut on the desktop; the last theme wins, however fast somebody clicks.
pub fn follow() { watch(); std::thread::spawn(|| if let Some(p) = Place::get() { if am_installed() { dye(&p); } if let (Some(d), Ok(me)) = (pins(), std::env::current_exe()) { let one = PINS.lock().unwrap_or_else(|e| e.into_inner()); let n = dye_pins(&p, &d, &me); let mine = if n > 0 { TURN.fetch_add(1, SeqCst) + 1 } else { 0 }; drop(one); if n > 0 { bar_looks_again(&p, &d, &me, mine); } } }); }
/// Somebody who pins Kaidō out of the taskbar doesn't come back to its window for that. So Windows says when something in that folder changes; until then this sleeps.
fn watch() { use windows_sys::Win32::Storage::FileSystem::*; static ONE: std::sync::Once = std::sync::Once::new(); ONE.call_once(|| { /* Before the first pin ever there is no such folder yet, so the one above it is listened to. */ let Some(p) = pins() else { return }; let Some(d) = p.ancestors().take(4).find(|a| a.is_dir()).map(Path::to_path_buf) else { return }; let deep = (d != p) as i32; std::thread::spawn(move || unsafe {
    let h = FindFirstChangeNotificationW(wide(&d.to_string_lossy()).as_ptr(), deep, FILE_NOTIFY_CHANGE_FILE_NAME); if h == INVALID_HANDLE_VALUE { return; } pinned_anew();
    while WaitForSingleObject(h, INFINITE) == WAIT_OBJECT_0 { std::thread::sleep(Duration::from_millis(500)); if FindNextChangeNotification(h) == 0 { break; } if pinned_anew() { follow(); } } FindCloseChangeNotification(h); }); }); }
/// The taskbar reads a pin's picture once and keeps it, whatever is said about the shortcut. What makes it look again is that kinds of file changed, as after
/// an installation. Measured: said once it overlooks that now and then, said twice hardly ever, except right after somebody pinned it, so there is a third time.
/// Why it overlooks it: Windows fills its store of pictures again, ours gets the very place the old one had, and the taskbar thinks nothing is new. A shortcut
/// that names another file is always something new. So the same picture is there in two files, and the pin takes them in turn, and the picture itself is named as well. Measured: right after pinning that is what it needs. Only for the last of several themes in a row.
fn bar_looks_again(p: &Place, dir: &Path, me: &Path, mine: u32) {
    for (k, ms) in [300, 1200, 2500].into_iter().enumerate() {
        std::thread::sleep(Duration::from_millis(ms)); let of = if k == 1 { twin(p) } else { Some(logo(p).unwrap_or_else(|| me.into())) }; let Some(of) = of else { return }; if k > 0 { let _one = PINS.lock().unwrap_or_else(|e| e.into_inner()); if TURN.load(SeqCst) != mine { return; } let low = me.to_string_lossy().to_lowercase();
            for q in fs::read_dir(dir).into_iter().flatten().flatten().map(|e| e.path()).filter(|q| q.extension().is_some_and(|x| x.eq_ignore_ascii_case("lnk")) && leads(q).as_deref() == Some(&low)) { paint(&q, &of, me); } drop(_one); std::thread::sleep(Duration::from_millis(300)); }
        if TURN.load(SeqCst) != mine { return; } unsafe { SHChangeNotify(SHCNE_ASSOCCHANGED as i32, SHCNF_IDLIST, null_mut(), null_mut()); }
        std::thread::sleep(Duration::from_millis(300)); let f = wide(&of.to_string_lossy()); unsafe { let i = Shell_GetCachedImageIndexW(f.as_ptr(), 0, 0); if i >= 0 { SHUpdateImageW(f.as_ptr(), 0, 0, i); } }
    }
}
static PINS: std::sync::Mutex<()> = std::sync::Mutex::new(()); static TURN: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0); use std::sync::atomic::Ordering::SeqCst;
/// Where a shortcut leads, in small letters.
fn leads(at: &Path) -> Option<String> { leads_to(at).map(|s| s.to_lowercase()) }
/// The same as it is written there. Only read, nothing is looked for.
pub fn leads_to(at: &Path) -> Option<String> { let a = wide(&at.to_string_lossy()); com(move || unsafe { let l: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?; l.cast::<IPersistFile>()?.Load(PCWSTR(a.as_ptr()), STGM_READ)?; let mut b = [0u16; 1024]; l.GetPath(&mut b, null_mut(), SLGP_RAWPATH.0 as u32)?; let n = b.iter().position(|c| *c == 0).unwrap_or(0); Ok(String::from_utf16_lossy(&b[..n])) }) }
/// Only a shortcut to this program goes.
fn unlink(p: &Place, at: &Path) { if at.is_file() && leads(at) == Some(p.exe().to_string_lossy().to_lowercase()) { let _ = gone(at); } }

// ---- a Kaidō that is open ----

/// Windows of the program at `exe`, this one aside. Not the helpers nobody sees, but one that waits beside the clock.
fn windows_of(exe: &Path) -> Vec<(HWND, u32)> { unsafe {
    unsafe extern "system" fn each(h: HWND, l: isize) -> i32 { unsafe { let mut id = 0; GetWindowThreadProcessId(h, &mut id); let mut c = [0u16; 7]; let n = GetClassNameW(h, c.as_mut_ptr(), 7); let own = n == 6 && String::from_utf16_lossy(&c[..6]) == "Kaido-"; if (own || IsWindowVisible(h) != 0) && GetWindowLongW(h, GWL_EXSTYLE) as u32 & WS_EX_TOOLWINDOW == 0 && id != GetCurrentProcessId() { (*(l as *mut Vec<(HWND, u32)>)).push((h, id)); } 1 } }
    let mut v: Vec<(HWND, u32)> = vec![]; EnumWindows(Some(each), &mut v as *mut _ as isize); let want = exe.to_string_lossy().to_lowercase();
    v.retain(|(_, id)| { let p = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, *id); if p.is_null() { return false; } let (mut b, mut n) = ([0u16; 1024], 1024); let ok = QueryFullProcessImageNameW(p, 0, b.as_mut_ptr(), &mut n) != 0; CloseHandle(p); ok && String::from_utf16_lossy(&b[..n as usize]).to_lowercase() == want }); v
} }
/// Asks them to close. One that copies stays.
fn close_open(exe: &Path) -> Result<Was, Stop> { unsafe {
    let v = windows_of(exe); if v.is_empty() { return Ok(Was::Closed); } let seen = v.iter().any(|w| IsWindowVisible(w.0) != 0); let p: Vec<HANDLE> = v.iter().map(|w| OpenProcess(PROCESS_SYNCHRONIZE, 0, w.1)).filter(|h| !h.is_null()).collect(); for w in &v { PostMessageW(w.0, WM_CLOSE, 0, 0); }
    let end = Instant::now() + Duration::from_secs(6); for h in p { WaitForSingleObject(h, end.saturating_duration_since(Instant::now()).as_millis() as u32); CloseHandle(h); } if windows_of(exe).is_empty() { Ok(if seen { Was::Open } else { Was::Waiting }) } else { Err(Stop::Open) }
} }

// ---- the work ----

/// How the older one was found: with a window, or beside the clock.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Was { Closed, Open, Waiting }
pub struct Installed { pub was: Was, /** Shortcuts and the entry in Windows' list are there. */ pub whole: bool }
/// Writes a file beside its place and reads it back. Nobody may change ours while it is read.
fn stage(p: &Place, me: &Path) -> io::Result<()> {
    let to = p.fresh(); gone(&to)?; let mut mine = vec![]; io::Read::read_to_end(&mut fs::OpenOptions::new().read(true).share_mode(1).open(me)?, &mut mine)?;
    { let mut f = fs::File::create_new(&to)?; io::Write::write_all(&mut f, &mine)?; f.sync_all()?; } if patient(|| fs::read(&to))? != mine { return Err(io::Error::from_raw_os_error(ERROR_CRC as i32)); } Ok(())
}
/// `desktop`: None leaves the shortcut as it is.
pub fn install(p: &Place, me: &Path, desktop: Option<bool>) -> Result<Installed, Stop> {
    if !p.plain() { return Err(Stop::Link); } if p.installed().is_some_and(|v| numbers(&v) > numbers(VERSION)) { return Err(Stop::Newer); }
    let first = !p.program.exists(); fs::create_dir_all(&p.program).map_err(no)?;
    // Kaidō may stay open until the new one lies ready and is proven. Then one step: the old one or the new one is there, never neither.
    let r = stage(p, me).map_err(no).and_then(|()| { let was = close_open(&p.exe())?; patient(|| fs::rename(p.fresh(), p.exe())).map_err(|e| if matches!(e.raw_os_error(), Some(5 | 32)) { Stop::Open } else { no(e) })?; Ok(was) });
    let was = match r { Ok(v) => v, Err(e) => { let _ = gone(&p.fresh()); if first { let _ = fs::remove_dir(&p.program); } return Err(e); } };
    // The switch of another Kaidō, one to try out for example, would lead to nothing once that one is thrown away.
    if !cfg!(test) { place::moved(&p.exe()); }
    let mut whole = fs::write(p.program.join(BACK), include_bytes!("../assets/Back to Windows.cmd")).is_ok(); whole &= list(p); whole &= link(p, &p.menu);
    if let (Some(at), Some(want)) = (&p.desktop, desktop) { if want { whole &= link(p, at); } else { unlink(p, at); } } dye(p); Ok(Installed { was, whole })
}
/// What somebody would miss if it went, so it stays: things in the bin, copies that aren't finished, and what is only half gone.
#[derive(Debug, Default, PartialEq, Clone, Copy)]
pub struct Kept { pub bin: usize, pub copies: usize, pub going: usize }
pub fn kept(p: &Place) -> Kept { Kept { bin: bin::all().iter().filter(|b| b.state == bin::State::Here).map(|b| b.items.len()).sum(), copies: fs::read_dir(p.home.join("Transfers")).map_or(0, |d| d.flatten().count()), going: bin::waiting().len() } }
/// Every file of settings Kaidō writes beside its folders. Some of them hold paths, so whoever wants them forgotten gets rid of all.
pub(crate) const OURS: [&str; 21] = ["theme.txt", "accents.txt", "language.txt", "settings.txt", "views.txt", "views.new", "lists.txt", "folder views.txt", "folder order.txt", "columns.txt", "widths.txt", "menu hidden.txt", "side.txt", "often.txt", "open folders.txt", "save key.txt", "place.txt", "place before.txt", "gave back.txt", "last look.txt", "Licences.txt"];
/// Takes the program away, and the list of names, which is made anew any time. `everything`: the settings too.
pub fn remove(p: &Place, everything: bool) -> Result<(), Stop> {
    if !p.plain() { return Err(Stop::Link); } close_open(&p.exe())?;
    // First folders go back to Explorer: nothing may lead to a program that is gone.
    if !cfg!(test) { let _ = place::turn(false); } aside(p).map_err(|e| Stop::Held(e.raw_os_error().unwrap_or(0)))?; if !cfg!(test) { unsafe { RegDeleteTreeW(HKEY_CURRENT_USER, wide(LISTED).as_ptr()); } }
    unlink(p, &p.menu); if let Some(d) = &p.desktop { unlink(p, d); } let _ = gone(&p.fresh()); let _ = gone(&p.program.join(BACK)); let _ = fs::remove_dir(&p.program);
    for d in ["Names", "Opening", "Grown", LOGO].iter().chain(everything.then_some(&"Problems")) { clear(&p.home.join(d)); }
    if everything { for f in OURS { let _ = gone(&p.home.join(f)); } }
    // These two go only when they are empty.
    for d in ["Bin", "History", "Transfers"] { let _ = fs::remove_dir(p.home.join(d)); } let _ = fs::remove_dir(&p.home); Ok(())
}
/// One of our own folders with only files in it. Never through a link.
fn clear(d: &Path) { if fs::symlink_metadata(d).is_ok_and(|m| m.is_dir()) { if let Ok(v) = fs::read_dir(d) { for f in v.flatten() { if f.file_type().is_ok_and(|t| t.is_file()) { let _ = gone(&f.path()); } } } let _ = fs::remove_dir(d); } }
/// A running program can't be deleted, but it can be moved. Windows clears its folder for temporary files itself.
fn aside(p: &Place) -> io::Result<()> { let exe = p.exe(); if fs::remove_file(&exe).is_ok() || !exe.exists() { return Ok(()); } let n = format!("kaido-removed-{}.tmp", std::process::id()); patient(|| fs::rename(&exe, std::env::temp_dir().join(&n)).or_else(|_| fs::rename(&exe, p.program.with_file_name(&n)))) }

/// Started with "Run as administrator" while the person's other programs have fewer rights. Nothing here needs them.
fn raised() -> bool { unsafe { let mut t = null_mut(); if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut t) == 0 { return false; } let (mut k, mut n) = (0i32, 0); let ok = GetTokenInformation(t, TokenElevationType, &mut k as *mut _ as _, 4, &mut n) != 0; CloseHandle(t); ok && k == TokenElevationTypeFull } }
fn tell(s: &str) { unsafe { MessageBoxW(null_mut(), wide(s).as_ptr(), wide("Kaidō").as_ptr(), MB_OK | MB_ICONWARNING); } }
pub fn open(p: &Place) -> bool { again(p, Was::Open) }
/// Starts the new one the way the older one was found.
pub fn again(p: &Place, was: Was) -> bool { let mut c = std::process::Command::new(p.exe()); if was == Was::Waiting { c.arg(crate::early::QUIET); } was != Was::Closed && c.current_dir(&p.program).spawn().is_ok() }

/// Runs the setup and returns its exit code. None: this start isn't the setup's.
pub fn run() -> Option<i32> {
    let args: Vec<String> = std::env::args_os().skip(1).map(|a| a.to_string_lossy().into_owned()).collect(); let me = std::env::current_exe().ok()?; let mode = mode(&args, &me)?; let quiet = args.iter().any(|a| a == "--silent"); crate::theme::load(); crate::words::load();
    let refuse = |s: &str, c| { if !quiet { tell(s); } Some(c) }; if raised() { return refuse(tr("Kaidō is only for your own Windows account and needs no administrator. Open this file with a double click."), 6); }
    let Some(p) = Place::get() else { return refuse(tr("Windows didn't say where your programs belong."), 1) }; unsafe { CreateMutexW(null(), 0, wide("Local\\Kaido.Setup").as_ptr()); if GetLastError() == ERROR_ALREADY_EXISTS { return refuse(tr("Kaidō's setup is open already."), 7); } }
    if quiet { return Some(match mode { Mode::Install => install(&p, &me, None).map(|d| { again(&p, d.was); }), Mode::Remove => remove(&p, false) }.map_or_else(|e| e.code(), |()| 0)); }
    Some(crate::doorway::show(mode, p, me))
}

#[cfg(test)]
pub mod tests {
    use super::*;
    fn made_up(n: &str) -> (PathBuf, Place) { let b = bin::home().join(n); fs::create_dir_all(&b).unwrap(); let p = Place { program: b.join("Programs").join("Kaido"), home: b.join("Kaido"), menu: b.join("Menu").join("Kaidō.lnk"), desktop: Some(b.join("Kaidō.lnk")) }; (b, p) }
    /// Each picture has its turn, and nobody sees the same one twice in a row.
    #[test]
    fn pictures_take_turns() { let mut k = turn(Mode::Install, None, 1_700_000_003); assert!(k < KINDS); let mut v = vec![]; for _ in 0..KINDS { v.push(k); assert_eq!(turn(Mode::Remove, Some(k), 9), k); k = turn(Mode::Install, Some(k), 9); } assert_eq!(k, v[0]); v.sort(); assert_eq!(v, (0..KINDS).collect::<Vec<_>>()); assert_eq!(turn(Mode::Remove, None, 9), 0); assert_eq!((0..100).map(|n| turn(Mode::Install, None, n)).collect::<std::collections::HashSet<_>>().len(), KINDS as usize); }
    #[test]
    fn a_name_or_a_word_makes_it_the_setup() {
        let m = |a: &[&str], e: &str| mode(&a.iter().map(|s| s.to_string()).collect::<Vec<_>>(), Path::new(e)); assert_eq!(m(&[], r"C:\d\Kaido Setup 0.9.0.exe"), Some(Mode::Install)); assert_eq!(m(&["--uninstall"], r"C:\p\Kaido.exe"), Some(Mode::Remove)); assert_eq!(m(&[], r"C:\Setups\Kaido.exe"), None); assert_eq!(m(&["--open", r"C:\setup"], r"C:\p\Kaido.exe"), None);
        assert!(numbers("1.10.0") > numbers("1.9.9") && numbers("1.0") < numbers("1.0.1"));
    }
    pub fn foreign(to: &Path, at: &Path) { let (t, a) = (wide(&to.to_string_lossy()), wide(&at.to_string_lossy())); com(move || unsafe { let l: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?; l.SetPath(PCWSTR(t.as_ptr()))?; l.cast::<IPersistFile>()?.Save(PCWSTR(a.as_ptr()), true) }).unwrap(); }
    #[test]
    fn puts_in_and_takes_out_only_its_own() {
        let (b, p) = made_up("setup"); let me = b.join("Kaido Setup.exe"); fs::write(&me, b"made up, one").unwrap(); let r = install(&p, &me, Some(true)).unwrap(); assert!(r.was == Was::Closed && r.whole); assert_eq!(fs::read(p.exe()).unwrap(), b"made up, one"); assert!(p.menu.is_file() && p.on_desktop() && p.program.join(BACK).is_file() && !p.fresh().exists());
        // Again with another file, and the shortcut on the desktop goes on wish.
        fs::write(&me, b"made up, two").unwrap(); install(&p, &me, None).unwrap(); assert!(p.on_desktop()); install(&p, &me, Some(false)).unwrap(); assert!(!p.on_desktop()); assert_eq!(fs::read(p.exe()).unwrap(), b"made up, two");
        // What isn't ours stays: a shortcut to something else, a file somebody put there, the bin with its lists, an unfinished copy.
        let other = b.join("elsewhere.exe"); fs::write(&other, "x").unwrap(); foreign(&other, p.desktop.as_ref().unwrap()); fs::write(p.program.join("mine.txt"), "x").unwrap();
        for d in ["Names", "Opening", "Grown", "Problems", "Bin", "History", "Transfers"] { fs::create_dir_all(p.home.join(d)).unwrap(); fs::write(p.home.join(d).join("a"), "x").unwrap(); } fs::write(p.home.join("theme.txt"), "Umi").unwrap(); assert_eq!(kept(&p).copies, 1);
        install(&p, &me, Some(true)).unwrap(); assert_eq!(leads(p.desktop.as_ref().unwrap()), Some(other.to_string_lossy().to_lowercase())); remove(&p, false).unwrap(); assert!(!p.exe().exists() && !p.menu.exists() && p.on_desktop() && p.program.join("mine.txt").exists() && !p.program.join(BACK).exists()); let is = |s: &str| p.home.join(s).exists(); assert!(!is("Names") && !is("Opening") && is("Problems") && is("theme.txt") && is(r"Bin\a") && is(r"History\a") && is(r"Transfers\a"));
        remove(&p, true).unwrap(); assert!(!is("Problems") && !is("theme.txt") && is(r"Bin\a") && is(r"History\a") && is(r"Transfers\a"));
    }
    /// The shortcut on the desktop follows the theme, each with a file of its own, and only ours.
    #[test]
    fn the_shortcut_wears_the_theme() {
        let shows = |at: &Path| { let a = wide(&at.to_string_lossy()); com(move || unsafe { let l: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?; l.cast::<IPersistFile>()?.Load(PCWSTR(a.as_ptr()), STGM_READ)?; let (mut b, mut n) = ([0u16; 1024], 0); l.GetIconLocation(&mut b, &mut n)?; Ok(PathBuf::from(String::from_utf16_lossy(&b[..b.iter().position(|c| *c == 0).unwrap_or(0)]))) }).unwrap() };
        let (b, p) = made_up("dyed"); let me = b.join("Kaido Setup.exe"); fs::write(&me, "made up").unwrap(); crate::theme::try_on(2); install(&p, &me, Some(true)).unwrap(); let d = p.desktop.clone().unwrap(); let dusk = p.home.join(LOGO).join("Dusk.ico"); assert_eq!((shows(&d), shows(&p.menu)), (dusk.clone(), PathBuf::new())); assert_eq!(fs::read(&dusk).unwrap()[..6], [0, 0, 1, 0, 10, 0]);
        let when = fs::metadata(&dusk).unwrap().modified().unwrap(); assert!(!dye(&p)); crate::theme::try_on(7); assert!(dye(&p)); assert!(shows(&d).ends_with("Sumi.ico") && leads(&d) == leads(&p.menu)); crate::theme::try_on(crate::mark::GREEN); assert!(dye(&p)); assert_eq!(shows(&d), p.exe()); assert!(!p.home.join(LOGO).join("Pine.ico").exists());
        // Pinned to the taskbar: the one that leads to this program, and no other.
        let pins = b.join("pins"); fs::create_dir_all(&pins).unwrap(); let (mine, not) = (pins.join("Kaidō.lnk"), pins.join("Other.lnk")); foreign(&p.exe(), &mine); let far = b.join("far.exe"); fs::write(&far, "x").unwrap(); foreign(&far, &not); assert_eq!(dye_pins(&p, &pins, &p.exe()), 0); crate::theme::try_on(7); assert_eq!((dye_pins(&p, &pins, &p.exe()), dye_pins(&p, &pins, &p.exe())), (1, 0)); assert!(shows(&mine).ends_with("Sumi.ico") && shows(&not) == PathBuf::new() && leads(&mine) == Some(p.exe().to_string_lossy().to_lowercase())); /* Its double is as good, so nothing goes round in circles. */ let two = twin(&p).unwrap(); assert_eq!(fs::read(&two).unwrap(), fs::read(shows(&mine)).unwrap()); assert!(paint(&mine, &two, &p.exe())); assert_eq!((dye_pins(&p, &pins, &p.exe()), shows(&mine)), (0, two)); crate::theme::try_on(crate::mark::GREEN); assert_eq!((dye_pins(&p, &pins, &p.exe()), shows(&mine)), (1, p.exe())); assert_eq!(dye_pins(&p, &b.join("none"), &p.exe()), 0);
        // One that led to a Kaidō that is gone is taken over. Not one that is still there and says nothing about itself, no other program, and none on a drive that isn't there.
        fs::remove_file(&mine).unwrap(); let (was, next) = (b.join("Kaido trial 20.exe"), b.join("Kaido trial 22.exe")); fs::write(&next, "x").unwrap(); foreign(&was, &mine); let low = |p: &Path| Some(p.to_string_lossy().to_lowercase()); fs::write(&was, "x").unwrap(); assert_eq!((dye_pins(&p, &pins, &next), leads(&mine)), (0, low(&was))); fs::remove_file(&was).unwrap(); crate::theme::try_on(7); assert_eq!((dye_pins(&p, &pins, &next), leads(&mine), leads(&not)), (1, low(&next), low(&far))); assert!(shows(&mine).ends_with("Sumi.ico"));
        assert!(!older(Path::new(r"Q:\Kaido.exe"), &p, &next) && !older(&b.join("Kaido Setup 0.1.exe"), &p, &next) && !older(&p.exe(), &p, &next)); let sys = PathBuf::from(std::env::var("SystemRoot").unwrap()).join(r"System32\cmd.exe"); let m = made_as(&sys).unwrap(); assert!(m.0.contains("Windows") && m.1[0] >= 10, "{m:?}");
        // An update keeps the colours, a shortcut to something else is left alone.
        crate::theme::try_on(2); install(&p, &me, None).unwrap(); assert_eq!(shows(&d), dusk); assert_eq!(fs::metadata(&dusk).unwrap().modified().unwrap(), when); let other = b.join("elsewhere.exe"); fs::write(&other, "x").unwrap(); foreign(&other, &d); crate::theme::try_on(0); assert!(!dye(&p)); assert_eq!(shows(&d), PathBuf::new());
        remove(&p, false).unwrap(); assert!(!p.home.join(LOGO).exists() && d.exists()); crate::theme::try_on(0);
    }
    #[test]
    fn a_link_stops_it() {
        let (b, p) = made_up("linked"); let me = b.join("Setup.exe"); fs::write(&me, "x").unwrap(); let to = b.join("elsewhere"); fs::create_dir_all(&to).unwrap(); fs::create_dir_all(p.program.parent().unwrap()).unwrap(); let ok = std::process::Command::new("cmd").args(["/c", "mklink", "/J"]).arg(&p.program).arg(&to).output().unwrap().status.success(); assert!(ok);
        assert_eq!(install(&p, &me, None).err(), Some(Stop::Link)); assert_eq!(remove(&p, true), Err(Stop::Link)); assert_eq!(fs::read_dir(&to).unwrap().count(), 0); fs::remove_dir(&p.program).unwrap();
        assert!(matches!(install(&p, &b.join("not there.exe"), None), Err(Stop::Windows(2)))); assert!(!p.program.exists());
    }
}

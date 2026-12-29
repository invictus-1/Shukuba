//! Kaidō in Explorer's place: folders that other programs open. For this person only, and only once they switch it on.
//!
//! The way every program may use: an entry of its own for folders and drives, "Open in Kaidō", and that one as the default. Windows'
//! own entries stay as they are, so "Open" in Explorer's menu always leads to Explorer. What this doesn't reach: Win + E, and programs
//! that ask for "open" by name or for Explorer itself. `catch.rs` does that, as long as Kaidō is there. Trial 5 reached those by putting itself over Windows' own entry. Attacks do it
//! that way too, so Bitdefender stopped it, and rightly. That way is gone.
//!
//! The word that makes ours the default outlives signing out: the keys above our entry are everybody's, and below one that Windows
//! forgets no other program could write a lasting entry of its own. Our entry itself is gone, and a default without an entry leads to Explorer.
//!
//! **The way back never needs Kaidō.** The entries are made so that Windows forgets them whenever this person signs out (volatile
//! keys). Kaidō sets them again when it is opened, or when it starts with Windows, if somebody switched that on (`early.rs`). Before that:
//! - Kaidō crashes or shows no window in time: the folder opens in Explorer. The third time in two minutes everything is taken out.
//! - Windows sends folders elsewhere after all, after an update for example: noticed when Kaidō is opened, and said at once.
//! - `Back to Windows.cmd` takes everything out with Windows' own tools.
//!
//! An entry that isn't ours is never touched, and then the switch stays off.
use crate::{bin, safe::wide};
use std::{os::windows::process::CommandExt, path::{Path, PathBuf}, process::Command, ptr::{null, null_mut}, sync::{atomic::{AtomicBool, Ordering::*}, OnceLock}, time::{Duration, SystemTime}};
use windows_sys::Win32::{Foundation::*, System::Registry::*};

/// Whether this build has the switch at all.
pub const HERE: bool = cfg!(any(feature = "place", test));
const OPEN: &str = "--open"; const VERB: &str = "kaido";
const CLASSES: &str = r"Software\Classes";
const KINDS: [&str; 2] = ["Directory", "Drive"];
/// How often Kaidō may fail to open within `SOON`, and how long it has for its window.
const TRIES: usize = 2; const SOON: Duration = Duration::from_secs(120); const IN_TIME: Duration = Duration::from_secs(10); const WELL: Duration = Duration::from_secs(4);

#[derive(Debug, PartialEq, Clone)]
pub enum Not { /** Another program has this place already: its name. */ Theirs(String), Code(u32) }

fn text(key: &str, name: &str) -> Option<String> { unsafe {
    let mut b = vec![0u16; 4096]; let mut n = b.len() as u32 * 2;
    (RegGetValueW(HKEY_CURRENT_USER, wide(key).as_ptr(), wide(name).as_ptr(), RRF_RT_REG_SZ, null_mut(), b.as_mut_ptr() as _, &mut n) == 0).then(|| String::from_utf16_lossy(&b[..(n as usize / 2).saturating_sub(1)]))
} }
fn there(key: &str) -> bool { unsafe { let mut h = null_mut(); let r = RegOpenKeyExW(HKEY_CURRENT_USER, wide(key).as_ptr(), 0, KEY_READ, &mut h); if r == 0 { RegCloseKey(h); } r != ERROR_FILE_NOT_FOUND } }
fn put(h: HKEY, name: &str, v: &str) -> Result<(), Not> { let w = wide(v); match unsafe { RegSetValueExW(h, wide(name).as_ptr(), 0, REG_SZ, w.as_ptr() as _, w.len() as u32 * 2) } { 0 => Ok(()), c => Err(Not::Code(c)) } }
/// Opens a key. What is missing on the way is made: our own entry so that it is gone after signing out, what lies above it to stay, as other
/// programs have their entries there too. (Below one that an earlier Kaidō made to be gone, nothing can be made to stay.)
fn make(key: &str) -> Result<HKEY, Not> { unsafe {
    let ends = key.match_indices('\\').map(|x| x.0).chain([key.len()]); let mut last: HKEY = null_mut();
    for e in ends { let mut h = null_mut(); let mut new = |how| RegCreateKeyExW(HKEY_CURRENT_USER, wide(&key[..e]).as_ptr(), 0, null(), how, KEY_READ | KEY_WRITE, null(), &mut h, null_mut()); let mut r = if passes(&key[..e]) { new(REG_OPTION_VOLATILE) } else { new(REG_OPTION_NON_VOLATILE) }; if r == ERROR_CHILD_MUST_BE_VOLATILE { r = new(REG_OPTION_VOLATILE); } if !last.is_null() { RegCloseKey(last); } if r != 0 { return Err(Not::Code(r)); } last = h; }
    Ok(last)
} }
/// Our own entry, or something in it.
fn passes(key: &str) -> bool { key.split('\\').any(|k| k == VERB) }
/// Whether a command is Kaidō's, wherever that Kaidō lies.
fn ours(c: &str) -> bool { let Some((exe, rest)) = c.strip_prefix('"').and_then(|c| c.split_once('"')) else { return false }; let f = exe.rsplit('\\').next().unwrap_or("").to_lowercase(); f.starts_with("kaid") && f.ends_with(".exe") && rest.trim_start().starts_with(OPEN) }
fn command(exe: &Path) -> String { format!("\"{}\" {OPEN} \"%1\"", exe.display()) }
fn me() -> PathBuf { std::env::current_exe().unwrap_or_default() }
fn shell(k: &str) -> String { format!(r"{CLASSES}\{k}\shell") }

/// Whether this Kaidō has the place just now.
pub fn is_on() -> bool { let e = me(); KINDS.iter().all(|k| text(&shell(k), "").as_deref() == Some(VERB) && text(&format!(r"{}\{VERB}\command", shell(k)), "").is_some_and(|c| c.eq_ignore_ascii_case(&command(&e)))) }
/// Asks Windows itself where folders lead. An update may change what the entries do, without touching them.
pub fn works() -> bool { unsafe {
    #[cfg(feature = "breaks")] if std::env::var("KAIDO_BREAK").as_deref() == Ok("update") { return false; }
    use windows_sys::Win32::UI::Shell::*; let mut b = vec![0u16; 2048]; let mut n = b.len() as u32;
    is_on() && AssocQueryStringW(ASSOCF_NONE, ASSOCSTR_COMMAND, wide("Directory").as_ptr(), null(), b.as_mut_ptr(), &mut n) == 0 && ours(&String::from_utf16_lossy(&b[..(n as usize).saturating_sub(1).min(b.len())]))
} }
/// The Windows that is running, 26300.1234 for example.
pub fn windows_is() -> String { unsafe {
    let k = wide(r"SOFTWARE\Microsoft\Windows NT\CurrentVersion"); let mut b = [0u16; 32]; let mut n = 64; let mut u = 0u32; let mut m = 4;
    if RegGetValueW(HKEY_LOCAL_MACHINE, k.as_ptr(), wide("CurrentBuild").as_ptr(), RRF_RT_REG_SZ, null_mut(), b.as_mut_ptr() as _, &mut n) != 0 { return "?".into(); } RegGetValueW(HKEY_LOCAL_MACHINE, k.as_ptr(), wide("UBR").as_ptr(), RRF_RT_REG_DWORD, null_mut(), &mut u as *mut _ as _, &mut m);
    format!("{}.{u}", String::from_utf16_lossy(&b[..(n as usize / 2).saturating_sub(1)]))
} }
fn enter() -> Result<(), Not> {
    // Another default, or a command of that name that isn't ours: somebody else's.
    let said = |k: &str, verb: &str| text(&format!(r"{}\{verb}\command", shell(k)), "");
    for k in KINDS { let d = text(&shell(k), "").unwrap_or_default(); if !nobody(&d) && d != VERB { return Err(Not::Theirs(said(k, &d).and_then(|c| name(&c)).unwrap_or(d))); } if let Some(c) = said(k, VERB).filter(|c| !ours(c)) { return Err(Not::Theirs(name(&c).unwrap_or(c))); } }
    // "none" goes back there afterwards, so it is noted first. Noted before stays noted: by now the default may be ours.
    let mut was = noted(); for k in KINDS { if text(&shell(k), "").is_some_and(|d| !d.is_empty() && nobody(&d)) && !was.iter().any(|w| w == k) { was.push(k.into()); } } if !was.is_empty() { let _ = std::fs::create_dir_all(bin::home()); std::fs::write(before(), was.join("\n")).map_err(|e| Not::Code(e.raw_os_error().unwrap_or(0) as u32))?; }
    let set = |k: String, name: &str, v: &str| -> Result<(), Not> { let h = make(&k)?; let r = put(h, name, v); unsafe { RegCloseKey(h); } r };
    // The default comes last: before that nothing has changed for anybody.
    for k in KINDS { let v = format!(r"{}\{VERB}", shell(k)); set(v.clone(), "", crate::words::tr("Open in Kaidō"))?; set(format!(r"{v}\command"), "", &command(&me()))?; set(shell(k), "", VERB)?; }
    Ok(())
}
/// The entry in Explorer's menu, in the language that was just chosen. Only that text, and only in an entry of ours.
pub fn said_anew() { if !is_on() { return; } for k in KINDS { if let Ok(h) = make(&format!(r"{}\{VERB}", shell(k))) { let _ = put(h, "", crate::words::tr("Open in Kaidō")); unsafe { RegCloseKey(h); } } } told(); }
/// Takes out what is ours, and keys that are empty then.
fn leave() { let was = noted(); unsafe {
    for k in KINDS {
        let s = shell(k); if text(&s, "").as_deref() == Some(VERB) { if was.iter().any(|w| w == k) { let v = wide(NONE); RegSetKeyValueW(HKEY_CURRENT_USER, wide(&s).as_ptr(), null(), REG_SZ, v.as_ptr() as _, v.len() as u32 * 2); } else { RegDeleteKeyValueW(HKEY_CURRENT_USER, wide(&s).as_ptr(), wide("").as_ptr()); } }
        if text(&format!(r"{s}\{VERB}\command"), "").is_none_or(|c| ours(&c)) { RegDeleteTreeW(HKEY_CURRENT_USER, wide(&format!(r"{s}\{VERB}")).as_ptr()); }
        for up in [s, format!(r"{CLASSES}\{k}")] { let w = wide(&up); let mut h = null_mut(); if RegOpenKeyExW(HKEY_CURRENT_USER, w.as_ptr(), 0, KEY_READ, &mut h) != 0 { continue; } let (mut keys, mut values) = (1, 1); let r = RegQueryInfoKeyW(h, null_mut(), null_mut(), null(), &mut keys, null_mut(), null_mut(), &mut values, null_mut(), null_mut(), null_mut(), null_mut()); RegCloseKey(h); if r != 0 || keys + values > 0 { break; } RegDeleteKeyW(HKEY_CURRENT_USER, w.as_ptr()); }
    }
    let _ = std::fs::remove_file(before());
} }
/// Windows' own word for "no program in particular". It stands there on many PCs, for this person too, and means the same as nothing.
const NONE: &str = "none";
fn nobody(d: &str) -> bool { d.is_empty() || d.eq_ignore_ascii_case(NONE) }
/// Where that word stood before.
fn before() -> PathBuf { bin::home().join("place before.txt") }
fn noted() -> Vec<String> { std::fs::read_to_string(before()).unwrap_or_default().lines().filter(|l| KINDS.contains(l)).map(Into::into).collect() }
/// A program's name out of its command, to tell somebody who it is.
fn name(c: &str) -> Option<String> { let c = c.trim(); let exe = match c.strip_prefix('"') { Some(r) => r.split('"').next()?, None => { let e = c.to_ascii_lowercase().find(".exe").map_or_else(|| c.find(' ').unwrap_or(c.len()), |i| i + 4); c.get(..e)? } }; let f = exe.rsplit('\\').next()?; let f = if f.to_ascii_lowercase().ends_with(".exe") { &f[..f.len() - 4] } else { f }; (!f.is_empty()).then(|| f.into()) }
/// Somebody wants it, also after signing out and in again.
fn wish() -> PathBuf { bin::home().join("place.txt") }

/// Explorer remembers who opens what until it is told. Not in tests, where nothing was really entered.
fn told() { #[cfg(not(test))] unsafe { windows_sys::Win32::UI::Shell::SHChangeNotify(windows_sys::Win32::UI::Shell::SHCNE_ASSOCCHANGED as i32, windows_sys::Win32::UI::Shell::SHCNF_IDLIST, null(), null()); } }

/// The switch.
pub fn turn(on: bool) -> Result<(), Not> {
    if !on { let _ = std::fs::remove_file(wish()); leave(); told(); let _ = crate::early::turn(false); return Ok(()); }
    if let Err(e) = enter() { if !matches!(e, Not::Theirs(_)) { leave(); } return Err(e); } told();
    let _ = std::fs::remove_file(gave()); forget(); let _ = std::fs::write(wish(), ""); Ok(())
}
/// A Kaidō was installed at `exe`. Entries of another one, or of one with the switch where this one has none, are taken out. What
/// somebody wished for stays: the installed one takes the place when it is opened, if it has the switch.
pub fn moved(exe: &Path) { crate::early::moved(exe); let c: Vec<String> = KINDS.iter().filter_map(|k| text(&format!(r"{}\{VERB}\command", shell(k)), "")).filter(|c| ours(c)).collect(); if !c.is_empty() && (!HERE || c.iter().any(|c| !c.eq_ignore_ascii_case(&command(exe)))) { leave(); told(); } }
/// When Kaidō opens: takes the place again after signing in, if somebody wants that.
pub fn again() {
    if !HERE || !wish().exists() || works() { return; }
    if enter().is_err() || !works() { let _ = turn(false); let _ = std::fs::write(gave(), "2"); } else { told(); }
}

// ---- when it goes wrong ----

fn windows() -> PathBuf { PathBuf::from(std::env::var_os("SystemRoot").unwrap_or(r"C:\Windows".into())) }
/// Opens a place in Explorer itself, never through the entries, which may lead to Kaidō.
pub fn explorer(p: Option<&str>) -> bool {
    crate::catch::let_pass();
    let mut c = Command::new(windows().join("explorer.exe")); c.current_dir(windows());
    if let Some(p) = p.map(|p| p.split('"').next().unwrap_or("")).filter(|p| !p.is_empty()) { if special(p) { c.raw_arg(p); } else if p.as_bytes().get(1) == Some(&b':') || p.starts_with(r"\\") { c.raw_arg(format!("\"{p}\"")); } }
    c.spawn().is_ok()
}
/// This PC, the control panel, a phone: only Explorer knows those.
pub fn special(p: &str) -> bool { p.starts_with("::") || p.get(..6).is_some_and(|s| s.eq_ignore_ascii_case("shell:")) }
/// What came with `--open`.
pub fn asked() -> Option<Option<String>> { let mut a = std::env::args_os().skip(1); (a.next()? == *OPEN).then(|| a.next().map(|p| p.to_string_lossy().into_owned())) }

fn marks() -> PathBuf { bin::home().join("Opening") }
fn gave() -> PathBuf { bin::home().join("gave back.txt") }
fn forget() { if let Ok(d) = std::fs::read_dir(marks()) { for f in d.flatten() { let _ = std::fs::remove_file(f.path()); } } }
static SHOWN: AtomicBool = AtomicBool::new(false); /** It went wrong before the window was there. Dying can take a while, and the mark of it has to stay. */ static FELL: AtomicBool = AtomicBool::new(false); static WANTED: OnceLock<Option<String>> = OnceLock::new();
/// Kaidō dies before its window is there: Explorer has the folder, once.
fn instead() { if let Some(p) = WANTED.get() { if !SHOWN.load(Acquire) { FELL.store(true, Release); if !SHOWN.swap(true, AcqRel) { explorer(p.as_deref()); } } } }
unsafe extern "system" fn fell(_: *const windows_sys::Win32::System::Diagnostics::Debug::EXCEPTION_POINTERS) -> i32 { instead(); 0 }
/// How often it failed just now.
fn failed() -> usize { std::fs::read_dir(marks()).map_or(0, |d| d.flatten().filter(|f| f.metadata().and_then(|m| m.modified()).is_ok_and(|t| SystemTime::now().duration_since(t).is_ok_and(|a| a < SOON))).count()) }
/// A mark that Kaidō was asked for a folder. It goes once that went well. None: too many are there, so the place is given back.
fn mark() -> Option<PathBuf> {
    let n = failed(); if n >= TRIES { let _ = turn(false); forget(); let _ = std::fs::write(gave(), "1"); return None; } if n == 0 { forget(); }
    let _ = std::fs::create_dir_all(marks()); let m = marks().join(format!("{}.txt", std::process::id())); let _ = std::fs::write(&m, ""); Some(m)
}
/// A Kaidō is there, but it doesn't take the folder: it hangs, or it is dying, which can take a while on a full PC. Also a failure.
pub fn unanswered(p: Option<&str>) { let _ = mark(); explorer(p); }
/// (Builds that break on purpose take their time to die, as on a PC that is full.)
/// Before the window: false if Kaidō failed too often just now. Then the place is given back and Explorer has the folder.
pub fn begin(p: Option<String>) -> bool {
    let Some(mark) = mark() else { explorer(p.as_deref()); return false };
    let _ = WANTED.set(p); let before = std::panic::take_hook(); std::panic::set_hook(Box::new(move |i| { instead(); #[cfg(feature = "breaks")] std::thread::sleep(WELL + Duration::from_secs(2)); before(i); })); unsafe { windows_sys::Win32::System::Diagnostics::Debug::SetUnhandledExceptionFilter(Some(fell)); }
    std::thread::spawn(move || {
        let t = std::time::Instant::now(); while !SHOWN.load(Acquire) { if t.elapsed() > IN_TIME { instead(); std::process::exit(3); } std::thread::sleep(Duration::from_millis(50)); }
        std::thread::sleep(WELL); if !FELL.load(Acquire) { let _ = std::fs::remove_file(mark); }
    });
    true
}
/// The window has been drawn.
pub fn shown() { SHOWN.store(true, Release); }
/// Closed the ordinary way: nothing went wrong, however short it was.
pub fn ended() { if FELL.load(Acquire) { return; } let _ = std::fs::remove_file(marks().join(format!("{}.txt", std::process::id()))); }
/// Whether the place was given back since the last time somebody was told.
pub enum Gave { Failed, Windows }
pub fn gave_back() -> Option<Gave> { let s = std::fs::read(gave()).ok()?; let _ = std::fs::remove_file(gave()); Some(if s == b"2" { Gave::Windows } else { Gave::Failed }) }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_its_own_entries() {
        assert!(ours(&command(Path::new(r"D:\Some place\Kaido trial 7.exe"))) && ours(r#""C:\Programs\Kaidō.exe" --open"#));
        for c in ["", "\"", r#""C:\Programs\other.exe" --open "%1""#, r#"C:\kaido.exe --open"#, r#""C:\kaido.exe" "%1""#, r#""C:\Kaido\other.exe" --open"#, r#"%SystemRoot%\Explorer.exe"#] { assert!(!ours(c), "{c}"); }
        for (c, n) in [(r#""C:\Programs\Other One.exe" "%1""#, "Other One"), (r"C:\Program Files\Some thing\x.EXE /e", "x"), ("tool %1", "tool")] { assert_eq!(name(c).as_deref(), Some(n), "{c}"); }
        assert!(nobody("") && nobody("none") && nobody("None") && !nobody("open") && !nobody(VERB) && name("").is_none());
        for k in KINDS { assert!(passes(&format!(r"{}\{VERB}", shell(k))) && passes(&format!(r"{}\{VERB}\command", shell(k))) && !passes(&shell(k)) && !passes(&format!(r"{CLASSES}\{k}"))); }
        assert!(special("::{20D04FE0-3AEA-1069-A2D8-08002B30309D}") && special("shell:Downloads") && !special(r"C:\a") && !special("Ōsaka") && !special(""));
    }
}

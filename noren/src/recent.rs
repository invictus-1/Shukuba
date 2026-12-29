//! The files opened last, as Windows notes them in its own folder of shortcuts. Only read, never changed, and nothing of it is kept or written down.
use crate::{fill, wide, words::{lang, Lang}};
use std::{collections::HashMap, os::windows::fs::MetadataExt, path::{Path, PathBuf}};
use windows::{core::{Interface, HSTRING}, Win32::{Storage::FileSystem::WIN32_FIND_DATAW, System::Com::*, UI::Shell::{IShellLinkW, ShellLink}}};

#[derive(Clone, PartialEq, Debug)]
pub struct Recent { pub name: String, pub path: String, pub dir: bool, /** In Windows' own time. */ pub at: u64, /** Who opens such a file: the program's id and its path, in small letters. */ pub by: (String, String) }
const MOST: usize = 150;
/// What is known from the last time, so that only new shortcuts are read.
#[derive(Default)]
pub struct Known { links: HashMap<PathBuf, (u64, Option<Recent>)>, openers: HashMap<String, (String, String)> }

pub fn folder() -> Option<PathBuf> { crate::apps::known(&windows_sys::Win32::UI::Shell::FOLDERID_Recent) }
/// The newest first. Has to be asked from a thread with COM.
pub fn read(d: &Path, k: &mut Known) -> Vec<Recent> {
    let Ok(r) = std::fs::read_dir(d) else { return vec![] };
    let mut v: Vec<(u64, PathBuf)> = r.flatten().filter(|e| e.path().extension().is_some_and(|x| x.eq_ignore_ascii_case("lnk"))).filter_map(|e| Some((e.metadata().ok()?.last_write_time(), e.path()))).collect();
    v.sort_by(|a, b| b.cmp(a)); v.truncate(MOST); let mut new = HashMap::new(); let mut out: Vec<Recent> = vec![];
    for (at, p) in v {
        let one = match k.links.remove(&p) { Some((t, o)) if t == at => o, _ => target(&p).map(|(path, dir)| Recent { name: Path::new(&path).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| path.clone()), by: if dir { Default::default() } else { opener(&path, &mut k.openers) }, path, dir, at }) };
        if let Some(o) = &one { if there(&o.path) && !out.iter().any(|x| x.path.eq_ignore_ascii_case(&o.path)) { out.push(o.clone()); } } new.insert(p, (at, one));
    }
    k.links = new; out
}
/// Only looked up on drives in this PC: one in the network could take long to say that it isn't there.
fn there(p: &str) -> bool { let b = p.as_bytes(); if b.len() < 3 || b[1] != b':' { return true; } if unsafe { windows_sys::Win32::Storage::FileSystem::GetDriveTypeW(wide(p.get(..3).unwrap_or("")).as_ptr()) } != 3 { return true; } Path::new(p).exists() }
fn target(p: &Path) -> Option<(String, bool)> { unsafe {
    let l: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).ok()?; l.cast::<IPersistFile>().ok()?.Load(&HSTRING::from(p.as_os_str()), STGM_READ).ok()?;
    let mut b = vec![0u16; 4096]; let mut f = WIN32_FIND_DATAW::default(); l.GetPath(&mut b, &mut f, 0).ok()?; let s = String::from_utf16_lossy(&b[..b.iter().position(|c| *c == 0)?]); (s.len() > 2).then_some((s, f.dwFileAttributes & 16 != 0))
} }
fn opener(path: &str, known: &mut HashMap<String, (String, String)>) -> (String, String) {
    let Some(e) = Path::new(path).extension().map(|e| format!(".{}", e.to_string_lossy().to_lowercase())) else { return Default::default() }; if let Some(o) = known.get(&e) { return o.clone(); }
    let ask = |what: i32| unsafe { let mut b = [0u16; 1024]; let mut n = 1024; if windows_sys::Win32::UI::Shell::AssocQueryStringW(0, what, wide(&e).as_ptr(), std::ptr::null(), b.as_mut_ptr(), &mut n) != 0 { return String::new(); } String::from_utf16_lossy(&b[..b.iter().position(|c| *c == 0).unwrap_or(0)]).to_lowercase() };
    let o = (ask(windows_sys::Win32::UI::Shell::ASSOCSTR_APPID), ask(windows_sys::Win32::UI::Shell::ASSOCSTR_EXECUTABLE)); known.insert(e, o.clone()); o
}

/// When, in few words: today and yesterday with the time, before that the day.
pub fn when(at: u64, now: u64) -> String { unsafe {
    use windows_sys::Win32::{Foundation::{FILETIME, SYSTEMTIME}, System::Time::*}; let local = |t: u64| { let f = FILETIME { dwLowDateTime: t as u32, dwHighDateTime: (t >> 32) as u32 }; let (mut u, mut l): (SYSTEMTIME, SYSTEMTIME) = (std::mem::zeroed(), std::mem::zeroed()); FileTimeToSystemTime(&f, &mut u); SystemTimeToTzSpecificLocalTime(std::ptr::null(), &u, &mut l); let mut g: FILETIME = std::mem::zeroed(); SystemTimeToFileTime(&l, &mut g); (l, ((g.dwHighDateTime as u64) << 32 | g.dwLowDateTime as u64) / 864_000_000_000) };
    let ((a, d), (_, e)) = (local(at), local(now)); let clock = format!("{}:{:02}", a.wHour, a.wMinute);
    match e.checked_sub(d) { Some(0) => fill!("Today, {t}", t = clock), Some(1) => fill!("Yesterday, {t}", t = clock), _ => day(&a) }
} }
/// Windows knows how each language says it.
fn day(t: &windows_sys::Win32::Foundation::SYSTEMTIME) -> String { let how = match lang() { Lang::De => "d. MMMM", Lang::Es => "d 'de' MMMM", Lang::Zh | Lang::Ja => "M月d日", Lang::Ko => "M월 d일", _ => "d MMMM" }; let mut b = [0u16; 64]; let n = unsafe { windows_sys::Win32::Globalization::GetDateFormatEx(wide(lang().locale()).as_ptr(), 0, t, wide(how).as_ptr(), b.as_mut_ptr(), 64, std::ptr::null()) }; String::from_utf16_lossy(&b[..(n.max(1) - 1) as usize]) }
pub fn now() -> u64 { let mut f = unsafe { std::mem::zeroed() }; unsafe { windows_sys::Win32::System::SystemInformation::GetSystemTimeAsFileTime(&mut f) }; (f.dwHighDateTime as u64) << 32 | f.dwLowDateTime as u64 }

#[cfg(test)]
mod tests {
    use super::*;
    fn link(to: &Path, at: &Path) { unsafe { let l: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).unwrap(); l.SetPath(&HSTRING::from(to.as_os_str())).unwrap(); l.cast::<IPersistFile>().unwrap().Save(&HSTRING::from(at.as_os_str()), true).unwrap(); } }
    #[test]
    fn the_newest_first_and_nothing_that_is_gone() {
        unsafe { let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED); } let d = crate::home().join("recent"); let (r, f) = (d.join("links"), d.join("files")); std::fs::create_dir_all(&r).unwrap(); std::fs::create_dir_all(f.join("Sounds")).unwrap();
        for n in ["one.txt", "two.txt", "three.写真"] { std::fs::write(f.join(n), "x").unwrap(); link(&f.join(n), &r.join(format!("{n}.lnk"))); std::thread::sleep(std::time::Duration::from_millis(30)); } link(&f.join("Sounds"), &r.join("Sounds.lnk")); std::fs::write(r.join("broken.lnk"), "nonsense").unwrap(); std::fs::write(r.join("desktop.ini"), "x").unwrap();
        let mut k = Known::default(); let v = read(&r, &mut k); let n = |v: &[Recent]| v.iter().map(|x| x.name.clone()).collect::<Vec<_>>(); assert_eq!(n(&v), ["Sounds", "three.写真", "two.txt", "one.txt"]); assert!(v[0].dir && !v[1].dir && v[0].by.1.is_empty());
        std::fs::remove_file(f.join("two.txt")).unwrap(); std::thread::sleep(std::time::Duration::from_millis(30)); link(&f.join("one.txt"), &r.join("one.txt.lnk")); assert_eq!(n(&read(&r, &mut k)), ["one.txt", "Sounds", "three.写真"]); assert_eq!(read(&d.join("nowhere"), &mut k), []);
    }
    #[test]
    fn days_in_words() { let n = now(); let h = 36_000_000_000; assert!(when(n, n).starts_with("Today, ")); assert!(when(n - 24 * h, n).starts_with("Yesterday, ")); let old = when(n - 40 * 24 * h, n); assert!(!old.contains(',') && old.contains(' '), "{old}"); }
}

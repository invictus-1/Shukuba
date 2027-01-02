//! Which programs are pinned to Windows' taskbar, in its order, and which of them a window belongs to. Only read, nothing there is changed.
//!
//! The folder with the pinned shortcuts is no use for it: old ones stay in there for years. The list itself stands in the registry. And a program's window often
//! belongs to another file than its shortcut starts (Discord, Steam), so Windows is asked for the name it puts both under, as its own taskbar does.
use crate::{apps::{self, App, How}, wide};
use std::{ffi::c_void, path::Path};
use windows::{core::{interface, IUnknown, IUnknown_Vtbl, Interface, GUID, HRESULT, HSTRING, PWSTR}, Win32::{System::Com::*, UI::Shell::{Common::ITEMIDLIST, *}}};

// Not in Windows' documents, but the same since Windows 8. Another version would have another number, and then there is simply none.
#[interface("de25675a-72de-44b4-9373-05170450c140")]
unsafe trait IResolver: IUnknown {
    fn of_link(&self, item: *mut c_void, id: *mut PWSTR) -> HRESULT;
    fn of_link_object(&self, link: *mut c_void, item: *mut c_void, id: *mut PWSTR) -> HRESULT;
    fn of_window(&self, h: *mut c_void, id: *mut PWSTR, a: *mut i32, b: *mut i32, c: *mut i32) -> HRESULT;
}
const RESOLVER: GUID = GUID::from_u128(0x660b90c8_73a9_4b58_8cae_355b7f55341b);
pub struct Who(Option<IResolver>);
unsafe fn taken(p: PWSTR) -> Option<String> { unsafe { if p.is_null() { return None; } let s = p.to_string().ok(); CoTaskMemFree(Some(p.0 as _)); s.filter(|s| !s.is_empty()).map(|s| s.to_lowercase()) } }
impl Who {
    pub fn new() -> Who { Who(unsafe { CoCreateInstance(&RESOLVER, None, CLSCTX_INPROC_SERVER | CLSCTX_INPROC_HANDLER).ok() }) }
    pub fn window(&self, h: isize) -> Option<String> { unsafe { let mut p = PWSTR::null(); let mut n = [0i32; 3]; let [a, b, c] = &mut n; self.0.as_ref()?.of_window(h as _, &mut p, a, b, c).is_ok().then(|| taken(p)).flatten() } }
    pub fn link(&self, path: &str) -> Option<String> { unsafe { let i: IShellItem = SHCreateItemFromParsingName(&HSTRING::from(path), None).ok()?; let mut p = PWSTR::null(); self.0.as_ref()?.of_link(i.as_raw(), &mut p).is_ok().then(|| taken(p)).flatten() } }
    /// A pinned one's: a Store app is known by its own.
    pub fn pin(&self, a: &App) -> Option<String> { match &a.how { How::Store(s) => Some(s.to_lowercase()), How::Shell(s) if s == apps::BIN => Some(s.to_lowercase()), _ => self.link(&a.key) } }
}

/// The file a running program is. Some let nobody open them, not even for this question (Backblaze's window): Windows' own list of them says it all the same.
/// `NOREN_NAMELESS` is for tests: of that program Windows says nothing at all.
pub fn exe(id: u32) -> Option<String> { static MADE_UP: std::sync::OnceLock<Option<String>> = std::sync::OnceLock::new(); let made = MADE_UP.get_or_init(|| std::env::var("NOREN_NAMELESS").ok()); asked(id).or_else(|| listed(id)).filter(|p| made.as_ref().is_none_or(|m| !p.eq_ignore_ascii_case(m))) }
fn asked(id: u32) -> Option<String> { unsafe {
    use windows_sys::Win32::{Foundation::CloseHandle, System::Threading::*}; let p = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, id); if p.is_null() { return None; } let mut b = vec![0u16; 32768]; let mut n = b.len() as u32; let ok = QueryFullProcessImageNameW(p, 0, b.as_mut_ptr(), &mut n); CloseHandle(p); (ok != 0).then(|| String::from_utf16_lossy(&b[..n as usize]))
} }
fn listed(id: u32) -> Option<String> { unsafe {
    use windows_sys::Win32::System::LibraryLoader::*; #[repr(C)] struct Ask { id: usize, len: u16, room: u16, name: *mut u16 }
    let f = GetProcAddress(GetModuleHandleW(wide("ntdll.dll").as_ptr()), c"NtQuerySystemInformation".as_ptr() as _)?; let f: unsafe extern "system" fn(i32, *mut c_void, u32, *mut u32) -> i32 = std::mem::transmute(f);
    let mut b = vec![0u16; 32767]; let mut a = Ask { id: id as usize, len: 0, room: 65534, name: b.as_mut_ptr() }; if id == 0 || f(88, &mut a as *mut _ as _, size_of::<Ask>() as u32, std::ptr::null_mut()) != 0 { return None; }
    lettered(&String::from_utf16_lossy(&b[..(a.len as usize / 2).min(b.len())]), &drives())
} }
/// Which device each letter stands for just now.
fn drives() -> Vec<(char, String)> { ('A'..='Z').filter_map(|c| unsafe { let mut b = [0u16; 1024]; let n = windows_sys::Win32::Storage::FileSystem::QueryDosDeviceW(wide(&format!("{c}:")).as_ptr(), b.as_mut_ptr(), 1024); (n > 0).then(|| (c, String::from_utf16_lossy(&b[..b.iter().position(|x| *x == 0).unwrap_or(0)]))) }).collect() }
/// `\Device\HarddiskVolume3\a.exe` as `C:\a.exe`, and a server's as Windows writes them.
fn lettered(p: &str, drives: &[(char, String)]) -> Option<String> {
    for (c, d) in drives { if let Some(rest) = p.get(..d.len()).filter(|s| !d.is_empty() && s.eq_ignore_ascii_case(d)).map(|_| &p[d.len()..]).filter(|r| r.starts_with('\\')) { return Some(format!("{c}:{rest}")); } }
    p.strip_prefix(r"\Device\Mup\").map(|r| format!(r"\\{r}"))
}

/// The entries of Windows' list: each a zero, its length and a place as the shell writes it; 255 ends it.
fn parts(b: &[u8]) -> Vec<&[u8]> { let (mut v, mut p) = (vec![], 0); while v.len() < 200 && b.get(p) == Some(&0) { let Some(n) = b.get(p + 1..p + 5) else { break }; let n = u32::from_ne_bytes(n.try_into().unwrap()) as usize; let Some(e) = b.get(p + 5..).and_then(|r| r.get(..n)) else { break }; if whole(e) { v.push(e); } p += 5 + n; } v }
/// A place is a row of pieces that begin with their length, and a zero. Anything else the shell must never see.
fn whole(e: &[u8]) -> bool { let mut p = 0; loop { let Some(n) = e.get(p..p + 2) else { return false }; let n = u16::from_ne_bytes([n[0], n[1]]) as usize; if n == 0 { return p > 0; } if n < 2 || p + n > e.len() { return false; } p += n; } }
fn place(e: &[u8]) -> Option<String> { unsafe { let mut a = vec![0u16; e.len().div_ceil(2) + 1]; std::ptr::copy_nonoverlapping(e.as_ptr(), a.as_mut_ptr() as *mut u8, e.len()); let p = SHGetNameFromIDList(a.as_ptr() as *const ITEMIDLIST, SIGDN_DESKTOPABSOLUTEPARSING).ok()?; let s = p.to_string().ok(); CoTaskMemFree(Some(p.0 as _)); s } }
/// Windows writes "Discord (2)" for the second shortcut of that name it ever made.
fn plain(n: &str) -> &str { match n.rsplit_once(" (") { Some((a, b)) if !a.is_empty() && b.strip_suffix(')').is_some_and(|d| !d.is_empty() && d.len() < 3 && d.bytes().all(|c| c.is_ascii_digit())) => a, _ => n } }
const LIST: &str = r"shell:AppsFolder\";
/// An open program as something that can be pinned: as Windows' list of all apps has it, if it is there. Its file may lie in a folder named after its version, and be gone after the next update.
pub fn lasting(id: &str, a: &App) -> App {
    if a.key == apps::BIN { return apps::bin(); }
    let found = (!id.contains(":\\")).then(|| unsafe { let i: IShellItem = SHCreateItemFromParsingName(&HSTRING::from(format!("{LIST}{id}")), None).ok()?; let say = |k| i.GetDisplayName(k).ok().and_then(|p| { let s = p.to_string().ok(); CoTaskMemFree(Some(p.0 as _)); s }); Some((say(SIGDN_PARENTRELATIVEPARSING)?, say(SIGDN_NORMALDISPLAY)?)) }).flatten();
    match found { Some((id, name)) => app(&if matches!(a.how, How::Store(_)) { id } else { format!("{LIST}{id}") }, &name).unwrap_or_else(|| a.clone()), None => App { pic: None, ..a.clone() } }
}
/// What is written for one of them, and the program it is. None if it is gone.
pub fn app(key: &str, name: &str) -> Option<App> {
    if key == apps::BIN { return Some(apps::bin()); } let p = Path::new(key); let how = if key.starts_with(LIST) || key.to_lowercase().ends_with(".lnk") && apps::away(key) || [".bat", ".cmd"].iter().any(|e| key.to_lowercase().ends_with(e)) && (apps::away(key) || p.is_file()) { How::Shell(key.into()) } else if key.contains('!') && !p.is_file() { How::Store(key.into()) } else if !apps::away(key) && !p.is_file() { return None } else if key.to_lowercase().ends_with(".lnk") { apps::link(key)? } else { How::Direct { exe: key.into(), args: String::new(), dir: String::new(), show: 1, link: key.into() } };
    Some(App { key: key.into(), name: name.into(), plain: apps::plain(name), how, stamp: 0, pic: None, aside: false, loose: false })
}
pub fn pinned() -> Vec<App> { unsafe {
    use windows_sys::Win32::System::Registry::*; let (k, n) = (wide(r"Software\Microsoft\Windows\CurrentVersion\Explorer\Taskband"), wide("Favorites")); let mut len = 0u32; let get = |b: *mut c_void, len: &mut u32| RegGetValueW(HKEY_CURRENT_USER, k.as_ptr(), n.as_ptr(), RRF_RT_REG_BINARY, std::ptr::null_mut(), b, len); if get(std::ptr::null_mut(), &mut len) != 0 || len > 1 << 22 { return vec![]; }
    let mut b = vec![0u8; len as usize]; if get(b.as_mut_ptr() as _, &mut len) != 0 { return vec![]; } b.truncate(len as usize);
    parts(&b).into_iter().filter_map(place).filter_map(|p| {
        // A Store app stands there by its own name behind the place of all apps.
        if !Path::new(&p).is_file() { let id = p.rsplit('\\').next()?; let name = SHCreateItemFromParsingName::<_, _, IShellItem>(&HSTRING::from(format!(r"shell:AppsFolder\{id}")), None).ok().and_then(|i| i.GetDisplayName(SIGDN_NORMALDISPLAY).ok()).map(|n| { let s = n.to_string().unwrap_or_default(); CoTaskMemFree(Some(n.0 as _)); s })?; return app(id, &name); }
        let name = Path::new(&p).file_stem()?.to_string_lossy().into_owned(); app(&p, plain(&name))
    }).collect()
} }

#[cfg(test)]
mod tests {
    use super::*;
    fn made(v: &[&[u8]]) -> Vec<u8> { let mut b = vec![]; for e in v { b.push(0); b.extend((e.len() as u32).to_ne_bytes()); b.extend(*e); } b.push(0xff); b }
    #[test]
    fn the_list_is_taken_apart() {
        let (a, c): (&[u8], &[u8]) = (&[4, 0, 9, 9, 0, 0], &[3, 0, 1, 2, 0, 0, 0]); let b = made(&[a, c]); assert_eq!(parts(&b), [a, c]); assert!(parts(&[]).is_empty()); assert!(parts(&[0xff]).is_empty());
        // Cut off anywhere, or made up: never more than what is really there.
        for n in 0..b.len() { assert!(parts(&b[..n]).len() <= 2); } assert!(parts(&made(&[&[200, 0, 1, 0, 0]])).is_empty()); assert!(parts(&made(&[&[0, 0]])).is_empty()); assert!(parts(&[0, 255, 255, 255, 255, 1]).is_empty());
    }
    #[test]
    fn a_program_is_found_without_opening_it() {
        let me = std::process::id(); let (a, b) = (asked(me).unwrap(), listed(me).unwrap()); assert_eq!(a.to_lowercase(), b.to_lowercase()); assert!(listed(0).is_none() && listed(u32::MAX - 2).is_none());
        let d = [('C', r"\Device\HarddiskVolume3".to_string()), ('D', r"\Device\HarddiskVolume30".into()), ('E', String::new())]; let l = |p: &str| lettered(p, &d); assert_eq!(l(r"\Device\HarddiskVolume3\a b\c.exe").as_deref(), Some(r"C:\a b\c.exe")); assert_eq!(l(r"\device\harddiskvolume30\x.exe").as_deref(), Some(r"D:\x.exe")); assert_eq!(l(r"\Device\Mup\server\share\x.exe").as_deref(), Some(r"\\server\share\x.exe"));
        for p in [r"\Device\HarddiskVolume9\x.exe", r"\Device\HarddiskVolume3", "", "写真"] { assert_eq!(l(p), None, "{p}"); }
    }
    #[test]
    fn a_second_shortcut_has_the_same_name() { for (a, b) in [("Discord (2)", "Discord"), ("Discord", "Discord"), ("Tool (x64)", "Tool (x64)"), (" (2)", " (2)"), ("A (2024)", "A (2024)")] { assert_eq!(plain(a), b); } }
    /// By hand, on a real PC: what is pinned, and what the open windows belong to. Only looks.
    #[test] #[ignore]
    fn look_here() { unsafe { let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED); } let w = Who::new(); println!("resolver {}", w.0.is_some()); for a in pinned() { println!("pin  {:?}  {}", a.name, w.pin(&a).unwrap_or("-".into())); } for h in crate::bar::windows() { println!("open {:?}  {}", crate::peek::title(h).chars().take(25).collect::<String>(), w.window(h).unwrap_or("-".into())); } }
}

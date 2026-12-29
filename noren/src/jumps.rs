//! What a program itself offers at the right mouse button of its icon: pages visited often, tabs closed last, "New window". A program hands such a list to Windows, and
//! Windows keeps it in a file of its own for every program. Only read, nothing there is changed, and nothing of it is kept or written down here.
//!
//! The file: a head, then groups, each with a kind, sometimes a name, and shortcuts as the shell writes them. Two kinds of group Windows fills itself, with the files
//! the program opened last or often; for those it is asked.
use crate::{apps, signs, Pic, wide, words::tr};
use std::{path::PathBuf, sync::mpsc, time::Duration};
use windows::{core::{Interface, GUID, HSTRING, PWSTR}, Win32::{Foundation::{HWND, PROPERTYKEY}, Storage::FileSystem::WIN32_FIND_DATAW, System::Com::{*, StructuredStorage::PropVariantToStringAlloc}, UI::{Shell::{*, Common::IObjectArray, PropertiesSystem::IPropertyStore}, WindowsAndMessaging::{CreatePopupMenu, DestroyMenu, GetMenuDefaultItem, SW_SHOWNORMAL, GMDI_USEDISABLED}}}};

#[derive(Clone, PartialEq, Debug)]
pub enum What { /** A shortcut, as it stands in the file. */ Link(Vec<u8>), /** A file or folder. */ File(String), Line }
pub struct Entry { pub name: String, pub pic: Option<Pic>, pub what: What }
pub struct Group { pub name: String, pub entries: Vec<Entry> }
/// So many of one group, and of all together. Windows shows about as many.
const EACH: usize = 10; const MOST: usize = 24;
/// No list that a program really made is larger.
const LARGE: u64 = 4 << 20;

/// The name of a program's file: a sum over its mark in capitals.
fn sum(mark: &str) -> u64 { let mut s = u64::MAX; for b in mark.to_uppercase().encode_utf16().flat_map(u16::to_le_bytes) { s ^= b as u64; for _ in 0..8 { s = if s & 1 != 0 { s >> 1 ^ 0x92c6_4265_d321_39a4 } else { s >> 1 }; } } s }
fn file(mark: &str) -> Option<PathBuf> { Some(crate::recent::folder()?.join("CustomDestinations").join(format!("{:x}.customDestinations-ms", sum(mark)))) }

enum Part { /** With a name of its own, and where its shortcuts begin. */ Named(String, u32, usize), /** Windows' own: 1 often, 2 last. */ Known(u32), Tasks(u32, usize) }
/// One group's head. `at` goes on behind it.
fn part(b: &[u8], at: &mut usize) -> Option<Part> {
    let four = |at: &mut usize| -> Option<u32> { let v = u32::from_le_bytes(b.get(*at..*at + 4)?.try_into().ok()?); *at += 4; Some(v) };
    Some(match four(at)? { 0 => { let n = u16::from_le_bytes(b.get(*at..*at + 2)?.try_into().ok()?) as usize; *at += 2; let t: Vec<u16> = b.get(*at..*at + 2 * n)?.as_chunks::<2>().0.iter().map(|c| u16::from_le_bytes(*c)).collect(); *at += 2 * n; let c = four(at)?; Part::Named(String::from_utf16_lossy(&t), c, *at) } 1 => Part::Known(four(at)?), 2 => { let c = four(at)?; Part::Tasks(c, *at) } _ => return None })
}
const END: [u8; 4] = [0xab, 0xfb, 0xbf, 0xba];
fn key(n: u32) -> PROPERTYKEY { PROPERTYKEY { fmtid: GUID::from_u128(0x9f4c2855_9f79_4b39_a8d0_e1d42de1d5f3), pid: n } }
const TITLE: PROPERTYKEY = PROPERTYKEY { fmtid: GUID::from_u128(0xf29f85e0_4ff9_1068_ab91_08002b27b3d9), pid: 2 };
unsafe fn taken(p: PWSTR) -> String { unsafe { let s = p.to_string().unwrap_or_default(); CoTaskMemFree(Some(p.0 as _)); s } }
/// "@file,-12" stands for words in that file.
fn said(s: &str) -> String { if !s.starts_with('@') { return s.into(); } let mut b = [0u16; 512]; if unsafe { SHLoadIndirectString(&HSTRING::from(s), &mut b, None) }.is_err() { return String::new(); } String::from_utf16_lossy(&b[..b.iter().position(|c| *c == 0).unwrap_or(0)]) }
fn text(b: &[u16]) -> String { String::from_utf16_lossy(&b[..b.iter().position(|c| *c == 0).unwrap_or(b.len())]) }

/// A shortcut from its bytes, and how many of them it takes.
unsafe fn link(b: &[u8]) -> Option<(IShellLinkW, usize)> { unsafe {
    // Only shortcuts: a file must not choose which part of the shell reads it.
    if b.get(..16)? != [1, 0x14, 2, 0, 0, 0, 0, 0, 0xc0, 0, 0, 0, 0, 0, 0, 0x46] { return None; } let s = SHCreateMemStream(Some(&b[16..]))?; let l: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).ok()?; l.cast::<IPersistStream>().ok()?.Load(&s).ok()?;
    let mut at = 0; s.Seek(0, STREAM_SEEK_CUR, Some(&mut at)).ok()?; (at > 0).then_some((l, 16 + at as usize))
} }
unsafe fn entry(l: &IShellLinkW, bytes: &[u8], px: i32) -> Option<Entry> { unsafe {
    let p: Option<IPropertyStore> = l.cast().ok(); let of = |k: &PROPERTYKEY| p.as_ref().and_then(|p| p.GetValue(k).ok()).filter(|v| !v.is_empty()).and_then(|v| PropVariantToStringAlloc(&v).ok()).map(|s| taken(s)).unwrap_or_default();
    // A line between two tasks.
    if p.as_ref().and_then(|p| p.GetValue(&key(6)).ok()).and_then(|v| bool::try_from(&v).ok()).unwrap_or(false) { return Some(Entry { name: String::new(), pic: None, what: What::Line }); }
    let mut b = [0u16; 1024]; let mut name = said(&of(&TITLE)); if name.is_empty() && l.GetDescription(&mut b).is_ok() { name = said(&text(&b)); }
    let mut f = WIN32_FIND_DATAW::default(); let _ = l.GetPath(&mut b, &mut f, SLGP_RAWPATH.0 as u32); let path = text(&b); if name.is_empty() { name = std::path::Path::new(&path).file_stem()?.to_string_lossy().into_owned(); } if name.is_empty() { return None; }
    b.fill(0); let mut n = 0; let sign = if l.GetIconLocation(&mut b, &mut n).is_ok() { text(&b) } else { String::new() }; let sign = if sign.is_empty() { n = 0; path } else { sign };
    Some(Entry { name, pic: picture(&sign, n, px), what: What::Link(bytes.to_vec()) })
} }
/// The small picture of an entry. Only from this PC: nobody waits for one in the network.
unsafe fn picture(file: &str, n: i32, px: i32) -> Option<Pic> { unsafe {
    use windows_sys::Win32::UI::WindowsAndMessaging::{DestroyIcon, PrivateExtractIconsW}; let mut l = [0u16; 1024]; windows_sys::Win32::System::Environment::ExpandEnvironmentStringsW(wide(file).as_ptr(), l.as_mut_ptr(), 1024); let file = text(&l); if file.as_bytes().get(1) != Some(&b':') { return None; }
    let v = wide(&file); let mut b = [0u16; 260]; b.get_mut(..v.len())?.copy_from_slice(&v); let mut h = std::ptr::null_mut(); if PrivateExtractIconsW(b.as_ptr(), n, px, px, &mut h, std::ptr::null_mut(), 1, 0) != 1 || h.is_null() { return None; } let p = signs::of_icon(h, px); DestroyIcon(h); p
} }
/// Windows' own two: what the program opened last, or often.
unsafe fn known(mark: &str, how: APPDOCLISTTYPE, px: i32) -> Vec<Entry> { unsafe {
    let get = || -> windows::core::Result<Vec<Entry>> {
        let d: IApplicationDocumentLists = CoCreateInstance(&ApplicationDocumentLists, None, CLSCTX_INPROC_SERVER)?; d.SetAppID(&HSTRING::from(mark))?; let a: IObjectArray = d.GetList(how, EACH as u32)?; let mut v = vec![];
        for i in 0..a.GetCount()?.min(EACH as u32) {
            let Ok(u) = a.GetAt::<windows::core::IUnknown>(i) else { continue };
            if let Ok(s) = u.cast::<IShellItem>() { let (Ok(n), Ok(p)) = (s.GetDisplayName(SIGDN_NORMALDISPLAY), s.GetDisplayName(SIGDN_DESKTOPABSOLUTEPARSING)) else { continue }; let (n, p) = (taken(n), taken(p)); let how = apps::App { key: p.clone(), name: n.clone(), plain: String::new(), how: apps::How::Shell(p.clone()), stamp: 0, pic: None, aside: false, loose: false }; v.push(Entry { name: n, pic: if p.as_bytes().get(1) == Some(&b':') { apps::icon(&how, px) } else { None }, what: What::File(p) }); }
            else if let Ok(l) = u.cast::<IShellLinkW>() { let Some(s) = SHCreateMemStream(None) else { continue }; if l.cast::<IPersistStream>()?.Save(&s, true).is_err() { continue; } let mut n = 0; s.Seek(0, STREAM_SEEK_CUR, Some(&mut n))?; let mut b = vec![0u8; n as usize]; s.Seek(0, STREAM_SEEK_SET, None)?; s.Read(b.as_mut_ptr() as _, n as u32, None).ok()?; let mut all = vec![1, 0x14, 2, 0, 0, 0, 0, 0, 0xc0, 0, 0, 0, 0, 0, 0, 0x46]; all.extend(b); if let Some(e) = entry(&l, &all, px) { v.push(e); } }
        } Ok(v)
    }; get().unwrap_or_default()
} }
/// So many shortcuts of the file, from `at` on, which goes on behind them. None: something about them is odd, and nothing behind them can be trusted.
unsafe fn links(b: &[u8], at: &mut usize, n: u32, most: usize, px: i32) -> Option<Vec<Entry>> { unsafe { let mut v = vec![]; for i in 0..n { if i > 200 { return None; } let r = b.get(*at..)?; let (l, k) = link(r)?; if v.len() < most { if let Some(e) = entry(&l, &r[..k.min(r.len())], px) { v.push(e); } } *at += k; } Some(v) } }
/// What stands in such a file. Damaged: as much as was whole.
unsafe fn read(b: &[u8], mark: &str, px: i32) -> Vec<Group> { unsafe {
    let mut out = vec![]; let four = |i: usize| b.get(i..i + 4).map(|x| u32::from_le_bytes(x.try_into().unwrap())); if four(0) != Some(2) { return out; } let n = four(4).unwrap_or(0).min(20); let mut at = 12;
    for _ in 0..n {
        let Some(p) = part(b, &mut at) else { break }; let (name, v) = match p { Part::Known(k) => match k { 1 => (tr("Often used").to_string(), Some(known(mark, ADLT_FREQUENT, px))), 2 => (tr("Opened last").to_string(), Some(known(mark, ADLT_RECENT, px))), _ => (String::new(), Some(vec![])) }, Part::Named(s, n, _) => (said(&s), links(b, &mut at, n, EACH, px)), Part::Tasks(n, _) => (tr("Tasks").to_string(), links(b, &mut at, n, 2 * EACH, px)) };
        let Some(v) = v else { break }; if v.iter().any(|e| e.what != What::Line) { out.push(Group { name, entries: v }); } if b.get(at..at + 4) != Some(&END) { break; } at += 4;
    } out
} }
/// Everything a program offers. A program without a list of its own: what it opened last. Has to be asked from a thread with COM.
unsafe fn all(mark: &str, px: i32) -> Vec<Group> { unsafe {
    let b = file(mark).filter(|f| std::fs::metadata(f).is_ok_and(|m| m.len() <= LARGE)).and_then(|f| std::fs::read(f).ok()); let mut v = match b { Some(b) => read(&b, mark, px), None => vec![] };
    if v.is_empty() { let k = known(mark, ADLT_RECENT, px); if !k.is_empty() { v.push(Group { name: tr("Opened last").into(), entries: k }); } }
    // Tasks always have room, whatever else there is.
    let last = v.last().map_or(0, |g| g.entries.len()); let mut room = MOST.saturating_sub(last); let n = v.len(); for g in v.iter_mut().take(n.saturating_sub(1)) { g.entries.truncate(room); room -= g.entries.len(); } v.retain(|g| !g.entries.is_empty()); v
} }
/// The same for whoever can't wait: what isn't there in time is left out, and the menu opens without it.
pub fn of(mark: &str, px: i32, most: Duration) -> Vec<Group> { let (tx, rx) = mpsc::channel(); let m = mark.to_string(); std::thread::spawn(move || unsafe { let c = CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE); let _ = tx.send(all(&m, px)); if c.is_ok() { CoUninitialize(); } }); rx.recv_timeout(most).unwrap_or_default() }

/// Starts one. True if it went.
pub fn start(w: &What) -> bool { match w { What::Line => false, What::File(p) => crate::launch::shell(p, false).is_ok(), What::Link(b) => { let b = b.clone(); std::thread::spawn(move || unsafe {
    let c = CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE);
    // The shortcut's own first choice, as at a double click: with everything that stands in it, also for Store apps.
    let go = || -> windows::core::Result<()> { let (l, _) = link(&b).ok_or(windows::core::Error::empty())?; let c: IContextMenu = l.cast()?; let m = CreatePopupMenu()?; let _ = c.QueryContextMenu(m, 0, 1, 0x7fff, CMF_DEFAULTONLY); let n = GetMenuDefaultItem(m, 0, GMDI_USEDISABLED); let r = if n == u32::MAX { Err(windows::core::Error::empty()) } else { let i = CMINVOKECOMMANDINFO { cbSize: size_of::<CMINVOKECOMMANDINFO>() as u32, fMask: 0x100, hwnd: HWND::default(), lpVerb: windows::core::PCSTR((n - 1) as usize as *const u8), nShow: SW_SHOWNORMAL.0, ..Default::default() }; c.InvokeCommand(&i) }; let _ = DestroyMenu(m); r };
    let ok = go().is_ok(); if c.is_ok() { CoUninitialize(); } ok }).join().unwrap_or(false) } } }

#[cfg(test)]
mod tests {
    use super::*;
    fn com(f: impl FnOnce() + Send + 'static) { std::thread::spawn(move || unsafe { let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED); f(); }).join().unwrap(); }
    /// A shortcut with a title, as a program puts it into its list.
    fn made(title: &str, args: &str) -> Vec<u8> { unsafe {
        let l: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).unwrap(); l.SetPath(&HSTRING::from(r"C:\Windows\System32\cmd.exe")).unwrap(); l.SetArguments(&HSTRING::from(args)).unwrap(); l.SetDescription(&HSTRING::from("what it is about")).unwrap();
        if !title.is_empty() { let p: IPropertyStore = l.cast().unwrap(); p.SetValue(&TITLE, &windows::Win32::System::Com::StructuredStorage::PROPVARIANT::from(title)).unwrap(); p.Commit().unwrap(); }
        let s = SHCreateMemStream(None).unwrap(); l.cast::<IPersistStream>().unwrap().Save(&s, true).unwrap(); let mut n = 0; s.Seek(0, STREAM_SEEK_CUR, Some(&mut n)).unwrap(); s.Seek(0, STREAM_SEEK_SET, None).unwrap(); let mut b = vec![0u8; n as usize]; s.Read(b.as_mut_ptr() as _, n as u32, None).ok().unwrap(); let mut v = vec![1, 0x14, 2, 0, 0, 0, 0, 0, 0xc0, 0, 0, 0, 0, 0, 0, 0x46]; v.extend(b); v
    } }
    fn list() -> Vec<u8> { let mut b = vec![]; for n in [2u32, 2, 0, 0] { b.extend(n.to_le_bytes()); } b.extend(7u16.to_le_bytes()); for c in "Harbour".encode_utf16() { b.extend(c.to_le_bytes()); } b.extend(2u32.to_le_bytes()); b.extend(made("The quay", "/c one")); b.extend(made("", "/c two")); b.extend(END); for n in [2u32, 1] { b.extend(n.to_le_bytes()); } b.extend(made("New window", "/c three")); b.extend(END); b }
    #[test]
    fn a_programs_own_list_is_read() { com(|| unsafe {
        let b = list(); let v = read(&b, "Made.Up", 16); let names: Vec<_> = v.iter().map(|g| g.entries.iter().map(|e| e.name.as_str()).collect::<Vec<_>>()).collect(); assert_eq!(names, [vec!["The quay", "what it is about"], vec!["New window"]]); assert_eq!(v[0].name, "Harbour"); assert!(v[0].entries[0].pic.is_some());
        let What::Link(l) = &v[1].entries[0].what else { panic!() }; let (l, n) = link(l).unwrap(); let mut a = [0u16; 64]; l.GetArguments(&mut a).unwrap(); assert_eq!(text(&a), "/c three"); assert!(n > 16);
        // Cut off or damaged anywhere: less of it, never a crash.
        for n in (0..b.len()).step_by(7) { let _ = read(&b[..n], "Made.Up", 16); } let mut x = 7u32; for _ in 0..1500 { let mut c = b.clone(); for _ in 0..3 { x = x.wrapping_mul(1664525).wrapping_add(1013904223); let i = (x >> 8) as usize % c.len(); c[i] = x as u8; } let _ = read(&c, "Made.Up", 16); } assert!(read(&[], "Made.Up", 16).is_empty());
    }); }
    /// By hand, on a real PC: how much is read of all the lists there, and how quickly. Only looks, and says numbers only, never a word of what stands in them.
    #[test]
    fn look_at_the_lists() { if std::env::var_os("NOREN_JUMPS").is_none() { return; } com(|| unsafe {
        let d = crate::recent::folder().unwrap().join("CustomDestinations"); let (mut files, mut whole, mut n, mut pics, mut slow) = (0, 0, 0, 0, 0u128); for f in std::fs::read_dir(d).unwrap().flatten() { let Ok(b) = std::fs::read(f.path()) else { continue }; if b.len() < 40 { continue; } files += 1; let t = std::time::Instant::now(); let v = read(&b, "Made.Up", 24); slow = slow.max(t.elapsed().as_millis()); if !v.is_empty() { whole += 1; } n += v.iter().map(|g| g.entries.len()).sum::<usize>(); pics += v.iter().flat_map(|g| &g.entries).filter(|e| e.pic.is_some()).count(); } println!("{files} files, {whole} with something, {n} entries, {pics} with a picture, slowest {slow} ms");
        let w = crate::who::Who::new(); for h in crate::bar::windows() { if let Some(m) = w.window(h) { let t = std::time::Instant::now(); let v = all(&m, 24); println!("{}: a file {}, groups {:?}, {} ms", m.rsplit('\\').next().unwrap(), file(&m).is_some_and(|f| f.exists()), v.iter().map(|g| g.entries.len()).collect::<Vec<_>>(), t.elapsed().as_millis()); } }
    }); }
    /// A chosen one really starts, with what stands behind its program.
    #[test]
    fn a_chosen_one_starts() { let f = crate::home().join("jump started.txt"); let g = f.clone(); com(move || { let w = What::Link(made("Go", &format!("/c echo here> \"{}\"", g.display()))); assert!(start(&w)); }); for _ in 0..50 { if std::fs::read_to_string(&f).is_ok_and(|s| s.contains("here")) { return; } std::thread::sleep(Duration::from_millis(100)); } panic!("it never came"); }
    /// The sum of a known name: that of the Explorer in every Windows since 7.
    #[test]
    fn the_file_has_the_right_name() { assert_eq!(format!("{:x}", sum("Microsoft.Windows.Explorer")), "f01b4d95cf55d32a"); assert_eq!(sum("microsoft.windows.explorer"), sum("Microsoft.Windows.Explorer")); }
}

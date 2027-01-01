//! Windows' own menu for a file or an app, its properties and "Open with", in a program of their own: whatever others hang into that menu runs there, and
//! can't pull Noren down or make it slow. It ends when its last window is closed, and soon after the menu itself has left.
use crate::wide;
use std::{cell::RefCell, time::{Duration, Instant}};
use windows::{core::{Interface, HSTRING, PCSTR, PCWSTR, w}, Win32::{Foundation::*, System::Ole::OleInitialize, UI::{Shell::{*, Common::ITEMIDLIST}, WindowsAndMessaging::*}}};

pub const FLAG: &str = "--theirs";
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum What { Menu, Properties, With, Copy, Cut, Delete, /** A shortcut on the desktop. */ Desktop, /** The same, and it stands where it was let go. */ Drop }
const NAMES: [(What, &str); 8] = [(What::Menu, "menu"), (What::Properties, "properties"), (What::With, "with"), (What::Copy, "copy"), (What::Cut, "cut"), (What::Delete, "delete"), (What::Desktop, "desktop"), (What::Drop, "drop")];
const LIST: &str = "list"; const CHOSEN: u32 = WM_APP + 1;
/// One line of Windows' menu. `of`: the line it belongs under, by its place in the list. `id` 0: it only opens others.
#[derive(Clone, PartialEq, Debug)]
pub struct Entry { pub id: u32, pub of: Option<usize>, pub off: bool, pub verb: String, pub words: String }
impl Entry {
    fn line(&self) -> String { let one = |s: &str| s.replace(['\t', '\n', '\r'], " "); format!("{}\t{}\t{}\t{}\t{}\n", self.id, self.of.map_or(-1, |o| o as i64), self.off as u8, one(&self.verb), one(&self.words)) }
    fn read(s: &str) -> Option<Entry> { let mut p = s.trim_end().splitn(5, '\t'); Some(Entry { id: p.next()?.parse().ok()?, of: usize::try_from(p.next()?.parse::<i64>().ok()?).ok(), off: p.next()? == "1", verb: p.next()?.into(), words: p.next()?.trim().into() }) }
}
/// Has the helper read Windows' menu for `path`. Its lines, and the way to tell it which one was chosen: closing that ends it.
pub fn list(path: &str) -> Option<(Vec<Entry>, std::process::ChildStdin)> {
    use std::{io::BufRead, process::*}; let mut c = Command::new(std::env::current_exe().ok()?).args([FLAG, LIST, "0", "0", path]).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().ok()?; let to = c.stdin.take()?; let mut v = vec![]; let mut whole = false;
    for l in std::io::BufReader::new(c.stdout.take()?).lines().take(500) { let Ok(l) = l else { break }; if l == "." { whole = true; break; } v.extend(Entry::read(&l)); } whole.then_some((v, to))
}
thread_local! { /** The folder it lies in. */ static AT: std::cell::OnceCell<Vec<u16>> = const { std::cell::OnceCell::new() }; }
/// Another program's part of the menu may never answer. Then the helper ends, so that none are left behind.
static DONE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false); fn done() { DONE.store(true, std::sync::atomic::Ordering::SeqCst); }
thread_local! { static NOW: RefCell<Option<IContextMenu>> = const { RefCell::new(None) }; }

/// Starts the helper. What is over at once is waited for, and whether it worked is said. `x`, `y`: where on the screen the menu opens.
pub fn ask(what: What, path: &str, name: &str, x: i32, y: i32) -> Result<bool, u32> {
    let verb = NAMES.iter().find(|n| n.0 == what).unwrap().1; let no = |e: std::io::Error| e.raw_os_error().unwrap_or(0) as u32;
    std::process::Command::new(std::env::current_exe().map_err(no)?).args([FLAG, verb, &x.to_string(), &y.to_string(), path, name]).spawn().and_then(|mut c| if matches!(what, What::Copy | What::Cut | What::Desktop | What::Drop) { c.wait().map(|s| s.success()) } else { Ok(true) }).map_err(no)
}
struct Id(*mut ITEMIDLIST); impl Drop for Id { fn drop(&mut self) { unsafe { ILFree(Some(self.0)); } } }

/// The helper itself.
pub fn serve(a: &[String]) { unsafe {
    let listed = a.get(1).is_some_and(|x| x == LIST); let (Some(what), Some(path)) = (if listed { Some(What::Menu) } else { a.get(1).and_then(|n| NAMES.iter().find(|x| x.1 == n)).map(|x| x.0) }, a.get(4).filter(|p| !p.is_empty())) else { return }; let n = |i: usize| a.get(i).and_then(|x| x.parse::<i32>().ok()).unwrap_or(0);
    std::thread::spawn(|| { std::thread::sleep(Duration::from_secs(15)); if !DONE.load(std::sync::atomic::Ordering::SeqCst) { std::process::exit(1); } }); if path.contains(":\\") || path.starts_with(r"\\") { if let Some(d) = std::path::Path::new(path).parent() { AT.with(|a| { let _ = a.set(wide(&d.to_string_lossy())); }); } }
    // No window of Windows' about a missing drive.
    windows_sys::Win32::System::Diagnostics::Debug::SetErrorMode(0x8003); if OleInitialize(None).is_err() { return; }
    dark();
    let me = HINSTANCE(windows_sys::Win32::System::LibraryLoader::GetModuleHandleW(std::ptr::null()) as _); let c = WNDCLASSW { lpfnWndProc: Some(proc), hInstance: me, lpszClassName: w!("NorenTheirs"), ..Default::default() }; RegisterClassW(&c);
    let Ok(h) = CreateWindowExW(WS_EX_TOOLWINDOW, w!("NorenTheirs"), w!(""), WS_POPUP, n(2), n(3), 0, 0, None, None, Some(me), None) else { return }; if listed { if offer(h, path).unwrap_or(false) { rest(h); } NOW.with(|n| n.take()); return; }
    // What is over at once has nothing to show: Noren stays in front and says it.
    if !matches!(what, What::Copy | What::Cut | What::Desktop | What::Drop) { let _ = SetForegroundWindow(h); }
    if matches!(what, What::Desktop | What::Drop) { let made = shortcut(path, a.get(5).map_or("", |s| s.as_str())); if let (What::Drop, Some(f)) = (what, &made) { put_at(f, n(2), n(3)); } std::process::exit(made.is_none() as i32); }
    if what == What::With { done(); let p = HSTRING::from(path.as_str()); let _ = SHOpenWithDialog(None, &OPENASINFO { pcszFile: PCWSTR(p.as_ptr()), pcszClass: PCWSTR::null(), oaifInFlags: OAIF_ALLOW_REGISTRATION | OAIF_EXEC }); }
    else if !show(h, what, path, n(2), n(3)).unwrap_or(false) { NOW.with(|n| n.take()); std::process::exit(1); }
    if matches!(what, What::Copy | What::Cut) { let _ = windows::Win32::System::Ole::OleFlushClipboard(); NOW.with(|n| n.take()); return; }
    rest(h); NOW.with(|n| n.take());
} }
/// Stays as long as what was chosen needs it.
unsafe fn rest(h: HWND) { unsafe {
    // What was chosen may still have a window, or work on without one for a moment.
    SetTimer(Some(h), 1, 500, None); let (mut seen, mut there) = (Instant::now(), Instant::now()); let menu = wide(&crate::class()); let mut m = MSG::default();
    while GetMessageW(&mut m, None, 0, 0).0 > 0 {
        let _ = TranslateMessage(&m); DispatchMessageW(&m); if m.message != WM_TIMER || m.hwnd != h { continue; }
        if FindWindowW(PCWSTR(menu.as_ptr()), None).is_ok() { there = Instant::now(); } /* With a window it is still at work, a copy for example, also if Noren has ended. */ if busy() { seen = Instant::now(); } else if there.elapsed() > Duration::from_secs(4) || seen.elapsed() > Duration::from_secs(10) { break; }
    }
} }
/// Windows' menus in light or dark, as Noren's own colours are. Without that they would always be white. Windows has no name for this, only a number; if it isn't
/// there, the menu stays white.
pub unsafe fn dark() { unsafe {
    use windows_sys::Win32::System::LibraryLoader::*; let set = std::fs::read_to_string(crate::home().join("set.txt")).unwrap_or_default(); let i = crate::theme::named(set.lines().find_map(|l| l.strip_prefix("colours=")).unwrap_or_default()); let mode = if crate::theme::ALL[i].dark { 2 } else { 3 };
    let u = LoadLibraryExW(wide("uxtheme.dll").as_ptr(), std::ptr::null_mut(), LOAD_LIBRARY_SEARCH_SYSTEM32); if u.is_null() { return; }
    if let Some(f) = GetProcAddress(u, 135 as _) { let f: unsafe extern "system" fn(i32) -> i32 = std::mem::transmute(f); f(mode); } if let Some(f) = GetProcAddress(u, 136 as _) { let f: unsafe extern "system" fn() = std::mem::transmute(f); f(); }
} }
/// Whether one of its windows can be seen.
fn busy() -> bool { unsafe {
    unsafe extern "system" fn each(h: HWND, l: LPARAM) -> windows::core::BOOL { unsafe { let mut p = 0; GetWindowThreadProcessId(h, Some(&mut p)); if p == std::process::id() && IsWindowVisible(h).as_bool() { *(l.0 as *mut bool) = true; return false.into(); } true.into() } }
    let mut b = false; let _ = EnumWindows(Some(each), LPARAM(&mut b as *mut _ as isize)); b
} }
/// False: nothing was chosen.
unsafe fn show(h: HWND, what: What, path: &str, x: i32, y: i32) -> windows::core::Result<bool> { unsafe {
    let (c, m) = menu_of(h, path)?; if !matches!(what, What::Copy | What::Cut) { done(); }
    let picked = if what == What::Menu { let r = TrackPopupMenuEx(m, (TPM_RETURNCMD | TPM_RIGHTBUTTON).0, x, y, h, None).0; let _ = PostMessageW(Some(h), WM_NULL, WPARAM(0), LPARAM(0)); if r < 1 { let _ = DestroyMenu(m); return Ok(false); } Ok(r as usize - 1) } else { Err(match what { What::Copy => (c"copy", w!("copy")), What::Cut => (c"cut", w!("cut")), What::Delete => (c"delete", w!("delete")), _ => (c"properties", w!("properties")) }) };
    let r = invoke(h, &c, picked, x, y); let _ = DestroyMenu(m); r.map(|_| true)
} }
unsafe fn id_of(path: &str) -> windows::core::Result<Id> { unsafe { let mut id = std::ptr::null_mut(); SHParseDisplayName(&HSTRING::from(path), None, &mut id, 0, None)?; Ok(Id(id)) } }
unsafe fn menu_of(h: HWND, path: &str) -> windows::core::Result<(IContextMenu, HMENU)> { unsafe {
    let id = id_of(path)?; let last = ILFindLastID(id.0) as *const _; let f: IShellFolder = SHBindToParent(id.0, None)?; let c: IContextMenu = f.GetUIObjectOf(h, &[last], None)?;
    let m = CreatePopupMenu()?; c.QueryContextMenu(m, 0, 1, 0x7fff, CMF_NORMAL | CMF_ITEMMENU).ok()?; NOW.with(|n| *n.borrow_mut() = Some(c.clone())); Ok((c, m))
} }
unsafe fn invoke(h: HWND, c: &IContextMenu, picked: Result<usize, (&std::ffi::CStr, PCWSTR)>, x: i32, y: i32) -> windows::core::Result<()> { unsafe {
    // The words are given twice, the second time in full.
    let mut i = CMINVOKECOMMANDINFOEX { cbSize: size_of::<CMINVOKECOMMANDINFOEX>() as u32, fMask: 0x4000 | CMIC_MASK_PTINVOKE, hwnd: h, nShow: SW_SHOWNORMAL.0, ptInvoke: POINT { x, y }, ..Default::default() }; AT.with(|d| if let Some(d) = d.get() { i.lpDirectoryW = PCWSTR(d.as_ptr()); });
    (i.lpVerb, i.lpVerbW) = match picked { Ok(n) => (PCSTR(n as *const u8), PCWSTR(n as *const u16)), Err((a, w)) => (PCSTR(a.as_ptr() as _), w) };
    c.InvokeCommand(&i as *const _ as *const CMINVOKECOMMANDINFO)
} }
/// Writes the lines out and waits for the chosen one. False: none was.
unsafe fn offer(h: HWND, path: &str) -> windows::core::Result<bool> { unsafe {
    use std::io::Write; let (c, m) = menu_of(h, path)?; let mut v = vec![]; fill(&c, m); lines(&c, m, None, &mut v); let mut s: String = v.iter().map(Entry::line).collect(); s.push_str(".\n"); { let mut o = std::io::stdout().lock(); let _ = o.write_all(s.as_bytes()); let _ = o.flush(); } done();
    let to = h.0 as isize; std::thread::spawn(move || { let mut s = String::new(); let _ = std::io::stdin().read_line(&mut s); let _ = PostMessageW(Some(HWND(to as _)), CHOSEN, WPARAM(s.trim().parse().unwrap_or(0)), LPARAM(0)); });
    let mut msg = MSG::default(); while GetMessageW(&mut msg, None, 0, 0).0 > 0 { if msg.hwnd == h && msg.message == CHOSEN { if msg.wParam.0 == 0 { break; } let mut p = POINT::default(); let _ = GetCursorPos(&mut p); let _ = SetForegroundWindow(h); return invoke(h, &c, Ok(msg.wParam.0 - 1), p.x, p.y).map(|_| true); } let _ = TranslateMessage(&msg); DispatchMessageW(&msg); } Ok(false)
} }
unsafe fn lines(c: &IContextMenu, m: HMENU, of: Option<usize>, v: &mut Vec<Entry>) { unsafe {
    for p in 0..GetMenuItemCount(Some(m)).clamp(0, 200) as u32 {
        let mut b = [0u16; 512]; let mut i = MENUITEMINFOW { cbSize: size_of::<MENUITEMINFOW>() as u32, fMask: MIIM_FTYPE | MIIM_ID | MIIM_STRING | MIIM_SUBMENU | MIIM_STATE, dwTypeData: windows::core::PWSTR(b.as_mut_ptr()), cch: 511, ..Default::default() }; if GetMenuItemInfoW(m, p, true, &mut i).is_err() || i.fType.contains(MFT_SEPARATOR) { continue; }
        let ours = (1..0x8000).contains(&i.wID); let say = |k: u32| -> String { if !ours { return String::new(); } let mut b = [0u16; 512]; if c.GetCommandString(i.wID as usize - 1, k, None, windows::core::PSTR(b.as_mut_ptr() as _), 511).is_err() { return String::new(); } String::from_utf16_lossy(&b[..b.iter().position(|x| *x == 0).unwrap_or(0)]) };
        let mut words = crate::kin::plain(String::from_utf16_lossy(&b[..i.cch.min(511) as usize]).split('\t').next().unwrap_or("")); if words.is_empty() { words = say(GCS_HELPTEXTW); } if words.trim().is_empty() { continue; }
        let sub = (!i.hSubMenu.is_invalid()).then_some(i.hSubMenu); let at = v.len(); v.push(Entry { id: if sub.is_some() { 0 } else { i.wID }, of, off: i.fState.0 & 3 != 0, verb: if sub.is_some() { String::new() } else { say(GCS_VERBW) }, words });
        // One menu inside another, no deeper. Most are only filled when somebody opens them.
        if let Some(s) = sub { if of.is_none() { lines(c, s, Some(at), v); } if v.len() == at + 1 { v.pop(); } }
    }
} }
/// Has every menu inside this one filled, all at once. "Send to" goes on filling itself while messages are taken: until nothing has come for a while, a second at most.
unsafe fn fill(c: &IContextMenu, m: HMENU) { unsafe {
    let subs: Vec<(i32, HMENU)> = (0..GetMenuItemCount(Some(m)).clamp(0, 200)).map(|p| (p, GetSubMenu(m, p))).filter(|x| !x.1.is_invalid()).collect(); if subs.is_empty() { return; }
    for (p, s) in &subs { let (w, l) = (WPARAM(s.0 as usize), LPARAM(*p as isize)); if let Ok(c) = c.cast::<IContextMenu3>() { let _ = c.HandleMenuMsg2(WM_INITMENUPOPUP, w, l, None); } else if let Ok(c) = c.cast::<IContextMenu2>() { let _ = c.HandleMenuMsg(WM_INITMENUPOPUP, w, l); } }
    let all = || subs.iter().map(|x| GetMenuItemCount(Some(x.1))).sum::<i32>(); let began = Instant::now(); let (mut n, mut at) = (all(), began);
    while at.elapsed().as_millis() < 250 && began.elapsed().as_millis() < 1000 { let mut msg = MSG::default(); while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() { let _ = TranslateMessage(&msg); DispatchMessageW(&msg); } std::thread::sleep(Duration::from_millis(5)); let now = all(); if now != n { (n, at) = (now, Instant::now()); } }
} }
/// A shortcut on the desktop. Never over anything.
unsafe fn shortcut(path: &str, name: &str) -> Option<std::path::PathBuf> { unsafe {
    use windows::Win32::System::Com::*; let d = crate::apps::known(&windows_sys::Win32::UI::Shell::FOLDERID_Desktop)?; let name: String = name.chars().filter(|c| !c.is_control() && !r#"\/:*?"<>|"#.contains(*c)).take(100).collect(); let name = if name.trim().is_empty() { "Noren" } else { name.trim() };
    let to = (1..100).map(|n| d.join(if n == 1 { format!("{name}.lnk") } else { format!("{name} ({n}).lnk") })).find(|p| !p.exists())?; if path.to_ascii_lowercase().ends_with(".lnk") { return std::fs::copy(path, &to).ok().map(|_| to); }
    let l: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).ok()?; let id = id_of(path).ok()?; l.SetIDList(id.0).ok()?; if let Some(p) = std::path::Path::new(path).parent().filter(|_| path.contains(":\\")) { let _ = l.SetWorkingDirectory(&HSTRING::from(p.as_os_str())); } l.cast::<IPersistFile>().ok()?.Save(&HSTRING::from(to.as_os_str()), true).ok()?; Some(to)
} }
/// Moves an icon on the desktop to where the mouse was. Windows' own desktop does it, and it may put it beside that place, in its rows. Where that doesn't work it stays where Windows put it.
unsafe fn put_at(f: &std::path::Path, x: i32, y: i32) -> Option<()> { unsafe {
    use windows::Win32::System::{Com::*, Variant::VARIANT}; let p = HSTRING::from(f.as_os_str()); SHChangeNotify(SHCNE_CREATE, SHCNF_PATHW | SHCNF_FLUSH, Some(p.as_ptr() as _), None);
    let all: IShellWindows = CoCreateInstance(&ShellWindows, None, CLSCTX_LOCAL_SERVER).ok()?; let mut hw = 0; let none = VARIANT::default(); let d = all.FindWindowSW(&none, &none, SWC_DESKTOP, &mut hw, SWFO_NEEDDISPATCH).ok()?;
    let b: IShellBrowser = d.cast::<IServiceProvider>().ok()?.QueryService(&SID_STopLevelBrowser).ok()?; let v: IFolderView = b.QueryActiveShellView().ok()?.cast().ok()?; let view = v.cast::<IShellView>().ok()?.GetWindow().ok()?;
    // The icons may lie on several screens: their places count from the corner of the list, and it means an icon's upper left corner.
    let list = FindWindowExW(Some(view), None, w!("SysListView32"), None).unwrap_or(view); let mut at = POINT { x, y }; let _ = windows::Win32::Graphics::Gdi::ScreenToClient(list, &mut at); let mut gap = POINT::default(); if v.GetSpacing(&mut gap).is_ok() { at.x -= gap.x / 2; at.y -= gap.y / 2; }
    let id = id_of(&f.to_string_lossy()).ok()?; let last = ILFindLastID(id.0) as *const ITEMIDLIST; let began = Instant::now(); while v.GetItemPosition(last).is_err() { if began.elapsed() > Duration::from_secs(3) { return None; } std::thread::sleep(Duration::from_millis(30)); }
    v.SelectAndPositionItems(1, &last, Some(&at), SVSI_POSITIONITEM.0 as u32).ok()
} }
unsafe extern "system" fn proc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT { unsafe {
    // Some draw their lines themselves, or fill a menu inside only when it opens.
    if matches!(m, WM_INITMENUPOPUP | WM_DRAWITEM | WM_MEASUREITEM | WM_MENUCHAR) { if let Some(c) = NOW.with(|n| n.try_borrow().ok().and_then(|n| n.clone())) { if let Ok(c) = c.cast::<IContextMenu3>() { let mut r = LRESULT(0); if c.HandleMenuMsg2(m, w, l, Some(&mut r)).is_ok() { return r; } } else if let Ok(c) = c.cast::<IContextMenu2>() { if c.HandleMenuMsg(m, w, l).is_ok() { return LRESULT(0); } } } }
    DefWindowProcW(h, m, w, l)
} }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn lines_go_over_and_back() { for e in [Entry { id: 7, of: None, off: false, verb: "copy".into(), words: "Copy".into() }, Entry { id: 0, of: Some(3), off: true, verb: String::new(), words: "開く 😀".into() }] { assert_eq!(Entry::read(&e.line()), Some(e)); } assert_eq!(Entry::read("x"), None); assert_eq!(Entry::read(""), None); assert_eq!(Entry::read(&Entry { id: 1, of: None, off: false, verb: "a".into(), words: "two\tlines\nhere".into() }.line()).unwrap().words, "two lines here"); }
    /// Windows' own menu for a made-up file, as this PC fills it. Nothing in it is chosen.
    #[test]
    fn every_line_of_send_to() { unsafe {
        let _ = OleInitialize(None); let f = crate::home().join("one.txt"); std::fs::create_dir_all(crate::home()).unwrap(); std::fs::write(&f, "x").unwrap(); let t = Instant::now(); let (c, m) = menu_of(HWND::default(), &f.to_string_lossy()).unwrap(); let at = t.elapsed(); let mut v = vec![]; fill(&c, m); lines(&c, m, None, &mut v); println!("menu {at:.0?}, lines {:.0?}, {} of them, {} below others", t.elapsed(), v.len(), v.iter().filter(|e| e.of.is_some()).count());
        for (i, e) in v.iter().enumerate().filter(|(_, e)| e.id == 0) { println!("{}: {}", e.words, v.iter().filter(|x| x.of == Some(i)).count()); let mut n = -1; let _ = GetMenuItemCount(Some(m)); for p in 0..GetMenuItemCount(Some(m)) { let s = GetSubMenu(m, p); let mut b = [0u16; 200]; let k = GetMenuStringW(m, p as u32, Some(&mut b), MF_BYPOSITION); if k > 0 && crate::kin::plain(&String::from_utf16_lossy(&b[..k as usize])) == e.words { n = GetMenuItemCount(Some(s)); for q in 0..n { let mut b = [0u16; 200]; let mut i = MENUITEMINFOW { cbSize: size_of::<MENUITEMINFOW>() as u32, fMask: MIIM_FTYPE | MIIM_ID | MIIM_STRING | MIIM_STATE, dwTypeData: windows::core::PWSTR(b.as_mut_ptr()), cch: 199, ..Default::default() }; let r = GetMenuItemInfoW(s, q as u32, true, &mut i); println!("  {q}: id {} type {:x} state {:x} letters {} {:?}", i.wID, i.fType.0, i.fState.0, i.cch, r.is_ok()); } } } println!("  in the menu itself: {n}"); }
        let _ = DestroyMenu(m); NOW.with(|n| n.take());
    } }
}

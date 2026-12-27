//! Windows' own menu for a file or an app, its properties and "Open with", in a program of their own: whatever others hang into that menu runs there, and
//! can't pull Noren down or make it slow. It ends when its last window is closed, and soon after the menu itself has left.
use crate::wide;
use std::{cell::RefCell, time::{Duration, Instant}};
use windows::{core::{Interface, HSTRING, PCSTR, PCWSTR, w}, Win32::{Foundation::*, System::Ole::OleInitialize, UI::{Shell::{*, Common::ITEMIDLIST}, WindowsAndMessaging::*}}};

pub const FLAG: &str = "--theirs";
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum What { Menu, Properties, With }
const NAMES: [(What, &str); 3] = [(What::Menu, "menu"), (What::Properties, "properties"), (What::With, "with")];
thread_local! { static NOW: RefCell<Option<IContextMenu>> = const { RefCell::new(None) }; }

/// Starts the helper. `x`, `y`: where on the screen the menu opens.
pub fn ask(what: What, path: &str, x: i32, y: i32) -> Result<(), u32> {
    let name = NAMES.iter().find(|n| n.0 == what).unwrap().1; let no = |e: std::io::Error| e.raw_os_error().unwrap_or(0) as u32;
    std::process::Command::new(std::env::current_exe().map_err(no)?).args([FLAG, name, &x.to_string(), &y.to_string(), path]).spawn().map(|_| ()).map_err(no)
}
struct Id(*mut ITEMIDLIST); impl Drop for Id { fn drop(&mut self) { unsafe { ILFree(Some(self.0)); } } }

/// The helper itself.
pub fn serve(a: &[String]) { unsafe {
    let (Some(what), Some(path)) = (a.get(1).and_then(|n| NAMES.iter().find(|x| x.1 == n)).map(|x| x.0), a.get(4).filter(|p| !p.is_empty())) else { return }; let n = |i: usize| a.get(i).and_then(|x| x.parse::<i32>().ok()).unwrap_or(0);
    // No window of Windows' about a missing drive.
    windows_sys::Win32::System::Diagnostics::Debug::SetErrorMode(0x8003); if OleInitialize(None).is_err() { return; }
    let me = HINSTANCE(windows_sys::Win32::System::LibraryLoader::GetModuleHandleW(std::ptr::null()) as _); let c = WNDCLASSW { lpfnWndProc: Some(proc), hInstance: me, lpszClassName: w!("NorenTheirs"), ..Default::default() }; RegisterClassW(&c);
    let Ok(h) = CreateWindowExW(WS_EX_TOOLWINDOW, w!("NorenTheirs"), w!(""), WS_POPUP, n(2), n(3), 0, 0, None, None, Some(me), None) else { return }; let _ = SetForegroundWindow(h);
    if what == What::With { let p = HSTRING::from(path.as_str()); let _ = SHOpenWithDialog(None, &OPENASINFO { pcszFile: PCWSTR(p.as_ptr()), pcszClass: PCWSTR::null(), oaifInFlags: OAIF_ALLOW_REGISTRATION | OAIF_EXEC }); }
    else if !show(h, what, path, n(2), n(3)).unwrap_or(false) { NOW.with(|n| n.take()); return; }
    // What was chosen may still have a window, or work on without one for a moment.
    SetTimer(Some(h), 1, 500, None); let (began, mut there) = (Instant::now(), Instant::now()); let menu = wide(&crate::class()); let mut m = MSG::default();
    while GetMessageW(&mut m, None, 0, 0).0 > 0 {
        let _ = TranslateMessage(&m); DispatchMessageW(&m); if m.message != WM_TIMER || m.hwnd != h { continue; }
        if FindWindowW(PCWSTR(menu.as_ptr()), None).is_ok() { there = Instant::now(); } if there.elapsed() > Duration::from_secs(4) || began.elapsed() > Duration::from_secs(10) && !busy() { break; }
    }
    NOW.with(|n| n.take());
} }
/// Whether one of its windows can be seen.
fn busy() -> bool { unsafe {
    unsafe extern "system" fn each(h: HWND, l: LPARAM) -> windows::core::BOOL { unsafe { let mut p = 0; GetWindowThreadProcessId(h, Some(&mut p)); if p == std::process::id() && IsWindowVisible(h).as_bool() { *(l.0 as *mut bool) = true; return false.into(); } true.into() } }
    let mut b = false; let _ = EnumWindows(Some(each), LPARAM(&mut b as *mut _ as isize)); b
} }
/// False: nothing was chosen.
unsafe fn show(h: HWND, what: What, path: &str, x: i32, y: i32) -> windows::core::Result<bool> { unsafe {
    let mut id = std::ptr::null_mut(); SHParseDisplayName(&HSTRING::from(path), None, &mut id, 0, None)?; let id = Id(id); let last = ILFindLastID(id.0) as *const _; let f: IShellFolder = SHBindToParent(id.0, None)?; let c: IContextMenu = f.GetUIObjectOf(h, &[last], None)?;
    let m = CreatePopupMenu()?; c.QueryContextMenu(m, 0, 1, 0x7fff, CMF_NORMAL | CMF_ITEMMENU).ok()?; NOW.with(|n| *n.borrow_mut() = Some(c.clone()));
    let picked = if what == What::Menu { let r = TrackPopupMenuEx(m, (TPM_RETURNCMD | TPM_RIGHTBUTTON).0, x, y, h, None).0; let _ = PostMessageW(Some(h), WM_NULL, WPARAM(0), LPARAM(0)); if r < 1 { let _ = DestroyMenu(m); return Ok(false); } Some(r as usize - 1) } else { None };
    // The words are given twice, the second time in full.
    let mut i = CMINVOKECOMMANDINFOEX { cbSize: size_of::<CMINVOKECOMMANDINFOEX>() as u32, fMask: 0x4000 | CMIC_MASK_PTINVOKE, hwnd: h, nShow: SW_SHOWNORMAL.0, ptInvoke: POINT { x, y }, ..Default::default() };
    (i.lpVerb, i.lpVerbW) = match picked { Some(n) => (PCSTR(n as *const u8), PCWSTR(n as *const u16)), None => (PCSTR(c"properties".as_ptr() as _), w!("properties")) };
    let r = c.InvokeCommand(&i as *const _ as *const CMINVOKECOMMANDINFO); let _ = DestroyMenu(m); r.map(|_| true)
} }
unsafe extern "system" fn proc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT { unsafe {
    // Some draw their lines themselves, or fill a menu inside only when it opens.
    if matches!(m, WM_INITMENUPOPUP | WM_DRAWITEM | WM_MEASUREITEM | WM_MENUCHAR) { if let Some(c) = NOW.with(|n| n.try_borrow().ok().and_then(|n| n.clone())) { if let Ok(c) = c.cast::<IContextMenu3>() { let mut r = LRESULT(0); if c.HandleMenuMsg2(m, w, l, Some(&mut r)).is_ok() { return r; } } else if let Ok(c) = c.cast::<IContextMenu2>() { if c.HandleMenuMsg(m, w, l).is_ok() { return LRESULT(0); } } } }
    DefWindowProcW(h, m, w, l)
} }

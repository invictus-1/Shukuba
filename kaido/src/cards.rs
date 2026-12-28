//! The windows of a menu, one for each card. So it opens right at the mouse and downwards, also where Kaidō's own window ends, as Windows' menus do.
//! They only show what the app has drawn, and hand every click on: for the app a card is a place beside its window. They never take the keys away.
use crate::{gfx::R, safe::wide, theme};
use std::{cell::RefCell, ptr::{null, null_mut}};
use windows_sys::Win32::{Foundation::*, Graphics::{Dwm::*, Gdi::*}, System::LibraryLoader::GetModuleHandleW, UI::{Controls::{MARGINS, WM_MOUSELEAVE}, Input::KeyboardAndMouse::{TrackMouseEvent, TME_LEAVE, TRACKMOUSEEVENT}, WindowsAndMessaging::*}};

/// Paints a card, by its number.
type Paint = fn(usize, HDC);
struct Card { h: HWND, at: R, seen: bool }
thread_local! { static ALL: RefCell<Vec<Card>> = const { RefCell::new(vec![]) }; static HOW: std::cell::Cell<Option<Paint>> = const { std::cell::Cell::new(None) }; }

/// The room for menus on the screen a point is on, both as from the window's corner. The taskbar isn't part of it.
pub fn room(h: HWND, x: i32, y: i32) -> Option<R> { unsafe {
    let mut p = POINT { x, y }; ClientToScreen(h, &mut p); let mut m: MONITORINFO = std::mem::zeroed(); m.cbSize = size_of::<MONITORINFO>() as u32; if GetMonitorInfoW(MonitorFromPoint(p, MONITOR_DEFAULTTONEAREST), &mut m) == 0 { return None; }
    let w = m.rcWork; let mut o = POINT { x: 0, y: 0 }; ClientToScreen(h, &mut o); (w.right > w.left && w.bottom > w.top).then(|| R::new(w.left - o.x, w.top - o.y, w.right - w.left, w.bottom - w.top))
} }
pub fn is(h: HWND) -> bool { !h.is_null() && ALL.with(|a| a.borrow().iter().any(|c| c.h == h)) }
/// The frame, the round corners and the blur are Windows' own, in the colours of the theme.
unsafe fn dress(h: HWND) { unsafe {
    let e = theme::edge(); let e = (e & 0xff) << 16 | e & 0xff00 | e >> 16 & 0xff; let g = theme::glass(); for (k, v) in [(DWMWA_TRANSITIONS_FORCEDISABLED as u32, 1u32), (DWMWA_WINDOW_CORNER_PREFERENCE as u32, 2), (DWMWA_BORDER_COLOR as u32, e), (20, theme::now().dark as u32), (38, if g { 3 } else { 1 })] { DwmSetWindowAttribute(h, k, &v as *const _ as _, 4); }
    let m = if g { -1 } else { 0 }; DwmExtendFrameIntoClientArea(h, &MARGINS { cxLeftWidth: m, cxRightWidth: m, cyTopHeight: m, cyBottomHeight: m });
} }
unsafe fn cloak(h: HWND, on: u32) { unsafe { DwmSetWindowAttribute(h, DWMWA_CLOAK as u32, &on as *const _ as _, 4); } }
unsafe fn new(of: HWND) -> HWND { unsafe {
    let me = GetModuleHandleW(null()); let class = wide("KaidoMenu"); let c = WNDCLASSW { lpfnWndProc: Some(proc), hInstance: me, hCursor: LoadCursorW(null_mut(), IDC_ARROW), lpszClassName: class.as_ptr(), ..std::mem::zeroed() }; RegisterClassW(&c);
    CreateWindowExW(WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE, class.as_ptr(), null(), WS_POPUP, 0, 0, 1, 1, of, null_mut(), me, null())
} }
/// Shows these cards, places as from the window's corner, and no others. None: all of them go.
pub fn show(of: HWND, v: &[R], how: Paint) { unsafe {
    HOW.set(Some(how)); let mut o = POINT { x: 0, y: 0 }; ClientToScreen(of, &mut o);
    for (i, r) in v.iter().enumerate() {
        if ALL.with(|a| a.borrow().len()) <= i { let h = new(of); if h.is_null() { return; } ALL.with(|a| a.borrow_mut().push(Card { h, at: R::default(), seen: false })); }
        let at = R::new(o.x + r.x, o.y + r.y, r.w, r.h); let Some((h, was, seen)) = ALL.with(|a| { let mut a = a.borrow_mut(); let c = &mut a[i]; let r = (c.h, c.at, c.seen); c.at = at; c.seen = true; Some(r) }) else { return };
        // Nobody sees it before it is painted.
        if !seen { cloak(h, 1); dress(h); } if !seen || (was.x, was.y, was.w, was.h) != (at.x, at.y, at.w, at.h) { SetWindowPos(h, HWND_TOP, at.x, at.y, at.w, at.h, SWP_NOACTIVATE | SWP_SHOWWINDOW | if seen { SWP_NOZORDER } else { 0 }); }
        if !seen { DefWindowProcW(h, WM_NCACTIVATE, 0, -1); DefWindowProcW(h, WM_NCACTIVATE, 1, -1); } let dc = GetDC(h); how(i, dc); ReleaseDC(h, dc); ValidateRect(h, null()); if !seen { cloak(h, 0); }
    }
    let go: Vec<HWND> = ALL.with(|a| a.borrow_mut().iter_mut().skip(v.len()).filter_map(|c| std::mem::take(&mut c.seen).then_some(c.h)).collect()); for h in go.into_iter().rev() { ShowWindow(h, SW_HIDE); }
} }

unsafe extern "system" fn proc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT { unsafe {
    match m {
        WM_PAINT => { let mut p = std::mem::zeroed(); let dc = BeginPaint(h, &mut p); if let (Some(f), Some(i)) = (HOW.get(), ALL.with(|a| a.borrow().iter().position(|c| c.h == h))) { f(i, dc); } EndPaint(h, &p); 0 }
        WM_ERASEBKGND => 1, WM_MOUSEACTIVATE => MA_NOACTIVATE as LRESULT, WM_NCACTIVATE => DefWindowProcW(h, m, 1, -1), WM_CLOSE | WM_DPICHANGED => 0,
        WM_MOUSEMOVE | WM_LBUTTONDOWN | WM_LBUTTONUP | WM_MBUTTONUP | WM_RBUTTONDOWN | WM_RBUTTONUP | WM_XBUTTONDOWN => { if m == WM_MOUSEMOVE { TrackMouseEvent(&mut TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: h, dwHoverTime: 0 }); }
            let of = GetWindow(h, GW_OWNER); let mut p = POINT { x: (l & 0xffff) as i16 as i32, y: (l >> 16 & 0xffff) as i16 as i32 }; MapWindowPoints(h, of, &mut p, 1); SendMessageW(of, m, w, (p.x as u16 as u32 | (p.y as u16 as u32) << 16) as LPARAM) }
        WM_MOUSELEAVE | WM_MOUSEWHEEL => SendMessageW(GetWindow(h, GW_OWNER), m, w, l),
        _ => DefWindowProcW(h, m, w, l),
    }
} }

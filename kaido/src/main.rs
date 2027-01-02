//! 街道 Kaidō: a fast file manager. This is the trial version: looking through folders, deleting, putting back.
#![cfg_attr(not(test), windows_subsystem = "windows")]
#![allow(dead_code)] // gfx.rs and path.rs come from Zakki whole
#[macro_use] mod words;
mod app; mod bin; mod cards; mod catch; mod clip; mod counts; mod courier; mod deep; mod doorway; mod drag; mod ear; mod early; mod veil; mod theme; mod saveas; mod savebar; mod setup; mod access; mod draw; mod facts; mod papers; mod gfx; mod helper; mod hunt; mod journey; mod known; mod like; mod list; mod look; #[path = "../../shared/kept.rs"] mod kept; #[path = "../../shared/names.rs"] mod names; mod ntfs; mod path; mod pics; mod place; mod others; mod snaps; mod logos; mod mark; mod kin; mod pins; mod rise; mod problem_list; mod problems; mod room; mod safe; mod shift; mod meet; mod space; mod grown; mod twins; mod update; mod work;
#[cfg(test)] mod courier_test;
#[cfg(test)] mod safe_test;
#[cfg(test)] mod shots; #[cfg(test)] mod speed_test;
#[cfg(test)] mod menu_test; #[cfg(test)] mod pair_test; #[cfg(test)] mod round_test; #[cfg(test)] mod more_test; #[cfg(test)] mod details_test; #[cfg(test)] mod room_test;
#[cfg(test)] mod words_list;
use app::{App, Key, Mods, Page};
use words::tr;
use std::{cell::RefCell, ptr::{null, null_mut}, sync::{atomic::{AtomicBool, Ordering::*}, Arc}};
use windows_sys::Win32::{Foundation::*, Graphics::{Dwm::{DwmExtendFrameIntoClientArea, DwmSetWindowAttribute}, Gdi::*}, System::{DataExchange::*, LibraryLoader::GetModuleHandleW, Memory::*, Threading::CreateMutexW}, UI::{Controls::{MARGINS, WM_MOUSELEAVE}, HiDpi::{GetDpiForWindow, GetSystemMetricsForDpi}, Input::KeyboardAndMouse::*, WindowsAndMessaging::*}};

thread_local! { static APP: RefCell<Option<App>> = const { RefCell::new(None) }; }
const NEWS: u32 = WM_APP + 1;
const CHOSEN: u32 = WM_APP + 2;
const CLOSE: u32 = WM_APP + 3;
/// Windows says that files are opened by other programs now.
const OPENERS: u32 = WM_APP + 24;
/// The timer that rolls the list on under a box, and opens the menus inside a menu.
const ROLLS: usize = 4; static ROLLING: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
/// Another program wrote to the clipboard, and nobody has looked at it yet.
static FRESH: AtomicBool = AtomicBool::new(true);
/// How large everything is: what Windows says for this screen, and what somebody chose under Settings.
fn scale(h: HWND) -> f32 { unsafe { GetDpiForWindow(h).max(96) as f32 / 96.0 * like::scale() } }
/// Windows blurs what lies behind the window, if it can and if its own switch for transparency is on.
fn may_shine(h: HWND) -> bool { unsafe {
    use windows_sys::Win32::System::Registry::*; let (mut on, mut n) = (0u32, 4u32); let key = safe::wide(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize");
    let ok = RegGetValueW(HKEY_CURRENT_USER, key.as_ptr(), safe::wide("EnableTransparency").as_ptr(), RRF_RT_REG_DWORD, null_mut(), &mut on as *mut _ as _, &mut n) == ERROR_SUCCESS; let none = 1u32;
    theme::may(ok && on != 0 && DwmSetWindowAttribute(h, 38, &none as *const _ as _, 4) == 0)
} }
/// The frame belongs to Windows, but it takes our colours, and the blurred background where somebody wants that.
unsafe fn dress(h: HWND) { unsafe { let t = theme::now(); let c = (t.bg & 0xff) << 16 | t.bg & 0xff00 | t.bg >> 16; for (k, v) in [(20u32, t.dark as u32), /* With the blurred background Windows would paint its strip at the top solid in that colour. */ (35, if theme::glass() { 0xffff_ffff } else { c })] { DwmSetWindowAttribute(h, k, &v as *const _ as *const _, 4); }
    let g = theme::glass(); let (how, m) = (if g { 3u32 } else { 1 }, if g { -1 } else { 0 }); DwmExtendFrameIntoClientArea(h, &MARGINS { cxLeftWidth: m, cxRightWidth: m, cyTopHeight: m, cyBottomHeight: m }); DwmSetWindowAttribute(h, 38, &how as *const _ as *const _, 4); if mark::wear(h) { catch::same_sign(h); } } }
/// The part of the frame a point is on. The top belongs to us, so Windows has to be told where one takes the window along or makes it larger.
fn part(h: HWND, x: i32, y: i32) -> Option<u32> { unsafe {
    let mut p = POINT { x, y }; ScreenToClient(h, &mut p); let mut r = std::mem::zeroed(); GetClientRect(h, &mut r); let e = GetSystemMetricsForDpi(SM_CXPADDEDBORDER, GetDpiForWindow(h)) + 1;
    with(|a| { if IsZoomed(h) == 0 && p.y < e { return Some(if p.x < e * 3 { HTTOPLEFT } else if p.x >= r.right - e * 3 { HTTOPRIGHT } else { HTTOP }); } if let Some(i) = a.trio.iter().position(|b| b.has(p.x, p.y)).filter(|i| !a.menu.as_ref().is_some_and(|m| m.covers(a.trio[*i]))) { return Some([HTMINBUTTON, HTMAXBUTTON, HTCLOSE][i]); } a.on_bar(p.x, p.y).then_some(HTCAPTION) }).flatten()
} }
/// The mouse left the top or the rest of the window. It may only have gone from one to the other, and says so in any order.
fn still_on(h: HWND) -> (i32, i32) { unsafe { let mut p = POINT { x: 0, y: 0 }; if GetCursorPos(&mut p) == 0 { return (-1, -1); } let on = WindowFromPoint(p); if !cards::is(on) && (on != h || part(h, p.x, p.y).is_none()) { return (-1, -1); } ScreenToClient(h, &mut p); (p.x, p.y) } }
fn trio(w: WPARAM) -> Option<u8> { match w as u32 { HTMINBUTTON => Some(0), HTMAXBUTTON => Some(1), HTCLOSE => Some(2), _ => None } }
/// The button of the window that went down.
static DOWN: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(9);
/// Looks at Windows' clipboard, if it changed since the last look. Windows activates the window before the app is there: then there is nobody to tell yet.
fn clipboard(h: HWND) { if with(|_| ()).is_none() || !FRESH.swap(false, Relaxed) { return; } let v = clip::theirs(h); if !clip::ours() { with(|a| a.text_came()); with(|a| if !matches!(&v, Some((v, None)) if a.still_cut(v)) { a.clipboard(v.map(|(v, c)| (v, c.unwrap_or(true)))) }); } }
const FOLDER: usize = 0x4b61_6964;
fn with<T>(f: impl FnOnce(&mut App) -> T) -> Option<T> { APP.with(|a| a.try_borrow_mut().ok().and_then(|mut a| a.as_mut().map(f))) }
fn mods() -> Mods { let d = |k: u16| unsafe { GetKeyState(k as i32) < 0 }; Mods { ctrl: d(VK_CONTROL), shift: d(VK_SHIFT), alt: d(VK_MENU) } }

fn main() {
    if helper::serve().is_some() || others::serve() || snaps::serve() { return; }
    if let Some(c) = setup::run() { std::process::exit(c); }
    // Opened by another program. What only Explorer knows, Explorer gets.
    let asked = place::asked(); if let Some(Some(p)) = &asked { if place::special(p) { place::explorer(Some(p)); return; } }
    // Started with Windows: it only waits beside the clock.
    let quiet = early::asked();
    let want = match &asked { Some(p) => p.as_deref().map(given), None if quiet => None, None => std::env::args().nth(1).map(|p| given(&p)) };
    // A name of its own for each home, so that a test never meets the Kaidō somebody uses.
    let mark = bin::home().to_string_lossy().bytes().fold(0xcbf29ce484222325u64, |h, b| (h ^ b.to_ascii_lowercase() as u64).wrapping_mul(0x100000001b3));
    let class = safe::wide(&format!("Kaido-{mark:x}"));
    unsafe {
        CreateMutexW(null(), 1, safe::wide(&format!("Local\\Kaido-{mark:x}")).as_ptr());
        let there = GetLastError() == ERROR_ALREADY_EXISTS; if there && quiet { return; }
        if there && !(asked.is_none() && took_over(&class)) { if !hand_over(&class, want.as_deref().unwrap_or("")) && asked.is_some() { place::unanswered(want.as_deref()); } return; }
        if asked.is_some() && !place::begin(want.clone()) { return; }
        let _ = std::fs::create_dir_all(bin::home());
        let crashed = problems::start(&bin::home().join("Problems"));
        // Never the folder it was started from: an open folder can't be moved.
        let _ = std::env::set_current_dir(std::env::var_os("SystemRoot").unwrap_or("C:\\".into()));
        #[cfg(feature = "breaks")] match std::env::var("KAIDO_BREAK").as_deref() { Ok("crash") => panic!("for the test"), Ok("hang") => std::thread::sleep(std::time::Duration::from_secs(60)), _ => {} }
        let me = GetModuleHandleW(null());
        let c = WNDCLASSW { style: CS_DBLCLKS, lpfnWndProc: Some(proc), hInstance: me, hCursor: LoadCursorW(null_mut(), IDC_ARROW), hIcon: LoadIconW(me, 1 as _), lpszClassName: class.as_ptr(), ..std::mem::zeroed() };
        RegisterClassW(&c);
        let h = CreateWindowExW(0, class.as_ptr(), safe::wide("Kaidō").as_ptr(), WS_OVERLAPPEDWINDOW & !WS_SYSMENU, CW_USEDEFAULT, CW_USEDEFAULT, 1180, 760, null_mut(), null_mut(), me, null());
        if h.is_null() { problems::note(problem_list::Problem::Page, problems::Detail::System(GetLastError() as i32)); problems::finish(); return; }
        like::load(); may_shine(h); let scale = scale(h);
        if scale != 1.0 { SetWindowPos(h, null_mut(), 0, 0, (1180.0 * scale) as i32, (760.0 * scale) as i32, SWP_NOMOVE | SWP_NOZORDER); }
        // On a small screen, or a much enlarged one, that is more than there is room for.
        catch::whole(h);
        theme::load(); words::load(); dress(h); saveas::load(h); bar();
        let to = h as isize; SELF.store(to, Relaxed);
        place::again(); let gave = place::gave_back();
        // Nothing to wait for: folders don't lead here any more. If that happened just now, somebody has to know, so then there is a window.
        if quiet && gave.is_none() && !(place::HERE && place::is_on()) { let _ = early::turn(false); DestroyWindow(h); problems::finish(); return; }
        let quiet = quiet && gave.is_none(); if place::HERE { early::moved(&std::env::current_exe().unwrap_or_default()); }
        let mut a = App::new(Arc::new(move || { PostMessageW(to as HWND, NEWS, 0, 0); }), scale);
        if crashed { a.say(tr("Kaidō ended without closing the last time. Under Problems you can see what it noted."), app::Tone::Bad); }
        match gave {
            Some(place::Gave::Failed) => { problems::note(problem_list::Problem::Place, problems::Detail::None); a.say(tr("Kaidō didn't open three times, so folders open in Explorer again. Under Settings you can switch it back on."), app::Tone::Bad); }
            Some(place::Gave::Windows) => { problems::note(problem_list::Problem::Update, problems::Detail::None); a.say(tr("Windows sends folders to Explorer again, maybe since an update. Kaidō has stepped back. Under Settings you can try it again."), app::Tone::Bad); }
            None => {}
        }
        let first = want.filter(|p| std::path::Path::new(p).is_dir()).or_else(|| a.places.first().map(|p| p.1.clone())).unwrap_or("C:\\".into());
        if asked.is_some() || std::env::args().nth(1).is_some() || !a.last_time() { a.go(&first); }
        APP.with(|x| *x.borrow_mut() = Some(a));
        clipboard(h); catch::turn(h, place::HERE && place::is_on());
        if quiet { with(|a| a.rest()); catch::wait(h); } else { catch::appear(h, SW_SHOWDEFAULT); SetTimer(h, 1, 120, None); }
        let all = windows_sys::Win32::UI::Shell::SHChangeNotifyEntry { pidl: null_mut(), fRecursive: 1 }; let heard = windows_sys::Win32::UI::Shell::SHChangeNotifyRegister(h, windows_sys::Win32::UI::Shell::SHCNRF_ShellLevel, windows_sys::Win32::UI::Shell::SHCNE_ASSOCCHANGED as i32, OPENERS, 1, &all);
        ear::start(bin::home()); clip::listen(h); drag::open(h as isize, over, drop_here, stay, gone);
        let mut m = std::mem::zeroed();
        while GetMessageW(&mut m, null_mut(), 0, 0) > 0 { TranslateMessage(&m); DispatchMessageW(&m); }
        if heard != 0 { windows_sys::Win32::UI::Shell::SHChangeNotifyDeregister(heard); }
        known::end(); savebar::end(); ear::end();
        if let Some(mut a) = APP.with(|x| x.borrow_mut().take()) { a.leaves(); a.work.end(); a.pics.end(); a.facts.end(); } app::side::written();
        problems::finish(); place::ended();
    }
}
/// The bar under "Save as" windows comes and goes with their key.
/// Somebody wants to choose the folder in Kaidō, for the window of another program.
fn choose(top: isize) { let h = SELF.load(Relaxed) as HWND; if h.is_null() { return; } let hidden = unsafe { IsWindowVisible(h) } == 0; with(|a| a.wanted_by(top, hidden)); catch::show(h); catch::whole(h); after(h, true); }
static SELF: std::sync::atomic::AtomicIsize = std::sync::atomic::AtomicIsize::new(0);
/// The folder that was chosen, or none, goes to that window, and that one is in front again.
fn give(h: HWND, top: isize, folder: String, hidden: bool) { unsafe {
    SetForegroundWindow(top as HWND); if hidden { put_away(h); } if folder.is_empty() { return; } if with(|a| a.work.save_as(folder, top)) != Some(true) { with(|a| a.say(tr("The other window didn't take the folder. Nothing was saved."), app::Tone::Bad)); }
} }
/// Closed with the switch for Explorer's place on: it stays ready beside the clock. Out of Windows' list of open folders until it is back.
fn put_away(h: HWND) -> bool { if !catch::put_away(h) { return false; } with(|a| a.rest()); known::end(); true }
fn bar() { if saveas::is_on() { savebar::begin(choose, || with(|a| a.open_folders()).unwrap_or_default(), |p| if with(|a| a.work.save_as(p.clone(), 0)) != Some(true) { savebar::went(&p, saveas::How::Stayed); }); } else { savebar::end(); } }
/// The Kaidō that runs is another program than this one, an older trial for example. Whoever opens this one wants this one, so the
/// other is asked to close, as by its own button. False: it is this very program, or it stays, because it copies and asks first.
unsafe fn took_over(class: &[u16]) -> bool { unsafe {
    use windows_sys::Win32::System::Threading::*; let mut h = null_mut(); for _ in 0..60 { h = FindWindowW(class.as_ptr(), null()); if !h.is_null() { break; } std::thread::sleep(std::time::Duration::from_millis(50)); } if h.is_null() { return false; }
    let mut id = 0; GetWindowThreadProcessId(h, &mut id); let p = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_SYNCHRONIZE, 0, id); if p.is_null() { return false; }
    let (mut b, mut n) = ([0u16; 2048], 2048); let theirs = if QueryFullProcessImageNameW(p, 0, b.as_mut_ptr(), &mut n) != 0 { String::from_utf16_lossy(&b[..n as usize]) } else { String::new() }; let mine = std::env::current_exe().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
    let gone = !theirs.is_empty() && !mine.is_empty() && theirs.to_lowercase() != mine && /* An old trial, opened from an old shortcut, never pushes a newer one aside. */ !setup::newer(std::path::Path::new(&theirs), std::path::Path::new(&mine)) && { PostMessageW(h, WM_CLOSE, 0, 0); WaitForSingleObject(p, 6000) == WAIT_OBJECT_0 }; CloseHandle(p); gone
} }
/// Gives a folder to the Kaidō that already runs, and brings it to the front. False if it doesn't answer.
unsafe fn hand_over(class: &[u16], p: &str) -> bool { unsafe {
    let mut h = null_mut(); for _ in 0..60 { h = FindWindowW(class.as_ptr(), null()); if !h.is_null() { break; } std::thread::sleep(std::time::Duration::from_millis(50)); }
    if h.is_null() { return false; }
    let w: Vec<u16> = p.encode_utf16().collect(); let c = COPYDATASTRUCT { dwData: FOLDER, cbData: w.len() as u32 * 2, lpData: w.as_ptr() as _ }; let mut r = 0;
    if SendMessageTimeoutW(h, WM_COPYDATA, 0, &c as *const _ as LPARAM, SMTO_ABORTIFHUNG, 3000, &mut r) == 0 || r != 1 { return false; }
    if IsWindowVisible(h) == 0 { return false; } if IsIconic(h) != 0 { ShowWindow(h, SW_RESTORE); } SetForegroundWindow(h); true
} }
/// Windows' own window for any colour. It begins with the one that is worn, and offers the ten beside it.
unsafe fn own_colour(h: HWND) -> Option<u32> { unsafe {
    use windows_sys::Win32::UI::Controls::Dialogs::*; let turned = |c: u32| (c & 0xff) << 16 | c & 0xff00 | c >> 16 & 0xff; let mut beside = [0xffffffu32; 16]; for (a, b) in beside.iter_mut().zip(&theme::ACCENTS) { *a = turned(b.1); }
    let mut c: CHOOSECOLORW = std::mem::zeroed(); c.lStructSize = size_of::<CHOOSECOLORW>() as u32; c.hwndOwner = h; c.rgbResult = turned(theme::accent(theme::index()).unwrap_or(theme::road())); c.lpCustColors = beside.as_mut_ptr(); c.Flags = CC_FULLOPEN | CC_RGBINIT; (ChooseColorW(&mut c) != 0).then(|| turned(c.rgbResult))
} }
/// A folder as it was given at the start. Of "V:\\" in quotation marks Windows leaves V:" behind, sometimes with a space or more after it.
fn given(p: &str) -> String { let p = p.split('"').next().unwrap_or(""); if p.len() == 2 && p.ends_with(':') { format!("{p}\\") } else { p.into() } }
fn over(h: isize, x: i32, y: i32, v: &[String], k: u32, may: u32) -> u32 { if !ROLLING.swap(true, std::sync::atomic::Ordering::Relaxed) { unsafe { SetTimer(h as HWND, ROLLS, 30, None); } } let r = with(|a| a.over(x, y, v, k, may)).unwrap_or(0); after(h as HWND, true); r }
fn drop_here(h: isize, x: i32, y: i32, v: &[String], k: u32, may: u32) -> u32 { let r = with(|a| { let r = a.over(x, y, v, k, may); a.dropped(v, r); a.over_at = None; r }).unwrap_or(0); after(h as HWND, true); r }
/// What was dropped lies where other programs keep things for a moment. They clear it away as soon as they hear that it was taken, so they hear it once
/// it is copied. Everything else goes on meanwhile, also the question what is to happen with a name that is there already.
fn stay(h: isize) { unsafe {
    let mut m: MSG = std::mem::zeroed(); while with(|a| a.work.at_work()) == Some(true) && IsWindow(h as HWND) != 0 {
        MsgWaitForMultipleObjects(0, null(), 0, 50, QS_ALLINPUT); while PeekMessageW(&mut m, null_mut(), 0, 0, PM_REMOVE) != 0 { if m.message == WM_QUIT { PostQuitMessage(m.wParam as i32); return; } TranslateMessage(&m); DispatchMessageW(&m); }
    }
} }
fn gone(h: isize) { with(|a| { a.aimed = None; a.over_at = None; a.unspring(); }); after(h as HWND, true); }
/// While files are held, Windows' own loop swallows the wheel. This hears it, only on Kaidō's own thread and only for that long.
unsafe extern "system" fn wheel_heard(code: i32, w: WPARAM, l: LPARAM) -> LRESULT { unsafe {
    if code >= 0 && w == PM_REMOVE as usize { let m = &*(l as *const MSG); if m.message == WM_MOUSEWHEEL { let n = (m.wParam >> 16) as u16 as i16 as i32; if with(|a| a.held_wheel(if n.abs() >= 120 { n / 40 } else { n.signum() }).then(|| SELF.load(std::sync::atomic::Ordering::Relaxed))) .flatten().is_some_and(|h| { after(h as HWND, true); true }) {} } }
    CallNextHookEx(null_mut(), code, w, l)
} }
/// A menu may go as far as the screen it was opened on.
fn roomy(h: HWND, a: &mut App) { a.desk = a.menu.as_ref().and_then(|m| cards::room(h, m.x, m.y)); }
/// Its cards, as they were drawn just now, in windows of their own.
fn menus(h: HWND) { let v = with(|a| if a.desk.is_some() { a.menu.as_ref().map_or(vec![], |m| m.cards.iter().map(|c| c.at).collect()) } else { vec![] }).unwrap_or_default(); cards::show(h, &v, card); }
fn card(i: usize, dc: HDC) { with(|a| if let Some(s) = a.sheets.get(i) { unsafe { BitBlt(dc, 0, 0, s.w, s.h, s.dc, 0, 0, SRCCOPY); } }); }
/// What the window has to do for the app: draw, copy, name itself.
fn after(h: HWND, draw: bool) { unsafe {
    if with(|a| a.menu.is_none()) == Some(true) { cards::show(h, &[], card); }
    let Some((copy, files, clear, title, here)) = with(|a| { let t = std::mem::take(&mut a.title); (a.copy.take(), a.files.take(), std::mem::take(&mut a.unclip), t.then(|| format!("{} - Kaidō", app::last(&a.path))), (t && a.placed).then(|| a.path.clone())) }) else { return };
    if let Some(p) = here { if IsWindowVisible(h) != 0 || !catch::is_on() { known::at(h as isize, CHOSEN, &p); } }
    if let Some(on) = with(|a| a.placed) { catch::turn(h, on && place::HERE); }
    if let Some(Some((top, p, hidden))) = with(|a| a.give.take()) { give(h, top, p, hidden); }
    if let Some(t) = title { with(|a| a.keep_open()); SetWindowTextW(h, safe::wide(&t).as_ptr()); }
    if with(|a| std::mem::take(&mut a.colour)) == Some(true) { if let Some(c) = own_colour(h) { with(|a| a.act(app::Act::Accent(Some(c)), app::Mods::default())); } }
    if with(|a| std::mem::take(&mut a.dressed)) == Some(true) { let s = scale(h); with(|a| if a.cv.scale != s { a.cv.set_scale(s); }); dress(h); setup::follow(); }
    if let Some(Some(n)) = with(|a| a.win.take()) { PostMessageW(h, WM_SYSCOMMAND, match n { 0 => SC_MINIMIZE, 1 if IsZoomed(h) != 0 => SC_RESTORE, 1 => SC_MAXIMIZE, _ => SC_CLOSE } as WPARAM, 0); }
    if let Some(Some(on)) = with(|a| a.save_key.take()) { let ok = saveas::turn(h, on); bar(); with(|a| if !ok { a.say(fill!("Another program uses {key} already.", key = words::keys(saveas::KEY)), app::Tone::Bad) } else if on { a.say(fill!("{key} works while Kaidō is open.", key = words::keys(saveas::KEY)), app::Tone::Good) } else { a.say(tr("The key is free again."), app::Tone::Plain) }); }
    if let Some((v, c)) = files { if !clip::put(h, &v, c) { problems::note(problem_list::Problem::Clipboard, problems::Detail::None); } } else if clear { clip::clear(h); }
    if with(|a| std::mem::take(&mut a.wants_text)) == Some(true) { let t = get_text(h).unwrap_or_default(); if with(|a| a.compare(&t)).is_some() { InvalidateRect(h, null(), 0); } }
    if let Some(s) = copy { let ok = put_text(h, &s); with(|a| a.copied(ok)); }
    if with(|a| a.closing) == Some(true) { PostMessageW(h, CLOSE, 0, 0); }
    if draw { InvalidateRect(h, null(), 0); }
} }
unsafe fn put_text(h: HWND, s: &str) -> bool { unsafe {
    let w = safe::wide(&s.replace('\n', "\r\n"));
    if OpenClipboard(h) == 0 { return false; }
    EmptyClipboard();
    let g = GlobalAlloc(GMEM_MOVEABLE, w.len() * 2); let mut ok = false;
    if !g.is_null() { let p = GlobalLock(g) as *mut u16; if !p.is_null() { std::ptr::copy_nonoverlapping(w.as_ptr(), p, w.len()); GlobalUnlock(g); ok = !SetClipboardData(13, g).is_null(); } }
    CloseClipboard(); ok
} }
unsafe fn get_text(h: HWND) -> Option<String> { unsafe {
    if OpenClipboard(h) == 0 { return None; }
    let g = GetClipboardData(13); let mut r = None;
    if !g.is_null() { let p = GlobalLock(g) as *const u16; if !p.is_null() { let most = GlobalSize(g) / 2; let mut n = 0; while n < most && n < 4000 && *p.add(n) != 0 { n += 1; } r = Some(String::from_utf16_lossy(std::slice::from_raw_parts(p, n))); GlobalUnlock(g); } }
    CloseClipboard(); r
} }

unsafe extern "system" fn proc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT { unsafe {
    if catch::heard(h, m, w, l) { return 0; }
    let (x, y) = ((l & 0xffff) as i16 as i32, (l >> 16 & 0xffff) as i16 as i32);
    match m {
        WM_PAINT => {
            let mut p = std::mem::zeroed(); let dc = BeginPaint(h, &mut p); let mut r = std::mem::zeroed(); GetClientRect(h, &mut r);
            if r.right > 0 && r.bottom > 0 { with(|a| { roomy(h, a); a.draw(r.right, r.bottom); if theme::glass() { a.cv.for_windows(); } BitBlt(dc, 0, 0, r.right, r.bottom, a.cv.dc, 0, 0, SRCCOPY); }); }
            EndPaint(h, &p); menus(h); place::shown(); access::drawn(|| with(|a| a.describe())); return 0;
        }
        // Another program opened a folder. It is only looked at, whoever sent it.
        WM_COPYDATA => { let c = &*(l as *const COPYDATASTRUCT); if c.dwData != FOLDER || c.cbData > 65534 || c.cbData % 2 != 0 { return 0; } let p = if c.cbData == 0 { String::new() } else { String::from_utf16_lossy(&(0..c.cbData as usize / 2).map(|i| (c.lpData as *const u16).add(i).read_unaligned()).collect::<Vec<_>>()) }; known::expect(&p); let ok = with(|a| { a.sent(&p); a.title = true; }).is_some(); if ok { catch::show(h); } after(h, true); return ok as LRESULT; }
        // Explorer opened a window. What it shows, Kaidō shows.
        catch::CAUGHT => { for (n, g) in catch::got() { let ok = match g { /* Kaidō was away too long: by now somebody sees that window and uses it. */ catch::Got::Folder(_, t) if t.elapsed() > veil::UNTAKEN => false, catch::Got::Folder(p, _) => { let ok = with(|a| { a.sent(&p); a.title = true; }).is_some(); if ok { catch::insist(h); } ok } catch::Got::Chosen(v) => with(|a| a.pointed(&v)).is_some() }; catch::did(n, ok); } after(h, true); return 1; }
        catch::SIGN => { if catch::clicked(h, l) { PostMessageW(h, WM_CLOSE, 0, 0); } else if IsWindowVisible(h) != 0 { with(|a| a.title = true); after(h, true); } return 0; }
        rise::STEP => { rise::step(h, w == 1, l as u32); return 0; }
        WM_TIMER if w == ROLLS => { let (rolls, menu) = with(|a| (a.lasso_rolls() | a.lift_rolls() | a.held_rolls(), a.menu_settles())).unwrap_or_default(); if rolls || menu == Some(true) { InvalidateRect(h, null(), 0); } if !rolls && menu.is_none() { ROLLING.store(false, std::sync::atomic::Ordering::Relaxed); KillTimer(h, ROLLS); } return 0; }
        WM_TIMER if w == catch::TO_FRONT => { catch::front(h); return 0; }
        // Its own button, Alt + F4, or the taskbar. (WM_CLOSE alone, from a newer Kaidō or its setup, really ends it.)
        WM_SYSCOMMAND if w & 0xfff0 == SC_CLOSE as usize && put_away(h) => return 0,
        // Looked at when somebody comes back to Kaidō, not each time another program copies something.
        WM_CLIPBOARDUPDATE => { if !clip::ours() { FRESH.store(true, Relaxed); if GetForegroundWindow() == h { clipboard(h); after(h, true); } } return 0; }
        WM_CLOSE if with(|a| a.may_close()) == Some(false) => { after(h, true); return 0; }
        CLOSE => { DestroyWindow(h); return 0; }
        WM_ERASEBKGND => return 1,
        // The whole window but its frame at the sides and below is ours. Filling the screen it stands over the edge by that frame.
        WM_NCCALCSIZE if w != 0 => { let r = &mut *(l as *mut RECT); let top = r.top; let v = DefWindowProcW(h, m, w, l); let d = GetDpiForWindow(h).max(96); r.top = top + if IsZoomed(h) != 0 { GetSystemMetricsForDpi(SM_CYSIZEFRAME, d) + GetSystemMetricsForDpi(SM_CXPADDEDBORDER, d) } else { 0 }; return v; }
        WM_NCHITTEST => { let v = DefWindowProcW(h, m, w, l); return if v == HTCLIENT as LRESULT { part(h, x, y).map_or(v, |p| p as LRESULT) } else { v }; }
        // Windows would make it solid while another window is in front.
        WM_NCACTIVATE if theme::glass() => return DefWindowProcW(h, m, 1, -1),
        WM_NCLBUTTONDOWN | WM_NCLBUTTONDBLCLK if trio(w).is_some() => { DOWN.store(trio(w).unwrap(), Relaxed); return 0; }
        WM_NCLBUTTONUP if trio(w).is_some() => { let n = trio(w).unwrap(); if DOWN.swap(9, Relaxed) == n { with(|a| a.win = Some(n)); after(h, true); } return 0; }
        WM_NCLBUTTONDOWN | WM_NCRBUTTONDOWN => { with(|a| a.menu = None); after(h, true); }
        WM_NCMOUSEMOVE => { TrackMouseEvent(&mut TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE | TME_NONCLIENT, hwndTrack: h, dwHoverTime: 0 }); let mut p = POINT { x, y }; ScreenToClient(h, &mut p); if with(|a| a.moved(p.x, p.y)).unwrap_or(false) { InvalidateRect(h, null(), 0); } }
        WM_NCMOUSELEAVE => { DOWN.store(9, Relaxed); let (x, y) = still_on(h); if with(|a| a.moved(x, y)).unwrap_or(false) { InvalidateRect(h, null(), 0); } return 0; }
        // Windows' switch for transparency, for example.
        WM_SETTINGCHANGE => { if may_shine(h) { dress(h); InvalidateRect(h, null(), 0); } else { dress(h); } }
        WM_SIZE => { with(|a| { a.whole = w == SIZE_MAXIMIZED as usize; if w == SIZE_MINIMIZED as usize { a.heed.rest(); a.left.rest(); } }); InvalidateRect(h, null(), 0); return 0; }
        WM_GETMINMAXINFO => { let s = scale(h); (*(l as *mut MINMAXINFO)).ptMinTrackSize = POINT { x: (640.0 * s) as i32, y: (420.0 * s) as i32 }; return 0; }
        WM_WINDOWPOSCHANGING => { let p = &*(l as *const WINDOWPOS); if p.flags & SWP_NOMOVE == 0 { rise::moving(p.x, p.y); } }
        WM_DPICHANGED => { with(|a| a.cv.set_scale((w & 0xffff) as f32 / 96.0 * like::scale())); let r = &*(l as *const RECT); SetWindowPos(h, null_mut(), r.left, r.top, r.right - r.left, r.bottom - r.top, SWP_NOZORDER | SWP_NOACTIVATE); if mark::wear(h) { catch::same_sign(h); } return 0; }
        OPENERS => { with(|a| a.logos.again()); after(h, true); return 0; }
        CHOSEN => { let v = known::chosen(); if v.is_empty() { return 0; } with(|a| a.told_these(&v)); /* The folder can have been open already, behind the other program. */ if GetForegroundWindow() != h { if catch::is_on() { catch::insist(h); } else { catch::show(h); } } after(h, true); return 0; }
        NEWS => { let d = with(|a| a.news()).unwrap_or(false); after(h, d); return 0; }
        WM_TIMER => { catch::kept(h); static AWAY: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0); if IsWindowVisible(h) != 0 { AWAY.store(0, Relaxed); } else if AWAY.fetch_add(1, Relaxed) == 60 { with(|a| a.lighten()); } if with(|a| a.alive()).unwrap_or(false) { InvalidateRect(h, null(), 0); } return 0; }
        // Somebody may have changed something in the meantime.
        WM_SHOWWINDOW if w == 0 => { with(|a| { a.heed.rest(); a.left.rest(); }); }
        WM_ACTIVATE => { /* A menu goes when another program is in front, as everywhere. */ if w & 0xffff == 0 && with(|a| a.menu.take().is_some()) == Some(true) { after(h, true); } if w & 0xffff != 0 { clipboard(h); if setup::pinned_anew() { setup::follow(); } with(|a| { a.left.now(); if a.page == Page::Folder { a.again(); } }); } return 0; }
        WM_SETCURSOR if l & 0xffff == HTCLIENT as LPARAM => { let mut p = POINT { x: 0, y: 0 }; GetCursorPos(&mut p); ScreenToClient(h, &mut p); if with(|a| a.on_edge(p.x, p.y)) == Some(true) { SetCursor(LoadCursorW(null_mut(), IDC_SIZEWE)); return 1; } if with(|a| a.on_text(p.x, p.y)) == Some(true) { SetCursor(LoadCursorW(null_mut(), IDC_IBEAM)); return 1; } }
        WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => { SetCapture(h); with(|a| a.press(x, y, mods(), m == WM_LBUTTONDBLCLK)); after(h, true); return 0; }
        WM_LBUTTONUP => { with(|a| a.release()); ReleaseCapture(); after(h, true); return 0; }
        WM_CAPTURECHANGED => { with(|a| { a.drag = None; a.grip = None; a.lasso = None; a.lift = None; a.pair.pulled = false; a.pulls = None; a.heading = None; a.taken = None; }); return 0; }
        WM_HOTKEY if catch::KEYS.contains(&(w as i32)) => { SetForegroundWindow(h); return 0; }
        WM_HOTKEY => { with(|a| { let p = a.tab_path(a.tab).to_string(); a.work.save_as(p, 0); }); return 0; }
        WM_GETOBJECT => if let Some(r) = access::ask(h, w, l) { InvalidateRect(h, null(), 0); return r; },
        access::WM_ACCESS => {
            if w != access::LOOK { with(|a| a.told_to(w, l as u64)); after(h, true); }
            let mut r = std::mem::zeroed(); GetClientRect(h, &mut r); access::looked(if r.right > 0 && r.bottom > 0 { with(|a| { roomy(h, a); a.draw(r.right, r.bottom); a.describe() }) } else { None }); return 0;
        }
        // A drive came or went, a stick for example.
        WM_DEVICECHANGE => { if matches!(w, 0x7 | 0x8000 | 0x8004) { with(|a| { a.work.drives(); /* another one may have the letter now */ if matches!(w, 0x8000 | 0x8004) { a.again(); } if !a.work.courier.busy() { a.work.courier.look(); } }); } return 1; }
        WM_SETFOCUS => { access::front(); return 0; }
        // The menu key, or Shift + F10. A click with the right button has its own way.
        WM_CONTEXTMENU if l as i32 == -1 => { with(|a| a.menu_key()); after(h, true); return 0; }
        WM_MBUTTONUP => { with(|a| a.middle(x, y)); after(h, true); return 0; }
        // What other programs say takes a moment, so it is asked for as early as can be.
        WM_RBUTTONDOWN => { with(|a| a.menu_soon()); return 0; }
        WM_RBUTTONUP => { with(|a| a.context(x, y)); after(h, true); return 0; }
        WM_XBUTTONDOWN => { with(|a| a.act(if w >> 16 & 1 != 0 { app::Act::Before } else { app::Act::After }, Mods::default())); after(h, true); return 1; }
        WM_MOUSEMOVE => { let mut p = POINT { x: 0, y: 0 }; GetCursorPos(&mut p); /* A card hands its moves on, and says itself when the mouse leaves it. */ if !cards::is(WindowFromPoint(p)) { TrackMouseEvent(&mut TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: h, dwHoverTime: 0 }); } if with(|a| a.moved(x, y)).unwrap_or(false) { InvalidateRect(h, null(), 0); } if with(|a| a.lasso.is_some() || a.menu.is_some() || a.lifting()) == Some(true) && !ROLLING.swap(true, std::sync::atomic::Ordering::Relaxed) { SetTimer(h, ROLLS, 30, None); } if let Some(Some((v, link))) = with(|a| a.pull_out.take()) { ReleaseCapture(); let look = with(|a| a.shade().map(|s| (s, a.cv.px(app::carry::GRIP)))).flatten(); let ear = SetWindowsHookExW(WH_GETMESSAGE, Some(wheel_heard), null_mut(), windows_sys::Win32::System::Threading::GetCurrentThreadId()); drag::out(&v, link, look); if !ear.is_null() { UnhookWindowsHookEx(ear); } with(|a| a.pulled()); after(h, true); } return 0; }
        WM_MOUSELEAVE => { let (x, y) = still_on(h); if with(|a| a.moved(x, y)).unwrap_or(false) { InvalidateRect(h, null(), 0); } return 0; } // the mouse left
        WM_MOUSEWHEEL => { let n = (w >> 16) as u16 as i16 as i32; let zoom = w & 8 != 0; with(|a| { if a.question.is_none() { if zoom && a.props.is_none() { return a.zoom(n > 0); } a.wheel(if n.abs() >= 120 { n / 40 } else { n.signum() }); } }); after(h, true); return 0; }
        WM_KEYDOWN | WM_SYSKEYDOWN => {
            let md = mods();
            if md.ctrl && w as u16 == VK_V { if with(|a| a.can_paste()).unwrap_or(false) { with(|a| a.act(app::Act::Paste, Mods::default())); after(h, true); return 0; } if let Some(t) = get_text(h) { with(|a| a.paste(&t)); after(h, true); } return 0; }
            let k = match w as u16 { VK_UP => Key::Up, VK_DOWN => Key::Down, VK_PRIOR => Key::PageUp, VK_NEXT => Key::PageDown, VK_HOME => Key::Home, VK_END => Key::End, VK_RETURN => Key::Enter, VK_BACK => Key::Back, VK_ESCAPE => Key::Escape, VK_DELETE => Key::Delete, VK_TAB => Key::Tab, VK_LEFT => Key::Left, VK_RIGHT => Key::Right, VK_F5 => Key::F5, VK_F6 => Key::F6, VK_F9 => Key::F9, VK_F2 => Key::F2, c @ (0x41..=0x5a | 0x31..=0x38) if md.ctrl && !md.alt => Key::Letter(c as u8 as char), 0x44 if md.alt && !md.ctrl => Key::Letter('D'), 0x50 if md.alt && !md.ctrl => Key::Letter('P'), _ => return DefWindowProcW(h, m, w, l) };
            // Alt + F4 and the like stay with Windows.
            if m == WM_SYSKEYDOWN && !matches!(k, Key::Up | Key::Left | Key::Right | Key::Enter | Key::Letter('D' | 'P')) { return DefWindowProcW(h, m, w, l); }
            // A key held down never deletes twice.
            if k == Key::Delete && l >> 30 & 1 == 1 { return 0; }
            with(|a| a.key(k, md)); after(h, true); return 0;
        }
        WM_SYSCHAR if matches!(w, 13 | 0x44 | 0x64 | 0x50 | 0x70) => return 0, // Windows would beep at Alt + Enter, Alt + D and Alt + P
        // This click only brings the window to the front, and that is all it means for a name.
        WM_MOUSEACTIVATE => { with(|a| a.tapped.woken = Some(std::time::Instant::now())); }
        WM_CHAR => { let md = mods(); if !(md.ctrl ^ md.alt) { with(|a| a.letter(w as u16)); after(h, true); } return 0; }
        WM_ENDSESSION if w != 0 => { with(|a| { a.leaves(); a.work.end() }); app::side::written(); ear::end(); problems::finish(); place::ended(); return 0; }
        WM_DESTROY => { catch::end(h); access::close(h); drag::close(h as isize); PostQuitMessage(0); return 0; }
        _ => {}
    }
    DefWindowProcW(h, m, w, l)
} }

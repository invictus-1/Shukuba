//! A key that puts Kaidō's folder into the "Save as" or "Open" window of another program. From outside, by filling in the
//! address line, the way a person would. Nothing of ours gets into the other program. Off until somebody switches it on.
use crate::{bin, safe::wide};
use std::{sync::atomic::{AtomicBool, Ordering::*}, time::{Duration, Instant}};
use windows_sys::Win32::{Foundation::*, UI::{Input::KeyboardAndMouse::*, WindowsAndMessaging::*}};

pub const KEY: &str = "Ctrl + Alt + K";
static ON: AtomicBool = AtomicBool::new(false);
static BUSY: AtomicBool = AtomicBool::new(false);
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum How { Done, /** No such window is in front. */ None, /** It didn't take it. */ Stayed }

fn file() -> std::path::PathBuf { bin::home().join("save key.txt") }
pub fn is_on() -> bool { ON.load(Relaxed) }
/// Another program may have this key already. Then it stays off.
pub fn turn(h: HWND, on: bool) -> bool { unsafe {
    if on == is_on() { return true; } if on { if RegisterHotKey(h, 1, MOD_CONTROL | MOD_ALT | MOD_NOREPEAT, b'K' as u32) == 0 { return false; } let _ = std::fs::write(file(), "on"); } else { UnregisterHotKey(h, 1); let _ = std::fs::write(file(), "off"); } ON.store(on, Relaxed); true
} }
pub fn load(h: HWND) { if std::fs::read_to_string(file()).is_ok_and(|s| s.trim() == "on") { turn(h, true); } }

unsafe extern "system" fn gather(h: HWND, l: LPARAM) -> i32 { unsafe { (*(l as *mut Vec<isize>)).push(h as isize); 1 } }
fn class(h: HWND) -> String { let mut b = [0u16; 64]; let n = unsafe { GetClassNameW(h, b.as_mut_ptr(), 64) }; String::from_utf16_lossy(&b[..n.max(0) as usize]) }
/// Such windows look like many other questions at first. Asks nothing of the other program.
pub fn dialog(h: HWND) -> bool { class(h) == "#32770" }
pub fn is_one(h: HWND) -> bool { parts(h).is_some() }
/// Another program may hang. It gets half a second.
fn read(h: HWND) -> Option<String> { unsafe { let mut b = vec![0u16; 4096]; let mut r = 0; (SendMessageTimeoutW(h, WM_GETTEXT, b.len(), b.as_mut_ptr() as isize, SMTO_ABORTIFHUNG, 500, &mut r) != 0).then(|| String::from_utf16_lossy(&b[..r.min(b.len())])) } }
fn write(h: HWND, s: &str) -> bool { unsafe { let w = wide(s); let mut r = 0; SendMessageTimeoutW(h, WM_SETTEXT, 0, w.as_ptr() as isize, SMTO_ABORTIFHUNG, 500, &mut r) != 0 && r != 0 } }
/// The line for the name and every line that shows where the window is, if this is Windows' own window for files.
fn parts(top: HWND) -> Option<(HWND, Vec<isize>)> { unsafe {
    if top.is_null() || class(top) != "#32770" { return None; } let mut v: Vec<isize> = vec![]; EnumChildWindows(top, Some(gather), &mut v as *mut _ as isize);
    // The list of files, a button that agrees, and the line itself: 1001 when saving, 1148 when opening.
    let is = |h: isize, c: &str| class(h as HWND) == c; if !v.iter().any(|h| is(*h, "SHELLDLL_DefView") || is(*h, "DUIViewWndClassName")) || GetDlgItem(top, IDOK).is_null() { return None; }
    let name = v.iter().copied().find(|h| is(*h, "Edit") && IsWindowVisible(*h as HWND) != 0 && { let (a, b) = (GetDlgCtrlID(*h as HWND), GetDlgCtrlID(GetParent(*h as HWND))); a == 1001 || a == 1148 || b == 1148 })?;
    Some((name as HWND, v.into_iter().filter(|h| is(*h, "ToolbarWindow32")).collect()))
} }
fn place(v: &[isize]) -> String { v.iter().filter_map(|h| read(*h as HWND)).filter(|s| s.contains(':')).collect::<Vec<_>>().join("\n") }
/// Where the keyboard is in that window.
fn focus(top: HWND) -> HWND { unsafe { let mut g: GUITHREADINFO = std::mem::zeroed(); g.cbSize = size_of::<GUITHREADINFO>() as u32; GetGUIThreadInfo(GetWindowThreadProcessId(top, std::ptr::null_mut()), &mut g); g.hwndFocus } }
/// The address line, once it can be written in. Never the line for the name.
fn address(top: HWND, name: HWND) -> Option<HWND> { let e = focus(top); if e.is_null() || e == name || class(e) != "Edit" { return None; } let mut p = e; for _ in 0..8 { p = unsafe { GetParent(p) }; if p.is_null() || p == top { return None; } if class(p) == "Address Band Root" { return Some(e); } } None }
fn wait(ms: u64, mut f: impl FnMut() -> bool) -> bool { let t = Instant::now(); loop { if f() { return true; } if t.elapsed() > Duration::from_millis(ms) { return false; } std::thread::sleep(Duration::from_millis(10)); } }
/// Puts the folder there. Goes through the address line at the top: Enter in it only changes the folder. The line for the name
/// isn't touched. (Written into that one, a "Save as" window doesn't notice it, and agreeing saves in the old folder.)
/// Takes up to four seconds, so never on the window's own thread.
pub fn put(top: HWND, folder: &str) -> How { unsafe {
    let Some((name, bars)) = parts(top) else { return How::None }; if !std::path::Path::new(folder).is_dir() { return How::Stayed; }
    let before = place(&bars); let there = |s: &str| s.lines().any(|l| l.trim_end_matches('\\').to_lowercase().ends_with(&folder.trim_end_matches('\\').to_lowercase())); if there(&before) { return How::Done; }
    // Our own key is still held down. Ctrl + L with Alt would be something else.
    let up = |k: u16| GetAsyncKeyState(k as i32) >= 0; if !wait(1500, || [VK_CONTROL, VK_MENU, VK_SHIFT, VK_LWIN, VK_RWIN].iter().all(|k| up(*k))) || !wait(800, || GetForegroundWindow() == top) { return How::Stayed; }
    let key = |k: u16, f| INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: k, wScan: 0, dwFlags: f, time: 0, dwExtraInfo: 0 } } }; let l = b'L' as u16;
    let v = [key(VK_CONTROL, 0), key(l, 0), key(l, KEYEVENTF_KEYUP), key(VK_CONTROL, KEYEVENTF_KEYUP)]; SendInput(4, v.as_ptr(), size_of::<INPUT>() as i32);
    let mut line = None; wait(1000, || { line = address(top, name); line.is_some() }); let Some(line) = line else { return How::Stayed };
    let ok = write(line, folder) && read(line).as_deref() == Some(folder); PostMessageW(line, WM_KEYDOWN, if ok { VK_RETURN } else { VK_ESCAPE } as usize, 1); PostMessageW(line, WM_KEYUP, if ok { VK_RETURN } else { VK_ESCAPE } as usize, 0xC000_0001u32 as isize);
    // Windows shows only the name of its own folders there, “Downloads”.
    let went = ok && wait(2500, || { let p = place(&bars_of(top)); there(&p) || !p.is_empty() && p != before }); if IsWindow(name) != 0 { PostMessageW(top, WM_NEXTDLGCTL, name as usize, 1); }
    if went { How::Done } else { How::Stayed }
} }
fn bars_of(top: HWND) -> Vec<isize> { parts(top).map_or(vec![], |p| p.1) }
/// The key was pressed. One at a time: false, if another one is still on its way.
pub fn go(folder: String, top: isize, tell: impl FnOnce(How) + Send + 'static) -> bool { let top = if top == 0 { unsafe { GetForegroundWindow() as isize } } else { top }; if folder.is_empty() || BUSY.swap(true, AcqRel) { return false; } std::thread::spawn(move || { let r = put(top as HWND, &folder); BUSY.store(false, Release); tell(r); }); true }

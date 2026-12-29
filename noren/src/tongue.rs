//! Which language is typed in just now, and with Japanese, Chinese and Korean whether letters come out as they are or as that language. As it is in the window
//! that has the keyboard. Nobody tells others about it, so it is asked for, by a thread of its own: a program that hangs holds up nobody.
use crate::signs;
use std::{sync::{atomic::{AtomicIsize, Ordering::*}, Mutex}, time::Duration};
use windows_sys::Win32::{Foundation::*, Globalization::*, System::Threading::GetCurrentProcessId, UI::{Input::{Ime::ImmGetDefaultIMEWnd, KeyboardAndMouse::{GetKeyboardLayout, GetKeyboardLayoutList}}, WindowsAndMessaging::*}};

/// `word` is empty when there is only one language: then there is nothing to say. `way`: A or あ, if the window told.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Tongue { /** Its number; 0 if there is only one. */ lang: u16, pub word: String, pub name: String, pub way: Option<&'static str> }
static IS: Mutex<Option<Tongue>> = Mutex::new(None); static AT: AtomicIsize = AtomicIsize::new(0);
pub fn now() -> Tongue { IS.lock().unwrap_or_else(|e| e.into_inner()).clone().unwrap_or_default() }

/// Whether letters turn into signs of that language, by its number.
fn turns(lang: u16) -> bool { matches!(lang & 0x3ff, 0x04 | 0x11 | 0x12) }
fn way(lang: u16, open: bool, how: u32) -> Option<&'static str> { Some(match lang & 0x3ff { 0x11 if !open || how & 1 == 0 => "A", 0x11 if how & 2 != 0 => if how & 8 != 0 { "ア" } else { "ｱ" }, 0x11 => "あ", 0x12 => if open && how & 1 != 0 { "가" } else { "A" }, 0x04 => if open && how & 1 != 0 { "中" } else { "英" }, _ => return None }) }
fn said(lang: u16, what: u32) -> String { let mut b = [0u16; 100]; let n = unsafe { GetLocaleInfoW(lang as u32, what, b.as_mut_ptr(), 100) }; String::from_utf16_lossy(&b[..(n - 1).max(0) as usize]) }
/// As Windows writes it: ENG, DEU, 日本語.
fn word(lang: u16) -> String { match lang & 0x3ff { 0x04 => "中文".into(), 0x11 => "日本語".into(), 0x12 => "한국어".into(), _ => said(lang, LOCALE_SISO639LANGNAME2).to_uppercase() } }
const ASK: u32 = WM_IME_CONTROL; const HOW: usize = 1; const SET_HOW: usize = 2; const OPEN: usize = 5; const SET_OPEN: usize = 6;
unsafe fn ask(h: HWND, w: usize, l: isize) -> Option<usize> { unsafe { let i = ImmGetDefaultIMEWnd(h); if i.is_null() { return None; } let mut r = 0; (SendMessageTimeoutW(i, ASK, w, l, SMTO_ABORTIFHUNG | SMTO_BLOCK, 150, &mut r) != 0).then_some(r) } }
/// The window with the keyboard. None: nobody has it just now, or it is one of ours; then the last one still counts.
unsafe fn front() -> Option<HWND> { unsafe { let mut g: GUITHREADINFO = std::mem::zeroed(); g.cbSize = size_of::<GUITHREADINFO>() as u32; if GetGUIThreadInfo(0, &mut g) == 0 { return None; } let h = if g.hwndFocus.is_null() { g.hwndActive } else { g.hwndFocus }; let mut p = 0; (!h.is_null() && GetWindowThreadProcessId(h, &mut p) != 0 && p != GetCurrentProcessId()).then_some(h) } }
fn look() -> Option<Tongue> { unsafe {
    if GetKeyboardLayoutList(0, std::ptr::null_mut()) < 2 { return Some(Tongue::default()); } let Some(h) = front() else {
        // Right after signing in nobody has the keyboard yet: then what new windows begin with.
        if now().lang != 0 { return None; } let mut d = 0usize; if SystemParametersInfoW(SPI_GETDEFAULTINPUTLANG, 0, &mut d as *mut _ as _, 0) == 0 || d as u16 == 0 { return None; } let l = d as u16; return Some(Tongue { lang: l, word: word(l), name: said(l, LOCALE_SLOCALIZEDDISPLAYNAME), way: None });
    }; AT.store(h as isize, SeqCst); let l = GetKeyboardLayout(GetWindowThreadProcessId(h, std::ptr::null_mut())) as usize as u16; if l == 0 { return None; } 
    Some(Tongue { lang: l, word: word(l), name: said(l, LOCALE_SLOCALIZEDDISPLAYNAME), way: if turns(l) { ask(h, OPEN, 0).and_then(|o| way(l, o != 0, if o != 0 { ask(h, HOW, 0)? as u32 } else { 0 })) } else { None } })
} }
static WOKEN: (Mutex<bool>, std::sync::Condvar) = (Mutex::new(false), std::sync::Condvar::new());
/// Something may be different now: it is looked at once, without waiting.
pub fn stir() { *WOKEN.0.lock().unwrap_or_else(|e| e.into_inner()) = true; WOKEN.1.notify_one(); }
pub fn begin() { std::thread::spawn(|| { loop {
    let new = look(); if let Some(n) = new { let mut i = IS.lock().unwrap_or_else(|e| e.into_inner()); if i.as_ref() != Some(&n) { crate::log("tongue", &[n.lang as i64, n.way.and_then(|w| w.chars().next()).map_or(0, |c| c as i64)]); *i = Some(n); drop(i); signs::news(); } }
    // One language: somebody may add another one day. Otherwise as often as an eye needs it.
    // Windows says when the language or the window in front changes (`stir`). Only between A and あ does nobody say anything.
    let l = now().lang; let g = WOKEN.0.lock().unwrap_or_else(|e| e.into_inner()); let (mut g, _) = WOKEN.1.wait_timeout_while(g, Duration::from_millis(if l == 0 { 3000 } else if turns(l) { 120 } else { 1000 }), |w| !*w).unwrap_or_else(|e| e.into_inner()); *g = false;
} }); }
/// From A to あ and back, in the window with the keyboard.
pub fn turn() { std::thread::spawn(|| unsafe { let h = AT.load(SeqCst) as HWND; if h.is_null() { return; } let on = ask(h, OPEN, 0).unwrap_or(0) != 0; let how = ask(h, HOW, 0).unwrap_or(0); if on && how & 1 != 0 { ask(h, SET_OPEN, 0); } else { ask(h, SET_OPEN, 1); if ask(h, HOW, 0).unwrap_or(0) & 1 == 0 { ask(h, SET_HOW, (how | 1 | 8) as isize); } } }); }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn what_typing_gives() {
        for (l, open, how, w) in [(0x411, false, 0x19, "A"), (0x411, true, 0x19, "あ"), (0x411, true, 0x10, "A"), (0x411, true, 0x1b, "ア"), (0x411, true, 0x13, "ｱ"), (0x412, true, 1, "가"), (0x412, false, 1, "A"), (0x804, true, 1, "中"), (0x804, true, 0, "英")] { assert_eq!(way(l, open, how), Some(w), "{l:x} {open} {how:x}"); } assert_eq!(way(0x409, true, 1), None);
        assert_eq!(word(0x411), "日本語"); assert_eq!(word(0x409), "ENG"); assert!(!said(0x411, LOCALE_SLOCALIZEDDISPLAYNAME).is_empty());
    }
}

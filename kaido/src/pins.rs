//! "Pin to Start" and "Pin to taskbar" for a program: Noren does both, if it runs. Kaidō only asks its menu window, with the whole path in a WM_COPYDATA, and is told how it is
//! afterwards. Nothing is started or written for that, and without Noren the menu simply has no such lines. The numbers are the same in `noren/src/main.rs` and never change.
use crate::{app::menu::{line, Deed, Line}, path, words::tr};

const ASKS: usize = 0x4e80;
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Place { Start, Bar }
impl Place { fn bit(self) -> u32 { if self == Place::Start { 2 } else { 8 } } fn number(self, on: bool) -> usize { ASKS + match (self, on) { (Place::Start, true) => 1, (Place::Start, false) => 2, (Place::Bar, true) => 3, (Place::Bar, false) => 4 } } }

/// Noren's answer. None: it isn't there, can't just now, or doesn't know the question yet.
#[cfg(not(test))]
fn ask(what: usize, p: &str, ms: u32) -> Option<u32> { unsafe {
    use windows_sys::Win32::{System::DataExchange::COPYDATASTRUCT, UI::WindowsAndMessaging::*};
    // Its window is named after the folder it keeps its things in, so a test never meets the Noren somebody uses.
    let home = match std::env::var_os("NOREN_HOME") { Some(h) => std::path::PathBuf::from(h), None if std::env::var_os("KAIDO_HOME").is_some() => return None, None => std::path::PathBuf::from(std::env::var_os("LOCALAPPDATA")?).join("Noren") };
    let h = FindWindowW(crate::safe::wide(&class(&home.to_string_lossy())).as_ptr(), std::ptr::null()); if h.is_null() { return None; }
    let v: Vec<u16> = p.encode_utf16().collect(); if v.len() > 4096 { return None; } let c = COPYDATASTRUCT { dwData: what, cbData: v.len() as u32 * 2, lpData: v.as_ptr() as _ }; let mut r = 0;
    (SendMessageTimeoutW(h, WM_COPYDATA, 0, &c as *const _ as isize, SMTO_ABORTIFHUNG | SMTO_BLOCK, ms, &mut r) != 0 && r & 1 != 0).then_some(r as u32)
} }
fn class(home: &str) -> String { let m = home.bytes().fold(0xcbf29ce484222325u64, |h, b| (h ^ b.to_ascii_lowercase() as u64).wrapping_mul(0x100000001b3)); format!("Noren-{m:x}") }

/// What can be pinned: a program, a script, or a shortcut.
pub fn fits(end: &str) -> bool { matches!(end, "exe" | "bat" | "cmd" | "lnk") }
/// How it is now, for the menu that is about to open. One that kept it waiting isn't asked again for a while, so that no menu is slow twice.
pub fn now(p: &str) -> Option<u32> {
    use std::{sync::Mutex, time::{Duration, Instant}}; static LATE: Mutex<Option<Instant>> = Mutex::new(None); if LATE.lock().unwrap().is_some_and(|t| t.elapsed() < Duration::from_secs(20)) { return None; }
    let t = Instant::now(); let r = ask(ASKS, p, 300); if r.is_none() && t.elapsed() > Duration::from_millis(200) { *LATE.lock().unwrap() = Some(Instant::now()); } r
}
/// Its lines. Windows' own for the same thing then stay away, by the names they have inside Windows.
pub fn lines(r: u32, ours: &mut Vec<String>) -> Vec<Line> {
    let mut v = vec![]; let mut add = |w: Place, pin: &'static str, unpin: &'static str| { let on = r & w.bit() != 0; v.push(line(if on { unpin } else { pin }, crate::app::Act::Deed(Deed::Pin(w, !on)), "", path::PIN)); };
    add(Place::Start, tr("Pin to Start"), tr("Unpin from Start")); ours.extend(["pintostartscreen", "pintostart", "startpin", "startunpin"].map(String::from)); if r & 4 != 0 { add(Place::Bar, tr("Pin to taskbar"), tr("Unpin from taskbar")); ours.extend(["taskbarpin", "taskbarunpin"].map(String::from)); } ours.extend(v.iter().map(|l| l.words.clone())); v
}
/// Pins it, or takes it off. True if it is as wanted now: asked for what is already so, nothing happens.
pub fn set(p: &str, w: Place, on: bool) -> bool { ask(w.number(on), p, 2000).is_some_and(|r| (r & w.bit() != 0) == on) }
/// What to say about it. Nothing of it can be seen from here.
pub fn told(name: &str, w: Place, on: bool) -> String { match (w, on) {
    (Place::Start, true) => crate::fill!("“{a}” is pinned to Start.", a = name), (Place::Start, false) => crate::fill!("“{a}” is no longer pinned to Start.", a = name),
    (Place::Bar, true) => crate::fill!("“{a}” is pinned to the taskbar.", a = name), (Place::Bar, false) => crate::fill!("“{a}” is no longer pinned to the taskbar.", a = name) } }

/// A made-up Noren: what it answers, 0 if there is none, and what it was asked. The real one is never asked in a test.
#[cfg(test)] pub static MADE_UP: std::sync::Mutex<(u32, Vec<(usize, String)>)> = std::sync::Mutex::new((0, Vec::new()));
#[cfg(test)] fn ask(what: usize, p: &str, _ms: u32) -> Option<u32> { let mut m = MADE_UP.lock().unwrap(); m.1.push((what, p.into())); if m.0 == 0 { return None; } match what - ASKS { 1 => m.0 |= 2, 2 => m.0 &= !2, 3 => m.0 |= 8, 4 => m.0 &= !8, _ => {} } Some(m.0) }
/// The name comes out as in Noren itself, whatever the letters of the folder look like.
#[test]
fn norens_window_has_this_name() { assert_eq!(class(r"C:\t\homefile"), class(r"c:\T\HomeFile")); assert_eq!(class(""), "Noren-cbf29ce484222325"); assert_eq!(class("a"), "Noren-af63dc4c8601ec8c"); }

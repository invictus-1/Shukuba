//! The logo of the program that opens a kind of file: Zakki's for .txt if Zakki opens it, Dōga's for videos. Asked by the ending alone, so a
//! folder with ten thousand texts asks once. A hand of its own does it: only what Windows has written down is read, and the picture out of the
//! program's file. No code of the program ever runs for that. Kinds nobody opens keep the drawing of their kind.
use crate::{others::Pic, work::Wake};
use std::{collections::HashMap, sync::{Arc, Condvar, Mutex}};

type Key = (String, i32);
#[derive(Default)]
struct Shared { wants: Vec<(Key, u32)>, doing: usize, done: Vec<(Key, u32, Option<Pic>)>, over: bool }
/// `age` goes up when Windows says that files are opened by other programs now. Until the new one is here, the old one stays in view.
pub struct Logos { s: Arc<(Mutex<Shared>, Condvar)>, have: HashMap<Key, (u32, Option<Option<Pic>>)>, /** More or less colourful than they are, and how much. */ tinged: HashMap<Key, (u32, Pic)>, age: u32, on: bool, wake: Wake }
#[derive(Debug, PartialEq)]
pub enum Is<'a> { Here(&'a Pic), /** Nobody opens such a file. */ None, Soon }

/// Those carry a picture of their own, or none that says anything.
fn asks(ext: &str) -> bool { !ext.is_empty() && ext.len() <= 40 && !matches!(ext, "exe" | "lnk" | "url" | "msi" | "scr" | "ico" | "cur" | "ani" | "dll" | "sys") && !ext.contains(['\\', '/', '"', '*', '?', '<', '>', '|', ':', '\0']) }

impl Logos {
    pub fn new(wake: Wake) -> Logos { Logos { s: Default::default(), have: HashMap::new(), tinged: HashMap::new(), age: 0, on: false, wake } }
    pub fn get(&mut self, ext: &str, size: i32) -> Is<'_> {
        if !asks(ext) || !(8..=256).contains(&size) { return Is::None; } let k = (ext.to_string(), size);
        if self.have.get(&k).is_none_or(|h| h.0 != self.age) {
            // A drive full of odd endings: begin anew, rather than keep all of them.
            if self.have.len() > 600 { self.have.clear(); self.tinged.clear(); } let old = self.have.remove(&k).and_then(|h| h.1); self.have.insert(k.clone(), (self.age, old));
            if !self.on { self.on = true; let (s, w) = (self.s.clone(), self.wake.clone()); std::thread::spawn(move || hand(&s, &w)); } self.s.0.lock().unwrap().wants.push((k.clone(), self.age)); self.s.1.notify_all();
        }
        let n = crate::theme::vivid(); if n == 100 { if !self.tinged.is_empty() { self.tinged = HashMap::new(); } } else if let Some(Some(p)) = &self.have[&k].1 { if self.tinged.get(&k).is_none_or(|t| t.0 != n) { let p = Pic { w: p.w, h: p.h, px: crate::theme::stretch_all(&p.px, n) }; self.tinged.insert(k.clone(), (n, p)); } return Is::Here(&self.tinged[&k].1); }
        match &self.have[&k].1 { Some(Some(p)) => Is::Here(p), Some(None) => Is::None, None => Is::Soon }
    }
    /// Takes in what was found. True if there is something new.
    pub fn take(&mut self) -> bool { let d = std::mem::take(&mut self.s.0.lock().unwrap().done); let any = !d.is_empty(); for (k, age, p) in d { if age == self.age { self.tinged.remove(&k); self.have.insert(k, (age, Some(p))); } } any }
    /// Files may be opened by other programs now.
    pub fn again(&mut self) { self.age += 1; self.s.0.lock().unwrap().wants.clear(); }
    pub fn busy(&self) -> bool { let s = self.s.0.lock().unwrap(); !s.wants.is_empty() || s.doing > 0 || !s.done.is_empty() }
}
impl Drop for Logos { fn drop(&mut self) { self.s.0.lock().unwrap().over = true; self.s.1.notify_all(); } }
fn hand(s: &(Mutex<Shared>, Condvar), wake: &Wake) {
    loop {
        let (k, age) = { let mut g = s.0.lock().unwrap(); loop { if g.over { return; } if !g.wants.is_empty() { g.doing = 1; break g.wants.remove(0); } g = s.1.wait(g).unwrap(); } };
        let p = made(&k.0, k.1); let mut g = s.0.lock().unwrap(); g.done.push((k, age, p)); g.doing = 0; let last = g.wants.is_empty() || g.done.len() > 7; drop(g); if last { wake(); }
    }
}
/// Half as strong, for what is hidden or cut.
pub fn pale(p: &Pic) -> Pic { Pic { w: p.w, h: p.h, px: p.px.iter().map(|p| p >> 1 & 0x7f7f_7f7f).collect() } }

/// `"C:\Some where\a.exe",-3`, the way Windows writes down where a picture is. `%1` means the file itself.
fn place(s: &str) -> Option<(String, i32)> {
    let s = s.trim(); let (p, n) = match s.rsplit_once(',') { Some((p, n)) if n.trim().parse::<i32>().is_ok() => (p, n.trim().parse().unwrap()), _ => (s, 0) };
    let p = p.trim().trim_matches('"').trim(); (!p.is_empty() && !p.starts_with(['%', '@']) || p.starts_with('%') && p[1..].contains('%') && !p.starts_with("%1")).then(|| (p.to_string(), n))
}
/// The page without a word that Windows shows for everything it doesn't know.
fn blank(p: &str, n: i32) -> bool { let p = p.to_lowercase(); n == 0 && (p == "shell32.dll" || p.ends_with("\\shell32.dll")) }

#[cfg(not(test))]
fn made(ext: &str, size: i32) -> Option<Pic> {
    use crate::{safe::wide, others::face}; use windows_sys::Win32::{System::Environment::ExpandEnvironmentStringsW, UI::Shell::*};
    let asked = |what| unsafe { let mut b = [0u16; 1024]; let mut n = b.len() as u32; (AssocQueryStringW(ASSOCF_NONE, what, wide(&format!(".{ext}")).as_ptr(), std::ptr::null(), b.as_mut_ptr(), &mut n) == 0).then(|| String::from_utf16_lossy(&b[..b.iter().position(|c| *c == 0).unwrap_or(0)])).filter(|s| !s.is_empty()) };
    // Nobody opens it: then a drawing says more than an empty page.
    let exe = asked(ASSOCSTR_EXECUTABLE).filter(|e| !e.starts_with('%') && !e.to_lowercase().ends_with("\\openwith.exe")); let icon = asked(ASSOCSTR_DEFAULTICON);
    // Apps out of the Store have no program to name, only a picture in their package.
    if let Some(i) = icon.as_ref().filter(|i| i.starts_with('@')) { if let Some(p) = store(i).and_then(|p| crate::pics::file(&p, (size, size))) { if p.w == p.h && seen(&p) { return Some(Pic { w: p.w, h: p.h, px: p.px }); } } }
    let exe = exe?; let small = |p: Pic| { let p = crate::snaps::fitted(crate::pics::Pic { w: p.w, h: p.h, px: p.px }, size, size); Pic { w: p.w, h: p.h, px: p.px } };
    // The largest one, made smaller by us: sharper than what Windows makes of it.
    let full = |s: &str| unsafe { let mut b = [0u16; 1024]; let n = ExpandEnvironmentStringsW(wide(s).as_ptr(), b.as_mut_ptr(), 1024) as usize; if n == 0 || n > 1024 { s.to_string() } else { String::from_utf16_lossy(&b[..n - 1]) } };
    icon.and_then(|i| place(&i)).filter(|(p, n)| !blank(p, *n)).and_then(|(p, n)| face(&full(&p), n, 256)).or_else(|| face(&exe, 0, 256)).filter(|p| p.px.iter().any(|p| p >> 24 > 40)).map(small)
}
#[cfg(not(test))]
fn store(s: &str) -> Option<String> { let mut b = [0u16; 1024]; (unsafe { windows_sys::Win32::UI::Shell::SHLoadIndirectString(crate::safe::wide(s).as_ptr(), b.as_mut_ptr(), 1024, std::ptr::null()) } == 0).then(|| String::from_utf16_lossy(&b[..b.iter().position(|c| *c == 0).unwrap_or(0)])).filter(|p| p.to_lowercase().ends_with(".png")) }
/// Store apps draw in white on a plate that isn't there. On a light window that would be nothing at all.
#[cfg(not(test))]
fn seen(p: &crate::pics::Pic) -> bool { p.px.iter().any(|p| p >> 24 > 200 && [0, 8, 16].iter().any(|s| (p >> s & 255) < 200)) }
/// In tests every PC opens the same files with the same made-up programs.
#[cfg(test)]
fn made(ext: &str, size: i32) -> Option<Pic> {
    let c = match ext { "txt" | "json" | "rs" | "md" => 0xd8a24au32, "mp4" | "mkv" | "avi" => 0x9a6bff, "png" | "jpg" => 0x36b37e, "zip" => 0xe0693e, _ => return None };
    Some(Pic { w: size, h: size, px: (0..size * size).map(|i| { let (x, y) = (i % size, i / size); let (e, m) = (size / 6, size / 3); let corner = (x.min(size - 1 - x) + y.min(size - 1 - y)) < e; let q = (x - size / 2).abs() + (y - size / 2).abs() < m; if corner { 0 } else if q { 0xffff_ffff } else { 0xff00_0000 | c } }).collect() })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn where_a_logo_is() {
        for (s, r) in [(r#""C:\A b\zakki.exe",0"#, Some((r"C:\A b\zakki.exe", 0))), (r"C:\x\shorui.exe", Some((r"C:\x\shorui.exe", 0))), (r"%SystemRoot%\system32\imageres.dll,-102", Some((r"%SystemRoot%\system32\imageres.dll", -102))), ("%1", None), ("\"%1\"", None), ("%1,0", None), ("", None), ("@{Some.App?ms-resource://x}", None), (r"C:\a,b\c.ico", Some((r"C:\a,b\c.ico", 0)))] { assert_eq!(place(s), r.map(|r| (r.0.to_string(), r.1)), "{s}"); }
        assert!(blank(r"C:\Windows\System32\shell32.dll", 0) && blank("Shell32.dll", 0) && !blank("shell32.dll", 3) && !blank(r"C:\x\myshell32.dll", 0)); assert!(asks("txt") && !asks("") && !asks("exe") && !asks("a\\b"));
    }
    #[test]
    fn asked_once_and_again_when_it_changed() {
        let mut l = Logos::new(Arc::new(|| {})); assert_eq!(l.get("txt", 17), Is::Soon); assert_eq!(l.get("txt", 17), Is::Soon); { let s = l.s.0.lock().unwrap(); assert_eq!(s.wants.len() + s.doing + s.done.len(), 1); }
        assert_eq!(l.get("exe", 17), Is::None); assert_eq!(l.get("odd", 17), Is::Soon); let t = std::time::Instant::now(); let mut n = 0; while n < 2 && t.elapsed().as_secs() < 5 { std::thread::sleep(std::time::Duration::from_millis(2)); n += l.s.0.lock().unwrap().done.len(); if n < 2 { n = 0; } } assert!(l.take() && !l.busy());
        assert!(matches!(l.get("txt", 17), Is::Here(p) if p.w == 17)); assert_eq!(l.get("odd", 17), Is::None);
        // The old one stays until the new one is here.
        l.again(); assert!(matches!(l.get("txt", 17), Is::Here(_))); let t = std::time::Instant::now(); while !l.take() && t.elapsed().as_secs() < 5 { std::thread::sleep(std::time::Duration::from_millis(2)); } assert!(matches!(l.get("txt", 17), Is::Here(_)) && !l.busy());
        let p = Pic { w: 2, h: 1, px: vec![0xff80_4020, 0] }; assert_eq!(pale(&p).px, vec![0x7f40_2010, 0]);
    }
}

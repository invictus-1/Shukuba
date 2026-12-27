//! Our other apps in the menu: Zakki for texts, Shoko for archives, Saihai for what is locked. They are found the way Explorer finds them, by
//! what each of them wrote down for itself, so only those that are installed are there and each does what it says. Nothing is started to know that.
//! And the kinds of new files Windows offers under "New".
use crate::{bin::may, list::Sort, others::Pic, safe::{self, wide, Why}, words::tr};
use std::{collections::HashMap, io::Write, os::windows::{fs::OpenOptionsExt, process::CommandExt}, path::Path, sync::{Arc, Mutex, OnceLock}};
use windows_sys::Win32::{Foundation::ERROR_SUCCESS, System::Registry::*, UI::Shell::{AssocQueryStringW, ASSOCF_NONE, ASSOCSTR_FRIENDLYDOCNAME}};

fn text(key: &str, name: &str) -> Option<String> { unsafe {
    let mut b = vec![0u16; 2048]; let mut n = b.len() as u32 * 2; let hold = wide(name); let n0 = if name.is_empty() { std::ptr::null() } else { hold.as_ptr() };
    (RegGetValueW(HKEY_CLASSES_ROOT, wide(key).as_ptr(), n0, RRF_RT_REG_SZ | RRF_RT_REG_EXPAND_SZ, std::ptr::null_mut(), b.as_mut_ptr() as _, &mut n) == ERROR_SUCCESS).then(|| String::from_utf16_lossy(&b[..(n as usize / 2).saturating_sub(1)])).filter(|s| !s.is_empty())
} }
fn below(key: &str, f: &mut dyn FnMut(&str)) { unsafe {
    let mut h = std::ptr::null_mut(); if RegOpenKeyExW(HKEY_CLASSES_ROOT, wide(key).as_ptr(), 0, KEY_READ, &mut h) != ERROR_SUCCESS { return; }
    for i in 0..100_000 { let mut b = [0u16; 256]; let mut n = 256; let r = RegEnumKeyExW(h, i, b.as_mut_ptr(), &mut n, std::ptr::null(), std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null_mut()); if r == 259 { break; } if r == ERROR_SUCCESS { f(&String::from_utf16_lossy(&b[..n as usize])); } } RegCloseKey(h);
} }

/// One thing an app does with a file: what stands there, the program, and its words with "%1" in them.
#[derive(Clone, Debug, PartialEq)]
pub struct Way { pub words: String, pub exe: String, pub args: String }
/// An app of ours: one way, or several under its name.
#[derive(Clone, Debug, PartialEq)]
pub struct Kin { pub name: &'static str, pub words: String, pub exe: String, pub ways: Vec<Way> }

/// The program of a command, and the rest of it.
fn cut(c: &str) -> Option<(String, String)> { let c = c.trim(); let (a, b) = if let Some(r) = c.strip_prefix('"') { r.split_once('"')? } else { c.split_once(' ').unwrap_or((c, "")) }; (!a.is_empty()).then(|| (a.to_string(), b.trim().to_string())) }
fn way(key: &str) -> Option<Way> { let (exe, args) = cut(&text(&format!(r"{key}\command"), "")?)?; if !args.contains("%1") || !Path::new(&exe).is_file() { return None; } Some(Way { words: crate::others::plain(&text(key, "MUIVerb").or_else(|| text(key, ""))?), exe, args }) }
fn one(name: &'static str, class: &str) -> Option<Kin> {
    let key = format!(r"{class}\shell\{name}"); if let Some(w) = way(&key) { return Some(Kin { name, words: w.words.clone(), exe: w.exe.clone(), ways: vec![w] }); }
    let mut n = vec![]; below(&format!(r"{key}\shell"), &mut |s| n.push(s.to_string())); n.sort(); let ways: Vec<Way> = n.iter().take(20).filter_map(|s| way(&format!(r"{key}\shell\{s}"))).collect(); Some(Kin { name, words: text(&key, "MUIVerb").unwrap_or(name.into()), exe: ways.first()?.exe.clone(), ways })
}
/// Those that have something to do with this file or folder. `end`: its ending in small letters.
pub fn all(end: &str, sort: Sort) -> Vec<Kin> {
    #[cfg(test)] { let w = |words: &str| Way { words: words.into(), exe: r"C:\nowhere\none.exe".into(), args: "\"%1\"".into() }; let k = |name: &'static str, words: &str, ways: Vec<Way>| Kin { name, words: words.into(), exe: r"C:\nowhere\none.exe".into(), ways }; let _ = one;
        let mut v = vec![]; if matches!(sort, Sort::Text | Sort::Code) { v.push(k("Zakki", "Edit in Zakki", vec![w("Edit in Zakki")])); } v.push(if sort == Sort::Packed { k("Shoko", "Shoko", vec![w("Open"), w("Extract here"), w("Extract to...")]) } else { k("Shoko", "Shoko", vec![w("Compress to zip"), w("Compress to 7z")]) }); v.push(k("Saihai", "What's locking this?", vec![w("What's locking this?")])); let _ = end; return v; }
    #[cfg(not(test))] { let class = if sort == Sort::Folder { "Directory" } else { "*" }; let own = (!end.is_empty() && !end.contains('\\')).then(|| format!(r"SystemFileAssociations\.{end}"));
        let find = |n: &'static str| own.as_deref().filter(|_| sort != Sort::Folder).and_then(|c| one(n, c)).or_else(|| one(n, class));
        let mut v = vec![]; if matches!(sort, Sort::Text | Sort::Code) && !matches!(end, "pdf" | "docx" | "doc" | "odt" | "rtf" | "epub" | "xlsx" | "xls" | "ods") { v.extend(find("Zakki")); } v.extend(find("Shoko")); v.extend(find("Saihai")); v }
}
/// Starts it for one path. A quotation mark can't be in a path, so it can't get out of its own.
pub fn go(w: &Way, path: &str) -> bool { if path.contains('"') { return false; } let mut c = std::process::Command::new(&w.exe); c.raw_arg(w.args.replace("%1", path)); if let Some(d) = Path::new(path).parent().filter(|d| d.is_dir()) { c.current_dir(d); } c.spawn().is_ok() }

type Faces = Mutex<HashMap<(String, i32), Option<Arc<Pic>>>>;
fn faces() -> &'static Faces { static F: OnceLock<Faces> = OnceLock::new(); F.get_or_init(Default::default) }
/// The picture of a program. The first time it is only looked for, beside everything else: a menu never waits for one.
pub fn face(exe: &str, size: i32, wake: &crate::work::Wake) -> Option<Arc<Pic>> {
    let k = (exe.to_string(), size); let mut f = faces().lock().unwrap(); if let Some(p) = f.get(&k) { return p.clone(); } f.insert(k.clone(), None); let wake = wake.clone();
    std::thread::spawn(move || { let p = crate::others::face(&k.0, 0, k.1).map(Arc::new); if p.is_some() { faces().lock().unwrap().insert(k, p); wake(); } }); None
}

// ---- new files ----

#[derive(Clone, Debug, PartialEq)]
pub enum From { Empty, Bytes(Vec<u8>), Copy(String) }
#[derive(Clone, Debug, PartialEq)]
pub struct Blank { pub end: String, pub words: String, pub from: From }
fn bytes(key: &str) -> Option<Vec<u8>> { unsafe { let mut n = 0; let (k, v) = (wide(key), wide("Data")); if RegGetValueW(HKEY_CLASSES_ROOT, k.as_ptr(), v.as_ptr(), RRF_RT_ANY, std::ptr::null_mut(), std::ptr::null_mut(), &mut n) != ERROR_SUCCESS || n > 1 << 20 { return None; } let mut b = vec![0u8; n as usize]; (RegGetValueW(HKEY_CLASSES_ROOT, k.as_ptr(), v.as_ptr(), RRF_RT_ANY, std::ptr::null_mut(), b.as_mut_ptr() as _, &mut n) == ERROR_SUCCESS).then(|| { b.truncate(n as usize); b }) } }
fn has(key: &str, name: &str) -> bool { unsafe { RegGetValueW(HKEY_CLASSES_ROOT, wide(key).as_ptr(), wide(name).as_ptr(), RRF_RT_ANY, std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null_mut()) == ERROR_SUCCESS } }
fn called(end: &str) -> Option<String> { unsafe { let mut b = [0u16; 260]; let mut n = 260; (AssocQueryStringW(ASSOCF_NONE, ASSOCSTR_FRIENDLYDOCNAME, wide(&format!(".{end}")).as_ptr(), std::ptr::null(), b.as_mut_ptr(), &mut n) == 0).then(|| String::from_utf16_lossy(&b[..(n as usize).saturating_sub(1)])).filter(|s| !s.is_empty()) } }
fn from(key: &str) -> Option<From> {
    if has(key, "NullFile") { return Some(From::Empty); } if let Some(b) = bytes(key) { return Some(From::Bytes(b)); }
    let f = text(key, "FileName")?; let w = std::env::var("SystemRoot").unwrap_or_default(); let own = std::env::var("ProgramData").unwrap_or_default(); let f = if f.contains(':') { vec![f] } else { vec![format!(r"{w}\ShellNew\{f}"), format!(r"{own}\Microsoft\Windows\Templates\{f}")] }; f.into_iter().find(|f| Path::new(f).is_file()).map(From::Copy)
}
/// What Windows offers under "New". Looks through all endings that are known, some thousands, so never in the window's own thread.
pub fn blanks() -> Vec<Blank> {
    let mut ends = vec![]; below("", &mut |s| if s.starts_with('.') && s.len() < 20 { ends.push(s.to_string()); }); let mut v: Vec<Blank> = vec![];
    for e in ends { let mut k = vec![format!(r"{e}\ShellNew")]; if let Some(p) = text(&e, "") { k.push(format!(r"{e}\{p}\ShellNew")); } let Some(f) = k.iter().find_map(|k| from(k)) else { continue }; let end = e[1..].to_lowercase(); if matches!(end.as_str(), "lnk" | "library-ms" | "contact") { continue; } let words = called(&end).unwrap_or(end.to_uppercase()); v.push(Blank { end, words, from: f }); }
    if !v.iter().any(|b| b.end == "txt") { v.push(Blank { end: "txt".into(), words: tr("Text||kind of file").into(), from: From::Empty }); }
    v.sort_by_key(|b| (b.end != "txt", b.words.to_lowercase())); v.truncate(24); v
}
type Offer = Mutex<(Option<std::time::Instant>, Arc<Vec<Arc<Blank>>>)>;
/// Those known so far. They are looked up beside everything else, and again when a minute has gone by: a program may have come.
pub fn offered(wake: &crate::work::Wake) -> Arc<Vec<Arc<Blank>>> {
    static O: OnceLock<Offer> = OnceLock::new(); let o = O.get_or_init(Default::default); let mut g = o.lock().unwrap(); if cfg!(test) { let _ = wake; return Arc::new(vec![Arc::new(Blank { end: "txt".into(), words: "Text Document".into(), from: From::Empty })]); }
    if g.0.is_none_or(|t| t.elapsed().as_secs() > 60) { g.0 = Some(std::time::Instant::now()); let wake = wake.clone(); std::thread::spawn(move || { let v = blanks().into_iter().map(Arc::new).collect(); O.get().unwrap().lock().unwrap().1 = Arc::new(v); wake(); }); } g.1.clone()
}
/// Makes one, under a name that is free. Never over anything.
pub fn make(dir: &str, b: &Blank) -> Result<String, Why> {
    let data = match &b.from { From::Empty => vec![], From::Bytes(v) => v.clone(), From::Copy(p) => std::fs::read(p).map_err(|e| Why::of(e.raw_os_error().unwrap_or(0) as u32))? }; let what: String = b.words.chars().filter(|c| !c.is_control() && !r#"\/:*?"<>|"#.contains(*c)).take(80).collect(); let what = what.trim(); let _held = safe::exactly(dir)?;
    for i in 1..1000 { let n = if i == 1 { crate::fill!("New {what}||new file", what = what) } else { crate::fill!("New {what} {i}||new file", what = what, i = i) }; let n = format!("{n}.{}", b.end); let p = format!(r"{}\{n}", dir.trim_end_matches('\\')); may(&p)?;
        match std::fs::OpenOptions::new().write(true).create_new(true).share_mode(1).open(&p) { Ok(mut f) => return f.write_all(&data).map(|_| n).map_err(|e| Why::of(e.raw_os_error().unwrap_or(0) as u32)), Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {} Err(e) => return Err(Why::of(e.raw_os_error().unwrap_or(0) as u32)) } }
    Err(Why::Taken)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_command_in_two() { for (c, a, b) in [(r#""C:\a b\x.exe" --zip "%1""#, r"C:\a b\x.exe", r#"--zip "%1""#), (r"C:\x.exe %1", r"C:\x.exe", "%1")] { assert_eq!(cut(c), Some((a.into(), b.into()))); } assert_eq!(cut("\"never closed"), None); assert_eq!(cut(""), None); }
    #[test]
    fn a_new_file_takes_a_free_name() {
        let (_g, d) = crate::safe_test::ground("Blank"); let s = d.to_str().unwrap(); let b = Blank { end: "txt".into(), words: "Text: Document".into(), from: From::Bytes(b"abc".to_vec()) }; assert_eq!(make(s, &b).unwrap(), "New Text Document.txt"); std::fs::write(d.join("New Text Document.txt"), "mine").unwrap();
        assert_eq!(make(s, &b).unwrap(), "New Text Document 2.txt"); assert_eq!((std::fs::read_to_string(d.join("New Text Document.txt")).unwrap(), std::fs::read_to_string(d.join("New Text Document 2.txt")).unwrap()), ("mine".into(), "abc".into())); let t = std::time::Instant::now(); let v = blanks(); println!("{} kinds in {:.0?}", v.len(), t.elapsed()); assert!(v.iter().any(|b| b.end == "txt"));
    }
}

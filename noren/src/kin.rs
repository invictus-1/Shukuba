//! Our other apps in the little menu: Zakki for texts, Shoko for archives, Saihai for what is locked, Kaidō for folders, Shimatsu for uninstalling. They are
//! found the way Explorer finds them, by what each of them wrote down for itself, so only those that are installed are there. Read beforehand by the thread
//! that may wait: a click never waits for the registry. After Kaidō's `kin.rs`.
use crate::{disk::Sort, wide};
use std::{collections::HashMap, path::Path, ptr::{null, null_mut}};
use windows_sys::Win32::{Foundation::ERROR_SUCCESS, System::Registry::*};

/// One thing an app does with a file: what stands there, the program, and its words with "%1" in them.
#[derive(Clone, Debug, PartialEq)]
pub struct Way { pub words: String, pub exe: String, pub args: String }
/// An app of ours: one way, or several under its name.
#[derive(Clone, Debug, PartialEq)]
pub struct Kin { pub name: &'static str, pub words: String, pub ways: Vec<Way> }
/// All that are there. `ends`: those that treat one kind of file differently, by its ending.
#[derive(Clone, Default, Debug, PartialEq)]
pub struct All { pub remove: Option<Way>, pub file: Vec<Kin>, pub folder: Vec<Kin>, pub ends: HashMap<String, Vec<Kin>> }

fn text(key: &str, name: &str) -> Option<String> { unsafe {
    let mut b = vec![0u16; 2048]; let mut n = b.len() as u32 * 2; let hold = wide(name); let of = if name.is_empty() { null() } else { hold.as_ptr() };
    (RegGetValueW(HKEY_CLASSES_ROOT, wide(key).as_ptr(), of, RRF_RT_REG_SZ | RRF_RT_REG_EXPAND_SZ, null_mut(), b.as_mut_ptr() as _, &mut n) == ERROR_SUCCESS).then(|| String::from_utf16_lossy(&b[..(n as usize / 2).saturating_sub(1)])).filter(|s| !s.is_empty())
} }
fn below(key: &str) -> Vec<String> { unsafe {
    let (mut v, mut h) = (vec![], null_mut()); if RegOpenKeyExW(HKEY_CLASSES_ROOT, wide(key).as_ptr(), 0, KEY_READ, &mut h) != ERROR_SUCCESS { return v; }
    for i in 0..20_000 { let mut b = [0u16; 256]; let mut n = 256; let r = RegEnumKeyExW(h, i, b.as_mut_ptr(), &mut n, null(), null_mut(), null_mut(), null_mut()); if r == 259 { break; } if r == ERROR_SUCCESS { v.push(String::from_utf16_lossy(&b[..n as usize])); } } RegCloseKey(h); v.sort(); v
} }
/// The program of a command, and the rest of it.
fn cut(c: &str) -> Option<(String, String)> { let c = c.trim(); let (a, b) = if let Some(r) = c.strip_prefix('"') { r.split_once('"')? } else { c.split_once(' ').unwrap_or((c, "")) }; (!a.is_empty()).then(|| (a.to_string(), b.trim().to_string())) }
/// Words without the mark of the key that chooses them.
pub fn plain(s: &str) -> String { let s = s.trim(); let s = s.split_once("(&").map_or(s, |x| x.0); s.replace("&&", "\u{1}").replace('&', "").replace('\u{1}', "&") }
fn way(key: &str) -> Option<Way> {
    let (exe, args) = cut(&text(&format!(r"{key}\command"), "")?)?; if !args.contains("\"%1\"") || !Path::new(&exe).is_file() { return None; }
    Some(Way { words: plain(&text(key, "MUIVerb").or_else(|| text(key, ""))?), exe, args })
}
fn one(name: &'static str, class: &str) -> Option<Kin> {
    let key = format!(r"{class}\shell\{name}"); if let Some(w) = way(&key) { return Some(Kin { name, words: w.words.clone(), ways: vec![w] }); }
    let ways: Vec<Way> = below(&format!(r"{key}\shell")).iter().take(12).filter_map(|s| way(&format!(r"{key}\shell\{s}"))).collect(); if ways.is_empty() { return None; } Some(Kin { name, words: text(&key, "MUIVerb").unwrap_or(name.into()), ways })
}
pub fn read() -> All {
    let of = |names: &[&'static str], class: &str| -> Vec<Kin> { names.iter().filter_map(|n| one(n, class)).collect() }; let mut ends = HashMap::new();
    for e in below("SystemFileAssociations").into_iter().filter(|e| e.starts_with('.')) { let v = of(&["Shoko", "Shimatsu"], &format!(r"SystemFileAssociations\{e}")); if !v.is_empty() { ends.insert(e[1..].to_lowercase(), v); } }
    // If Kaidō opens the folders anyway, "Open" is enough.
    let folder = if text(r"Directory\shell", "").is_some_and(|s| s.eq_ignore_ascii_case("kaido")) { of(&["Shoko", "Saihai"], "Directory") } else { of(&["kaido", "Shoko", "Saihai"], "Directory") };
    All { remove: way(r"lnkfile\shell\Shimatsu"), file: of(&["Zakki", "Shoko", "Saihai"], "*"), folder, ends }
}
impl All {
    /// Those that have something to do with this file or folder.
    pub fn of(&self, name: &str, dir: bool) -> Vec<Kin> {
        if dir { return self.folder.clone(); } let end = name.rsplit_once('.').map_or(String::new(), |x| x.1.to_lowercase()); let own = self.ends.get(&end);
        let texts = matches!(crate::disk::kind_of(name), Sort::Text | Sort::Code) && !matches!(end.as_str(), "pdf" | "docx" | "doc" | "odt" | "rtf" | "epub" | "xlsx" | "xls" | "ods");
        let mut v: Vec<Kin> = self.file.iter().filter(|k| k.name != "Zakki" || texts).map(|k| own.and_then(|o| o.iter().find(|x| x.name == k.name)).unwrap_or(k).clone()).collect();
        v.extend(own.into_iter().flatten().filter(|k| !self.file.iter().any(|x| x.name == k.name)).cloned()); v
    }
}
/// Its words for one path. None if they could be taken for something else. A drive ends with a stroke, which would swallow the quotation mark behind it.
pub fn words(w: &Way, path: &str) -> Option<String> { if path.is_empty() || path.contains('"') { return None; } Some(w.args.replace("%1", &if path.ends_with('\\') { format!("{path}\\") } else { path.into() })) }

#[cfg(test)]
mod tests {
    use super::*;
    /// Shoko 0.14.0 puts "Compress to shoko" into its own lines. Noren takes them as they come, so nothing has to know which Shoko it is.
    #[test]
    fn shoko_packs_its_own_kind() { let w = Way { words: "Compress to shoko".into(), exe: r"C:\made up\Shoko.exe".into(), args: r#"--pack "%1""#.into() }; assert_eq!(words(&w, r"D:\Pictures\Trips").as_deref(), Some(r#"--pack "D:\Pictures\Trips""#)); assert_eq!(words(&w, "a\"b"), None); }
    #[test]
    fn a_command_in_two() { for (c, a, b) in [(r#""C:\a b\x.exe" --zip "%1""#, r"C:\a b\x.exe", r#"--zip "%1""#), (r"C:\x.exe %1", r"C:\x.exe", "%1")] { assert_eq!(cut(c), Some((a.into(), b.into()))); } assert_eq!(cut("\"never closed"), None); assert_eq!(cut(""), None); }
    #[test]
    fn a_path_stays_one_word() { let w = Way { words: "x".into(), exe: "x".into(), args: "--zip \"%1\"".into() }; assert_eq!(words(&w, r"C:\a b\c.txt").unwrap(), r#"--zip "C:\a b\c.txt""#); assert_eq!(words(&w, "D:\\").unwrap(), r#"--zip "D:\\""#); assert_eq!(words(&w, "a\" --other \"b"), None); assert_eq!(words(&w, ""), None); }
    #[test]
    fn words_without_their_marks() { for (a, b) in [("&Open", "Open"), ("A && B", "A & B"), ("開く(&O)", "開く")] { assert_eq!(plain(a), b); } }
    #[test]
    fn reading_is_quick() { let t = std::time::Instant::now(); let a = read(); println!("{} endings in {:.1?}", a.ends.len(), t.elapsed()); assert!(t.elapsed().as_millis() < 1500); }
}

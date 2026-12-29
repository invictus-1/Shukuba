//! Whether a program is installed, a part of Windows, or only a file somebody put there. By Windows' own list, the one under Settings, Installed apps. Read
//! beforehand by the thread that may wait.
use crate::{apps::plain, wide};
use std::ptr::{null, null_mut};
use windows_sys::Win32::System::Registry::*;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind { Installed, Windows, /** Only a file. */ Loose, /** Its program isn't known. */ Unknown }
/// `dirs`: folders of installed programs, in small letters, with a stroke at the end. `names`: as they stand in the list, without marks.
#[derive(Clone, Default, PartialEq, Debug)]
pub struct List { dirs: Vec<String>, names: Vec<String>, windows: String }

fn text(h: HKEY, name: &str) -> Option<String> { unsafe { let mut b = vec![0u16; 4096]; let mut n = b.len() as u32 * 2; (RegGetValueW(h, null(), wide(name).as_ptr(), RRF_RT_REG_SZ | RRF_RT_REG_EXPAND_SZ, null_mut(), b.as_mut_ptr() as _, &mut n) == 0).then(|| String::from_utf16_lossy(&b[..(n as usize / 2).saturating_sub(1)]).trim().to_string()).filter(|s| !s.is_empty()) } }
/// The folder of the program a command or an icon names.
fn folder_of(s: &str) -> Option<String> { let s = s.trim(); let p = if let Some(r) = s.strip_prefix('"') { r.split('"').next()? } else { let l = s.to_ascii_lowercase(); let e = [".exe", ".ico", ".dll"].iter().filter_map(|e| l.find(e)).min()?; s.get(..e + 4)? }; p.rsplit_once('\\').map(|x| x.0.to_string()) }
/// A folder that belongs to one program. Those that hold many, or anything at all, would make every file in them an installed one.
fn own(dir: &str, shared: &[String]) -> Option<String> {
    let d = dir.trim_matches(['"', ' ']).trim_end_matches('\\').replace('/', "\\").to_lowercase(); let b = d.as_bytes(); if b.len() < 4 || b[1] != b':' || b[2] != b'\\' || d.contains("..") { return None; }
    let d = d + "\\"; if shared.iter().any(|s| s.starts_with(&d)) || shared.first().is_some_and(|w| d.starts_with(w)) || d.contains("\\package cache\\") || d.contains("\\installshield installation information\\") { return None; } Some(d)
}
/// Folders many programs share, Windows' own first.
fn shared() -> Vec<String> {
    let v = |n: &str| std::env::var(n).unwrap_or_default(); let (me, local, roam) = (v("USERPROFILE"), v("LOCALAPPDATA"), v("APPDATA"));
    let mut a = vec![v("SystemRoot"), v("ProgramFiles"), v("ProgramFiles(x86)"), v("ProgramW6432"), v("ProgramData"), format!("{local}\\Programs"), format!("{local}\\Temp"), roam]; for f in ["Desktop", "Downloads", "Documents"] { a.push(format!("{me}\\{f}")); } for f in [v("ProgramFiles"), v("ProgramFiles(x86)")] { a.push(format!("{f}\\Common Files")); }
    a.into_iter().filter(|s| s.len() > 3 && !s.starts_with('\\')).map(|s| s.to_lowercase() + "\\").collect()
}
pub fn read() -> List { unsafe {
    let shared = shared(); let mut l = List { windows: shared.first().cloned().unwrap_or_default(), ..List::default() };
    for (root, view) in [(HKEY_LOCAL_MACHINE, KEY_WOW64_64KEY), (HKEY_LOCAL_MACHINE, KEY_WOW64_32KEY), (HKEY_CURRENT_USER, 0)] {
        let mut h = null_mut(); if RegOpenKeyExW(root, wide(r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall").as_ptr(), 0, KEY_READ | view, &mut h) != 0 { continue; }
        for i in 0..10_000 {
            let mut b = [0u16; 256]; let mut n = 256; let r = RegEnumKeyExW(h, i, b.as_mut_ptr(), &mut n, null(), null_mut(), null_mut(), null_mut()); if r == 259 { break; } if r != 0 { continue; }
            let mut k = null_mut(); if RegOpenKeyExW(h, b.as_ptr(), 0, KEY_READ | view, &mut k) != 0 { continue; }
            if let Some(name) = text(k, "DisplayName") {
                l.names.push(plain(&name)); let dirs = [text(k, "InstallLocation"), text(k, "DisplayIcon").and_then(|s| folder_of(&s)), text(k, "UninstallString").and_then(|s| folder_of(&s))];
                for d in dirs.into_iter().flatten().filter_map(|d| own(&d, &shared)) { if !l.dirs.contains(&d) { l.dirs.push(d); } }
            } RegCloseKey(k);
        } RegCloseKey(h);
    } l.names.sort(); l.names.dedup(); l.dirs.sort(); l
} }
impl List {
    /// `exe`: empty if it isn't known. `name`: as it stands in the Start menu.
    pub fn of(&self, exe: &str, name: &str) -> Kind {
        let e = exe.to_lowercase(); if !e.is_empty() && !self.windows.is_empty() && e.starts_with(&self.windows) { return Kind::Windows; }
        if !e.is_empty() && self.dirs.iter().any(|d| e.starts_with(d.as_str())) { return Kind::Installed; }
        let n = plain(name); let part = |a: &str, b: &str| a.strip_prefix(b).is_some_and(|r| r.is_empty() || r.starts_with([' ', '(', '-']));
        if n.chars().count() > 2 && self.names.iter().any(|x| x.chars().count() > 2 && (part(x, &n) || part(&n, x))) { return Kind::Installed; }
        if e.is_empty() { Kind::Unknown } else { Kind::Loose }
    }
}
#[cfg(test)]
pub fn made_up() -> List { List { dirs: vec![r"c:\made up\".into()], names: vec!["harbor game".into(), "kaido".into()], windows: r"c:\windows\".into() } }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn installed_or_only_a_file() {
        let l = made_up(); for (e, n, k) in [(r"C:\Made Up\x\a.exe", "A", Kind::Installed), (r"C:\Windows\System32\notepad.exe", "Notepad", Kind::Windows), (r"D:\Tools\one.exe", "One", Kind::Loose), (r"D:\Tools\one.exe", "Harbor Game", Kind::Installed), (r"D:\x.exe", "Harbor Game (64-bit)", Kind::Installed), (r"D:\x.exe", "Harbor Gamer", Kind::Loose), ("", "Nobody knows", Kind::Unknown), (r"C:\made upon\a.exe", "A", Kind::Loose)] { assert_eq!(l.of(e, n), k, "{e} {n}"); }
    }
    #[test]
    fn a_folder_of_many_says_nothing() {
        let s = vec![r"c:\windows\".to_string(), r"c:\program files\".into(), r"c:\users\aya\downloads\".into()]; for d in ["C:\\", r"C:\Windows", r"C:\Windows\Installer\{1}", r"C:\Program Files\", r"C:\Users", r"C:\Users\Aya\Downloads", "", r"\\server\x", r"C:\x\..\y"] { assert_eq!(own(d, &s), None, "{d}"); }
        assert_eq!(own("\"C:\\Program Files\\Harbor\\\"", &s).unwrap(), r"c:\program files\harbor\"); assert_eq!(folder_of(r#""C:\a b\un.exe" /S"#).unwrap(), r"C:\a b"); assert_eq!(folder_of(r"C:\a b\x.exe,0").unwrap(), r"C:\a b"); assert_eq!(folder_of("MsiExec.exe /X{1}"), None);
    }
    /// The real list, only counted: nothing of it is said.
    #[test]
    fn the_list_is_read_quickly() { let t = std::time::Instant::now(); let l = read(); println!("{} names, {} folders in {:.0?}", l.names.len(), l.dirs.len(), t.elapsed()); assert!(!l.names.is_empty() && t.elapsed().as_millis() < 2000); }
}

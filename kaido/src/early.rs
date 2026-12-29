//! Kaidō starts with Windows, beside the clock, so that folders and Win + E come to it from the beginning. Only once somebody switches it
//! on, and only together with the switch for Explorer's place: without that one there would be nothing to wait for.
//!
//! The ordinary way, the same as every other program's: one entry in this person's own list of programs that start with Windows. It
//! stands there under Kaidō's name, and Windows shows it in Settings under Apps, Startup, where it can be switched off too. If it is,
//! that stays so: Kaidō only says it. If the program is gone, Windows passes over the entry.
use crate::{place, safe::wide};
use std::{path::Path, ptr::null_mut};
use windows_sys::Win32::{Foundation::*, System::Registry::*};

const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run"; const NAME: &str = "Kaido"; pub const QUIET: &str = "--quiet";
/// Where Windows notes what somebody switched off in its own settings.
const HELD: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run";

#[derive(Debug, PartialEq, Clone, Copy)]
pub enum Is { Off, On, /** Switched off in Windows' settings. */ Held }

fn command(exe: &Path) -> String { format!("\"{}\" {QUIET}", exe.display()) }
/// Whether an entry is Kaidō's, wherever that Kaidō lies.
fn ours(c: &str) -> bool { let Some((exe, rest)) = c.strip_prefix('"').and_then(|c| c.split_once('"')) else { return false }; let f = exe.rsplit('\\').next().unwrap_or("").to_lowercase(); f.starts_with("kaid") && f.ends_with(".exe") && rest.trim() == QUIET }
/// The program in an entry.
fn leads(c: &str) -> Option<&str> { c.strip_prefix('"')?.split('"').next() }
/// What Windows notes: an odd first number means switched off.
fn held(b: &[u8]) -> bool { b.first().is_some_and(|b| b & 1 == 1) }
fn entry() -> Option<String> { unsafe { let mut b = vec![0u16; 4096]; let mut n = b.len() as u32 * 2; (RegGetValueW(HKEY_CURRENT_USER, wide(RUN).as_ptr(), wide(NAME).as_ptr(), RRF_RT_REG_SZ, null_mut(), b.as_mut_ptr() as _, &mut n) == 0).then(|| String::from_utf16_lossy(&b[..(n as usize / 2).saturating_sub(1)])) } }
fn note() -> Vec<u8> { unsafe { let mut b = vec![0u8; 64]; let mut n = 64; if RegGetValueW(HKEY_CURRENT_USER, wide(HELD).as_ptr(), wide(NAME).as_ptr(), RRF_RT_REG_BINARY, null_mut(), b.as_mut_ptr() as _, &mut n) != 0 { n = 0; } b.truncate(n as usize); b } }
fn put(exe: &Path) -> Result<(), u32> { let v = wide(&command(exe)); match unsafe { RegSetKeyValueW(HKEY_CURRENT_USER, wide(RUN).as_ptr(), wide(NAME).as_ptr(), REG_SZ, v.as_ptr() as _, v.len() as u32 * 2) } { 0 => Ok(()), c => Err(c) } }

pub fn is() -> Is { if !entry().is_some_and(|c| ours(&c)) { Is::Off } else if held(&note()) { Is::Held } else { Is::On } }
/// The switch. An entry of that name that isn't ours is never touched.
pub fn turn(on: bool) -> Result<(), u32> {
    let was = entry(); if was.as_ref().is_some_and(|c| !ours(c)) { return if on { Err(ERROR_ALREADY_EXISTS) } else { Ok(()) }; }
    if on { return put(&std::env::current_exe().unwrap_or_default()); } if was.is_none() { return Ok(()); }
    match unsafe { RegDeleteKeyValueW(HKEY_CURRENT_USER, wide(RUN).as_ptr(), wide(NAME).as_ptr()) } { 0 | ERROR_FILE_NOT_FOUND => Ok(()), c => Err(c) }
}
/// Kaidō was opened or installed at `exe`: the entry leads to that one from now on, not to an older one that may be thrown away. A newer one keeps it.
pub fn moved(exe: &Path) { if let Some(c) = entry().filter(|c| ours(c)) { if !place::HERE { let _ = turn(false); } else if !c.eq_ignore_ascii_case(&command(exe)) && !leads(&c).is_some_and(|it| crate::setup::newer(Path::new(it), exe)) { let _ = put(exe); } } }
/// Whether Windows started this one.
pub fn asked() -> bool { std::env::args_os().nth(1).is_some_and(|a| a == *QUIET) }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_its_own_start() {
        assert!(ours(&command(Path::new(r"D:\Some place\Kaido trial 12 with switch.exe"))) && ours(r#""C:\Programs\Kaidō.exe" --quiet"#));
        for c in ["", "\"", r#""C:\Programs\other.exe" --quiet"#, r#""C:\kaido.exe""#, r"C:\kaido.exe --quiet", r#""C:\Kaido\other.exe" --quiet"#, r#""C:\kaido.exe" --quiet --more"#] { assert!(!ours(c), "{c}"); }
        for (b, h) in [(&[][..], false), (&[2, 0, 0, 0], false), (&[6, 0], false), (&[3, 0, 0, 0, 9], true), (&[7], true)] { assert_eq!(held(b), h, "{b:?}"); }
    }
}

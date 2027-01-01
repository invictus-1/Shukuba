//! The quick look with the space bar: what is in a file, without opening a program. Only the beginning is read, and nothing in it is ever run.
use crate::{list, pics};

pub enum Seen { /** Lines, and whether there is more. */ Text(Vec<String>, bool), /** Files and folders right in it. */ Folder(u64, u64), Nothing }
/// What is being looked at. `seen` comes from behind the window.
pub struct Look { pub path: String, pub key: Option<pics::Key>, pub seen: Option<Seen>, pub top: i32 }
const MOST: usize = 256 << 10;
/// Only in a cloud: Windows would fetch it, or ask there what is in it, as soon as it is opened.
pub const AWAY: u32 = 0x0044_1000;

/// `attr` as Windows gives it: what lies only in a cloud isn't fetched for a look.
pub fn into(path: &str, dir: bool, attr: u32) -> Seen {
    if attr & AWAY != 0 { return Seen::Nothing; }
    if dir { return list::read(path).map_or(Seen::Nothing, |(_, v, _)| { let d = v.iter().filter(|r| r.dir()).count() as u64; Seen::Folder(v.len() as u64 - d, d) }); }
    match pics::first(path, MOST) { Some((b, more)) => text(&b).map_or(Seen::Nothing, |s| Seen::Text(lines(&s), more)), None => Seen::Nothing }
}
/// The bytes as text, if they are any.
pub fn text(b: &[u8]) -> Option<String> {
    let wide = |b: &[u8], big: bool| String::from_utf16_lossy(&b.chunks_exact(2).map(|c| if big { u16::from_be_bytes([c[0], c[1]]) } else { u16::from_le_bytes([c[0], c[1]]) }).collect::<Vec<_>>());
    if let Some(r) = b.strip_prefix(&[0xff, 0xfe]) { return Some(wide(r, false)); } if let Some(r) = b.strip_prefix(&[0xfe, 0xff]) { return Some(wide(r, true)); } let b = b.strip_prefix(&[0xef, 0xbb, 0xbf]).unwrap_or(b);
    // Signs that no text has. PDF is mostly readable and still no text.
    if b.starts_with(b"%PDF") || b.iter().take(8192).any(|c| *c < 32 && !matches!(c, 9 | 10 | 12 | 13 | 27)) { return None; }
    match std::str::from_utf8(b) { Ok(s) => Some(s.into()), Err(e) if e.error_len().is_none() => Some(String::from_utf8_lossy(&b[..e.valid_up_to()]).into()), // the end cut a sign in two
        // Older files have one byte for each sign.
        Err(_) => Some(b.iter().map(|c| *c as char).map(|c| if ('\u{80}'..'\u{a0}').contains(&c) { '·' } else { c }).collect()) }
}
fn lines(s: &str) -> Vec<String> { s.lines().take(20_000).map(|l| { let mut o = String::new(); for c in l.chars().take(500) { if c == '\t' { o.push_str("    "); } else if !c.is_control() { o.push(c); } } o }).collect() }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn what_is_text() {
        assert_eq!(text(b"a\xc3\xbc").unwrap(), "aü"); assert_eq!(text(b"ab\xc3").unwrap(), "ab"); assert_eq!(text(b"\xfcber").unwrap(), "über"); assert_eq!(text(&[0xff, 0xfe, 0x61, 0, 0x57, 0x88]).unwrap(), "a街"); assert_eq!(text(&[0xef, 0xbb, 0xbf, 0x61]).unwrap(), "a");
        assert!(text(b"MZ\x90\0\x03").is_none() && text(b"%PDF-1.7 abc").is_none()); assert_eq!(text(b"").unwrap(), ""); assert_eq!(lines("a\tb\r\nc\x07d\n"), ["a    b", "cd"]);
    }
}

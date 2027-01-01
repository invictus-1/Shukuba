//! What a document says of itself: who wrote it, its title, how many pages. Windows only knows that if a program for the kind is there, so
//! the few lines are read here: from Office's and OpenDocument's own little lists inside them, and from a PDF's. Only in the helper behind
//! the window, as for everything else that is read from files of others: every size in them is a claim, and nothing is believed.
use crate::facts::{open, some, Known, Val, What::{self, *}};
use std::io::Read;

/// The most that one of the lists may be once it is unpacked.
const MOST: usize = 1 << 20;
/// A PDF is only looked through up to this size.
const PDF: u64 = 64 << 20;

/// Office's kinds since 2007, and OpenDocument's.
pub fn office(p: &str) -> Option<Known> {
    let mut v: Known = vec![]; let mut text = |w: What, s: Option<String>| if let Some(s) = s.filter(|s| !s.is_empty()) { v.push((w, Val::T(s))); }; let (core, app, meta) = { let mut m = take(p, &["docProps/core.xml", "docProps/app.xml", "meta.xml"])?; (m.remove(0), m.remove(0), m.remove(0)) };
    let mut more: Known = vec![]; let mut number = |w: What, s: Option<String>| if let Some(n) = s.and_then(|s| s.trim().parse::<u64>().ok()).filter(|n| *n > 0) { more.push((w, Val::N(n))); };
    if let Some(c) = &core { for (w, t) in [(Title, "dc:title"), (Author, "dc:creator"), (LastAuthor, "cp:lastModifiedBy"), (Subject, "dc:subject"), (Keywords, "cp:keywords"), (Comment, "dc:description")] { text(w, tag(c, t)); } for (w, t) in [(Written, "dcterms:created"), (Saved, "dcterms:modified")] { number(w, tag(c, t).and_then(|s| moment(&s)).map(|n| n.to_string())); } }
    if let Some(a) = &app { text(Company, tag(a, "Company")); for (w, t) in [(Pages, "Pages"), (Words, "Words"), (Slides, "Slides")] { number(w, tag(a, t)); } }
    if let Some(m) = &meta { for (w, t) in [(Title, "dc:title"), (Author, "meta:initial-creator"), (LastAuthor, "dc:creator"), (Subject, "dc:subject"), (Comment, "dc:description"), (Keywords, "meta:keyword")] { text(w, tag(m, t)); } for (w, t) in [(Written, "meta:creation-date"), (Saved, "dc:date")] { number(w, tag(m, t).and_then(|s| moment(&s)).map(|n| n.to_string())); } for (w, t) in [(Pages, "meta:page-count"), (Words, "meta:word-count")] { number(w, mark(m, t)); } }
    v.extend(more); Some(v)
}
/// What stands between `<name …>` and `</name>`, the first time.
fn tag(s: &str, n: &str) -> Option<String> { let mut at = 0; loop { let i = at + s[at..].find(&format!("<{n}"))?; let r = &s[i + 1 + n.len()..]; at = i + 1; if !r.starts_with(['>', ' ', '\n', '\r', '\t']) { continue; } let (head, r) = r.split_once('>')?; if head.ends_with('/') { return None; } return Some(plain(r.split_once(&format!("</{n}>"))?.0).trim().to_string()); } }
/// `name="…"`, the first time.
fn mark(s: &str, n: &str) -> Option<String> { let r = s.split_once(&format!("{n}=\""))?.1; Some(plain(r.split_once('"')?.0)) }
/// Without the signs that stand for others.
fn plain(s: &str) -> String { let mut o = String::new(); let mut s = s; while let Some((a, r)) = s.split_once('&') { o += a; let Some((n, t)) = r.split_once(';').filter(|x| x.0.len() < 10 && !x.0.contains([' ', '&'])) else { o.push('&'); s = r; continue }; match n { "amp" => o.push('&'), "lt" => o.push('<'), "gt" => o.push('>'), "quot" => o.push('"'), "apos" => o.push('\''), n => if let Some(c) = n.strip_prefix("#x").map(|h| u32::from_str_radix(h, 16)).or_else(|| n.strip_prefix('#').map(str::parse)).and_then(Result::ok).and_then(char::from_u32) { o.push(c) } } s = t; } o + s }
/// `2026-05-01T10:00:00Z`, also with another zone, or without one: then it is meant as here. In Windows' time.
fn moment(s: &str) -> Option<u64> {
    let n = |a: usize, b: usize| s.get(a..b).and_then(|x| x.parse::<i64>().ok()); let (y, m, d, h, i, e) = (n(0, 4)?, n(5, 7)?, n(8, 10)?, n(11, 13).unwrap_or(0), n(14, 16).unwrap_or(0), n(17, 19).unwrap_or(0)); if !(1700..3000).contains(&y) || !(1..=12).contains(&m) || !(1..=31).contains(&d) { return None; }
    // Days since 1601, counted from March so that the leap day is a year's last.
    let (a, b) = if m < 3 { (y - 1, m + 9) } else { (y, m - 3) }; let days = a * 365 + a / 4 - a / 100 + a / 400 + (b * 153 + 2) / 5 + d - 1 - 584_694; let t = ((days * 24 + h) * 60 + i) * 60 + e; let z = s.get(19..).unwrap_or("").trim_start_matches(|c: char| c == '.' || c.is_ascii_digit());
    let t = if z.starts_with('Z') { t } else if let Some(k) = z.strip_prefix(['+', '-']) { let o = k.get(..2)?.parse::<i64>().ok()? * 3600 + k.get(3..5).and_then(|x| x.parse::<i64>().ok()).unwrap_or(0) * 60; if z.starts_with('+') { t - o } else { t + o } } else { use windows_sys::Win32::Foundation::FILETIME; let u = (t.max(0) * 10_000_000) as u64; let (l, mut g) = (FILETIME { dwLowDateTime: u as u32, dwHighDateTime: (u >> 32) as u32 }, FILETIME { dwLowDateTime: 0, dwHighDateTime: 0 }); if unsafe { windows_sys::Win32::Storage::FileSystem::LocalFileTimeToFileTime(&l, &mut g) } == 0 { return None; } return Some((g.dwHighDateTime as u64) << 32 | g.dwLowDateTime as u64); }; (t > 0).then(|| t as u64 * 10_000_000)
}
/// Some small files out of an archive, by their names. `None` for each that isn't there.
fn take(p: &str, names: &[&str]) -> Option<Vec<Option<String>>> {
    let mut f = open(p)?; let all = f.metadata().ok()?.len(); let back = all.min(66_000); let e = some(&mut f, all - back, back as usize)?; let w = |b: &[u8], i: usize| b.get(i..i + 2).map(|x| u16::from_le_bytes(x.try_into().unwrap()) as usize); let d = |b: &[u8], i: usize| b.get(i..i + 4).map(|x| u32::from_le_bytes(x.try_into().unwrap()) as u64);
    let at = (0..e.len().saturating_sub(21)).rev().find(|i| e[*i..].starts_with(b"PK\x05\x06"))?; let (n, long, from) = (w(&e, at + 10)?, d(&e, at + 12)?, d(&e, at + 16)?); if long > 16 << 20 || from + long > all { return None; } let b = some(&mut f, from, long as usize)?; let mut i = 0; let mut r: Vec<Option<String>> = vec![None; names.len()];
    for _ in 0..n { if b.get(i..i + 4) != Some(b"PK\x01\x02") { break; } let l = w(&b, i + 28)?; if let Some(k) = names.iter().position(|n| b.get(i + 46..i + 46 + l) == Some(n.as_bytes())) { let (how, packed, place) = (w(&b, i + 10)?, d(&b, i + 20)?, d(&b, i + 42)?); r[k] = (|| { if packed > MOST as u64 || w(&b, i + 8)? & 1 != 0 { return None; } let h = some(&mut f, place, 30)?; if !h.starts_with(b"PK\x03\x04") { return None; } let c = some(&mut f, place + 30 + w(&h, 26)? as u64 + w(&h, 28)? as u64, packed as usize)?; let c = match how { 0 => c, 8 => inflate(&c, MOST)?, _ => return None }; Some(String::from_utf8_lossy(&c).into_owned()) })(); } i += 46 + l + w(&b, i + 30)? + w(&b, i + 32)?; } Some(r)
}

/// Unpacks what was packed the usual way (RFC 1951), up to `most`. `None` if it isn't that, or larger.
pub fn inflate(b: &[u8], most: usize) -> Option<Vec<u8>> {
    struct Bits<'a> { b: &'a [u8], at: usize, have: u32, n: u32 }
    impl Bits<'_> { fn get(&mut self, n: u32) -> Option<u32> { while self.n < n { self.have |= (*self.b.get(self.at)? as u32) << self.n; self.at += 1; self.n += 8; } let r = self.have & ((1u32 << n) - 1); self.have >>= n; self.n -= n; Some(r) } }
    /// How many codes there are of each length, and the signs in their order.
    struct Codes { count: [u16; 16], signs: Vec<u16> }
    impl Codes {
        fn new(l: &[u8]) -> Option<Codes> { let mut count = [0u16; 16]; for x in l { count[*x as usize] += 1; } count[0] = 0; let mut left = 1i32; for c in &count[1..] { left = (left << 1) - *c as i32; if left < 0 { return None; } } let mut from = [0u16; 16]; for i in 1..15 { from[i + 1] = from[i] + count[i]; } let mut signs = vec![0u16; l.len()]; for (i, x) in l.iter().enumerate().filter(|x| *x.1 > 0) { signs[from[*x as usize] as usize] = i as u16; from[*x as usize] += 1; } Some(Codes { count, signs }) }
        fn read(&self, b: &mut Bits) -> Option<u32> { let (mut code, mut first, mut at) = (0i32, 0i32, 0i32); for c in &self.count[1..] { code |= b.get(1)? as i32; let c = *c as i32; if code - c < first { return self.signs.get((at + code - first) as usize).map(|s| *s as u32); } at += c; first = (first + c) << 1; code <<= 1; } None }
    }
    const LONG: [(u16, u8); 29] = [(3, 0), (4, 0), (5, 0), (6, 0), (7, 0), (8, 0), (9, 0), (10, 0), (11, 1), (13, 1), (15, 1), (17, 1), (19, 2), (23, 2), (27, 2), (31, 2), (35, 3), (43, 3), (51, 3), (59, 3), (67, 4), (83, 4), (99, 4), (115, 4), (131, 5), (163, 5), (195, 5), (227, 5), (258, 0)];
    let mut i = Bits { b, at: 0, have: 0, n: 0 }; let mut o: Vec<u8> = vec![];
    loop {
        let last = i.get(1)?; let (a, d) = match i.get(2)? {
            0 => { i.have = 0; i.n = 0; let n = i.b.get(i.at..i.at + 4)?; let (n, m) = (u16::from_le_bytes([n[0], n[1]]), u16::from_le_bytes([n[2], n[3]])); if n != !m { return None; } o.extend(i.b.get(i.at + 4..i.at + 4 + n as usize)?); i.at += 4 + n as usize; if o.len() > most { return None; } if last == 1 { return Some(o); } continue; }
            1 => { let mut l = [8u8; 288]; l[144..256].fill(9); l[256..280].fill(7); (Codes::new(&l)?, Codes::new(&[5; 30])?) }
            2 => { let (a, d, n) = (i.get(5)? as usize + 257, i.get(5)? as usize + 1, i.get(4)? as usize + 4); if a > 286 || d > 30 { return None; } let mut l = [0u8; 19]; for k in [16, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1, 15].into_iter().take(n) { l[k] = i.get(3)? as u8; } let c = Codes::new(&l)?; let mut l: Vec<u8> = vec![];
                while l.len() < a + d { match c.read(&mut i)? { s @ 0..=15 => l.push(s as u8), 16 => { let p = *l.last()?; for _ in 0..3 + i.get(2)? { l.push(p); } } 17 => l.resize(l.len() + 3 + i.get(3)? as usize, 0), _ => l.resize(l.len() + 11 + i.get(7)? as usize, 0) } } if l.len() > a + d { return None; } (Codes::new(&l[..a])?, Codes::new(&l[a..])?) }
            _ => return None };
        loop { match a.read(&mut i)? { s @ 0..=255 => o.push(s as u8), 256 => break, s => { let (n, x) = *LONG.get(s as usize - 257)?; let n = n as usize + i.get(x as u32)? as usize; let s = d.read(&mut i)?; if s > 29 { return None; } let back = if s < 4 { s as usize + 1 } else { let x = s / 2 - 1; ((2 + (s as usize & 1)) << x) + i.get(x)? as usize + 1 }; let from = o.len().checked_sub(back)?; for k in 0..n { o.push(o[from + k]); } } } if o.len() > most { return None; } }
        if last == 1 { return Some(o); }
    }
}

/// A PDF's title and author, if they lie open in it. A locked one says nothing.
pub fn pdf(p: &str) -> Option<Known> {
    let f = open(p)?; if f.metadata().ok()?.len() > PDF { return None; } let mut b = vec![]; f.take(PDF).read_to_end(&mut b).ok()?; if find(&b, b"/Encrypt", true).is_some() { return None; } let mut v: Known = vec![];
    // The last list is the one that counts.
    let i = find(&b, b"/Info", true).and_then(|i| { let s = &b[i + 5..(i + 40).min(b.len())]; let s: String = s.iter().map(|c| *c as char).collect(); let mut w = s.split_whitespace(); let (n, g) = (w.next()?.parse::<u32>().ok()?, w.next()?.parse::<u32>().ok()?); let head = format!("{n} {g} obj"); let mut to = b.len(); loop { let i = find(&b[..to], head.as_bytes(), true)?; if i == 0 || !b[i - 1].is_ascii_digit() { return Some(i + head.len()); } to = i; } });
    if let Some(i) = i { let o = &b[i..(i + 8000).min(b.len())]; let o = &o[..find(o, b"endobj", false).unwrap_or(o.len())]; for (w, n) in [(Title, &b"/Title"[..]), (Author, b"/Author"), (Subject, b"/Subject"), (Keywords, b"/Keywords")] { if let Some(s) = find(o, n, false).and_then(|i| words(&o[i + n.len()..])).filter(|s| !s.trim().is_empty()) { v.push((w, Val::T(s))); } } }
    if v.is_empty() { if let Some(i) = find(&b, b"<x:xmpmeta", true) { let s = String::from_utf8_lossy(&b[i..(i + 60_000).min(b.len())]).into_owned(); for (w, n) in [(Title, "dc:title"), (Author, "dc:creator")] { if let Some(t) = s.split_once(&format!("<{n}>")).and_then(|x| x.1.split_once(&format!("</{n}>"))).and_then(|x| tag(x.0, "rdf:li")).filter(|t| !t.is_empty()) { v.push((w, Val::T(t))); } } } } Some(v)
}
fn find(b: &[u8], w: &[u8], back: bool) -> Option<usize> { let mut i = b.windows(w.len()); if back { i.rposition(|x| x == w) } else { i.position(|x| x == w) } }
/// A text in a PDF: in brackets with its own signs, or as numbers.
fn words(b: &[u8]) -> Option<String> {
    let b = &b[b.iter().position(|c| !c.is_ascii_whitespace())?..]; let mut o: Vec<u8> = vec![];
    match b[0] { b'(' => { let (mut i, mut deep) = (1, 0); loop { match *b.get(i)? { b')' if deep == 0 => break, b'\\' => { i += 1; match *b.get(i)? { b'n' => o.push(b'\n'), b'r' | b'\n' => {} b't' => o.push(b' '), c @ b'0'..=b'7' => { let mut n = (c - b'0') as u32; for _ in 0..2 { match b.get(i + 1) { Some(c @ b'0'..=b'7') => { n = n * 8 + (c - b'0') as u32; i += 1; } _ => break } } o.push(n as u8); } c => o.push(c) } } c => { if c == b'(' { deep += 1; } else if c == b')' { deep -= 1; } o.push(c); } } i += 1; } } b'<' if b.get(1) != Some(&b'<') => { let h: Vec<u8> = b[1..].iter().take_while(|c| **c != b'>').filter_map(|c| (*c as char).to_digit(16).map(|d| d as u8)).collect(); o = h.chunks(2).map(|c| c[0] << 4 | c.get(1).unwrap_or(&0)).collect(); } _ => return None }
    Some(if o.starts_with(&[0xfe, 0xff]) { String::from_utf16_lossy(&o[2..].chunks_exact(2).map(|c| u16::from_be_bytes([c[0], c[1]])).collect::<Vec<_>>()) } else if o.starts_with(&[0xef, 0xbb, 0xbf]) { String::from_utf8_lossy(&o[3..]).into_owned() } else { o.iter().map(|c| *c as char).collect() })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn documents_say_what_they_are() {
        assert_eq!(moment("1970-01-01T00:00:00Z"), Some(116_444_736_000_000_000)); assert_eq!(moment("2026-05-01T12:00:00+02:00"), moment("2026-05-01T10:00:00Z")); assert!(moment("2026-02-29").is_some() && moment("yesterday").is_none() && moment("2026-13-01T00:00:00Z").is_none() && moment("2026-05-01T10:00:00.123").is_some());
        assert_eq!(plain("A &amp; B &#x41;&#66; & C &nope; &lt;"), "A & B AB & C  <"); assert_eq!(tag("<dc:titles>x</dc:titles><dc:title xml:lang=\"en\"> Low </dc:title>", "dc:title").as_deref(), Some("Low")); assert!(tag("<dc:title/>", "dc:title").is_none() && tag("<dc:title>", "dc:title").is_none());
        for (a, b) in [(&b"(Tides \\(old\\) (1) \\101)"[..], "Tides (old) (1) A"), (b" <FEFF0041>", "A"), (b"(\xfe\xff\x6e\x2f)", "港")] { assert_eq!(words(a).as_deref(), Some(b)); } assert!(words(b"(never ends").is_none() && words(b"<< /a >>").is_none() && words(b"   ").is_none());
    }
    /// Cut off and bent in every way, it never hangs, grows or falls over.
    #[test]
    fn broken_ones_do_no_harm() {
        let d = std::env::temp_dir().join(format!("kaido papers {}", std::process::id())); std::fs::create_dir_all(&d).unwrap(); let mut x = 12345u32; let mut next = || { x ^= x << 13; x ^= x >> 17; x ^= x << 5; x }; let t = std::time::Instant::now();
        for (n, b) in [("a.docx", &include_bytes!("../samples/letter.docx")[..]), ("a.pdf", include_bytes!("../samples/paper.pdf"))] { let p = d.join(n); for k in 0..400 { let mut b = b.to_vec(); if k % 2 == 0 { b.truncate(next() as usize % b.len()); } for _ in 0..k % 7 { let l = b.len().max(1); if let Some(c) = b.get_mut(next() as usize % l) { *c = next() as u8; } } std::fs::write(&p, &b).unwrap(); let q = p.to_str().unwrap(); let _ = (office(q), pdf(q)); } std::fs::remove_file(&p).unwrap(); } std::fs::remove_dir(&d).unwrap();
        for _ in 0..20_000 { let n = next() as usize % 60; let v: Vec<u8> = (0..n).map(|_| next() as u8).collect(); if let Some(o) = inflate(&v, 5000) { assert!(o.len() <= 5000); } } assert!(t.elapsed().as_secs() < 60);
    }
}

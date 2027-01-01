//! What is in a folder: read, sorted and filtered without ever waiting for Windows' own way of doing it.
use crate::{like::{self, K}, safe::{self, Res, Why, DIR}, words::{self, tr, Lang}};
use windows_sys::Win32::{Foundation::*, Storage::FileSystem::*, System::Time::*};

pub struct Row { pub name: String, pub low: String, /** Where the ending begins in `low`, or its length: asked for so often that it is looked up once. */ dot: u32, key: Vec<u32>, pub size: u64, pub time: i64, /** Made, and opened last. Nothing if that isn't known. */ pub made: i64, pub seen: i64, pub attr: u32, pub link: bool, /** Its name isn't proper text, so it can be seen but not touched. */ pub odd: bool }
impl Row {
    pub fn new(e: &safe::Entry) -> Row {
        // Nearly every name is plain, and that goes far quicker.
        if e.name.iter().all(|c| (32..128).contains(c)) { let name: String = e.name.iter().map(|c| *c as u8 as char).collect(); let mut low = name.clone(); low.make_ascii_lowercase(); return Row { dot: dot(&low), key: plain(low.as_bytes()), low, name, size: e.size, time: e.time, made: e.made, seen: e.seen, attr: e.attr, link: safe::is_link(e.attr, e.tag), odd: false }; }
        let t = String::from_utf16(e.name); let odd = t.is_err() || e.name.iter().any(|c| *c < 32);
        let name = t.unwrap_or_else(|_| String::from_utf16_lossy(e.name));
        let low = name.to_lowercase(); Row { dot: dot(&low), low, key: key(&name), name, size: e.size, time: e.time, made: e.made, seen: e.seen, attr: e.attr, link: safe::is_link(e.attr, e.tag), odd }
    }
    /// Something further below: its name holds the way to it, and it is sorted by what it is called itself.
    pub fn below(dir: &str, name: &str, size: u64, time: i64, attr: u32, tag: u32, odd: bool) -> Row { let all = if dir.is_empty() { name.to_string() } else { format!(r"{dir}\{name}") }; let low = all.to_lowercase(); Row { dot: dot(&low), low, key: key(name), name: all, size, time, made: 0, seen: 0, attr, link: safe::is_link(attr, tag), odd } }
    pub fn dir(&self) -> bool { self.attr & DIR != 0 }
    /// Hidden by Windows itself, such as its own bin on each drive.
    pub fn system(&self) -> bool { self.attr & (FILE_ATTRIBUTE_HIDDEN | FILE_ATTRIBUTE_SYSTEM) == FILE_ATTRIBUTE_HIDDEN | FILE_ATTRIBUTE_SYSTEM }
    pub fn hidden(&self) -> bool { self.attr & FILE_ATTRIBUTE_HIDDEN != 0 }
    /// The name as it is shown: without its ending, if somebody wants that. A name being typed is always whole.
    pub fn called(&self) -> &str { if self.dir() || like::get(K::Ends) == 0 { return &self.name; } let from = self.name.rfind('\\').map_or(0, |i| i + 1); match self.name.rfind('.') { Some(i) if i > from => &self.name[..i], _ => &self.name } }
    pub fn ext(&self) -> &str { if self.dir() { "" } else { &self.low[self.dot as usize..] } }
}
fn dot(low: &str) -> u32 { (low.len() - end(low).len()) as u32 }
/// For sorting the way people count: item 9 comes before item 10.
fn key(s: &str) -> Vec<u32> {
    let (mut o, mut c) = (Vec::with_capacity(s.len() + 2), s.chars().peekable());
    while let Some(x) = c.next() {
        if let Some(d) = x.to_digit(10) { let mut v = d as u64; while let Some(d) = c.peek().and_then(|c| c.to_digit(10)) { v = v.saturating_mul(10).saturating_add(d as u64); c.next(); } o.extend(['0' as u32, (v >> 32) as u32, v as u32]); }
        else { o.extend(x.to_lowercase().map(|c| c as u32)); }
    }
    o
}
/// The same for plain small letters.
fn plain(b: &[u8]) -> Vec<u32> {
    let (mut o, mut i) = (Vec::with_capacity(b.len() + 4), 0);
    while i < b.len() { let c = b[i]; i += 1; if c.is_ascii_digit() { let mut v = (c - b'0') as u64; while i < b.len() && b[i].is_ascii_digit() { v = v.saturating_mul(10).saturating_add((b[i] - b'0') as u64); i += 1; } o.extend_from_slice(&['0' as u32, (v >> 32) as u32, v as u32]); } else { o.push(c as u32); } } o
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum By { Name, Kind, Time, Size, /** When it was made and opened last, its ending, and what Windows notes about it. */ Made, Seen, End, Marks }
/// Hidden, read-only and the like, in words.
pub fn marks(a: u32) -> String { let v: Vec<&str> = [(FILE_ATTRIBUTE_READONLY, tr("Read-only||of a file")), (FILE_ATTRIBUTE_HIDDEN, tr("Hidden||of a file")), (FILE_ATTRIBUTE_SYSTEM, tr("System||of a file: it belongs to Windows")), (FILE_ATTRIBUTE_COMPRESSED, tr("Compressed||of a file")), (FILE_ATTRIBUTE_ENCRYPTED, tr("Encrypted||of a file")), (crate::look::AWAY, tr("Only online||of a file in a cloud"))].into_iter().filter(|m| a & m.0 != 0).map(|m| m.1).collect(); v.join(", ") }
/// Reads a folder. Also says where it really is.
/// The third is there when only a part of it could be read. If nothing could, that is an error, never an empty folder.
pub fn read(path: &str) -> Res<(String, Vec<Row>, Option<Why>)> { read_on(path).map(|r| r.0) }
/// And which drive it was read from.
#[allow(clippy::type_complexity)]
pub fn read_on(path: &str) -> Res<((String, Vec<Row>, Option<Why>), Option<crate::bin::Card>)> {
    let h = safe::follow(path)?;
    let real = safe::real(&h)?;
    let mut v = vec![]; let card = crate::bin::card_in(&h, &real);
    let no = like::get(K::Hidden) == 1; let r = safe::list(&h, |e| { let r = Row::new(&e); if !r.system() && !(no && r.hidden()) && !crate::bin::ours(&real, &r.name) { v.push(r); } }); let torn = match r { Err(w) if w.torn() && !v.is_empty() => Some(w), r => { r?; None } };
    Ok(((real, v, torn), card))
}
const SHOWN: u32 = FILE_ATTRIBUTE_READONLY | FILE_ATTRIBUTE_HIDDEN | FILE_ATTRIBUTE_SYSTEM | FILE_ATTRIBUTE_COMPRESSED | FILE_ATTRIBUTE_ENCRYPTED | crate::look::AWAY;
/// Folders first, whatever it is sorted by, unless somebody wants them mixed.
pub fn sort(v: &mut [Row], by: By, down: bool) {
    let turn = |o: std::cmp::Ordering| if down { o.reverse() } else { o };
    let mixed = like::get(K::First) == 1; v.sort_unstable_by(|a, b| if mixed { std::cmp::Ordering::Equal } else { b.dir().cmp(&a.dir()) }.then_with(|| match by { By::Name => turn(a.key.cmp(&b.key)), By::Kind => turn(a.ext().cmp(b.ext())), By::Time => turn(a.time.cmp(&b.time)), By::Size => turn(a.size.cmp(&b.size)), By::Made => turn(a.made.cmp(&b.made)), By::Seen => turn(a.seen.cmp(&b.seen)), By::End => turn(a.ext().cmp(b.ext())), By::Marks => turn((a.attr & SHOWN).cmp(&(b.attr & SHOWN))) }).then_with(|| a.key.cmp(&b.key)).then_with(|| a.name.cmp(&b.name)));
}
/// Every word has to be in the name. A word like .png or *.png is a kind of file.
pub fn sift(v: &[Row], ask: &str) -> Vec<u32> {
    let ask = ask.to_lowercase(); let words: Vec<&str> = ask.split_whitespace().collect();
    v.iter().enumerate().filter(|(_, r)| words.iter().all(|w| { let k = w.strip_prefix('*').unwrap_or(w); if k.len() > 1 && k.starts_with('.') { !r.dir() && r.low.ends_with(k) } else { r.low.contains(k) } })).map(|(i, _)| i as u32).collect()
}

// ---- words for people ----

/// As Windows writes it, digit for digit: in steps of 1,024 and never rounded up. So a file has the same size here, in Explorer and on most pages it is sent to.
pub fn size(n: u64) -> String {
    if n < 1024 { return fill!("{n} B||size", n = n); } let (mut u, mut i) = (1u64 << 10, 0); while n / u >= 1000 && i < 4 { u <<= 10; i += 1; } let h = (n as u128 * 100 / u as u128) as u64; let v = match h { 0..1000 => words::hundredth(h as f64 / 100.0), 1000..10000 => words::tenth((h / 10) as f64 / 10.0), _ => (h / 100).to_string() };
    match i { 0 => fill!("{n} KB||size", n = v), 1 => fill!("{n} MB||size", n = v), 2 => fill!("{n} GB||size", n = v), 3 => fill!("{n} TB||size", n = v), _ => fill!("{n} PB||size", n = v) }
}
pub fn number(n: u64) -> String { let s = n.to_string(); let gap = match words::lang() { Lang::De | Lang::Es => '.', Lang::Ru => '\u{a0}', _ => ',' }; let mut o = String::new(); for (i, c) in s.chars().enumerate() { if i > 0 && (s.len() - i) % 3 == 0 { o.push(gap); } o.push(c); } o }
pub fn files(n: u64) -> String { count!("{n} files", n) }
pub fn folders(n: u64) -> String { count!("{n} folders", n) }
/// Files and folders together.
pub fn things(n: u64) -> String { count!("{n} things", n) }
fn local(t: i64) -> Option<SYSTEMTIME> { unsafe { if t <= 0 { return None; } let (mut u, mut s) = (std::mem::zeroed(), std::mem::zeroed()); let f = FILETIME { dwLowDateTime: t as u32, dwHighDateTime: (t >> 32) as u32 }; (FileTimeToSystemTime(&f, &mut u) != 0 && SystemTimeToTzSpecificLocalTime(std::ptr::null(), &u, &mut s) != 0).then_some(s) } }
/// The day alone, the same in every language.
pub fn date(t: i64) -> String { local(t).map_or(String::new(), |s| format!("{:04}-{:02}-{:02}", s.wYear, s.wMonth, s.wDay)) }
pub fn from_unix(s: u64) -> i64 { s as i64 * 10_000_000 + 116_444_736_000_000_000 }
/// A day with its year and the time, in numbers only. It needs the least room.
pub fn whole(t: i64) -> String { local(t).map_or(String::new(), |d| format!("{:04}-{:02}-{:02} {:02}:{:02}", d.wYear, d.wMonth, d.wDay, d.wHour, d.wMinute)) }
/// As `day`, or in numbers where `room` is too narrow for the longest one in words: then all in a column look the same.
pub fn day_in(t: i64, now: i64, room: i32, wide: impl FnOnce(&str) -> i32) -> String { let (Some(d), Some(n)) = (local(t), local(now)) else { return String::new() }; let near = local(now - 864_000_000_000).is_some_and(|y| (y.wYear, y.wMonth, y.wDay) == (d.wYear, d.wMonth, d.wDay)) || (n.wYear, n.wMonth, n.wDay) == (d.wYear, d.wMonth, d.wDay); if like::get(K::Dates) == 1 || near || wide(&longest()) <= room { day(t, now) } else { whole(t) } }
/// The longest a day gets in this language.
pub fn longest() -> String { (1..=12).map(|m| written(&SYSTEMTIME { wYear: 2028, wMonth: m, wDay: 28, wHour: 20, wMinute: 8, wDayOfWeek: 0, wSecond: 0, wMilliseconds: 0 })).max_by_key(|s| s.chars().count()).unwrap_or_default() }
pub fn day(t: i64, now: i64) -> String {
    let (Some(d), Some(n)) = (local(t), local(now)) else { return String::new() };
    let same = |a: &SYSTEMTIME, b: &SYSTEMTIME| (a.wYear, a.wMonth, a.wDay) == (b.wYear, b.wMonth, b.wDay);
    if like::get(K::Dates) == 1 { return whole(t); }
    let clock = format!("{:02}:{:02}", d.wHour, d.wMinute);
    if same(&d, &n) { return fill!("Today, {t}", t = clock); }
    if local(now - 864_000_000_000).is_some_and(|y| same(&d, &y)) { return fill!("Yesterday, {t}", t = clock); }
    written(&d)
}
fn written(d: &SYSTEMTIME) -> String {
    let m = [words::key("January||in a date"), words::key("February||in a date"), words::key("March||in a date"), words::key("April||in a date"), words::key("May||in a date"), words::key("June||in a date"), words::key("July||in a date"), words::key("August||in a date"), words::key("September||in a date"), words::key("October||in a date"), words::key("November||in a date"), words::key("December||in a date")][(d.wMonth as usize - 1).min(11)]; let m = tr(m);
    fill!("{d} {m} {y}, {t}||day, month, year, time", d = d.wDay, m = m, y = d.wYear, t = format!("{:02}:{:02}", d.wHour, d.wMinute))
}
#[derive(Clone, Copy, PartialEq)]
pub enum Sort { Folder, Picture, Film, Sound, Text, Code, Packed, Program, Making, Other }
pub fn kind(r: &Row) -> (Sort, String) {
    if r.link { return (if r.dir() { Sort::Folder } else { Sort::Other }, tr("Link||kind of file").into()); }
    if r.dir() { return (Sort::Folder, tr("Folder||kind of file").into()); }
    of(r.ext())
}
/// What sort of file it is, from its name in small letters.
pub fn word_of(low: &str) -> String { of(low.rsplit_once('.').filter(|x| !x.0.is_empty()).map_or("", |x| x.1)).1 }
pub fn kind_of(low: &str) -> Sort { sort_of(end(low)) }
/// The ending of a name or a path, already in small letters.
pub fn end(low: &str) -> &str { low.rsplit('\\').next().unwrap_or("").rsplit_once('.').filter(|x| !x.0.is_empty()).map_or("", |x| x.1) }
/// The same from its ending alone.
/// Whether its kind has a word of its own. Without one the ending is part of the word already.
pub fn is_known(e: &str) -> bool { sorted(e).1.is_some() }
pub fn sort_of(e: &str) -> Sort { sorted(e).0 }
fn of(e: &str) -> (Sort, String) { match sorted(e) { (s, Some(w)) => (s, tr(w).into()), (s, None) => (s, fill!("{e} file||kind of file, such as XYZ", e = e.to_uppercase().chars().take(12).collect::<String>())) } }
fn sorted(e: &str) -> (Sort, Option<&'static str>) {
    let (s, w) = match e {
        "png" | "jpg" | "jpeg" | "gif" | "webp" | "bmp" | "tif" | "tiff" | "avif" | "heic" | "svg" | "ico" | "psd" | "kra" | "exr" | "tga" | "hdr" | "jfif" | "jxl" | "heif" | "dds" | "cr2" | "cr3" | "nef" | "arw" | "dng" | "raf" | "orf" | "rw2" => (Sort::Picture, words::key("Picture||kind of file")),
        "mp4" | "mkv" | "webm" | "mov" | "avi" | "m4v" | "wmv" | "mpg" | "mpeg" | "m2ts" | "mts" | "3gp" | "3g2" | "flv" | "f4v" | "rmvb" | "divx" | "mxf" | "vob" | "ogv" | "m2v" | "asf" => (Sort::Film, words::key("Video||kind of file")), "mp3" | "flac" | "wav" | "ogg" | "opus" | "m4a" | "aac" | "wma" => (Sort::Sound, words::key("Sound||kind of file")),
        "txt" | "md" | "log" => (Sort::Text, words::key("Text||kind of file")), "pdf" => (Sort::Text, words::key("PDF||kind of file")), "doc" | "docx" | "odt" | "rtf" | "epub" | "pptx" | "odp" => (Sort::Text, words::key("Document||kind of file")), "xlsx" | "xls" | "csv" | "ods" => (Sort::Text, words::key("Table||kind of file")),
        "rs" | "py" | "js" | "mjs" | "ts" | "tsx" | "jsx" | "cpp" | "c" | "h" | "hpp" | "cs" | "java" | "kt" | "html" | "css" | "sh" | "ps1" | "bat" | "cmd" | "lua" => (Sort::Code, words::key("Code||kind of file")), "json" | "toml" | "yaml" | "yml" | "xml" | "ini" | "cfg" => (Sort::Code, words::key("Settings||kind of file")),
        "zip" | "7z" | "rar" | "gz" | "tar" | "xz" | "zst" | "iso" | "jar" | "shoko" => (Sort::Packed, words::key("Packed||kind of file")), "exe" | "msi" => (Sort::Program, words::key("Program||kind of file")), "dll" | "sys" => (Sort::Program, words::key("Program part||kind of file")), "lnk" => (Sort::Program, words::key("Shortcut||kind of file")), "apk" => (Sort::Program, words::key("Android app||kind of file")),
        "uasset" => (Sort::Making, words::key("Unreal asset||kind of file")), "umap" => (Sort::Making, words::key("Unreal map||kind of file")), "blend" => (Sort::Making, words::key("Blender||kind of file")), "fbx" | "obj" | "glb" | "gltf" | "stl" => (Sort::Making, words::key("3D model||kind of file")), "" => (Sort::Other, words::key("File||kind of file")),
        _ => return (Sort::Other, None),
    };
    (s, Some(w))
}

#[cfg(test)]
mod tests {
    use super::*;
    fn row(n: &str, attr: u32, size: u64) -> Row { Row::new(&safe::Entry { name: &n.encode_utf16().collect::<Vec<_>>(), size, disk: size, time: size as i64, made: 0, seen: 0, attr, tag: 0, id: 0 }) }
    #[test]
    fn sorts_and_sifts() {
        let mut v: Vec<Row> = ["item 10.png", "Item 9.PNG", "b", "写真 2.txt", "item 1.txt", "png notes.md"].iter().enumerate().map(|(i, n)| row(n, if *n == "b" { DIR } else { 0 }, i as u64)).collect();
        sort(&mut v, By::Name, false); assert_eq!(v.iter().map(|r| r.name.as_str()).collect::<Vec<_>>(), ["b", "item 1.txt", "Item 9.PNG", "item 10.png", "png notes.md", "写真 2.txt"]);
        sort(&mut v, By::Size, true); assert_eq!(v[0].name, "b"); assert_eq!(v[1].name, "png notes.md");
        assert_eq!((sift(&v, ".png").len(), sift(&v, "*.PNG item").len(), sift(&v, "png").len(), sift(&v, "写真").len(), sift(&v, "").len(), sift(&v, ".").len()), (2, 2, 3, 1, 6, 5));
        assert_eq!((size(999), size(1024), size(296_200_000_000), size(9_519_000_000), number(405421), files(1)), ("999 B".into(), "1.00 KB".into(), "275 GB".into(), "8.86 GB".into(), "405,421".into(), "1 file".to_string()));
        assert_eq!([1023, 1023 << 10, 95 << 19, u64::MAX].map(size), ["1023 B", "0.99 MB", "47.5 MB", "16383 PB"].map(String::from));
        let now = from_unix(1_798_200_000); assert!(day(now, now).starts_with("Today") && day(now - 864_000_000_000, now).starts_with("Yesterday") && day(0, now).is_empty());
        // The year is always there (asked for on 2026-12-31), in a narrow column in numbers.
        let old = now - 20 * 864_000_000_000; let (w, n) = (day(old, now), whole(old)); assert!(w.contains(" 2026, ") && w.ends_with(&n[11..]), "{w}"); assert!(day(now - 800 * 864_000_000_000, now).contains(" 2024, ")); let wide = |s: &str| s.chars().count() as i32; assert_eq!((day_in(old, now, 40, wide), day_in(old, now, 20, wide), day_in(now, now, 5, wide), day_in(0, now, 40, wide)), (w, n, day(now, now), String::new()));
        assert!(key("99999999999999999999999999") > key("5"));
        // The quick way for plain names says the same as the other one.
        let mut x = 88172645463325252u64; let mut r = |n: u64| { x ^= x << 13; x ^= x >> 7; x ^= x << 17; x % n }; for _ in 0..5000 { let n: String = (0..1 + r(30)).map(|_| b"aZ. 0123456789_-~"[r(17) as usize] as char).collect(); let w = row(&n, 0, 1); assert!(w.key == key(&n) && w.low == n.to_lowercase() && w.name == n && w.ext() == end(&n.to_lowercase()), "{n}"); }
    }
}

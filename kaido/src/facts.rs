//! What there is to know about one file or folder: when it was taken, how long it plays, who made it, what is in it. One place for the box at
//! the mouse, the panel and Properties; each takes as much of it as it has room for.
//!
//! Files come from anywhere, and much of this is read by code that Windows or a program brought along for its kind. So none of it happens
//! in here: the helper for pictures (`snaps.rs`) is asked, and whatever hangs or falls in there costs the facts of that one file. What lies only
//! in a cloud is never opened. Nothing of it is written down or sent, and the place where a picture was taken is only told in Properties.
use crate::{list::{self, number, size}, look::AWAY, others::{In, Out}, pics, safe::{self, wide, DIR}, snaps::{Maker as Helper, Told}, space::{self, Live}, words::{self, tr}, work::Wake};
use std::{collections::{HashMap, HashSet}, fs::File, io::{Read, Seek, SeekFrom}, os::windows::fs::OpenOptionsExt, sync::{atomic::Ordering::*, Arc, Condvar, Mutex}, time::{Duration, Instant}};

macro_rules! whats { ($($n:ident),*) => { #[derive(Clone, Copy, PartialEq, Eq, Debug)] pub enum What { $($n),* } impl What { const ALL: &'static [What] = &[$(What::$n),*]; } } }
whats!(Made, Changed, Seen, Attr, Disk, Names, Owner, From, /* pictures */ Wide, High, Depth, Dots, Taken, Maker, Model, Lens, FNumber, Shutter, Iso, Focal, Focal35, Bias, Flash, North, East, Above, With,
    /* films and music */ Length, FrameW, FrameH, Frames, VideoRate, AllRate, Codec, SoundRate, Hertz, Channels, Bits, SoundKind, Title, Artist, Album, AlbumArtist, Track, Genre, Year, Composer,
    /* documents */ Author, LastAuthor, Pages, Slides, Words, Written, Saved, Subject, Keywords, Comment, Company, /* programs */ Describes, Version, Product, Rights, Original, Machine, Signed, Signer,
    /* in it */ Files, Folders, Bytes, Packed, Biggest, BiggestSize, Newest, Partly, Locked, /* links */ Leads, Given, /* text */ Lines, Signs, Code, Ends);
use What::*;
#[derive(Clone, PartialEq, Debug)]
pub enum Val { N(u64), D(f64), T(String) }
pub type Known = Vec<(What, Val)>;
/// What is asked about. The signature has a question of its own: a large program has to be read whole for it.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Of { File, Folder, Signature }
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub struct Key { pub path: String, pub time: i64, pub size: u64, pub of: Of }
/// How much of it: for the box at the mouse, for the panel, or all.
pub const FEW: u8 = 0; pub const MORE: u8 = 1; pub const ALL: u8 = 2;

pub fn n(k: &Known, w: What) -> Option<u64> { k.iter().find(|f| f.0 == w).and_then(|f| match &f.1 { Val::N(n) => Some(*n), _ => None }) }
fn d(k: &Known, w: What) -> Option<f64> { k.iter().find(|f| f.0 == w).and_then(|f| match &f.1 { Val::D(n) if n.is_finite() => Some(*n), _ => None }) }
pub fn t(k: &Known, w: What) -> Option<String> { k.iter().find(|f| f.0 == w).and_then(|f| match &f.1 { Val::T(s) if !s.is_empty() => Some(s.clone()), _ => None }) }
fn when(k: &Known, w: What) -> Option<i64> { n(k, w).map(|n| n as i64).filter(|n| *n > 0) }

// ---- asked from behind the window ----

#[derive(Default)]
struct Shared { wants: Vec<(Key, u32)>, doing: Option<Key>, /** What is being looked at is still wanted. */ still: bool, done: Vec<(Key, Known)>, over: bool, hand: bool }
pub struct Facts { s: Arc<(Mutex<Shared>, Condvar)>, have: HashMap<Key, (Arc<Known>, u64, Instant)>, turn: u64, wake: Wake }
/// So many are kept, for the way back to what one has just seen.
const KEPT: usize = 300;
impl Facts {
    pub fn new(wake: Wake) -> Facts { Facts { s: Default::default(), have: HashMap::new(), turn: 0, wake } }
    pub fn get(&mut self, k: &Key) -> Option<Arc<Known>> { self.turn += 1; let t = self.turn; self.have.get_mut(k).map(|h| { h.1 = t; h.0.clone() }) }
    /// What is wanted now, the first one first, each with what Windows notes about it. Whatever was wanted before and isn't among it doesn't matter any more.
    pub fn wish(&mut self, v: Vec<(Key, u32)>) {
        let v: Vec<_> = v.into_iter().filter(|k| !self.have.contains_key(&k.0)).collect(); let mut s = self.s.0.lock().unwrap(); s.still = s.doing.as_ref().is_some_and(|d| v.iter().any(|k| k.0 == *d)); let v: Vec<_> = v.into_iter().filter(|k| s.doing.as_ref() != Some(&k.0) && !s.done.iter().any(|d| d.0 == k.0)).collect();
        s.wants = v; if s.wants.is_empty() || s.over { return; }
        if !s.hand { s.hand = true; let (all, wake) = (self.s.clone(), self.wake.clone()); std::thread::spawn(move || hand(&all, &wake)); } drop(s); self.s.1.notify_all();
    }
    pub fn take(&mut self) -> bool {
        let v = std::mem::take(&mut self.s.0.lock().unwrap().done); let any = !v.is_empty(); for (k, f) in v { self.turn += 1; self.have.insert(k, (Arc::new(f), self.turn, Instant::now())); }
        if self.have.len() > KEPT { let mut t: Vec<u64> = self.have.values().map(|h| h.1).collect(); t.sort_unstable(); let old = t[t.len() - KEPT * 3 / 4]; self.have.retain(|_, h| h.1 >= old); } any
    }
    /// What a folder holds can have changed without its own time changing: after a while it is counted again when somebody comes back to it.
    pub fn old(&mut self, k: &Key) { if k.of == Of::Folder && self.have.get(k).is_some_and(|h| h.2.elapsed().as_secs() >= 10) { self.have.remove(k); } }
    pub fn busy(&self) -> bool { let s = self.s.0.lock().unwrap(); !s.wants.is_empty() || s.doing.is_some() }
    pub fn forget(&mut self) { self.wish(vec![]); self.have = HashMap::new(); }
    pub fn end(&mut self) { let mut s = self.s.0.lock().unwrap(); s.over = true; s.wants.clear(); drop(s); self.s.1.notify_all(); }
}
/// Somebody wants something else by now.
fn passed(s: &(Mutex<Shared>, Condvar)) -> bool { let g = s.0.lock().unwrap(); g.over || !g.still }
fn hand(s: &(Mutex<Shared>, Condvar), wake: &Wake) {
    let mut it: Option<Helper> = None;
    loop {
        let (k, attr) = { let mut g = s.0.lock().unwrap(); g.doing = None; let idle = Instant::now(); loop { if g.over { g.hand = false; drop(g); if let Some(m) = it { m.end(); } return; } if !g.wants.is_empty() { let w = g.wants.remove(0); g.doing = Some(w.0.clone()); g.still = true; break w; } g = s.1.wait_timeout(g, pics::left(idle)).unwrap().0; if g.wants.is_empty() && pics::left(idle).is_zero() { g.hand = false; drop(g); if let Some(m) = it { m.end(); } return; } } };
        // A folder is counted here: only names and sizes are read, none of anybody's code runs for it.
        let f = if k.of == Of::Folder { let mut f = if attr & AWAY != 0 { vec![] } else { folder(&k.path, s) }; if passed(s) && n(&f, Partly) == Some(1) { continue; } f.extend(base(&k.path, attr)); Some(f) } else { ask(&mut it, &k, attr, s) };
        let Some(f) = f else { continue }; let mut g = s.0.lock().unwrap(); g.done.push((k, f)); drop(g); wake();
    }
}
/// As long as this may take for a folder before it says "more than".
const COUNT: Duration = Duration::from_millis(if cfg!(test) { 5000 } else { 1500 });
fn folder(p: &str, s: &(Mutex<Shared>, Condvar)) -> Known {
    // Not waited for: a drive far away can take its time with a single list.
    let l = Arc::new(Live::default()); let (m, q) = (l.clone(), p.to_string()); std::thread::spawn(move || space::run(&[q], false, &m)); let t = Instant::now(); while !l.done.load(Acquire) && t.elapsed() < COUNT && !passed(s) { std::thread::sleep(Duration::from_millis(5)); }
    // What nobody may look into isn't in it: then it is more than that.
    let whole = l.done.load(Acquire) && l.shut.load(Relaxed) + l.torn.load(Relaxed) == 0; l.stop.store(true, Release); let mut v = counted(&l); if !whole { v.push((Partly, Val::N(1))); } v
}
/// What a count says, finished or not.
pub fn counted(l: &Live) -> Known {
    let g = |a: &std::sync::atomic::AtomicU64| Val::N(a.load(Relaxed)); let mut v = vec![(Files, g(&l.files)), (Folders, g(&l.folders)), (Bytes, g(&l.bytes))]; if !l.mute.load(Relaxed) { v.push((Disk, g(&l.disk))); }
    let b = l.big.lock().unwrap().clone(); if b.0 > 0 { v.extend([(Biggest, Val::T(b.1)), (BiggestSize, Val::N(b.0))]); } let t = l.fresh.load(Relaxed); if t > 0 { v.push((Newest, Val::N(t as u64))); } v
}
/// How long the helper may take.
#[cfg(not(test))] fn longest(of: Of) -> Duration { Duration::from_secs(if of == Of::Signature { 90 } else { 8 }) }
/// The facts from the helper. None: nobody wants them any more, or something is to be deleted that it may hold open.
#[cfg(not(test))]
fn ask(it: &mut Option<Helper>, k: &Key, attr: u32, s: &(Mutex<Shared>, Condvar)) -> Option<Known> {
    use std::sync::mpsc::RecvTimeoutError; use crate::{problem_list::Problem, problems::{note, Detail}}; let mut again = true;
    loop {
        let old = it.is_some() && std::mem::take(&mut again); pics::begin(); let t = Instant::now(); if it.is_none() { *it = Helper::start(); } let b = Out::default().n(Told::FACTS).n((k.of == Of::Signature) as u32).n(attr).s(&k.path);
        if !it.as_mut().is_some_and(|m| b.send(&mut m.to)) { pics::done(); if let Some(m) = it.take() { m.end(); } if old { continue; } note(Problem::Pictures, Detail::None); return Some(vec![]); }
        enum End { Good(Known), Fell, Late, Aside, Passed }
        let e = loop { match it.as_ref().unwrap().said.recv_timeout(Duration::from_millis(5)) { Ok(Told::Facts(f)) => break End::Good(f), Ok(Told::Pic(_)) => break End::Fell, Err(RecvTimeoutError::Disconnected) => break End::Fell, Err(_) => { let e = t.elapsed(); if pics::held() && e > Duration::from_millis(40) { break End::Aside; } if e > longest(k.of) { break End::Late; } if e > Duration::from_millis(600) && passed(s) { break End::Passed; } } } };
        if !matches!(e, End::Good(_)) { it.take().unwrap().end(); } pics::done();
        match e { End::Good(f) => return Some(f), End::Passed => return None, End::Aside => {} End::Fell if old => {} End::Fell | End::Late => { if !s.0.lock().unwrap().over { note(Problem::Pictures, Detail::None); } return Some(vec![]); } }
    }
}
/// Tests have no program that could be started for it.
#[cfg(test)]
fn ask(_: &mut Option<Helper>, k: &Key, attr: u32, _: &(Mutex<Shared>, Condvar)) -> Option<Known> { unsafe { let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_APARTMENTTHREADED); } Some(heard(&said(&gather(&k.path, attr, k.of == Of::Signature)).0).unwrap()) }

// ---- on the way ----

pub fn said(k: &Known) -> Out { let mut o = Out::default().n(Told::FACTS).n(k.len() as u32); for (w, v) in k { o = o.n(*w as u32); o = match v { Val::N(n) => o.n(0).n(*n as u32).n((n >> 32) as u32), Val::D(d) => { let b = d.to_bits(); o.n(1).n(b as u32).n((b >> 32) as u32) } Val::T(s) => o.n(2).s(s) }; } o }
/// The helper's answer isn't trusted: what isn't understood is left out, and every text is made harmless.
pub fn heard(b: &[u8]) -> Option<Known> {
    let mut i = In(b); if i.n()? != Told::FACTS { return None; } let many = i.n()?.min(200); let mut v: Known = vec![];
    for _ in 0..many { let w = What::ALL.get(i.n()? as usize).copied(); let x = match i.n()? { 0 => Val::N(i.n()? as u64 | (i.n()? as u64) << 32), 1 => Val::D(f64::from_bits(i.n()? as u64 | (i.n()? as u64) << 32)), 2 => Val::T(clean(&i.s()?)), _ => return None }; if let Some(w) = w { if !v.iter().any(|f| f.0 == w) { v.push((w, x)); } } } Some(v)
}
/// One line, not endless, and without signs that turn the direction of writing around.
fn clean(s: &str) -> String { let mut o = String::new(); for c in s.chars().take(600) { if c.is_control() { if !o.ends_with(' ') { o.push(' '); } } else if !matches!(c, '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2060}'..='\u{206f}' | '\u{feff}') { o.push(c); } } o.trim().to_string() }

// ---- the side of the helper ----

/// What it needs from a library of Windows, looked for when it is needed: Kaidō itself starts without them.
unsafe fn late(dll: &str, f: &std::ffi::CStr) -> Option<unsafe extern "system" fn() -> isize> { unsafe { use windows_sys::Win32::System::LibraryLoader::*; let l = LoadLibraryExW(wide(dll).as_ptr(), std::ptr::null_mut(), LOAD_LIBRARY_SEARCH_SYSTEM32); if l.is_null() { return None; } GetProcAddress(l, f.as_ptr() as _) } }
/// An answer to what Kaidō asked.
pub fn answer(mut i: In) -> Out { let f = (|| { let (sign, attr, p) = (i.n()? != 0, i.n()?, i.s()?); Some(gather(&p, attr, sign)) })().unwrap_or_default(); said(&f) }
fn gather(p: &str, attr: u32, sign: bool) -> Known {
    let attr = safe::facts(p).map_or(attr, |f| f.attr | attr); if sign { return if attr & AWAY != 0 { vec![] } else { signature(p) }; }
    let mut v = base(p, attr); if attr & (AWAY | DIR) != 0 { return v; } let low = p.to_lowercase(); let end = list::end(&low); let sort = list::sort_of(end);
    use list::Sort as S; if !matches!(end, "txt" | "md" | "log" | "iso" | "url") && sort != S::Code { unsafe { properties(p, &mut v); } }
    match sort { S::Picture if n(&v, Wide).is_none() => if let Some((w, h)) = unsafe { measures(p) } { v.extend([(Wide, Val::N(w as u64)), (High, Val::N(h as u64))]); }, S::Program if matches!(end, "exe" | "dll" | "sys") => if let Some(m) = machine(p) { v.push((Machine, Val::N(m as u64))); }, _ => {} }
    // Without a program for the kind Windows gives the file's own times for these, which isn't what is meant.
    for (w, own) in [(Written, Made), (Saved, Changed)] { if matches!(sort, S::Packed) || n(&v, w).zip(n(&v, own)).is_some_and(|(a, b)| a.abs_diff(b) < 20_000_000) { v.retain(|f| f.0 != w); } }
    // What a document says itself goes before what Windows made of it.
    let paper = match end { "pdf" => crate::papers::pdf(p), "docx" | "docm" | "dotx" | "xlsx" | "xlsm" | "pptx" | "pptm" | "ppsx" | "odt" | "ods" | "odp" | "odg" => crate::papers::office(p), _ => None }; if let Some(k) = paper { v.retain(|f| !k.iter().any(|x| x.0 == f.0)); v.extend(k); }
    match end { "pdf" => if let Some(k) = pages(p) { v.push((Pages, Val::N(k as u64))); }, "zip" | "jar" | "apk" | "epub" => { v.extend(zip(p).unwrap_or_default()); } "tar" => v.extend(tar(p).unwrap_or_default()), "url" => if let Some(s) = address(p) { v.push((Leads, Val::T(s))); }, "lnk" => if n(&v, Leads).is_none() { if let Some(q) = crate::setup::leads_to(std::path::Path::new(p)) { v.retain(|f| f.0 != Leads); v.push((Leads, Val::T(q))); } }, _ => {} }
    if end == "epub" { v.retain(|f| !matches!(f.0, Files | Folders | Bytes | Packed | Biggest | BiggestSize | Locked)); }
    if matches!(sort, S::Text | S::Code) && !matches!(end, "pdf" | "docx" | "doc" | "odt" | "rtf" | "epub" | "pptx" | "odp" | "xlsx" | "xls" | "ods") || end.is_empty() { v.extend(text(p).unwrap_or_default()); } v
}
/// What the drive itself notes about it. Nothing is read from the file, so nothing is fetched from a cloud either.
fn base(p: &str, attr: u32) -> Known { unsafe {
    use windows_sys::Win32::{Foundation::*, Security::{Authorization::*, *}, Storage::FileSystem::*}; let mut v: Known = vec![];
    if let Some(f) = safe::facts(p) { v.extend([(Made, Val::N(f.made.max(0) as u64)), (Changed, Val::N(f.changed.max(0) as u64)), (Attr, Val::N(f.attr as u64))]); if f.link { if let Ok(q) = std::fs::read_link(safe::far(p)) { v.push((Leads, Val::T(safe::plain(&q.to_string_lossy())))); } } }
    let w = wide(&safe::far(p)); let mut h = CreateFileW(w.as_ptr(), FILE_READ_ATTRIBUTES | READ_CONTROL, 7, std::ptr::null(), OPEN_EXISTING, FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT, std::ptr::null_mut()); if h == INVALID_HANDLE_VALUE { h = CreateFileW(w.as_ptr(), FILE_READ_ATTRIBUTES, 7, std::ptr::null(), OPEN_EXISTING, FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT, std::ptr::null_mut()); } if h == INVALID_HANDLE_VALUE { return v; }
    let mut b: BY_HANDLE_FILE_INFORMATION = std::mem::zeroed(); if GetFileInformationByHandle(h, &mut b) != 0 { v.push((Seen, Val::N((b.ftLastAccessTime.dwHighDateTime as u64) << 32 | b.ftLastAccessTime.dwLowDateTime as u64))); if b.dwFileAttributes & DIR == 0 { v.push((Names, Val::N(b.nNumberOfLinks as u64))); } }
    let mut s: FILE_STANDARD_INFO = std::mem::zeroed(); if b.dwFileAttributes & DIR == 0 && GetFileInformationByHandleEx(h, FileStandardInfo, &mut s as *mut _ as _, size_of::<FILE_STANDARD_INFO>() as u32) != 0 { v.push((Disk, Val::N(crate::room::whole(s.AllocationSize.max(0) as u64, 512)))); }
    let (mut who, mut sd): (PSID, PSECURITY_DESCRIPTOR) = (std::ptr::null_mut(), std::ptr::null_mut()); if GetSecurityInfo(h, SE_FILE_OBJECT, OWNER_SECURITY_INFORMATION, &mut who, std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null_mut(), &mut sd) == 0 { let (mut a, mut d, mut an, mut dn, mut kind) = ([0u16; 256], [0u16; 256], 256, 256, 0); if LookupAccountSidW(std::ptr::null(), who, a.as_mut_ptr(), &mut an, d.as_mut_ptr(), &mut dn, &mut kind) != 0 { v.push((Owner, Val::T(String::from_utf16_lossy(&a[..an as usize])))); } LocalFree(sd as _); } CloseHandle(h);
    // Browsers note beside a file that it came from the internet, and mostly from where.
    if attr & (AWAY | DIR) == 0 { let mut z = String::new(); if open(&format!("{p}:Zone.Identifier")).is_some_and(|f| f.take(8192).read_to_string(&mut z).is_ok()) && z.lines().any(|l| matches!(l.trim(), "ZoneId=3" | "ZoneId=4")) { let of = |k: &str| z.lines().find_map(|l| l.trim().strip_prefix(k)).and_then(host); v.push((From, Val::T(of("HostUrl=").or_else(|| of("ReferrerUrl=")).unwrap_or_default()))); } } v
} }
/// The name of the page in an address, without what else is in it.
fn host(u: &str) -> Option<String> { let r = u.strip_prefix("https://").or_else(|| u.strip_prefix("http://"))?; let h = r.split(['/', '?', '#']).next()?.rsplit('@').next()?; (!h.is_empty()).then(|| h.to_string()) }
/// For reading only, and nobody is kept from renaming or deleting it meanwhile.
pub fn open(p: &str) -> Option<File> { std::fs::OpenOptions::new().read(true).share_mode(7).open(safe::far(p)).ok() }
pub fn some(f: &mut File, at: u64, n: usize) -> Option<Vec<u8>> { f.seek(SeekFrom::Start(at)).ok()?; let mut b = vec![0; n]; f.read_exact(&mut b).ok()?; Some(b) }

/// Everything that Windows or a program for this kind knows of it, by the names Windows gave to such things.
unsafe fn properties(p: &str, v: &mut Known) { unsafe {
    use windows::{core::{HSTRING, PCWSTR}, Win32::{Foundation::PROPERTYKEY, System::Com::{IBindCtx, StructuredStorage::{PropVariantClear, PROPVARIANT}}, UI::Shell::PropertiesSystem::*}};
    const ASKED: [(What, &str); 52] = [(Wide, "Image.HorizontalSize"), (High, "Image.VerticalSize"), (Depth, "Image.BitDepth"), (Dots, "Image.HorizontalResolution"), (Taken, "Photo.DateTaken"), (Maker, "Photo.CameraManufacturer"), (Model, "Photo.CameraModel"), (Lens, "Photo.LensModel"), (FNumber, "Photo.FNumber"), (Shutter, "Photo.ExposureTime"), (Iso, "Photo.ISOSpeed"), (Focal, "Photo.FocalLength"), (Focal35, "Photo.FocalLengthInFilm"), (Bias, "Photo.ExposureBias"), (Flash, "Photo.Flash"), (North, "GPS.LatitudeDecimal"), (East, "GPS.LongitudeDecimal"), (Above, "GPS.Altitude"), (With, "ApplicationName"),
        (Length, "Media.Duration"), (FrameW, "Video.FrameWidth"), (FrameH, "Video.FrameHeight"), (Frames, "Video.FrameRate"), (VideoRate, "Video.EncodingBitrate"), (AllRate, "Video.TotalBitrate"), (Codec, "Video.FourCC"), (SoundRate, "Audio.EncodingBitrate"), (Hertz, "Audio.SampleRate"), (Channels, "Audio.ChannelCount"), (Bits, "Audio.SampleSize"), (SoundKind, "Audio.Format"), (Title, "Title"), (Artist, "Music.Artist"), (Album, "Music.AlbumTitle"), (AlbumArtist, "Music.AlbumArtist"), (Track, "Music.TrackNumber"), (Genre, "Music.Genre"), (Year, "Media.Year"), (Composer, "Music.Composer"),
        (Author, "Author"), (LastAuthor, "Document.LastAuthor"), (Pages, "Document.PageCount"), (Slides, "Document.SlideCount"), (Words, "Document.WordCount"), (Written, "Document.DateCreated"), (Saved, "Document.DateSaved"), (Subject, "Subject"), (Comment, "Comment"), (Describes, "FileDescription"), (Version, "FileVersion"), (Product, "Software.ProductName"), (Company, "Company")];
    const REST: [(What, &str); 5] = [(Rights, "Copyright"), (Original, "OriginalFileName"), (Keywords, "Keywords"), (Leads, "Link.TargetParsingPath"), (Given, "Link.Arguments")];
    type Ask = unsafe extern "system" fn(PCWSTR, *mut PROPERTYKEY) -> i32; let Some(ask) = late("propsys.dll", c"PSGetPropertyKeyFromName") else { return }; let ask: Ask = std::mem::transmute(ask);
    let Ok(s) = SHGetPropertyStoreFromParsingName::<_, _, IPropertyStore>(&HSTRING::from(p), None::<&IBindCtx>, GPS_BESTEFFORT) else { return };
    for (w, name) in ASKED.iter().chain(&REST) { let mut k = PROPERTYKEY::default(); let name = HSTRING::from(format!("System.{name}")); if ask(PCWSTR(name.as_ptr()), &mut k) < 0 { continue; } let Ok(mut x) = s.GetValue(&k) else { continue }; if let Some(x) = value(&x as *const PROPVARIANT as _) { if !matches!(&x, Val::T(s) if s.trim().is_empty()) { v.push((*w, x)); } } let _ = PropVariantClear(&mut x); }
} }
/// Windows' box for anything: first what kind it is, then, eight bytes on, the thing itself.
unsafe fn value(p: *const u8) -> Option<Val> { unsafe {
    let at = p.add(8); let text = |s: *const u16| { if s.is_null() { return None; } let mut n = 0; while n < 4096 && *s.add(n) != 0 { n += 1; } Some(String::from_utf16_lossy(std::slice::from_raw_parts(s, n))) };
    Some(match *(p as *const u16) { 2 => Val::N((*(at as *const i16)).max(0) as u64), 18 => Val::N(*(at as *const u16) as u64), 3 | 22 => Val::N((*(at as *const i32)).max(0) as u64), 19 | 23 => Val::N(*(at as *const u32) as u64), 17 => Val::N(*at as u64), 20 => Val::N((*(at as *const i64)).max(0) as u64), 21 | 64 => Val::N(*(at as *const u64)), 4 => Val::D(*(at as *const f32) as f64), 5 => Val::D(*(at as *const f64)), 8 | 31 => Val::T(text(*(at as *const *const u16))?),
        0x101f => { let (n, v) = (*(at as *const u32) as usize, *(at.add(8) as *const *const *const u16)); if v.is_null() { return None; } Val::T((0..n.min(20)).filter_map(|i| text(*v.add(i))).collect::<Vec<_>>().join(", ")) } _ => return None })
} }
/// The measures of a picture whose kind tells Windows nothing but how to read it.
unsafe fn measures(p: &str) -> Option<(u32, u32)> { unsafe { use windows::{core::HSTRING, Win32::{Foundation::GENERIC_READ, Graphics::Imaging::*, System::Com::{CoCreateInstance, CLSCTX_INPROC_SERVER}}}; let f: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER).ok()?; let d = f.CreateDecoderFromFilename(&HSTRING::from(p), None, GENERIC_READ, WICDecodeMetadataCacheOnDemand).ok()?; let (mut w, mut h) = (0, 0); d.GetFrame(0).ok()?.GetSize(&mut w, &mut h).ok()?; (w > 0 && h > 0).then_some((w, h)) } }
fn pages(p: &str) -> Option<u32> { use windows::{core::HSTRING, Data::Pdf::PdfDocument, Storage::StorageFile}; let f = StorageFile::GetFileFromPathAsync(&HSTRING::from(p)).ok()?.join().ok()?; PdfDocument::LoadFromFileAsync(&f).ok()?.join().ok()?.PageCount().ok() }
fn machine(p: &str) -> Option<u16> { let mut f = open(p)?; let b = some(&mut f, 0, 64)?; if &b[..2] != b"MZ" { return None; } let b = some(&mut f, u32::from_le_bytes(b[60..64].try_into().unwrap()) as u64, 6)?; (&b[..4] == b"PE\0\0").then(|| u16::from_le_bytes([b[4], b[5]])) }
fn address(p: &str) -> Option<String> { let mut b = vec![]; open(p)?.take(65536).read_to_end(&mut b).ok()?; String::from_utf8_lossy(&b).lines().find_map(|l| l.trim().strip_prefix("URL=").map(String::from)) }

/// The most that is read of a list, and the most entries of it.
const LIST: u64 = 96 << 20;
/// A zip's own list of what is in it, at its end. Nothing is unpacked, and no size in it is believed further than for showing it.
fn zip(p: &str) -> Option<Known> {
    let mut f = open(p)?; let all = f.metadata().ok()?.len(); let back = all.min(66_000); let e = some(&mut f, all - back, back as usize)?; let w = |b: &[u8], i: usize| b.get(i..i + 2).map(|x| u16::from_le_bytes(x.try_into().unwrap()) as u64); let d = |b: &[u8], i: usize| b.get(i..i + 4).map(|x| u32::from_le_bytes(x.try_into().unwrap()) as u64); let q = |b: &[u8], i: usize| b.get(i..i + 8).map(|x| u64::from_le_bytes(x.try_into().unwrap()));
    let at = (0..e.len().saturating_sub(21)).rev().find(|i| e[*i..].starts_with(b"PK\x05\x06"))?; let (mut n, mut long, mut from) = (w(&e, at + 10)?, d(&e, at + 12)?, d(&e, at + 16)?);
    if (n == 0xffff || long == 0xffff_ffff || from == 0xffff_ffff) && at >= 20 && e[at - 20..].starts_with(b"PK\x06\x07") { let b = some(&mut f, q(&e, at - 12)?, 56)?; if b.starts_with(b"PK\x06\x06") { (n, long, from) = (q(&b, 32)?, q(&b, 40)?, q(&b, 48)?); } }
    if long > LIST || from.checked_add(long)? > all { return None; } let b = some(&mut f, from, long as usize)?; let (mut i, mut it) = (0, Inside::default());
    for _ in 0..n { if b.get(i..i + 4) != Some(b"PK\x01\x02") { break; } let (flag, mut packed, mut size, l, x, c) = (w(&b, i + 8)?, d(&b, i + 20)?, d(&b, i + 24)?, w(&b, i + 28)? as usize, w(&b, i + 30)? as usize, w(&b, i + 32)? as usize); let name = b.get(i + 46..i + 46 + l)?;
        // Beyond 4 GB the numbers stand in what follows the name.
        let mut e = b.get(i + 46 + l..i + 46 + l + x)?; while e.len() >= 4 { let (id, z) = (w(e, 0)?, w(e, 2)? as usize); let Some(t) = e.get(4..4 + z) else { break }; if id == 1 { let mut k = 0; for v in [&mut size, &mut packed] { if *v == 0xffff_ffff { if let Some(x) = q(t, k) { *v = x; } k += 8; } } } e = &e[4 + z..]; }
        it.add(&String::from_utf8_lossy(name), size, packed, flag & 1 != 0); i += 46 + l + x + c; } Some(it.known())
}
/// The older kind, without packing: a head, the file, the next head.
fn tar(p: &str) -> Option<Known> {
    let mut f = open(p)?; let all = f.metadata().ok()?.len(); let (mut at, mut it, t) = (0u64, Inside::default(), Instant::now());
    while at + 512 <= all { let b = some(&mut f, at, 512)?; if b.iter().all(|c| *c == 0) { break; } if &b[257..262] != b"ustar" { return None; } let size = if b[124] & 0x80 != 0 { u64::from_be_bytes(b[128..136].try_into().unwrap()) } else { b[124..136].iter().filter(|c| (b'0'..=b'7').contains(c)).fold(0u64, |a, c| a << 3 | (c - b'0') as u64) };
        let n = &b[..100]; let n = String::from_utf8_lossy(&n[..n.iter().position(|c| *c == 0).unwrap_or(100)]).into_owned(); match b[156] { b'0' | 0 | b'7' => it.add(&n, size, size, false), b'5' => it.add(&format!("{}/", n.trim_end_matches('/')), 0, 0, false), _ => {} } at = at.checked_add(512)?.checked_add(size.div_ceil(512).checked_mul(512)?)?; if t.elapsed().as_secs() >= 3 { let mut v = it.known(); v.push((Partly, Val::N(1))); return Some(v); } } Some(it.known())
}
#[derive(Default)] struct Inside { files: u64, dirs: HashSet<String>, size: u64, packed: u64, big: (u64, String), locked: bool }
impl Inside {
    fn add(&mut self, n: &str, size: u64, packed: u64, locked: bool) {
        let n = n.replace('\\', "/"); let mut up = n.as_str(); while let Some((a, _)) = up.rsplit_once('/') { if a.is_empty() || self.dirs.len() > 200_000 || !self.dirs.insert(a.to_string()) { break; } up = a; } if n.ends_with('/') { return; }
        self.files += 1; self.size = self.size.saturating_add(size); self.packed = self.packed.saturating_add(packed); self.locked |= locked; if size > self.big.0 { self.big = (size, n.rsplit('/').next().unwrap_or("").to_string()); }
    }
    fn known(self) -> Known { let mut v = vec![(Files, Val::N(self.files)), (Folders, Val::N(self.dirs.len() as u64)), (Bytes, Val::N(self.size)), (Packed, Val::N(self.packed))]; if self.big.0 > 0 { v.extend([(Biggest, Val::T(self.big.1)), (BiggestSize, Val::N(self.big.0))]); } if self.locked { v.push((Locked, Val::N(1))); } v }
}
/// A text is read whole up to this size, and beyond it nothing is said instead of half of it.
const TEXT: usize = 24 << 20;
fn text(p: &str) -> Option<Known> {
    let (b, more) = pics::first(p, TEXT)?; if more { return None; } let s = crate::look::text(&b)?; if s.is_empty() { return None; } let (lf, pair) = (s.matches('\n').count(), s.matches("\r\n").count()); let code = if b.starts_with(&[0xff, 0xfe]) { 1 } else if b.starts_with(&[0xfe, 0xff]) { 2 } else if b.starts_with(&[0xef, 0xbb, 0xbf]) { 3 } else if b.is_ascii() { 4 } else if std::str::from_utf8(&b).is_ok() { 0 } else { 5 };
    let mut v = vec![(Lines, Val::N(lf as u64 + !s.ends_with('\n') as u64)), (Words, Val::N(s.split_whitespace().count() as u64)), (Signs, Val::N(s.chars().filter(|c| !matches!(c, '\r' | '\n')).count() as u64)), (Code, Val::N(code))]; if lf > 0 { v.push((Ends, Val::N(if pair == lf { 1 } else if pair == 0 { 2 } else { 3 }))); } Some(v)
}

/// Whether the signature of a program holds, and whose it is. Windows is asked; it may not go to the internet for that.
/// `Signed`: 0 there is none, 1 it holds, 2 the file isn't what was signed, 3 it holds but Windows doesn't trust whoever it is.
fn signature(p: &str) -> Known { unsafe {
    use windows_sys::{core::GUID, Win32::{Foundation::HANDLE, Security::{Cryptography::CERT_CONTEXT, WinTrust::*}}}; type Verify = unsafe extern "system" fn(isize, *const GUID, *mut WINTRUST_DATA) -> i32; type Prov = unsafe extern "system" fn(HANDLE) -> *mut CRYPT_PROVIDER_DATA; type Signers = unsafe extern "system" fn(*mut CRYPT_PROVIDER_DATA, u32, i32, u32) -> *mut CRYPT_PROVIDER_SGNR; type Name = unsafe extern "system" fn(*const CERT_CONTEXT, u32, u32, *const std::ffi::c_void, *mut u16, u32) -> u32;
    let (Some(verify), Some(prov), Some(signers), Some(name)) = (late("wintrust.dll", c"WinVerifyTrust"), late("wintrust.dll", c"WTHelperProvDataFromStateData"), late("wintrust.dll", c"WTHelperGetProvSignerFromChain"), late("crypt32.dll", c"CertGetNameStringW")) else { return vec![] }; let (verify, prov, signers, name): (Verify, Prov, Signers, Name) = (std::mem::transmute(verify), std::mem::transmute(prov), std::mem::transmute(signers), std::mem::transmute(name));
    let path = wide(p); let of = GUID::from_u128(0x00aac56b_cd44_11d0_8cc2_00c04fc295ee);
    let one = |d: &mut WINTRUST_DATA| { d.cbStruct = size_of::<WINTRUST_DATA>() as u32; d.dwUIChoice = WTD_UI_NONE; d.fdwRevocationChecks = WTD_REVOKE_NONE; d.dwStateAction = WTD_STATEACTION_VERIFY; d.dwProvFlags = WTD_CACHE_ONLY_URL_RETRIEVAL; let r = verify(-1, &of, d);
        let mut who = String::new(); let q = prov(d.hWVTStateData); if !q.is_null() { let s = signers(q, 0, 0, 0); if !s.is_null() && (*s).csCertChain > 0 && !(*s).pasCertChain.is_null() { let mut b = [0u16; 256]; let n = name((*(*s).pasCertChain).pCert, 4, 0, std::ptr::null(), b.as_mut_ptr(), 256); who = String::from_utf16_lossy(&b[..(n as usize).saturating_sub(1).min(255)]); } } d.dwStateAction = WTD_STATEACTION_CLOSE; verify(-1, &of, d); (r, who) };
    let mut f = WINTRUST_FILE_INFO { cbStruct: size_of::<WINTRUST_FILE_INFO>() as u32, pcwszFilePath: path.as_ptr(), ..std::mem::zeroed() }; let mut d: WINTRUST_DATA = std::mem::zeroed(); d.dwUnionChoice = WTD_CHOICE_FILE; d.Anonymous.pFile = &mut f; let (mut r, mut who) = one(&mut d);
    // Much of Windows itself carries none: its files stand in signed lists instead.
    if matches!(r as u32, 0x800b0100 | 0x800b0003 | 0x800b0001) { if let Some(x) = listed(p, &path, &one) { (r, who) = x; } }
    let is = match r as u32 { 0 => 1, 0x800b0100 | 0x800b0003 | 0x800b0001 => 0, 0x80096010 => 2, _ if who.is_empty() => 0, _ => 3 }; let mut v = vec![(Signed, Val::N(is))]; if !who.is_empty() && is != 0 { v.push((Signer, Val::T(who))); } v
} }
type One<'a> = &'a dyn Fn(&mut windows_sys::Win32::Security::WinTrust::WINTRUST_DATA) -> (i32, String);
unsafe fn listed(p: &str, path: &[u16], one: One) -> Option<(i32, String)> { unsafe {
    use std::os::windows::io::AsRawHandle; use windows_sys::{core::GUID, Win32::{Foundation::HANDLE, Security::{Cryptography::Catalog::CATALOG_INFO, WinTrust::*}}}; type Get = unsafe extern "system" fn(*mut isize, *const GUID, *const u16, *const std::ffi::c_void, u32) -> i32; type Calc = unsafe extern "system" fn(isize, HANDLE, *mut u32, *mut u8, u32) -> i32; type Find = unsafe extern "system" fn(isize, *const u8, u32, u32, *mut isize) -> isize; type Info = unsafe extern "system" fn(isize, *mut CATALOG_INFO, u32) -> i32; type Put = unsafe extern "system" fn(isize, isize, u32) -> i32; type Leave = unsafe extern "system" fn(isize, u32) -> i32;
    macro_rules! l { ($n:literal, $t:ty) => { std::mem::transmute::<unsafe extern "system" fn() -> isize, $t>(late("wintrust.dll", $n)?) } } let (get, calc, find, info, put, leave) = (l!(c"CryptCATAdminAcquireContext2", Get), l!(c"CryptCATAdminCalcHashFromFileHandle2", Calc), l!(c"CryptCATAdminEnumCatalogFromHash", Find), l!(c"CryptCATCatalogInfoFromContext", Info), l!(c"CryptCATAdminReleaseCatalogContext", Put), l!(c"CryptCATAdminReleaseContext", Leave));
    let f = open(p)?; let sha = wide("SHA256"); let mut a = 0isize; if get(&mut a, std::ptr::null(), sha.as_ptr(), std::ptr::null(), 0) == 0 { return None; } let (mut h, mut n) = ([0u8; 64], 64); let mut r = None;
    if calc(a, f.as_raw_handle() as HANDLE, &mut n, h.as_mut_ptr(), 0) != 0 { let c = find(a, h.as_ptr(), n, 0, std::ptr::null_mut()); if c != 0 { let mut i: CATALOG_INFO = std::mem::zeroed(); i.cbStruct = size_of::<CATALOG_INFO>() as u32; if info(c, &mut i, 0) != 0 {
        let tag = wide(&h[..n as usize].iter().map(|b| format!("{b:02X}")).collect::<String>()); let mut w: WINTRUST_CATALOG_INFO = std::mem::zeroed(); w.cbStruct = size_of::<WINTRUST_CATALOG_INFO>() as u32; w.pcwszCatalogFilePath = i.wszCatalogFile.as_ptr(); w.pcwszMemberFilePath = path.as_ptr(); w.pcwszMemberTag = tag.as_ptr(); w.pbCalculatedFileHash = h.as_mut_ptr(); w.cbCalculatedFileHash = n; w.hCatAdmin = a; let mut d: WINTRUST_DATA = std::mem::zeroed(); d.dwUnionChoice = WTD_CHOICE_CATALOG; d.Anonymous.pCatalog = &mut w; r = Some(one(&mut d)); } put(a, c, 0); } } leave(a, 0); r
} }

// ---- in words ----

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Part { General, Picture, Camera, Film, Sound, Document, Program, Inside, Text, Link, Times, Drive }
impl Part { pub fn words(self) -> &'static str { match self { Part::General => tr("General||details: a heading"), Part::Picture => tr("Picture||details: a heading"), Part::Camera => tr("Camera||details: a heading"), Part::Film => tr("Video||details: a heading"), Part::Sound => tr("Sound||details: a heading"), Part::Document => tr("Document||details: a heading"), Part::Program => tr("Program||details: a heading"), Part::Inside => tr("What is in it||details: a heading"), Part::Text => tr("Text||details: a heading"), Part::Link => tr("Link||details: a heading"), Part::Times => tr("Times||details: a heading, when it was made and changed"), Part::Drive => tr("On the drive||details: a heading") } } }
#[derive(Clone, PartialEq, Debug)]
pub struct Line { pub part: Part, pub what: &'static str, pub says: String }

/// 3:45, or 1:02:03.
pub fn clock(s: u64) -> String { if s >= 3600 { format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60) } else { format!("{}:{:02}", s / 60, s % 60) } }
fn short(v: f64) -> String { if (v - v.round()).abs() < 0.05 { format!("{}", v.round() as i64) } else { words::tenth(v) } }
fn rate(b: u64) -> String { if b >= 1_000_000 { fill!("{n} Mbit/s", n = short(b as f64 / 1e6)) } else { fill!("{n} kbit/s", n = (b + 500) / 1000) } }
fn codec(c: u64) -> Option<String> { let s: String = (c as u32).to_le_bytes().iter().map(|b| *b as char).collect(); if !s.chars().all(|c| c.is_ascii_graphic() || c == ' ') { return None; } let u = s.trim().to_uppercase(); Some(match u.as_str() { "H264" | "AVC1" | "X264" | "DAVC" => "H.264", "HEVC" | "HVC1" | "HEV1" | "H265" | "X265" | "HEVS" => "H.265", "AV01" => "AV1", "VP90" | "VP09" => "VP9", "VP80" => "VP8", "MP4V" | "XVID" | "DIVX" | "DX50" | "M4S2" => "MPEG-4", "WVC1" => "VC-1", "MJPG" => "MJPEG", "MPG2" => "MPEG-2", _ => return (!u.is_empty()).then_some(u) }.into()) }
/// The kind of sound by the number that stands at the front of Windows' name for it.
fn sound(g: &str) -> Option<&'static str> { Some(match u32::from_str_radix(g.trim_start_matches('{').get(..8)?, 16).ok()? { 0x1 | 0x3 => "PCM", 0x55 => "MP3", 0xff | 0x1610 | 0x1600 => "AAC", 0xf1ac => "FLAC", 0x6c61 => "ALAC", 0x704f => "Opus", 0x2000 | 0xe06d802c => "AC-3", 0xe06d8033 => "E-AC-3", 0x161 | 0x162 | 0x163 => "WMA", 0x8d2fd10b => "Vorbis", _ => return None }) }
fn all(v: impl IntoIterator<Item = Option<String>>) -> Option<String> { let v: Vec<String> = v.into_iter().flatten().collect(); (!v.is_empty()).then(|| words::list(&v.iter().map(String::as_str).collect::<Vec<_>>())) }
/// Files and folders in one line.
pub fn holds(f: u64, d: u64) -> String { if f + d == 0 { tr("Nothing||what a folder or an archive holds").into() } else if d == 0 { list::files(f) } else if f == 0 { list::folders(d) } else { words::list(&[&list::files(f), &list::folders(d)]) } }
/// The machine's own numbers, in words: whom the maker built it for.
fn built(m: u64) -> Option<String> { Some(match m { 0x8664 => tr("64-bit Windows||what a program was built for"), 0x14c => tr("32-bit Windows||what a program was built for"), 0xaa64 => tr("Windows on ARM||what a program was built for"), _ => return None }.into()) }
/// Everything that is known beyond kind, size and the day it was changed, as far as `deep` goes.
pub fn lines(k: &Known, deep: u8, now: i64) -> Vec<Line> {
    let mut v: Vec<Line> = vec![]; let mut put = |from: u8, part: Part, what: &'static str, says: Option<String>| if from <= deep { if let Some(says) = says.filter(|s| !s.is_empty()) { v.push(Line { part, what, says }); } };
    let day = |w: What| when(k, w).map(|t| list::day(t, now)); let num = |w: What| n(k, w).filter(|n| *n > 0); let pixels = |w: u64, h: u64| fill!("{w} × {h} pixels", w = w, h = h);
    let film = num(FrameW).is_some(); let plays = num(Length); let camera = (t(k, What::Maker), t(k, Model));
    use self::Part as P;
    // Pictures.
    if let (Some(w), Some(h), false) = (num(Wide), num(High), film) { let mp = w as f64 * h as f64 / 1e6; put(FEW, P::Picture, tr("Dimensions||details"), Some(if deep == ALL && mp >= 0.95 { fill!("{s} ({n} megapixels)", s = pixels(w, h), n = short(mp)) } else { pixels(w, h) })); }
    put(FEW, P::Picture, tr("Taken||details: when a photo was taken"), day(Taken)); put(MORE, P::Picture, tr("Colour depth||details"), num(Depth).filter(|_| !film).map(|n| count!("{n} bits", n))); put(ALL, P::Picture, tr("Resolution||details: dots per inch"), d(k, Dots).filter(|d| *d >= 1.0).map(|d| fill!("{n} dpi", n = d.round() as u64)));
    put(ALL, P::Picture, tr("Made with||details: the program a picture was made with"), t(k, With).filter(|_| num(Wide).is_some()));
    let cam = match camera { (Some(a), Some(b)) => Some(if b.to_lowercase().starts_with(&a.to_lowercase().split(' ').next().unwrap_or("").to_string()) { b } else { format!("{a} {b}") }), (a, b) => b.or(a) }; put(FEW, P::Camera, tr("Camera||details"), cam); put(MORE, P::Camera, tr("Lens||details: of a camera"), t(k, Lens));
    let time = d(k, Shutter).filter(|s| *s > 0.0).map(|s| if s < 0.4 { format!("1/{} s", (1.0 / s).round() as u64) } else { format!("{} s", short(s)) }); put(MORE, P::Camera, tr("Exposure||details: of a photo"), all([time, d(k, FNumber).filter(|f| *f > 0.0).map(|f| format!("f/{}", short(f))), num(Iso).map(|i| format!("ISO {i}"))]));
    put(MORE, P::Camera, tr("Focal length||details: of a photo"), d(k, Focal).filter(|f| *f > 0.0).map(|f| { let a = format!("{} mm", short(f)); match num(Focal35) { Some(e) if e as f64 != f.round() && deep == ALL => fill!("{a} (like {b} mm on full frame)", a = a, b = e), _ => a } }));
    put(ALL, P::Camera, tr("Exposure bias||details: of a photo"), d(k, Bias).filter(|b| b.abs() >= 0.05).map(|b| format!("{}{} EV", if b > 0.0 { "+" } else { "−" }, short(b.abs())))); put(ALL, P::Camera, tr("Flash||details: of a photo"), n(k, Flash).map(|f| if f & 1 != 0 { tr("It fired||the flash of a camera") } else { tr("It didn't fire||the flash of a camera") }.into()));
    put(ALL, P::Camera, tr("Where||details: the place a photo was taken"), d(k, North).zip(d(k, East)).filter(|p| p.0.abs() <= 90.0 && p.1.abs() <= 180.0 && *p != (0.0, 0.0)).map(|(a, b)| format!("{a:.5}, {b:.5}"))); put(ALL, P::Camera, tr("Altitude||details: how high the place is"), d(k, Above).filter(|a| a.abs() < 20_000.0 && *a != 0.0).map(|a| fill!("{n} m||metres", n = a.round() as i64)));
    // Films and music. What is known of both belongs to the film, if there is one.
    let p = if film { P::Film } else { P::Sound }; let long = plays.map(|l| clock((l + 5_000_000) / 10_000_000)); if film { put(FEW, p, tr("Length||details: how long it plays"), long.clone()); put(FEW, p, tr("Dimensions||details"), num(FrameW).zip(num(FrameH)).map(|(w, h)| pixels(w, h))); put(MORE, p, tr("Picture||details: how a film's picture is kept"), all([n(k, Codec).and_then(codec), num(Frames).map(|f| fill!("{n} frames a second", n = short(f as f64 / 1000.0))), num(VideoRate).or(num(AllRate)).map(rate)])); }
    if plays.is_some() || film { let who = t(k, Artist); put(FEW, p, tr("Title||details"), t(k, Title)); put(FEW, p, tr("Artist||details: of music"), who.clone()); put(FEW, p, tr("Album||details: of music"), t(k, Album)); if !film { put(FEW, p, tr("Length||details: how long it plays"), long); } put(MORE, p, tr("Year||details: of music"), num(Year).map(|y| y.to_string())); put(MORE, p, tr("Genre||details: of music"), t(k, Genre)); put(MORE, p, tr("Track||details: its number on the album"), num(Track).map(|n| n.to_string()));
        put(ALL, p, tr("Album artist||details: of music"), t(k, AlbumArtist).filter(|a| Some(a) != who.as_ref())); put(ALL, p, tr("Composer||details: of music"), t(k, Composer));
        let ch = num(Channels).map(|c| match c { 1 => tr("mono||sound").to_string(), 2 => tr("stereo||sound").into(), 6 => "5.1".into(), 8 => "7.1".into(), c => count!("{n} channels", c) }); put(MORE, p, tr("Sound||details: how the sound is kept"), all([t(k, SoundKind).and_then(|g| sound(&g)).map(String::from), num(SoundRate).map(rate), num(Hertz).map(|h| format!("{} kHz", short(h as f64 / 1000.0))), ch, num(Bits).filter(|b| *b > 0 && deep == ALL).map(|n| count!("{n} bits", n))])); put(ALL, p, tr("Comment||details"), t(k, Comment)); }
    // Documents.
    else if num(Wide).is_none() && t(k, Version).is_none() && t(k, Describes).is_none() && n(k, Leads).is_none() && t(k, Leads).is_none() {
        put(FEW, P::Document, tr("Title||details"), t(k, Title)); put(FEW, P::Document, tr("Author||details"), t(k, Author)); put(FEW, P::Document, tr("Pages||details"), num(Pages).map(number)); put(FEW, P::Document, tr("Slides||details"), num(Slides).map(number)); if n(k, Lines).is_none() { put(MORE, P::Document, tr("Words||details: how many"), num(Words).map(number)); } put(MORE, P::Document, tr("Last changed by||details: a person"), t(k, LastAuthor)); put(MORE, P::Document, tr("Subject||details"), t(k, Subject)); put(MORE, P::Document, tr("Keywords||details"), t(k, Keywords)); put(ALL, P::Document, tr("Written||details: when a document was begun"), day(Written)); put(ALL, P::Document, tr("Saved||details: when a document was saved last"), day(Saved)); put(ALL, P::Document, tr("Company||details"), t(k, Company)); put(ALL, P::Document, tr("Comment||details"), t(k, Comment)); }
    // Programs.
    if n(k, Machine).is_some() || t(k, Version).is_some() || t(k, Describes).is_some() { let says = t(k, Describes); put(FEW, P::Program, tr("What it is||details: of a program"), says.clone()); put(FEW, P::Program, tr("Version||details: of a program"), t(k, Version)); put(FEW, P::Program, tr("By||details: who made a program"), t(k, Company)); put(MORE, P::Program, tr("Belongs to||details: the product a program is part of"), t(k, Product).filter(|p| Some(p) != says.as_ref())); put(MORE, P::Program, tr("For||details: what a program was built for"), n(k, Machine).and_then(built)); put(ALL, P::Program, tr("Copyright||details"), t(k, Rights)); put(ALL, P::Program, tr("Once called||details: the name a program was built with"), t(k, Original)); }
    // What is in an archive or a folder.
    if let Some(f) = n(k, Files) { let d = n(k, Folders).unwrap_or(0); let part = n(k, Partly) == Some(1); let more = |s: String| if part { fill!("More than {s}||so much was counted so far", s = s) } else { s };
        put(FEW, P::Inside, tr("Holds||in Properties"), Some(if part && f + d == 0 { String::new() } else { more(holds(f, d)) })); let b = n(k, Bytes).unwrap_or(0); let zipped = n(k, What::Packed);
        put(FEW, P::Inside, if zipped.is_some() { tr("Unpacked||details: how large it is then") } else { tr("Size||in Properties") }, (b > 0).then(|| more(size(b)))); put(MORE, P::Inside, tr("Saved by packing||details"), zipped.filter(|z| b > 0 && *z < b).map(|z| format!("{} %", ((b - z) as u128 * 100 / b as u128)))); put(MORE, P::Inside, tr("Biggest||details: the largest file in it"), t(k, Biggest).zip(n(k, BiggestSize)).map(|(a, s)| format!("{a} ({})", size(s)))); put(MORE, P::Inside, tr("Newest||details: when something in it was changed last"), day(Newest)); put(MORE, P::Inside, tr("Locked||details: an archive with a password"), num(Locked).map(|_| tr("Asks for a password||an archive").into())); }
    // Text.
    if let Some(l) = n(k, Lines) { put(FEW, P::Text, tr("Lines||details: how many"), Some(number(l))); put(MORE, P::Text, tr("Words||details: how many"), num(Words).map(number)); put(MORE, P::Text, tr("Characters||details: how many"), num(Signs).map(number)); put(MORE, P::Text, tr("Encoding||details: of a text"), n(k, Code).map(|c| match c { 0 => "UTF-8", 1 => "UTF-16 LE", 2 => "UTF-16 BE", 3 => "UTF-8 (BOM)", 4 => "ASCII", _ => "ANSI" }.into())); put(ALL, P::Text, tr("Line ends||details: of a text"), n(k, Ends).map(|c| match c { 1 => "Windows (CRLF)", 2 => "Unix (LF)", _ => "CRLF + LF" }.into())); }
    put(FEW, P::Link, tr("Leads to||details: a link or shortcut"), t(k, Leads)); put(MORE, P::Link, tr("Starts it with||details: what a shortcut hands to a program"), t(k, Given)); put(MORE, P::Link, tr("Comment||details"), t(k, Comment).filter(|_| t(k, Leads).is_some()));
    // For everything.
    put(ALL, P::Times, tr("Changed||in Properties"), day(Changed)); put(MORE, P::Times, tr("Made||in Properties"), day(Made)); put(MORE, P::Times, tr("Last opened||details"), day(Seen)); put(MORE, P::Drive, tr("Marks||details: hidden, read-only and the like"), n(k, Attr).map(|a| list::marks(a as u32)));
    put(ALL, P::Drive, tr("Takes up||details: on the drive"), num(Disk).filter(|_| n(k, Partly).is_none()).map(size)); put(ALL, P::Drive, tr("Belongs to||details: a person, the owner"), t(k, Owner)); put(ALL, P::Drive, tr("Names||details: one file can have several"), num(Names).filter(|n| *n > 1).map(|n| count!("{n} names for the same file", n))); put(ALL, P::Drive, tr("Came from||details: a download"), k.iter().find(|f| f.0 == From).map(|f| match &f.1 { Val::T(s) if !s.is_empty() => fill!("the internet: {s}||a file came from there", s = s), _ => tr("the internet||a file came from there").into() })); v
}
/// What Windows says about a signature, and whether that is fine, nothing much, or a warning.
pub fn signed(k: &Known) -> (String, Option<bool>) { let who = t(k, Signer).unwrap_or_default(); match n(k, Signed) { Some(1) => (fill!("{who}, and it holds||whose signature a program has", who = who), Some(true)), Some(2) => (tr("The file isn't what was signed. Somebody changed it, or it is damaged.").into(), Some(false)), Some(3) => (fill!("{who}, but Windows doesn't trust it||whose signature a program has", who = who), Some(false)), Some(_) => (tr("None||a program without a signature").into(), None), None => (tr("Windows didn't say.").into(), None) } }
/// The kinds that can carry one.
pub fn signs(e: &str) -> bool { matches!(e, "exe" | "dll" | "msi" | "sys" | "scr" | "ps1" | "cat" | "ocx" | "msix") }

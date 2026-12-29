//! Small pictures, made behind the window: first the ones that can be seen, then the ones just out of sight. Photos are read in here and
//! nothing of them is written to a drive; videos and everything else come from outside (`snaps.rs`), with hands of their own, so that no
//! photo ever waits for a video.
use crate::{snaps::{self, How}, work::Wake};
use std::{collections::{HashMap, HashSet, VecDeque}, io::Read, sync::{atomic::{AtomicUsize, Ordering::SeqCst}, Arc, Condvar, Mutex}, thread, time::{Duration, Instant}};
use windows::{core::{Result, HSTRING}, Win32::{Graphics::Imaging::*, System::Com::{CoCreateInstance, CoInitializeEx, StructuredStorage::{PropVariantClear, PROPVARIANT}, CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED}}};

/// Path, time, size and the box it has to fit in: a changed file is a new picture.
pub type Key = (String, i64, u64, (i32, i32));
pub struct Pic { pub w: i32, pub h: i32, pub px: Vec<u32> }
#[derive(Default)]
pub struct Shared { wants: VecDeque<Key>, /** Being made, or made and not taken yet. */ doing: HashSet<Key>, pub done: Vec<(Key, Option<Pic>)>, pub over: bool, /** How many hands there are: for what is read in here, and for what comes from outside. */ pub hands: [u8; 2] }
impl Shared {
    fn any(&self, outside: bool) -> bool { self.wants.iter().any(|k| far(&k.0) == outside) }
    /// True: it goes home.
    pub fn leaves(&mut self) -> bool { let r = !self.any(true); if r { self.hands[1] -= 1; } r }
    /// The next one for a hand: what comes from outside, or what is read in here.
    pub fn next(&mut self, outside: bool) -> Option<Key> { let i = self.wants.iter().position(|k| far(&k.0) == outside)?; let k = self.wants.remove(i)?; self.doing.insert(k.clone()); Some(k) } }
fn far(p: &str) -> bool { snaps::how(crate::list::end(&p.to_lowercase())).is_some() }
pub struct Pics { s: Arc<(Mutex<Shared>, Condvar)>, have: HashMap<Key, (Option<Pic>, u64)>, /** The signs of programs, more or less colourful than they are, and how much. */ tinged: HashMap<Key, (u32, Vec<u32>)>, turn: u64, bytes: usize, wake: Wake }
/// A hand with nothing to do for so long goes home.
pub const HOME: Duration = Duration::from_secs(if cfg!(test) { 1 } else { 30 });
/// How long it still waits. By the clock: Windows wakes a waiting one too early now and then, or for nothing, and that is no reason to begin anew.
pub fn left(idle: Instant) -> Duration { HOME.saturating_sub(idle.elapsed()) }
/// More than this is forgotten again, what was seen longest ago first.
const MOST: usize = 90 << 20;

/// A folder can't be moved while a file in it is open. So nothing is read while something is on its way into the bin.
static HOLD: AtomicUsize = AtomicUsize::new(0); static READING: AtomicUsize = AtomicUsize::new(0);
pub struct Hold;
pub fn hold() -> Hold { HOLD.fetch_add(1, SeqCst); let t = Instant::now(); while READING.load(SeqCst) > 0 && t.elapsed() < Duration::from_secs(3) { thread::sleep(Duration::from_millis(1)); } Hold }
impl Drop for Hold { fn drop(&mut self) { HOLD.fetch_sub(1, SeqCst); } }

/// Whether a small picture of it can be made. What lies only in a cloud isn't fetched for that.
pub fn can(ext: &str, attr: u32) -> bool { attr & 0x0044_1000 == 0 && (matches!(ext, "png" | "jpg" | "jpeg" | "jfif" | "gif" | "webp" | "bmp" | "tif" | "tiff" | "avif" | "heic" | "ico") || snaps::how(ext).is_some()) }
/// Whether what is in it can be seen, and not only the sign of a program.
pub fn inside(ext: &str, attr: u32) -> bool { can(ext, attr) && snaps::how(ext) != Some(How::Sign) }
/// Whether it carries a sign of its own, such as a program.
pub fn signed(ext: &str) -> bool { snaps::how(ext) == Some(How::Sign) }
pub fn held() -> bool { HOLD.load(SeqCst) > 0 }
/// A file is about to be read, and was read.
pub fn begin() { loop { while HOLD.load(SeqCst) > 0 { thread::sleep(Duration::from_millis(1)); } READING.fetch_add(1, SeqCst); if HOLD.load(SeqCst) == 0 { return; } done(); } }
pub fn done() { READING.fetch_sub(1, SeqCst); }

impl Pics {
    pub fn new(wake: Wake) -> Pics { Pics { s: Arc::new((Mutex::new(Shared::default()), Condvar::new())), have: HashMap::new(), tinged: HashMap::new(), turn: 0, bytes: 0, wake } }
    /// None: not there yet. Some(None): there is no picture to be had.
    pub fn get(&self, k: &Key) -> Option<Option<&Pic>> { self.have.get(k).map(|p| p.0.as_ref()) }
    /// Whatever picture of this file is there, made smaller to fit into a box of `most`.
    pub fn any(&self, path: &str, most: i32) -> Option<(i32, i32, Vec<u32>)> {
        let p = self.have.iter().filter(|h| h.0.0 == path).filter_map(|h| h.1.0.as_ref()).max_by_key(|p| p.w)?; let k = (most as f32 / p.w.max(p.h).max(1) as f32).min(1.0); let (w, h) = (((p.w as f32 * k) as i32).max(1), ((p.h as f32 * k) as i32).max(1));
        let part = |i: i32, n: i32, all: i32| (i * all / n, ((i + 1) * all / n).max(i * all / n + 1).min(all)); let mut v = Vec::with_capacity((w * h) as usize); for y in 0..h { let (a, b) = part(y, h, p.h); for x in 0..w { let (c, d) = part(x, w, p.w); let mut s = [0u32; 4]; for q in a..b { for z in &p.px[(q * p.w + c) as usize..(q * p.w + d) as usize] { for (i, s) in s.iter_mut().enumerate() { *s += z >> (i * 8) & 255; } } } let n = ((b - a) * (d - c)) as u32; v.push((0..4).map(|i| (s[i] / n) << (i * 8)).sum()); } } Some((w, h, v))
    }
    /// The sign of a program, as colourful as somebody wants it.
    pub fn sign(&mut self, k: &Key) -> Option<Option<(i32, i32, Vec<u32>)>> {
        let n = crate::theme::vivid(); let Some(p) = self.have.get(k)?.0.as_ref() else { return Some(None) }; if n == 100 { return Some(Some((p.w, p.h, p.px.clone()))); }
        if self.tinged.len() > 400 { self.tinged.clear(); } let t = self.tinged.entry(k.clone()).or_default(); if t.0 != n { *t = (n, crate::theme::stretch_all(&p.px, n)); } Some(Some((p.w, p.h, t.1.clone())))
    }
    /// What is wanted now, most important first. Older wishes are dropped.
    pub fn wish(&mut self, v: Vec<Key>) {
        self.turn += 1; let turn = self.turn;
        for k in &v { if let Some(p) = self.have.get_mut(k) { p.1 = turn; } }
        let mut s = self.s.0.lock().unwrap(); s.wants = v.into_iter().filter(|k| !self.have.contains_key(k) && !s.doing.contains(k)).collect();
        if s.wants.is_empty() || s.over { return; } let some = [false, true].map(|o| s.wants.iter().any(|k| far(&k.0) == o)); let half = thread::available_parallelism().map_or(4, |n| n.get() / 2);
        // Every hand for outside has a helper of its own, so there are few.
        for (i, n) in [(0, half.clamp(2, 8)), (1, half.clamp(1, 4))] { if some[i] { while (s.hands[i] as usize) < n { s.hands[i] += 1; let (s, w) = (self.s.clone(), self.wake.clone()); thread::spawn(move || if i == 0 { hand(&s, &w) } else { snaps::hand(&s, &w) }); } } }
        drop(s); self.s.1.notify_all();
    }
    #[cfg(test)] pub fn hands(&self) -> [u8; 2] { self.s.0.lock().unwrap().hands }
    /// Takes in what was made. True if there is something new.
    pub fn take(&mut self) -> bool {
        let done = { let mut s = self.s.0.lock().unwrap(); let d = std::mem::take(&mut s.done); for (k, _) in &d { s.doing.remove(k); } d };
        if done.is_empty() { return false; }
        for (k, p) in done { self.bytes += p.as_ref().map_or(0, |p| p.px.len() * 4); self.have.insert(k, (p, self.turn)); }
        if self.bytes > MOST { let mut old: Vec<(u64, Key)> = self.have.iter().filter(|p| p.1 .1 < self.turn).map(|(k, p)| (p.1, k.clone())).collect(); old.sort_by_key(|o| o.0); for (_, k) in old { if self.bytes <= MOST * 3 / 4 { break; } if let Some((Some(p), _)) = self.have.remove(&k) { self.bytes -= p.px.len() * 4; } } }
        true
    }
    /// What didn't work is tried again.
    pub fn retry(&mut self) { self.have.retain(|_, p| p.0.is_some()); }
    /// Nobody looks: the pictures leave the memory. They are made again when somebody does.
    pub fn forget(&mut self) { self.wish(vec![]); self.have = HashMap::new(); self.tinged = HashMap::new(); self.bytes = 0; }
    pub fn busy(&self) -> bool { let s = self.s.0.lock().unwrap(); !s.wants.is_empty() || !s.doing.is_empty() }
    pub fn end(&mut self) { let mut s = self.s.0.lock().unwrap(); s.over = true; s.wants.clear(); drop(s); self.s.1.notify_all(); }
}
impl Drop for Pics { fn drop(&mut self) { self.end(); } }

fn hand(s: &(Mutex<Shared>, Condvar), wake: &Wake) {
    let f: Option<IWICImagingFactory> = unsafe { let _ = CoInitializeEx(None, COINIT_MULTITHREADED); CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER).ok() };
    loop {
        let k = { let mut g = s.0.lock().unwrap(); let idle = Instant::now(); loop { if g.over { return; } if let Some(k) = g.next(false) { break k; } g = s.1.wait_timeout(g, left(idle)).unwrap().0; if left(idle).is_zero() && !g.any(false) { g.hands[0] -= 1; return; } } };
        let p = f.as_ref().and_then(|f| read(&k.0).and_then(|b| make(f, &b, k.3).ok()));
        s.0.lock().unwrap().done.push((k, p)); wake();
    }
}
/// One picture out of a file, here and now.
#[cfg(not(test))]
pub fn file(path: &str, size: (i32, i32)) -> Option<Pic> { let f: IWICImagingFactory = unsafe { let _ = CoInitializeEx(None, COINIT_MULTITHREADED); CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER).ok()? }; read(path).and_then(|b| make(&f, &b, size).ok()) }
/// The whole file at once, so that it is open for as short as possible.
fn read(path: &str) -> Option<Vec<u8>> { some(path, 300 << 20, false).map(|r| r.0) }
/// Its beginning, and whether there is more.
pub fn first(path: &str, most: usize) -> Option<(Vec<u8>, bool)> { some(path, most, true) }
fn some(path: &str, most: usize, part: bool) -> Option<(Vec<u8>, bool)> {
    begin();
    let r = (|| { let mut f = std::fs::File::open(format!(r"\\?\{path}")).ok()?; let m = f.metadata().ok()?; let more = m.len() > most as u64; if !m.is_file() || more && !part { return None; } let mut b = Vec::with_capacity((m.len() as usize).min(most)); f.by_ref().take(most as u64).read_to_end(&mut b).ok()?; Some((b, more)) })();
    done(); r
}
fn make(f: &IWICImagingFactory, b: &[u8], (bw, bh): (i32, i32)) -> Result<Pic> { unsafe {
    let s = f.CreateStream()?; s.InitializeFromMemory(b)?;
    let d = f.CreateDecoderFromStream(&s, &GUID_VendorMicrosoftBuiltIn, WICDecodeMetadataCacheOnDemand)?; let fr = d.GetFrame(0)?;
    let (mut w, mut h) = (0, 0); fr.GetSize(&mut w, &mut h)?;
    if w == 0 || h == 0 || w as u64 * h as u64 > 1_000_000_000 { return Err(windows::core::Error::empty()); }
    // Phones save photos lying on their side, with a note of how to turn them.
    let turn = way(&fr); let side = turn >= 5; let (tw, th) = if side { (h, w) } else { (w, h) };
    let k = (bw as f64 / tw as f64).min(bh as f64 / th as f64).min(1.0); let (nw, nh) = (((w as f64 * k).round() as u32).max(1), ((h as f64 * k).round() as u32).max(1));
    let sc = f.CreateBitmapScaler()?; sc.Initialize(&fr, nw, nh, WICBitmapInterpolationModeFant)?;
    let c = f.CreateFormatConverter()?; c.Initialize(&sc, &GUID_WICPixelFormat32bppPBGRA, WICBitmapDitherTypeNone, None, 0.0, WICBitmapPaletteTypeCustom)?;
    let mut px = vec![0u32; (nw * nh) as usize]; c.CopyPixels(std::ptr::null(), nw * 4, std::slice::from_raw_parts_mut(px.as_mut_ptr() as *mut u8, px.len() * 4))?;
    Ok(turned(Pic { w: nw as i32, h: nh as i32, px }, turn))
} }
fn way(f: &IWICBitmapFrameDecode) -> u16 { unsafe {
    let Ok(q) = f.GetMetadataQueryReader() else { return 1 };
    for n in ["/app1/ifd/{ushort=274}", "/ifd/{ushort=274}"] { let mut v = PROPVARIANT::default(); if q.GetMetadataByName(&HSTRING::from(n), &mut v).is_ok() { let a = &v.Anonymous.Anonymous; let r = if a.vt.0 == 18 { a.Anonymous.uiVal } else { 1 }; let _ = PropVariantClear(&mut v); if (1..=8).contains(&r) { return r; } } }
    1
} }
/// The eight ways a photo can lie.
fn turned(p: Pic, way: u16) -> Pic {
    if way <= 1 { return p; }
    let (w, h) = (p.w, p.h); let (nw, nh) = if way >= 5 { (h, w) } else { (w, h) }; let mut px = Vec::with_capacity(p.px.len());
    for y in 0..nh { for x in 0..nw { let (sx, sy) = match way { 2 => (w - 1 - x, y), 3 => (w - 1 - x, h - 1 - y), 4 => (x, h - 1 - y), 5 => (y, x), 6 => (y, h - 1 - x), 7 => (w - 1 - y, h - 1 - x), _ => (w - 1 - y, x) }; px.push(p.px[(sy * w + sx) as usize]); } }
    Pic { w: nw, h: nh, px }
}

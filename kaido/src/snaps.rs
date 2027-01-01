//! Pictures of what Kaidō doesn't read itself: videos, the covers of music, documents, drawings, and the signs of programs. Windows makes
//! them, with whatever is installed for a kind of file (for some videos that is Dōga). That is code of others and reads files from anywhere,
//! so it never runs in here: this same program, started with `--pictures`, asks for them, one after the other. Whatever hangs or falls in
//! there costs that one picture. Windows keeps those it made, as it does for Explorer, so that the second time is quick.
#[cfg(not(test))] use crate::{problem_list::Problem, problems::{note, Detail}};
use crate::{facts::{self, Known}, others::{frame, In, Out}, pics::{self, Key, Pic, Shared}, work::Wake};
use std::{os::windows::process::CommandExt, process::{Child, ChildStdin, Command, Stdio}, sync::{mpsc::*, Condvar, Mutex}, time::Duration};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum How { /** A picture of what is in it. */ Inside, /** The sign it carries. */ Sign }
/// What Windows is asked for. Everything else shows the drawing for its kind at once.
pub fn how(ext: &str) -> Option<How> { Some(match ext {
    "mp4" | "mkv" | "webm" | "mov" | "avi" | "m4v" | "wmv" | "mpg" | "mpeg" | "m2ts" | "mts" | "3gp" | "3g2" | "flv" | "f4v" | "rmvb" | "divx" | "mxf" | "vob" | "ogv" | "m2v" | "asf"
    | "mp3" | "flac" | "m4a" | "wma" | "ogg" | "opus"
    | "pdf" | "epub" | "docx" | "pptx" | "xlsx" | "odt" | "ods" | "odp" | "ttf" | "otf"
    | "psd" | "svg" | "kra" | "blend" | "jxl" | "heif" | "dds" | "exr" | "hdr" | "tga" | "cr2" | "cr3" | "nef" | "arw" | "dng" | "raf" | "orf" | "rw2" => How::Inside,
    "exe" | "lnk" | "url" | "msi" | "scr" => How::Sign, _ => return None }) }
/// How long one of them may take, start to finish. A busy PC needs seconds for what is usually a tenth of one.
const LONGEST: Duration = Duration::from_secs(12);
/// The largest side anybody asks for.
const SIDE: i32 = 4096;

// ---- the side of Kaidō ----

/// What it answers: a picture or none, or what it knows of a file (`facts.rs`).
pub enum Told { Pic(Option<Pic>), Facts(Known) }
impl Told { /** Stands where the width of a picture would, and no picture is that wide. */ pub const FACTS: u32 = 0x6661_6374; }
pub struct Maker { child: Child, pub to: ChildStdin, pub said: Receiver<Told> }
impl Maker {
    pub fn start() -> Option<Maker> {
        // Below normal: whatever somebody works with comes first.
        let mut child = Command::new(std::env::current_exe().ok()?).arg("--pictures").stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).creation_flags(0x0800_4000).spawn().ok()?;
        let (to, mut from) = (child.stdin.take()?, child.stdout.take()?); let (tell, said) = channel(); std::thread::spawn(move || while let Some(b) = frame(&mut from) { if tell.send(if b.starts_with(&Told::FACTS.to_le_bytes()) { Told::Facts(facts::heard(&b).unwrap_or_default()) } else { Told::Pic(heard(&b)) }).is_err() { return; } }); Some(Maker { child, to, said })
    }
    fn ask(&mut self, k: &Key, h: How) -> bool { Out::default().n(k.3 .0 as u32).n(k.3 .1 as u32).n((h == How::Sign) as u32).s(&k.0).send(&mut self.to) }
    pub fn end(mut self) { let _ = self.child.kill(); let _ = self.child.wait(); }
}
/// Its answer isn't trusted: a size that doesn't fit what was sent is no picture.
fn heard(b: &[u8]) -> Option<Pic> { let mut i = In(b); let (w, h) = (i.n()?, i.n()?); if w == 0 || h == 0 || w > SIDE as u32 || h > SIDE as u32 || i.0.len() != (w * h * 4) as usize { return None; } Some(Pic { w: w as i32, h: h as i32, px: i.0.chunks_exact(4).map(|c| u32::from_le_bytes(c.try_into().unwrap())).collect() }) }
/// One of those who fetch them. The helper starts with the first picture and goes when nobody wanted one for a while.
pub fn hand(s: &(Mutex<Shared>, Condvar), wake: &Wake) {
    let mut it: Option<Maker> = None;
    loop {
        let k = { let mut g = s.0.lock().unwrap(); let idle = std::time::Instant::now(); loop { if g.over { if let Some(m) = it { m.end(); } return; } if let Some(k) = g.next(true) { break k; } g = s.1.wait_timeout(g, pics::left(idle)).unwrap().0; if pics::left(idle).is_zero() && g.leaves() { drop(g); if let Some(m) = it { m.end(); } return; } } };
        let p = fetch(&mut it, &k, s); s.0.lock().unwrap().done.push((k, p)); wake();
    }
}
#[cfg(not(test))]
fn fetch(it: &mut Option<Maker>, k: &Key, s: &(Mutex<Shared>, Condvar)) -> Option<Pic> {
    let h = how(crate::list::end(&k.0.to_lowercase()))?;
    // One that was there before may have gone since the last picture. That isn't this file's fault: once more, with a new one.
    let mut again = true;
    loop {
        let old = it.is_some() && std::mem::take(&mut again); pics::begin(); let t = std::time::Instant::now(); if it.is_none() { *it = Maker::start(); } if !it.as_mut().is_some_and(|m| m.ask(k, h)) { pics::done(); if let Some(m) = it.take() { m.end(); } if old { continue; } note(Problem::Pictures, Detail::None); return None; }
        enum End { Good(Option<Pic>), Fell, Late, /** Something wants to be deleted, and the file may be in it. */ Aside }
        let e = loop { match it.as_ref().unwrap().said.recv_timeout(Duration::from_millis(10)) { Ok(Told::Pic(p)) => break End::Good(p), Ok(Told::Facts(_)) | Err(RecvTimeoutError::Disconnected) => break End::Fell, Err(_) => { if s.0.lock().unwrap().over { break End::Late; } if pics::held() && t.elapsed() > Duration::from_millis(40) { break End::Aside; } if t.elapsed() > LONGEST { break End::Late; } } } };
        // Whoever has a file open lets go of it at once by ending.
        if !matches!(e, End::Good(_)) { it.take().unwrap().end(); } pics::done();
        match e { End::Good(p) => return p, End::Aside => {} End::Fell if old => {} End::Fell | End::Late => { if !s.0.lock().unwrap().over { note(Problem::Pictures, Detail::None); } return None; } }
    }
}
/// Tests have no program that could be started for it: the box, in a colour of its own.
#[cfg(test)]
fn fetch(_: &mut Option<Maker>, k: &Key, _: &(Mutex<Shared>, Condvar)) -> Option<Pic> { pics::begin(); pics::done(); if k.0.contains("broken") { return None; } let (w, h) = match how(crate::list::end(&k.0.to_lowercase()))? { How::Inside => (k.3 .0, (k.3 .0 * 9 / 16).min(k.3 .1)), How::Sign => k.3 }; Some(Pic { w, h, px: (0..w * h).map(|i| 0xff00_0000 | ((i / w * 120 / h + 40) as u32) << 16 | 0x5000 | (i % w * 120 / w + 90) as u32).collect() }) }

// ---- the side of the helper ----

pub fn serve() -> bool { if std::env::args().nth(1).as_deref() != Some("--pictures") { return false; } run(); true }
fn run() {
    use windows::Win32::System::{Com::{CoInitializeEx, COINIT_APARTMENTTHREADED}, Threading::{GetCurrentProcess, TerminateProcess}};
    // Without a goodbye to the code of others: some of it hangs exactly there.
    fn end() -> ! { unsafe { let _ = TerminateProcess(GetCurrentProcess(), 0); } std::process::exit(0) }
    unsafe { /* No window of Windows' about a program that fell. */ windows_sys::Win32::System::Diagnostics::Debug::SetErrorMode(0x8003); let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED); }
    // Read beside the work: when Kaidō goes, this goes with it, whatever it is in the middle of.
    let (tell, todo) = channel::<Vec<u8>>(); std::thread::spawn(move || { let mut i = std::io::stdin().lock(); while let Some(b) = frame(&mut i) { if tell.send(b).is_err() { break; } } end(); });
    while let Ok(b) = todo.recv() {
        if b.starts_with(&Told::FACTS.to_le_bytes()) { if !facts::answer(In(&b[4..])).send(&mut std::io::stdout().lock()) { break; } continue; }
        let mut i = In(&b); let p = (|| { let (w, h, sign, path) = (i.n()? as i32, i.n()? as i32, i.n()? != 0, i.s()?); if !(1..=SIDE).contains(&w) || !(1..=SIDE).contains(&h) { return None; } unsafe { made(&path, w, h, sign) } })();
        let mut o = Out::default(); match &p { Some(p) => { o = o.n(p.w as u32).n(p.h as u32); o.0.reserve(p.px.len() * 4); for x in &p.px { o.0.extend(x.to_le_bytes()); } } None => o = o.n(0).n(0) } if !o.send(&mut std::io::stdout().lock()) { break; }
    }
    end()
}
unsafe fn made(path: &str, w: i32, h: i32, sign: bool) -> Option<Pic> { unsafe {
    use windows::{core::HSTRING, Win32::{Foundation::SIZE, Graphics::Gdi::*, System::Com::IBindCtx, UI::Shell::*}};
    let i: IShellItemImageFactory = SHCreateItemFromParsingName(&HSTRING::from(path), None::<&IBindCtx>).ok()?; let b = i.GetImage(SIZE { cx: w, cy: h }, if sign { SIIGBF_ICONONLY } else { SIIGBF_THUMBNAILONLY }).ok()?;
    let p = (|| {
        let mut s = BITMAP::default(); if GetObjectW(b.into(), size_of::<BITMAP>() as i32, Some(&mut s as *mut _ as _)) == 0 { return None; } let (bw, bh) = (s.bmWidth, s.bmHeight.abs()); if !(1..=SIDE).contains(&bw) || !(1..=SIDE).contains(&bh) { return None; }
        let mut px = vec![0u32; (bw * bh) as usize]; let mut f = BITMAPINFO { bmiHeader: BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: bw, biHeight: -bh, biPlanes: 1, biBitCount: 32, ..Default::default() }, ..Default::default() }; let dc = CreateCompatibleDC(None); let n = GetDIBits(dc, b, 0, bh as u32, Some(px.as_mut_ptr() as _), &mut f, DIB_RGB_COLORS); let _ = DeleteDC(dc); if n == 0 { return None; }
        // Most know nothing of transparency: then all of it covers. Otherwise no colour may be stronger than what it covers.
        if s.bmBitsPixel < 32 || px.iter().all(|p| p >> 24 == 0) { for p in &mut px { *p |= 0xff00_0000; } } else { for p in &mut px { let a = *p >> 24; if a < 255 { let c = |s: u32| (*p >> s & 255).min(a) << s; *p = a << 24 | c(16) | c(8) | c(0); } } }
        Some(fitted(Pic { w: bw, h: bh, px }, w, h))
    })(); let _ = DeleteObject(b.into()); p
} }
/// Some give back more than was asked for. Each point becomes the middle of those it stands for.
pub fn fitted(p: Pic, w: i32, h: i32) -> Pic {
    if p.w <= w && p.h <= h { return p; } let k = (w as f64 / p.w as f64).min(h as f64 / p.h as f64); let (nw, nh) = (((p.w as f64 * k) as i32).clamp(1, w), ((p.h as f64 * k) as i32).clamp(1, h)); let mut px = Vec::with_capacity((nw * nh) as usize);
    for y in 0..nh { let (a, b) = (y * p.h / nh, ((y + 1) * p.h / nh).max(y * p.h / nh + 1)); for x in 0..nw { let (c, d) = (x * p.w / nw, ((x + 1) * p.w / nw).max(x * p.w / nw + 1)); let mut s = [0u64; 4]; for q in a..b { for v in &p.px[(q * p.w + c) as usize..(q * p.w + d) as usize] { for (i, s) in s.iter_mut().enumerate() { *s += (v >> (i * 8) & 255) as u64; } } } let n = ((b - a) * (d - c)) as u64; px.push(s.iter().enumerate().map(|(i, s)| (((s + n / 2) / n) as u32) << (i * 8)).sum()); } }
    Pic { w: nw, h: nh, px }
}

#[cfg(test)]
#[test]
fn a_picture_from_outside() {
    // What is said on the way is understood, and nonsense is no picture.
    let say = |w: u32, h: u32, n: usize| heard(&{ let mut o = Out::default().n(w).n(h); o.0.extend(vec![7u8; n]); o.0 }); assert!(say(3, 2, 24).is_some_and(|p| p.px == vec![0x0707_0707; 6])); for (w, h, n) in [(0, 0, 0), (3, 2, 23), (3, 2, 28), (0, 5, 0), (70_000, 70_000, 4), (5000, 1, 20_000)] { assert!(say(w, h, n).is_none()); } assert!(heard(&[1, 2]).is_none());
    let p = fitted(Pic { w: 400, h: 200, px: vec![0xff20_4060; 80_000] }, 100, 100); assert_eq!((p.w, p.h, p.px.len()), (100, 50, 5000)); assert!(p.px.iter().all(|p| *p == 0xff20_4060)); let p = fitted(Pic { w: 7, h: 900, px: vec![1; 6300] }, 50, 50); assert_eq!((p.w, p.h), (1, 50)); assert_eq!(fitted(Pic { w: 9, h: 9, px: vec![1; 81] }, 50, 50).w, 9);
    assert_eq!((how("mp4"), how("exe"), how("txt"), how("png")), (Some(How::Inside), Some(How::Sign), None, None));
}

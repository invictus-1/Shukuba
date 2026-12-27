//! Kaidō's logo, a folder with a road on it, drawn at any size and in every theme's colours. One drawing for the window, the clock, the setup, the shortcuts
//! and the program file, whose own icon (`kaido.ico`) is written by the test at the end and stays green.
use crate::{gfx::Canvas, gfx::R, others::Pic, path, theme};
use std::{cell::RefCell, sync::Arc};
use windows_sys::Win32::{Foundation::HWND, UI::{HiDpi::*, WindowsAndMessaging::*}};

/// Each from the top downwards: the ground, the front of the folder, its back, the road.
struct Dye { ground: [u32; 2], front: [u32; 2], back: [u32; 2], road: [u32; 2], light: bool }
const fn d(ground: [u32; 2], front: [u32; 2], back: [u32; 2], road: [u32; 2], light: bool) -> Dye { Dye { ground, front, back, road, light } }
/// In the order of `theme::ALL`.
static DYES: [Dye; 8] = [
    d([0x22384a, 0x0b121b], [0x8ff3da, 0x37b79a], [0x2f8f80, 0x1d6259], [0xffe9b0, 0xf0b95c], false),
    d([0x17503c, 0x071d18], [0x8df7be, 0x22b580], [0x2fa57c, 0x17704f], [0xfffdf2, 0xffe7b3], false),
    d([0x43306b, 0x150f26], [0xdcc8ff, 0x9468ea], [0x7a55c0, 0x523590], [0xfff0d8, 0xffb784], false),
    d([0xffffff, 0xdfe8ee], [0x2fa79a, 0x0e665f], [0x0f5c56, 0x0a453f], [0xffffff, 0xe3f4f1], true),
    d([0xfffafb, 0xfadbe4], [0xf58bb0, 0xc43c70], [0xa83460, 0x86244b], [0xffffff, 0xffe6ee], true),
    d([0x17406a, 0x081626], [0x93d8ff, 0x2f8ee6], [0x2a6fb4, 0x1a4c82], [0xfff3dc, 0xffc39c], false),
    d([0x5a2c1a, 0x1d0f0a], [0xffbd7a, 0xec6a2c], [0xb84a20, 0x863112], [0xfff4c8, 0xf7cb5e], false),
    d([0x37373d, 0x0d0d0f], [0xfbf8f0, 0xd3cdbf], [0x918c82, 0x66625b], [0xff7d6e, 0xd8382f], false),
];
/// The green one, wherever the logo can't follow the theme.
pub const GREEN: usize = 1;

/// How much of every point lies inside, 0 to 1.
fn inside(d: &str, size: usize, k: f32) -> Vec<f32> {
    const N: usize = 8; let v = path::parse(d); let mut out = vec![0f32; size * size];
    for y in 0..size { let row = &mut out[y * size..][..size]; for s in 0..N {
        let at = (y as f32 + (s as f32 + 0.5) / N as f32) / k; let mut x: Vec<f32> = vec![];
        for l in &v { for (a, b) in l.iter().zip(l.iter().cycle().skip(1)).take(l.len()) { if (a.1 <= at) != (b.1 <= at) { x.push((a.0 + (b.0 - a.0) * (at - a.1) / (b.1 - a.1)) * k); } } }
        x.sort_by(f32::total_cmp);
        for p in x.chunks_exact(2) { let (a, b) = (p[0].max(0.0), p[1].min(size as f32)); for i in a as usize..(b.ceil() as usize).min(size) { row[i] += (b.min(i as f32 + 1.0) - a.max(i as f32)).max(0.0) / N as f32; } }
    } } out
}
fn rounded(x: f32, y: f32, r: f32, b: f32, c: f32) -> String { format!("M{} {y}H{}A{c} {c} 0 0 1 {r} {}V{}A{c} {c} 0 0 1 {} {b}H{}A{c} {c} 0 0 1 {x} {}V{}A{c} {c} 0 0 1 {} {y}Z", x + c, r - c, y + c, b - c, r - c, x + c, b - c, y + c, x + c) }

/// The logo of a theme. The colours aren't mixed with how much they cover, as icons want them.
pub fn plain(theme: usize, size: i32) -> Vec<u32> {
    let c = &DYES[theme.min(DYES.len() - 1)]; let n = size.max(8) as usize; let k = n as f32 / 128.0; let small = n <= 28;
    // Small, the folder fills more of the tile, its edges lie on whole points, and the road is wider: otherwise it becomes mud.
    let (back, front, way, at) = if small {
        let on = |v: f32| (v * k).round() / k; let (l, r, t, m, b) = (on(9.0), on(119.0), on(22.0), on(38.0), on(110.0)); let h = 10.0;
        (format!("M{l} {}Q{l} {t} {} {t}H{}L{} {}H{}Q{r} {} {r} {}V{}H{l}Z", t + h, l + h, on(48.0), on(48.0) + (m - t) * 0.62, t + (m - t) * 0.62, r - h, t + (m - t) * 0.62, m + 2.0, m + 14.0), rounded(l, m, r, b, h),
         format!("M26 {b}C26 88 73 90 72 76C71 64 44 66 48 {m}H70C69 54 108 54 108 74C108 92 80 92 85 {b}Z"), [t, m, b])
    } else { ("M14 38Q14 26 26 26H47Q53 26 56 30L61 36H102Q114 36 114 48V62H14Z".into(), rounded(14.0, 45.0, 114.0, 106.0, 12.0), "M32 106C32 87 83 89 79 74C76 64 51 66 55 45H67C65 58 99 56 101 73C103 91 75 91 79 106Z".into(), [26.0, 45.0, 106.0]) };
    let end = if small { at[1] + 14.0 } else { 62.0 }; let tile = inside(&rounded(0.0, 0.0, 128.0, 128.0, 28.0), n, k); let rim = if small { (1.0 / k).min(5.0) } else { 2.6 }; let core = inside(&rounded(rim, rim, 128.0 - rim, 128.0 - rim, 28.0 - rim), n, k);
    let of = |a: [u32; 2], y: f32, t: f32, b: f32| { let u = ((y - t) / (b - t)).clamp(0.0, 1.0); [16, 8, 0].map(|s| { let f = |c: u32| (c >> s & 255) as f32; f(a[0]) + (f(a[1]) - f(a[0])) * u }) };
    let parts = [(inside(&back, n, k), c.back, at[0], end), (inside(&front, n, k), c.front, at[1], at[2]), (inside(&way, n, k), c.road, at[1], at[2])]; let (edge, much) = if c.light { (0.0, 0.16) } else { (255.0, 0.24) };
    (0..n * n).map(|i| { let y = ((i / n) as f32 + 0.5) / k; let mut p = of(c.ground, y, 0.0, 128.0); for (m, d, t, b) in &parts { if m[i] > 0.0 { let q = of(*d, y, *t, *b); for (p, q) in p.iter_mut().zip(q) { *p += (q - *p) * m[i].min(1.0); } } }
        let e = (tile[i] - core[i]).clamp(0.0, 1.0) * much; for p in &mut p { *p += (edge - *p) * e; } let v = |f: f32| f.round().clamp(0.0, 255.0) as u32; v(tile[i] * 255.0) << 24 | v(p[0]) << 16 | v(p[1]) << 8 | v(p[2]) }).collect()
}
/// The same, ready to be laid on a picture.
fn pic(theme: usize, size: i32) -> Arc<Pic> { let px = plain(theme, size).into_iter().map(|p| { let a = p >> 24; let m = |s: u32| ((p >> s & 255) * a + 127) / 255 << s; a << 24 | m(16) | m(8) | m(0) }).collect(); Arc::new(Pic { w: size, h: size, px }) }
thread_local! { static DRAWN: RefCell<Vec<(usize, i32, Arc<Pic>)>> = const { RefCell::new(vec![]) }; static WORN: RefCell<Option<(usize, u32, [HICON; 2])>> = const { RefCell::new(None) }; }
/// The logo of the theme that is worn. Drawn once for each size.
pub fn draw(cv: &mut Canvas, x: i32, y: i32, size: i32) { if less("logo") { return; } let t = theme::index(); let p = DRAWN.with(|v| { let mut v = v.borrow_mut(); if let Some(p) = v.iter().find(|p| (p.0, p.1) == (t, size)) { return p.2.clone(); } if v.len() > 24 { v.clear(); } let p = pic(t, size); v.push((t, size, p.clone())); p }); cv.face(&p, R::new(x, y, size, size)); }

/// One picture of an icon, the way Windows keeps it: from the bottom upwards, and an empty mask behind it.
fn block(theme: usize, size: i32) -> Vec<u8> {
    let p = plain(theme, size); let n = size as usize; let mut b: Vec<u8> = [40u32, size as u32, size as u32 * 2, 1 | 32 << 16, 0, 0, 0, 0, 0, 0].iter().flat_map(|v| v.to_le_bytes()).collect();
    for r in p.chunks(n).rev() { b.extend(r.iter().flat_map(|c| c.to_le_bytes())); } b.resize(b.len() + n.div_ceil(32) * 4 * n, 0); b
}
/// A whole icon file.
pub fn file(theme: usize, sizes: &[i32]) -> Vec<u8> {
    let v: Vec<Vec<u8>> = sizes.iter().map(|s| block(theme, *s)).collect(); let mut out = vec![0, 0, 1, 0, sizes.len() as u8, 0]; let mut at = 6 + 16 * sizes.len();
    for (s, b) in sizes.iter().zip(&v) { let w = if *s > 255 { 0 } else { *s as u8 }; out.extend([w, w, 0, 0, 1, 0, 32, 0]); out.extend((b.len() as u32).to_le_bytes()); out.extend((at as u32).to_le_bytes()); at += b.len(); } for b in v { out.extend(b); } out
}
fn icon(theme: usize, size: i32) -> HICON { let b = block(theme, size); unsafe { CreateIconFromResourceEx(b.as_ptr(), b.len() as u32, 1, 0x30000, size, size, LR_DEFAULTCOLOR) } }
/// The window's icon in the theme's colours, for the taskbar and for changing between windows. Costs nothing when it is the same already.
/// Only in a build for tests: one part of the logo left out.
#[cfg(feature = "breaks")]
fn less(s: &str) -> bool { std::env::var("KAIDO_LESS").is_ok_and(|v| v.split(' ').any(|p| p == s)) }
#[cfg(not(feature = "breaks"))]
fn less(_: &str) -> bool { false }
pub fn wear(h: HWND) -> bool { if less("icon") { return false; } unsafe {
    let (t, d) = (theme::index(), GetDpiForWindow(h).max(96)); WORN.with(|w| { let mut w = w.borrow_mut(); if w.is_some_and(|w| (w.0, w.1) == (t, d)) { return false; }
        let new = [icon(t, GetSystemMetricsForDpi(SM_CXSMICON, d)), icon(t, GetSystemMetricsForDpi(SM_CXICON, d))]; if new.iter().any(|i| i.is_null()) { for i in new { if !i.is_null() { DestroyIcon(i); } } return false; }
        for (k, i) in [ICON_SMALL, ICON_BIG].into_iter().zip(new) { SendMessageW(h, WM_SETICON, k as _, i as _); } if let Some(old) = w.replace((t, d, new)) { for i in old.2 { DestroyIcon(i); } } true })
} }
/// The small icon that is worn, for the place beside the clock.
pub fn small() -> Option<HICON> { if less("sign") { return None; } WORN.with(|w| w.borrow().map(|w| w.2[0])) }

// ---- the taskbar ----

/// Kaidō's name for the taskbar. With a shortcut in Start, the taskbar shows that one's icon and never looks at the window's again (seen in the throwaway Windows, `bar-icon-test.ps1`).
/// A window with a name that no shortcut has is asked for its own icon each time.
const TAG: &str = "invictus-1.Kaido";
/// Whether a shortcut to the installed Kaidō is pinned that doesn't know the name. Then the window has to go without it as well: otherwise there would be two buttons. Only read, never written.
fn pinned_without(dir: &std::path::Path, exe: &str) -> bool {
    let low = |b: &[u8]| b.to_ascii_lowercase(); let two = |s: &str| low(&s.encode_utf16().flat_map(|c| c.to_le_bytes()).collect::<Vec<_>>()); let one = low(exe.as_bytes()); let (wide, tag) = (two(exe), two(TAG)); let has = |b: &[u8], n: &[u8]| b.windows(n.len()).any(|w| w == n);
    std::fs::read_dir(dir).into_iter().flatten().flatten().filter(|e| e.path().extension().is_some_and(|x| x.eq_ignore_ascii_case("lnk")) && e.metadata().is_ok_and(|m| m.len() < 65536)).filter_map(|e| std::fs::read(e.path()).ok()).map(|b| low(&b)).any(|b| (has(&b, &one) || has(&b, &wide)) && !has(&b, &tag))
}
/// Before the window appears. Only the installed Kaidō has shortcuts, so only that one needs it.
pub fn tag(h: HWND) { if less("tag") { return; }
    use windows::{core::PWSTR, Win32::{Foundation::{HWND as W, PROPERTYKEY}, System::{Com::StructuredStorage::{PROPVARIANT, PROPVARIANT_0, PROPVARIANT_0_0, PROPVARIANT_0_0_0}, Variant::{VT_EMPTY, VT_LPWSTR}}, UI::Shell::{PropertiesSystem::{IPropertyStore, SHGetPropertyStoreForWindow}}}}; use std::mem::ManuallyDrop;
    static MINE: std::sync::OnceLock<bool> = std::sync::OnceLock::new(); if !*MINE.get_or_init(crate::setup::am_installed) { return; }
    let plain = crate::bin::known(&windows_sys::Win32::UI::Shell::FOLDERID_UserPinned).is_some_and(|d| pinned_without(&std::path::Path::new(&d).join("TaskBar"), crate::setup::EXE));
    const KEY: PROPERTYKEY = PROPERTYKEY { fmtid: windows::core::GUID::from_u128(0x9F4C2855_9F79_4B39_A8D0_E1D42DE1D5F3), pid: 5 };
    thread_local! { static SAID: std::cell::Cell<Option<bool>> = const { std::cell::Cell::new(None) }; } if SAID.get() == Some(!plain) || (plain && SAID.get().is_none()) { return; } let mut s = crate::safe::wide(TAG);
    let v = ManuallyDrop::new(PROPVARIANT { Anonymous: PROPVARIANT_0 { Anonymous: ManuallyDrop::new(PROPVARIANT_0_0 { vt: if plain { VT_EMPTY } else { VT_LPWSTR }, wReserved1: 0, wReserved2: 0, wReserved3: 0, Anonymous: PROPVARIANT_0_0_0 { pwszVal: PWSTR(if plain { std::ptr::null_mut() } else { s.as_mut_ptr() }) } }) } });
    if unsafe { SHGetPropertyStoreForWindow::<IPropertyStore>(W(h as _)).and_then(|p| { p.SetValue(&KEY, &*v)?; p.Commit() }) }.is_ok() { SAID.set(Some(!plain)); }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn out() -> std::path::PathBuf { let d = crate::bin::home().join("shots"); std::fs::create_dir_all(&d).unwrap(); d }
    /// Writes `kaido.ico` and the pictures it is judged by.
    #[test]
    fn the_mark() {
        let sizes = [16, 20, 24, 28, 32, 40, 48, 64]; let mut cv = Canvas::new(1.0); cv.resize(1500, 1240); let all = cv.full();
        for (half, ground) in [(0, 0x202024u32), (1, 0xecedf1)] { cv.fill(R::new(0, half * 620, all.w, 620), ground); for t in 0..8 { let mut x = 10; for s in sizes { theme::try_on(t); let y = half * 620 + 8 + t as i32 * 76; draw(&mut cv, x, y, s); x += s + 12; } } }
        // The small ones again, six times as large, point by point.
        for (half, _) in [(0, 0), (1, 0)] { for (c, s) in [16, 20, 24, 32].into_iter().enumerate() { for (r, t) in [1usize, 3, 7].into_iter().enumerate() { let p = pic(t, s); let q = 6; let (x0, y0) = (400 + [0, 110, 245, 405][c], half * 620 + 8 + r as i32 * 204); for y in 0..s * q { for x in 0..s * q { let v = p.px[(y / q * s + x / q) as usize]; cv.picture(x0 + x, y0 + y, 1, 1, &[v]); } } } } }
        for (r, t) in [1usize, 3, 7].into_iter().enumerate() { let p = pic(t, 256); cv.picture(1060, 10 + r as i32 * 270, 256, 256, &p.px); } cv.png(&out().join("80 mark.png"));
        std::fs::write(out().join("kaido.ico"), file(GREEN, &[16, 20, 24, 32, 40, 48, 64, 96, 128, 256])).unwrap(); let raw: Vec<u8> = plain(GREEN, 1024).iter().flat_map(|c| c.to_le_bytes()).collect(); std::fs::write(out().join("mark 1024.bgra"), raw).unwrap(); theme::try_on(0);
    }
    #[test]
    fn a_pin_without_the_name() {
        let d = crate::bin::home().join("pins"); std::fs::create_dir_all(&d).unwrap(); let two = |s: &str| s.encode_utf16().flat_map(|c| c.to_le_bytes()).collect::<Vec<u8>>(); let is = || pinned_without(&d, "Kaido.exe"); assert!(!is() && !pinned_without(&d.join("no"), "Kaido.exe"));
        std::fs::write(d.join("a.lnk"), two(r"C:\p\Other.exe")).unwrap(); std::fs::write(d.join("b.txt"), "Kaido.exe").unwrap(); assert!(!is()); std::fs::write(d.join("c.lnk"), [vec![1u8, 0, 7], two(r"C:\p\KAIDO.exe"), two(TAG)].concat()).unwrap(); assert!(!is());
        std::fs::write(d.join("d.lnk"), [vec![1u8, 7], b"C:\\p\\Kaido.exe".to_vec()].concat()).unwrap(); let t = std::time::Instant::now(); assert!(is()); println!("{} µs", t.elapsed().as_micros()); std::fs::write(d.join("d.lnk"), two(r"x\kaido.EXE")).unwrap(); assert!(is());
    }
    /// What Windows keeps has to be the same as what is drawn, and it has to be quick: it happens while a window opens.
    #[test]
    fn an_icon_is_one() {
        assert_eq!(DYES.len(), theme::ALL.len()); for t in 0..8 { for s in [16, 24, 32, 48, 256] { let p = plain(t, s); let n = s as usize; assert_eq!((p[0] >> 24, p[n * n / 2 + n / 2] >> 24), (0, 255), "{t} {s}"); } let i = icon(t, 32); assert!(!i.is_null()); unsafe { DestroyIcon(i); } }
        for t in [0, 2, 6] { for s in [16, 32] { for u in 0..8 { if u != t { assert_ne!(plain(t, s), plain(u, s)); } } } }
        let t = std::time::Instant::now(); for _ in 0..10 { std::hint::black_box((plain(2, 16), plain(2, 32))); } println!("both sizes in {} µs", t.elapsed().as_micros() / 10);
        let f = file(3, &[16, 256]); assert_eq!((f[4], f[6], f[22]), (2, 16, 0)); let at = u32::from_le_bytes(f[34..38].try_into().unwrap()) as usize; assert_eq!(f[at..at + 4], 40u32.to_le_bytes()); assert_eq!(f.len(), at + 40 + 256 * 256 * 4 + 32 * 256);
    }
}

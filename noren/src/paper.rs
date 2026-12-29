//! Our taskbar's own glass: the desktop's picture as it would be seen through frosted glass, worked out once.
//! Windows' own glass comes and goes by itself beside maximised windows, many times a minute: the whole taskbar flickered. This one is only a picture and never changes by itself.
use crate::{apps::Pic, wall};
use std::{path::PathBuf, time::SystemTime};
use windows::{core::PCWSTR, Win32::{System::Com::*, UI::Shell::*}};

/// How the picture lies on the screen.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Lies { Fill, Fit, Stretch, Span }
/// So far apart are the places where the colour is measured, and so wide it is mixed around each. In pixels of the screen.
const CELL: i32 = 48; const WIDE: i32 = 150;
/// Colours in rows of `cols`, from the left edge and the lower edge up, `CELL` apart.
#[derive(Clone, PartialEq, Debug)]
pub struct Paper { cols: usize, rows: usize, c: Vec<[f32; 3]> }
type Box4 = (i32, i32, i32, i32);
impl Paper {
    /// `at`: the screen, `whole`: all screens together. Both left, top, wide, high. `high`: so much of its lower edge is needed.
    pub fn new(p: Option<&Pic>, lies: Lies, plain: u32, at: Box4, whole: Box4, high: i32) -> Paper {
        let (cols, rows) = ((at.2 / CELL + 2) as usize, (high / CELL + 2) as usize); let rgb = |c: u32| [(c >> 16 & 255) as f32, (c >> 8 & 255) as f32, (c & 255) as f32]; let mut v = Vec::with_capacity(cols * rows);
        let on = if lies == Lies::Span { whole } else { at }; let one = |x: i32, y: i32| -> [f32; 3] { let Some(p) = p else { return rgb(plain) }; let (w, h) = (on.2 as f32, on.3 as f32); let (pw, ph) = (p.w as f32, p.h as f32);
            let (kx, ky) = match lies { Lies::Stretch => (w / pw, h / ph), Lies::Fit => { let k = (w / pw).min(h / ph); (k, k) } _ => { let k = (w / pw).max(h / ph); (k, k) } };
            let (u, v) = (((x - on.0) as f32 - (w - pw * kx) / 2.0) / kx, ((y - on.1) as f32 - (h - ph * ky) / 2.0) / ky); if u < 0.0 || v < 0.0 || u >= pw || v >= ph { return rgb(plain); } rgb(p.px[v as usize * p.w as usize + u as usize]) };
        for r in 0..rows as i32 { for c in 0..cols as i32 { let (mx, my) = (at.0 + c * CELL, at.1 + at.3 - 1 - r * CELL); let mut s = [0f32; 3]; let mut n = 0f32;
            for j in -4..=4 { for i in -6..=6 { let (x, y) = (mx + i * WIDE / 6, my + j * WIDE / 6); if x < at.0 || y < at.1 || x >= at.0 + at.2 || y >= at.1 + at.3 { continue; } let f = 1.0 / (1.0 + (i * i + j * j) as f32 / 12.0); let q = one(x, y); for k in 0..3 { s[k] += q[k] * f; } n += f; } }
            v.push(s.map(|x| if n > 0.0 { x / n } else { 0.0 })); } }
        Paper { cols, rows, c: v }
    }
    /// What lies behind a window: `x` from the left edge of the screen, `low` its lower edge from the lower edge of the screen up.
    pub fn behind(&self, x: i32, low: i32, w: i32, h: i32) -> Vec<u32> {
        let mut out = Vec::with_capacity((w * h).max(0) as usize); let at = |c: usize, r: usize| self.c[r.min(self.rows - 1) * self.cols + c.min(self.cols - 1)];
        for y in 0..h { let up = (low + h - 1 - y).max(0) as f32 / CELL as f32; let (r, b) = (up as usize, up.fract()); for i in 0..w { let u = (x + i).max(0) as f32 / CELL as f32; let (c, a) = (u as usize, u.fract()); let (p, q, s, t) = (at(c, r), at(c + 1, r), at(c, r + 1), at(c + 1, r + 1));
            // A little unevenness that nobody sees by itself: without it soft colours lie in stripes.
            let grain = ((x + i).wrapping_mul(0x4f1b_bcdd) ^ y.wrapping_mul(0x2545_f491)).wrapping_mul(0x27d4_eb2d) >> 24 & 255; let grain = grain as f32 / 255.0;
            let f = |k: usize| ((p[k] + (q[k] - p[k]) * a) * (1.0 - b) + (s[k] + (t[k] - s[k]) * a) * b + grain + 0.02).min(255.0) as u32; out.push(f(0) << 16 | f(1) << 8 | f(2)); } } out
    }
}
/// Puts what was drawn half see-through over what lies behind: afterwards it is an ordinary, solid picture.
pub fn lay(px: &mut [u32], behind: impl Fn(usize) -> u32) { for (i, o) in px.iter_mut().enumerate() { let n = *o >> 24; if n == 0 { continue; } let b = behind(i); let f = |s: u32| ((*o >> s & 255) + ((b >> s & 255) * n + 127) / 255).min(255) << s; *o = f(0) | f(8) | f(16); } }

fn themes() -> PathBuf { PathBuf::from(std::env::var_os("APPDATA").unwrap_or_default()).join(r"Microsoft\Windows\Themes") }
/// Windows writes its own copy whenever the picture changes, by hand or by itself. This says when that was.
pub fn changed() -> Option<SystemTime> { std::fs::read_dir(themes()).ok()?.flatten().filter(|f| f.file_name().to_string_lossy().starts_with("Transcoded")).filter_map(|f| f.metadata().ok()?.modified().ok()).max() }
/// Asks Windows what lies on each of these screens. Only reads. Takes a moment: never on a thread that draws. Has to be asked from a thread with COM.
pub fn all(screens: &[(isize, Box4, i32)]) -> Vec<(isize, Paper)> { unsafe {
    let whole = screens.iter().fold(None, |a: Option<Box4>, s| Some(match a { None => s.1, Some(a) => { let (x, y) = (a.0.min(s.1.0), a.1.min(s.1.1)); (x, y, (a.0 + a.2).max(s.1.0 + s.1.2) - x, (a.1 + a.3).max(s.1.1 + s.1.3) - y) } })).unwrap_or_default();
    let mut lies = Lies::Fill; let mut plain = 0u32; let mut found: Vec<(Box4, String, u32)> = vec![];
    if let Ok(d) = CoCreateInstance::<_, IDesktopWallpaper>(&DesktopWallpaper, None, CLSCTX_ALL) {
        lies = match d.GetPosition() { Ok(DWPOS_FIT) => Lies::Fit, Ok(DWPOS_STRETCH) => Lies::Stretch, Ok(DWPOS_SPAN) => Lies::Span, _ => Lies::Fill }; plain = d.GetBackgroundColor().map_or(0, |c| (c.0 & 0xff) << 16 | c.0 & 0xff00 | c.0 >> 16 & 0xff);
        for i in 0..d.GetMonitorDevicePathCount().unwrap_or(0).min(16) { let Ok(id) = d.GetMonitorDevicePathAt(i) else { continue }; if let Ok(r) = d.GetMonitorRECT(PCWSTR(id.0)) { let f = d.GetWallpaper(PCWSTR(id.0)).map_or(String::new(), |p| { let s = p.to_string().unwrap_or_default(); CoTaskMemFree(Some(p.0 as _)); s }); found.push(((r.left, r.top, r.right - r.left, r.bottom - r.top), f, i)); } CoTaskMemFree(Some(id.0 as _)); }
    }
    let mut had: Vec<(PathBuf, Option<Pic>)> = vec![]; let mut out = vec![];
    for (s, at, high) in screens { let (f, i) = found.iter().find(|m| m.0 == *at).map_or((String::new(), 0), |m| (m.1.clone(), m.2)); let t = themes();
        // The picture itself may have been moved or thrown away since: Windows shows its own copy then. No name at all means a plain colour.
        let files = if f.is_empty() && !found.is_empty() { vec![] } else { vec![PathBuf::from(&f), t.join(format!("Transcoded_{i:03}")), t.join("TranscodedWallpaper")] }; let mut pic = None;
        for f in files { if !had.iter().any(|h| h.0 == f) { let p = if f.is_file() { wall::make(&f.to_string_lossy()) } else { None }; had.push((f.clone(), p)); } if had.iter().any(|h| h.0 == f && h.1.is_some()) { pic = Some(f); break; } }
        out.push((*s, Paper::new(pic.and_then(|f| had.iter().find(|h| h.0 == f)?.1.as_ref()), lies, plain, *at, whole, *high))); }
    out
} }

#[cfg(test)]
mod tests {
    use super::*;
    fn halves() -> Pic { Pic { w: 200, h: 100, px: (0..20000).map(|i| if i % 200 < 100 { 0xff0000 } else { 0x0000ff }).collect() } }
    #[test]
    fn where_it_lies() {
        let at = (0, 0, 2000, 1000); let p = halves(); let a = Paper::new(Some(&p), Lies::Fill, 0, at, at, 72); let v = a.behind(0, 0, 2000, 72); assert_eq!(v.len(), 144000); assert_eq!((v[100] & 0xff00ff, v[1900] & 0xff00ff), (0xff0000, 0xff)); let m = v[1000]; assert!((m >> 16) > 90 && (m & 255) > 90, "{m:06x}");
        // The second of two screens under one picture shows its right half only; one that fits leaves the edge plain.
        let two = (2000, 0, 2000, 1000); let s = Paper::new(Some(&p), Lies::Span, 0, two, (0, 0, 4000, 1000), 72); assert!(s.behind(300, 0, 1500, 9).iter().all(|c| c >> 16 == 0 || c >> 16 == 1)); let f = Paper::new(Some(&p), Lies::Fit, 0x00ff00, (0, 0, 1000, 1000), at, 48); assert!(f.behind(0, 0, 900, 48).iter().all(|c| c >> 8 & 255 == 255)); assert_eq!(Paper::new(None, Lies::Fill, 0x102030, at, at, 48).behind(5, 3, 1, 1)[0] >> 16, 0x10);
    }
    #[test]
    fn solid_afterwards() { let mut v = [0x00123456u32, 51 << 24 | 0x202020, 255 << 24]; lay(&mut v, |_| 0xffffff); assert_eq!(v, [0x123456, 0x535353, 0xffffff]); }
}

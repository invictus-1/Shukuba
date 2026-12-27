//! A picture of one's own behind the menu. It is made ready once, when it is chosen, and kept small in Noren's own folder: opening the menu never touches the picture itself.
use crate::{apps::Pic, gfx::blend, theme, wide};
use std::path::Path;
use windows::{core::PCWSTR, Win32::{Foundation::GENERIC_READ, Graphics::Imaging::*, System::Com::*}};

/// The longer side of what is kept.
const SIDE: u32 = 1600; const HEAD: &[u8; 8] = b"NorenBG1";
pub fn is_one(name: &str) -> bool { let n = name.to_lowercase(); [".jpg", ".jpeg", ".png", ".bmp", ".gif", ".webp", ".tif", ".tiff"].iter().any(|e| n.ends_with(e)) }
/// Windows reads it. Has to be asked from a thread with COM.
pub fn make(p: &str) -> Option<Pic> { unsafe {
    let f: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER).ok()?; let d = f.CreateDecoderFromFilename(PCWSTR(wide(p).as_ptr()), None, GENERIC_READ, WICDecodeMetadataCacheOnDemand).ok()?.GetFrame(0).ok()?;
    let (mut w, mut h) = (0, 0); d.GetSize(&mut w, &mut h).ok()?; if w == 0 || h == 0 || w as u64 * h as u64 > 400_000_000 { return None; } let k = (SIDE as f64 / w.max(h) as f64).min(1.0); let (w, h) = (((w as f64 * k) as u32).max(1), ((h as f64 * k) as u32).max(1));
    let s = f.CreateBitmapScaler().ok()?; s.Initialize(&d, w, h, WICBitmapInterpolationModeFant).ok()?; let c = f.CreateFormatConverter().ok()?; c.Initialize(&s, &GUID_WICPixelFormat32bppBGR, WICBitmapDitherTypeNone, None, 0.0, WICBitmapPaletteTypeCustom).ok()?;
    let mut b = vec![0u8; (w * h * 4) as usize]; c.CopyPixels(std::ptr::null(), w * 4, &mut b).ok()?; Some(Pic { w: w as i32, h: h as i32, px: b.chunks_exact(4).map(|x| u32::from_le_bytes([x[0], x[1], x[2], 0])).collect() })
} }
pub fn keep(home: &Path, p: Option<&Pic>) -> bool { let f = home.join("behind.bin"); match p { Some(p) => { let mut b = HEAD.to_vec(); for n in [p.w, p.h] { b.extend(n.to_le_bytes()); } for x in &p.px { b.extend(x.to_le_bytes()); } crate::apps::write(&f, &b) } None => std::fs::remove_file(&f).is_ok() || !f.exists() } }
pub fn kept(home: &Path) -> Option<Pic> { let b = std::fs::read(home.join("behind.bin")).ok()?; let n = |i: usize| Some(i32::from_le_bytes(b.get(i..i + 4)?.try_into().ok()?)); let (w, h) = (n(8)?, n(12)?); if &b[..8] != HEAD || !(1..=SIDE as i32).contains(&w) || !(1..=SIDE as i32).contains(&h) || b.len() != 16 + (w * h * 4) as usize { return None; } Some(Pic { w, h, px: b[16..].chunks_exact(4).map(|x| u32::from_le_bytes([x[0], x[1], x[2], 0])).collect() }) }

fn grey(c: u32) -> u32 { ((c >> 16 & 255) * 54 + (c >> 8 & 255) * 183 + (c & 255) * 19) >> 8 }
/// How much of the theme's colour lies over the picture: as little as leaves every word readable on its lightest and darkest parts.
pub fn veil(p: &Pic) -> u32 {
    let mut many = [0usize; 256]; for x in p.px.iter().step_by(7) { many[grey(*x) as usize] += 1; } let all: usize = many.iter().sum(); let end = |it: &mut dyn Iterator<Item = usize>| { let mut n = 0; for i in it { n += many[i]; if n * 100 > all { return i as u32 * 0x010101; } } 0 }; let ends = [end(&mut (0..256)), end(&mut (0..256).rev())];
    (110..=250).step_by(5).find(|t| ends.iter().all(|e| { let g = blend(theme::bg(), *e, *t); [theme::ink(), theme::soft(), theme::acc()].iter().all(|w| theme::against(*w, g) >= 4.5) })).unwrap_or(250)
}
/// The picture as large as the menu, cut to its shape, with the theme's colour over it.
pub fn ground(p: &Pic, w: i32, h: i32) -> Vec<u32> {
    let k = (w as f32 / p.w as f32).max(h as f32 / p.h as f32); let (ox, oy) = ((p.w as f32 - w as f32 / k) / 2.0, (p.h as f32 - h as f32 / k) / 2.0); let (t, bg) = (veil(p), theme::bg()); let mut out = Vec::with_capacity((w * h) as usize);
    let at = |x: i32, y: i32| p.px[(y.clamp(0, p.h - 1) * p.w + x.clamp(0, p.w - 1)) as usize];
    let across: Vec<(i32, u32)> = (0..w).map(|x| { let u = ox + (x as f32 + 0.5) / k - 0.5; (u.floor() as i32, ((u - u.floor()) * 255.0) as u32) }).collect();
    for y in 0..h { let v = oy + (y as f32 + 0.5) / k - 0.5; let (j, b) = (v.floor() as i32, ((v - v.floor()) * 255.0) as u32); for (i, a) in &across { let up = blend(at(i + 1, j), at(*i, j), *a); let low = blend(at(i + 1, j + 1), at(*i, j + 1), *a); out.push(blend(bg, blend(low, up, b), t)); } } out
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn kept_and_refused() {
        unsafe { let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED); } let d = crate::home(); std::fs::create_dir_all(&d).unwrap(); let mut c = crate::gfx::Canvas::new(1.0); c.resize(3000, 1000); c.clip = c.full(); c.fill(crate::gfx::R::new(0, 0, 1500, 1000), 0x204060); c.fill(crate::gfx::R::new(1500, 0, 1500, 1000), 0xe0c0a0); let f = d.join("港 picture.png"); c.png(&f);
        let p = make(&f.to_string_lossy()).unwrap(); assert_eq!((p.w, p.h, p.px[0], p.px[1599]), (1600, 533, 0x204060, 0xe0c0a0)); assert!(keep(&d, Some(&p))); let q = kept(&d).unwrap(); assert!(q.w == p.w && q.h == p.h && q.px == p.px);
        std::fs::write(d.join("no.png"), "nonsense").unwrap(); assert!(make(&d.join("no.png").to_string_lossy()).is_none() && make(r"C:\nowhere\x.png").is_none());
        let b = std::fs::read(d.join("behind.bin")).unwrap(); for bad in [&b[..9], &b[..b.len() - 4], b"NorenBG1\xff\xff\xff\x7f\xff\xff\xff\x7f"] { std::fs::write(d.join("behind.bin"), bad).unwrap(); assert!(kept(&d).is_none()); } assert!(keep(&d, None) && kept(&d).is_none() && keep(&d, None));
    }
    /// The worst that can be: a picture with snow and night in it.
    #[test]
    fn words_stay_readable_on_any_picture() { for (name, c) in [("white", vec![0xffffff]), ("black", vec![0]), ("both", vec![0, 0xffffff]), ("middle", vec![0x707070])] { let p = Pic { w: 100, h: 100, px: (0..10000).map(|i| c[i / 50 % c.len()]).collect() }; for i in 0..8 { theme::wear(i); let t = veil(&p); println!("{name}, {}: {t}", theme::now().name); for x in &c { let g = blend(theme::bg(), *x, t); for w in [theme::ink(), theme::soft(), theme::acc()] { assert!(theme::against(w, g) >= 4.5, "{name} {}", theme::now().name); } } } } theme::wear(0); }
}

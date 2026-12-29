//! The curtain Noren is named after: six cloths on a rod, over the menu in one look and over the setup's window. And the light behind it, for the setup.
use crate::{gfx::*, theme::{self as c, mix}};

/// How it hangs: `open` from 0 to 1, `far` how far they go to the sides then, the outer cloth first, `slim` how much narrower they get, `letter` how large the signs are.
#[derive(Clone, Copy)]
pub struct Hang { pub open: f32, pub far: [f32; 3], pub slim: f32, pub letter: f32 }
pub fn curtain(cv: &mut Canvas, r: R, h: Hang) {
    let k = cv.scale; let rod = cv.px(7.0); let p = r.w as f32 / 6.0; let (high, low) = c::cloth(); let open = h.open; let line = (h.letter * 1.58 * k) as i32;
    for (i, t) in "暖簾を分けて".chars().enumerate() {
        let by = if i < 3 { -h.far[i] } else { h.far[5 - i] } * open * k; let thin = p * h.slim * open / 2.0; let (x0, x1) = (r.x as f32 + i as f32 * p + 3.0 * k + by + thin, r.x as f32 + (i + 1) as f32 * p - 3.0 * k + by - thin); let sag = [14.0, 18.0, 11.0, 17.0, 10.0, 14.0][i] * k; let base = r.h as f32 - 11.0 * k;
        let w = cv.w; let clip = r.and(cv.clip); let px = cv.pixels();
        for x in (x0 as i32).max(clip.x)..(x1.ceil() as i32).min(clip.right()) {
            let side = ((x + 1) as f32 - x0).min(x1 - x as f32).clamp(0.0, 1.0); let u = ((x as f32 + 0.5 - x0) / (x1 - x0)).clamp(0.0, 1.0); let end = base + sag * 2.0 * u * (1.0 - u) - 3.0 * k;
            let fold = (u * 9.4 + open).sin() * (9.0 + 6.0 * open);
            for y in rod / 2..(end.ceil() as i32).min(r.h) { let c = blend(low, high, (y as f32 / r.h as f32 * 255.0) as u32); let c = if fold > 0.0 { blend(0xffffff, c, fold as u32) } else { blend(0, c, (-fold * 1.6) as u32) }; let a = (end - y as f32).clamp(0.0, 1.0) * side; let i = ((r.y + y) * w + x) as usize; px[i] = blend(c, px[i], (a * 255.0) as u32); }
        }
        // The signs are part of the picture. Nobody reads them out.
        let top = r.y + ((r.h as f32 - 8.0 * k - line as f32) / 2.0) as i32; cv.text_c(Font { fam: Fam::Sign, px: h.letter, bold: false, italic: false }, R::new(x0 as i32, top, (x1 - x0) as i32, line), c::SIGNS, &t.to_string());
    }
    cv.fill(R::new(r.x, r.y, r.w, rod), 0xc79a63); cv.fill(R::new(r.x, r.y + rod - cv.px(1.5), r.w, cv.px(1.5)), 0x8c6a40);
}
/// The rod by itself, over the whole width of our taskbar.
pub fn rod(cv: &mut Canvas, r: R) { cv.fill(r, 0xc79a63); let d = cv.px(1.5); cv.fill(R::new(r.x, r.bottom() - d, r.w, d), 0x8c6a40); }
/// A plain cloth that hangs from it, in `n` parts with a slit between them. `r`: its place, down to its lowest point. `thick`: 1, or less for one that is see-through.
pub fn hang(cv: &mut Canvas, r: R, n: i32, (high, low): (u32, u32), thick: f32) {
    if r.h < 1 || r.w < n { return; } let k = cv.scale; let p = r.w as f32 / n as f32; let sag = (r.h as f32 * 0.3).min(5.0 * k); let gap = if n > 1 { 0.5 * k } else { 0.0 }; let w = cv.w; let clip = r.and(cv.clip); let px = cv.pixels();
    for i in 0..n { let (x0, x1) = (r.x as f32 + i as f32 * p + if i > 0 { gap } else { 0.0 }, r.x as f32 + (i + 1) as f32 * p - if i < n - 1 { gap } else { 0.0 });
        for x in (x0 as i32).max(clip.x)..(x1.ceil() as i32).min(clip.right()) { let side = ((x + 1) as f32 - x0).min(x1 - x as f32).clamp(0.0, 1.0); let u = ((x as f32 + 0.5 - x0) / (x1 - x0)).clamp(0.0, 1.0); let end = r.bottom() as f32 - sag * (2.0 * u - 1.0).powi(2);
            let fold = (u * 6.3 + i as f32).sin() * 9.0; for y in clip.y..clip.bottom() { let c = blend(low, high, ((y - r.y) as f32 / r.h as f32 * 255.0) as u32); let c = if fold > 0.0 { blend(0xffffff, c, fold as u32) } else { blend(0, c, (-fold * 1.6) as u32) }; let a = (end - y as f32).clamp(0.0, 1.0) * side * thick; let i = (y * w + x) as usize; px[i] = blend(c, px[i], (a * 255.0) as u32); } } }
}
/// What is behind it: a room with a lantern. `lit` from 0, dark, to 1.
pub fn room(cv: &mut Canvas, r: R, lit: f32) {
    let r = r.and(cv.full()); let k = cv.scale; let w = cv.w; let (mx, my) = (r.x as f32 + r.w as f32 / 2.0, r.y as f32 + r.h as f32 * 0.52); let wide = r.w as f32 * 0.62; let floor = r.y + r.h - (26.0 * k) as i32; let px = cv.pixels(); if px.is_empty() { return; }
    for y in r.y..r.bottom() { for x in r.x..r.right() {
        let (dx, dy) = ((x as f32 - mx) / wide, (y as f32 - my) / wide * 1.5); let near = (1.0 - (dx * dx + dy * dy).sqrt()).clamp(0.0, 1.0); let g = (near * near * (0.25 + 0.75 * lit) * 255.0) as u32; let wall = if y >= floor { 0x2a170c } else if (y - r.y) / ((30.0 * k) as i32).max(1) % 2 == 0 { 0x321d10 } else { 0x2f1b0f }; px[(y * w + x) as usize] = mix(wall, 0xffc873, g.min(255));
    } }
    let (lw, lh) = (cv.px(54.0), cv.px(70.0)); let l = R::new(mx as i32 - lw / 2, my as i32 - lh / 2, lw, lh); let body = mix(0x7a4a22, 0xfff0c4, (lit * 235.0) as u32); cv.fill(R::new(mx as i32, r.y, cv.px(1.5).max(1), l.y - r.y), 0x4a2c16); cv.round(l, 22.0, body); let rib = mix(body, 0x8a4a18, 70); for i in 1..6 { cv.fill(R::new(l.x + cv.px(4.0), l.y + lh * i / 6, lw - cv.px(8.0), 1), rib); }
    for y in [l.y - cv.px(3.0), l.bottom() - cv.px(4.0)] { cv.round(R::new(l.x + lw / 4, y, lw / 2, cv.px(7.0)), 2.0, 0x3a2010); }
}

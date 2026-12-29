//! The colours. Kaidō's own, and Hikyaku's seven under the same names, each with a family of colours around it. A few are given, the rest
//! is worked out from them. Instead of the road's colour somebody can choose one of their own.
use crate::{bin, gfx::blend, like::{self, K}, words::key};
use std::sync::atomic::{AtomicBool, AtomicPtr, AtomicU32, AtomicUsize, Ordering::{Acquire, Relaxed, Release}};

#[derive(Clone, Copy)]
pub struct Theme { pub name: &'static str, pub dark: bool, pub bg: u32, pub panel: u32, pub btn: u32, pub line: u32, pub ink: u32, pub muted: u32, pub road: u32, /** Words on the road's colour. */ pub on: u32, pub bad: u32, pub tint: u32, /** Its other colours, see `Hue`. */ pub more: [u32; 11] }
/// What else has a colour of its own, in the mood of each theme: the kinds of files, and two that go with the road.
#[derive(Clone, Copy, PartialEq, Eq, Debug)] #[repr(usize)]
pub enum Hue { Folder, Picture, Film, Sound, Code, Making, Packed, Program, Text, /** Beside the road: where a path begins, for example. */ Second, Third }
const fn t(name: &'static str, dark: bool, c: [u32; 10], more: [u32; 11]) -> Theme { Theme { name, dark, bg: c[0], panel: c[1], btn: c[2], line: c[3], ink: c[4], muted: c[5], road: c[6], on: c[7], bad: c[8], tint: c[9], more } }
pub static ALL: [Theme; 8] = [
    // A road at night: mint, and the yellow of its lanterns.
    t("Kaidō", true, [0x0f1620, 0x17202b, 0x223040, 0x2b3746, 0xe9eff5, 0x9fb2c6, 0x6fe0c0, 0x0b1512, 0xffa294, 0x21403d], [0xf0c987, 0xf09ec4, 0xb9a2f7, 0xffb37a, 0x86b8f5, 0x9ad27c, 0xc9ab8a, 0x7fd6ee, 0xa9bccf, 0xf0c987, 0x8fb4ff]),
    // Needles, bark and the sky above.
    t("Pine", true, [0x101720, 0x171f2a, 0x202b38, 0x2c3947, 0xeff6fa, 0xa4b3c3, 0x75e0c2, 0x0a302e, 0xffa783, 0x203c3c], [0x9bd98a, 0xe8a6b8, 0xb7aef0, 0xe9c07c, 0x83c3e8, 0xc4dc7e, 0xcbb08a, 0x86dcd8, 0xa9b8c6, 0xe6b985, 0x8cc6ee]),
    // The sky when the sun has just gone.
    t("Dusk", true, [0x171521, 0x211e2d, 0x302a41, 0x413751, 0xf3effa, 0xc1b7cf, 0xc7acff, 0x291547, 0xffa58c, 0x392e50], [0x9fb4ff, 0xff9fcb, 0xc7acff, 0xffc48a, 0x8fd0ff, 0xa8dca0, 0xdcb9a0, 0x9fe3e6, 0xc1b7cf, 0xff9fcb, 0xffc79c]),
    // Ink colours on white paper.
    t("Snow", false, [0xf4f7fa, 0xffffff, 0xffffff, 0xd1dae2, 0x132639, 0x506477, 0x116e66, 0xffffff, 0x92370a, 0xd3ede9], [0x226da8, 0xb0396f, 0x7048b0, 0xa35a00, 0x4a55c0, 0x3d7a2a, 0x86592c, 0x0f7391, 0x506477, 0xa85a10, 0x6a4bb0]),
    // Blossoms, young leaves and wisteria.
    t("Sakura", false, [0xfdf5f6, 0xffffff, 0xffffff, 0xecd5db, 0x3b1f2b, 0x7a5563, 0xad3560, 0xffffff, 0x8a3a06, 0xfbe1e8], [0xbd4872, 0xa83090, 0x8a4fb5, 0xa65a14, 0x4566b5, 0x507838, 0x8f5f3c, 0x2a7c96, 0x7a5563, 0x587a3a, 0x8a55b0]),
    // The sea, with shells and corals.
    t("Umi", true, [0x0b1725, 0x122233, 0x1a3047, 0x28435d, 0xeaf4fd, 0x9fb7cd, 0x74c6ff, 0x05233a, 0xffab8a, 0x173856], [0x6fdccb, 0xf2a8c0, 0xb5b0ff, 0xf3cd8c, 0x8fb8ff, 0xa2dc9a, 0xd6bf9c, 0x7fe3f2, 0x9fb7cd, 0xffb59a, 0xf0d79a]),
    // Leaves in autumn, from gold to red, and moss.
    t("Momiji", true, [0x1b1310, 0x261b17, 0x35261f, 0x4c372d, 0xfbf1e9, 0xcbb3a4, 0xffa364, 0x3a1604, 0xff9ca3, 0x4a2b1c], [0xf4c65c, 0xf5a0a8, 0xd3a8e0, 0xffb35e, 0x9cc0e0, 0xb9c86e, 0xd9a878, 0x93d0c4, 0xcbb3a4, 0xb9c86e, 0xf28a72]),
    // Black ink, paper, a red seal.
    t("Sumi", true, [0x0e0e10, 0x17171a, 0x232327, 0x37373d, 0xf3f1ec, 0xaeaba5, 0xf0665a, 0x240504, 0xffc06e, 0x3a1b19], [0xd8c7a0, 0xe6a0b0, 0xb9a9dd, 0xe8b662, 0x8fb3d8, 0xa5c48a, 0xc2a07c, 0x93c7cc, 0xaeaba5, 0xe8b662, 0x8fb3d8]),
];
static NOW: AtomicUsize = AtomicUsize::new(0);
/// The one that is worn, with somebody's own accent in it.
static WORN: AtomicPtr<Theme> = AtomicPtr::new(std::ptr::null_mut());
pub fn index() -> usize { NOW.load(Relaxed) }
pub fn now() -> &'static Theme { let p = WORN.load(Acquire); if p.is_null() { &ALL[0] } else { unsafe { &*p } } }

// ---- an accent of one's own ----

/// Instead of the road's colour, for each theme by itself. The names are for screen readers.
pub static ACCENTS: [(&str, u32); 10] = [(key("Red||a colour"), 0xf0665a), (key("Orange||a colour"), 0xffa364), (key("Gold||a colour"), 0xf2c14e), (key("Green||a colour"), 0x8fd67a), (key("Mint||a colour"), 0x6fe0c0), (key("Sky blue||a colour"), 0x74c6ff), (key("Blue||a colour"), 0x8aa4ff), (key("Violet||a colour"), 0xc7acff), (key("Pink||a colour"), 0xff9ccb), (key("Silver||a colour"), 0xc9ced6)];
const NONE: u32 = u32::MAX;
static OWN: [AtomicU32; 8] = [const { AtomicU32::new(NONE) }; 8];
/// What somebody chose for this theme.
pub fn accent(i: usize) -> Option<u32> { Some(OWN[i].load(Relaxed)).filter(|c| *c != NONE) }
fn accents() -> std::path::PathBuf { bin::home().join("accents.txt") }
pub fn choose(c: Option<u32>) { OWN[index()].store(c.map_or(NONE, |c| c & 0xffffff), Relaxed); put(index()); like::write(&accents(), &ALL.iter().enumerate().filter_map(|(i, t)| accent(i).map(|c| format!("{} {c:06x}\n", t.name))).collect::<String>()); }
/// As light or as deep as it has to be, so that words in it can be read on all of these.
fn fit(c: u32, on: &[u32], dark: bool) -> u32 { seen(c, on, dark, 4.6) }
fn seen(c: u32, on: &[u32], dark: bool, least: f32) -> u32 { (0..=255).map(|n| blend(if dark { 0xffffff } else { 0 }, c, n)).find(|c| on.iter().all(|b| against(*c, *b) >= least)).unwrap_or(c) }
/// The theme with another colour for its road.
fn coloured(t: &Theme, c: u32) -> Theme {
    let road = fit(c, &[t.bg, t.panel, over(t)], t.dark); let ink = blend(0, road, 215); let on = if against(ink, road) >= against(0xffffff, road) { ink } else { 0xffffff };
    // As strong as it gets while the words of a chosen row stay readable.
    let tint = (0..=60).rev().map(|n| blend(road, t.panel, n)).find(|b| against(t.ink, *b) >= 7.0 && against(t.muted, *b) >= 4.6 && t.more.iter().all(|c| against(blend(*c, t.muted, 120), *b) >= 4.55)).unwrap_or(t.btn); Theme { road, on, tint, ..*t }
}
/// A theme as it is worn.
pub fn worn(i: usize) -> Theme { accent(i).map_or(ALL[i], |c| coloured(&ALL[i], c)) }
/// Every reader has the old one or the new one, never a mixture. The old ones stay: somebody may be drawing with one.
fn put(i: usize) { NOW.store(i, Relaxed); let p = if accent(i).is_some() { Box::leak(Box::new(worn(i))) as *const Theme } else { &ALL[i] as *const Theme }; WORN.store(p as *mut Theme, Release); tune(); tinge(); }
fn file() -> std::path::PathBuf { bin::home().join("theme.txt") }
pub fn load() {
    for a in &OWN { a.store(NONE, Relaxed); } for l in std::fs::read_to_string(accents()).unwrap_or_default().lines() { if let Some((i, c)) = l.split_once(' ').and_then(|(n, c)| Some((ALL.iter().position(|t| t.name == n)?, u32::from_str_radix(c.trim(), 16).ok().filter(|c| *c <= 0xffffff)?))) { OWN[i].store(c, Relaxed); } }
    let n = std::fs::read_to_string(file()).unwrap_or_default(); put(ALL.iter().position(|t| t.name == n.trim()).unwrap_or(0));
}
/// Only to look at. Nothing is kept.
pub fn try_on(i: usize) { put(i.min(ALL.len() - 1)); }
pub fn wear(i: usize) { let i = i.min(ALL.len() - 1); put(i); let _ = std::fs::write(file(), ALL[i].name); }

// ---- how colourful the icons are ----

/// Of 100: from nearly grey to twice as strong, in steps of the slider. 100 is as each theme came.
pub fn share(n: u8) -> u32 { 20 + 10 * n as u32 }
pub fn vivid() -> u32 { share(like::get(K::Vivid)) }
/// Nearer to the grey that is just as light, or further from it. What is strong already gains less, and nothing passes `top`, so nothing glares.
fn stretch(c: [f32; 3], n: u32, top: f32) -> [f32; 3] {
    let y = 0.299 * c[0] + 0.587 * c[1] + 0.114 * c[2]; let (hi, lo) = (c[0].max(c[1]).max(c[2]), c[0].min(c[1]).min(c[2])); let by = n as f32 / 100.0; let by = if by > 1.0 && hi > 0.0 { 1.0 + (by - 1.0) * (1.0 - 0.6 * (hi - lo) / hi) } else { by }; c.map(|v| (y + (v - y) * by).clamp(0.0, top))
}
pub fn stretched(c: u32, n: u32) -> u32 { if n == 100 { return c; } let v = stretch([16, 8, 0].map(|s| (c >> s & 255) as f32), n, 255.0).map(|v| v.round() as u32); v[0] << 16 | v[1] << 8 | v[2] }
/// The same for a picture, whose colours are weakened by how much is seen through them.
pub fn stretch_all(px: &[u32], n: u32) -> Vec<u32> { px.iter().map(|p| { let a = p >> 24; if a == 0 { return *p; } let v = stretch([16, 8, 0].map(|s| (p >> s & 255) as f32), n, a as f32).map(|v| v.round() as u32); a << 24 | v[0] << 16 | v[1] << 8 | v[2] }).collect() }
/// The colours of the icons in this theme, and last the one for deleting. As strong as wished, but always to be seen on whatever they stand.
static SIGNS: [AtomicU32; 12] = [const { AtomicU32::new(0) }; 12];
pub fn tinge() { let t = now(); let n = vivid(); for (i, s) in SIGNS.iter().enumerate() { let c = t.more.get(i).copied().unwrap_or(t.bad); s.store(if n == 100 { c } else { seen(stretched(c, n), &[t.bg, t.panel, t.tint, over(t)], t.dark, 3.0) }, Relaxed); } }
pub fn sign(m: Hue) -> u32 { SIGNS[m as usize].load(Relaxed) }
pub fn sign_bad() -> u32 { SIGNS[11].load(Relaxed) }

// ---- transparency ----

/// Windows allows it: its own switch for transparency is on, and there is a window for it.
static MAY: AtomicBool = AtomicBool::new(false);
/// How much of what lies behind is seen, of 255: at the sides, in the list, and in what floats above the page.
static THIN: [AtomicU32; 3] = [const { AtomicU32::new(0) }; 3];
pub fn may(on: bool) -> bool { let was = MAY.swap(on, Relaxed); tune(); was != on }
pub fn glass() -> bool { MAY.load(Relaxed) && like::get(K::Glass) > 0 }
fn light(c: u32) -> f32 { let f = |s: u32| { let v = (c >> s & 255) as f32 / 255.0; if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) } }; 0.2126 * f(16) + 0.7152 * f(8) + 0.0722 * f(0) }
fn against(a: u32, b: u32) -> f32 { let (a, b) = (light(a), light(b)); (a.max(b) + 0.05) / (a.min(b) + 0.05) }
/// What Windows makes of the worst that can lie behind, measured in the throwaway Windows: a white, a black, an orange and a green screen.
const DARK: [u32; 4] = [0x929292, 0x363636, 0xd13800, 0x00b700]; const LIGHT: [u32; 4] = [0xe3e3e3, 0x878787, 0xff966f, 0x5fff5f];
/// As much of `want` as leaves every word on `on` readable, whatever lies behind.
fn thinnest(t: &Theme, on: u32, behind: &[u32], want: u32) -> u32 { (0..=want).rev().find(|n| behind.iter().all(|b| { let c = blend(*b, on, *n); against(t.ink, c) >= 4.5 && against(t.muted, c) >= 4.5 && against(t.road, c) >= 3.0 && against(t.bad, c) >= 4.5 })).unwrap_or(0) }
fn thins(t: &Theme, how: u8) -> [u32; 3] { let (a, b, c) = match how { 0 => return [0; 3], 1 => (52, 26, 26), _ => (96, 54, 44) }; let back = if t.dark { &DARK } else { &LIGHT }; let far = if t.dark { [0xffffff] } else { [0] }; [thinnest(t, t.bg, back, a), thinnest(t, t.panel, back, b), thinnest(t, over(t), &far, c)] }
/// After every change of the theme or of the choice.
pub fn tune() { let v = thins(now(), if MAY.load(Relaxed) { like::get(K::Glass) } else { 0 }); let v = if like::get(K::Glass) > 0 && !MAY.load(Relaxed) { [0, 0, thins(now(), like::get(K::Glass))[2]] } else { v }; for (a, b) in THIN.iter().zip(v) { a.store(b, Relaxed); } }
/// A colour with the background seen through it. The upper byte says how much, so that 0 is as solid as ever, and the rest is weakened by that.
fn thin(c: u32, n: u32) -> u32 { if n == 0 { return c; } let f = |s: u32| (c >> s & 255) * (255 - n) / 255 << s; f(0) | f(8) | f(16) | n << 24 }
/// What the window stands on, and the list.
pub fn ground() -> u32 { thin(bg(), THIN[0].load(Relaxed)) }
pub fn sheet() -> u32 { thin(panel(), THIN[1].load(Relaxed)) }
/// How much of the page is seen through menus and questions.
pub fn through() -> u32 { THIN[2].load(Relaxed) }

pub fn bg() -> u32 { now().bg }
pub fn panel() -> u32 { now().panel }
pub fn line() -> u32 { now().line }
pub fn ink() -> u32 { now().ink }
pub fn muted() -> u32 { now().muted }
pub fn road() -> u32 { now().road }
pub fn on_road() -> u32 { now().on }
pub fn bad() -> u32 { now().bad }
pub fn chosen() -> u32 { now().tint }
pub fn raised() -> u32 { now().btn }
/// `a` with `n` of 255 parts of `b` in it.
fn mix(a: u32, b: u32, n: u32) -> u32 { blend(b, a, n) }
pub fn hover() -> u32 { mix(panel(), ink(), if now().dark { 9 } else { 14 }) }
/// The mouse is on a button.
pub fn lifted() -> u32 { mix(raised(), ink(), 20) }
pub fn rim() -> u32 { mix(line(), ink(), 50) }
pub fn road_hot() -> u32 { if now().dark { mix(road(), 0xffffff, 70) } else { mix(road(), 0, 40) } }
/// Can't be pressed, or matters little.
pub fn faint() -> u32 { mix(bg(), muted(), 120) }
/// A quiet piece of the road.
pub fn trail() -> u32 { mix(bg(), road(), 160) }
/// Menus and questions lie above the rest.
pub fn above() -> u32 { over(now()) }
fn over(t: &Theme) -> u32 { if t.dark { mix(t.panel, t.btn, 110) } else { t.panel } }
/// The same on a window of its own, where Windows blurs what lies behind.
pub fn card() -> u32 { if glass() { thin(above(), through()) } else { above() } }
pub fn edge() -> u32 { mix(line(), ink(), 26) }
pub fn more(m: Hue) -> u32 { now().more[m as usize] }
/// Words that carry a colour only softly.
pub fn softly(c: u32) -> u32 { mix(muted(), c, 120) }
/// Somewhere between the road's companion and the road itself.
pub fn along(n: usize, of: usize) -> u32 { if of <= 1 { road() } else { mix(more(Hue::Second), road(), (n.min(of - 1) * 255 / (of - 1)) as u32) } }

#[cfg(test)]
mod tests {
    use super::*;
    /// Every theme lets something through, more when more is wanted, and never so much that a word gets lost.
    #[test]
    fn see_through_but_readable() { for t in &ALL { let (a, b) = (thins(t, 1), thins(t, 2)); println!("{}: {a:?} {b:?}", t.name); assert_eq!(thins(t, 0), [0; 3]); assert!(a[0] >= 24 && b[0] >= a[0] && b[1] >= a[1] && a[0] > a[1], "{}", t.name); } assert_eq!(ground(), bg()); let c = thin(0x804020, 51); assert_eq!((c >> 24, c & 0xffffff), (51, 0x663319)); }
    /// Every word can be read in every theme, everywhere it stands. 4.5 is what the rules for readable pages ask for.
    fn readable(who: &str) {
        for (what, a, b) in [("ink", ink(), bg()), ("ink on a row", ink(), hover()), ("ink chosen", ink(), chosen()), ("ink on a button", ink(), raised()), ("ink above", ink(), above()), ("muted", muted(), bg()), ("muted on a row", muted(), hover()), ("muted chosen", muted(), chosen()), ("muted above", muted(), above()), ("road", road(), bg()), ("road on a panel", road(), panel()), ("on the road", on_road(), road()), ("on the road, hot", on_road(), road_hot()), ("bad", bad(), bg()), ("bad above", bad(), above())] { let n = against(a, b); assert!(n >= 4.5, "{who}: {what} {n:.2}"); }
        for (i, c) in now().more.into_iter().enumerate() { for (what, b) in [("panel", panel()), ("ground", bg()), ("chosen", chosen()), ("above", above())] { let n = against(c, b); assert!(n >= 3.0, "{who}: colour {i} on {what} {n:.2}"); let n = against(softly(c), b); assert!(n >= 4.5, "{who}: words in colour {i} on {what} {n:.2}"); } }
    }
    /// However far the slider is pulled: every icon can be seen in every theme, the middle changes nothing, and it goes one way all along.
    #[test]
    fn icons_as_colourful_as_wished() {
        let far = |c: u32| { let v = [16, 8, 0].map(|s| (c >> s & 255) as i32); v.iter().max().unwrap() - v.iter().min().unwrap() }; let most = like::wish(K::Vivid).ways.len() as u8; assert_eq!((share(0), share(like::wish(K::Vivid).first), share(most - 1)), (20, 100, 200));
        for (i, t) in ALL.iter().enumerate() { let mut sums = vec![]; for n in 0..most { like::try_on(K::Vivid, n); put(i); let v: Vec<u32> = SIGNS.iter().map(|s| s.load(Relaxed)).collect(); for c in &v { for b in [bg(), panel(), chosen(), above()] { assert!(against(*c, b) >= 2.99, "{}: {c:06x} at {n}", t.name); } } if share(n) == 100 { assert_eq!(v[..11], t.more); assert_eq!(v[11], t.bad); } sums.push(v.iter().map(|c| far(*c)).sum::<i32>()); } println!("{}: {sums:?}", t.name); assert!(sums.windows(2).all(|w| w[1] >= w[0] - 6) && sums[0] * 3 < sums[8] && sums[18] > sums[8] * 11 / 10, "{}: {sums:?}", t.name); }
        // A picture: what is seen through stays, and nothing is brighter than its share.
        let p = [0, 0xff80_4020, 0x4030_1008, 0xffff_ffff, 0x8080_0000, 0xff00_0000]; for n in [20, 60, 140, 200] { for (a, b) in p.iter().zip(stretch_all(&p, n)) { assert_eq!(a >> 24, b >> 24); assert!([16, 8, 0].iter().all(|s| b >> s & 255 <= b >> 24)); } } let v = stretch_all(&p, 200); assert_eq!((v[0], v[3], v[5]), (0, 0xffff_ffff, 0xff00_0000)); assert!(far(v[1]) > far(p[1])); like::try_on(K::Vivid, 8); put(0);
    }
    #[test]
    fn every_word_can_be_read() { for (i, t) in ALL.iter().enumerate() { put(i); readable(t.name); } put(0); }
    /// Any accent at all, in any theme: it is made light or deep enough. Not only the ten.
    #[test]
    fn any_accent_can_be_read() {
        let mut v: Vec<u32> = ACCENTS.iter().map(|a| a.1).collect(); for r in 0..5u32 { for g in 0..5u32 { for b in 0..5u32 { v.push((r * 255 / 4) << 16 | (g * 255 / 4) << 8 | b * 255 / 4); } } }
        for (i, t) in ALL.iter().enumerate() { for c in &v { let w = Box::leak(Box::new(coloured(t, *c))); WORN.store(w, Release); readable(&format!("{} with {c:06x}", t.name)); assert!(against(w.tint, w.panel) >= 1.04, "{} with {c:06x}: a chosen row looks like any other", t.name); for how in [1, 2] { let a = thins(w, how); assert!(a[0] >= 20, "{} with {c:06x}: {a:?}", t.name); } } NOW.store(i, Relaxed); } put(0);
    }
    /// The colours of one theme are really different from each other, and each theme has its own.
    #[test]
    fn enough_variety() { let far = |a: u32, b: u32| [16, 8, 0].iter().map(|s| ((a >> s & 255) as i32 - (b >> s & 255) as i32).abs()).sum::<i32>(); for t in &ALL { let kinds = &t.more[..8]; for i in 0..8 { for j in 0..i { assert!(far(kinds[i], kinds[j]) >= 30, "{}: {i} and {j}", t.name); } } assert!(far(t.road, t.more[9]) >= 90, "{}", t.name); assert!(far(t.road, t.more[0]) >= 25, "{}", t.name); } }
}

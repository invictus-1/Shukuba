//! The colours. The same eight as in Kaidō and Hikyaku, under the same names. A few are given, the rest is worked out from them.
use crate::{gfx::blend, words::{key, tr}};
use std::sync::atomic::{AtomicPtr, AtomicU32, AtomicUsize, Ordering::*};

#[derive(Clone, Copy)]
pub struct Theme { pub name: &'static str, pub dark: bool, bg: u32, panel: u32, btn: u32, line: u32, ink: u32, soft: u32, road: u32, on: u32, bad: u32, tint: u32 }
const fn t(name: &'static str, dark: bool, c: [u32; 10]) -> Theme { Theme { name, dark, bg: c[0], panel: c[1], btn: c[2], line: c[3], ink: c[4], soft: c[5], road: c[6], on: c[7], bad: c[8], tint: c[9] } }
pub static ALL: [Theme; 8] = [
    t("Pine", true, [0x101720, 0x171f2a, 0x202b38, 0x2c3947, 0xeff6fa, 0xa4b3c3, 0x75e0c2, 0x0a302e, 0xffa783, 0x203c3c]),
    t("Kaidō", true, [0x0f1620, 0x17202b, 0x223040, 0x2b3746, 0xe9eff5, 0x9fb2c6, 0x6fe0c0, 0x0b1512, 0xffa294, 0x21403d]),
    t("Dusk", true, [0x171521, 0x211e2d, 0x302a41, 0x413751, 0xf3effa, 0xc1b7cf, 0xc7acff, 0x291547, 0xffa58c, 0x392e50]),
    t("Snow", false, [0xf4f7fa, 0xffffff, 0xffffff, 0xd1dae2, 0x132639, 0x506477, 0x116e66, 0xffffff, 0x92370a, 0xd3ede9]),
    t("Sakura", false, [0xfdf5f6, 0xffffff, 0xffffff, 0xecd5db, 0x3b1f2b, 0x7a5563, 0xad3560, 0xffffff, 0x8a3a06, 0xfbe1e8]),
    t("Umi", true, [0x0b1725, 0x122233, 0x1a3047, 0x28435d, 0xeaf4fd, 0x9fb7cd, 0x74c6ff, 0x05233a, 0xffab8a, 0x173856]),
    t("Momiji", true, [0x1b1310, 0x261b17, 0x35261f, 0x4c372d, 0xfbf1e9, 0xcbb3a4, 0xffa364, 0x3a1604, 0xff9ca3, 0x4a2b1c]),
    t("Sumi", true, [0x0e0e10, 0x17171a, 0x232327, 0x37373d, 0xf3f1ec, 0xaeaba5, 0xf0665a, 0x240504, 0xffc06e, 0x3a1b19]),
];
static NOW: AtomicUsize = AtomicUsize::new(0);
pub fn index() -> usize { NOW.load(Relaxed) }
pub fn wear(i: usize) { put(i.min(ALL.len() - 1)); }
pub fn named(n: &str) -> usize { ALL.iter().position(|t| t.name == n).unwrap_or(0) }
pub fn now() -> &'static Theme { let p = WORN.load(Acquire); if p.is_null() { &ALL[0] } else { unsafe { &*p } } }

// ---- a colour of one's own ----

impl Theme { /** Its own colour, whatever somebody chose. */ pub fn plain(&self) -> u32 { self.road } }
/// The one that is worn, with somebody's own colour in it.
static WORN: AtomicPtr<Theme> = AtomicPtr::new(std::ptr::null_mut());
/// Instead of the theme's, for each theme by itself, as in Kaidō: light, medium and deep.
pub static ACCENTS: [(&str, [u32; 3]); 13] = [(key("Red||a colour"), [0xff9a90, 0xf0665a, 0xb83a34]), (key("Orange||a colour"), [0xffc08f, 0xff9a4d, 0xc2611c]), (key("Gold||a colour"), [0xf7d98a, 0xf2c14e, 0xb58a1e]), (key("Lime||a colour"), [0xd3e88a, 0xb5d44e, 0x7f9a26]), (key("Green||a colour"), [0xb0e39c, 0x7fce6a, 0x47923a]), (key("Mint||a colour"), [0xa0ecd4, 0x6fe0c0, 0x2f9c80]), (key("Turquoise||a colour"), [0x97e6ee, 0x4fd0dd, 0x1f8f9c]),
    (key("Sky blue||a colour"), [0xa9dcff, 0x74c6ff, 0x2f86c4]), (key("Blue||a colour"), [0xb3c3ff, 0x8aa4ff, 0x4a63cf]), (key("Violet||a colour"), [0xdcc8ff, 0xb794ff, 0x7a52cc]), (key("Magenta||a colour"), [0xf3b6f0, 0xe583e0, 0xa747a3]), (key("Pink||a colour"), [0xffc0dd, 0xff8fc2, 0xc24a83]), (key("Silver||a colour"), [0xe9ecf0, 0xc9ced6, 0x868d98])];
/// What a screen reader says for one of them.
pub fn called(c: u32) -> String { ACCENTS.iter().find_map(|(n, v)| v.iter().position(|x| *x == c).map(|i| match i { 0 => crate::fill!("{a}, light||a colour", a = tr(n)), 1 => tr(n).into(), _ => crate::fill!("{a}, deep||a colour", a = tr(n)) })).unwrap_or_else(|| format!("#{c:06x}")) }
const NONE: u32 = u32::MAX; static OWN: [AtomicU32; 8] = [const { AtomicU32::new(NONE) }; 8];
pub fn accent(i: usize) -> Option<u32> { Some(OWN[i].load(Relaxed)).filter(|c| *c != NONE) }
pub fn choose(c: Option<u32>) { OWN[index()].store(c.map_or(NONE, |c| c & 0xffffff), Relaxed); put(index()); }
/// How they are kept, in one line of the settings, and back. Comes before `wear`.
pub fn accents() -> String { ALL.iter().enumerate().filter_map(|(i, t)| accent(i).map(|c| format!("{}:{c:06x}", t.name))).collect::<Vec<_>>().join(",") }
pub fn load(set: &str) { for a in &OWN { a.store(NONE, Relaxed); } for p in set.lines().find_map(|l| l.strip_prefix("accents=")).unwrap_or_default().split(',') { if let Some((i, c)) = p.split_once(':').and_then(|(n, c)| Some((ALL.iter().position(|t| t.name == n.trim())?, u32::from_str_radix(c.trim(), 16).ok().filter(|c| *c <= 0xffffff)?))) { OWN[i].store(c, Relaxed); } } }
/// The theme with another colour: as light or as deep as it has to be, so that words in it can be read everywhere.
fn coloured(t: &Theme, c: u32) -> Theme {
    let road = (0..=255).map(|n| blend(if t.dark { 0xffffff } else { 0 }, c, n)).find(|c| [t.bg, t.panel].iter().all(|b| against(*c, *b) >= 4.8) && (t.dark || against(SIGNS, *c) >= 4.6)).unwrap_or(c); let ink = blend(0, road, 215); let on = if against(ink, road) >= against(0xffffff, road) { ink } else { 0xffffff };
    // As strong as it gets while everything on a chosen row stays readable.
    let tint = (0..=60).rev().map(|n| blend(road, t.panel, n)).find(|b| against(t.ink, *b) >= 7.0 && against(t.soft, *b) >= 4.6 && against(road, *b) >= 4.55).unwrap_or(t.panel); Theme { road, on, tint, ..*t }
}
fn worn(i: usize) -> Theme { accent(i).map_or(ALL[i], |c| coloured(&ALL[i], c)) }
/// Every reader has the old one or the new one, never a mixture. The old ones stay, somebody may be drawing with one: a hundred bytes each.
fn put(i: usize) { NOW.store(i, Relaxed); let p = if accent(i).is_some() { Box::leak(Box::new(worn(i))) as *const Theme } else { &ALL[i] as *const Theme }; WORN.store(p as *mut Theme, Release); }

/// `a` with `n` of 255 parts of `b` in it.
pub fn mix(a: u32, b: u32, n: u32) -> u32 { blend(b, a, n) }

pub fn bg() -> u32 { now().bg }
pub fn panel() -> u32 { now().panel }
pub fn btn() -> u32 { now().btn }
pub fn edge() -> u32 { now().line }
pub fn ink() -> u32 { now().ink }
pub fn soft() -> u32 { now().soft }
pub fn acc() -> u32 { now().road }
pub fn on() -> u32 { now().on }
pub fn bad() -> u32 { now().bad }
pub fn tint() -> u32 { now().tint }
/// The narrow piece at the side, a little deeper than the rest.
pub fn strip() -> u32 { if now().dark { mix(bg(), 0, 60) } else { mix(bg(), edge(), 90) } }

// ---- what lies behind shines through ----

/// The highest step of the switch for it. 0 is off.
pub const CLEAR: u8 = 10;
/// How much of what lies behind is seen now, of 255: through the ground, the piece at the side, and the boxes on them.
static THIN: [AtomicU32; 3] = [const { AtomicU32::new(0) }; 3];
pub fn glass() -> bool { THIN[0].load(Relaxed) > 0 }
/// What Windows makes of the worst that can lie behind, measured in the throwaway Windows (`glass-test.ps1`): a white, a black, an orange and a green screen.
const DARK: [u32; 4] = [0x929292, 0x363636, 0xd13800, 0x00b700]; const LIGHT: [u32; 4] = [0xe3e3e3, 0x878787, 0xff966f, 0x5fff5f];
/// The most that leaves every word on `on` readable, whatever lies behind.
fn most(on: u32) -> u32 { let back = if now().dark { &DARK } else { &LIGHT }; (0..=200).rev().find(|n| back.iter().all(|b| { let c = blend(*b, on, *n); against(ink(), c) >= 4.5 && against(soft(), c) >= 4.5 && against(bad(), c) >= 4.5 && against(acc(), c) >= 3.0 })).unwrap_or(0) }
/// After every change of the theme or of the step.
pub fn tune(step: u8) { let step = step.min(CLEAR) as u32; let g = most(bg()); for (t, n) in THIN.iter().zip([g, most(strip()), most(panel()).min(g * 2 / 3)]) { t.store(if step == 0 { 0 } else { (n * step / CLEAR as u32).max(1) }, Relaxed); } }
/// A colour with what lies behind seen through it. The upper byte says how much, so that 0 is as solid as ever, and the rest is weakened by that.
fn thin(c: u32, n: u32) -> u32 { if n == 0 { return c; } let f = |s: u32| (c >> s & 255) * (255 - n) / 255 << s; f(0) | f(8) | f(16) | n << 24 }
/// What the menu stands on, the piece at its side, and a box on them.
pub fn ground() -> u32 { thin(bg(), THIN[0].load(Relaxed)) }
pub fn side() -> u32 { thin(strip(), THIN[1].load(Relaxed)) }
pub fn sheet() -> u32 { thin(panel(), THIN[2].load(Relaxed)) }
/// How much may be seen through dark glass with white words on it: never more than through the rest.
pub fn dark_glass(c: u32) -> u32 { let now_ = THIN[0].load(Relaxed); if now_ == 0 { return 0; } let back = if now().dark { &DARK } else { &LIGHT }; (1..=now_).rev().find(|n| back.iter().all(|b| against(0xffffff, blend(*b, c, *n)) >= 4.5)).unwrap_or(1) }
pub fn through(c: u32, n: u32) -> u32 { thin(c, n) }
/// The curtain, above and below.
pub fn cloth() -> (u32, u32) { let own = accent(index()); if let (Some(c), true) = (own, now().dark) { return ((145..=255).map(|n| mix(c, 0, n)).find(|x| against(SIGNS, *x) >= 4.6).unwrap_or(0), mix(c, bg(), 200)); } if index() == 0 && own.is_none() { (0x1f6f6b, 0x123f45) } else if now().dark { (mix(acc(), 0, 145), mix(acc(), bg(), 200)) } else { (acc(), mix(acc(), 0, 80)) } }
/// The signs on it.
pub const SIGNS: u32 = 0xf4efe2;
/// How another theme would look, for choosing one: background, words, colour.
pub fn sample(i: usize) -> (u32, u32, u32) { let t = worn(i); (t.bg, t.ink, t.road) }

fn light(c: u32) -> f32 { let f = |s: u32| { let v = (c >> s & 255) as f32 / 255.0; if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) } }; 0.2126 * f(16) + 0.7152 * f(8) + 0.0722 * f(0) }
/// How well one colour can be read on another, by the rules for web pages. 4.5 and more is good.
pub fn against(a: u32, b: u32) -> f32 { let (a, b) = (light(a), light(b)); (a.max(b) + 0.05) / (a.min(b) + 0.05) }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn see_through_but_readable() { for i in 0..8 { wear(i); let mut last = [0; 3]; for step in 0..=CLEAR { tune(step); let v = [ground(), side(), sheet()].map(|c| c >> 24); if step == 0 { assert_eq!((v, ground(), glass()), ([0; 3], bg(), false)); } else { assert!(glass() && (0..3).all(|k| v[k] > last[k] || v[k] >= 1 && v[k] == last[k])); } last = v; } println!("{}: {last:?}", now().name); assert!(last[0] >= 40, "{}", now().name); } wear(0); tune(0); assert_eq!(thin(0x804020, 51), 51 << 24 | 0x663319); }
    #[test]
    fn a_colour_of_ones_own() {
        load("key=1\naccents=Sumi:74c6ff,Umi:zzz,Moon:ffffff,Snow:1ffffff,Dusk:b83a34\n"); assert_eq!(accents(), "Dusk:b83a34,Sumi:74c6ff"); wear(7); assert_eq!(acc(), 0x74c6ff); wear(5); assert_eq!(acc(), ALL[5].road); choose(Some(0xf2c14e)); assert_eq!((acc(), sample(5).2), (0xf2c14e, 0xf2c14e)); wear(2); assert_ne!(acc(), 0xb83a34, "too deep to be read");
        let s = format!("accents={}\n", accents()); load(""); wear(5); assert_eq!(acc(), ALL[5].road); load(&s); wear(5); assert_eq!(acc(), 0xf2c14e); choose(None); assert_eq!(accents(), "Dusk:b83a34,Sumi:74c6ff"); load(""); wear(0);
        // Any at all, in any theme, not only those that are offered.
        let mut v: Vec<u32> = ACCENTS.iter().flat_map(|a| a.1).collect(); for r in 0..5u32 { for g in 0..5u32 { for b in 0..5u32 { v.push((r * 255 / 4) << 16 | (g * 255 / 4) << 8 | b * 255 / 4); } } } for i in 0..8 { for c in &v { wear(i); choose(Some(*c)); readable(&format!("{} with {c:06x}", now().name)); choose(None); } } wear(0);
    }
    /// 4.5 is what the rules for readable pages ask for.
    #[test]
    fn every_word_can_be_read_in_every_theme() { for (i, t) in ALL.iter().enumerate() { wear(i); readable(t.name); } wear(0); }
    fn readable(name: &str) { let (a, b) = cloth();
        for (what, x, y) in [("ink", ink(), bg()), ("ink on a panel", ink(), panel()), ("ink chosen", ink(), tint()), ("ink on a button", ink(), btn()), ("ink at the side", ink(), strip()), ("soft", soft(), bg()), ("soft on a panel", soft(), panel()), ("soft chosen", soft(), tint()), ("soft on a button", soft(), btn()), ("soft at the side", soft(), strip()), ("colour", acc(), bg()), ("colour on a panel", acc(), panel()), ("colour chosen", acc(), tint()), ("on the colour", on(), acc()), ("bad", bad(), bg()), ("bad on a panel", bad(), panel()), ("the curtain", SIGNS, a), ("the curtain below", SIGNS, b)] { let n = against(x, y); assert!(n >= 4.5, "{name}: {what} {n:.2}"); } }
}

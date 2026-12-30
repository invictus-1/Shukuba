//! The picture behind the setup: the old highway by night. A traveller with a small folder on the back walks from lantern to lantern
//! until the gate, and the sun comes up beside Fuji. Removing is the same way back. All of it is worked out here, there are no pictures.
//! Units are those of a window of 860 by 540; `k` is how many pixels one of them has.
use crate::gfx::blend;
#[path = "scenes.rs"]
mod scenes;

/// How many pictures there are.
pub const KINDS: u8 = 5;
pub const W: f32 = 860.0; pub const H: f32 = 540.0;
/// How far it is to the gate, and where the lanterns stand on the way.
const FAR: f32 = 1060.0; const LAMPS: [f32; 6] = [-60.0, 190.0, 400.0, 610.0, 820.0, 1235.0];
const ROAD: f32 = 462.0;

pub struct Scene { /** Which picture: 0 is the highway by night, the others are in `scenes.rs`. */ pub kind: u8, /** Seconds since it began. Only for what moves by itself. */ pub t: f32, /** From the first lantern, 0, to the gate, 1. */ pub way: f32, /** Standing 0, walking 1. */ pub pace: f32, /** Night 0, morning 1. */ pub dawn: f32, /** On the way back. */ pub back: bool, /** The folder on the back. */ pub bag: u32 }

fn hash(n: i32) -> f32 { let mut x = n as u32 ^ 0x9e37_79b9; x = (x ^ x >> 16).wrapping_mul(0x45d9_f3b); x = (x ^ x >> 16).wrapping_mul(0x45d9_f3b); ((x ^ x >> 16) & 0xffff) as f32 / 65535.0 }
fn soft(t: f32) -> f32 { let t = t.clamp(0.0, 1.0); t * t * (3.0 - 2.0 * t) }
fn wave(x: f32, seed: i32) -> f32 { let i = x.floor(); let t = soft(x - i); let i = i as i32; let f = |n: i32| hash(n.wrapping_mul(7919).wrapping_add(seed)); f(i) * (1.0 - t) + f(i + 1) * t }
fn mix(a: u32, b: u32, t: f32) -> u32 { blend(b, a, (t.clamp(0.0, 1.0) * 255.0) as u32) }
/// Night, the red hour, morning.
fn hour(c: [u32; 3], d: f32) -> u32 { if d < 0.5 { mix(c[0], c[1], d * 2.0) } else { mix(c[1], c[2], d * 2.0 - 1.0) } }

/// A little noise, against stripes in the sky. The same everywhere, so it is worked out once.
fn noise() -> &'static [f32] { static N: std::sync::OnceLock<Vec<f32>> = std::sync::OnceLock::new(); N.get_or_init(|| (0..128 * 128).map(hash).collect()) }

/// One stretch of land, worked out once for all strips: for each column the foot of its trees, its first line, how much of that one is
/// covered, and the line from which something nearer hides it. `haze`: the colour so many pixels below.
struct Land { base: Vec<f32>, y0: Vec<i32>, edge: Vec<u32>, end: Vec<i32>, haze: Vec<u32>, high: i32 }
impl Land {
    fn new(w: i32, k: f32, c: u32, haze: u32, fade: f32, thick: f32, base: impl Fn(f32) -> f32, trees: impl Fn(f32) -> f32) -> Land {
        let mut l = Land { base: vec![], y0: vec![], edge: vec![], end: vec![i32::MAX; w as usize], haze: (0..=(fade * k).ceil() as i32).map(|i| mix(c, haze, (i as f32 / (fade * k)).min(1.0).powf(1.4) * thick)).collect(), high: 0 };
        for x in 0..w { let u = (x as f32 + 0.5) / k; let b = base(u) * k; let y = b - trees(u) * k; let y0 = y.floor() as i32; l.base.push(b); l.y0.push(y0); l.edge.push(((y0 as f32 + 1.0 - y) * 255.0) as u32); } l.high = l.y0.iter().copied().min().unwrap_or(0); l
    }
}
fn teeth(x: f32, n: i32, step: f32, tall: f32) -> f32 { let i = (x / step).floor(); let u = (x / step - i - 0.5).abs() * 2.0; (1.0 - u) * tall * (0.35 + 0.65 * hash(i as i32 * 13 + n)) }
fn peak(x: f32, c0: f32) -> f32 { let a = ((x - c0).abs() - 20.0).max(0.0); 398.0 - 208.0 * (-a / 118.0).exp() + 1.2 * (wave(x * 0.2, 5) - 0.5) - if (x - c0).abs() < 20.0 { 2.5 * wave(x * 0.16, 8) } else { 0.0 } }
fn sky(d: f32) -> [u32; 3] { [hour([0x080e26, 0x2b2c5e, 0x6fa3c4], d), hour([0x15234b, 0x7b5080, 0xc9d6cf], d), hour([0x35487a, 0xf09a72, 0xffdfae], d)] }
/// Fuji, three rows of hills, the grass at the road, from far to near.
fn lands(w: i32, k: f32, s: &Scene) -> [Land; 5] {
    let d = s.dawn.clamp(0.0, 1.0); let gone = 560.0 - there(s).1; let [_, mid, low] = sky(d); let haze = mix(low, mid, 0.25); let c0 = 505.0 - gone * 0.02;
    let hills = |f: f32, base: f32, tall: f32, len: f32, n: i32| move |x: f32| { let u = x + gone * f + 4000.0; base - tall * (0.65 * wave(u / len, n) + 0.35 * wave(u / len * 2.7, n + 1)) };
    let mut v = [Land::new(w, k, hour([0x263863, 0x67507f, 0x8aa0bd], d), haze, 215.0, 0.9, |x| peak(x, c0), |_| 0.0),
        Land::new(w, k, hour([0x1f2f57, 0x533f6d, 0x7c96a9], d), haze, 95.0, 0.85, hills(0.06, 388.0, 78.0, 150.0, 100), |_| 0.0),
        Land::new(w, k, hour([0x182647, 0x40325b, 0x587c8a], d), haze, 92.0, 0.75, hills(0.13, 412.0, 72.0, 118.0, 200), |x| teeth(x + gone * 0.13 + 4000.0, 3, 6.5, 9.0)),
        Land::new(w, k, hour([0x111b35, 0x2b2444, 0x38606a], d), haze, 105.0, 0.55, hills(0.3, 440.0, 62.0, 96.0, 300), |x| teeth(x + gone * 0.3 + 4000.0, 9, 11.0, 20.0)),
        Land::new(w, k, hour([0x0c1425, 0x211b36, 0x34564f], d), hour([0x080d19, 0x140f22, 0x1d3436], d), 100.0, 1.0, |x| 443.0 - 3.0 * wave((x + gone) * 0.03, 400), |x| teeth(x + gone + 4000.0, 31, 3.2, 3.4))];
    for i in (0..4).rev() { let (a, b) = v.split_at_mut(i + 1); for x in 0..w as usize { a[i].end[x] = b[0].end[x].min(b[0].y0[x] + 1); } } v
}

/// Some lines of the picture. Several are painted at once.
struct Strip<'a> { p: &'a mut [u32], w: i32, from: i32, to: i32, k: f32 }
impl Strip<'_> {
    fn dot(&mut self, x: i32, y: i32, c: u32, a: f32) { let i = ((y - self.from) * self.w + x) as usize; self.p[i] = blend(c, self.p[i], (a * 255.0) as u32); }
    /// Everything within `(x0, y0)` and `(x1, y1)`, by how far each point is from the edge of a shape (below 0: inside). In units.
    fn shape(&mut self, b: [f32; 4], c: u32, a: f32, f: impl Fn(f32, f32) -> f32) { let k = self.k; let lo = |v: f32| (v * k).floor() as i32 - 1; let hi = |v: f32| (v * k).ceil() as i32 + 1; if a <= 0.0 { return; } for y in lo(b[1]).max(self.from)..hi(b[3]).min(self.to) { for x in lo(b[0]).max(0)..hi(b[2]).min(self.w) { let d = f((x as f32 + 0.5) / k, (y as f32 + 0.5) / k) * k; let s = (0.5 - d).clamp(0.0, 1.0) * a; if s > 0.0 { self.dot(x, y, c, s); } } } }
    fn disc(&mut self, x: f32, y: f32, r: f32, c: u32, a: f32) { self.shape([x - r, y - r, x + r, y + r], c, a, |u, v| ((u - x).powi(2) + (v - y).powi(2)).sqrt() - r); }
    fn oval(&mut self, x: f32, y: f32, rx: f32, ry: f32, c: u32, a: f32) { self.shape([x - rx, y - ry, x + rx, y + ry], c, a, |u, v| { let l = (((u - x) / rx).powi(2) + ((v - y) / ry).powi(2)).sqrt(); (l - 1.0) * rx.min(ry) }); }
    /// A stroke with round ends, `r` thick at the start and `q` at the end.
    fn stroke(&mut self, a: (f32, f32), b: (f32, f32), r: f32, q: f32, c: u32, s: f32) { let m = r.max(q); let (dx, dy) = (b.0 - a.0, b.1 - a.1); let l = (dx * dx + dy * dy).max(1e-4); self.shape([a.0.min(b.0) - m, a.1.min(b.1) - m, a.0.max(b.0) + m, a.1.max(b.1) + m], c, s, |x, y| { let t = (((x - a.0) * dx + (y - a.1) * dy) / l).clamp(0.0, 1.0); ((x - a.0 - t * dx).powi(2) + (y - a.1 - t * dy).powi(2)).sqrt() - r - (q - r) * t }); }
    /// Corners in either order, bent outwards everywhere, the edges rounded by `r`.
    fn poly(&mut self, v: &[(f32, f32)], r: f32, c: u32, s: f32) {
        let b = v.iter().fold([f32::MAX, f32::MAX, f32::MIN, f32::MIN], |b, p| [b[0].min(p.0 - r), b[1].min(p.1 - r), b[2].max(p.0 + r), b[3].max(p.1 + r)]);
        self.shape(b, c, s, |x, y| { let (mut d, mut inside) = (f32::MAX, false); let n = v.len(); for i in 0..n { let (a, b) = (v[i], v[(i + 1) % n]); let (ex, ey, wx, wy) = (b.0 - a.0, b.1 - a.1, x - a.0, y - a.1); let t = ((wx * ex + wy * ey) / (ex * ex + ey * ey).max(1e-6)).clamp(0.0, 1.0); d = d.min((wx - ex * t).powi(2) + (wy - ey * t).powi(2)); if (a.1 > y) != (b.1 > y) && x < (b.0 - a.0) * (y - a.1) / (b.1 - a.1) + a.0 { inside = !inside; } } (if inside { -d.sqrt() } else { d.sqrt() }) - r });
    }
    /// Light around a point, strongest in the middle.
    fn glow(&mut self, x: f32, y: f32, r: f32, c: u32, s: f32) { if s <= 0.01 { return; } let z = noise(); let k = self.k; let (cx, cy, r) = (x * k, y * k, r * k); for py in ((cy - r) as i32).max(self.from)..((cy + r) as i32 + 1).min(self.to) { for px in ((cx - r) as i32).max(0)..((cx + r) as i32 + 1).min(self.w) { let d = ((px as f32 - cx).powi(2) + (py as f32 - cy).powi(2)) / (r * r); if d < 1.0 { let i = ((py - self.from) * self.w + px) as usize; let a = (1.0 - d.sqrt()).powi(2) * s; let o = self.p[i]; let m = |q: u32| (((o >> q & 255) as f32 + (c >> q & 255) as f32 * a + 0.5 * z[((px & 127) + (py & 127) * 128) as usize]).min(255.0) as u32) << q; self.p[i] = m(0) | m(8) | m(16); } } } }
    /// Land up to a height for each column, fading into the haze below. Only where nothing in front hides it.
    fn land(&mut self, l: &Land) {
        let fade = l.haze.len() - 1; for y in self.from.max(l.high)..self.to { let row = ((y - self.from) * self.w) as usize; for (x, p) in self.p[row..row + self.w as usize].iter_mut().enumerate() { let y0 = l.y0[x]; if y < y0 || y >= l.end[x] { continue; } let q = l.haze[((y as f32 - l.base[x]).max(0.0) as usize).min(fade)]; *p = if y == y0 { blend(q, *p, l.edge[x]) } else { q }; } }
    }
    fn lamp(&mut self, x: f32, lit: f32, ink: u32, t: f32, seed: i32) {
        let f = 1.0 + 0.05 * (t * 7.0 + seed as f32).sin() + 0.04 * (t * 11.3 + seed as f32 * 2.0).sin(); let y = ROAD - 96.0;
        self.glow(x, y, 150.0, 0xb8702c, 0.62 * lit * f); if lit > 0.01 { self.oval(x, ROAD + 9.0, 64.0 * lit, 9.0, 0xffc377, 0.16 * lit * f); }
        self.stroke((x, ROAD + 2.0), (x, y + 14.0), 2.6, 2.2, ink, 1.0); self.stroke((x - 9.0, ROAD + 2.0), (x + 9.0, ROAD + 2.0), 2.6, 2.6, ink, 1.0);
        self.poly(&[(x - 8.0, y - 12.0), (x + 8.0, y - 12.0), (x + 6.5, y + 12.0), (x - 6.5, y + 12.0)], 1.0, mix(mix(ink, 0x8494b4, 0.35), 0xffcf87, lit), 1.0); if lit > 0.01 { self.oval(x, y + 1.0, 5.0, 8.0, 0xfff3d4, 0.85 * lit * f.min(1.0)); }
        for q in [-4.0, 4.0] { self.stroke((x - 8.0, y + q), (x + 8.0, y + q), 0.45, 0.45, ink, 0.55); } self.stroke((x - 8.6, y - 12.0), (x - 7.0, y + 13.0), 0.9, 0.9, ink, 1.0); self.stroke((x + 8.6, y - 12.0), (x + 7.0, y + 13.0), 0.9, 0.9, ink, 1.0); self.stroke((x - 8.0, y + 13.0), (x + 8.0, y + 13.0), 1.5, 1.5, ink, 1.0);
        self.poly(&[(x - 14.0, y - 13.0), (x, y - 23.0), (x + 14.0, y - 13.0)], 1.2, ink, 1.0);
    }
    fn pine(&mut self, x: f32, y: f32, s: f32, c: u32, seed: i32, sway: f32) { let lean = (hash(seed) - 0.5) * 26.0 * s; let top = (x + lean + sway, y - 104.0 * s); let mid = (x - lean * 0.35, y - 52.0 * s); self.stroke((x, y + 6.0), mid, 4.2 * s, 3.2 * s, c, 1.0); self.stroke(mid, top, 3.2 * s, 1.6 * s, c, 1.0);
        for i in 0..5 { let u = i as f32 / 4.0; let side = if (i + seed) % 2 == 0 { 1.0 } else { -1.0 }; let r = (34.0 - 17.0 * u + 9.0 * hash(seed * 5 + i)) * s; let (cx, cy) = (mid.0 + (top.0 - mid.0) * u + side * (17.0 - 13.0 * u) * s + sway * u, mid.1 + (top.1 - mid.1) * u - 3.0 * s); for (o, q, h) in [(0.0, 1.0, 0.24), (-0.38, 0.62, 0.27), (0.36, 0.55, 0.28)] { self.oval(cx + o * r, cy - (1.0 - q) * 9.0 * s, r * q, r * h, c, 1.0); } } }
    fn walker(&mut self, x: f32, s: &Scene, d: f32) {
        let f = if s.back { -1.0 } else { 1.0 }; let ph = s.way * FAR / 58.0 * std::f32::consts::PI; let a = s.pace; let up = -(ph.sin().abs()) * 2.2 * a - (s.t * 1.7).sin() * 0.35 * (1.0 - a); let y = ROAD + 14.0; let lean = 0.07 * a;
        let ink = hour([0x0a101f, 0x181427, 0x1c2a34], d); let cape = hour([0x25345a, 0x46385f, 0x3e5f73], d); let at = |u: f32, v: f32| (x + f * (u - v * lean), y + v + up);
        self.oval(x, y + 1.0, 26.0, 4.0, 0x04070e, 0.42);
        for (o, c) in [(std::f32::consts::PI, mix(ink, cape, 0.25)), (0.0, ink)] { let p = ph * f + o; let th = a * 0.52 * p.sin() * if s.back { -1.0 } else { 1.0 }; let going = if s.back { -p.cos() } else { p.cos() } * if s.back { -1.0 } else { 1.0 }; let kn = a * (0.12 + 0.85 * going.max(0.0)); let still = (1.0 - a) * if o > 1.0 { -0.12 } else { 0.1 }; let th = th + still; let hip = at(0.0, -43.0); let knee = (hip.0 + f * 21.0 * th.sin(), hip.1 + 21.0 * th.cos()); let b = th - kn; let foot = (knee.0 + f * 21.0 * b.sin(), knee.1 + 21.0 * b.cos()); self.stroke(hip, knee, 5.0, 3.8, c, 1.0); self.stroke(knee, foot, 3.4, 2.4, c, 1.0); self.stroke(foot, (foot.0 + f * 6.0, foot.1 + 0.5), 2.1, 1.7, c, 1.0); }
        // the folder on the back, tied on with a cord
        let b = |u: f32, v: f32| at(u - 15.0, v - 66.0 + a * (ph * 2.0).cos() * 0.8); self.poly(&[b(-13.0, -10.0), b(-4.0, -10.0), b(-2.0, -5.0), b(-13.0, -5.0)], 1.6, mix(s.bag, 0, 0.28), 1.0); self.poly(&[b(-13.0, -6.0), b(9.0, -6.0), b(9.0, 11.0), b(-13.0, 11.0)], 1.8, s.bag, 1.0); self.stroke(b(-13.5, 0.0), b(9.0, 0.0), 0.5, 0.5, mix(s.bag, 0, 0.45), 0.8);
        let flap = a * 3.0 * (ph * 2.0).sin(); self.poly(&[at(-7.0, -74.0), at(7.0, -74.0), at(12.5, -48.0), at(13.0, -31.0), at(-14.0 - flap, -30.0), at(-10.0, -50.0)], 2.0, cape, 1.0); self.stroke(at(-9.5, -50.0), at(11.5, -50.0), 1.7, 1.7, ink, 0.9); self.stroke(at(-7.0, -72.0), at(8.0, -54.0), 0.9, 0.9, s.bag, 0.8);
        self.disc(at(2.5, -81.0).0, at(2.5, -81.0).1, 6.6, hour([0x9a7f78, 0xc79a86, 0xe2bd9e], d), 1.0);
        let straw = hour([0x8a7350, 0xc2935c, 0xe0bf7e], d); self.poly(&[at(-17.0, -82.0), at(-6.0, -93.0), at(2.5, -99.0), at(11.0, -93.0), at(22.0, -82.0)], 1.0, straw, 1.0); for u in [-9.0, -3.0, 2.5, 8.0, 14.0] { self.stroke(at(2.5, -98.0), at(u, -82.0), 0.35, 0.35, ink, 0.4); } self.stroke(at(-17.0, -81.6), at(22.0, -81.6), 1.0, 1.0, mix(straw, ink, 0.45), 1.0);
        // the lantern in front, on a short stick
        let hand = at(17.0, -59.0 + a * (ph * 2.0).sin() * 1.2); self.stroke(at(5.0, -69.0), at(11.0, -57.0), 3.4, 2.8, mix(cape, ink, 0.25), 1.0); self.stroke(at(11.0, -57.0), hand, 2.8, 1.9, mix(cape, ink, 0.25), 1.0); let tip = (hand.0 + f * 15.0, hand.1 - 9.0); self.stroke((hand.0 - f * 6.0, hand.1 + 3.6), tip, 0.9, 0.7, ink, 1.0);
        let sw = (s.t * 2.1).sin() * 0.09 + a * (ph).sin() * 0.16; let l = (tip.0 + 17.0 * sw.sin(), tip.1 + 17.0 * sw.cos()); self.stroke(tip, l, 0.4, 0.4, ink, 0.9); let on = 1.0 - 0.55 * soft(d * 1.6 - 0.7); let fl = 1.0 + 0.05 * (s.t * 8.7).sin(); self.glow(l.0, l.1 + 2.0, 120.0, 0xc07a30, 0.62 * on * fl); self.oval(l.0, ROAD + 17.0, 44.0, 6.0, 0xffc377, 0.2 * on); self.oval(l.0, l.1 + 2.0, 6.8, 8.6, 0xffca7c, 1.0); self.oval(l.0, l.1 + 2.5, 3.9, 5.8, 0xfff4d8, 0.9 * on); for q in [-3.0, 0.6, 4.2] { self.oval(l.0, l.1 + 2.0 + q, 6.4 - q.abs() * 0.3, 0.4, 0xa8621f, 0.55); } for q in [-6.4, 10.2] { self.stroke((l.0 - 2.8, l.1 + q), (l.0 + 2.8, l.1 + q), 0.9, 0.9, ink, 1.0); }
    }
}

/// The brush paints on bright paper, so what stands on it is dark. The others begin at night.
pub fn on_paper(s: &Scene) -> bool { s.kind == 1 }
/// Where the traveller stands in the window, and where the way begins there.
fn there(s: &Scene) -> (f32, f32) { let x = 560.0 - 110.0 * soft(s.way * 4.0) + 192.0 * soft(s.way * 4.0 - 3.0); (x, x - s.way * FAR) }
/// The middle of the board on the gate, for its two signs. Out of sight on most of the way.
pub fn board(s: &Scene) -> (f32, f32) { if s.kind != 0 { return scenes::sign(s); } (there(s).1 + FAR + 6.0, ROAD - 141.0) }

pub fn paint(p: &mut [u32], w: i32, h: i32, k: f32, s: &Scene) {
    if w <= 0 || h <= 0 { return; } match s.kind { 1 | 4 => { let l = scenes::still(w, h, k, s.kind); strips(p, w, h, k, |g| if s.kind == 1 { scenes::brush(g, s, &l) } else { scenes::map(g, s, &l) }) } 2 => { let l = scenes::sheets(w, k, s); strips(p, w, h, k, |g| scenes::book(g, s, &l)) } 3 => strips(p, w, h, k, |g| scenes::train(g, s)), _ => { let l = lands(w, k, s); strips(p, w, h, k, |g| strip(g, s, &l)) } }
}
/// Several strips of it at once.
fn strips(p: &mut [u32], w: i32, h: i32, k: f32, f: impl Fn(&mut Strip) + Sync) {
    let n = std::thread::available_parallelism().map_or(1, |n| n.get() / 2).clamp(1, 6) as i32; let each = (h + n - 1) / n; let f = &f;
    std::thread::scope(|sc| for (i, p) in p.chunks_mut((each * w) as usize).enumerate() { let from = i as i32 * each; let to = from + p.len() as i32 / w; sc.spawn(move || { f(&mut Strip { p, w, from, to, k }); }); });
}
fn strip(g: &mut Strip, s: &Scene, lands: &[Land; 5]) {
    let d = s.dawn.clamp(0.0, 1.0); let k = g.k; let (me, start) = there(s); let gone = 560.0 - start; let (w, t) = (g.w, s.t);
    // the sky, its steps hidden by a little noise
    let [top, mid, low] = sky(d); let z = noise(); let bottom = (445.0 * k) as i32 + 1; let part = |c: u32, q: u32| (c >> q & 255) as f32;
    for y in g.from..g.to.min(bottom) { let v = y as f32 / k / 400.0; let c: [f32; 3] = std::array::from_fn(|i| { let q = [0, 8, 16][i]; if v < 0.55 { let u = v / 0.55; part(top, q) * (1.0 - u) + part(mid, q) * u } else { let u = ((v - 0.55) / 0.45).min(1.0); part(mid, q) * (1.0 - u) + part(low, q) * u } }); let row = ((y - g.from) * w) as usize; let z = &z[((y & 127) * 128) as usize..][..128]; for (x, p) in g.p[row..row + w as usize].iter_mut().enumerate() { let z = z[x & 127]; *p = (c[0] + z) as u32 | ((c[1] + z) as u32) << 8 | ((c[2] + z) as u32) << 16; } }
    let night = 1.0 - soft(d * 2.2);
    if night > 0.0 { for i in 0..130 { let (x, y) = (hash(i * 3) * W, hash(i * 3 + 1).powf(1.3) * 330.0); let b = hash(i * 3 + 2); g.disc(x, y, 0.5 + b * 0.8, 0xe8efff, night * (0.25 + 0.6 * b) * (0.75 + 0.25 * (t * (0.8 + 2.0 * b) + i as f32).sin())); } let (x, y) = (668.0 - gone * 0.01, 104.0 + 60.0 * d); g.glow(x, y, 190.0, 0x5c75b8, 0.55 * night); g.disc(x, y, 35.0, 0xf3ecd6, night); for (a, b, r) in [(-10.0, -8.0, 7.0), (8.0, 4.0, 9.0), (-6.0, 13.0, 5.0), (14.0, -13.0, 4.0)] { g.disc(x + a, y + b, r, 0xd9d2bf, 0.45 * night); } }
    let sun = soft((d - 0.3) / 0.7); if sun > 0.0 { let (x, y) = (690.0, 452.0 - 262.0 * sun); g.glow(x, y, 300.0, 0xb85a30, 0.75 * sun.min(1.0)); g.disc(x, y, 52.0, mix(0xf0683a, 0xe8503a, sun), soft(sun * 4.0)); }
    for i in 0..5 { let y = 150.0 + 46.0 * i as f32 + 14.0 * hash(i + 40); let x = (hash(i + 50) * 1300.0 - gone * 0.03 - t * (2.0 + hash(i + 60) * 3.0)).rem_euclid(1300.0) - 220.0; let l = 130.0 + 120.0 * hash(i + 70); let c = hour([0x40547f, 0xe8a596, 0xfff4e2], d); for (o, q, r) in [(0.0, 1.0, 5.5), (0.22, 0.6, 5.0), (-0.12, 0.5, 4.5)] { let (cx, cy, e) = (x + o * l, y + (1.0 - q) * 16.0 * if o > 0.0 { 1.0 } else { -1.0 }, l * q * 0.5); g.stroke((cx - e, cy), (cx + e, cy), r, r, c, 0.16 + 0.16 * d); } }
    // Fuji, and the land in front of it
    let c0 = 505.0 - gone * 0.02; g.land(&lands[0]);
    { let snow = hour([0x93a6d2, 0xf6c7b8, 0xfffaf2], d); let line = |x: f32| 252.0 + 26.0 * (wave(x * 0.085, 21) - 0.5) + 15.0 * (wave(x * 0.31, 22) - 0.5); for x in (((c0 - 72.0) * k) as i32).max(0)..(((c0 + 72.0) * k) as i32).min(w) { let u = (x as f32 + 0.5) / k; let (a, b) = (peak(u, c0) * k, line(u) * k); for y in (a.floor() as i32).max(g.from)..(b.ceil() as i32).min(g.to) { let y1 = y as f32; let s = (y1 + 1.0 - a).clamp(0.0, 1.0) * (b - y1).clamp(0.0, 1.0) * if u > c0 + 6.0 * (wave(y1 / k * 0.2, 4) - 0.5) { 1.0 } else { 0.8 }; if s > 0.0 { g.dot(x, y, snow, s); } } } }
    for l in &lands[1..4] { g.land(l); }
    let near = hour([0x0c1428, 0x1f1a34, 0x25454c], d); for i in ((gone * 0.62 - 200.0) / 170.0).floor() as i32..=((gone * 0.62 + W + 200.0) / 170.0) as i32 { if hash(i * 17 + 3) > 0.28 { let x = i as f32 * 170.0 + 90.0 * hash(i * 17 + 5) - gone * 0.62; g.pine(x, 446.0, 0.95 + 0.5 * hash(i * 17 + 7), near, i.unsigned_abs() as i32 + 11, (t * 0.9 + i as f32).sin() * 1.4); } }
    // the road
    let grass = hour([0x0c1425, 0x211b36, 0x34564f], d); let way = hour([0x26355a, 0x6a5068, 0xd2b48c], d); g.land(&lands[4]);
    for y in ((ROAD - 9.0) * k) as i32..((ROAD + 34.0) * k) as i32 { if y < g.from || y >= g.to { continue; } let v = (y as f32 + 0.5) / k; for x in 0..w { let u = x as f32 / k + gone; let (a, b) = (ROAD - 5.0 + 2.6 * (wave(u * 0.045, 410) - 0.5), ROAD + 27.0 + 4.5 * (wave(u * 0.032, 420) - 0.5)); let c = ((v - a) * k).clamp(0.0, 1.0) * ((b - v) * k).clamp(0.0, 1.0); if c > 0.0 { let m = 0.08 * wave(u * 0.5 + v * 3.0, 430) + 0.16 * (v - a) / 32.0; g.dot(x, y, mix(way, grass, m), c * 0.92); } } }
    let from = gone - 40.0; for i in (from / 23.0) as i32..((from + W + 80.0) / 23.0) as i32 { let (a, b) = (hash(i * 5 + 900), hash(i * 5 + 901)); g.oval(i as f32 * 23.0 + 20.0 * a - gone, ROAD + 1.0 + 22.0 * b, 1.4 + 2.4 * a, 0.7 + 0.8 * a, mix(way, grass, 0.5), 0.7); }
    let ink = hour([0x080d1a, 0x151122, 0x1a2830], d); let his = me + if s.back { -14.0 } else { 14.0 };
    for (i, l) in LAMPS.iter().enumerate() { let x = start + l; if (-170.0..W + 170.0).contains(&x) { g.lamp(x, soft((his - x + 16.0) / 46.0) * (1.0 - 0.45 * soft(d * 1.8 - 0.8)), ink, t, i as i32 * 3); } }
    // The gate: one post behind the traveller, one in front.
    let gate = start + FAR + 6.0; let wood = hour([0x150f1c, 0x2f1d28, 0x5a3b30], d); let gate_near = (-160.0..W + 160.0).contains(&gate); let post = |g: &mut Strip, x: f32, y: f32, r: f32, c: u32| { g.stroke((x, y), (x, ROAD - 172.0), r, r * 0.9, c, 1.0); g.stroke((x - r * 1.5, y), (x + r * 1.5, y), 3.6, 3.6, ink, 1.0); };
    if gate_near { post(g, gate - 74.0, ROAD + 2.0, 5.0, mix(wood, ink, 0.35)); post(g, gate + 60.0, ROAD + 2.0, 5.0, mix(wood, ink, 0.35)); }
    g.walker(me, s, d);
    if gate_near {
        let y = ROAD - 172.0; post(g, gate - 62.0, ROAD + 27.0, 6.6, wood); post(g, gate + 74.0, ROAD + 27.0, 6.6, wood); g.stroke((gate - 98.0, y + 16.0), (gate + 110.0, y + 16.0), 4.2, 4.2, wood, 1.0); g.stroke((gate - 104.0, y - 2.0), (gate + 116.0, y - 2.0), 5.4, 5.4, mix(wood, ink, 0.2), 1.0);
        g.poly(&[(gate - 128.0, y - 7.0), (gate - 108.0, y - 24.0), (gate + 120.0, y - 24.0), (gate + 140.0, y - 7.0)], 2.0, ink, 1.0); g.stroke((gate - 112.0, y - 25.0), (gate + 124.0, y - 25.0), 3.4, 3.4, mix(ink, wood, 0.4), 1.0); for i in 0..15 { let x = gate - 104.0 + 16.0 * i as f32; g.stroke((x, y - 22.0), (x - 5.0 + i as f32 * 0.7, y - 7.0), 0.7, 0.7, mix(ink, way, 0.25), 0.7); }
        let (bx, by) = board(s); for q in [-11.0, 11.0] { g.stroke((bx + q, by - 27.0), (bx + q, by - 18.0), 0.8, 0.8, ink, 1.0); } g.poly(&[(bx - 18.0, by - 19.0), (bx + 18.0, by - 19.0), (bx + 18.0, by + 47.0), (bx - 18.0, by + 47.0)], 2.0, ink, 1.0); g.poly(&[(bx - 15.5, by - 16.5), (bx + 15.5, by - 16.5), (bx + 15.5, by + 44.5), (bx - 15.5, by + 44.5)], 1.0, hour([0x3b2c2c, 0x7a5242, 0xd9b483], d), 1.0);
    }
    // tall grass right in front, gone by faster than everything else
    let front = hour([0x050912, 0x0e0b18, 0x122227], d); let q = 1.35; for i in ((gone * q - 60.0) / 19.0) as i32..((gone * q + W + 60.0) / 19.0) as i32 { let (a, b) = (hash(i * 7 + 1500), hash(i * 7 + 1501)); let x = i as f32 * 19.0 + 16.0 * a - gone * q; let tall = 20.0 + 46.0 * b * b; let bend = (t * 1.1 + i as f32 * 0.35).sin() * 3.0 + 9.0 * (a - 0.4); let y = H + 4.0; let m = (x + bend * 0.35, y - tall * 0.6); g.stroke((x, y), m, 1.5, 1.1, front, 1.0); let e = (x + bend * 1.6, y - tall); g.stroke(m, e, 1.1, 0.4, front, 1.0); if b > 0.72 { g.stroke(e, (e.0 + bend * 0.5 + 2.0, e.1 - 8.0), 1.9, 0.6, front, 1.0); } }
    // birds and blossoms in the morning
    let day = soft((d - 0.72) / 0.28); if day > 0.0 && !s.back { for i in 0..7 { let j = (i as f32 - 3.0).abs(); let x = (t * 22.0 - 40.0 * j + 20.0 * i as f32).rem_euclid(1500.0) - 200.0; let y = 132.0 + 11.0 * j + 6.0 * hash(i + 3) + (t * 0.7 + i as f32).sin() * 2.0; let u = 3.6 * (t * 5.0 + i as f32 * 0.9).sin(); for z in [-1.0, 1.0] { g.stroke((x, y), (x + z * 5.0, y - 2.6 - u * 0.5), 0.9, 0.8, 0x3a4a5e, 0.8 * day); g.stroke((x + z * 5.0, y - 2.6 - u * 0.5), (x + z * 10.5, y + u * 0.3), 0.8, 0.4, 0x3a4a5e, 0.8 * day); } }
        for i in 0..26 { let v = 16.0 + 20.0 * hash(i + 700); let y = (hash(i + 710) * 560.0 + t * v).rem_euclid(560.0) - 10.0; let x = (hash(i + 720) * 940.0 - t * v * 0.8 + 18.0 * (t * 0.9 + i as f32).sin()).rem_euclid(940.0) - 40.0; let r = (t * 2.2 + i as f32 * 1.7).sin(); g.oval(x, y, 3.4, 0.9 + 1.5 * r.abs(), if r > 0.0 { 0xffd9df } else { 0xf6b3c0 }, 0.9 * day); } }
}

#[cfg(test)]
mod tests {
    use super::*;
    /// Every hour of the way at every size, and nothing outside the picture.
    #[test]
    fn the_whole_way() {
        let out = crate::bin::home().join("shots"); std::fs::create_dir_all(&out).unwrap(); let mut cv = crate::gfx::Canvas::new(1.0);
        for (n, way, pace, dawn, back) in [("a idle", 0.0, 0.0, 0.0, false), ("b off", 0.12, 1.0, 0.05, false), ("c half", 0.46, 1.0, 0.36, false), ("d late", 0.8, 1.0, 0.62, false), ("e near", 0.93, 1.0, 0.8, false), ("f there", 1.0, 0.0, 1.0, false), ("g evening", 1.0, 0.0, 0.55, true), ("h back", 0.55, 1.0, 0.3, true), ("i gone", 0.0, 0.0, 0.0, true)] {
            cv.resize(860, 540); let s = Scene { kind: 0, t: 3.7, way, pace, dawn, back, bag: 0x6fe0c0 }; paint(cv.pixels(), 860, 540, 1.0, &s); cv.png(&out.join(format!("way {n}.png"))); }
        for kind in 1..=4 { for (n, way, pace, dawn, back) in [("a", 0.02, 0.6, 0.0, false), ("b", 0.4, 1.0, 0.33, false), ("c", 0.74, 1.0, 0.62, false), ("d", 1.0, 0.0, 1.0, false), ("e", 0.5, 1.0, 0.28, true)] { cv.resize(1290, 810); paint(cv.pixels(), 1290, 810, 1.5, &Scene { kind, t: 3.7, way, pace, dawn, back, bag: 0x6fe0c0 }); cv.png(&out.join(format!("scene {kind} {n}.png"))); } for (w, h, k) in [(301, 200, 0.35), (1, 1, 1.0)] { cv.resize(w, h); paint(cv.pixels(), w, h, k, &Scene { kind, t: 9.0, way: 0.99, pace: 0.4, dawn: 0.95, back: false, bag: 0 }); } }
        for (w, h, k) in [(1290, 810, 1.5), (301, 200, 0.35), (1, 1, 1.0)] { cv.resize(w, h); paint(cv.pixels(), w, h, k, &Scene { kind: 0, t: 9.0, way: 0.99, pace: 0.4, dawn: 0.95, back: false, bag: 0xc7acff }); }
    }
    /// By hand, in a finished build: how long one picture takes.
    #[test]
    #[ignore]
    fn how_fast() { for (k, n) in [(1.0, "100 %"), (1.5, "150 %"), (2.0, "200 %")] { let (w, h) = ((W * k) as i32, (H * k) as i32); let mut p = vec![0; (w * h) as usize]; let t = std::time::Instant::now(); for i in 0..30 { paint(&mut p, w, h, k, &Scene { kind: std::env::var("KAIDO_KIND").map_or(0, |n| n.parse().unwrap()), t: i as f32 * 0.016, way: i as f32 / 30.0, pace: 1.0, dawn: i as f32 / 30.0, back: false, bag: 0x6fe0c0 }); } println!("{n}: {:.1} ms", t.elapsed().as_secs_f64() * 1000.0 / 30.0); } }
}

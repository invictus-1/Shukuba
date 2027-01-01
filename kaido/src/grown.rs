//! What grew since the last count: the sizes of the larger folders and files, kept as numbers only. No name is written down, each way is only
//! a number made from it. Two counts are kept for a folder, so that counting again on the same day still says what happened since the day before.
use crate::{bin, safe, space::{Bit, Tree}};
use std::{fs, path::{Path, PathBuf}};

/// Less than this isn't worth a place, and less than `SHOWN` isn't said.
const LEAST: u64 = 64 * 1024;
pub const SHOWN: u64 = 1024 * 1024;
/// A count from before 1.1.11 had files with several names in it several times: compared with that, everything would seem to have shrunk.
const HEAD: &[u8; 16] = b"Kaido sizes 2\n\0\0";
/// A count younger than this isn't replaced: then there is always one to compare with.
const FRESH: u64 = 20 * 3600;
const MOST: usize = 40;

/// An older count: when it was, and how much each way took up.
pub struct Past { pub time: u64, v: Vec<(u64, u64)> }
fn mix(mut h: u64, n: &str) -> u64 { let mut one = |b: u8| { h = (h ^ b as u64).wrapping_mul(0x0000_0100_0000_01b3); h ^= h >> 29; }; one(b'\\'); if n.is_ascii() { for b in n.bytes() { one(b.to_ascii_lowercase()); } } else { for b in n.to_lowercase().bytes() { one(b); } } h }
const START: u64 = 0xcbf2_9ce4_8422_2325;
fn way(s: &str) -> u64 { s.split('\\').filter(|p| !p.is_empty()).fold(START, mix) }
impl Past {
    /// How much this way took up then. Nothing: it wasn't there, or it was small.
    pub fn was(&self, w: &str) -> u64 { let h = way(w); self.v.binary_search_by_key(&h, |x| x.0).map_or(0, |i| self.v[i].1) }
    /// What it takes up more now, or less.
    pub fn more(&self, t: &Tree, b: Bit) -> i64 { if let Bit::Rest(_) = b { return 0; } t.size(b) as i64 - self.was(&t.way(b)) as i64 }
    fn read(p: &Path) -> Option<Past> {
        let b = fs::read(p).ok()?; let n = |i: usize| b.get(i..i + 8).map(|x| u64::from_le_bytes(x.try_into().unwrap())); if b.get(..16)? != HEAD { return None; } let (time, k) = (n(16)?, n(24)? as usize); if k > 50_000_000 || b.len() != 32 + k * 16 { return None; }
        let v: Vec<(u64, u64)> = b[32..].chunks_exact(16).map(|c| (u64::from_le_bytes(c[..8].try_into().unwrap()), u64::from_le_bytes(c[8..].try_into().unwrap()))).collect(); v.windows(2).all(|w| w[0].0 <= w[1].0).then_some(Past { time, v })
    }
    /// The one that was there becomes `older`, once this one is written.
    fn write(&self, p: &Path, older: Option<&Path>) -> std::io::Result<()> { let mut b = Vec::with_capacity(32 + self.v.len() * 16); b.extend(HEAD); b.extend(self.time.to_le_bytes()); b.extend((self.v.len() as u64).to_le_bytes()); for (h, s) in &self.v { b.extend(h.to_le_bytes()); b.extend(s.to_le_bytes()); } let t = p.with_extension("new"); fs::write(&t, b)?; if let Some(o) = older { fs::rename(p, o)?; } fs::rename(&t, p) }
}
/// This count as it is kept.
fn now(t: &Tree, time: u64) -> Past {
    let mut v = vec![]; let mut h = vec![START; t.v.len()]; for i in 0..t.v.len() { if i > 0 { h[i] = mix(h[t.v[i].up as usize], t.dir(i as u32)); } if t.v[i].size >= LEAST { v.push((h[i], t.v[i].size)); for (n, s) in t.files(i as u32).take_while(|f| f.1 >= LEAST) { v.push((mix(h[i], n), s)); } } } v.sort_unstable(); v.dedup_by_key(|x| x.0); Past { time, v }
}
pub fn place() -> PathBuf { bin::home().join("Grown") }
/// The number of the drive: another stick under the same letter is another place.
fn drive(top: &str) -> u32 { let mut n = 0; if top.len() >= 2 && top.as_bytes()[1] == b':' { unsafe { windows_sys::Win32::Storage::FileSystem::GetVolumeInformationW(safe::wide(&format!("{}\\", &top[..2])).as_ptr(), std::ptr::null_mut(), 0, &mut n, std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null_mut(), 0); } } n }

/// What this folder is compared with, and what is to be kept once it has been shown. A drive read by its table has a list of its own: it holds more than one that was walked through.
pub fn compare(top: &str, direct: bool, t: &Tree) -> (Option<Past>, impl FnOnce()) { at(&place(), &format!("{:016x}{:08x}{}", way(top), drive(top), direct as u8), bin::now(), t) }
fn at(dir: &Path, name: &str, time: u64, t: &Tree) -> (Option<Past>, impl FnOnce()) {
    let (a, b) = (dir.join(format!("{name}.a")), dir.join(format!("{name}.b"))); let last = Past::read(&a); let old = last.as_ref().is_none_or(|p| p.time > time || time - p.time >= FRESH); let (first, mine) = (last.is_none(), old.then(|| now(t, time)));
    let past = if old { last } else { Past::read(&b).or(last) }; let dir = dir.to_path_buf();
    (past, move || if let Some(n) = mine { let _ = fs::create_dir_all(&dir); if n.write(&a, (!first).then_some(b.as_path())).is_ok() { tidy(&dir); } })
}
/// Keeps the newest ones.
fn tidy(dir: &Path) { let Ok(d) = fs::read_dir(dir) else { return }; let mut v: Vec<_> = d.flatten().filter(|e| { let n = e.file_name(); let n = n.to_string_lossy(); n.len() == 27 && n.as_bytes()[..25].iter().all(u8::is_ascii_hexdigit) }).filter_map(|e| Some((e.metadata().ok()?.modified().ok()?, e.path()))).collect(); v.sort(); let n = v.len().saturating_sub(MOST); for (_, p) in &v[..n] { let _ = fs::remove_file(p); } }

#[cfg(test)]
mod tests {
    use super::*; use crate::{safe_test::ground, space::{run, Live}};
    #[test]
    fn says_what_grew() {
        let (_g, d) = ground("grown"); let kept = d.join("kept"); let g = d.join("Harbour"); fs::create_dir_all(g.join("写真")).unwrap(); fs::write(g.join("写真").join("Boats.bin"), vec![1u8; 3 << 20]).unwrap(); fs::write(g.join("small.txt"), "x").unwrap(); fs::write(g.join("goes.bin"), vec![1u8; 2 << 20]).unwrap();
        let count = || { let l = Live::default(); run(&[g.to_str().unwrap().into()], true, &l); let t = l.tree.lock().unwrap().take().unwrap(); t }; let t = count(); let day = 86_400; let (p, keep) = at(&kept, &"a".repeat(25), 10 * day, &t); assert!(p.is_none()); keep();
        fs::write(g.join("写真").join("Boats.bin"), vec![1u8; 8 << 20]).unwrap(); fs::write(g.join("new.bin"), vec![1u8; 4 << 20]).unwrap(); fs::remove_file(g.join("goes.bin")).unwrap();
        // The same day: compared with the only one there is, and nothing is kept.
        let t = count(); let (p, keep) = at(&kept, &"a".repeat(25), 10 * day + 60, &t); keep(); let p = p.unwrap(); assert_eq!(p.time, 10 * day); let of = |p: &Past, t: &Tree, n: &str| t.within(0).into_iter().find(|b| t.name(*b) == n).map(|b| p.more(t, b)).unwrap(); assert_eq!((of(&p, &t, "写真"), of(&p, &t, "new.bin"), of(&p, &t, "small.txt").unsigned_abs() < SHOWN), (5 << 20, 4 << 20, true)); assert_eq!(p.more(&t, Bit::Dir(0)) >> 20, 7); assert_eq!(p.was(r"GOES.bin"), 2 << 20); assert_eq!(p.was(r"写真\boats.BIN"), 3 << 20);
        // A day later it is kept, and what comes the same day still has the older one beside it.
        let (p, keep) = at(&kept, &"a".repeat(25), 11 * day, &t); assert_eq!(p.unwrap().time, 10 * day); keep(); let (p, keep) = at(&kept, &"a".repeat(25), 11 * day + 5, &t); keep(); assert_eq!(p.unwrap().time, 10 * day); let (p, keep) = at(&kept, &"a".repeat(25), 12 * day, &t); keep(); let p = p.unwrap(); assert!(p.time == 11 * day && p.more(&t, Bit::Dir(0)) == 0);
        // No name is in it, half a file is none, and there are never too many.
        let b = fs::read(kept.join(format!("{}.a", "a".repeat(25)))).unwrap(); assert!(!b.windows(4).any(|w| w.eq_ignore_ascii_case(b"boat"))); fs::write(kept.join(format!("{}.a", "a".repeat(25))), &b[..b.len() - 3]).unwrap(); assert_eq!(at(&kept, &"a".repeat(25), 13 * day, &t).0.map(|p| p.time), None);
        for i in 0..60 { at(&kept, &format!("{i:025x}"), day, &t).1(); } assert_eq!(fs::read_dir(&kept).unwrap().count(), MOST);
    }
}

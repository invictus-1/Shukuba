//! Renaming, moving on the same drive, new folders. One step of Windows each, so nothing is ever half done, and nothing is ever replaced.
use crate::{bin::{may, Item}, safe::{self, child, child_dir, erase, exactly, new_dir, put, Res, Why}};
use std::{thread, time::{Duration, Instant}};

/// What got a new place or name, and what didn't.
#[derive(Default, Debug)]
pub struct Shifted { pub done: Vec<(Item, String)>, pub failed: Vec<(String, Why)> }

/// Whether Windows and every program can live with this name.
pub fn good(n: &str) -> bool {
    let stem = n.split('.').next().unwrap_or("").trim_end().to_uppercase(); let b = stem.as_bytes();
    let own = matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL" | "CONIN$" | "CONOUT$") || (stem.chars().count() == 4 && (stem.starts_with("COM") || stem.starts_with("LPT")) && (b[3].is_ascii_digit() || stem.ends_with(['¹', '²', '³'])));
    !n.trim().is_empty() && !own && n.encode_utf16().count() <= 255 && !n.ends_with([' ', '.']) && !n.starts_with(' ') && !n.chars().any(|c| c.is_control() || "<>:\"/\\|?*".contains(c))
}
pub(crate) fn at(dir: &str, n: &str) -> String { format!(r"{}\{n}", dir.trim_end_matches('\\')) }
pub(crate) fn hold<T>(t: Instant, f: impl Fn() -> Res<T>) -> Res<T> { loop { let r = f(); if matches!(r, Err(Why::Denied | Why::InUse)) && t.elapsed() < Duration::from_secs(1) { thread::sleep(Duration::from_millis(50)); continue; } return r; } }

/// Gives things from one folder a place in another, or a new name in the same one.
pub fn shift(from: &str, to: &str, v: &[(Item, String)]) -> Shifted {
    let mut out = Out::default(); let all = |w: Why| Shifted { done: vec![], failed: v.iter().map(|i| (i.0.name.clone(), w)).collect() };
    if from.get(..1).map(|c| c.to_uppercase()) != to.get(..1).map(|c| c.to_uppercase()) { return all(Why::OtherDrive); }
    let (src, dst) = match (exactly(from), exactly(to)) { (Ok(a), Ok(b)) => (a, b), (Err(w), _) | (_, Err(w)) => return all(w) };
    let t = std::cell::Cell::new(Instant::now()); let low = format!("{}\\", to.trim_end_matches('\\')).to_lowercase(); let same = v.len() > 1 && from.eq_ignore_ascii_case(to);
    let torn: std::collections::HashSet<&str> = if from.eq_ignore_ascii_case(to) { Default::default() } else { let dirs: Vec<&str> = v.iter().filter(|i| i.0.dir).map(|i| i.0.name.as_str()).collect(); let t = safe::torn(from, &dirs, Some(to)); dirs.into_iter().zip(t).filter(|x| x.1).map(|x| x.0).collect() };
    // With something open in the folder, Windows says "not allowed" before it says that the name is taken.
    let other = |new: &str, old: &str| !(from.eq_ignore_ascii_case(to) && new.to_lowercase() == old.to_lowercase()) && std::fs::symlink_metadata(safe::far(&at(to, new))).is_ok();
    let one = |i: &Item, new: &String| -> Res<()> {
        (|| {
            if !good(new) && *new != i.name { return Err(Why::Other(123)); }
            may(&at(from, &i.name))?; may(&at(to, new))?;
            if i.dir && low.starts_with(&format!("{}\\", at(from, &i.name)).to_lowercase()) { return Err(Why::Inside); }
            if torn.contains(i.name.as_str()) { return Err(Why::Cloud); }
            hold(t.get(), || { let h = child(&src, &i.name)?; if (safe::kind(&h)?.0 & safe::DIR != 0) != i.dir { return Err(Why::Changed); } put(&h, &dst, new).map_err(|w| if w == Why::Denied && i.dir && other(new, &i.name) { Why::Taken } else { w }) })
        })()
    };
    let mut note = |k: usize, r: Res<()>| match r { Ok(()) => out.done.push((k, v[k].1.clone())), Err(w) => out.failed.push((v[k].0.name.clone(), w)) }; let mut lost = vec![]; let mut o = Shifted::default();
    for ring in if same { turns(v) } else { (0..v.len()).map(|i| (vec![i], false)).collect() } {
        if !ring.1 { for k in ring.0 { let r = one(&v[k].0, &v[k].1); note(k, r); } continue; }
        // They change names in a circle. The first one steps aside for a moment. If one of them can't, all of them go back.
        let first = ring.0[0]; let mut done: Vec<(usize, Item, String)> = vec![]; let aside = Item { name: format!("{}.kaido-{}", v[first].0.name.chars().take(200).collect::<String>(), std::process::id()), ..v[first].0.clone() };
        let steps = std::iter::once((first, v[first].0.clone(), aside.name.clone())).chain(ring.0[1..].iter().map(|k| (*k, v[*k].0.clone(), v[*k].1.clone()))).chain(std::iter::once((first, aside.clone(), v[first].1.clone())));
        let mut bad = None; for (k, i, new) in steps { match one(&i, &new) { Ok(()) => done.push((k, i, new)), Err(w) => { bad = Some((k, w)); break; } } }
        if let Some((k, w)) = bad { /* The way back has a time of its own. One that can't go back is told by the name it has now. */ let mut stuck = std::collections::HashMap::new(); for (j, i, new) in done.into_iter().rev() { if stuck.contains_key(&j) { continue; } t.set(Instant::now()); if let Err(w) = one(&Item { name: new.clone(), ..i.clone() }, &i.name) { stuck.insert(j, (new, w)); } } for j in ring.0 { match stuck.remove(&j) { Some(x) => lost.push(x), None => note(j, Err(if j == k { w } else { Why::Stopped })) } } } else { for j in ring.0 { note(j, Ok(())); } }
    }
    let Out { mut done, failed } = out; done.sort_by_key(|d| d.0); o.done = done.into_iter().map(|(k, n)| (v[k].0.clone(), n)).collect(); o.failed = lost.into_iter().chain(failed).collect(); o
}
#[derive(Default)] struct Out { done: Vec<(usize, String)>, failed: Vec<(String, Why)> }
/// New names in one folder, in an order in which each one is free by the time it is needed. True: these go round in a circle.
fn turns(v: &[(Item, String)]) -> Vec<(Vec<usize>, bool)> {
    let whose: std::collections::HashMap<String, usize> = v.iter().enumerate().map(|(i, x)| (x.0.name.to_lowercase(), i)).collect(); let mut did = vec![false; v.len()]; let mut out = vec![];
    for i in 0..v.len() { if did[i] { continue; } let mut way = vec![i]; did[i] = true; let mut round = false;
        // Whoever has the name this one wants goes before it.
        loop { let k = *way.last().unwrap(); match whose.get(&v[k].1.to_lowercase()) { Some(j) if *j == k => break, Some(j) if *j == i => { round = true; break; } Some(j) if !did[*j] => { did[*j] = true; way.push(*j); } _ => break } }
        if round { let first = way.remove(0); way.reverse(); way.insert(0, first); } else { way.reverse(); } out.push((way, round)); }
    out
}
/// Makes a new folder, and says what it is called.
pub fn make(dir: &str) -> Res<String> {
    let h = exactly(dir)?;
    for i in 1..1000 { let n = if i == 1 { crate::words::tr("New folder").to_string() } else { fill!("New folder {i}", i = i) }; may(&at(dir, &n))?; match new_dir(&h, &n) { Ok(_) => return Ok(n), Err(Why::Taken) => {} Err(w) => return Err(w) } }
    Err(Why::Taken)
}
/// Takes a new folder away again. Only while it is empty.
pub fn unmake(dir: &str, n: &str) -> Res<()> { may(&at(dir, n))?; let h = exactly(dir)?; erase(&child_dir(&h, n)?) }

#[cfg(test)]
mod tests {
    use super::*; use crate::safe_test::ground; use std::fs;
    fn it(n: &str, dir: bool) -> Item { Item { name: n.into(), dir, size: 0 } }
    #[test]
    fn names_that_work() { for n in ["a", "写真 2026", ".git", "a.b.c", "comet", "COM", "com10", "nullify", "é"] { assert!(good(n), "{n}"); } for n in ["", " ", " a", "a ", "a.", "..", ".", "a/b", r"a\b", "a:b", "a*", "nul", "NUL.txt", "com1", "Lpt9.a", "a\n", "COM¹"] { assert!(!good(n), "{n}"); } assert!(!good(&"x".repeat(256))); }
    /// Names that move along, and names that go round in a circle. If one is stuck, its circle stays as it was.
    #[test]
    fn names_change_places() {
        let (_g, d) = ground("places"); let s = d.to_str().unwrap(); let put = |n: &str| fs::write(d.join(n), n).unwrap(); let is = |n: &str| fs::read_to_string(d.join(n)).unwrap_or_default(); let to = |v: &[(&str, &str)]| v.iter().map(|(a, b)| (it(a, false), b.to_string())).collect::<Vec<_>>();
        for n in ["1", "2", "3", "4", "a", "b", "c", "z"] { put(n); }
        let r = shift(s, s, &to(&[("1", "2"), ("2", "3"), ("3", "4"), ("4", "5")])); assert!(r.failed.is_empty(), "{r:?}"); assert_eq!((is("2"), is("3"), is("4"), is("5"), d.join("1").exists()), ("1".into(), "2".into(), "3".into(), "4".into(), false)); assert_eq!(r.done[0].0.name, "1");
        let v = to(&[("a", "b"), ("b", "c"), ("c", "a"), ("z", "Z")]); let r = shift(s, s, &v); assert_eq!((r.done.len(), r.failed.len()), (4, 0)); assert_eq!((is("b"), is("c"), is("a")), ("a".into(), "b".into(), "c".into())); assert_eq!(fs::read_dir(&d).unwrap().count(), 8);
        // Taken back the same way.
        let back: Vec<_> = r.done.iter().map(|(i, n)| (Item { name: n.clone(), ..i.clone() }, i.name.clone())).collect(); assert_eq!(shift(s, s, &back).done.len(), 4); assert_eq!((is("a"), is("b"), is("c")), ("a".into(), "b".into(), "c".into()));
        use std::os::windows::fs::OpenOptionsExt; let held = fs::OpenOptions::new().read(true).share_mode(0).open(d.join("c")).unwrap(); let r = shift(s, s, &to(&[("a", "b"), ("b", "c"), ("c", "a")])); assert_eq!((r.done.len(), r.failed.len()), (0, 3)); drop(held); assert_eq!((is("a"), is("b"), is("c")), ("a".into(), "b".into(), "c".into())); assert_eq!(fs::read_dir(&d).unwrap().count(), 8);
        // Nothing is replaced, and whoever waited for that name stays too.
        let r = shift(s, s, &to(&[("a", "b"), ("b", "Z")])); assert_eq!((r.done.len(), r.failed.len()), (0, 2)); assert_eq!((is("a"), is("b"), is("z")), ("a".into(), "b".into(), "z".into()));
    }
    /// A folder whose name is taken by another one: said as that, also when something in it is open.
    #[test]
    fn a_folder_where_one_is() {
        let (_g, d) = ground("taken"); let s = d.to_str().unwrap(); for p in ["a/In", "b/in", "a/Bare", "b/Bare"] { fs::create_dir_all(d.join(p)).unwrap(); } fs::write(d.join("a/In/x.txt"), "x").unwrap(); let go = |n: &str| { let t = Instant::now(); let r = shift(&format!(r"{s}\a"), &format!(r"{s}\b"), &[(it(n, true), n.into())]); println!("{n}: {:?} {:?}", r.failed, t.elapsed()); r.failed };
        assert_eq!(go("Bare")[0].1, Why::Taken); assert_eq!(go("In")[0].1, Why::Taken); let held = fs::File::open(d.join("a/In/x.txt")).unwrap(); assert_eq!(go("In")[0].1, Why::Taken); drop(held);
    }
    /// Nothing is ever replaced, nothing goes to the wrong place, and links are links.
    #[test]
    fn never_replaces_when_moving() {
        let (_g, d) = ground("moving"); let s = d.to_str().unwrap(); let (a, b) = (d.join("a"), d.join("b")); let (sa, sb) = (a.to_str().unwrap(), b.to_str().unwrap());
        fs::create_dir_all(a.join("in").join("deep")).unwrap(); fs::create_dir(&b).unwrap(); for (p, t) in [("a/one.txt", "one"), ("b/one.txt", "other"), ("a/two.txt", "two"), ("a/in/deep/x.txt", "x")] { fs::write(d.join(p), t).unwrap(); }
        let same = |v: &[Item]| v.iter().map(|i| (i.clone(), i.name.clone())).collect::<Vec<_>>();
        let r = shift(sa, sb, &same(&[it("one.txt", false), it("two.txt", false), it("in", true)])); assert_eq!((r.done.len(), r.failed), (2, vec![("one.txt".into(), Why::Taken)])); assert_eq!(fs::read_to_string(b.join("one.txt")).unwrap(), "other"); assert_eq!(fs::read_to_string(a.join("one.txt")).unwrap(), "one"); assert!(b.join("in/deep/x.txt").exists() && !a.join("in").exists());
        // Renaming: over another, only large and small letters, and names that lead elsewhere.
        assert_eq!(shift(sb, sb, &[(it("two.txt", false), "one.txt".into())]).failed[0].1, Why::Taken); assert_eq!(shift(sb, sb, &[(it("two.txt", false), "TWO.txt".into())]).done.len(), 1); assert!(fs::read_dir(&b).unwrap().any(|e| e.unwrap().file_name() == "TWO.txt"));
        for n in [r"..\out.txt", "in/x", "x:stream", "NUL", ".."] { assert_eq!(shift(sb, sb, &[(it("TWO.txt", false), n.into())]).failed[0].1, Why::Other(123)); } assert_eq!(fs::read_to_string(b.join("TWO.txt")).unwrap(), "two");
        // A folder into itself, something that is a different kind by now, another drive, something locked.
        let deep = b.join("in").join("deep"); assert_eq!(shift(sb, deep.to_str().unwrap(), &same(&[it("in", true)])).failed[0].1, Why::Inside); assert_eq!(shift(sb, b.join("in").to_str().unwrap(), &same(&[it("IN", true)])).failed[0].1, Why::Inside); assert_eq!(shift(sb, sa, &same(&[it("in", false)])).failed[0].1, Why::Changed); assert_eq!(shift(sb, r"D:\nowhere", &same(&[it("in", true)])).failed[0].1, Why::OtherDrive);
        let w = shift(sb, r"C:\Windows", &same(&[it("TWO.txt", false)])).failed[0].1; if sb.starts_with('C') { assert!(matches!(w, Why::Lock(_))); } else { assert_eq!(w, Why::OtherDrive); } assert!(matches!(shift(r"C:\", r"C:\", &[(it("Windows", true), "Windows 2".into())]).failed[0].1, Why::Lock(_)));
        // A link moves as a link. Through a link nothing is moved.
        let link = d.join("link"); assert!(std::process::Command::new("cmd").args(["/c", "mklink", "/J"]).arg(&link).arg(&a).output().unwrap().status.success());
        assert_eq!(shift(sb, link.to_str().unwrap(), &same(&[it("TWO.txt", false)])).failed[0].1, Why::Link); assert_eq!(shift(link.to_str().unwrap(), sb, &[(it("one.txt", false), "new.txt".into())]).failed[0].1, Why::Link);
        assert_eq!(shift(s, sb, &same(&[it("link", true)])).done.len(), 1); assert_eq!(fs::read_to_string(b.join("link").join("one.txt")).unwrap(), "one"); assert!(a.join("one.txt").exists());
        // New folders, and away again only while they are empty.
        assert_eq!((make(sa), make(sa)), (Ok("New folder".into()), Ok("New folder 2".into()))); fs::write(a.join("New folder").join("mine.txt"), "x").unwrap(); assert!(unmake(sa, "New folder").is_err()); assert!(a.join("New folder/mine.txt").exists()); assert_eq!(unmake(sa, "New folder 2"), Ok(())); assert!(unmake(sa, "one.txt").is_err() && a.join("one.txt").exists());
    }
}

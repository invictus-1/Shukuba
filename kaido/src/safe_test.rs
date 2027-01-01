//! The first tests of all: what must never happen. Only made-up folders, in a folder of our own.
use crate::{bin::*, safe::*};
use std::{fs, path::{Path, PathBuf}, process::Command, sync::Mutex};

/// One after the other: they share the bin.
static ONE: Mutex<()> = Mutex::new(());
pub fn ground(name: &str) -> (std::sync::MutexGuard<'static, ()>, PathBuf) {
    let g = ONE.lock().unwrap_or_else(|e| e.into_inner());
    assert!(std::env::var_os("KAIDO_HOME").is_some(), "tests need a KAIDO_HOME of their own");
    let _ = fs::create_dir_all(home());
    let d = home().parent().unwrap().join("ground").join(format!("{name} {}", now()));
    fs::create_dir_all(&d).unwrap();
    (g, PathBuf::from(fs::canonicalize(&d).unwrap().to_str().unwrap().trim_start_matches(r"\\?\")))
}
fn junction(at: &Path, to: &Path) { assert!(Command::new("cmd").args(["/c", "mklink", "/J"]).arg(at).arg(to).output().unwrap().status.success()); }
fn item(n: &str, dir: bool) -> Item { Item { name: n.into(), dir, size: 0 } }
fn s(p: &Path) -> &str { p.to_str().unwrap() }
fn find(id: &str) -> Batch { all().into_iter().find(|b| b.id == id).unwrap() }
fn for_good(id: &str) -> Tally { let b = find(id); give_up(&b).unwrap(); let t = Tally::default(); assert!(finish(&b.bin, &format!("{id}.going"), &t), "something stayed"); t }
fn n(a: &std::sync::atomic::AtomicU64) -> u64 { a.load(std::sync::atomic::Ordering::Relaxed) }
fn long(p: &Path) -> PathBuf { PathBuf::from(format!(r"\\?\{}", s(p))) }

#[test]
fn never_through_a_link() {
    let (_g, d) = ground("links");
    let (out, x) = (d.join("outside"), d.join("gone"));
    fs::create_dir_all(out.join("deep")).unwrap(); fs::create_dir_all(x.join("a")).unwrap();
    for f in ["one.txt", "deep/two.txt", "hard.txt"] { fs::write(out.join(f), "stays").unwrap(); }
    junction(&x.join("node_modules"), &out); junction(&x.join("a").join("to deep"), &out.join("deep")); junction(&x.join("a").join("loop"), &x);
    fs::hard_link(out.join("hard.txt"), x.join("second name.txt")).unwrap();
    fs::write(x.join("protected.txt"), "x").unwrap(); let mut p = fs::metadata(x.join("protected.txt")).unwrap().permissions(); p.set_readonly(true); fs::set_permissions(x.join("protected.txt"), p).unwrap();
    for f in ["dot.", "space ", "桜の庭.txt", "con"] { fs::write(long(&x).join(f), "x").unwrap(); }
    let mut deep = long(&x); for i in 0..9 { deep = deep.join(format!("{i} {}", "long ".repeat(9).trim())); fs::create_dir(&deep).unwrap(); } fs::write(deep.join("end.txt"), "x").unwrap();
    assert!(s(&deep).len() > 300);
    let r = away(s(&d), &[item("gone", true)], &Tally::default());
    assert_eq!((r.moved, r.failed.len()), (1, 0)); assert!(!x.exists());
    let t = for_good(&r.id);
    assert_eq!((n(&t.files), n(&t.links), n(&t.failed)), (7, 3, 0)); // Kaidō's own note isn't one of them
    for f in ["one.txt", "deep/two.txt", "hard.txt"] { assert_eq!(fs::read_to_string(out.join(f)).unwrap(), "stays"); }
    // Symbolic links, where Windows lets us make them (the throwaway Windows does).
    fs::create_dir(d.join("sym")).unwrap();
    if std::os::windows::fs::symlink_dir(&out, d.join("sym").join("folder")).is_ok() {
        std::os::windows::fs::symlink_file(out.join("one.txt"), d.join("sym").join("file.txt")).unwrap(); std::os::windows::fs::symlink_dir(&out, d.join("sym alone")).unwrap();
        let r = away(s(&d), &[item("sym", true), item("sym alone", true)], &Tally::default()); assert_eq!(r.moved, 2); let t = for_good(&r.id); assert_eq!((n(&t.links), n(&t.failed)), (3, 0)); println!("symbolic links tried");
    } else { println!("symbolic links NOT tried"); }
    // A link chosen by itself: only the link goes, and it comes back as a link.
    junction(&d.join("alone"), &out);
    let r = away(s(&d), &[item("alone", true)], &Tally::default()); assert_eq!(r.moved, 1); assert_eq!(back(&find(&r.id)).moved, 1); assert!(d.join("alone").join("one.txt").exists());
    let r = away(s(&d), &[item("alone", true)], &Tally::default()); for_good(&r.id);
    assert_eq!(fs::read_dir(&out).unwrap().count(), 3); assert_eq!(fs::read_to_string(out.join("one.txt")).unwrap(), "stays");
}

/// Somebody swaps folders for links, over and over, while everything is being deleted.
#[test]
fn never_through_a_link_put_there_meanwhile() {
    let (_g, d) = ground("race");
    let out = d.join("outside"); fs::create_dir(&out).unwrap(); for i in 0..200 { fs::write(out.join(format!("item {i}.uasset")), "stays").unwrap(); }
    let mut swapped = 0;
    for round in 0..6 {
        let x = d.join("gone"); for k in 0..40 { fs::create_dir_all(x.join(format!("f{k}")).join("in")).unwrap(); for i in 0..30 { fs::write(x.join(format!("f{k}")).join("in").join(format!("item {i}.uasset")), "x").unwrap(); } }
        let r = away(s(&d), &[item("gone", true)], &Tally::default()); assert_eq!(r.moved, 1);
        let b = find(&r.id); give_up(&b).unwrap(); let name = format!("{}.going", b.id);
        let place = PathBuf::from(&b.bin).join(&name).join("0"); let over = std::sync::atomic::AtomicBool::new(false);
        swapped += std::thread::scope(|sc| {
            let h = sc.spawn(|| { let mut c = 0; let mut k = round; while !over.load(std::sync::atomic::Ordering::Relaxed) { k = (k + 7) % 40; let f = place.join(format!("f{k}")).join("in"); if fs::rename(&f, d.join(format!("taken {round} {k} {c}"))).is_ok() && Command::new("cmd").args(["/c", "mklink", "/J"]).arg(&f).arg(&out).output().is_ok_and(|o| o.status.success()) { c += 1; } if c > 25 { break; } } c });
            std::thread::sleep(std::time::Duration::from_millis(40));
            for _ in 0..5 { let t = Tally::default(); if finish(&b.bin, &name, &t) { break; } }
            over.store(true, std::sync::atomic::Ordering::Relaxed); h.join().unwrap()
        });
        for _ in 0..3 { if finish(&b.bin, &name, &Tally::default()) { break; } }
        assert_eq!(fs::read_dir(&out).unwrap().count(), 200);
    }
    println!("{swapped} folders swapped for links meanwhile"); assert!(swapped > 0);
}

#[test]
fn never_the_wrong_folder() {
    let (_g, d) = ground("wrong");
    let sys = std::env::var("SystemRoot").unwrap(); let me = std::env::var("USERPROFILE").unwrap();
    for p in [r"C:\", "C:", r"D:\", r"C:\Windows", r"C:\Users", r"C:\ProgramData", r"C:\pagefile.sys", r"C:\$WinREAgent", r"C:\Recovery", r"C:\WindowsApps", r"C:\bootmgr", r"C:\EFI", r"D:\System Volume Information", r"D:\$RECYCLE.BIN", r"\\server\share\x", r"\\?\C:\a\b", r"relative\x", "", &sys, &format!(r"{sys}\System32"), r"C:\Program Files\X", r"C:\ProgramData\X", &me, &format!(r"{me}\Desktop"), &format!(r"{me}\Documents"), &format!(r"{me}\AppData"), &format!(r"{me}\AppData\Local"), s(home()), &format!(r"{}\Bin\x", s(home())), r"D:\.kaido\x", std::env::current_exe().unwrap().parent().unwrap().to_str().unwrap()] { assert!(may(p).is_err(), "{p}"); }
    // The one it's for, and things with nearly the same name.
    for p in [&format!(r"{me}\Desktop\生活 Suite") as &str, /* directly on a drive, a stick to install Windows from among them */ r"C:\Something", r"D:\Something", r"D:\recovery notes.txt", r"D:\boot", r"D:\efi", r"D:\生活 Suite 2\x", /* the suite is asked about, not locked */ r"D:\生活 Suite", r"f:\生活 suite\Zakki", r"D:\Other\生活 Suite", &format!(r"{me}\Desktop\x")] { assert_eq!(may(p), Ok(()), "{p}"); }
    for (p, is) in [(r"D:\生活 Suite", true), (r"f:\生活 suite\\", true), (r"D:\生活 Suite\Zakki", false), (r"D:\生活 Suite 2", false), (r"D:\x\生活 Suite", false), ("生", false), ("", false)] { assert_eq!(suite(p), is, "{p}"); }
    assert!(ours(r"G:\", ".kaido") && ours("G:", ".kaido") && !ours(r"G:\x", ".kaido") && !ours(r"G:\", ".kaido 2") && may(r"G:\.kaido").is_err());
    // A path through a link, a link as the folder, a file as the folder, one that isn't there.
    fs::create_dir_all(d.join("real").join("x")).unwrap(); junction(&d.join("way"), &d.join("real"));
    let r = away(s(&d.join("way")), &[item("x", true)], &Tally::default()); assert_eq!(r.failed[0].1, Why::Link);
    fs::create_dir(d.join("real").join("x").join("y")).unwrap(); let r = away(&format!(r"{}\way\x", s(&d)), &[item("y", true)], &Tally::default()); assert_eq!(r.failed[0].1, Why::Elsewhere);
    assert_eq!(away(&format!(r"{}\none", s(&d)), &[item("y", true)], &Tally::default()).failed[0].1, Why::NotThere);
    // Names that lead somewhere, and something else of the same name.
    for name in ["..", ".", r"x\y", "x/y", "", "a\nb"] { let r = away(s(&d.join("real")), &[item(name, true)], &Tally::default()); assert_eq!((r.moved, r.failed.len()), (0, 1), "{name:?}"); }
    assert_eq!(away(s(&d.join("real")), &[item("x", false)], &Tally::default()).failed[0].1, Why::Changed);
    assert!(d.join("real").join("x").join("y").exists());
    // Only what lies in the bin under a name of ours is ever deleted for good.
    assert!(!finish(s(&d), "real", &Tally::default())); assert!(!finish(s(&d), "real.going", &Tally::default())); assert!(d.join("real").exists());
}

/// A virus scanner took something out of the bin. What is left comes back, and what is missing is said by its name.
#[test]
fn missing_in_the_bin() {
    let (_g, d) = ground("missing"); for n in ["a", "b"] { fs::write(d.join(n), n).unwrap(); } let v = [item("a", false), item("b", false)];
    let r = away(s(&d), &v, &Tally::default()); assert_eq!(r.moved, 2); let b = find(&r.id); fs::remove_file(PathBuf::from(&b.bin).join(&b.id).join("1")).unwrap();
    let q = back(&b); assert_eq!((q.moved, q.failed.len(), q.lost), (1, 0, vec!["b".to_string()])); assert!(d.join("a").exists() && matches!(find(&r.id).state, State::Back(_)));
    let r = away(s(&d), &v[..1], &Tally::default()); let b = find(&r.id); fs::remove_file(PathBuf::from(&b.bin).join(&b.id).join("0")).unwrap(); let q = back(&b); assert_eq!((q.moved, q.failed.len(), q.lost), (0, 0, vec!["a".to_string()]));
    // One that is back already isn't missing.
    fs::write(d.join("a"), "a").unwrap(); let r = away(s(&d), &v[..1], &Tally::default()); let b = find(&r.id); assert_eq!(back(&b).moved, 1); fs::create_dir_all(PathBuf::from(&b.bin).join(&b.id)).unwrap(); assert!(back(&b).lost.is_empty());
}
/// How a folder on another PC is written, and with the sign for long paths.
#[test]
fn a_folder_on_another_pc() {
    for (p, f) in [(r"C:\a", r"\\?\C:\a"), (r"\\harbour\boats\a", r"\\?\UNC\harbour\boats\a")] { assert_eq!(far(p), f); assert_eq!(far(f), f); assert_eq!(plain(f), p); assert_eq!(plain(p), p); }
    use crate::app::parent; assert_eq!(parent(r"\\harbour\boats\a\b").as_deref(), Some(r"\\harbour\boats\a")); assert_eq!(parent(r"\\harbour\boats\a").as_deref(), Some(r"\\harbour\boats")); assert_eq!(parent(r"\\harbour\boats"), None); assert_eq!(parent(r"C:\a").as_deref(), Some("C:\\")); assert_eq!(parent("C:\\"), None);
    assert!(may(r"\\harbour\boats\a\b").is_err());
}
/// A drive without a bin: what is deleted there is gone at once, also what is marked read-only, and only what was meant. Elsewhere it never works.
#[test]
fn gone_where_no_bin_is() {
    let (_g, d) = ground("bare"); let t = Tally::default(); fs::write(d.join("x"), "x").unwrap(); let here = known_here(&d); assert!(!here.bare); for (c, w) in [(here, Why::NoBin), (Card { bare: true, ..here }, Why::Changed)] { let r = burn(s(&d), &[item("x", false)], c, &t); assert_eq!((r.moved, r.failed[0].1), (0, w)); } assert!(d.join("x").exists());
    let d = d.join("stick (no bin)"); burnt(&d); let c = known_here(&d); assert!(c.bare && same(s(&d), c));
    // Another stick is in by now, with a folder of the same name.
    fs::write(d.join("z"), "x").unwrap(); let other = Card { number: c.number ^ 1, ..c }; assert!(!same(s(&d), other)); assert_eq!(burn(s(&d), &[item("z", false)], other, &t).failed[0].1, Why::Changed); assert!(d.join("z").exists());
    // Held by another program: that one stays, and it is said.
    use std::os::windows::fs::OpenOptionsExt; fs::create_dir_all(d.join("held")).unwrap(); fs::write(d.join("held").join("a"), "x").unwrap(); fs::write(d.join("held").join("b"), "x").unwrap(); let f = fs::OpenOptions::new().read(true).share_mode(1).open(d.join("held").join("a")).unwrap();
    let r = burn(s(&d), &[item("z", false), item("held", true)], c, &t); assert_eq!((r.moved, r.failed[0].1), (1, Why::Part)); assert_eq!(all().into_iter().find(|b| b.items.iter().any(|i| i.name == "z")).unwrap().sum, Some((1, 0)), "what stayed in part isn't counted"); assert!(d.join("held").join("a").exists() && !d.join("held").join("b").exists()); drop(f); assert_eq!(burn(s(&d), &[item("held", true)], c, &t).moved, 1);
    let stop = Tally::default(); stop.stop.store(true, std::sync::atomic::Ordering::Relaxed); fs::write(d.join("y"), "y").unwrap(); assert_eq!(burn(s(&d), &[item("y", false)], c, &stop).failed[0].1, Why::Stopped); assert!(d.join("y").exists());
}
fn known_here(d: &Path) -> Card { crate::list::read_on(s(d)).unwrap().1.unwrap() }
/// Made-up things in `d`, deleted where no bin is.
fn burnt(d: &Path) {
    fs::create_dir_all(d.join("kaido test a").join("b")).unwrap(); for i in 0..70 { fs::write(d.join("kaido test a").join(format!("{i}.png")), "12345").unwrap(); fs::write(d.join("kaido test a").join("b").join(format!("{i} 桜")), "x").unwrap(); } fs::write(d.join("kaido test c.txt"), "words").unwrap(); fs::write(d.join("kaido test stays"), "words").unwrap();
    for p in [d.join("kaido test c.txt"), d.join("kaido test a").join("3.png")] { let mut m = fs::metadata(&p).unwrap().permissions(); m.set_readonly(true); fs::set_permissions(&p, m).unwrap(); }
    let t = Tally::default(); let r = burn(s(d), &[item("kaido test a", true), Item { name: "kaido test c.txt".into(), dir: false, size: 5 }, item("not there", false), item("kaido test stays", true)], known_here(d), &t);
    assert_eq!(r.moved, 2, "{:?}", r.failed); assert!(!d.join("kaido test a").exists() && !d.join("kaido test c.txt").exists() && d.join("kaido test stays").exists()); assert_eq!(r.failed.len(), 2, "one isn't there, the other is no folder");
    let b = all().into_iter().find(|b| b.from == s(d)).unwrap(); assert!(matches!(b.state, State::Gone(_)) && b.items.len() == 2 && b.sum == Some((141, 5 * 70 + 70 + 5)), "{:?}", b.sum); assert_eq!(burn(s(d), &[item("kaido test stays", false)], known_here(d), &t).moved, 1);
}
/// By hand, on a real stick: KAIDO_ROOT is its drive, like G:\. Everything in it is made up and lies directly on the drive; whatever else is there stays as it is.
#[test] #[ignore]
fn directly_on_a_drive() {
    let (_g, _d) = ground("root"); let root = PathBuf::from(std::env::var("KAIDO_ROOT").unwrap()); let p = s(&root); let there = || { let mut v: Vec<_> = fs::read_dir(&root).unwrap().flatten().map(|e| e.file_name()).filter(|n| !n.to_string_lossy().starts_with(".kaido")).collect(); v.sort(); v }; let before = there(); assert!(p.len() == 3 && !before.iter().any(|n| n.to_string_lossy().starts_with("kaido test")));
    let n = crate::shift::make(p).unwrap(); let r = crate::shift::shift(p, p, &[(item(&n, true), "kaido test n".into())]); assert!(r.failed.is_empty(), "{:?}", r.failed); crate::shift::unmake(p, "kaido test n").unwrap(); println!("ok   a new folder, a new name, and gone again");
    for n in ["System Volume Information", "$RECYCLE.BIN"] { assert!(may(&root.join(n).to_string_lossy()).is_err()); }
    if known_here(&root).bare { let t = std::time::Instant::now(); burnt(&root); println!("ok   no bin here, gone for good: {} ms", t.elapsed().as_millis()); }
    else {
        let big = root.join("kaido test a"); fs::create_dir_all(big.join("b")).unwrap(); for i in 0..200 { fs::write(big.join("b").join(format!("{i} 桜.png")), vec![7; 4000]).unwrap(); } fs::write(root.join("kaido test c.txt"), "words").unwrap();
        let t = std::time::Instant::now(); let r = away(p, &[item("kaido test a", true), item("kaido test c.txt", false)], &Tally::default()); let ms = t.elapsed().as_millis(); assert_eq!((r.moved, r.failed.len()), (2, 0), "{:?}", r.failed); assert!(!big.exists()); let b = find(&r.id); assert_eq!(b.from, p); println!("ok   into the stick's bin: {ms} ms");
        let q = back(&b); assert_eq!((q.moved, q.failed.len()), (2, 0), "{:?}", q.failed); assert!(fs::read(big.join("b").join("199 桜.png")).unwrap() == vec![7; 4000] && fs::read_to_string(root.join("kaido test c.txt")).unwrap() == "words"); println!("ok   and back again");
        let r = away(p, &[item("kaido test a", true), item("kaido test c.txt", false)], &Tally::default()); let t = std::time::Instant::now(); for_good(&r.id); println!("ok   and for good: {} ms", t.elapsed().as_millis());
        let own = top(p.chars().next().unwrap()); for d in fs::read_dir(&own).unwrap().flatten() { fs::remove_dir(d.path()).unwrap(); } fs::remove_dir(own).unwrap();
    }
    assert_eq!(there(), before); println!("ok   all that was there before is there, and nothing else");
}
/// In the throwaway Windows only (far-test.ps1): a stick with exFAT, full to the brim, and a folder on another PC.
#[test] #[ignore]
fn on_a_stick_and_far_away() {
    let share = std::env::var("KAIDO_SHARE").unwrap(); let mapped = std::env::var("KAIDO_MAPPED").unwrap(); use crate::shift::{make, shift, unmake};
    for stick in std::env::var("KAIDO_STICK").unwrap().split('|').map(PathBuf::from) {
        let p = s(&stick); let n = make(p).unwrap(); assert!(stick.join(&n).is_dir()); unmake(p, &n).unwrap(); assert!(!stick.join(&n).exists()); let h = exactly(p).unwrap();
        fs::write(stick.join("x"), "x").unwrap(); erase(&child(&h, "x").unwrap()).unwrap(); assert!(!stick.join("x").exists()); println!("ok   {p}: a new folder goes again");
        let d = stick.join(make(p).unwrap()); fs::write(stick.join("a"), "words").unwrap(); let r = shift(p, p, &[(item("a", false), "b".into())]); assert!(r.failed.is_empty() && stick.join("b").exists(), "{:?}", r.failed); let r = shift(p, s(&d), &[(item("b", false), "c".into())]); assert!(r.failed.is_empty() && fs::read(d.join("c")).unwrap() == b"words", "{:?}", r.failed);
        let t = Tally::default(); { let h = look(p).unwrap(); let o = crate::room::Once::on(&h); count(h, &t, &o); } assert_eq!((t.files.load(std::sync::atomic::Ordering::Relaxed), t.bytes.load(std::sync::atomic::Ordering::Relaxed)), (1, 5)); println!("ok   {p}: a new name, another folder, and how much is in it");
        let r = away(s(&d), &[item("c", false)], &Tally::default()); assert_eq!((r.moved, r.failed[0].1), (0, Why::NoBin)); assert!(d.join("c").exists()); println!("ok   {p}: it has no bin, says so, and the file stays"); fs::remove_dir_all(&d).unwrap();
        let b = |n: usize| crate::kin::Blank { end: "kai".into(), words: "Harbour".into(), from: crate::kin::From::Bytes(vec![7; n]) }; let n = crate::kin::make(p, &b(9)).unwrap(); assert_eq!(fs::read(stick.join(&n)).unwrap(), [7; 9]); fs::remove_file(stick.join(n)).unwrap();
        let e = crate::kin::make(p, &b(64 << 20)); assert_eq!(e, Err(Why::of(112))); assert_eq!(fs::read_dir(&stick).unwrap().count(), 0); println!("ok   {p}: full, and no half file stays");
    }
    for p in [&share, &mapped] { let r = real(&follow(p).unwrap()).unwrap(); println!("     {p} is really {r}"); assert!(r.starts_with(r"\\") && !r.starts_with(r"\\?") && fs::read_dir(&r).unwrap().count() > 0); let (at, rows, _) = crate::list::read(p).unwrap(); assert!(at == r && !rows.is_empty()); assert!(facts(&format!(r"{r}\{}", rows[0].name)).is_some()); }
    assert!(exactly(&share).is_ok()); println!("ok   a folder on another PC, by its name and by its letter");
}
/// Tests empty every bin they find. So they may find none but their own, on any drive, whatever lies there.
#[test]
fn never_a_real_bin() {
    let (_g, _d) = ground("own bins"); let own = s(home()).to_lowercase(); let mine = format!(".kaido test {}", std::process::id());
    for d in 'A'..='Z' { if let Ok((p, _)) = open_bin(d, false) { assert!(p.to_lowercase().starts_with(&own) || p.contains(&mine), "{p}"); } }
    assert!(all().is_empty() && waiting().is_empty()); assert!(!top('D').ends_with(r"\.kaido"));
}
#[test]
fn back_again() {
    let (_g, d) = ground("back");
    fs::create_dir_all(d.join("a").join("b")).unwrap(); fs::write(d.join("a").join("b").join("桜.txt"), "words").unwrap(); let before = fs::metadata(d.join("a").join("b").join("桜.txt")).unwrap().modified().unwrap();
    for i in 0..300 { fs::write(d.join(format!("f {i}.png")), "x").unwrap(); }
    let r = away(s(&d), &[item("a", true)], &Tally::default()); let b = find(&r.id); assert_eq!(b.from, s(&d));
    assert_eq!(measure(&b, &Tally::default()), Some((1, 5))); assert_eq!(find(&r.id).sum, Some((1, 5)));
    // Something new is in its place: it stays in the bin, and nothing is overwritten.
    fs::write(d.join("a"), "new").unwrap(); let q = back(&b); assert_eq!((q.moved, q.failed[0].1), (0, Why::Taken)); assert_eq!(fs::read_to_string(d.join("a")).unwrap(), "new");
    fs::remove_file(d.join("a")).unwrap(); let q = back(&b); assert_eq!((q.moved, q.failed.len()), (1, 0));
    assert_eq!(fs::metadata(d.join("a").join("b").join("桜.txt")).unwrap().modified().unwrap(), before); assert!(matches!(find(&r.id).state, State::Back(_)));
    // Many files, one missing.
    let mut v: Vec<Item> = (0..300).map(|i| item(&format!("f {i}.png"), false)).collect(); v.push(item("not there.png", false));
    let r = away(s(&d), &v, &Tally::default()); assert_eq!((r.moved, r.failed.len()), (300, 1)); assert_eq!(fs::read_dir(&d).unwrap().count(), 1);
    let q = back(&find(&r.id)); assert_eq!((q.moved, q.failed.len(), q.lost), (300, 0, vec!["not there.png".to_string()])); assert_eq!(fs::read_dir(&d).unwrap().count(), 301);
    // Stopped before it began: everything stays, and the bin has no empty rest.
    let t = Tally::default(); t.stop.store(true, std::sync::atomic::Ordering::Relaxed); let r = away(s(&d), &v, &t); assert_eq!(r.moved, 0); assert_eq!(fs::read_dir(&d).unwrap().count(), 301);
    // Something in it is open: Windows refuses, and nothing changes.
    let f = fs::File::open(d.join("a").join("b").join("桜.txt")).unwrap(); let r = away(s(&d), &[item("a", true)], &Tally::default()); assert_eq!((r.moved, r.failed[0].1), (0, Why::Denied)); drop(f);
    // Interrupted while deleting for good: the rest goes the next time.
    let r = away(s(&d), &v, &Tally::default()); let b = find(&r.id); give_up(&b).unwrap(); assert!(back(&b).moved == 0); let t = Tally::default(); t.stop.store(true, std::sync::atomic::Ordering::Relaxed); assert!(!finish(&b.bin, &format!("{}.going", b.id), &t));
    assert!(matches!(find(&r.id).state, State::Going)); let w = waiting(); assert_eq!(w.len(), 1); assert!(finish(&w[0].0, &w[0].1, &Tally::default())); assert!(matches!(find(&r.id).state, State::Gone(_))); assert!(waiting().is_empty());
    // The folder it was in has gone meanwhile: that comes back too, with what is above it. Never over a file of that name.
    let deep = d.join("gone").join("deep"); fs::create_dir_all(&deep).unwrap(); fs::write(deep.join("kept.txt"), "kept").unwrap(); let r = away(s(&deep), &[item("kept.txt", false)], &Tally::default()); fs::remove_dir_all(d.join("gone")).unwrap();
    fs::write(d.join("gone"), "a file").unwrap(); let q = back(&find(&r.id)); assert_eq!((q.moved, q.failed.len(), q.made), (0, 1, false)); assert_eq!(fs::read_to_string(d.join("gone")).unwrap(), "a file"); fs::remove_file(d.join("gone")).unwrap();
    // The drive had another letter when it was deleted.
    let note = PathBuf::from(&find(&r.id).bin).join(&r.id).join("note.txt"); let t = fs::read_to_string(&note).unwrap(); let other = t.replace(&format!("from={}", &s(&d)[..2]), "from=Q:"); assert_ne!(t, other); fs::write(&note, other).unwrap(); assert_eq!(find(&r.id).from, s(&deep));
    let q = back(&find(&r.id)); assert_eq!((q.moved, q.failed.len(), q.made), (1, 0, true)); assert_eq!(fs::read_to_string(deep.join("kept.txt")).unwrap(), "kept"); assert!(matches!(find(&r.id).state, State::Back(_)));
}

/// What is damaged is said to be damaged: never empty, never gone, never something Windows doesn't allow.
#[test]
fn damaged_is_neither_empty_nor_gone() {
    use std::sync::atomic::Ordering::Relaxed; for c in [23, 1117, 1392, 1393] { assert!(Why::of(c).torn() && Why::of(c).code() == c); } for c in [2, 3, 5, 21, 32, 145] { assert!(!Why::of(c).torn()); }
    let (_g, d) = ground("torn"); for f in ["whole", "all (torn)", "part (half torn)"] { fs::create_dir(d.join(f)).unwrap(); for i in 0..1500 { fs::write(d.join(f).join(format!("a fairly long name, so that one look isn't enough {i}.txt")), "x").unwrap(); } }
    let l = |f: &str| crate::list::read(s(&d.join(f))); assert_eq!(l("all (torn)").err(), Some(Why::Torn(1392))); let (_, v, t) = l("part (half torn)").unwrap(); assert!(!v.is_empty() && v.len() < 1500 && t == Some(Why::Torn(1392))); let (_, v, t) = l("whole").unwrap(); assert!(v.len() == 1500 && t.is_none());
    fs::create_dir(d.join("empty (half torn)")).unwrap(); // Empty, and the end can't be read: that is an error, too.
    let x = l("empty (half torn)"); assert!(x.is_err() || x.unwrap().1.is_empty());
    let v = crate::space::Live::default(); crate::space::run(&[s(&d).into()], true, &v); assert_eq!((n(&v.torn), n(&v.shut)), (3, 0)); assert!(n(&v.files) >= 1500 && n(&v.files) < 3000);
    let w = crate::deep::Deep::start(s(&d), "fairly", std::sync::Arc::new(|| {})); while !w.done() && w.torn() < 3 { std::thread::sleep(std::time::Duration::from_millis(5)); } assert_eq!(w.torn(), 3);
    // It goes into the bin as one thing, and comes back.
    let r = away(s(&d), &[item("all (torn)", true)], &Tally::default()); assert_eq!(r.moved, 1); assert_eq!(back(&find(&r.id)).moved, 1); assert!(d.join("all (torn)").is_dir());
    // In the bin a note that can't be read is counted, and the others are still there.
    all(); assert_eq!(TORN.load(Relaxed), 0); let r = away(s(&d), &[item("whole", true)], &Tally::default()); let b = find(&r.id); let mark = Path::new(&b.bin).join(&b.id).join("torn"); fs::write(&mark, "").unwrap();
    assert!(!all().iter().any(|x| x.id == b.id)); assert_eq!(TORN.load(Relaxed), 1); fs::remove_file(&mark).unwrap(); assert_eq!(back(&find(&r.id)).moved, 1); assert_eq!(TORN.load(Relaxed), 0);
}

/// The large files go first, and by then nothing else has gone. Links are left to the rest.
#[test]
fn large_ones_first() {
    let (_g, d) = ground("large"); let out = d.join("outside"); fs::create_dir(&out).unwrap(); fs::write(out.join("big.bin"), vec![1u8; 3 << 20]).unwrap(); let x = d.join("gone");
    for i in 0..20 { let p = x.join(format!("f{i}")).join("in"); fs::create_dir_all(&p).unwrap(); fs::write(p.join("big.bin"), vec![1u8; (1 << 20) + i * 1000]).unwrap(); for k in 0..20 { fs::write(p.join(format!("s{k}")), "x").unwrap(); } } junction(&x.join("way"), &out);
    let r = away(s(&d), &[item("gone", true)], &Tally::default()); assert_eq!(r.moved, 1); let t = for_good(&r.id); assert_eq!((n(&t.files), n(&t.links), n(&t.failed)), (20 * 21, 1, 0)); assert_eq!(fs::metadata(out.join("big.bin")).unwrap().len(), 3 << 20);
}

/// Things that lie only in a cloud go into the bin and come back. By hand, with the made-up cloud of `cloud-test.ps1`.
#[test]
#[ignore]
fn from_a_cloud() {
    let d = PathBuf::from(std::env::var("KAIDO_CLOUD").unwrap()); let _g = ground("Cloud"); use std::os::windows::fs::MetadataExt; let look = |p: &Path| fs::symlink_metadata(p).map_or_else(|e| format!("{e}"), |m| format!("{} bytes, attributes {:x}", m.len(), m.file_attributes()));
    assert!(crate::safe::cloud(s(&d)).is_some() && crate::safe::cloud(s(d.parent().unwrap())).is_none()); let out = d.parent().unwrap().join("outside"); fs::create_dir_all(&out).unwrap(); let r = crate::shift::shift(s(&d), s(&out), &[(item("folder", true), "folder".into())]); assert!(r.failed.len() == 1 && r.failed[0].1 == Why::Cloud && d.join("folder").exists(), "{r:?}"); let r = crate::shift::shift(s(&d), s(&d), &[(item("folder", true), "called anew".into())]); assert!(r.failed.is_empty(), "{r:?}"); fs::rename(d.join("called anew"), d.join("folder")).unwrap(); let r = away(s(&d), &[item("folder", true)], &Tally::default()); assert!(r.moved == 0 && r.failed[0].1 == Why::Cloud);
    for (n, dir) in [("near.txt", false), ("folder", true)] { if dir { let _ = fs::read_to_string(d.join(n).join("inside.txt")); }
        let inner = |p: PathBuf| if dir { p.join("inside.txt") } else { p }; let there = inner(d.join(n)); println!("{n}: {}", look(&there)); let t = std::time::Instant::now(); let r = away(s(&d), &[item(n, dir)], &Tally::default()); println!("  away: {} moved, {:?}, {:?}; still there: {}", r.moved, r.failed, t.elapsed(), there.exists()); if r.moved == 0 { continue; }
        let b = find(&r.id); let kept = inner(PathBuf::from(&b.bin).join(&b.id).join("0")); println!("  in the bin: {}", look(&kept)); println!("  read there: {:?}", fs::read_to_string(&kept).map(|s| s.len())); let q = back(&b); println!("  back: {} moved, {:?}; {}; read: {:?}", q.moved, q.failed, look(&there), fs::read_to_string(&there).map(|s| s.len()));
    }
}

//! Copying and moving with made-up files. "Another drive" is played on one drive here: the order itself says that it is a move by copying. With a real second drive: `courier-test.ps1`.
use crate::{app::*, bin::*, courier::{all_ours, mark, Busy, Done, Order}, safe_test::ground};
use std::{fs, os::windows::fs::OpenOptionsExt, path::Path, sync::{atomic::Ordering::*, Arc}, time::{Duration, Instant}};

fn rest(a: &App) -> bool { a.work.courier.busy() || a.work.busy() || a.pics.busy() || a.waits.is_some() }
fn until(a: &mut App, what: impl Fn(&App) -> bool) { let t = Instant::now(); while !what(a) { a.news(); a.alive(); assert!(t.elapsed() < Duration::from_secs(20), "it never came: {:?}", a.said.as_ref().map(|s| &s.0)); std::thread::sleep(Duration::from_millis(2)); } }
/// Many looks one after the other with nothing going on. Time alone says nothing: on a busy PC a single look can take that long.
fn calm(a: &mut App) { let t = Instant::now(); let (mut quiet, mut looks) = (Instant::now(), 0); while looks < 40 || quiet.elapsed() < Duration::from_millis(250) { let s = Instant::now(); let n = a.news(); a.alive(); if s.elapsed() > Duration::from_millis(100) { println!("a slow step: {:?}", s.elapsed()); } looks += 1; if n || rest(a) { quiet = Instant::now(); looks = 0; } assert!(t.elapsed() < Duration::from_secs(20), "never came to rest"); std::thread::sleep(Duration::from_millis(2)); } }
fn shot(a: &mut App, d: &Path, n: &str) { a.draw(1180, 760); a.cv.png(&d.join(format!("{n}.png"))); }
#[track_caller]
fn pick(a: &mut App, n: &str) { let i = a.shown.iter().position(|i| a.rows[*i as usize].name == n).unwrap_or_else(|| panic!("no row {n} in {}: {:?}, {}", a.path, a.rows.iter().map(|r| &r.name).collect::<Vec<_>>(), said(a))); a.act(Act::Row(i), Mods::default()); }
fn said(a: &App) -> String { a.said.as_ref().map_or(String::new(), |s| s.0.clone()) }
/// A scanner may hold a new file for a moment. One that isn't there is no question of time.
fn patient(p: impl AsRef<Path>) -> String { let t = Instant::now(); loop { match fs::read_to_string(&p) { Ok(s) => return s, Err(e) if e.kind() == std::io::ErrorKind::NotFound || t.elapsed() > Duration::from_secs(3) => return format!("{e}"), Err(_) => std::thread::sleep(Duration::from_millis(20)) } } }
fn text(p: impl AsRef<Path>) -> String { fs::read_to_string(p).unwrap_or_default() }
fn open(d: &Path) -> App { let mut a = App::new(Arc::new(|| {}), 1.0); a.places = vec![]; a.go(d.to_str().unwrap()); calm(&mut a); a }
fn order(from: &Path, names: &[&str], to: &Path) -> Order { Order { groups: vec![(from.to_str().unwrap().into(), names.iter().map(|n| Item { name: n.to_string(), dir: from.join(n).is_dir(), size: 0 }).collect())], to: to.to_str().unwrap().into(), gone: true } }
fn undo(a: &mut App) { a.act(Act::Undo, Mods::default()); calm(a); }
const CTRL: Mods = Mods { ctrl: true, shift: false, alt: false };

/// Every file and folder below, with what is in it.
fn tree(d: &Path) -> Vec<String> { let mut v = vec![]; let mut todo = vec![d.to_path_buf()]; while let Some(p) = todo.pop() { for e in fs::read_dir(p).unwrap().flatten() { let p = e.path(); let n = p.strip_prefix(d).unwrap().to_string_lossy().replace('\\', "/"); if p.is_dir() { v.push(format!("{n}/")); todo.push(p); } else { v.push(format!("{n}={}", patient(&p))); } } } v.sort(); v }

/// Two folders of one name on one drive become one. Nothing is replaced, and one Ctrl + Z takes all of it back.
#[test]
fn folders_become_one() {
    crate::theme::load(); let (_g, d) = ground("Quay"); let out = d.parent().unwrap().parent().unwrap().join("shots"); fs::create_dir_all(&out).unwrap(); let no = Mods::default();
    let make = |v: &[(&str, &str)]| for (p, t) in v { let p = d.join(p); fs::create_dir_all(p.parent().unwrap()).unwrap(); fs::write(p, t).unwrap(); };
    // Written differently, with folders in it that are there, that aren't, and an empty one. Windows' own file for a folder asks nobody.
    make(&[("Phone/Images/a.png", "a"), ("Phone/Images/Trip/b.png", "b"), ("Phone/Images/New/c.png", "c"), ("Phone/Images/desktop.ini", "x"), ("Phone/note.txt", "note"), ("images/z.png", "z"), ("images/trip/y.png", "y"), ("images/desktop.ini", "mine")]); fs::create_dir(d.join("Phone/Images/Empty")).unwrap(); let before = tree(&d);
    let mut a = open(&d.join("Phone")); let to = |a: &mut App, p: &Path| { a.go(p.to_str().unwrap()); calm(a); }; pick(&mut a, "Images"); let i = a.shown.iter().position(|i| a.rows[*i as usize].name == "note.txt").unwrap(); a.act(Act::Row(i), CTRL); a.key(Key::Letter('X'), CTRL); to(&mut a, &d); a.act(Act::Paste, no); calm(&mut a);
    assert!(a.question.is_none() && said(&a) == "Moved “Images” and 1 more. Folders with the same name were put together." && a.name_here() == "images", "{}", said(&a)); shot(&mut a, &out, "44 put together"); assert_eq!(tree(&d), ["Phone/", "images/", "images/Empty/", "images/New/", "images/New/c.png=c", "images/a.png=a", "images/desktop (2).ini=x", "images/desktop.ini=mine", "images/trip/", "images/trip/b.png=b", "images/trip/y.png=y", "images/z.png=z", "note.txt=note"]);
    assert_eq!(a.undo_words().unwrap(), "Undo moving"); undo(&mut a); assert_eq!(tree(&d), before, "{}", said(&a)); assert!(said(&a).starts_with("Taken back"), "{}", said(&a)); assert_eq!(a.undo_words(), None);
    // Files of the same name: asked once. Cancel, leave out, keep both.
    make(&[("images/trip/b.png", "other"), ("images/a.png", "other")]); let before = tree(&d); let cut = |a: &mut App| { to(a, &d.join("Phone")); pick(a, "Images"); a.key(Key::Letter('X'), CTRL); to(a, &d); a.act(Act::Paste, no); until(a, |a| a.question.is_some()); };
    cut(&mut a); shot(&mut a, &out, "45 two of a name"); assert!(matches!(&a.question, Some(Question { about: About::Clash(c), .. }) if c.n == 2)); a.act(Act::Cancel, no); calm(&mut a); assert!(a.question.is_none()); assert_eq!(tree(&d), before);
    cut(&mut a); a.act(Act::No, no); calm(&mut a); assert!(said(&a).contains("2 files were left out"), "{}", said(&a)); let t = tree(&d); for f in ["Phone/Images/a.png=a", "Phone/Images/Trip/b.png=b", "images/a.png=other", "images/trip/b.png=other", "images/New/c.png=c"] { assert!(t.contains(&f.to_string()), "{f} {t:?}"); } undo(&mut a); assert_eq!(tree(&d), before, "{}", said(&a));
    cut(&mut a); a.act(Act::Yes, no); calm(&mut a); let t = tree(&d); assert!(!d.join("Phone/Images").exists()); for f in ["images/a (2).png=a", "images/trip/b (2).png=b", "images/a.png=other", "images/trip/b.png=other"] { assert!(t.contains(&f.to_string()), "{f} {t:?}"); } undo(&mut a); assert_eq!(tree(&d), before, "{}", said(&a));
    // One that is held stays, with its folder, and says so. The rest goes, and comes back.
    fs::remove_file(d.join("images/a.png")).unwrap(); fs::remove_file(d.join("images/trip/b.png")).unwrap(); let before = tree(&d); let held = fs::OpenOptions::new().read(true).share_mode(1).open(d.join("Phone/Images/Trip/b.png")).unwrap(); to(&mut a, &d.join("Phone")); pick(&mut a, "Images"); a.key(Key::Letter('X'), CTRL); to(&mut a, &d); a.act(Act::Paste, no); calm(&mut a); assert!(said(&a).contains("“b.png” stayed"), "{}", said(&a)); assert!(d.join("Phone/Images/Trip/b.png").exists() && d.join("images/a.png").exists()); drop(held); undo(&mut a); assert_eq!(tree(&d), before, "{}", said(&a));
    // A folder gets the name of another one: asked first, and neither is lost.
    pick(&mut a, "Phone"); a.key(Key::F2, no); a.paste("images"); a.key(Key::Enter, no); until(&mut a, |a| a.question.is_some()); shot(&mut a, &out, "46 put both together"); a.act(Act::No, no); calm(&mut a); assert_eq!(tree(&d), before); pick(&mut a, "Phone"); a.key(Key::F2, no); a.paste("images"); a.key(Key::Enter, no); until(&mut a, |a| a.question.is_some()); a.act(Act::Yes, no); calm(&mut a); assert_eq!(said(&a), "Put together: “images” and what was there already."); assert!(!d.join("Phone").exists() && d.join("images/Images/a.png").exists() && d.join("images/note.txt").exists(), "{}", said(&a)); undo(&mut a); assert_eq!(tree(&d), before, "{}", said(&a));
    // A link is never gone into: it gets a number, and what it leads to stays as it is.
    fs::create_dir(d.join("Far")).unwrap(); make(&[("Far/f.txt", "f")]); let l = d.join("Phone").join("Links"); fs::create_dir(&l).unwrap(); assert!(std::process::Command::new("cmd").args(["/c", "mklink", "/J"]).arg(l.join("Images")).arg(d.join("Far")).output().unwrap().status.success());
    to(&mut a, &l); pick(&mut a, "Images"); a.key(Key::Letter('X'), CTRL); to(&mut a, &d); a.act(Act::Paste, no); until(&mut a, |a| a.question.is_some()); a.act(Act::Yes, no); calm(&mut a); assert!(fs::symlink_metadata(d.join("Images (2)")).unwrap().file_type().is_symlink() && text(d.join("Far/f.txt")) == "f" && !d.join("images/f.txt").exists(), "{}", said(&a));
    a.work.end(); a.pics.end();
}
/// What was copied or cut and is gone since isn't offered any more, wherever it was deleted. Back again, it is.
#[test]
fn nothing_gone_is_offered() {
    let (_g, d) = ground("Gone"); let no = Mods::default(); fs::create_dir(d.join("Yard")).unwrap(); for f in ["a.zip", "b.zip"] { fs::write(d.join(f), f).unwrap(); } let mut a = open(&d);
    pick(&mut a, "a.zip"); a.key(Key::Letter('C'), CTRL); assert!(a.can_paste()); a.key(Key::Delete, no); calm(&mut a); assert!(!d.join("a.zip").exists() && !a.can_paste(), "{}", said(&a)); undo(&mut a); assert!(d.join("a.zip").exists() && a.can_paste());
    // One of two, by another program, while another folder is open.
    pick(&mut a, "a.zip"); let i = a.shown.iter().position(|i| a.rows[*i as usize].name == "b.zip").unwrap(); a.act(Act::Row(i), CTRL); a.key(Key::Letter('X'), CTRL); a.go(d.join("Yard").to_str().unwrap()); calm(&mut a); assert_eq!(a.cut_words(), "Paste “a.zip” and 1 more"); fs::remove_file(d.join("a.zip")).unwrap(); a.key(Key::F5, no); calm(&mut a); assert_eq!(a.cut_words(), "Paste “b.zip”"); a.act(Act::Paste, no); calm(&mut a); assert!(d.join("Yard/b.zip").exists() && said(&a) == "Moved “b.zip”.", "{}", said(&a));
    // The folder around it goes.
    pick(&mut a, "b.zip"); a.key(Key::Letter('C'), CTRL); a.go(d.to_str().unwrap()); calm(&mut a); assert!(a.can_paste()); pick(&mut a, "Yard"); a.key(Key::Delete, no); if a.question.is_some() { a.act(Act::Yes, no); } calm(&mut a); assert!(!d.join("Yard").exists() && !a.can_paste(), "{}", said(&a)); a.work.end(); a.pics.end();
}

#[test]
fn copying() {
    let (_g, d) = ground("Pier"); let out = d.parent().unwrap().parent().unwrap().join("shots"); fs::create_dir_all(&out).unwrap();
    fs::create_dir_all(d.join("Boats/Small/Empty")).unwrap(); fs::create_dir(d.join("Yard")).unwrap(); fs::write(d.join("Boats/one.txt"), "one").unwrap(); fs::write(d.join("Boats/Small/two.txt"), "two").unwrap(); fs::write(d.join("Boats/big.bin"), vec![7u8; 5_000_000]).unwrap(); fs::write(d.join("note.txt"), "note").unwrap();
    let mut a = open(&d);
    // Beside itself: the copy gets a number, and Ctrl + Z puts it into the bin.
    pick(&mut a, "note.txt"); a.key(Key::Letter('C'), CTRL); let (v, copy) = a.files.take().unwrap(); assert!(copy && v == [d.join("note.txt").to_string_lossy()]); assert!(a.can_paste() && a.cut_words() == "Copy “note.txt” here", "{}", a.cut_words()); a.act(Act::Paste, Mods::default()); calm(&mut a);
    let n: Vec<String> = fs::read_dir(&d).unwrap().map(|e| e.unwrap().file_name().into_string().unwrap()).filter(|n| n.starts_with("note")).collect(); assert_eq!(n.len(), 2, "{n:?}"); assert_eq!(a.undo_words().unwrap(), "Undo copying"); undo(&mut a); assert!(d.join("note.txt").exists() && fs::read_dir(&d).unwrap().count() == 3, "{}", said(&a));
    // A folder with everything in it, into another one. It can be pasted again.
    pick(&mut a, "Boats"); a.key(Key::Letter('C'), CTRL); a.go(d.join("Yard").to_str().unwrap()); calm(&mut a); shot(&mut a, &out, "40 copy here"); a.act(Act::Paste, Mods::default()); calm(&mut a); shot(&mut a, &out, "41 copied");
    let y = d.join("Yard/Boats"); assert_eq!((text(y.join("one.txt")), text(y.join("Small/two.txt")), fs::read(y.join("big.bin")).unwrap().len(), y.join("Small/Empty").is_dir()), ("one".into(), "two".into(), 5_000_000, true)); assert!(said(&a).starts_with("Copied “Boats”: 3 files") && a.name_here() == "Boats", "{}", said(&a)); assert!(d.join("Boats/one.txt").exists());
    // A second time: files with these names are there. Cancel leaves everything as it is.
    fs::write(y.join("one.txt"), "mine").unwrap(); a.act(Act::Paste, Mods::default()); until(&mut a, |a| a.question.is_some()); shot(&mut a, &out, "42 there already"); a.key(Key::Enter, Mods::default()); assert!(a.question.is_some(), "too soon after it appeared"); a.key(Key::Escape, Mods::default()); calm(&mut a); assert!(a.question.is_none() && text(y.join("one.txt")) == "mine" && fs::read_dir(&y).unwrap().count() == 3, "{}", said(&a));
    // Leave them out, then keep both. The one that was there stays in any case, and there is no undo for a mixture.
    a.act(Act::Paste, Mods::default()); until(&mut a, |a| a.question.is_some()); a.act(Act::No, Mods::default()); calm(&mut a); assert!(text(y.join("one.txt")) == "mine" && fs::read_dir(&y).unwrap().count() == 3 && said(&a).contains("3 files were left out"), "{}", said(&a));
    a.act(Act::Paste, Mods::default()); until(&mut a, |a| a.question.is_some()); a.act(Act::Yes, Mods::default()); calm(&mut a); assert!(text(y.join("one.txt")) == "mine" && fs::read_dir(&y).unwrap().count() == 5, "{}", said(&a)); assert_eq!(a.undo_words().unwrap(), "Undo copying"); undo(&mut a); assert!(said(&a).contains("can't be taken back") && fs::read_dir(&y).unwrap().count() == 5, "{}", said(&a)); undo(&mut a); assert!(text(y.join("one.txt")) == "mine" && said(&a).contains("changed since"), "somebody worked on it, so it stays: {}", said(&a)); assert!(fs::read_dir(&y).unwrap().count() == 5);
    // Into itself: refused, in words.
    a.act(Act::Up, Mods::default()); calm(&mut a); pick(&mut a, "Boats"); a.key(Key::Letter('C'), CTRL); a.go(d.join("Boats").join("Small").to_str().unwrap()); calm(&mut a); a.act(Act::Paste, Mods::default()); calm(&mut a); assert!(said(&a).contains("into itself"), "{}", said(&a)); assert!(a.lefts.is_empty() && fs::read_dir(home().join("Transfers")).unwrap().count() == 0, "names pile up");
    a.work.end(); a.pics.end();
}

/// Nothing waits in the bin, nothing is still on its way out, and the history says nothing about it.
#[track_caller]
fn emptied(a: &App) { let t = Instant::now(); while !crate::bin::waiting().is_empty() { assert!(t.elapsed() < Duration::from_secs(5), "{:?}", crate::bin::waiting()); std::thread::sleep(Duration::from_millis(5)); } assert!(!a.batches.iter().chain(&crate::bin::all()).any(|b| matches!(b.state, State::Here | State::Going | State::Gone(_))), "{:?}", a.batches); }
#[test]
fn moving_by_copying() {
    let (_g, d) = ground("Dock"); let to = d.join("There"); fs::create_dir_all(&to).unwrap(); for n in ["A", "B", "C"] { fs::create_dir(d.join(n)).unwrap(); fs::write(d.join(n).join("x.txt"), n).unwrap(); } fs::write(d.join("single.txt"), "s").unwrap();
    let mut a = open(&d); let there = |n: &str| text(to.join(n));
    // All of it arrives, and the originals make room: nothing of them is in the bin or in the history. Nobody can take that back, and trying leaves the only ones there are alone.
    a.work.courier.give(order(&d, &["A", "single.txt"], &to)); calm(&mut a); assert!(!d.join("A").exists() && !d.join("single.txt").exists() && there("A/x.txt") == "A" && there("single.txt") == "s", "{}", said(&a)); assert!(said(&a).starts_with("Moved ") && said(&a).ends_with("This can't be undone.") && !said(&a).contains("bin"), "{}", said(&a)); emptied(&a);
    assert_eq!(a.undo_words(), None); undo(&mut a); assert!(said(&a).contains("gone for good") && there("A/x.txt") == "A" && there("single.txt") == "s" && !d.join("A").exists(), "{}", said(&a));
    // Only copied: the original stays where it is, and the bin has nothing of it.
    fs::write(d.join("kept.txt"), "k").unwrap(); a.work.courier.give(Order { gone: false, ..order(&d, &["kept.txt", "B"], &to) }); calm(&mut a); assert!(text(d.join("kept.txt")) == "k" && text(d.join("B/x.txt")) == "B" && there("kept.txt") == "k" && there("B/x.txt") == "B" && said(&a).starts_with("Copied "), "{}", said(&a)); emptied(&a); undo(&mut a); assert!(text(d.join("kept.txt")) == "k" && text(d.join("B/x.txt")) == "B" && !to.join("B").exists(), "{}", said(&a));
    // Somebody is writing to it: it isn't even copied, and stays.
    fs::write(d.join("diary.txt"), "day 1").unwrap(); let pen = || fs::OpenOptions::new().append(true).share_mode(7).open(d.join("diary.txt")).unwrap(); let held = pen(); a.work.courier.give(order(&d, &["diary.txt"], &to)); calm(&mut a); assert_eq!(text(d.join("diary.txt")), "day 1", "{}", said(&a)); drop(held); let _ = fs::remove_file(to.join("diary.txt")); for l in std::mem::take(&mut a.lefts) { a.work.courier.forget(l); } calm(&mut a);
    // Somebody begins to write right after it was copied, in a way that lets it be moved. Or the copy isn't there any more, or nobody knows whether it is written down. Then it isn't deleted: it stays in the bin, that is said, and one step brings it back.
    let (from, over) = (d.to_str().unwrap().to_string(), to.to_str().unwrap().to_string()); for case in 0..4 { fs::write(to.join("diary.txt"), "day 1").unwrap(); let o = order(&d, &["diary.txt"], &to); let m = |d: &str| mark(d, "diary.txt").unwrap(); let (i, here, there_now) = (o.groups[0].1[0].clone(), m(&from), m(&over)); let held = (case == 0).then(pen); if case == 1 { fs::remove_file(to.join("diary.txt")).unwrap(); }
        let done = Done { order: o, files: 1, bytes: 5, took: Duration::ZERO, stopped: false, failed: 0, first: None, skipped: 0, wrong: None, tops: if case == 1 { vec![] } else { vec![(i.clone(), there_now)] }, batches: vec![], stayed: 0, lacks: None, shed: 0, left: 0, newer: 0, went: false, frees: case != 2 };
        a.work.give(crate::work::Do::Settle(done, vec![(from.clone(), vec![(i, here)])], Busy::new(&Arc::default()))); calm(&mut a); assert!(!d.join("diary.txt").exists());
        if case == 3 { assert!(said(&a).ends_with("This can't be undone."), "{}", said(&a)); assert!(crate::bin::waiting().is_empty() && !crate::bin::all().iter().any(|b| b.state == State::Here && b.items[0].name == "diary.txt" && b.from == from)); } else { assert!(said(&a).contains("The originals are in Kaidō's bin") && !said(&a).contains("undone"), "{case} {}", said(&a)); drop(held); undo(&mut a); assert_eq!(text(d.join("diary.txt")), "day 1", "{case} {}", said(&a)); } }
    // What lies in the bin has to be exactly what was copied: nothing changed, nothing new, nothing missing.
    let p = d.join("Crew"); for case in 0..4 { fs::create_dir_all(p.join("in")).unwrap(); for n in ["a", "in/b"] { fs::write(p.join(n), n).unwrap(); } let i = Item { name: "Crew".into(), dir: true, size: 0 }; let marks = vec![(i.clone(), mark(&from, "Crew").unwrap())]; let r = away(&from, &[i], &Default::default()); let b = all().into_iter().find(|b| b.id == r.id).unwrap(); let at = Path::new(&b.bin).join(&b.id).join("0"); match case { 1 => fs::write(at.join("in/b"), "x").unwrap(), 2 => fs::write(at.join("in/new"), "x").unwrap(), 3 => fs::remove_file(at.join("a")).unwrap(), _ => {} } assert_eq!(as_marked(&b, &marks), case == 0, "{case}"); assert!(!as_marked(&b, &[])); }
    // A file nobody may read: its folder stays, the other one goes. It can be tried again, and then it goes too.
    let lock = fs::OpenOptions::new().read(true).write(true).share_mode(0).open(d.join("B/x.txt")).unwrap(); a.work.courier.give(order(&d, &["B", "C"], &to)); calm(&mut a); assert!(d.join("B/x.txt").exists() && !d.join("C").exists() && there("C/x.txt") == "C" && !to.join("B/x.txt").exists(), "{}", said(&a)); assert!(said(&a).contains("“x.txt”") && said(&a).contains("still where it was"), "{}", said(&a)); assert_eq!(a.lefts.len(), 1); a.said = None; let out = d.parent().unwrap().parent().unwrap().join("shots"); fs::create_dir_all(&out).unwrap(); shot(&mut a, &out, "43 not everything");
    drop(lock); a.act(Act::GoOn, Mods::default()); calm(&mut a); assert!(a.lefts.is_empty() && there("B/x.txt") == "B" && !d.join("B").exists(), "{}", said(&a));
    // What is left out stays where it was.
    fs::create_dir(d.join("A2")).unwrap(); fs::write(d.join("single.txt"), "new").unwrap(); fs::write(to.join("single.txt"), "old").unwrap(); a.work.courier.give(order(&d, &["single.txt"], &to)); until(&mut a, |a| a.question.is_some()); a.act(Act::No, Mods::default()); calm(&mut a); assert!(text(d.join("single.txt")) == "new" && there("single.txt") == "old", "{}", said(&a));
    // Empty folders move as well.
    a.work.courier.give(order(&d, &["A2"], &to)); calm(&mut a); assert!(to.join("A2").is_dir() && !d.join("A2").exists(), "{}", said(&a));
    a.work.end(); a.pics.end();
}

/// Off a drive that can't have a bin the originals go for good, but only the very files that arrived and were checked.
#[test]
fn off_a_stick() {
    use {crate::{bin::{self, Card}, safe::{Known, Sure, Tally, Why}}, std::{os::windows::fs::MetadataExt, sync::atomic::Ordering::Relaxed}};
    let (_g, d) = ground("Pier"); let (s, to) = (d.join("stick (no bin)"), d.join("There")); for x in [s.join("Nets/deep"), s.join("Nets/empty"), s.join("Held"), s.join("Late"), s.join("Hollow"), to.clone()] { fs::create_dir_all(x).unwrap(); } for i in 0..60 { fs::write(s.join(format!("Nets/deep/{i}.bin")), format!("net {i}")).unwrap(); } for n in ["single.txt", "Held/a", "Held/b", "Late/a"] { fs::write(s.join(n), n).unwrap(); }
    let p = s.join("Nets/deep/7.bin"); let mut r = fs::metadata(&p).unwrap().permissions(); r.set_readonly(true); fs::set_permissions(&p, r).unwrap(); let mut a = open(&s); let there = |n: &str| text(to.join(n)); let none = Mods::default();
    a.work.courier.give(order(&s, &["Nets", "Hollow", "single.txt"], &to)); calm(&mut a); assert!(!s.join("Nets").exists() && !s.join("Hollow").exists() && !s.join("single.txt").exists() && there("single.txt") == "single.txt" && (0..60).all(|i| there(&format!("Nets/deep/{i}.bin")) == format!("net {i}")) && to.join("Nets/empty").is_dir() && to.join("Hollow").is_dir(), "{}", said(&a));
    println!("     {}", said(&a)); assert!(said(&a).starts_with("Moved ") && said(&a).ends_with("This can't be undone.") && !said(&a).contains("Kaidō's bin") && a.batches.is_empty(), "{}", said(&a));
    // Taken back like a copy, nothing would be left anywhere.
    assert_eq!(a.undo_words(), None); undo(&mut a); assert!(said(&a).contains("gone for good") && there("single.txt") == "single.txt" && there("Nets/deep/3.bin") == "net 3", "{}", said(&a));
    // Somebody is writing to one of them: that one stays, and it is said.
    let pen = fs::OpenOptions::new().append(true).open(s.join("Held/b")).unwrap(); a.work.courier.give(order(&s, &["Held"], &to)); calm(&mut a); println!("     {}", said(&a)); let part = said(&a).contains("not all of the originals"); assert!(s.join("Held/b").exists() && (!part || there("Held/b") == "Held/b" && !s.join("Held/a").exists()) && (part || said(&a).contains("still where")), "{}", said(&a)); drop(pen);
    // Interrupted, and then on: what arrived the first time is compared once more, byte by byte.
    let lock = fs::OpenOptions::new().read(true).write(true).share_mode(0).open(s.join("Late/a")).unwrap(); a.work.courier.give(order(&s, &["Late"], &to)); calm(&mut a); assert!(a.lefts.iter().any(|l| l.order.gone) && s.join("Late/a").exists(), "{}", said(&a)); drop(lock); while !a.lefts.is_empty() { let n = a.lefts.len(); a.act(Act::GoOn, none); calm(&mut a); assert!(a.lefts.len() < n, "{}", said(&a)); } assert!(!s.join("Late").exists() && there("Late/a") == "Late/a", "{}", said(&a));
    // What came or changed after the copy stays, with the folders around it. Another stick, or a stop: nothing goes.
    let card = crate::list::read_on(s.to_str().unwrap()).unwrap().1.unwrap(); let is = |p: &Path| { let m = fs::metadata(p).unwrap(); Some(Sure { size: m.len(), time: m.last_write_time(), copy: None }) }; let one = |k: &Known| vec![(Item { name: "Crew".into(), dir: true, size: 0 }, k.clone())]; let at = s.to_str().unwrap(); let c = s.join("Crew"); fs::create_dir_all(c.join("in")).unwrap(); for n in ["old", "in/same", "in/edited"] { fs::write(c.join(n), n).unwrap(); }
    let known: Known = [("", None), ("in", None), ("old", is(&c.join("old"))), (r"in\same", is(&c.join("in/same"))), (r"in\edited", is(&c.join("in/edited")))].into_iter().map(|(k, v)| (k.to_string(), v)).collect(); let t = Tally::default();
    assert_eq!(bin::shed(at, &one(&known), Card { number: card.number ^ 1, ..card }, &t, &|| {}).failed[0].1, Why::Changed); assert_eq!(bin::shed(at, &one(&known), Card { bare: false, ..card }, &t, &|| {}).failed[0].1, Why::NoBin); let stop = Tally::default(); stop.stop.store(true, Relaxed); assert_eq!(bin::shed(at, &one(&known), card, &stop, &|| {}).failed[0].1, Why::Stopped); assert!(c.join("old").exists() && c.join("in/same").exists());
    fs::write(c.join("in/new"), "new").unwrap(); fs::write(c.join("in/edited"), "edited since").unwrap(); let r = bin::shed(at, &one(&known), card, &t, &|| {}); assert_eq!((r.moved, r.failed[0].1), (0, Why::Changed)); assert!(!c.join("old").exists() && !c.join("in/same").exists() && text(c.join("in/new")) == "new" && text(c.join("in/edited")) == "edited since");
    // Saved again within the two seconds a stick can't tell apart: size and time are the same, so only reading it shows it. The same with an equal copy: it goes.
    let time = |p: &Path, t: std::time::SystemTime| fs::OpenOptions::new().write(true).open(p).unwrap().set_modified(t).unwrap(); let long_ago = std::time::UNIX_EPOCH + Duration::from_secs(1_700_000_000);
    for (n, now) in [("twice", "newer"), ("equal", "older")] { fs::write(to.join(n), "older").unwrap(); fs::write(s.join(n), now).unwrap(); time(&s.join(n), long_ago); time(&to.join(n), long_ago); let k: Known = [(String::new(), is(&s.join(n)).map(|k| Sure { copy: Some(to.join(n)), ..k }))].into_iter().collect(); let r = bin::shed(at, &[(Item { name: n.into(), dir: false, size: 5 }, k)], card, &t, &|| {}); if n == "twice" { assert_eq!(r.failed[0].1, Why::Changed); assert_eq!(text(s.join(n)), "newer"); } else { assert!(r.moved == 1 && !s.join(n).exists()); } }
    // Only a protected picture: its copy is protected as well, so Windows has to be asked about the folder.
    let p = s.join("camera.jpg"); fs::write(&p, "sea").unwrap(); let mut r = fs::metadata(&p).unwrap().permissions(); r.set_readonly(true); fs::set_permissions(&p, r).unwrap(); a.work.courier.give(order(&s, &["camera.jpg"], &to)); calm(&mut a); assert!(!p.exists() && there("camera.jpg") == "sea", "{}", said(&a));
    // One that somebody holds, deep down, is waited for once and not once more for every folder around it.
    let deep = s.join("Deep/1/2/3/4/5"); fs::create_dir_all(&deep).unwrap(); fs::write(deep.join("held"), "h").unwrap(); let held = fs::OpenOptions::new().read(true).share_mode(1).open(deep.join("held")).unwrap(); let mut known: Known = [("", None), ("1", None), (r"1\2", None), (r"1\2\3", None), (r"1\2\3\4", None), (r"1\2\3\4\5", None)].into_iter().map(|(k, v)| (k.to_string(), v)).collect(); known.insert(r"1\2\3\4\5\held".into(), is(&deep.join("held")));
    let t = Tally::default(); let one = [(Item { name: "Deep".into(), dir: true, size: 0 }, known)]; let r = bin::shed(at, &one, card, &t, &|| {}); assert_eq!((r.failed[0].1, t.failed.load(Relaxed)), (Why::InUse, 1)); drop(held); assert_eq!(bin::shed(at, &one, card, &t, &|| {}).moved, 1); assert!(!s.join("Deep").exists());
    // Copied first, then cut into the same place, and both kept: however often one presses Ctrl + Z, the copy that is there stays.
    for n in ["Nets", "single.txt"] { assert!(to.join(n).exists()); } fs::write(s.join("rope"), "rope").unwrap(); a.work.courier.give(Order { gone: false, ..order(&s, &["rope"], &to) }); calm(&mut a); assert_eq!(a.undo_words().unwrap(), "Undo copying"); fs::write(s.join("rope"), "rope").unwrap(); a.work.courier.give(order(&s, &["rope"], &to)); until(&mut a, |a| a.question.is_some()); a.act(Act::Yes, none); calm(&mut a); assert!(!s.join("rope").exists() && there("rope") == "rope", "{}", said(&a)); for _ in 0..6 { undo(&mut a); } assert_eq!(there("rope"), "rope");
    a.work.end(); a.pics.end();
}

/// Windows' own move follows a link to another drive and empties the folder it leads to. Kaidō never does: neither for a link
/// among other things nor for one deep in a folder, whichever kind it is.
#[test]
fn links_stay_whole() {
    let (_g, d) = ground("Bridge"); let (from, to, out) = (d.join("From"), d.join("To"), d.join("Elsewhere")); for p in [&from, &to, &out.join("deep")] { fs::create_dir_all(p).unwrap(); } let lie = |p: &Path, s: &str| { fs::create_dir_all(p.parent().unwrap()).unwrap(); fs::write(p, s).unwrap(); };
    lie(&out.join("kept.txt"), "kept"); lie(&out.join("deep/too.txt"), "too"); let whole = |a: &App| assert!(text(out.join("kept.txt")) == "kept" && text(out.join("deep/too.txt")) == "too" && fs::read_dir(&out).unwrap().count() == 2, "what the link leads to was touched: {}", said(a));
    let join = |p: &Path| { fs::create_dir_all(p.parent().unwrap()).unwrap(); assert!(std::process::Command::new("cmd").args(["/c", "mklink", "/J"]).arg(p).arg(&out).output().unwrap().status.success()); }; let is = |p: &Path| fs::symlink_metadata(p).is_ok_and(|m| m.file_type().is_symlink());
    for i in 0..3 { lie(&from.join(format!("f{i}.txt")), "f"); } join(&from.join("way")); lie(&from.join("Folder/in/x.txt"), "x"); join(&from.join("Folder/in/way")); let mut all = vec!["f0.txt", "f1.txt", "f2.txt", "way", "Folder"];
    if std::os::windows::fs::symlink_dir(&out, from.join("dir way")).is_ok() { all.push("dir way"); std::os::windows::fs::symlink_file(out.join("kept.txt"), from.join("file way.txt")).unwrap(); all.push("file way.txt"); }
    let mut a = open(&from); a.work.courier.give(order(&from, &all, &to)); calm(&mut a); whole(&a); println!("{} kinds; {}", all.len(), said(&a));
    // The plain ones went. Every link still stands, and the folder with one inside is still there with everything in it.
    for i in 0..3 { assert!(!from.join(format!("f{i}.txt")).exists() && text(to.join(format!("f{i}.txt"))) == "f", "{}", said(&a)); } for n in &all[3..] { assert!(fs::symlink_metadata(from.join(n)).is_ok(), "{n}: {}", said(&a)); } assert!(is(&from.join("way")) && is(&from.join("Folder/in/way")) && text(from.join("Folder/in/x.txt")) == "x", "{}", said(&a)); assert!(!to.join("way").exists() && !to.join("Folder/in/way").exists(), "nothing was copied through a link");
    // And back, and into the bin, and out of it for good: the same.
    a.go(from.to_str().unwrap()); calm(&mut a); for n in &all[3..] { pick(&mut a, n); a.key(Key::Delete, Mods::default()); if a.question.is_some() { a.act(Act::Yes, Mods::default()); } calm(&mut a); assert!(fs::symlink_metadata(from.join(n)).is_err(), "{n}: {}", said(&a)); whole(&a); }
    a.work.end(); a.pics.end();
}

/// What other programs are told. Windows would empty the folder a link leads to, so they may only copy it. A folder with one inside is safe.
/// After a cut the menu says "Paste", after a copy "Copy … here". A cut stays one when a program saves the clipboard again without saying so.
#[test]
fn a_cut_is_pasted() {
    let (_g, d) = ground("Quay"); let out = d.parent().unwrap().parent().unwrap().join("shots"); fs::create_dir_all(&out).unwrap(); fs::create_dir(d.join("Yard")).unwrap(); for f in ["one.txt", "two.txt"] { fs::write(d.join(f), f).unwrap(); } let p = |f: &str| d.join(f).to_str().unwrap().to_string();
    let mut a = open(&d); pick(&mut a, "one.txt"); a.key(Key::Letter('X'), CTRL); assert_eq!((a.files.take().unwrap().1, a.cut_words()), (false, "Paste “one.txt”".into()));
    assert!(a.still_cut(&[p("ONE.txt")]) && !a.still_cut(&[p("two.txt")]) && !a.still_cut(&[p("one.txt"), p("two.txt")]) && !a.still_cut(&[]));
    a.go(&p("Yard")); calm(&mut a); a.draw(1180, 760); a.context(700, 500); assert!(a.menu.as_ref().unwrap().cards[0].lines.iter().any(|l| l.words == "Paste “one.txt”" && l.act == Act::Paste)); shot(&mut a, &out, "45 paste"); a.menu = None; a.act(Act::Paste, Mods::default()); calm(&mut a); assert!(!d.join("one.txt").exists() && d.join("Yard/one.txt").exists() && !a.can_paste());
    a.go(d.to_str().unwrap()); calm(&mut a); pick(&mut a, "two.txt"); a.key(Key::Letter('C'), CTRL); assert_eq!(a.cut_words(), "Copy “two.txt” here"); assert!(!a.still_cut(&[p("two.txt")])); a.clipboard(Some((vec![p("two.txt")], false))); a.go(&p("Yard")); calm(&mut a); assert_eq!(a.cut_words(), "Paste “two.txt”"); a.work.end(); a.pics.end();
}

#[test]
fn links_are_not_given_away() {
    let (_g, d) = ground("Ferry"); let out = d.join("Elsewhere"); for p in ["Elsewhere", "Bound/in"] { fs::create_dir_all(d.join(p)).unwrap(); } fs::write(d.join("a.txt"), "a").unwrap(); for p in ["way", "Bound\\in\\way"] { assert!(std::process::Command::new("cmd").args(["/c", "mklink", "/J"]).arg(d.join(p)).arg(&out).output().unwrap().status.success()); }
    let mut a = open(&d); let mut cut = |n: &str| { pick(&mut a, n); a.key(Key::Letter('X'), CTRL); (a.files.take().unwrap().1, said(&a).contains("only copy it")) };
    assert_eq!((cut("a.txt"), cut("way"), cut("Bound")), ((false, false), (true, true), (false, false)));
    let i = a.shown.iter().position(|i| a.rows[*i as usize].name == "way").unwrap(); a.key(Key::Letter('A'), CTRL); a.draw(1180, 760); let r = a.hits.iter().find(|h| h.1 == Act::Row(i)).unwrap().0; a.press(r.x + 40, r.y + 8, Mods::default(), false); a.moved(r.x + 90, r.y + 8); let (v, link) = a.pull_out.take().unwrap(); assert!(v.len() == 4 && link, "dragged with others: only copied");
    a.work.end(); a.pics.end();
}

#[test]
fn stopping_and_going_on() {
    let (_g, d) = ground("Quay"); let (from, to) = (d.join("From"), d.join("To")); for p in [&from, &to] { fs::create_dir(p).unwrap(); } fs::create_dir(from.join("Many")).unwrap(); for i in 0..400 { fs::write(from.join(format!("Many/{i:03}.bin")), vec![i as u8; 200_000]).unwrap(); }
    let count = |p: &Path| fs::read_dir(p).map_or(0, |r| r.count()); let mut a = open(&to);
    // Paused at once, so that there is something to stop. Nothing unfinished stays behind.
    let begin = |a: &mut App| { a.work.courier.give(order(&from, &["Many"], &to)); until(a, |a| a.work.courier.haul().is_some()); let h = a.work.courier.haul().unwrap(); h.pause(true); for _ in 0..3000 { if h.words().1 > 0.02 || !a.work.courier.busy() { break; } h.pause(false); std::thread::sleep(Duration::from_millis(1)); h.pause(true); a.news(); a.alive(); } std::thread::sleep(Duration::from_millis(30)); println!("{}", h.words().0); };
    begin(&mut a); std::thread::sleep(Duration::from_millis(60)); assert!(a.work.courier.haul().unwrap().words().0.starts_with("Moving")); assert!(!a.may_close() && a.question.is_some()); let out = d.parent().unwrap().parent().unwrap().join("shots"); fs::create_dir_all(&out).unwrap(); shot(&mut a, &out, "44 close"); a.act(Act::No, Mods::default()); assert!(!a.closing); shot(&mut a, &out, "45 moving");
    a.act(Act::Halt, Mods::default()); calm(&mut a); assert_eq!(count(&from.join("Many")), 400); assert!(said(&a).starts_with("Stopped."), "{}", said(&a)); assert!(a.lefts.is_empty()); if to.join("Many").exists() { for e in fs::read_dir(to.join("Many")).unwrap() { let e = e.unwrap(); assert!(!e.file_name().to_string_lossy().contains("partial") && e.metadata().unwrap().len() == 200_000); } fs::rename(to.join("Many"), d.join("aside")).unwrap(); }
    // Kaidō closes in the middle. The next one offers to go on, and then it is a whole move again.
    begin(&mut a); a.may_close(); a.act(Act::Yes, Mods::default()); assert!(a.closing); a.work.end(); a.pics.end(); drop(a); assert_eq!(count(&from.join("Many")), 400);
    let mut a = open(&to); if !a.lefts.is_empty() { assert_eq!(a.lefts[0].files, 400); assert!(a.lefts[0].order.gone); fs::write(from.join("Many/007.bin"), "changed").unwrap(); a.act(Act::GoOn, Mods::default()); calm(&mut a); println!("went on: {}", said(&a)); if from.join("Many").exists() { assert_eq!(count(&from.join("Many")), 400); assert_eq!(text(from.join("Many/007.bin")), "changed"); } else { assert_eq!(count(&to.join("Many")), 400); assert_eq!(text(to.join("Many/007.bin")), "changed"); } } else { println!("closed before the notebook began"); assert_eq!(count(&from.join("Many")), 400); }
    a.work.end(); a.pics.end();
}

/// What came or changed while it was being copied keeps the whole folder where it is.
#[test]
fn changed_on_the_way() {
    let (_g, d) = ground("Ferry"); let (from, to) = (d.join("From"), d.join("To")); for p in [&from, &to] { fs::create_dir(p).unwrap(); } for n in ["Late", "Calm"] { fs::create_dir(from.join(n)).unwrap(); fs::write(from.join(n).join("a.txt"), "a").unwrap(); } fs::write(from.join("Late/there.txt"), "x").unwrap(); fs::create_dir_all(to.join("Late")).unwrap(); fs::write(to.join("Late/there.txt"), "y").unwrap();
    let mut a = open(&to); a.work.courier.give(order(&from, &["Late", "Calm"], &to)); until(&mut a, |a| a.question.is_some()); fs::write(from.join("Late/came later.txt"), "new").unwrap(); a.act(Act::Yes, Mods::default()); calm(&mut a);
    assert!(from.join("Late/came later.txt").exists() && from.join("Late/a.txt").exists() && !from.join("Calm").exists() && text(to.join("Calm/a.txt")) == "a" && text(to.join("Late/there.txt")) == "y", "{}", said(&a)); assert!(said(&a).contains("What didn't arrive whole"), "{}", said(&a));
    a.work.end(); a.pics.end();
}

#[test]
#[ignore]
fn how_fast() {
    let (_g, d) = ground("Race"); let (from, to) = (d.join("From"), d.join("To")); for p in [&from, &to] { fs::create_dir(p).unwrap(); } fs::create_dir(from.join("Small")).unwrap(); let t = Instant::now(); for i in 0..4_000 { fs::write(from.join(format!("Small/{i}.txt")), vec![b'x'; 2000]).unwrap(); } fs::write(from.join("large.bin"), vec![5u8; 1_000_000_000]).unwrap(); println!("made in {:?}", t.elapsed());
    let mut a = open(&d); for n in ["Small", "large.bin"] { let t = Instant::now(); a.work.courier.give(order(&from, &[n], &to)); let mut last = String::new(); while !a.said.as_ref().is_some_and(|s| s.0.starts_with("Moved")) { a.news(); let now = a.work.courier.haul().map_or(String::new(), |h| h.words().0); let k = format!("{}{}", now.contains("looking"), now.is_empty()); if k != last || t.elapsed().as_millis() % 1000 < 3 { println!("  {:?} {now}", t.elapsed()); last = k; } std::thread::sleep(Duration::from_millis(3)); assert!(t.elapsed() < Duration::from_secs(40)); } println!("{n}: {:?}; {}", t.elapsed(), said(&a)); a.said = None; } let _ = a.work.paused.load(Relaxed); a.work.end(); a.pics.end();
}

/// Ways to lose something that a second look at the code found.
#[test]
fn nothing_gets_lost() {
    let (_g, d) = ground("Breakwater"); let (from, to) = (d.join("From"), d.join("To")); for p in [&from, &to] { fs::create_dir(p).unwrap(); } let mut a = open(&to); let make = |p: &str, s: &str| { let p = from.join(p); fs::create_dir_all(p.parent().unwrap()).unwrap(); fs::write(p, s).unwrap(); }; let old = |a: &mut App, n: &[&str], to: &Path, gone: bool| { let mut o = order(&from, n, to); o.gone = gone; a.work.courier.give(o); calm(a); };
    // Copied, worked on, and then Ctrl + Z: the work stays.
    make("Plans/a.txt", "a"); old(&mut a, &["Plans"], &to, false); fs::write(to.join("Plans/b.txt"), "my work").unwrap(); undo(&mut a); assert!(text(to.join("Plans/b.txt")) == "my work" && said(&a).contains("changed since"), "{}", said(&a));
    // Copied, then another one of the same name moved into it, the bin emptied, and Ctrl + Z twice: the second one's only copies stay.
    make("Photos/1.txt", "one"); old(&mut a, &["Photos"], &to, false); fs::rename(from.join("Photos"), d.join("aside")).unwrap(); make("Photos/2.txt", "two"); old(&mut a, &["Photos"], &to, true); assert!(!from.join("Photos").exists() && text(to.join("Photos/2.txt")) == "two", "{}", said(&a)); a.act(Act::Bin, Mods::default()); a.act(Act::EmptyAll, Mods::default()); a.act(Act::Yes, Mods::default()); calm(&mut a); a.go(to.to_str().unwrap()); calm(&mut a); for _ in 0..3 { undo(&mut a); } assert!(text(to.join("Photos/2.txt")) == "two" && text(to.join("Photos/1.txt")) == "one", "{}", said(&a));
    // `report` and `report.` are two files, and each arrives as itself.
    let raw = |p: &Path, n: &str| format!(r"\\?\{}\{n}", p.display()); make("Dots/x", ""); let dots = from.join("Dots"); fs::write(raw(&dots, "report"), "plain").unwrap(); fs::write(raw(&dots, "report."), "with a point").unwrap(); let mut o = order(&dots, &["report."], &to); o.gone = false; a.work.courier.give(o); calm(&mut a); assert!(fs::read_to_string(raw(&to, "report.")).is_ok_and(|s| s == "with a point") && !to.join("report").exists(), "{} {:?}", said(&a), fs::read_dir(&to).unwrap().map(|e| e.unwrap().file_name()).collect::<Vec<_>>());
    // Something is attached to a file, or to a folder. The file's comes along here, the folder's never does, so that one stays.
    make("Notes/n.txt", "n"); fs::write(from.join("Notes/n.txt:more"), "attached").unwrap(); old(&mut a, &["Notes"], &to, true); assert!(!from.join("Notes").exists(), "{}", said(&a)); assert_eq!(crate::courier::attached(&to.join("Notes/n.txt")), Some(1), "{}", said(&a)); assert_eq!(patient(to.join("Notes/n.txt:more")), "attached");
    // Held by another program, so Windows doesn't say what is attached: that isn't "nothing".
    { use std::os::windows::fs::OpenOptionsExt; let p = to.join("Notes/n.txt"); let _held = fs::OpenOptions::new().read(true).write(true).share_mode(0).open(&p).unwrap(); let all = crate::courier::attached(&p); assert!(all.is_none() || all == Some(1), "{all:?}"); println!("held: {all:?}"); } assert_eq!(crate::courier::attached(&to.join("nowhere")), None);
    make("Tagged/n.txt", "n"); fs::write(format!("{}:more", from.join("Tagged").display()), "attached").unwrap(); old(&mut a, &["Tagged"], &to, true); assert!(from.join("Tagged/n.txt").exists() && said(&a).contains("“Tagged” has something attached"), "{}", said(&a));
    // From the internet: that note alone holds nothing back.
    make("Web/n.txt", "n"); fs::write(from.join("Web/n.txt:Zone.Identifier"), "[ZoneTransfer]").unwrap(); old(&mut a, &["Web"], &to, true); assert!(!from.join("Web").exists(), "{}", said(&a));
    // A file over there has the name of an empty folder.
    fs::create_dir(from.join("Hollow")).unwrap(); fs::write(to.join("Hollow"), "a file").unwrap(); a.work.courier.give(order(&from, &["Hollow"], &to)); let t = Instant::now(); while t.elapsed() < Duration::from_millis(700) { a.news(); a.alive(); std::thread::sleep(Duration::from_millis(2)); } if a.question.is_some() { a.act(Act::No, Mods::default()); } calm(&mut a); assert!(from.join("Hollow").is_dir(), "{}", said(&a));
    // The same folder by another name: nothing happens, and nothing is said to have moved.
    make("Self/s.txt", "s"); let other = from.to_str().unwrap().to_uppercase(); a.work.courier.give(order(&from, &["Self"], Path::new(&other))); calm(&mut a); assert!(from.join("Self/s.txt").exists() && fs::read_dir(&from).unwrap().filter(|e| e.as_ref().unwrap().file_name().to_string_lossy().starts_with("Self")).count() == 1 && said(&a).contains("in this folder already"), "{}", said(&a));
    // Dropped on the bin: what was dragged goes, although something else is chosen by now.
    for n in ["Drag.txt", "Keep.txt"] { fs::write(to.join(n), n).unwrap(); } a.again(); calm(&mut a); pick(&mut a, "Drag.txt"); a.draw(1180, 760); let v = vec![to.join("Drag.txt").to_string_lossy().into_owned()]; let r = a.hits.iter().find(|h| h.1 == Act::Bin).unwrap().0; a.own = true; a.over(r.x + 5, r.y + 5, &v, 0, 3); assert!(a.aimed.is_some()); pick(&mut a, "Keep.txt"); a.dropped(&v, 2); calm(&mut a); assert!(!to.join("Drag.txt").exists() && to.join("Keep.txt").exists(), "{}", said(&a));
    a.work.end(); a.pics.end();
}

/// What a copy leaves behind is said as it is: what can't be taken back, what somebody else put there, and what was damaged meanwhile.
#[test]
fn only_what_is_true() {
    let (_g, d) = ground("Lock"); let to = d.join("There"); fs::create_dir_all(to.join("A")).unwrap(); fs::write(to.join("A/own.txt"), "own").unwrap(); fs::create_dir(d.join("A")).unwrap(); fs::write(d.join("A/x.txt"), "x").unwrap(); fs::write(d.join("old.txt"), "old").unwrap(); let mut a = open(&d);
    // Into a folder that was there: Ctrl + Z says so, and leaves the deletion before it alone. The next one is for that.
    pick(&mut a, "old.txt"); a.key(Key::Delete, Mods::default()); calm(&mut a); assert!(!d.join("old.txt").exists()); a.work.courier.give(Order { gone: false, ..order(&d, &["A"], &to) }); calm(&mut a); assert!(text(to.join("A/x.txt")) == "x", "{}", said(&a)); undo(&mut a); assert!(said(&a).contains("can't be taken back") && !d.join("old.txt").exists() && text(to.join("A/x.txt")) == "x", "{}", said(&a)); undo(&mut a); assert!(d.join("old.txt").exists());
    // For good, and one of them is open: nobody hears that the other one is in the bin.
    fs::write(d.join("go.txt"), "g").unwrap(); let lock = fs::OpenOptions::new().read(true).share_mode(0).open(d.join("old.txt")).unwrap(); a.again(); calm(&mut a); pick(&mut a, "go.txt"); let i = a.shown.iter().position(|i| a.rows[*i as usize].name == "old.txt").unwrap(); a.act(Act::Row(i), CTRL); a.key(Key::Delete, Mods { shift: true, ..Default::default() }); a.act(Act::Yes, Mods::default()); let t = Instant::now(); let mut heard = String::new(); while t.elapsed() < Duration::from_secs(6) && !heard.contains("stayed") { a.news(); a.alive(); heard = said(&a); std::thread::sleep(Duration::from_millis(1)); } assert!(heard.contains("deleted for good, 1 stayed"), "{heard}"); drop(lock); calm(&mut a);
    // Something finished is damaged before it goes on: the originals stay.
    fs::create_dir(d.join("B")).unwrap(); fs::write(d.join("B/done.txt"), "right").unwrap(); fs::write(d.join("B/late.txt"), "late").unwrap(); let lock = fs::OpenOptions::new().read(true).write(true).share_mode(0).open(d.join("B/late.txt")).unwrap(); a.work.courier.give(order(&d, &["B"], &to)); calm(&mut a); assert_eq!(a.lefts.len(), 1, "{}", said(&a)); let c = to.join("B/done.txt"); assert_eq!(text(&c), "right");
    let when = fs::metadata(&c).unwrap().modified().unwrap(); fs::write(&c, "wrong").unwrap(); fs::OpenOptions::new().write(true).open(&c).unwrap().set_modified(when).unwrap(); drop(lock); a.act(Act::GoOn, Mods::default()); calm(&mut a); assert!(text(d.join("B/done.txt")) == "right" && d.join("B/late.txt").exists() && said(&a).contains("isn't the same as its original") && said(&a).contains("still where they were"), "{}", said(&a));
    // Somebody put something into the copy while it was being made, or worked on it.
    let e = |n: &str, size: u64| hikyaku::transfer::Entry { source: d.join(n), target: to.join("C").join(n), size, status: "Copied".into(), hash: String::new(), detail: String::new() }; fs::create_dir(to.join("C")).unwrap(); fs::write(to.join("C/one.txt"), "one").unwrap(); let (one, now) = (e("one.txt", 3), std::time::SystemTime::now()); let root = to.to_str().unwrap(); assert!(all_ours(root, "C", &[&one], now)); fs::write(to.join("C/theirs.txt"), "t").unwrap(); assert!(!all_ours(root, "C", &[&one], now)); fs::remove_file(to.join("C/theirs.txt")).unwrap(); assert!(!all_ours(root, "C", &[&one], now - Duration::from_secs(60)));
    a.work.end(); a.pics.end();
}
/// Whoever wants the settings forgotten gets rid of every file Kaidō writes.
#[test]
fn every_setting_is_forgotten() {
    let mut n = 0; for f in fs::read_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join("src")).unwrap().flatten() { let name = f.file_name().into_string().unwrap(); if name.contains("_test") || name == "shots.rs" { continue; } let s = fs::read_to_string(f.path()).unwrap(); for p in s.split("home().join(\"").skip(1) { let p = p.split('"').next().unwrap(); if p.ends_with(".txt") && p != "trace.txt" { n += 1; assert!(crate::setup::OURS.contains(&p), "{p} of {name}"); } } } assert!(n > 8, "{n}");
}

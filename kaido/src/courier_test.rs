//! Copying and moving with made-up files. "Another drive" is played on one drive here: the order itself says that it is a move by copying. With a real second drive: `courier-test.ps1`.
use crate::{app::*, bin::*, courier::{all_ours, Order}, safe_test::ground};
use std::{fs, os::windows::fs::OpenOptionsExt, path::Path, sync::{atomic::Ordering::*, Arc}, time::{Duration, Instant}};

fn rest(a: &App) -> bool { a.work.courier.busy() || a.work.busy() || a.pics.busy() || a.waits.is_some() }
fn until(a: &mut App, what: impl Fn(&App) -> bool) { let t = Instant::now(); while !what(a) { a.news(); a.alive(); assert!(t.elapsed() < Duration::from_secs(20), "it never came: {:?}", a.said.as_ref().map(|s| &s.0)); std::thread::sleep(Duration::from_millis(2)); } }
/// Many looks one after the other with nothing going on. Time alone says nothing: on a busy PC a single look can take that long.
fn calm(a: &mut App) { let t = Instant::now(); let (mut quiet, mut looks) = (Instant::now(), 0); while looks < 40 || quiet.elapsed() < Duration::from_millis(250) { let s = Instant::now(); let n = a.news(); a.alive(); if s.elapsed() > Duration::from_millis(100) { println!("a slow step: {:?}", s.elapsed()); } looks += 1; if n || rest(a) { quiet = Instant::now(); looks = 0; } assert!(t.elapsed() < Duration::from_secs(20), "never came to rest"); std::thread::sleep(Duration::from_millis(2)); } }
fn shot(a: &mut App, d: &Path, n: &str) { a.draw(1180, 760); a.cv.png(&d.join(format!("{n}.png"))); }
fn pick(a: &mut App, n: &str) { let i = a.shown.iter().position(|i| a.rows[*i as usize].name == n).unwrap_or_else(|| panic!("no row {n}")); a.act(Act::Row(i), Mods::default()); }
fn said(a: &App) -> String { a.said.as_ref().map_or(String::new(), |s| s.0.clone()) }
/// A scanner may hold a new file for a moment. One that isn't there is no question of time.
fn patient(p: impl AsRef<Path>) -> String { let t = Instant::now(); loop { match fs::read_to_string(&p) { Ok(s) => return s, Err(e) if e.kind() == std::io::ErrorKind::NotFound || t.elapsed() > Duration::from_secs(3) => return format!("{e}"), Err(_) => std::thread::sleep(Duration::from_millis(20)) } } }
fn text(p: impl AsRef<Path>) -> String { fs::read_to_string(p).unwrap_or_default() }
fn open(d: &Path) -> App { let mut a = App::new(Arc::new(|| {}), 1.0); a.places = vec![]; a.go(d.to_str().unwrap()); calm(&mut a); a }
fn order(from: &Path, names: &[&str], to: &Path) -> Order { Order { groups: vec![(from.to_str().unwrap().into(), names.iter().map(|n| Item { name: n.to_string(), dir: from.join(n).is_dir(), size: 0 }).collect())], to: to.to_str().unwrap().into(), gone: true } }
fn undo(a: &mut App) { a.act(Act::Undo, Mods::default()); calm(a); }
const CTRL: Mods = Mods { ctrl: true, shift: false, alt: false };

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

#[test]
fn moving_by_copying() {
    let (_g, d) = ground("Dock"); let to = d.join("There"); fs::create_dir_all(&to).unwrap(); for n in ["A", "B", "C"] { fs::create_dir(d.join(n)).unwrap(); fs::write(d.join(n).join("x.txt"), n).unwrap(); } fs::write(d.join("single.txt"), "s").unwrap();
    let mut a = open(&d); let there = |n: &str| text(to.join(n));
    // All of it arrives, the originals are in the bin, and one step brings everything back.
    a.work.courier.give(order(&d, &["A", "single.txt"], &to)); calm(&mut a); assert!(!d.join("A").exists() && !d.join("single.txt").exists() && there("A/x.txt") == "A" && there("single.txt") == "s", "{}", said(&a)); assert!(said(&a).contains("The originals are in Kaidō's bin"), "{}", said(&a)); assert_eq!(a.batches.iter().filter(|b| b.state == State::Here).count(), 1);
    assert_eq!(a.undo_words().unwrap(), "Undo moving"); undo(&mut a); assert!(text(d.join("A/x.txt")) == "A" && text(d.join("single.txt")) == "s" && !to.join("A").exists() && !to.join("single.txt").exists(), "{}", said(&a));
    // A file nobody may read: its folder stays, the other one goes. It can be tried again, and then it goes too.
    let lock = fs::OpenOptions::new().read(true).write(true).share_mode(0).open(d.join("B/x.txt")).unwrap(); a.work.courier.give(order(&d, &["B", "C"], &to)); calm(&mut a); assert!(d.join("B/x.txt").exists() && !d.join("C").exists() && there("C/x.txt") == "C" && !to.join("B/x.txt").exists(), "{}", said(&a)); assert!(said(&a).contains("“x.txt”") && said(&a).contains("still where it was"), "{}", said(&a)); assert_eq!(a.lefts.len(), 1); a.said = None; let out = d.parent().unwrap().parent().unwrap().join("shots"); fs::create_dir_all(&out).unwrap(); shot(&mut a, &out, "43 not everything");
    drop(lock); a.act(Act::GoOn, Mods::default()); calm(&mut a); assert!(a.lefts.is_empty() && there("B/x.txt") == "B" && !d.join("B").exists(), "{}", said(&a));
    // What is left out stays where it was.
    fs::create_dir(d.join("A2")).unwrap(); fs::write(d.join("single.txt"), "new").unwrap(); fs::write(to.join("single.txt"), "old").unwrap(); a.work.courier.give(order(&d, &["single.txt"], &to)); until(&mut a, |a| a.question.is_some()); a.act(Act::No, Mods::default()); calm(&mut a); assert!(text(d.join("single.txt")) == "new" && there("single.txt") == "old", "{}", said(&a));
    // Empty folders move as well.
    a.work.courier.give(order(&d, &["A2"], &to)); calm(&mut a); assert!(to.join("A2").is_dir() && !d.join("A2").exists(), "{}", said(&a));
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

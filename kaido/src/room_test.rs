//! How much space comes back, with made-up files that share their room, take less than their size, or are still open somewhere.
use crate::{app::*, bin::*, like::{self, K}, ntfs::{self, Found}, space::{self, Bit, Gather, Live, Tree}, room::{self, Gauge, Room}, safe::*, safe_test::ground};
use std::{collections::HashMap, fs, io::{Seek, SeekFrom, Write}, os::windows::{fs::OpenOptionsExt, io::AsRawHandle}, path::Path, process::Command, sync::{atomic::Ordering::*, Arc, Mutex}, time::{Duration, Instant}};

fn s(p: &Path) -> &str { p.to_str().unwrap() }
fn item(n: &str, dir: bool, size: u64) -> Item { Item { name: n.into(), dir, size } }

/// Only by hand, before and after a change: how long 100,000 small files take to go.
#[test]
#[ignore]
fn how_fast_many_go() {
    let (_g, d) = ground("many"); let n = std::env::var("KAIDO_MANY").ok().and_then(|s| s.parse().ok()).unwrap_or(100_000usize); let rounds = std::env::var("KAIDO_ROUNDS").ok().and_then(|s| s.parse().ok()).unwrap_or(3);
    for round in 0..rounds {
        let top = d.join(format!("pile {round}")); for k in 0..500 { fs::create_dir_all(top.join(format!("box {k}"))).unwrap(); }
        std::thread::scope(|s| for h in 0..8 { let top = &top; s.spawn(move || { let b = vec![7u8; 6000]; for i in (h..n).step_by(8) { fs::write(top.join(format!("box {}", i % 500)).join(format!("part {i}.dat")), &b[..200 + i * 37 % 5800]).unwrap(); } }); });
        let r = away(s(&d), &[item(&format!("pile {round}"), true, 0)], &Tally::default()); assert_eq!(r.moved, 1); let b = all().into_iter().find(|b| b.id == r.id).unwrap();
        let t = Instant::now(); measure(&b, &Tally::default()).unwrap(); let counted = t.elapsed();
        // Somebody says yes while it still counts: how long the deletion has to wait for that.
        let w = Arc::new(Tally::default()); let (c, l) = (w.clone(), vec![b.clone()]); let h = std::thread::spawn(move || weigh(&l, &c)); std::thread::sleep(Duration::from_millis(60)); let t = Instant::now(); w.stop.store(true, Release); let whole = h.join().unwrap().is_some(); println!("round {round}: a count that was stopped held it up for {:.1?}{}", t.elapsed(), if whole { ", it was done already" } else { "" });
        let t = Instant::now(); weigh(std::slice::from_ref(&b), &Tally::default()).unwrap(); println!("round {round}: its space counted in {:.1?}", t.elapsed());
        let t = Instant::now(); give_up(&b).unwrap(); let _ = finish(&b.bin, &format!("{}.going", b.id), &Tally::default()); println!("round {round}: counted in {counted:.0?}, gone in {:.1?}", t.elapsed());
    }
}

/// Bytes that can't be pressed together.
fn noise(n: usize) -> Vec<u8> { let mut x = 0x9e37_79b9_7f4a_7c15u64 ^ n as u64; (0..n).map(|_| { x ^= x << 13; x ^= x >> 7; x ^= x << 17; x as u8 }).collect() }
/// What a file takes up, asked in another way than Kaidō does: without opening it, and then in whole pieces.
fn takes(p: &Path) -> u64 { use windows_sys::Win32::Storage::FileSystem::GetCompressedFileSizeW; let mut high = 0; let low = unsafe { GetCompressedFileSizeW(wide(s(p)).as_ptr(), &mut high) }; ((high as u64) << 32 | low as u64).next_multiple_of(4096) }
/// Not every Windows can press everything everywhere: then it is an ordinary file.
fn press(p: &Path, how: &[&str]) -> bool { let o = Command::new("compact").arg("/c").args(how).arg(p).output().unwrap(); if !o.status.success() { println!("not pressed {how:?}: {}", String::from_utf8_lossy(&o.stdout).trim().replace('\n', " ")); } o.status.success() }
/// A gigabyte long, and nearly nothing in it.
fn hollow(p: &Path) { use windows_sys::Win32::System::IO::DeviceIoControl; let mut f = fs::File::create(p).unwrap(); let mut n = 0; assert!(unsafe { DeviceIoControl(f.as_raw_handle() as _, 0x900c4, std::ptr::null(), 0, std::ptr::null_mut(), 0, &mut n, std::ptr::null_mut()) } != 0); f.seek(SeekFrom::Start(1 << 30)).unwrap(); f.write_all(&noise(70_000)).unwrap(); }
/// A folder with one of everything, and what of it comes back. One name of "shared.dat" is outside.
fn pile(d: &Path, name: &str) -> u64 {
    let p = d.join(name); fs::create_dir_all(p.join("deep")).unwrap(); let out = d.join("stays"); fs::create_dir_all(&out).unwrap(); let mut sum = 0;
    fs::write(p.join("plain.dat"), noise(3_000_000)).unwrap(); sum += takes(&p.join("plain.dat"));
    fs::write(p.join("twice.dat"), noise(2_000_000)).unwrap(); for n in ["again.dat", "once more.txt"] { fs::hard_link(p.join("twice.dat"), p.join("deep").join(n)).unwrap(); } sum += takes(&p.join("twice.dat"));
    fs::write(p.join("shared.dat"), noise(4_000_000)).unwrap(); fs::hard_link(p.join("shared.dat"), out.join(format!("{name}.dat"))).unwrap();
    for (n, how) in [("pressed.txt", &[][..]), ("pressed like Windows.txt", &["/exe:lzx"])] { let f = p.join(n); let mut b = noise(300_000); b.resize(5_000_000, b'x'); fs::write(&f, b).unwrap(); if press(&f, how) { assert!(takes(&f) < 1_000_000, "{n}: {}", takes(&f)); } sum += takes(&f); }
    hollow(&p.join("hollow.dat")); assert!(takes(&p.join("hollow.dat")) < 200_000); sum += takes(&p.join("hollow.dat"));
    fs::write(p.join("with more.dat"), noise(5000)).unwrap(); fs::write(format!("{}:more", s(&p.join("with more.dat"))), noise(100_000)).unwrap(); sum += 8192 + 102_400;
    fs::write(p.join("tiny.txt"), "words").unwrap(); fs::write(p.join("nothing.txt"), "").unwrap(); sum
}
fn put_away(d: &Path, v: &[(&str, bool)]) -> Batch { let r = away(s(d), &v.iter().map(|x| item(x.0, x.1, d.join(x.0).metadata().map_or(0, |m| m.len()))).collect::<Vec<_>>(), &Tally::default()); assert_eq!(r.moved, v.len(), "{:?}", r.failed); find(&r.id) }
fn find(id: &str) -> Batch { all().into_iter().find(|b| b.id == id).unwrap() }
fn gone(b: &Batch) -> Batch { give_up(b).unwrap(); assert!(finish(&b.bin, &format!("{}.going", b.id), &Tally::default())); find(&b.id) }

#[test]
fn what_really_comes_back() {
    let (_g, d) = ground("Room"); let sum = pile(&d, "Harbour"); let b = put_away(&d, &[("Harbour", true)]); let t = Tally::default(); let r = weigh(std::slice::from_ref(&b), &t).unwrap();
    let lists = r.back - sum; assert!(matches!(lists, 0 | 4096 | 8192), "the folders' own lists take {lists}"); let sum = r.back; assert_eq!(r, Room { back: sum, shared: 1, ..Default::default() }); assert_eq!(t.files.load(Relaxed), 0, "weighing isn't counting"); let (files, bytes) = measure(&b, &Tally::default()).unwrap(); assert_eq!(files, 11); assert!(bytes > 1 << 30);
    let x = gone(&b); assert_eq!((x.state, x.sum), (x.state, Some((files, bytes)))); assert_eq!(x.room, Some(Room { back: sum, ..Default::default() })); assert!(matches!(x.state, State::Gone(_)));
    assert_eq!(fs::read(d.join("stays").join("Harbour.dat")).unwrap(), noise(4_000_000)); assert_eq!(x.room.unwrap().beside(bytes, true).unwrap(), format!("freed {}", crate::list::size(sum)));
    // Nobody counted it before: then deleting it was the count, and Kaidō's own notes aren't in it.
    fs::create_dir(d.join("Quick")).unwrap(); for i in 0..30 { fs::write(d.join("Quick").join(format!("{i}")), noise(5000)).unwrap(); } let x = gone(&put_away(&d, &[("Quick", true)])); assert_eq!((x.sum, x.room.unwrap().back, x.room.unwrap().unread), (Some((30, 150_000)), 30 * 8192 + 4096, 0), "thirty files and the folder's own list"); assert_eq!(x.room.unwrap().beside(150_000, true), None, "so little isn't worth a word");
}

#[test]
fn names_in_two_deletions() {
    let (_g, d) = ground("Shared room"); for f in ["One", "Two"] { fs::create_dir(d.join(f)).unwrap(); } let size = takes_after(&d.join("One").join("ship.dat"), 6_000_000); fs::hard_link(d.join("One").join("ship.dat"), d.join("Two").join("ship.dat")).unwrap();
    let (a, b) = (put_away(&d, &[("One", true)]), put_away(&d, &[("Two", true)])); let t = Tally::default();
    for x in [&a, &b] { assert!(weigh_one(x, &t)); let r = find(&x.id).room.unwrap(); assert_eq!((r.back, r.shared), (0, 1), "alone it gives back nothing"); } assert_eq!(weigh(&[a.clone(), b.clone()], &t).unwrap(), Room { back: size, ..Default::default() }, "together they do");
    // A number that can change is never written down, and asked for anew.
    assert!(!fs::read_to_string(format!(r"{}\{}\count.txt", a.bin, a.id)).is_ok_and(|s| s.split_whitespace().count() > 3)); let x = gone(&a); assert_eq!(x.room.unwrap().back, 0); assert!(unsure() && !unsure()); assert_eq!(find(&b.id).room, None);
    assert!(weigh_one(&b, &t)); assert_eq!(find(&b.id).room, Some(Room { back: size, ..Default::default() })); measure(&b, &Tally::default()).unwrap(); assert!(weigh_one(&b, &t)); assert!(fs::read_to_string(format!(r"{}\{}\count.txt", b.bin, b.id)).unwrap().starts_with(&format!("1 6000000 {size} 0 0")), "this one can't change"); assert_eq!(gone(&b).room.unwrap().back, size);
}
fn takes_after(p: &Path, n: usize) -> u64 { fs::write(p, noise(n)).unwrap(); takes(p) }

#[test]
fn many_names_at_once() {
    // Every file four times, in different folders: sixteen threads meet at the same file all the time.
    let (_g, d) = ground("Many names"); let top = d.join("Copies"); for k in 0..4 { fs::create_dir_all(top.join(format!("copy {k}"))).unwrap(); }
    for i in 0..1500 { let f = top.join("copy 0").join(format!("part {i}.dat")); fs::write(&f, noise(5000 + i)).unwrap(); for k in 1..4 { fs::hard_link(&f, top.join(format!("copy {k}")).join(format!("part {i}.dat"))).unwrap(); } }
    let want: u64 = (0..1500u64).map(|i| (5000 + i).next_multiple_of(4096)).sum(); let b = put_away(&d, &[("Copies", true)]); let r = weigh(std::slice::from_ref(&b), &Tally::default()).unwrap(); let lists = r.back - want; assert!(r.shared == 0 && r.unread == 0 && lists > 0 && lists < 2 << 20, "the folders' own lists: {lists}");
    // On a full PC a virus scanner still reads some of these new files. They count as open until it lets go, and nothing may be missing.
    give_up(&b).unwrap(); let e = end(&b.bin, &format!("{}.going", b.id), &Tally::default()); assert!(e.gone); let x = e.room.unwrap(); assert_eq!(x, Room { back: r.back - x.held, open: x.open, held: x.held, ..Default::default() }); assert!(x.open < 100, "{} are open", x.open);
    let on = exactly(&b.bin).unwrap(); let t = Instant::now(); while !room::still(&on, &e.open).is_empty() { assert!(t.elapsed().as_secs() < 20, "a scanner that never lets go?"); std::thread::sleep(Duration::from_millis(50)); }
    freed(&b.id, &[]); let x = find(&b.id); assert_eq!(x.room, Some(Room { back: r.back, ..Default::default() })); assert_eq!(x.sum.unwrap().0, 6000);
}

#[test]
fn still_open_somewhere() {
    let (_g, d) = ground("Open"); fs::create_dir(d.join("Logs")).unwrap(); let (a, b) = (takes_after(&d.join("Logs").join("held.dat"), 3_000_000), takes_after(&d.join("Logs").join("free.dat"), 1_500_000)); let b0 = put_away(&d, &[("Logs", true)]);
    // Opened before: then Windows moves nothing, and nothing is deleted. Opened a moment later: then it goes, and its space doesn't.
    let hold = |end: &str| fs::OpenOptions::new().read(true).share_mode(7).open(format!(r"{}\{}{end}\0\held.dat", b0.bin, b0.id)).unwrap(); let f = hold(""); assert!(give_up(&b0).is_err()); drop(f); give_up(&b0).unwrap(); let f = hold(".going"); let e = end(&b0.bin, &format!("{}.going", b0.id), &Tally::default());
    assert!(e.gone); assert_eq!(e.room, Some(Room { back: b, open: 1, held: a, ..Default::default() })); assert_eq!(find(&b0.id).room, e.room); let on = exactly(&b0.bin).unwrap(); assert_eq!(room::still(&on, &e.open), e.open);
    drop(f); let t = Instant::now(); while !room::still(&on, &e.open).is_empty() { assert!(t.elapsed().as_secs() < 10, "a scanner that never lets go?"); std::thread::sleep(Duration::from_millis(50)); } freed(&b0.id, &[]); assert_eq!(find(&b0.id).room, Some(Room { back: a + b, ..Default::default() }));
}

#[test]
fn broken_off() {
    let (_g, d) = ground("Broken off"); let stop = || { let t = Tally::default(); t.stop.store(true, Relaxed); t }; let file = |n: &str| fs::write(d.join(n), noise(50_000)).unwrap(); let each = 53_248;
    for n in ["a", "b", "c"] { file(n); } let b = put_away(&d, &[("a", false), ("b", false), ("c", false)]); assert_eq!(weigh(std::slice::from_ref(&b), &stop()), None); assert!(!weigh_one(&b, &stop())); assert_eq!(find(&b.id).room, None);
    // Paused after the first file: what it gave back then is written down, and added to the rest.
    give_up(&b).unwrap(); let going = format!("{}.going", b.id); let e = end(&b.bin, &going, &stop()); assert!(!e.gone); let n = find(&b.id); assert_eq!((n.state, n.room.unwrap().parts), (State::Going, 1));
    let e = end(&b.bin, &going, &Tally::default()); assert!(e.gone); assert_eq!(e.room, Some(Room { back: 3 * each, ..Default::default() })); assert_eq!(find(&b.id).room, e.room);
    // The power went in the middle: nobody knows what was freed until then, and it says so.
    for n in ["a", "b"] { file(n); } let b = put_away(&d, &[("a", false), ("b", false)]); give_up(&b).unwrap(); for n in ["note.txt", "0"] { fs::remove_file(format!(r"{}\{}.going\{n}", b.bin, b.id)).unwrap(); } let e = end(&b.bin, &format!("{}.going", b.id), &Tally::default()); let r = e.room.unwrap(); assert!(e.gone); assert_eq!((r.back, r.unread), (each, 1)); assert!(r.beside(100_000, true).unwrap().starts_with("freed at least "));
}

#[test]
fn never_a_guess() {
    let (_g, d) = ground("No guess"); for n in ["Fine", "Fine (torn)"] { fs::create_dir(d.join(n)).unwrap(); fs::write(d.join(n).join("a.dat"), noise(3_000_000)).unwrap(); }
    let h = exactly(s(&d)).unwrap(); let g = Gauge::on(&h).unwrap(); weigh_in(&h, &[("Fine".into(), true), ("Fine (torn)".into(), true), ("not there".into(), false)], &Tally::default(), &g); let r = g.would(); assert_eq!((r.unread, r.back), (1, 3_002_368)); assert!(r.told().unwrap().starts_with("That frees at least 2.86 MB."), "{:?}", r.told());
    // Notes are read as they were written, by this Kaidō and the one before it, and a drive that can't tell gets no word.
    let r = Room { back: 5, shared: 4, unread: 3, open: 2, held: 1, parts: 1, mute: true }; assert_eq!(Room::of(&r.line()), Some(r)); assert_eq!((r.told(), r.beside(1 << 40, true)), (None, None)); assert_eq!((Room::of("1 2 3"), Room::of("")), (None, None));
    // Two numbers only where they differ by more than the pieces a drive is divided in.
    let r = |back| Room { back, ..Default::default() }; assert_eq!((r(1_000_000).beside(5, false), r(99 << 30).beside((99 << 30) + (500 << 20), false)), (None, None)); assert!(r(154 << 30).beside(324 << 30, false).unwrap() == "frees 154 GB" && r(0).beside(2 << 20, true).unwrap() == "freed 0 B"); assert_eq!(r(0).told().unwrap(), "That frees no space worth mentioning.");
}

fn calm(a: &mut App) { let t = Instant::now(); let mut quiet = Instant::now(); while quiet.elapsed() < Duration::from_millis(350) { if a.news() | a.work.busy() | a.waits.is_some() | a.work.freeing.lock().unwrap().is_some() { quiet = Instant::now(); } assert!(t.elapsed() < Duration::from_secs(60), "never calm"); std::thread::sleep(Duration::from_millis(2)); } }
fn shot(a: &mut App, d: &Path, n: &str) -> String { a.cv.told = Some(vec![]); a.draw(1180, 760); let v = a.cv.told.take().unwrap(); a.cv.png(&d.join(format!("{n}.png"))); v.iter().map(|x| x.1.clone()).collect::<Vec<_>>().join(" | ") }

/// A file can claim more than the whole drive holds and take up nothing. Before it goes into the bin, the question says both.
#[test]
fn the_question_says_what_it_takes_up() {
    let (_g, d) = ground("Claims"); let out = d.parent().unwrap().parent().unwrap().join("shots"); fs::create_dir_all(&out).unwrap(); crate::theme::load(); let sum = pile(&d, "Harbour plans"); let p = d.join("Harbour plans"); fs::create_dir(d.join("Old boats")).unwrap(); fs::write(d.join("Old boats").join("boat.dat"), noise(2_500_000)).unwrap(); let none = Mods::default();
    let f = fs::OpenOptions::new().write(true).open(p.join("hollow.dat")).unwrap(); f.set_len(8 << 40).unwrap(); drop(f); assert!(takes(&p.join("hollow.dat")) < 200_000);
    // What is attached to a file isn't asked for here, and the one that also has a name outside takes up its room as well.
    let real = sum - 102_400 + takes(&p.join("shared.dat")); let h = exactly(s(&d)).unwrap(); let t = Tally::default(); count(child_dir(&h, "Harbour plans").unwrap(), &t, &room::Once::on(&h)); assert_eq!((t.files.load(Relaxed), t.disk.load(Relaxed)), (11, real)); assert!(t.bytes.load(Relaxed) > 8 << 40);
    let mut a = App::new(Arc::new(|| {}), 1.0); a.go(s(&d)); calm(&mut a); like::set(K::Ask, 0); let ask = |a: &mut App, n: &str| { let i = a.shown.iter().position(|i| a.rows[*i as usize].name == n).unwrap(); a.act(Act::Row(i), none); a.key(Key::Delete, none); calm(a); };
    ask(&mut a, "Harbour plans"); let s1 = shot(&mut a, &out, "q1 claims"); let w = format!("8.00 TB. On the drive that takes up only {}.", crate::list::size(real)); assert!(s1.replace(" | ", " ").contains(&w) && !s1.contains("Counting"), "{w}: {s1}");
    if let Some(Question { about: About::Delete { w, .. }, .. }) = &a.question { w.done.store(false, Release); } let s2 = shot(&mut a, &out, "q2 counting"); assert!(s2.contains("Counting: 11 files") && s2.contains("takes up only"), "{s2}"); if let Some(Question { about: About::Delete { w, .. }, .. }) = &a.question { w.done.store(true, Release); }
    for l in crate::words::Lang::ALL { crate::words::set(l); let w = shot(&mut a, &out, &format!("q3 {}", l.tag())); assert!(l.tag() == "en" || !w.contains("On the drive that"), "{w}"); } crate::words::set(crate::words::Lang::En); a.act(Act::No, none);
    // Where both are the same, one number is enough.
    ask(&mut a, "Old boats"); let s4 = shot(&mut a, &out, "q4 plain"); assert!(s4.contains("2.38 MB") && !s4.contains("takes up only"), "{s4}"); a.act(Act::No, none);
    // It goes into the bin in a moment, however long it claims to be, and comes back whole.
    ask(&mut a, "Harbour plans"); let t = Instant::now(); a.act(Act::Yes, none); calm(&mut a); println!("in the bin after {:.1?}", t.elapsed()); assert!(!p.exists() && d.join("stays").join("Harbour plans.dat").exists()); let b = a.batches[0].clone(); assert!(matches!(b.state, State::Here)); a.key(Key::Letter('Z'), Mods { ctrl: true, ..none }); calm(&mut a); assert_eq!(fs::metadata(p.join("hollow.dat")).unwrap().len(), 8 << 40);
    a.leaves(); a.work.end();
}

/// The question, the list and the history say it, in every language, and the buttons stay where they are while it counts.
#[test]
fn the_bin_says_it() {
    let (_g, d) = ground("Say it"); let out = d.parent().unwrap().parent().unwrap().join("shots"); fs::create_dir_all(&out).unwrap(); crate::theme::load(); pile(&d, "Harbour plans"); fs::create_dir(d.join("Old boats")).unwrap(); fs::write(d.join("Old boats").join("boat.dat"), noise(2_500_000)).unwrap(); fs::write(d.join("Tides.txt"), "Low water at six.").unwrap(); let none = Mods::default();
    let mut a = App::new(Arc::new(|| {}), 1.0); a.go(s(&d)); calm(&mut a); like::set(K::Ask, 1); let row = |a: &App, n: &str| a.shown.iter().position(|i| a.rows[*i as usize].name == n).unwrap();
    for n in ["Tides.txt", "Old boats", "Harbour plans"] { let i = row(&a, n); a.act(Act::Row(i), none); a.key(Key::Delete, none); calm(&mut a); } a.act(Act::Bin, none); calm(&mut a); let s1 = shot(&mut a, &out, "r1 bin"); assert!(s1.contains("11 files, 1.01 GB, frees 5.8") && s1.contains("1 file, 2.38 MB |"), "{s1}");
    // The same place for the buttons before and after.
    a.act(Act::Entry(0), none); a.act(Act::ForGood, none); let button = |a: &mut App| { a.draw(1180, 760); a.hits.iter().find(|h| h.1 == Act::Yes).unwrap().0.y }; if let Some(Question { about: About::Give(_, w, _), .. }) = &mut a.question { w.room = Default::default(); } let y = button(&mut a); let s2 = shot(&mut a, &out, "r2 counting"); assert!(s2.contains("Counting how much space that frees"), "{s2}"); a.act(Act::No, none);
    a.act(Act::ForGood, none); calm(&mut a); let s3 = shot(&mut a, &out, "r3 question"); assert!(s3.contains("That frees 5.8") && s3.contains("Some of these files are also somewhere else"), "{s3}"); assert_eq!(button(&mut a), y);
    a.act(Act::Yes, none); calm(&mut a); a.act(Act::Past(true), none); let s4 = shot(&mut a, &out, "r4 history"); assert!(s4.contains("11 files, 1.01 GB, freed 5.8"), "{s4}"); a.act(Act::Past(false), none); a.act(Act::EmptyAll, none); calm(&mut a); let s5 = shot(&mut a, &out, "r5 empty"); assert!(s5.contains("2 files, 2.38 MB") && s5.contains("That frees 2.38 MB on the drive."), "{s5}"); a.act(Act::No, none);
    // Straight from the folder, and something that is still open.
    a.act(Act::Row(0), none); a.key(Key::Escape, none); a.page = Page::Folder; let i = row(&a, "stays"); a.act(Act::Row(i), none); a.key(Key::Delete, Mods { shift: true, ..none }); calm(&mut a); let s6 = shot(&mut a, &out, "r6 from the folder"); assert!(s6.contains("That frees 3.81 MB on the drive."), "{s6}");
    a.work.pause(true); a.act(Act::Yes, none); calm(&mut a); let (bin, n) = waiting().pop().unwrap(); let f = fs::OpenOptions::new().read(true).share_mode(7).open(format!(r"{bin}\{n}\0\Harbour plans.dat")).unwrap(); a.work.pause(false); std::thread::sleep(Duration::from_millis(300)); calm(&mut a); let s7 = a.said.as_ref().unwrap().0.clone(); assert_eq!(s7, "1 file is gone, but another program still has it open. Its 3.81 MB are free once it lets go."); a.act(Act::Bin, none); a.act(Act::Past(true), none); calm(&mut a); let s8 = shot(&mut a, &out, "r7 still open"); assert!(s8.contains("freed 0 B") && s8.contains("3.81 MB still open in another program"), "{s8}");
    drop(f); let t = Instant::now(); while a.batches.iter().any(|b| b.room.is_some_and(|r| r.open > 0)) { assert!(t.elapsed().as_secs() < 30, "it never notices"); calm(&mut a); } let s9 = shot(&mut a, &out, "r8 let go"); assert!(!s9.contains("still open") && !s9.contains("freed 0 B"), "{s9}");
    a.act(Act::Past(false), none); for l in crate::words::Lang::ALL { crate::words::set(l); a.act(Act::Bin, none); a.question = None; a.act(Act::Past(true), none); shot(&mut a, &out, &format!("r9 history {}", l.tag())); let b = a.batches.iter().find(|b| b.items[0].name == "Harbour plans").unwrap().clone(); a.question = Some(Question { about: About::Give(vec![b], crate::work::Weighed { room: Arc::new(Room { back: 161 << 30, shared: 9, unread: 1, ..Default::default() }.into()), ..Default::default() }, None), yes: false }); shot(&mut a, &out, &format!("r9 question {}", l.tag())); } crate::words::set(crate::words::Lang::En);
    a.question = None; a.leaves(); a.work.end();
}

/// Only in the throwaway Windows, on a made-up drive of its own (`KAIDO_HOME` is on it): what Kaidō says against what the drive says.
#[test]
#[ignore]
fn the_drive_agrees() {
    let (_g, d) = ground("Agrees"); let free = || { assert!(settle(d.parent().unwrap())); std::thread::sleep(Duration::from_millis(700)); let (mut f, p) = (0, wide(s(&d))); assert!(unsafe { windows_sys::Win32::Storage::FileSystem::GetDiskFreeSpaceExW(p.as_ptr(), &mut f, std::ptr::null_mut(), std::ptr::null_mut()) } != 0); f };
    let check = |what: &str, b: Batch| { let r = weigh(std::slice::from_ref(&b), &Tally::default()).unwrap(); let was = free(); let x = gone(&b); let now = free(); let did = x.room.unwrap(); let real = now as i64 - was as i64; println!("{what}: length {}, Kaidō said {}, then {}, the drive {real}", x.sum.map_or(0, |s| s.1), r.back, did.back); assert!(r.unread == 0 && did.unread == 0 && did.back == r.back); assert!((real - did.back as i64).abs() <= 128 << 10, "{what}: {} apart", real - did.back as i64); };
    pile(&d, "Everything"); check("one of everything", put_away(&d, &[("Everything", true)]));
    let top = d.join("Copies"); for k in 0..3 { fs::create_dir_all(top.join(format!("copy {k}"))).unwrap(); } for i in 0..4000 { let f = top.join("copy 0").join(format!("part {i}.dat")); fs::write(&f, noise(3000 + i * 3)).unwrap(); for k in 1..3 { fs::hard_link(&f, top.join(format!("copy {k}")).join(format!("part {i}.dat"))).unwrap(); } }
    fs::create_dir(d.join("Kept")).unwrap(); for i in 0..1000 { fs::hard_link(top.join("copy 0").join(format!("part {i}.dat")), d.join("Kept").join(format!("{i}"))).unwrap(); } check("copies that share, a quarter of them kept", put_away(&d, &[("Copies", true)])); check("the rest of them", put_away(&d, &[("Kept", true)]));
    // Open in another program: the name is gone, the space isn't.
    fs::create_dir(d.join("Held")).unwrap(); takes_after(&d.join("Held").join("big.dat"), 20_000_000); let b = put_away(&d, &[("Held", true)]); give_up(&b).unwrap(); let f = fs::File::open(format!(r"{}\{}.going\0\big.dat", b.bin, b.id)).unwrap(); let was = free(); let r = end(&b.bin, &format!("{}.going", b.id), &Tally::default()).room.unwrap(); let then = free(); drop(f); let now = free(); println!("still open: Kaidō said {} now and {} later, the drive {} and {}", r.back, r.held, then as i64 - was as i64, now as i64 - then as i64); assert!(r.open == 1 && (then as i64 - was as i64).abs() < 128 << 10 && (now as i64 - then as i64 - r.held as i64).abs() < 128 << 10); println!("and nothing else");
}

/// Every folder by its way: how many files, and what they take up.
fn by_way(t: &Tree) -> HashMap<String, (u32, u64)> { (0..t.v.len() as u32).map(|i| (t.way(Bit::Dir(i)), (t.v[i as usize].files, t.v[i as usize].size))).collect() }
fn walked(d: &Path) -> Live { let l = Live::default(); space::run(&[s(d).into()], true, &l); l }
/// The same count as a drive's own table gives it: asked of each file itself, in no order, every name in it.
fn as_table(d: &Path) -> (HashMap<String, (u32, u64)>, Live) {
    let mut dirs = vec![(d.to_path_buf(), ntfs::ROOT)]; let mut all: HashMap<u32, Found> = HashMap::new(); let mut next = 1 << 30;
    while let Some((p, up)) = dirs.pop() { let h = look(s(&p)).unwrap(); let mut v = vec![]; list_known(&h, |e| v.push((e.name.to_vec(), e.attr, e.id as u32))).unwrap(); for (n, a, id) in v { let name = String::from_utf16(&n).unwrap(); if a & DIR != 0 { next += 1; all.insert(next, Found { rec: next, up, dir: true, names: 1, name: name.clone(), ..Default::default() }); dirs.push((p.join(name), next)); } else { let f = p.join(&name); all.entry(id).and_modify(|e| e.also.push((up, name.clone()))).or_insert_with(|| Found { rec: id, up, size: f.metadata().unwrap().len(), /* So short ones lie in the table itself. */ disk: if f.metadata().unwrap().len() < 600 { 0 } else { takes(&f) }, names: 1, name: name.clone(), ..Default::default() }); } } }
    let (l, mut g) = (Live::default(), Gather::default()); for f in all.into_values() { g.take(f, &l); } let t = g.end(&l); (by_way(&t), l)
}
fn nums(l: &Live) -> (u64, u64, u64, u64) { (l.files.load(Relaxed), l.bytes.load(Relaxed), l.disk.load(Relaxed), l.twice.load(Relaxed)) }

#[test]
fn folders_count_a_file_once() {
    let (_g, d) = ground("Once"); let top = d.join("All"); fs::create_dir(&top).unwrap(); pile(&top, "Harbour"); fs::create_dir_all(top.join("Far").join("away")).unwrap(); fs::hard_link(top.join("Harbour").join("plain.dat"), top.join("Far").join("away").join("plain too.dat")).unwrap();
    // One folder knows nothing of what was written under the name in another one.
    fs::create_dir(top.join("Old")).unwrap(); takes_after(&top.join("Old").join("log.txt"), 5000); fs::hard_link(top.join("Old").join("log.txt"), top.join("Far").join("log.txt")).unwrap(); fs::OpenOptions::new().append(true).open(top.join("Old").join("log.txt")).unwrap().write_all(&noise(900_000)).unwrap();
    let l = walked(&top); let (table, k) = as_table(&top); let t = l.tree.lock().unwrap().take().unwrap(); let w = by_way(&t); for (n, x) in &table { assert_eq!(w.get(n), Some(x), "“{n}”"); } assert_eq!(w.len(), table.len()); assert_eq!(nums(&l), nums(&k));
    let z = |n: &str| takes(&top.join(n)); let plain = z(r"Harbour\plain.dat"); assert!(w["Harbour"].1 > plain && w["Far"].1 == plain + z(r"Old\log.txt") && w[r"Harbour\deep"].1 == z(r"Harbour\twice.dat")); assert_eq!(w[""].1, w["Harbour"].1 + z(r"Old\log.txt"), "nothing twice above them: {w:?}"); assert_eq!(t.v[0].size, l.disk.load(Relaxed));
    // The map still fills its room, and every name is on it.
    let m = t.map(0, (0.0, 0.0, 900.0, 600.0), 1.0); let area: f64 = m.iter().filter(|b| !b.frame).map(|b| b.w as f64 * b.h as f64).sum(); assert!(area < 540_001.0 && area > 480_000.0, "{area}"); assert!(m.iter().filter(|b| t.name(b.bit).starts_with("plain")).count() == 2); for b in &m { assert!(b.x + b.w <= 900.1 && b.y + b.h <= 600.1); }
    // Properties: the same, and what has a name outside of it.
    let p = Live::default(); space::walk(&[s(&top.join("Harbour")).into()], None, false, true, &p); assert_eq!((p.disk.load(Relaxed), p.files.load(Relaxed), p.away.load(Relaxed), p.blind.load(Relaxed)), (w["Harbour"].1, 11, plain + z(r"Harbour\shared.dat"), 0)); let b = p.bytes.load(Relaxed);
    let q = Live::default(); space::walk(&[s(&top.join("Harbour")).into()], Some((s(&d.join("All").join("Old")).into(), vec!["log.txt".into(), "isn't there".into()])), false, true, &q); assert_eq!((q.bytes.load(Relaxed), q.files.load(Relaxed)), (b + 905_000, 12)); let q = Live::default(); space::walk(&[], Some((s(&top.join("Harbour")).into(), vec!["twice.dat".into(), "tiny.txt".into()])), false, true, &q); assert_eq!((q.bytes.load(Relaxed), q.folders.load(Relaxed), q.away.load(Relaxed)), (2_000_005, 0, z(r"Harbour\twice.dat")));
}

/// A made-up drive full of names, against the slowest way there is: for each folder a list of everything in it.
#[test]
fn once_in_every_folder() {
    let mut x = 0x1234_5678_9abc_def1u64; let mut r = |n: u64| { x ^= x << 13; x ^= x >> 7; x ^= x << 17; x % n };
    for round in 0..60 { let n = 2 + r(40) as u32; let up: Vec<u32> = (0..n).map(|i| if i == 0 { ntfs::ROOT } else { let u = r(i as u64) as u32; if u == 0 { ntfs::ROOT } else { 100 + u } }).collect(); let (l, mut g) = (Live::default(), Gather::default()); let mut v: Vec<Found> = (1..n).map(|i| Found { rec: 100 + i, up: up[i as usize], dir: true, names: 1, name: format!("d{i}"), ..Default::default() }).collect(); let mut want = vec![(0u32, 0u64); n as usize];
        for f in 0..150u32 { let disk = 1 + r(1 << 20); let names = if r(3) == 0 { 1 + r(6) } else { 1 }; let mut at: Vec<u32> = (0..names).map(|_| r(n as u64) as u32).collect(); let rec = |d: u32| if d == 0 { ntfs::ROOT } else { 100 + d }; v.push(Found { rec: 1000 + f, up: rec(at[0]), size: disk, disk, names: 1, name: format!("f{f}"), also: at[1..].iter().enumerate().map(|(k, d)| (rec(*d), format!("f{f} {k}"))).collect(), ..Default::default() });
            let mut seen = vec![false; n as usize]; for a in &mut at { loop { want[*a as usize].0 += 1; if !std::mem::replace(&mut seen[*a as usize], true) { want[*a as usize].1 += disk; } if *a == 0 { break; } let u = up[*a as usize]; *a = if u == ntfs::ROOT { 0 } else { u - 100 }; } } }
        for i in (1..v.len()).rev() { v.swap(i, r(i as u64 + 1) as usize); } for f in v { g.take(f, &l); } let t = g.end(&l); assert_eq!(t.v.len(), n as usize); for i in 0..n { let k = if i == 0 { 0 } else { t.dir(i)[1..].parse::<usize>().unwrap() }; assert_eq!((t.v[i as usize].files, t.v[i as usize].size), want[k], "round {round}, folder {k}"); } assert_eq!(l.disk.load(Relaxed), want[0].1); }
}

/// Properties and the map say it, in every language.
#[test]
fn properties_say_it() {
    let (_g, d) = ground("Properties"); let out = d.parent().unwrap().parent().unwrap().join("shots"); fs::create_dir_all(&out).unwrap(); crate::theme::load(); pile(&d, "Harbour plans"); for (n, k) in [("Lighthouse", 9), ("Nets", 5)] { fs::create_dir(d.join(n)).unwrap(); for i in 0..k { fs::write(d.join(n).join(format!("drawing {i}.png")), noise(400_000 * (i + 1))).unwrap(); } } fs::hard_link(d.join("Lighthouse").join("drawing 8.png"), d.join("Nets").join("lighthouse too.png")).unwrap(); let none = Mods::default();
    let mut a = App::new(Arc::new(|| {}), 1.0); a.go(s(&d)); calm(&mut a); let row = |a: &App, n: &str| a.shown.iter().position(|i| a.rows[*i as usize].name == n).unwrap(); let alt = Mods { alt: true, ..none };
    let wait = |a: &mut App| { let t = Instant::now(); while !a.props.as_ref().unwrap().live.as_ref().is_none_or(|l| l.done.load(Acquire)) { assert!(t.elapsed().as_secs() < 30); std::thread::sleep(Duration::from_millis(5)); } calm(a); }; let say = |a: &mut App| a.props_rows().unwrap()[0].1.iter().map(|r| format!("{}: {}", r.0, r.1)).collect::<Vec<_>>().join(" | ");
    let i = row(&a, "Harbour plans"); a.act(Act::Row(i), none); a.key(Key::Enter, alt); wait(&mut a); let t = say(&mut a); assert!(t.contains("Size: 1.01 GB") && t.contains("Holds: 11 files in 1 folder") && t.contains("On the drive: 9.") && t.contains("Also elsewhere: 3.81 MB of that is somewhere else on the drive too. Deleting this wouldn't free it."), "{t}"); shot(&mut a, &out, "p1 properties");
    for l in crate::words::Lang::ALL { crate::words::set(l); shot(&mut a, &out, &format!("p2 {}", l.tag())); } crate::words::set(crate::words::Lang::En);
    // Something nobody may look into: at least.
    a.props.as_ref().unwrap().live.as_ref().unwrap().shut.store(1, Relaxed); let t = say(&mut a); assert!(t.contains("Size: at least 1.01 GB") && t.contains("On the drive: at least 9."), "{t}"); a.key(Key::Escape, none);
    // Two folders that share a file, and then several files.
    let (i, k) = (row(&a, "Lighthouse"), row(&a, "Nets")); a.act(Act::Row(i), none); a.act(Act::Row(k), Mods { ctrl: true, ..none }); a.key(Key::Enter, alt); wait(&mut a); let t = say(&mut a); let n = 400_000 * (45 + 15); assert!(t.contains(&crate::list::number(n)) && t.contains("Holds: 15 files in 0 folders") && !t.contains("elsewhere"), "{t}"); a.key(Key::Escape, none);
    a.go(s(&d.join("Harbour plans"))); calm(&mut a); a.key(Key::Letter('A'), Mods { ctrl: true, ..none }); a.key(Key::Enter, alt); wait(&mut a); let t = say(&mut a); assert!(t.contains("Holds: 11 files in 0 folders") && t.contains("1.01 GB"), "{t}"); a.key(Key::Escape, none); let (i, k) = (row(&a, "plain.dat"), row(&a, "twice.dat")); a.act(Act::Row(i), none); a.act(Act::Row(k), Mods { ctrl: true, ..none }); a.key(Key::Enter, alt); wait(&mut a); let t = say(&mut a); assert!(t.contains("Holds: 2 files |") && t.contains("Also elsewhere: 1.91 MB"), "{t}"); a.key(Key::Escape, none);
    // The map: the folder above them has the shared one once.
    a.act(Act::Space(s(&d).into()), none); calm(&mut a); let t = Instant::now(); while a.space.as_ref().is_none_or(|x| x.tree.is_none()) { a.news(); assert!(t.elapsed().as_secs() < 30); std::thread::sleep(Duration::from_millis(5)); } let m = shot(&mut a, &out, "p3 space"); println!("{m}"); { let x = a.space.as_ref().unwrap(); let t = x.tree.as_ref().unwrap(); let parts: u64 = t.within(0).iter().map(|b| t.size(*b)).sum(); let shared = takes(&d.join("Lighthouse").join("drawing 8.png")) + takes(&d.join("stays").join("Harbour plans.dat")); assert_eq!(t.v[0].size + shared, parts); }
    for l in crate::words::Lang::ALL { crate::words::set(l); shot(&mut a, &out, &format!("p4 space {}", l.tag())); } crate::words::set(crate::words::Lang::En); a.leaves(); a.work.end();
}

/// Only by hand: what counting a folder costs, as the map does it and as Properties do. KAIDO_LOOK: the folder. It is only read.
#[test]
#[ignore]
fn how_fast_it_counts() {
    let Ok(top) = std::env::var("KAIDO_LOOK") else { return }; for round in 0..4 { for (n, keep, all) in [("the map", true, false), ("Properties", false, true)] { let l = Live::default(); let t = Instant::now(); space::walk(&[top.clone()], None, keep, all, &l); println!("round {round} {n}: {:.0?} {:?}", t.elapsed(), nums(&l)); } }
}

/// Only in the throwaway Windows: a drive's own table against its folders, folder by folder. KAIDO_DRIVE: the letter.
#[test]
#[ignore]
fn both_ways_agree() {
    let c = std::env::var("KAIDO_DRIVE").unwrap().chars().next().unwrap(); let (l, g) = (Live::default(), Mutex::new(Gather::default())); ntfs::read(c, 8, &|v| { let mut g = g.lock().unwrap(); for f in v { g.take(f.clone(), &l); } true }).unwrap(); let t = by_way(&g.into_inner().unwrap().end(&l)); let w = walked(Path::new(&format!("{c}:\\"))); let w = by_way(&w.tree.lock().unwrap().take().unwrap());
    let own = |n: &str| n.is_empty() || n.starts_with('$') || n.starts_with("System Volume"); let (mut same, mut bad) = (0, 0); for (n, x) in w.iter().filter(|x| !own(x.0)) { if t.get(n) == Some(x) { same += 1; } else { bad += 1; println!("apart: “{n}” by folders {x:?}, by the table {:?}", t.get(n)); } } for n in t.keys().filter(|n| !own(n) && !w.contains_key(*n)) { bad += 1; println!("apart: “{n}” only in the table"); } println!("both ways: {same} folders the same, {bad} apart"); assert_eq!(bad, 0);
}

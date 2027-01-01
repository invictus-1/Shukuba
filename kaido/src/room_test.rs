//! How much space comes back, with made-up files that share their room, take less than their size, or are still open somewhere.
use crate::{app::*, bin::*, like::{self, K}, room::{self, Gauge, Room}, safe::*, safe_test::ground};
use std::{fs, io::{Seek, SeekFrom, Write}, os::windows::{fs::OpenOptionsExt, io::AsRawHandle}, path::Path, process::Command, sync::{atomic::Ordering::*, Arc}, time::{Duration, Instant}};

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
    assert!(!fs::read_to_string(format!(r"{}\{}\count.txt", a.bin, a.id)).is_ok_and(|s| s.split_whitespace().count() > 2)); let x = gone(&a); assert_eq!(x.room.unwrap().back, 0); assert!(unsure() && !unsure()); assert_eq!(find(&b.id).room, None);
    assert!(weigh_one(&b, &t)); assert_eq!(find(&b.id).room, Some(Room { back: size, ..Default::default() })); measure(&b, &Tally::default()).unwrap(); assert!(weigh_one(&b, &t)); assert!(fs::read_to_string(format!(r"{}\{}\count.txt", b.bin, b.id)).unwrap().starts_with(&format!("1 6000000 {size} 0 0")), "this one can't change"); assert_eq!(gone(&b).room.unwrap().back, size);
}
fn takes_after(p: &Path, n: usize) -> u64 { fs::write(p, noise(n)).unwrap(); takes(p) }

#[test]
fn many_names_at_once() {
    // Every file four times, in different folders: sixteen threads meet at the same file all the time.
    let (_g, d) = ground("Many names"); let top = d.join("Copies"); for k in 0..4 { fs::create_dir_all(top.join(format!("copy {k}"))).unwrap(); }
    for i in 0..1500 { let f = top.join("copy 0").join(format!("part {i}.dat")); fs::write(&f, noise(5000 + i)).unwrap(); for k in 1..4 { fs::hard_link(&f, top.join(format!("copy {k}")).join(format!("part {i}.dat"))).unwrap(); } }
    let want: u64 = (0..1500u64).map(|i| (5000 + i).next_multiple_of(4096)).sum(); let b = put_away(&d, &[("Copies", true)]); let r = weigh(std::slice::from_ref(&b), &Tally::default()).unwrap(); let lists = r.back - want; assert!(r.shared == 0 && r.unread == 0 && lists > 0 && lists < 2 << 20, "the folders' own lists: {lists}");
    let x = gone(&b); assert_eq!(x.room, Some(Room { back: r.back, ..Default::default() })); assert_eq!(x.sum.unwrap().0, 6000);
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

/// The question, the list and the history say it, in every language, and the buttons stay where they are while it counts.
#[test]
fn the_bin_says_it() {
    let (_g, d) = ground("Say it"); let out = d.parent().unwrap().parent().unwrap().join("shots"); fs::create_dir_all(&out).unwrap(); crate::theme::load(); pile(&d, "Harbour plans"); fs::create_dir(d.join("Old boats")).unwrap(); fs::write(d.join("Old boats").join("boat.dat"), noise(2_500_000)).unwrap(); fs::write(d.join("Tides.txt"), "Low water at six.").unwrap(); let none = Mods::default();
    let mut a = App::new(Arc::new(|| {}), 1.0); a.go(s(&d)); calm(&mut a); like::set(K::Ask, 1); let row = |a: &App, n: &str| a.shown.iter().position(|i| a.rows[*i as usize].name == n).unwrap();
    for n in ["Tides.txt", "Old boats", "Harbour plans"] { let i = row(&a, n); a.act(Act::Row(i), none); a.key(Key::Delete, none); calm(&mut a); } a.act(Act::Bin, none); calm(&mut a); let s1 = shot(&mut a, &out, "r1 bin"); assert!(s1.contains("11 files, 1.02 GB, frees 5.8") && s1.contains("1 file, 2.38 MB |"), "{s1}");
    // The same place for the buttons before and after.
    a.act(Act::Entry(0), none); a.act(Act::ForGood, none); let button = |a: &mut App| { a.draw(1180, 760); a.hits.iter().find(|h| h.1 == Act::Yes).unwrap().0.y }; if let Some(Question { about: About::Give(_, w, _), .. }) = &mut a.question { w.room = Default::default(); } let y = button(&mut a); let s2 = shot(&mut a, &out, "r2 counting"); assert!(s2.contains("Counting how much space that frees"), "{s2}"); a.act(Act::No, none);
    a.act(Act::ForGood, none); calm(&mut a); let s3 = shot(&mut a, &out, "r3 question"); assert!(s3.contains("That frees 5.8") && s3.contains("Some of these files are also somewhere else"), "{s3}"); assert_eq!(button(&mut a), y);
    a.act(Act::Yes, none); calm(&mut a); a.act(Act::Past(true), none); let s4 = shot(&mut a, &out, "r4 history"); assert!(s4.contains("11 files, 1.02 GB, freed 5.8"), "{s4}"); a.act(Act::Past(false), none); a.act(Act::EmptyAll, none); calm(&mut a); let s5 = shot(&mut a, &out, "r5 empty"); assert!(s5.contains("2 files, 2.38 MB") && s5.contains("That frees 2.38 MB on the drive."), "{s5}"); a.act(Act::No, none);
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

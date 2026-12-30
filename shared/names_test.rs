use super::*;
use std::{path::Path, time::Instant};

pub fn made(n: &str) -> PathBuf { let d = crate::bin::home().join("ground").join(n); fs::create_dir_all(&d).unwrap(); d }
pub fn read(d: &Path) -> Names { let s = d.to_str().unwrap(); Names::read(s.chars().next().unwrap(), s, &Walk::default(), 4).unwrap() }
pub fn ask(n: &Names, w: &str) -> Vec<String> { let mut v: Vec<String> = n.find(&Ask { words: w.into(), ..Default::default() }).into_iter().map(|i| n.name(i).to_string()).collect(); v.sort(); v }
/// What is really there, read in the plainest way: name and the folder it is in.
fn truth(d: &Path, way: &str, v: &mut Vec<String>) { for e in fs::read_dir(d).unwrap() { let e = e.unwrap(); let n = e.file_name().to_string_lossy().to_string(); v.push(format!("{way}\\{n}")); if e.file_type().unwrap().is_dir() { truth(&e.path(), &format!("{way}\\{n}"), v); } } }
fn all(n: &Names) -> Vec<String> { let mut v: Vec<String> = (0..n.t.len() as u32).filter(|i| n.there(*i)).map(|i| format!("{}\\{}", n.folder(i)[2..].trim_end_matches('\\'), n.name(i))).collect(); v.sort(); v }
pub fn right(n: &Names, d: &Path) { let mut t = vec![]; truth(d, "", &mut t); t.sort(); let a = all(n); if a != t { panic!("only in the list: {:?}, missing: {:?}", a.iter().filter(|x| t.binary_search(x).is_err()).take(5).collect::<Vec<_>>(), t.iter().filter(|x| a.binary_search(x).is_err()).take(5).collect::<Vec<_>>()); } }

#[test]
fn names_found_right() {
    let d = made("names"); for p in ["Harbour/写真/Item 9.PNG", "Harbour/写真/item 10.png", "Harbour/notes.txt", "Été/École.TXT", "Été/plan.png.txt", "Songs/harbour song.flac", "Songs/Harbour.flac", "AppData/harbour.flac", ".png", "Straße/Ünder ground.md"] { let p = d.join(p); fs::create_dir_all(p.parent().unwrap()).unwrap(); fs::write(p, "x").unwrap(); }
    let n = read(&d); right(&n, &d);
    assert_eq!(ask(&n, "ITEM"), ["Item 9.PNG", "item 10.png"]); assert_eq!(ask(&n, ".png"), ["Item 9.PNG", "item 10.png"]); assert_eq!(ask(&n, "*.txt,.md"), ["notes.txt", "plan.png.txt", "École.TXT", "Ünder ground.md"]); assert_eq!(ask(&n, "png"), [".png", "Item 9.PNG", "item 10.png", "plan.png.txt"]);
    assert_eq!(ask(&n, "école"), ["École.TXT"]); assert_eq!(ask(&n, "ÉCOLE .txt"), ["École.TXT"]); assert_eq!(ask(&n, "été"), ["Été"]); assert_eq!(ask(&n, "写真"), ["写真"]); assert_eq!(ask(&n, "\"r g\""), ["Ünder ground.md"]); assert_eq!(ask(&n, "10 item"), ["item 10.png"]);
    assert_eq!(ask(&n, "harbour\\ 9"), ["Item 9.PNG"]); assert_eq!(ask(&n, "songs/har"), ["Harbour.flac", "harbour song.flac"]); assert!(ask(&n, "").is_empty() && ask(&n, "nothing like it").is_empty() && ask(&n, "*").is_empty());
    let c = |k, w: &str, below: Option<&str>| n.find(&Ask { words: w.into(), kinds: k, below: below.map(|b| format!("{}:\\{b}", n.letter)), ..Default::default() }).len(); assert_eq!((c(Kinds::Pictures, "", None), c(Kinds::Folders, "", None), c(Kinds::Sounds, "song", None), c(Kinds::Texts, "", None), c(Kinds::All, "harb", Some("Songs")), c(Kinds::All, "harb", Some("nowhere"))), (2, 6, 1, 4, 2, 0));
    // What fits best comes first, a program's own things last.
    let f = |o, down| find(&[&n], &Ask { words: "harbour".into(), order: o, down, ..Default::default() }).into_iter().map(|x| format!("{}{}", if n.folder(x.1).ends_with("AppData") { "a/" } else { "" }, n.name(x.1))).collect::<Vec<_>>(); let b = f(Order::Best, false); assert!(b[..2].contains(&"Harbour".into()) && b[..2].contains(&"Harbour.flac".into()), "{b:?}"); assert_eq!(b[2..], ["harbour song.flac", "a/harbour.flac"]);
    let a = f(Order::Name, false); let mut z = f(Order::Name, true); z.reverse(); assert_eq!(a, z); assert_eq!(a[0], "Harbour"); assert_eq!(a[1], "harbour song.flac");
}
/// A damaged folder is there by its name, what is in it is missing, and that is known, also from the kept list. What was known of it before isn't taken for deleted.
#[test]
fn a_damaged_folder_is_known() {
    let d = made("names torn"); for f in ["good", "bad (torn)", "later"] { fs::create_dir(d.join(f)).unwrap(); fs::write(d.join(f).join(format!("lantern in {}.txt", f.split(' ').next().unwrap())), "x").unwrap(); }
    let n = read(&d); assert_eq!(ask(&n, "lantern"), ["lantern in good.txt", "lantern in later.txt"]); assert_eq!(ask(&n, "bad"), ["bad (torn)"]); assert!(n.torn.len() == 1 && n.torn[0].ends_with("bad (torn)"));
    let h = d.join("home"); n.save(&h).unwrap(); assert_eq!(Names::load(&h, n.letter).unwrap().torn, n.torn); fs::rename(d.join("bad (torn)"), d.join("bad")).unwrap(); let m = read(&d); assert!(m.torn.is_empty() && ask(&m, "lantern in bad").len() == 1); m.save(&h).unwrap(); assert!(Names::load(&h, m.letter).unwrap().torn.is_empty() && !file(&h, m.letter).with_extension("torn").exists());
}
/// Against the plainest way of searching, with texts of every length and place.
#[test]
fn seeking_is_exact() {
    let mut x = 0x2545_f491_4f6c_dd1du64; let mut r = |n: u64| { x ^= x << 13; x ^= x >> 7; x ^= x << 17; x % n };
    for _ in 0..30_000 { let t: Vec<u8> = (0..r(90)).map(|_| b"aAbB.@[`{\xc3"[r(10) as usize]).collect(); let w: Vec<u8> = (0..1 + r(5)).map(|_| b"ab.@[`{\xc3"[r(8) as usize]).collect(); let mut v = vec![]; seek(&t, &w, &mut |p| { v.push(p); p + 1 }); let l = t.to_ascii_lowercase(); let real: Vec<usize> = (0..(l.len() + 1).saturating_sub(w.len())).filter(|i| l[*i..].starts_with(&w)).collect(); assert_eq!(v, real, "{t:?} {w:?}"); }
}
/// Everything that can happen to a folder, and the list has to say the same as the drive afterwards, by the journal alone.
#[test]
fn names_stay_fresh() {
    let d = made("fresh"); for i in 0..30 { for k in 0..20 { let p = d.join(format!("set {i}")).join("Deep"); fs::create_dir_all(&p).unwrap(); fs::write(p.join(format!("item {k}.txt")), "x").unwrap(); } }
    let mut n = read(&d); right(&n, &d); assert!(n.follows()); let go = |n: &mut Names| { let t = Instant::now(); let l = RwLock::new(std::mem::take(n)); let r = follow(&l).unwrap(); *n = l.into_inner().unwrap(); println!("{:.1} ms", t.elapsed().as_secs_f64() * 1e3); r };
    fs::write(d.join("set 1/new.png"), "x").unwrap(); fs::remove_file(d.join("set 2/Deep/item 3.txt")).unwrap(); fs::rename(d.join("set 3"), d.join("called anew")).unwrap(); go(&mut n); right(&n, &d); assert_eq!(ask(&n, "anew"), ["called anew"]); assert_eq!(n.find(&Ask { words: "anew\\ item".into(), ..Default::default() }).len(), 20);
    // Moved into another folder, a folder with things in it made, one deleted with everything in it, moved in from outside.
    fs::rename(d.join("set 4"), d.join("set 5/Deep/set 4")).unwrap(); fs::create_dir_all(d.join("a/b/c/d")).unwrap(); fs::write(d.join("a/b/c/d/deep.txt"), "x").unwrap(); fs::remove_dir_all(d.join("set 6")).unwrap(); let o = made("outside"); fs::create_dir_all(o.join("came/in")).unwrap(); fs::write(o.join("came/in/guest.txt"), "x").unwrap(); let _ = fs::rename(o.join("came"), d.join("came")); go(&mut n); right(&n, &d); assert_eq!(ask(&n, "guest"), ["guest.txt"]);
    // Out of the drive's part that is watched and back, twice the same name, larger.
    fs::rename(d.join("came"), o.join("came")).unwrap(); go(&mut n); right(&n, &d); assert!(ask(&n, "guest").is_empty()); fs::rename(o.join("came"), d.join("set 7/came")).unwrap(); fs::write(d.join("a/b/c/d/deep.txt"), vec![7; 5000]).unwrap(); go(&mut n); right(&n, &d); assert_eq!(ask(&n, "guest"), ["guest.txt"]); let i = n.find(&Ask { words: "deep.txt".into(), ..Default::default() })[0]; assert_eq!(n.size(i), 5000);
    // Many at once, by chance.
    let mut x = 88172645463325252u64; let mut r = |n: u64| { x ^= x << 13; x ^= x >> 7; x ^= x << 17; x % n };
    for round in 0..12 { for k in 0..60 { let mut t = vec![]; truth(&d, "", &mut t); let p = |s: &String| d.join(&s[1..]); let a = p(&t[r(t.len() as u64) as usize]); let b = p(&t[r(t.len() as u64) as usize]); match r(5) { 0 => { let _ = fs::remove_file(&a); } 1 => { let _ = fs::rename(&a, b.parent().unwrap().join(format!("r{round} {k}"))); } 2 => { let _ = fs::create_dir(a.parent().unwrap().join(format!("n{round} {k}"))); } 3 => { let _ = fs::write(a.parent().unwrap().join(format!("w{round} {k}.png")), "yy"); } _ => { if a.is_dir() && r(4) == 0 { let _ = fs::remove_dir_all(&a); } } } } go(&mut n); right(&n, &d); }
    assert!(n.voids > 0 && !n.littered(usize::MAX / 2)); if n.littered(0) { let mut q = n.anew(&crate::bin::home().join("tidy")).unwrap().unwrap(); right(&q, &d); assert!(q.voids == 0 && q.len() <= n.len()); fs::write(d.join("tidy.txt"), "x").unwrap(); go(&mut q); right(&q, &d); n = q; }
    // Kept and read back: the same, and it goes on from there.
    let h = crate::bin::home().join("kept"); n.save(&h).unwrap(); let mut m = Names::load(&h, n.letter).unwrap(); assert_eq!(all(&m), all(&n)); right(&m, &d); assert!(m.voids == 0 && m.follows()); fs::write(d.join("after.txt"), "x").unwrap(); go(&mut m); right(&m, &d); assert_eq!(ask(&m, "after"), ["after.txt"]);
    // Damaged in any place: never used.
    drop(m);
    let f = file(&h, n.letter); let good = fs::read(&f).unwrap(); for _ in 0..60 { let mut b = good.clone(); let i = r(b.len() as u64) as usize; b[i] ^= 1 << r(8); fs::write(&f, &b).unwrap(); assert!(Names::load(&h, n.letter).is_none()); } fs::write(&f, &good[..good.len() / 2]).unwrap(); assert!(Names::load(&h, n.letter).is_none()); fs::write(&f, b"").unwrap(); assert!(Names::load(&h, n.letter).is_none());
}
/// The kept list is used where it lies: what changes stays with whoever changed it, a newer one takes its place while the old one is still looked at, and nothing is left behind.
#[test]
fn used_where_it_lies() {
    let d = made("lies"); for i in 0..40 { fs::create_dir_all(d.join(format!("set {i}/deep"))).unwrap(); for k in 0..9 { fs::write(d.join(format!("set {i}/deep/item {k}.txt")), "x").unwrap(); } } let h = d.parent().unwrap().join("lies home"); let c = d.to_str().unwrap().chars().next().unwrap();
    let go = |n: Names| { let l = RwLock::new(n); follow(&l).unwrap(); l.into_inner().unwrap() }; let n = read(&d).anew(&h).unwrap().unwrap(); assert!(n.t.off.kept() == n.len() && n.t.off.len() == n.len()); let two = Names::load(&h, c).unwrap(); let bytes = fs::read(file(&h, c)).unwrap();
    // One of two that look into it goes on: sizes, a folder moved, new ones. The other and the file stay as they were.
    fs::write(d.join("set 1/deep/item 1.txt"), vec![1; 7000]).unwrap(); fs::rename(d.join("set 2"), d.join("set 3/set 2")).unwrap(); fs::create_dir_all(d.join("new/newer")).unwrap(); fs::write(d.join("new/newer/lantern.txt"), "x").unwrap(); let n = go(n); right(&n, &d); assert_eq!(ask(&n, "lantern"), ["lantern.txt"]); assert_eq!(ask(&n, "deep\\ item").len(), 360);
    assert!(ask(&two, "lantern").is_empty() && two.len() == 40 * 11 && fs::read(file(&h, c)).unwrap() == bytes); let i = two.find(&Ask { words: "item 1.txt".into(), ..Default::default() }); assert!(i.iter().all(|i| two.size(*i) == 1));
    assert!(fs::File::options().write(true).open(file(&h, c)).is_err());
    // Kept while both still look into the old one, several times, also by itself.
    let m = n.anew(&h).unwrap().unwrap(); right(&m, &d); right(&n, &d); assert_eq!(m.voids, 0); fs::remove_dir_all(d.join("set 5")).unwrap(); let m = go(m); right(&m, &d); m.save(&h).unwrap(); let k = Names::load(&h, c).unwrap(); right(&k, &d); assert_eq!(two.len(), 40 * 11);
    println!("{} old ones while in use", fs::read_dir(h.join("Names")).unwrap().count() - 1); drop((n, two, m)); k.save(&h).unwrap(); drop(k); kept::sweep(&file(&h, c)); assert_eq!(fs::read_dir(h.join("Names")).unwrap().count(), 1); right(&Names::load(&h, c).unwrap(), &d);
    // Everything gone, and an empty one.
    for i in fs::read_dir(&d).unwrap().flatten() { fs::remove_dir_all(i.path()).unwrap(); } let n = go(Names::load(&h, c).unwrap()); assert!(all(&n).is_empty()); let n = n.anew(&h).unwrap().unwrap(); assert!(n.len() == 0 && ask(&n, "item").is_empty()); fs::write(d.join("first.txt"), "x").unwrap(); let n = go(n); right(&n, &d); assert_eq!(ask(&n, "first"), ["first.txt"]);
}
/// A drive that keeps no journal, and one that has no numbers for its folders: found all the same, and known again only as long as it is the same drive.
#[test]
fn without_a_journal() {
    let d = made("stick"); for i in 0..30 { fs::create_dir_all(d.join(format!("set {i}/deep"))).unwrap(); fs::write(d.join(format!("set {i}/deep/item {i}.txt")), "x").unwrap(); } let h = d.join("home"); let mut n = read(&d); let c = n.letter;
    n.journal = 0; n.at = serial(c); let k = n.id.len() as u64; n.id = (1..=k).collect::<Vec<_>>().into(); n.made(); assert!(!n.follows() && follow(&RwLock::new(read(&d))).is_some()); let m = n.anew(&h).unwrap().unwrap(); assert_eq!(all(&m), all(&n)); assert_eq!(ask(&m, "deep\\ item 7").len(), 3); assert!(follow(&RwLock::new(m)).is_none());
    n.at += 1; n.save(&h).unwrap(); assert!(Names::load(&h, c).is_none()); n.at = 0; n.save(&h).unwrap(); assert!(Names::load(&h, c).is_none()); assert!(formatted(c).is_some() && serial(c) != 0);
}
/// How fast it is with very many. `cargo test --release many_names -- --ignored`
#[test]
#[ignore]
fn many_names() {
    let mut n = Names { letter: 'Q', ..Default::default() }; let words = ["harbour", "Lantern", "item", "写真", "report", "backup", "Texture", "sound", "map", "chapter"]; let ends = ["png", "txt", "uasset", "dll", "json", "jpg", "rs", "flac"]; let big = std::env::var_os("KAIDO_BIG").is_some(); let (all, dirs) = if big { (9_600_000u32, 1_200_000u32) } else { (5_000_000, 400_000) }; let mut x = 88172645463325252u64; let mut r = |n: u64| { x ^= x << 13; x ^= x >> 7; x ^= x << 17; x % n };
    let t = Instant::now(); for d in 0..dirs { n.id.push(d as u64 + 1); n.up.push(0); n.own.push(NONE); n.first.push(0); n.count.push(0); n.gone.push(false); }
    let mut kid = 1; for d in 0..dirs { n.first.set(d as usize, n.t.len() as u32); let c = all / dirs; for k in 0..c { let is = k < 4 && kid < dirs; let s = if is { format!("{} {}", words[r(10) as usize], kid) } else { format!("{} {} {}.{}", words[r(10) as usize], words[r(10) as usize], r(100_000), ends[r(8) as usize]) }; let u: Vec<u16> = s.encode_utf16().collect(); n.t.add(d, &Line { name: &u, id: 0, size: r(1 << 30), time: EPOCH + r(1 << 53) as i64, attr: if is { DIR } else { 32 }, tag: 0 }); if is { n.own.set(kid as usize, n.t.len() as u32 - 1); n.up.set(kid as usize, d); kid += 1; } } n.count.set(d as usize, c); }
    n.made(); println!("made {} in {:.1} s, {} MB of names", n.len(), t.elapsed().as_secs_f64(), n.t.text.len() >> 20); let h = crate::bin::home().join("kept"); let t = Instant::now(); n.save(&h).unwrap(); let s = t.elapsed(); let t = Instant::now(); let before = weight(); drop(n); let without = weight(); let n = Names::load(&h, 'Q').unwrap(); println!("in the memory {} MB, used where it lies {} MB", (before - without) >> 20, (weight().saturating_sub(without)) >> 20); println!("saved {:.2} s, read back {:.2} s, {} MB", s.as_secs_f64(), t.elapsed().as_secs_f64(), fs::metadata(file(&h, 'Q')).unwrap().len() >> 20);
    for (w, o) in [("h", Order::Best), ("ha", Order::Best), ("harbour", Order::Best), ("harbour 777", Order::Best), (".png", Order::Best), (".png", Order::Name), (".png", Order::Size), ("写真 .jpg", Order::Best), ("nothing like it", Order::Best), ("map\\ item 9", Order::Best)] { let a = Ask { words: w.into(), order: o, ..Default::default() }; let mut b = f64::MAX; let mut f = f64::MAX; let mut c = 0; for _ in 0..4 { let t = Instant::now(); c = n.find(&a).len(); f = f.min(t.elapsed().as_secs_f64()); let t = Instant::now(); let v = find(&[&n], &a); b = b.min(t.elapsed().as_secs_f64()); assert_eq!(v.len(), c); } println!("{w:16} {o:?}: {c} found, {:.1} ms, in order {:.1} ms", f * 1e3, b * 1e3); }
}
/// What this program alone takes of the memory.
fn weight() -> usize { extern "system" { fn K32GetProcessMemoryInfo(h: HANDLE, m: *mut u64, n: u32) -> i32; } let mut m = [0u64; 10]; m[0] = 80; unsafe { K32GetProcessMemoryInfo(windows_sys::Win32::System::Threading::GetCurrentProcess(), m.as_mut_ptr(), 80); } m[9] as usize }
/// Reads Windows' own folder, only to see how long a real one takes. Prints numbers only.
#[test]
#[ignore]
fn windows_names() { for h in std::env::var("KAIDO_HANDS").unwrap_or("4".into()).split(' ').map(|h| h.parse().unwrap()) { let t = Instant::now(); let n = Names::read('C', &std::env::var("KAIDO_LOOK").unwrap_or(r"C:\Windows".into()), &Walk::default(), h).unwrap(); println!("{h} hands: {} names, {} folders, {:.2} s", n.len(), n.id.len(), t.elapsed().as_secs_f64()); } }
/// A large folder of Windows (`KAIDO_LOOK`) against the plainest way of reading it. Only for the throwaway Windows; prints numbers only.
#[test]
#[ignore]
fn whole_drive() {
    assert_eq!(std::env::var("USERNAME").as_deref(), Ok("WDAGUtilityAccount"));
    fn plain(p: &Path, v: &mut HashSet<String>, shut: &mut HashSet<String>) { use std::os::windows::fs::MetadataExt; let Ok(l) = fs::read_dir(p) else { shut.insert(p.to_string_lossy().to_lowercase()); return }; for e in l.flatten() { let Ok(m) = e.metadata() else { continue }; if m.file_attributes() & OWN == OWN { continue; } let q = e.path(); v.insert(q.to_string_lossy().to_string()); if m.file_attributes() & (DIR | FILE_ATTRIBUTE_REPARSE_POINT) == DIR { plain(&q, v, shut); } } }
    let top = std::env::var("KAIDO_LOOK").unwrap(); let t = Instant::now(); let n = Names::read('C', &top, &Walk::default(), 8).unwrap(); let first = t.elapsed(); let (mut v, mut shut) = (HashSet::new(), HashSet::new()); let t = Instant::now(); plain(Path::new(&top), &mut v, &mut shut); let slow = t.elapsed();
    // What happened meanwhile, by the journal.
    let t = Instant::now(); let l = RwLock::new(n); follow(&l).unwrap(); let n = l.into_inner().unwrap(); let mine: HashSet<String> = (0..n.t.len() as u32).filter(|i| n.there(*i)).map(|i| format!("{}{}\\{}", top.trim_end_matches('\\'), n.folder(i)[2..].trim_end_matches('\\'), n.name(i))).collect(); let less = v.difference(&mine).count(); let more = mine.difference(&v).count();
    println!("{} names in {:.1} s, the plain way {} in {:.1} s; brought up to date in {:.0} ms; missing {less}, more {more}, {} folders shut", mine.len(), first.as_secs_f64(), v.len(), slow.as_secs_f64(), t.elapsed().as_secs_f64() * 1e3, shut.len()); for x in v.difference(&mine).take(6) { println!("missing {x}"); } for x in mine.difference(&v).take(6) { println!("more {x}"); }
}
/// How quickly a real drive is read, stopped after a while. Prints numbers only, keeps nothing.
#[test]
#[ignore]
fn how_quick() { let c = std::env::var("KAIDO_LOOK").unwrap(); let most: u64 = std::env::var("KAIDO_SECONDS").unwrap().parse().unwrap(); let hands: usize = std::env::var("KAIDO_HANDS").unwrap().parse().unwrap(); let w = Walk::default(); let t = Instant::now(); let over = AtomicBool::new(false); thread::scope(|s| { s.spawn(|| { for i in 1..=most * 10 { if over.load(Relaxed) { break; } thread::sleep(Duration::from_millis(100)); if i % 100 == 0 { println!("{} s: {}", i / 10, w.count.load(Relaxed)); } } w.stop.store(true, Relaxed); }); let r = Names::read(c.chars().next().unwrap(), &c, &w, hands); over.store(true, Relaxed); println!("{hands} hands {:?} {:.1} s, {}", r.as_ref().map(|n| (n.len(), n.id.len())).ok(), t.elapsed().as_secs_f64(), w.count.load(Relaxed)); if let Ok(n) = r { let (l, due, t) = (RwLock::new(n), 0, Instant::now()); let due = l.read().unwrap().due.len() + due; let f = follow(&l); println!("{due} folders heard of, {f:?}, caught up in {:.2} s", t.elapsed().as_secs_f64()); let t = Instant::now(); let f = follow(&l); println!("and again {f:?} {:.3} s", t.elapsed().as_secs_f64()); } }); }
/// Somebody looks while the list changes. Nothing may break, and nobody waits long.
#[test]
fn looked_at_while_it_changes() {
    let d = made("busy"); for i in 0..20 { fs::create_dir_all(d.join(format!("set {i}"))).unwrap(); fs::write(d.join(format!("set {i}/item.txt")), "x").unwrap(); } let l = RwLock::new(read(&d)); let over = AtomicBool::new(false);
    let worst = thread::scope(|s| { let looks = s.spawn(|| { let mut worst = Duration::ZERO; while !over.load(Relaxed) { let t = Instant::now(); let n = l.read().unwrap(); worst = worst.max(t.elapsed()); let a = Ask { words: "e".into(), ..Default::default() }; for (_, i) in find(&[&n], &a) { assert!(n.there(i)); let _ = (n.folder(i), n.name(i)); } drop(n); thread::sleep(Duration::from_micros(300)); } worst });
        for k in 0..25 { for i in 0..20 { let p = d.join(format!("set {i}")); match (i + k) % 4 { 0 => { let _ = fs::create_dir_all(p.join(format!("new {k}/deep/er"))); } 1 => { let _ = fs::write(p.join(format!("e {k}.png")), "x"); } 2 => { let _ = fs::remove_dir_all(p.join(format!("new {}", k.max(3) - 3))); } _ => { let _ = fs::rename(p.join(format!("e {}.png", k.max(1) - 1)), p.join(format!("called {k}"))); } } } follow(&l).unwrap(); right(&l.read().unwrap(), &d); } over.store(true, Relaxed); looks.join().unwrap() });
    println!("longest wait {:.1} ms", worst.as_secs_f64() * 1e3);
}
/// Files come and go while the first walk is on. Afterwards nothing is missing.
#[test]
fn changes_during_the_walk() {
    let d = made("meanwhile"); for i in 0..400 { fs::create_dir_all(d.join(format!("a{i}/b/c"))).unwrap(); } let over = AtomicBool::new(false);
    thread::scope(|s| { s.spawn(|| { let mut k = 0; while !over.load(Relaxed) { let p = d.join(format!("a{}/b", k * 37 % 400)); let _ = fs::write(p.join(format!("n{k}.txt")), "x"); let _ = fs::rename(p.join("c"), d.join(format!("moved {k}"))); if k % 5 == 0 { let _ = fs::remove_dir_all(d.join(format!("moved {}", k / 2))); } k += 1; } });
        for _ in 0..6 { let l = RwLock::new(read(&d)); over.load(Relaxed); follow(&l).unwrap(); assert!(l.read().unwrap().due.is_empty()); } over.store(true, Relaxed); });
    let mut n = read(&d); n.due.insert(n.id[1]); let v = RwLock::new(n); follow(&v).unwrap(); right(&v.read().unwrap(), &d);
    // So many changed folders that several threads read them.
    let l = RwLock::new(read(&d)); for i in 0..400 { for k in 0..2 { fs::create_dir_all(d.join(format!("a{i}/z{k}/y"))).unwrap(); } } { let mut n = l.write().unwrap(); let v: Vec<u64> = n.id.iter().copied().collect(); n.due.extend(v); } follow(&l).unwrap(); right(&l.read().unwrap(), &d); fs::remove_dir_all(d.join("a7")).unwrap(); follow(&l).unwrap(); right(&l.read().unwrap(), &d);
    // The same with the changes held back until after the walk, as the ear would hand them over.
    let n = read(&d); let l = RwLock::new(n); let one = l.read().unwrap().id[0]; fs::write(d.join("only heard.txt"), "x").unwrap(); { let mut n = l.write().unwrap(); let h = top_of(n.letter).ok().unwrap(); n.at = journal(&h).unwrap().NextUsn; n.due.insert(one); let home = d.join("home"); n.save(&home).unwrap(); let c = n.letter; assert!(Names::load(&home, c).is_none_or(|k| k.at == 0)); fs::remove_dir_all(&home).unwrap(); } follow(&l).unwrap(); right(&l.read().unwrap(), &d);
}
/// A list only goes with its own drive. If that can't be asked, nobody else's has come either.
#[test]
fn a_list_belongs_to_its_drive() {
    let d = made("whose"); let mut n = read(&d); let (c, id) = (n.letter, n.journal); assert!(id != 0 && n.belongs() && same_drive(c, id, 0) && !same_drive(c, id + 1, 0) && same_drive(c, 0, serial(c)) && !same_drive(c, 0, serial(c) + 1)); n.journal = id + 1; assert!(!n.belongs()); n.journal = 0; assert!(!n.belongs()); n.at = serial(c); assert!(n.belongs());
    let free = { let m = unsafe { windows_sys::Win32::Storage::FileSystem::GetLogicalDrives() }; ('D'..='Z').rev().find(|x| m >> (*x as u8 - b'A') & 1 == 0).unwrap() }; assert!(!same_drive(free, id, 0)); n.letter = free; n.journal = id; assert!(n.belongs());
}
/// Folders get other names and places while the first walk is on. What is in them is still found.
#[test]
fn folders_move_during_the_walk() {
    let d = made("wander"); for i in 0..600 { fs::create_dir_all(d.join(format!("a{i}/x/deep"))).unwrap(); fs::write(d.join(format!("a{i}/x/deep/note.txt")), "x").unwrap(); }
    for round in 0..6 { let over = AtomicBool::new(false); let l = thread::scope(|s| { s.spawn(|| { for i in (0..600).rev() { if over.load(Relaxed) { break; } let p = d.join(format!("a{i}")); let x = fs::read_dir(&p).unwrap().flatten().find(|e| e.file_name().to_string_lossy().starts_with('x')); if let Some(x) = x { let _ = fs::rename(x.path(), if i % 2 == 0 { p.join(format!("x {round}")) } else { d.join(format!("a{}", (i * 7 + round) % 600)).join(format!("x {round} {i}")) }); } } }); let l = RwLock::new(read(&d)); over.store(true, Relaxed); l }); follow(&l).unwrap(); right(&l.read().unwrap(), &d); }
}
/// What a walk costs, with so many at once. Only reads. KAIDO_LOOK: where. Prints numbers only.
#[test]
#[ignore]
fn what_a_walk_costs() {
    fn cpu() -> (f64, f64) { unsafe { let mut t: [FILETIME; 4] = std::mem::zeroed(); let [a, b, k, u] = &mut t; windows_sys::Win32::System::Threading::GetProcessTimes(windows_sys::Win32::System::Threading::GetCurrentProcess(), a, b, k, u); let s = |f: &FILETIME| ((f.dwHighDateTime as u64) << 32 | f.dwLowDateTime as u64) as f64 / 1e7; (s(k), s(u)) } }
    let top = std::env::var("KAIDO_LOOK").unwrap(); let c = top.chars().next().unwrap(); for how in std::env::var("KAIDO_WAYS").unwrap_or("p8,p4,p8,p4".into()).split(',') { let hands: usize = how[1..].parse().unwrap(); let (k, u) = cpu(); let t = Instant::now(); let n = Names::read(c, &top, &Walk::default(), hands).unwrap(); let (k2, u2) = cpu(); println!("{how}: {} names, {} folders, {:.2} s, processor {:.1} s in Windows, {:.1} s of its own", n.len(), n.id.len(), t.elapsed().as_secs_f64(), k2 - k, u2 - u); }
}
/// How far back the drives' journals reach. Prints numbers only.
#[test]
#[ignore]
fn how_far_back() { for c in ['C', 'D', 'E', 'F', 'G'] { if let Some(j) = top_of(c).ok().as_ref().and_then(journal) { println!("{c}: holds {} MB of {} MB at most, {} MB since it began", (j.NextUsn - j.FirstUsn) >> 20, j.MaximumSize >> 20, j.NextUsn >> 20); }
    if let Ok(h) = top_of(c) { if let Some(j) = journal(&h) { let t = Instant::now(); let mut at = j.FirstUsn; let v = since(&h, j.UsnJournalID, &mut at); println!("   all of it read in {:.0} ms: {:?} folders", t.elapsed().as_secs_f64() * 1e3, v.map(|v| v.len())); thread::sleep(Duration::from_secs(8)); if let Some(k) = journal(&h) { println!("   {} KB more in 8 s", (k.NextUsn - j.NextUsn) >> 10); } } } } }

#[test]
fn large_files_are_written_rarely() {
    let (gb, now) = (1u64 << 30, (7u64, 10i64 << 30)); let at = |g: i64| Some((7u64, g << 30));
    assert!(worth(None, now, gb, false), "nothing there"); assert!(worth(Some((6, 1)), now, gb, false), "another journal"); assert!(!worth(Some(now), now, gb, true), "just as new"); assert!(!worth(at(11), now, gb, true), "the other program was newer");
    assert!(!worth(Some((7, now.1 - 1000)), now, gb, false), "a little changed, and young"); assert!(worth(Some((7, now.1 - 1000)), now, gb, true), "a day old"); assert!(worth(at(9), now, gb, false), "the journal is about to drop its place"); assert!(worth(Some((7, 0)), now, gb, false), "couldn't go on from there");
}

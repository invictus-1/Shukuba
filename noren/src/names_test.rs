use super::*;
use std::{path::Path, time::Instant};

fn made(n: &str) -> PathBuf { let d = crate::home().join("ground").join(n); fs::create_dir_all(&d).unwrap(); d }
fn read(d: &Path) -> Names { let s = d.to_str().unwrap(); Names::read(s.chars().next().unwrap(), s, &Walk::default(), 4).unwrap() }
fn ask(n: &Names, w: &str) -> Vec<String> { let mut v: Vec<String> = n.find(&Ask { words: w.into(), ..Default::default() }).into_iter().map(|i| n.name(i).to_string()).collect(); v.sort(); v }
/// What is really there, read in the plainest way: name and the folder it is in.
fn truth(d: &Path, way: &str, v: &mut Vec<String>) { for e in fs::read_dir(d).unwrap() { let e = e.unwrap(); let n = e.file_name().to_string_lossy().to_string(); v.push(format!("{way}\\{n}")); if e.file_type().unwrap().is_dir() { truth(&e.path(), &format!("{way}\\{n}"), v); } } }
fn all(n: &Names) -> Vec<String> { let mut v: Vec<String> = (0..n.t.len() as u32).filter(|i| n.there(*i)).map(|i| format!("{}\\{}", n.folder(i)[2..].trim_end_matches('\\'), n.name(i))).collect(); v.sort(); v }
fn right(n: &Names, d: &Path) { let mut t = vec![]; truth(d, "", &mut t); t.sort(); let a = all(n); if a != t { panic!("only in the list: {:?}, missing: {:?}", a.iter().filter(|x| t.binary_search(x).is_err()).take(5).collect::<Vec<_>>(), t.iter().filter(|x| a.binary_search(x).is_err()).take(5).collect::<Vec<_>>()); } }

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
/// Against the plainest way of searching, with texts of every length and place.
#[test]
fn seeking_is_exact() {
    let mut x = 0x2545_f491_4f6c_dd1du64; let mut r = |n: u64| { x ^= x << 13; x ^= x >> 7; x ^= x << 17; x % n };
    for _ in 0..30_000 { let t: Vec<u8> = (0..r(90)).map(|_| b"aAbB.@[`{\xc3"[r(10) as usize]).collect(); let w: Vec<u8> = (0..1 + r(5)).map(|_| b"ab.@[`{\xc3"[r(8) as usize]).collect(); let mut v = vec![]; seek(&t, &w, &mut |p| { v.push(p); p + 1 }); let l = t.to_ascii_lowercase(); let real: Vec<usize> = (0..(l.len() + 1).saturating_sub(w.len())).filter(|i| l[*i..].starts_with(&w)).collect(); assert_eq!(v, real, "{t:?} {w:?}"); }
}
/// Nobody searches for a long time, and Windows' journal doesn't reach back any more: what was noted meanwhile is enough.
#[test]
fn heard_while_nobody_searched() {
    let d = made("heard"); for i in 0..20 { fs::create_dir_all(d.join(format!("set {i}/Deep"))).unwrap(); fs::write(d.join(format!("set {i}/Deep/item.txt")), "x").unwrap(); }
    let (lists, home) = (crate::home().join("heard lists"), crate::home().join("heard notes")); let n = read(&d); n.save(&lists).unwrap(); let c = n.letter; let first = n.at;
    let mut e = crate::ear::Trial::new(); e.round(&lists, &home); assert!(crate::ear::noted(&home, c, n.journal, first).is_some(), "the first round is written down");
    fs::write(d.join("set 1/later.txt"), "x").unwrap(); fs::remove_dir_all(d.join("set 2")).unwrap(); fs::rename(d.join("set 3"), d.join("called anew")).unwrap(); assert!(e.round(&lists, &home) > 0); e.end(&home);
    // As if the journal began after that: only the notes know of it.
    let (dirs, at) = crate::ear::noted(&home, c, n.journal, first).unwrap(); assert!(!dirs.is_empty() && at > first); let mut m = Names::load(&lists, c).unwrap(); m.hear(&home); assert_eq!(m.at, at); let l = RwLock::new(m); follow(&l).unwrap(); let m = l.into_inner().unwrap(); right(&m, &d); assert_eq!(ask(&m, "later"), ["later.txt"]);
    // Started again it goes on from its notes. A newer list: what is noted begins anew.
    let mut e = crate::ear::Trial::new(); e.round(&lists, &home); m.save(&lists).unwrap(); e.round(&lists, &home); e.end(&home); assert!(crate::ear::noted(&home, c, m.journal, first).is_none() && crate::ear::noted(&home, c, m.journal, m.at).is_some());
    // Something was missed: nothing is told rather than something wrong. The next list helps.
    e.missed(); e.round(&lists, &home); assert!(crate::ear::noted(&home, c, m.journal, m.at).is_none()); let n = read(&d); n.save(&lists).unwrap(); e.round(&lists, &home); assert!(crate::ear::noted(&home, c, n.journal, n.at).is_some());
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
    assert!(n.voids > 0 && n.tidied(usize::MAX / 2).is_none()); let q = n.tidied(0); if n.voids * 3 >= n.len() { let mut q = q.unwrap(); right(&q, &d); assert_eq!(q.voids, 0); fs::write(d.join("tidy.txt"), "x").unwrap(); go(&mut q); right(&q, &d); n = q; }
    // Kept and read back: the same, and it goes on from there.
    let h = crate::home().join("kept"); n.save(&h).unwrap(); let mut m = Names::load(&h, n.letter).unwrap(); assert_eq!(all(&m), all(&n)); right(&m, &d); assert!(m.voids == 0 && m.follows()); fs::write(d.join("after.txt"), "x").unwrap(); go(&mut m); right(&m, &d); assert_eq!(ask(&m, "after"), ["after.txt"]);
    // Damaged in any place: never used.
    let f = file(&h, n.letter); let good = fs::read(&f).unwrap(); for _ in 0..60 { let mut b = good.clone(); let i = r(b.len() as u64) as usize; b[i] ^= 1 << r(8); fs::write(&f, &b).unwrap(); assert!(Names::load(&h, n.letter).is_none()); } fs::write(&f, &good[..good.len() / 2]).unwrap(); assert!(Names::load(&h, n.letter).is_none()); fs::write(&f, b"").unwrap(); assert!(Names::load(&h, n.letter).is_none());
}
/// How fast it is with very many. `cargo test --release many_names -- --ignored`
#[test]
#[ignore]
fn many_names() {
    let mut n = Names { letter: 'Q', ..Default::default() }; let words = ["harbour", "Lantern", "item", "写真", "report", "backup", "Texture", "sound", "map", "chapter"]; let ends = ["png", "txt", "uasset", "dll", "json", "jpg", "rs", "flac"]; let all = 5_000_000u32; let dirs = 400_000u32; let mut x = 88172645463325252u64; let mut r = |n: u64| { x ^= x << 13; x ^= x >> 7; x ^= x << 17; x % n };
    let t = Instant::now(); for d in 0..dirs { n.id.push(d as u64 + 1); n.up.push(0); n.own.push(NONE); n.first.push(0); n.count.push(0); n.gone.push(false); }
    let mut kid = 1; for d in 0..dirs { n.first[d as usize] = n.t.len() as u32; let c = all / dirs; for k in 0..c { let is = k == 0 && kid < dirs; let s = if is { format!("{} {}", words[r(10) as usize], kid) } else { format!("{} {} {}.{}", words[r(10) as usize], words[r(10) as usize], r(100_000), ends[r(8) as usize]) }; let u: Vec<u16> = s.encode_utf16().collect(); n.t.add(d, &Line { name: &u, id: 0, size: r(1 << 30), time: EPOCH + r(1 << 53) as i64, attr: if is { DIR } else { 32 }, tag: 0 }); if is { n.own[kid as usize] = n.t.len() as u32 - 1; n.up[kid as usize] = kid / 8; kid += 1; } } n.count[d as usize] = c; }
    n.made(); println!("made {} in {:.1} s, {} MB of names", n.len(), t.elapsed().as_secs_f64(), n.t.text.len() >> 20); let h = crate::home().join("kept"); let t = Instant::now(); n.save(&h).unwrap(); let s = t.elapsed(); let t = Instant::now(); let n = Names::load(&h, 'Q').unwrap(); println!("saved {:.2} s, read back {:.2} s, {} MB", s.as_secs_f64(), t.elapsed().as_secs_f64(), fs::metadata(file(&h, 'Q')).unwrap().len() >> 20);
    for w in ["ha", "har", "harbour", "harbour 777", "it", "写真 .jpg", "nothing like it", "e"] { let a = Ask { words: w.into(), ..Default::default() }; let mut b = vec![]; let mut c = 0; for _ in 0..12 { let t = Instant::now(); let (v, k) = best(&[&n], &a, 60); b.push(t.elapsed().as_secs_f64() * 1e3); c = k; assert_eq!(v[..], find(&[&n], &a)[..v.len()]); assert_eq!(v.len(), k.min(60)); } b.sort_by(f64::total_cmp); println!("{w:16}: {c} found, the best 60 in {:.1} ms, slowest {:.1}", b[6], b[11]); }
    if std::env::var_os("NOREN_SHORT").is_some() { return; }
    for (w, o) in [("h", Order::Best), ("ha", Order::Best), ("harbour", Order::Best), ("harbour 777", Order::Best), (".png", Order::Best), (".png", Order::Name), (".png", Order::Size), ("写真 .jpg", Order::Best), ("nothing like it", Order::Best), ("map\\ item 9", Order::Best)] { let a = Ask { words: w.into(), order: o, ..Default::default() }; let mut b = f64::MAX; let mut f = f64::MAX; let mut c = 0; for _ in 0..4 { let t = Instant::now(); c = n.find(&a).len(); f = f.min(t.elapsed().as_secs_f64()); let t = Instant::now(); let v = find(&[&n], &a); b = b.min(t.elapsed().as_secs_f64()); assert_eq!(v.len(), c); } println!("{w:16} {o:?}: {c} found, {:.1} ms, in order {:.1} ms", f * 1e3, b * 1e3); }
}
/// Reads Windows' own folder, only to see how long a real one takes. Prints numbers only.
#[test]
#[ignore]
fn windows_names() { for h in std::env::var("NOREN_HANDS").unwrap_or("4".into()).split(' ').map(|h| h.parse().unwrap()) { let t = Instant::now(); let n = Names::read('C', &std::env::var("NOREN_LOOK").unwrap_or(r"C:\Windows".into()), &Walk::default(), h).unwrap(); println!("{h} hands: {} names, {} folders, {:.2} s", n.len(), n.id.len(), t.elapsed().as_secs_f64()); } }
/// A large folder of Windows (`NOREN_LOOK`) against the plainest way of reading it. Only for the throwaway Windows; prints numbers only.
#[test]
#[ignore]
fn whole_drive() {
    assert_eq!(std::env::var("USERNAME").as_deref(), Ok("WDAGUtilityAccount"));
    fn plain(p: &Path, v: &mut HashSet<String>, shut: &mut HashSet<String>) { use std::os::windows::fs::MetadataExt; let Ok(l) = fs::read_dir(p) else { shut.insert(p.to_string_lossy().to_lowercase()); return }; for e in l.flatten() { let Ok(m) = e.metadata() else { continue }; if m.file_attributes() & OWN == OWN { continue; } let q = e.path(); v.insert(q.to_string_lossy().to_string()); if m.file_attributes() & (DIR | FILE_ATTRIBUTE_REPARSE_POINT) == DIR { plain(&q, v, shut); } } }
    let top = std::env::var("NOREN_LOOK").unwrap(); let t = Instant::now(); let n = Names::read('C', &top, &Walk::default(), 8).unwrap(); let first = t.elapsed(); let (mut v, mut shut) = (HashSet::new(), HashSet::new()); let t = Instant::now(); plain(Path::new(&top), &mut v, &mut shut); let slow = t.elapsed();
    // What happened meanwhile, by the journal.
    let t = Instant::now(); let l = RwLock::new(n); follow(&l).unwrap(); let n = l.into_inner().unwrap(); let mine: HashSet<String> = (0..n.t.len() as u32).filter(|i| n.there(*i)).map(|i| format!("{}{}\\{}", top.trim_end_matches('\\'), n.folder(i)[2..].trim_end_matches('\\'), n.name(i))).collect(); let less = v.difference(&mine).count(); let more = mine.difference(&v).count();
    println!("{} names in {:.1} s, the plain way {} in {:.1} s; brought up to date in {:.0} ms; missing {less}, more {more}, {} folders shut", mine.len(), first.as_secs_f64(), v.len(), slow.as_secs_f64(), t.elapsed().as_secs_f64() * 1e3, shut.len()); for x in v.difference(&mine).take(6) { println!("missing {x}"); } for x in mine.difference(&v).take(6) { println!("more {x}"); }
}
/// How quickly a real drive is read, stopped after a while. Prints numbers only, keeps nothing.
#[test]
#[ignore]
fn how_quick() { let c = std::env::var("NOREN_LOOK").unwrap(); let most: u64 = std::env::var("NOREN_SECONDS").unwrap().parse().unwrap(); let hands: usize = std::env::var("NOREN_HANDS").unwrap().parse().unwrap(); let w = Walk::default(); let t = Instant::now(); let over = AtomicBool::new(false); thread::scope(|s| { s.spawn(|| { for i in 1..=most * 10 { if over.load(Relaxed) { break; } thread::sleep(Duration::from_millis(100)); if i % 100 == 0 { println!("{} s: {}", i / 10, w.count.load(Relaxed)); } } w.stop.store(true, Relaxed); }); let r = Names::read(c.chars().next().unwrap(), &c, &w, hands); over.store(true, Relaxed); println!("{hands} hands {:?} {:.1} s, {}", r.as_ref().map(|n| (n.len(), n.id.len())).ok(), t.elapsed().as_secs_f64(), w.count.load(Relaxed)); if let Ok(n) = r { let (l, due, t) = (RwLock::new(n), 0, Instant::now()); let due = l.read().unwrap().due.len() + due; let f = follow(&l); println!("{due} folders heard of, {f:?}, caught up in {:.2} s", t.elapsed().as_secs_f64()); let t = Instant::now(); let f = follow(&l); println!("and again {f:?} {:.3} s", t.elapsed().as_secs_f64()); } }); }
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
    let l = RwLock::new(read(&d)); for i in 0..400 { for k in 0..2 { fs::create_dir_all(d.join(format!("a{i}/z{k}/y"))).unwrap(); } } { let mut n = l.write().unwrap(); let v: Vec<u64> = n.id.clone(); n.due.extend(v); } follow(&l).unwrap(); right(&l.read().unwrap(), &d); fs::remove_dir_all(d.join("a7")).unwrap(); follow(&l).unwrap(); right(&l.read().unwrap(), &d);
    // The same with the changes held back until after the walk, as the ear would hand them over.
    let n = read(&d); let l = RwLock::new(n); let one = l.read().unwrap().id[0]; fs::write(d.join("only heard.txt"), "x").unwrap(); { let mut n = l.write().unwrap(); let h = top_of(n.letter).ok().unwrap(); n.at = journal(&h).unwrap().NextUsn; n.due.insert(one); let home = d.join("home"); n.save(&home).unwrap(); let c = n.letter; assert!(Names::load(&home, c).is_none_or(|k| k.at == 0)); fs::remove_dir_all(&home).unwrap(); } follow(&l).unwrap(); right(&l.read().unwrap(), &d);
}

#[test]
fn large_files_are_written_rarely() {
    let (gb, now) = (1u64 << 30, (7u64, 10i64 << 30)); let at = |g: i64| Some((7u64, g << 30));
    assert!(worth(None, now, gb, false), "nothing there"); assert!(worth(Some((6, 1)), now, gb, false), "another journal"); assert!(!worth(Some(now), now, gb, true), "just as new"); assert!(!worth(at(11), now, gb, true), "the other program was newer");
    assert!(!worth(Some((7, now.1 - 1000)), now, gb, false), "a little changed, and young"); assert!(worth(Some((7, now.1 - 1000)), now, gb, true), "a day old"); assert!(worth(at(9), now, gb, false), "the journal is about to drop its place"); assert!(worth(Some((7, 0)), now, gb, false), "couldn't go on from there");
}
#[test]
fn what_can_not_go_on_replaces_nothing() {
    let d = crate::home().join("two writers"); fs::create_dir_all(d.join("Names")).unwrap(); let mut n = Names { letter: 'Z', journal: 5, at: 900, id: vec![1], up: vec![0], own: vec![NONE], first: vec![0], count: vec![0], gone: vec![false], ..Default::default() }; n.made();
    n.due.insert(9); assert!(n.save_new(&d), "nothing there yet"); assert_eq!(kept_at(&d, 'Z'), Some((5, 0)), "says itself that it can't go on"); n.due.clear(); assert!(n.save_new(&d)); assert_eq!(kept_at(&d, 'Z'), Some((5, 900))); assert_eq!(kept_at(&d, 'Y'), None);
    let before = fs::read(file(&d, 'Z')).unwrap(); n.at = 950; n.due.insert(9); assert!(!n.save_new(&d)); n.changed.store(true, Relaxed); assert!(!n.save_again(&d, true), "something is still due"); n.due.clear(); n.journal = 0; assert!(!n.save_again(&d, true), "no journal"); assert_eq!(fs::read(file(&d, 'Z')).unwrap(), before);
    // Somebody holds the file: ours is given up, and nothing half finished stays.
    { use std::os::windows::fs::OpenOptionsExt; n.journal = 5; let _h = fs::OpenOptions::new().read(true).share_mode(1).open(file(&d, 'Z')).unwrap(); assert!(!n.save_new(&d)); } assert_eq!(fs::read(file(&d, 'Z')).unwrap(), before); assert_eq!(fs::read_dir(d.join("Names")).unwrap().count(), 1);
}

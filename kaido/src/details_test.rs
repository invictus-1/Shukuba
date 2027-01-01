//! The box at the mouse, the panel and Properties: what they say of each kind, and that they stay out of the way. The samples are made up.
use crate::{app::*, like::{self, K}, safe_test::ground};
use std::{fs, path::Path, sync::{atomic::Ordering::*, Arc}, time::{Duration, Instant}};

fn calm(a: &mut App) { let t = Instant::now(); let mut quiet = Instant::now(); while quiet.elapsed() < Duration::from_millis(250) { if a.news() | a.work.busy() | a.pics.busy() | a.facts.busy() | a.waits.is_some() { quiet = Instant::now(); } assert!(t.elapsed() < Duration::from_secs(60), "never calm"); std::thread::sleep(Duration::from_millis(2)); } }
fn shot(a: &mut App, d: &Path, n: &str) { a.draw(1180, 760); calm(a); a.draw(1180, 760); a.cv.png(&d.join(format!("{n}.png"))); }
fn place(a: &mut App, w: &Act) -> (i32, i32) { a.draw(1180, 760); let r = a.hits.iter().rev().find(|h| h.1 == *w).unwrap_or_else(|| panic!("no {w:?}")).0; (r.x + 60.min(r.w / 2), r.y + r.h / 2) }
fn row(a: &App, n: &str) -> usize { a.shown.iter().position(|i| a.rows[*i as usize].name == n).unwrap_or_else(|| panic!("no row {n}")) }
fn town(d: &Path) {
    for (n, b) in [("Evening.jpg", &include_bytes!("../samples/photo.jpg")[..]), ("Low tide.mp3", include_bytes!("../samples/song.mp3")), ("Quay.mp4", include_bytes!("../samples/film.mp4")), ("Tides.pdf", include_bytes!("../samples/paper.pdf")), ("Letter.docx", include_bytes!("../samples/letter.docx"))] { fs::write(d.join(n), b).unwrap(); }
    fs::write(d.join("Notes.txt"), "Low water at six.\r\nHigh water at noon.\r\n").unwrap(); fs::write(d.join("Map.url"), "[InternetShortcut]\r\nURL=https://harbour.example/map\r\n").unwrap();
    fs::copy(Path::new(&std::env::var("SystemRoot").unwrap()).join(r"System32\notepad.exe"), d.join("Pad.exe")).unwrap(); fs::write(d.join("Pad.exe:Zone.Identifier"), "[ZoneTransfer]\r\nZoneId=3\r\nHostUrl=https://harbour.example/files/pad.exe?who=me\r\n").unwrap();
    for (n, k) in [(r"Boats\One", 3), (r"Boats\Two", 5)] { fs::create_dir_all(d.join(n)).unwrap(); for i in 0..k { fs::write(d.join(n).join(format!("boat {i}.bin")), vec![1u8; 1000 * (i + 1)]).unwrap(); } }
    // Two files in an archive, as plain as it can be.
    let mut z: Vec<u8> = vec![]; let mut c: Vec<u8> = vec![]; for (n, k) in [("rope.txt", 300u32), ("nets/net.txt", 900)] { let at = z.len() as u32; let s = |v: &mut Vec<u8>, m: bool| { v.extend(if m { &b"PK\x01\x02\x14\0"[..] } else { b"PK\x03\x04" }); v.extend([20u8, 0, 0, 0, 0, 0, 0, 0, 0x21, 0x5c]); v.extend(0u32.to_le_bytes()); v.extend(k.to_le_bytes()); v.extend(k.to_le_bytes()); v.extend((n.len() as u16).to_le_bytes()); v.extend([0, 0]); }; s(&mut z, false); z.extend(n.as_bytes()); z.extend(vec![b'x'; k as usize]); s(&mut c, true); c.extend([0u8; 10]); c.extend(at.to_le_bytes()); c.extend(n.as_bytes()); }
    let at = z.len() as u32; z.extend(&c); z.extend(b"PK\x05\x06\0\0\0\0\x02\0\x02\0"); z.extend((c.len() as u32).to_le_bytes()); z.extend(at.to_le_bytes()); z.extend([0, 0]); fs::write(d.join("Old.zip"), z).unwrap();
}
fn new(d: &Path) -> App { crate::theme::load(); let mut a = App::new(Arc::new(|| {}), 1.0); a.places = vec![("Desktop", d.to_str().unwrap().into())]; a.go(d.to_str().unwrap()); calm(&mut a); a.draw(1180, 760); a }
fn end(mut a: App) { a.leaves(); a.work.end(); a.pics.end(); a.facts.end(); }
/// All of Properties for one file, as text.
fn told(a: &mut App, n: &str) -> String {
    let i = row(a, n); a.key(Key::Escape, Mods::default()); a.act(Act::Row(i), Mods::default()); a.act(Act::Props, Mods::default()); let t = Instant::now(); while a.alive() { assert!(t.elapsed().as_secs() < 30); a.news(); std::thread::sleep(Duration::from_millis(2)); } for _ in 0..3 { a.draw(1180, 760); calm(a); }
    let mut s = String::new(); for (h, r) in a.props_rows().unwrap() { if let Some(h) = h { s += &format!("[{h}]\n"); } for r in r { s += &format!("{}={}\n", r.0, r.1); } } s
}

#[test]
fn what_each_kind_has_to_tell() {
    let (_g, d) = ground("Details"); let out = d.parent().unwrap().parent().unwrap().join("shots"); fs::create_dir_all(&out).unwrap(); town(&d); let mut a = new(&d);
    for (n, want) in [
        ("Evening.jpg", vec!["[Picture]", "Dimensions=1600 × 1066 pixels (1.7 megapixels)", "Taken=", "2026", "Resolution=300 dpi", "[Camera]", "Camera=Harbour Works HW-5", "Exposure=1/250 s, f/2.8, ISO 200", "Focal length=35 mm (like 52 mm on full frame)", "Exposure bias=−0.7 EV", "It didn't fire", "Where=10.50000, 20.25000", "Altitude=12 m", "[Times]", "Made=", "Full path="]),
        ("Low tide.mp3", vec!["[Sound]", "Title=Low tide", "Artist=The Ferrymen", "Album=Harbour songs", "Length=0:12", "Genre=Folk", "Track=3", "Year=2026", "MP3", "44.1 kHz", "stereo"]),
        ("Quay.mp4", vec!["[Video]", "Title=Evening at the quay", "Length=0:05", "1280 × 720 pixels", "H.264", "30 frames a second", "AAC", "mono"]),
        ("Tides.pdf", vec!["[Document]", "Title=Tides of the harbour", "Author=A. Keeper", "Pages=3"]), ("Letter.docx", vec!["Title=Letter to the harbour office", "Author=A. Keeper", "Last changed by=B. Pilot", "Pages=4", "Words=812", "Written=", "2026", "Company=Harbour Works"]),
        ("Notes.txt", vec!["[Text]", "Lines=2", "Words=8", "Line ends=Windows (CRLF)", "ASCII"]), ("Map.url", vec!["Leads to=https://harbour.example/map"]),
        ("Pad.exe", vec!["[Program]", "Version=", "By=Microsoft", "For=64-bit Windows", "Signature=Microsoft", "and it holds", "Came from=the internet: harbour.example"]), ("Old.zip", vec!["Holds=2 files", "Unpacked=1.17 KB", "Biggest=net.txt (900 B)"]),
        ("Boats", vec!["Kind=Folder", "Holds=8 files in 2 folders", "Biggest=", "Newest=", "Made="]) ] {
        let s = told(&mut a, n); for w in want { assert!(s.contains(w), "{n}: no {w:?} in\n{s}"); } assert!(s.lines().filter(|l| l.starts_with("Changed=")).count() == 1, "{s}"); println!("{n}: {} lines", s.lines().count()); shot(&mut a, &out, &format!("d1 properties {n}"));
    }
    end(a);
}

#[test]
fn properties_roll_copy_and_check() {
    let (_g, d) = ground("Sums"); let out = d.parent().unwrap().parent().unwrap().join("shots"); fs::create_dir_all(&out).unwrap(); town(&d); let mut a = new(&d); let none = Mods::default(); told(&mut a, "Evening.jpg");
    // The wheel and the keys roll it, and it stays open. A small window still has its buttons.
    a.draw(900, 420); let t = |a: &App| a.hits.iter().find(|h| matches!(h.1, Act::Fact(_))).map(|h| h.1.clone()); let first = t(&a); a.wheel(-9); a.draw(900, 420); assert!(t(&a) != first && a.props.is_some()); a.cv.png(&out.join("d2 rolled.png")); a.key(Key::Home, none); a.draw(900, 420); assert_eq!(t(&a), first); a.key(Key::End, none); a.draw(900, 420); assert!(a.props.is_some()); for w in [Act::Shut, Act::Checks, Act::FactsAll] { assert!(a.hits.iter().any(|h| h.1 == w), "{w:?}"); }
    // A click copies one value, Ctrl + C all of them.
    a.key(Key::Home, none); let p = place(&mut a, &Act::Fact(0)); a.press(p.0, p.1, none, false); let one = a.copy.take().unwrap(); assert!(!one.is_empty() && !one.contains('\n') && a.props.is_some()); a.copied(true); a.key(Key::Letter('C'), Mods { ctrl: true, ..none }); let all = a.copy.take().unwrap(); assert!(all.contains("Harbour Works HW-5") && all.contains(&one) && all.contains("\n\nCamera\n")); a.copied(true);
    // The checksums, and the one from the clipboard.
    let p = place(&mut a, &Act::Checks); a.press(p.0, p.1, none, false); let t = Instant::now(); while !a.props.as_ref().unwrap().sums.as_ref().unwrap().over.load(Acquire) || !std::mem::take(&mut a.wants_text) { a.alive(); assert!(t.elapsed().as_secs() < 20); std::thread::sleep(Duration::from_millis(2)); }
    let v = a.props.as_ref().unwrap().sums.as_ref().unwrap().out.lock().unwrap().clone().unwrap(); let f = fs::read(d.join("Evening.jpg")).unwrap(); for (k, s) in &v { let mut h = hikyaku::hash::hasher(k, false); h.update(&f); assert_eq!(h.finish().to_lowercase(), *s); } assert_eq!(v.iter().map(|v| v.1.len()).collect::<Vec<_>>(), [64, 40, 32, 64]);
    let says = |a: &mut App| a.props_rows().unwrap().into_iter().flat_map(|s| s.1).find(|r| r.0.starts_with("Compare")).unwrap(); a.compare("nothing of the kind"); assert!(says(&mut a).1.starts_with("Copy the one")); a.compare(&format!("SHA256: {}", v[0].1.to_uppercase())); assert!(says(&mut a).1.contains("(SHA-256)") && !says(&mut a).2); a.draw(1180, 760); shot(&mut a, &out, "d3 checksums"); a.compare(&"0".repeat(64)); assert!(says(&mut a).2); shot(&mut a, &out, "d4 another one");
    a.key(Key::Escape, none); assert!(a.props.is_none()); end(a);
}

#[test]
fn a_box_at_the_mouse() {
    let (_g, d) = ground("Hover"); let out = d.parent().unwrap().parent().unwrap().join("shots"); fs::create_dir_all(&out).unwrap(); town(&d); let mut a = new(&d); let none = Mods::default(); like::set(K::Hover, 0);
    let rest = |a: &mut App, p: (i32, i32), ms: u64| { let t = Instant::now(); a.moved(p.0, p.1); while t.elapsed() < Duration::from_millis(ms) { a.news(); a.alive(); std::thread::sleep(Duration::from_millis(15)); } a.hover.shown };
    for (i, n) in ["Evening.jpg", "Low tide.mp3", "Quay.mp4", "Boats", "Pad.exe", "Old.zip"].iter().enumerate() { let w = Act::Row(row(&a, n)); let p = place(&mut a, &w); assert!(!rest(&mut a, p, 300), "too soon"); assert!(rest(&mut a, p, 1100), "{n}: never came"); a.draw(1180, 760); a.cv.png(&out.join(format!("d5 box {i}.png"))); assert!(!a.moved(p.0 + 2, p.1) && a.hover.shown, "a shaking hand"); assert!(a.moved(p.0 + 9, p.1) && !a.hover.shown); }
    // A key, the wheel, a button, a menu and the setting: each of them ends it, and it only comes back after a movement.
    let w = Act::Row(row(&a, "Notes.txt")); let p = place(&mut a, &w); for k in 0..4 { assert!(rest(&mut a, (p.0 + k, p.1 + 4 * (k % 2)), 1300), "{k}: page {:?}, menu {}, question {}, look {}, naming {}, grip {}, under {:?}, thing {}", a.page, a.menu.is_some(), a.question.is_some(), a.look.is_some(), a.naming.is_some(), a.grip.is_some(), a.hot, a.hover.thing.is_some()); match k { 0 => a.key(Key::Down, none), 1 => a.wheel(-1), 2 => a.press(p.0, p.1, none, false), _ => a.context(p.0, p.1) } assert!(!a.hover.shown, "{k}"); a.release(); let q = a.mouse; assert!(!rest(&mut a, q, 900), "{k} came back"); a.menu = None; a.key(Key::Escape, none); a.draw(1180, 760); a.moved(700, 700); }
    like::set(K::Hover, 1); assert!(!rest(&mut a, p, 1300)); like::set(K::Hover, 0);
    // At the edge of the window it stays inside, large pictures have it too, and so does the other half.
    a.act(Act::View(View::Large), none); calm(&mut a); let w = Act::Row(row(&a, "Evening.jpg")); let p = place(&mut a, &w); assert!(rest(&mut a, p, 1300)); a.draw(1180, 760); a.cv.png(&out.join("d6 box large.png")); a.cv.set_scale(1.5); a.draw(1180, 760); a.cv.png(&out.join("d7 box 150.png")); a.cv.set_scale(1.0); end(a);
}

#[test]
fn the_panel_tells_more() {
    let (_g, d) = ground("Panel"); let out = d.parent().unwrap().parent().unwrap().join("shots"); fs::create_dir_all(&out).unwrap(); town(&d); let mut a = new(&d); let none = Mods::default(); like::set(K::Panel, 1);
    for (i, n) in ["Evening.jpg", "Low tide.mp3", "Quay.mp4", "Boats", "Pad.exe", "Letter.docx"].iter().enumerate() { let r = row(&a, n); a.act(Act::Row(r), none); shot(&mut a, &out, &format!("d8 panel {i}")); } let r = row(&a, "Evening.jpg"); a.act(Act::Row(r), none); a.draw(1180, 420); calm(&mut a); a.draw(1180, 420); let (b, _, most) = a.panel_low; assert!(most > 0); a.moved(b.x + 5, b.y + 5); for _ in 0..3 { a.wheel(-1); } assert_eq!(a.panel_low.1, 3.min(most)); a.draw(1180, 420); a.cv.png(&out.join("d9 panel rolled.png"));
    a.key(Key::Escape, none); shot(&mut a, &out, "d9 panel folder"); a.key(Key::Letter('A'), Mods { ctrl: true, ..none }); shot(&mut a, &out, "d9 panel all"); end(a);
}

/// A copy of the suite's folder can go, after a question of its own. Played with a folder that only has to look like it: nothing is deleted here.
#[test]
fn the_suites_folder_is_asked_about() {
    let (_g, d) = ground("Suite"); let out = d.parent().unwrap().parent().unwrap().join("shots"); fs::create_dir_all(&out).unwrap(); let n = "生活 Suite"; fs::create_dir_all(d.join(n).join("Zakki")).unwrap(); fs::write(d.join(n).join("Zakki").join("a.txt"), "made up").unwrap(); let mut a = new(&d); let none = Mods::default(); like::set(K::Ask, 1);
    // As it is called only directly on a drive, the question is put by hand, on a drive that isn't there.
    let i = row(&a, n); a.act(Act::Row(i), none); let (t, done) = (Arc::new(crate::safe::Tally::default()), Arc::new(std::sync::atomic::AtomicBool::new(true))); t.files.store(123_456, Relaxed); t.bytes.store(30 << 30, Relaxed); let q = crate::bin::Item { name: n.into(), dir: true, size: 0 };
    a.question = Some(Question { about: About::Delete { from: r"Y:\".into(), items: vec![q], good: false, card: None, w: crate::work::Weighed { t, done, ..Default::default() }, hand: None }, yes: false }); a.draw(1180, 760); a.cv.told = Some(vec![]); shot(&mut a, &out, "d10 suite"); let s: String = a.cv.told.as_ref().unwrap().iter().map(|t| t.1.clone() + "\n").collect(); for w in ["Delete it all the same", "is the folder of the 生活 Suite", r"Y:\生活 Suite", "123,456"] { assert!(s.contains(w), "{w}: {s}"); } a.question = None; like::set(K::Ask, 0); assert!(d.join(n).exists()); end(a);
}

/// Every theme, and every language: no heading and no button is cut off in the box or in Properties.
#[test]
fn details_in_every_theme_and_language() {
    use crate::words::{self, Lang}; let (_g, d) = ground("Looks"); let out = d.parent().unwrap().parent().unwrap().join("shots"); fs::create_dir_all(&out).unwrap(); town(&d); let mut a = new(&d); let none = Mods::default(); like::set(K::Hover, 0); like::set(K::Panel, 1);
    let rest = |a: &mut App, n: &str| { let w = Act::Row(row(a, n)); let p = place(a, &w); a.moved(700, 740); a.moved(p.0, p.1); let t = Instant::now(); while !a.hover.shown { a.news(); a.alive(); assert!(t.elapsed().as_secs() < 5); std::thread::sleep(Duration::from_millis(10)); } };
    for (i, t) in crate::theme::ALL.iter().enumerate() { a.act(Act::Theme(i), none); let r = row(&a, "Evening.jpg"); a.act(Act::Row(r), none); rest(&mut a, "Pad.exe"); a.draw(1180, 760); a.cv.png(&out.join(format!("d11 {} box.png", t.name))); told(&mut a, "Low tide.mp3"); a.draw(1180, 760); a.cv.png(&out.join(format!("d11 {} properties.png", t.name))); a.key(Key::Escape, none); } a.act(Act::Theme(0), none); let mut short = vec![];
    for l in [Lang::En, Lang::De, Lang::Es, Lang::Ja, Lang::Ko, Lang::Ru, Lang::Zh] { words::set(l); a.again(); calm(&mut a); let r = row(&a, "Evening.jpg"); a.act(Act::Row(r), none); rest(&mut a, "Pad.exe"); a.cv.cut.clear(); a.draw(1180, 760); short.extend(a.cv.cut.drain(..).map(|c| format!("{} box: {c:?}", l.tag()))); a.cv.png(&out.join(format!("d12 {} 1.png", l.tag())));
        for (i, n) in ["Evening.jpg", "Pad.exe", "Boats"].iter().enumerate() { told(&mut a, n); a.cv.cut.clear(); a.draw(1180, 760); short.extend(a.cv.cut.drain(..).filter(|c| !c.0.contains(":\\")).map(|c| format!("{} {n}: {c:?}", l.tag()))); a.cv.png(&out.join(format!("d12 {} {}.png", l.tag(), i + 2))); a.key(Key::Escape, none); } }
    words::set(Lang::En); for s in &short { println!("{s}"); } end(a);
}

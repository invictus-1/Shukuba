//! Two folders side by side, with folders made up for it.
use crate::{app::*, like::{self, K}, safe_test::ground};
use std::{fs, path::Path, sync::Arc, time::{Duration, Instant}};

fn calm(a: &mut App) { let t = Instant::now(); let (mut quiet, mut looks) = (Instant::now(), 0); while looks < 20 || quiet.elapsed() < Duration::from_millis(60) { looks += 1; if a.news() || a.work.busy() || a.work.courier.busy() || a.waits.is_some() || !a.pair.far.as_ref().is_none_or(|o| o.is_calm()) { quiet = Instant::now(); looks = 0; } assert!(t.elapsed().as_secs() < 20, "never came to rest"); std::thread::sleep(Duration::from_millis(1)); } }
fn shot(a: &mut App, d: &Path, n: &str) { a.draw(1180, 760); a.cv.png(&d.join(format!("{n}.png"))); }
fn row(a: &App, n: &str) -> usize { a.shown.iter().position(|i| a.rows[*i as usize].name == n).unwrap_or_else(|| panic!("no row {n}")) }
fn far(a: &App) -> String { a.pair.far.as_ref().map_or(String::new(), |o| o.path.clone()) }
fn there(a: Act) -> Act { Act::Far(Box::new(a)) }
fn at(a: &mut App, w: &Act) -> (i32, i32) { a.draw(1180, 760); let r = a.hits.iter().rev().find(|h| h.1 == *w).unwrap_or_else(|| panic!("no {w:?}")).0; (r.x + 60.min(r.w / 2), r.y + r.h / 2) }

#[test]
fn two_folders_side_by_side() {
    let (_g, d) = ground("Pair"); let out = d.parent().unwrap().parent().unwrap().join("shots"); fs::create_dir_all(&out).unwrap(); let none = Mods::default(); let ctrl = Mods { ctrl: true, ..none };
    for f in ["Harbour", "Market"] { fs::create_dir(d.join(f)).unwrap(); for i in 0..60 { fs::write(d.join(f).join(format!("{f} {i:02}.txt")), f).unwrap(); } } fs::create_dir(d.join("Harbour/Ropes")).unwrap(); let p = |n: &str| d.join(n).to_str().unwrap().to_string(); let root = d.to_str().unwrap().to_string();
    let mut a = App::new(Arc::new(|| {}), 1.0); a.go(&p("Harbour")); calm(&mut a); assert!(!a.both()); a.key(Key::F9, none); a.draw(1180, 760); calm(&mut a); assert!(a.both()); assert_eq!((a.path == p("Harbour"), far(&a) == p("Harbour")), (true, true)); shot(&mut a, &out, "c0 two sides");
    // The other one goes its own way. The keys are for the one in front.
    a.next_to(&p("Market")); calm(&mut a); assert_eq!((a.path == p("Harbour"), far(&a) == p("Market")), (true, true)); a.draw(1180, 760); a.act(Act::Row(3), none); a.key(Key::F6, none); assert_eq!(a.path, p("Market")); assert!(a.pair.second && a.sel.is_empty()); a.act(Act::Row(5), none); a.key(Key::Down, none); assert_eq!((a.at, a.pair.far.as_ref().unwrap().sel.len()), (6, 1)); shot(&mut a, &out, "c1 the right one in front");
    // A click goes there and chooses at once, twice opens, the wheel rolls what lies under the mouse.
    let h = at(&mut a, &there(Act::Row(0))); a.press(h.0, h.1, none, false); a.release(); assert_eq!((a.path == p("Harbour"), a.at, a.pair.second), (true, 0, false)); let h = at(&mut a, &Act::Row(0)); a.press(h.0, h.1, none, true); a.release(); calm(&mut a); assert_eq!(a.path, p("Harbour/Ropes").replace('/', "\\")); a.key(Key::Back, none); calm(&mut a); assert_eq!(a.path, p("Harbour"));
    let h = at(&mut a, &there(Act::Row(6))); a.moved(h.0, h.1); let was = a.scroll; a.wheel(-4); assert_eq!(a.scroll, was); a.turn(); assert_eq!(a.scroll, 4); a.turn(); a.draw(1180, 760);
    // Dragged over there: copied or moved to that folder, not to the one in front.
    let v = vec![format!("{}\\Harbour 07.txt", p("Harbour"))]; let h = at(&mut a, &there(Act::Row(9))); let e = a.over(h.0, h.1, &v, 0, 3); assert_eq!((e, a.aimed.as_ref().unwrap().to == p("Market")), (2, true)); shot(&mut a, &out, "c2 dragged over"); a.dropped(&v, e); a.pulled(); calm(&mut a); assert!(d.join("Market/Harbour 07.txt").exists() && !d.join("Harbour/Harbour 07.txt").exists()); assert_eq!((a.path == p("Harbour"), a.rows.len()), (true, 60)); a.turn(); assert_eq!(a.rows.len(), 61); a.turn();
    a.key(Key::Letter('Z'), ctrl); calm(&mut a); assert!(d.join("Harbour/Harbour 07.txt").exists()); assert_eq!(a.rows.len(), 61);
    // The open tab over there and the room beside it are that folder as well, and in the own half they stay what they were.
    let v = vec![format!("{}\\Ropes", p("Harbour"))]; for on in [there(Act::Tab(1)), there(Act::Ask), there(Act::Nothing)] { let h = if let Act::Far(b) = &on { if **b == Act::Tab(1) { at(&mut a, &on) } else { let f = a.pair.far.as_ref().unwrap().list_at; if **b == Act::Ask { (f.right() - 20, f.y - 12) } else { (f.x + f.w / 2, f.bottom() - 6) } } } else { unreachable!() }; let e = a.over(h.0, h.1, &v, 0, 3); assert_eq!((e, a.aimed.as_ref().map(|a| a.to == p("Market"))), (2, Some(true)), "{on:?}"); }
    let h = at(&mut a, &there(Act::Tab(1))); assert_eq!(a.over(h.0, h.1, &v, 8, 3), 1); shot(&mut a, &out, "c2 over the open tab"); let h = at(&mut a, &Act::Tab(0)); assert_eq!((a.over(h.0, h.1, &v, 0, 3), a.over(h.0, h.1, &v, 8, 3)), (0, 1)); a.aimed = None; a.pulled(); calm(&mut a);
    // From the menu, there and back.
    let i = a.shown.iter().position(|i| a.rows[*i as usize].name == "Harbour 09.txt").unwrap(); let h = at(&mut a, &Act::Row(i)); a.context(h.0, h.1); let has = |a: &App, w: Act| a.menu.as_ref().unwrap().items().iter().any(|l| l.act == w); assert!(has(&a, Act::Across(true)) && has(&a, Act::Across(false))); shot(&mut a, &out, "c3 menu"); a.act(Act::Across(true), none); calm(&mut a); let s = Instant::now(); while !d.join("Market/Harbour 09.txt").exists() { a.news(); assert!(s.elapsed().as_secs() < 20); } assert!(d.join("Harbour/Harbour 09.txt").exists()); calm(&mut a);
    // A folder never goes into itself.
    a.next_to(&p("Harbour/Ropes").replace('/', "\\")); calm(&mut a); a.draw(1180, 760); a.go(&root); calm(&mut a); a.draw(1180, 760); a.act(Act::Row(row(&a, "Harbour")), none); a.act(Act::Across(false), none); assert_eq!(a.said.as_ref().unwrap().0, "A folder can't go into itself."); assert!(d.join("Harbour/Ropes").exists());
    // Tabs of their own. The last one of a half closes that half.
    a.turn(); a.new_tab(&p("Market"), true); calm(&mut a); assert_eq!((a.tabs.len(), a.path == p("Market")), (4, true)); shot(&mut a, &out, "c4 tabs"); let s = a.open_now(); assert!(s.contains(&format!("}}{root}")) && s.contains(&format!(">{}", p("Market"))), "{s}");
    let mut b = App::new(Arc::new(|| {}), 1.0); assert!(b.as_before(&s)); b.draw(1180, 760); calm(&mut b); assert_eq!((b.path == a.path, far(&b) == root, b.tabs.len()), (true, true, a.tabs.len())); b.work.end(); b.pics.end();
    // From outside: what is open over there comes to the front there.
    a.sent(&root); calm(&mut a); assert_eq!((a.path == root, a.pair.second), (true, false)); while a.pair.on { a.key(Key::Letter('W'), ctrl); calm(&mut a); a.draw(1180, 760); } assert!(!a.both() && a.pair.far.is_none()); assert_eq!(a.path, p("Market")); shot(&mut a, &out, "c5 one again");
    // The line between them, a narrow window, and other views.
    a.key(Key::F9, none); calm(&mut a); let h = at(&mut a, &Act::Split); a.press(h.0, h.1, none, false); a.moved(h.0 + 150, h.1); a.release(); assert!(a.pair.share > 0.6); a.act(Act::View(View::Large), none); a.next_to(&p("Harbour")); calm(&mut a); shot(&mut a, &out, "c6 not in the middle"); let h = at(&mut a, &Act::Split); a.press(h.0, h.1, none, true); a.release(); assert_eq!(a.pair.share, 0.5);
    a.draw(700, 500); assert!(!a.both()); a.cv.png(&out.join("c7 narrow.png")); a.draw(860, 560); assert!(a.both()); a.cv.png(&out.join("c8 small.png")); a.act(Act::Settings, none); a.draw(1180, 760); assert!(!a.both()); a.key(Key::Escape, none); a.draw(1180, 760); assert!(a.both()); like::set(K::Tabs, 1); shot(&mut a, &out, "c9 tabs above"); like::set(K::Tabs, 0);
    // What a screen reader hears of the other half, and what it can do there.
    let t = a.describe(); assert!(t.nodes.iter().any(|n| n.help.starts_with("On the other side, in"))); a.work.end(); a.pics.end();
}

/// New names for many, each one seen before anything happens.
#[test]
fn many_new_names() {
    let (_g, d) = ground("Names"); let out = d.parent().unwrap().parent().unwrap().join("shots"); fs::create_dir_all(&out).unwrap(); let none = Mods::default(); let ctrl = Mods { ctrl: true, ..none };
    for i in 0..12 { fs::write(d.join(format!("IMG_{i:04}.jpg")), format!("{i}")).unwrap(); } fs::write(d.join("Harbour 03.jpg"), "mine").unwrap(); fs::create_dir(d.join("img folder")).unwrap(); let is = |n: &str| fs::read_to_string(d.join(n)).unwrap_or_default();
    let mut a = App::new(Arc::new(|| {}), 1.0); a.go(d.to_str().unwrap()); calm(&mut a); let say = |a: &mut App, s: &str| for u in s.encode_utf16() { a.letter(u); }; for i in 0..a.shown.len() { if a.rows[a.shown[i] as usize].name != "Harbour 03.jpg" { a.act(Act::Row(i), ctrl); } } assert_eq!(a.sel.len(), 13);
    a.key(Key::F2, none); assert!(a.page == Page::Names && a.naming.is_none()); shot(&mut a, &out, "d0 new names"); assert_eq!(a.many.as_ref().unwrap().fine, 0); a.key(Key::Enter, none); assert!(a.page == Page::Names);
    say(&mut a, "img_"); a.key(Key::Tab, none); say(&mut a, "Lantern "); { let m = a.many.as_ref().unwrap(); assert_eq!((m.fine, m.wrong), (12, 0)); assert_eq!(m.out[1].0, "Lantern 0000.jpg"); } shot(&mut a, &out, "d1 one word for another");
    // Something else has that name. It is said, and Enter does nothing.
    a.key(Key::Tab, none); a.key(Key::Letter('A'), ctrl); say(&mut a, "Harbour ??"); { let m = a.many.as_ref().unwrap(); assert_eq!(m.wrong, 1); } shot(&mut a, &out, "d2 taken"); a.key(Key::Enter, none); calm(&mut a); assert!(is("IMG_0000.jpg") == "0" && is("Harbour 03.jpg") == "mine");
    // From another number on, with a button for the date.
    a.key(Key::Tab, none); say(&mut a, "2x0"); assert_eq!(a.many.as_ref().unwrap().rules().from, 20); let c = at(&mut a, &Act::Token("<date>")); a.press(c.0, c.1, none, false); assert_eq!(a.many.as_ref().unwrap().rules().shape, "Harbour ??<date>"); for _ in 0..6 { a.key(Key::Back, none); } let c = at(&mut a, &Act::Letters(2)); a.press(c.0, c.1, none, false); shot(&mut a, &out, "d3 numbers"); a.draw(640, 420); a.cv.png(&out.join("d4 small.png")); assert_eq!(a.many.as_ref().unwrap().out[1].0, "HARBOUR 21.jpg");
    let t = a.describe(); assert!(t.nodes.iter().any(|n| n.value.as_deref() == Some("Harbour ??")));
    a.key(Key::Enter, none); calm(&mut a); assert!(a.page == Page::Folder); assert_eq!((is("HARBOUR 21.jpg"), is("HARBOUR 32.jpg"), is("Harbour 03.jpg")), ("0".into(), "11".into(), "mine".into())); assert!(d.join("HARBOUR 20").is_dir()); assert_eq!(a.sel.len(), 13); assert_eq!(a.said.as_ref().unwrap().0, "13 things have new names."); shot(&mut a, &out, "d5 done");
    a.key(Key::Letter('Z'), ctrl); calm(&mut a); assert_eq!((is("IMG_0000.jpg"), is("IMG_0011.jpg")), ("0".into(), "11".into())); assert!(d.join("img folder").is_dir() && !d.join("HARBOUR 21.jpg").exists());
    // Leaving changes nothing. One alone is still named in the list.
    a.key(Key::Letter('A'), ctrl); a.key(Key::F2, none); say(&mut a, "img"); a.key(Key::Escape, none); assert!(a.page == Page::Folder && a.many.is_none()); a.act(Act::Row(1), none); a.key(Key::F2, none); assert!(a.naming.is_some() && a.page == Page::Folder); a.key(Key::Escape, none);
    // Ten thousand are ready while one types.
    let v: Vec<many::Old> = (0..10_000).map(|i| many::Old { name: format!("IMG_{i:05}.jpg"), dir: false, time: 0, size: 0 }).collect(); let t = Instant::now(); let o = many::made(&v, &many::Rules { find: "img".into(), put: "Boat".into(), ..Default::default() }, &Default::default()); println!("{} names in {:?}", o.len(), t.elapsed()); assert!(o.iter().all(|x| x.1 == many::Not::Fine) && t.elapsed().as_millis() < 250); a.work.end(); a.pics.end();
}

/// The box for everything, and what is proposed while a path is typed.
#[test]
fn the_box_for_everything() {
    let (_g, d) = ground("Box"); let out = d.parent().unwrap().parent().unwrap().join("shots"); fs::create_dir_all(&out).unwrap(); fs::create_dir_all(crate::bin::home()).unwrap(); let none = Mods::default(); let ctrl = Mods { ctrl: true, ..none }; let both = Mods { shift: true, ..ctrl };
    for f in ["Harbour", "Harbour old", "Old harbour", "Market"] { fs::create_dir(d.join(f)).unwrap(); } fs::create_dir(d.join("Market/Stalls")).unwrap(); for i in 0..5 { fs::write(d.join(format!("Note {i}.txt")), "x").unwrap(); } let root = d.to_str().unwrap().to_string(); let p = |n: &str| format!("{root}\\{n}");
    let mut a = App::new(Arc::new(|| {}), 1.0); a.go(&p("Market")); calm(&mut a); a.go(&root); calm(&mut a); let say = |a: &mut App, s: &str| for u in s.encode_utf16() { a.letter(u); };
    a.key(Key::Letter('P'), both); assert!(a.palette.is_some()); shot(&mut a, &out, "e0 the box"); say(&mut a, "hidden"); shot(&mut a, &out, "e1 a choice"); let was = like::get(K::Hidden); assert!(a.palette_is(0)); a.key(Key::Down, none); a.key(Key::Enter, none); assert!(a.palette.is_none()); assert_ne!(like::get(K::Hidden), was); like::set(K::Hidden, was); calm(&mut a);
    // By any words of it, in any order, and with the mouse.
    a.key(Key::Letter('P'), ctrl); say(&mut a, "side two"); let h = at(&mut a, &Act::Pick(0)); a.press(h.0, h.1, none, false); a.release(); calm(&mut a); a.draw(1180, 760); assert!(a.both()); a.key(Key::Letter('P'), ctrl); say(&mut a, "one folder"); a.key(Key::Enter, none); assert!(!a.pair.on);
    // Places as well, and a path nobody has been to. Nothing in the list happens by itself.
    a.key(Key::Letter('P'), ctrl); say(&mut a, "market"); shot(&mut a, &out, "e2 a place"); a.key(Key::Enter, none); calm(&mut a); assert_eq!(a.path, p("Market")); a.key(Key::Letter('P'), ctrl); say(&mut a, &p("Old harbour")); a.key(Key::Enter, none); calm(&mut a); assert_eq!(a.path, p("Old harbour"));
    a.key(Key::Letter('P'), ctrl); say(&mut a, "qqzz"); shot(&mut a, &out, "e3 nothing"); a.key(Key::Enter, none); assert!(a.palette.is_none()); a.go(&root); calm(&mut a); a.key(Key::Letter('A'), ctrl); a.key(Key::Letter('P'), ctrl); a.press(5, 400, none, false); assert!(a.palette.is_none() && a.sel.len() == 9); a.key(Key::Letter('P'), ctrl); say(&mut a, "note"); a.key(Key::Escape, none); assert_eq!(a.sel.len(), 9); a.sel.clear();
    a.key(Key::Letter('P'), ctrl); for _ in 0..60 { a.key(Key::Down, none); } a.wheel(-3); shot(&mut a, &out, "e4 further down"); assert_eq!(a.palette_on(), Some(Act::Pick(60))); assert!(a.hits.iter().any(|h| h.1 == Act::Pick(62)) && a.describe().nodes.iter().filter(|n| !n.name.is_empty()).count() > 8); a.draw(640, 420); a.cv.png(&out.join("e5 small.png")); a.key(Key::Escape, none);
    // A path as it is typed: the folders in it, then on from there.
    a.key(Key::Letter('L'), ctrl); a.draw(1180, 760); assert!(a.hints_on().is_none()); say(&mut a, &p("har")); a.draw(1180, 760); let s = Instant::now(); while a.hits.iter().filter(|h| h.1 == Act::Go(p("Harbour old"))).count() == 0 { a.news(); a.draw(1180, 760); assert!(s.elapsed().as_secs() < 5); std::thread::sleep(Duration::from_millis(1)); } shot(&mut a, &out, "e6 a path");
    let v: Vec<String> = a.hits.iter().filter(|h| h.0.x >= a.hints.at_all.x && a.hints.at_all.has(h.0.x + 1, h.0.y + 1)).filter_map(|h| if let Act::Go(p) = &h.1 { Some(p.clone()) } else { None }).collect(); assert_eq!(v, [p("Harbour"), p("Harbour old"), p("Old harbour")]); a.key(Key::Down, none); a.key(Key::Down, none); assert_eq!(a.hints_on(), Some(Act::Go(p("Harbour old")))); a.key(Key::Enter, none); calm(&mut a); assert_eq!(a.path, p("Harbour old")); a.draw(1180, 760); assert_eq!(a.hints.at_all.w, 0);
    a.key(Key::Letter('L'), ctrl); say(&mut a, &p("mark")); a.draw(1180, 760); let s = Instant::now(); while a.hints.at_all.w == 0 { a.news(); a.draw(1180, 760); assert!(s.elapsed().as_secs() < 5); std::thread::sleep(Duration::from_millis(1)); } a.key(Key::Tab, none); assert_eq!(a.address.as_ref().unwrap().text.iter().collect::<String>(), format!("{}\\", p("Market"))); a.draw(1180, 760); let s = Instant::now(); while !a.hits.iter().any(|h| h.1 == Act::Go(p("Market\\Stalls"))) { a.news(); a.draw(1180, 760); assert!(s.elapsed().as_secs() < 5); std::thread::sleep(Duration::from_millis(1)); } let h = at(&mut a, &Act::Go(p("Market\\Stalls"))); a.press(h.0, h.1, none, false); a.release(); calm(&mut a); assert_eq!(a.path, p("Market\\Stalls")); assert!(a.address.is_none());
    // A place known by its name. Nothing chosen, Enter takes what was typed.
    a.key(Key::Letter('L'), ctrl); say(&mut a, "harbour ol"); a.draw(1180, 760); a.key(Key::Down, none); a.key(Key::Enter, none); calm(&mut a); assert_eq!(a.path, p("Harbour old")); a.key(Key::Letter('D'), ctrl); assert!(a.said.is_some() || a.hits.len() > 0); a.draw(1180, 760); assert!(a.hits.iter().filter(|h| h.1 == Act::Go(p("Harbour old")) && h.0.x < 60).count() == 1); a.key(Key::Letter('D'), ctrl); a.draw(1180, 760); assert!(a.hits.iter().filter(|h| h.1 == Act::Go(p("Harbour old")) && h.0.x < 60).count() == 0); a.work.end(); a.pics.end();
}

/// What is in the chosen file, beside the list, and how many are in a folder.
#[test]
fn the_preview_beside_the_list() {
    let (_g, d) = ground("Panel"); let out = d.parent().unwrap().parent().unwrap().join("shots"); fs::create_dir_all(&out).unwrap(); fs::create_dir_all(crate::bin::home()).unwrap(); let none = Mods::default(); let ctrl = Mods { ctrl: true, ..none }; let alt = Mods { alt: true, ..none };
    for (f, n) in [("Harbour", 7), ("Lamps", 1), ("Nothing in it", 0)] { fs::create_dir(d.join(f)).unwrap(); for i in 0..n { fs::write(d.join(f).join(format!("{i}")), "x").unwrap(); } } fs::write(d.join("Notes.txt"), (0..200).map(|i| format!("Line {i} about the harbour at dusk\n")).collect::<String>()).unwrap(); fs::write(d.join("Odd.zzz"), [0u8; 90]).unwrap();
    let mut c = crate::gfx::Canvas::new(1.0); c.resize(600, 400); let f = c.full(); c.fill(f, 0x2d6a8a); c.fill(crate::gfx::R::new(60, 60, 200, 200), 0xe0a040); c.png(&d.join("Sun.png"));
    let mut a = App::new(Arc::new(|| {}), 1.0); a.go(d.to_str().unwrap()); calm(&mut a); let rest = |a: &mut App| { let s = Instant::now(); let mut q = 0; while q < 25 { a.draw(1180, 760); if a.news() || a.counts.busy() || a.pics.busy() { q = 0; } else { q += 1; } assert!(s.elapsed().as_secs() < 15); std::thread::sleep(Duration::from_millis(2)); } }; rest(&mut a);
    let i = row(&a, "Harbour"); assert_eq!(a.count_of(i), Some(7)); assert_eq!(a.panel_at.w, 0); let t = a.cv.told.clone().unwrap(); assert!(t.iter().any(|t| t.1 == "7 things") && t.iter().any(|t| t.1 == "1 thing")); a.key(Key::Letter('P'), alt); rest(&mut a); assert!(a.panel_at.w > 200); shot(&mut a, &out, "f0 the folder");
    // What lies only in a cloud isn't opened, not even to count it.
    { let id = a.shown[i] as usize; a.rows[id].attr |= 0x0040_0000; assert_eq!(a.count_of(i), None); a.rows[id].attr &= !0x0040_0000; assert!(matches!(crate::look::into(d.join("Harbour").to_str().unwrap(), true, 0x0040_0000), crate::look::Seen::Nothing)); }
    for (n, s) in [("Notes.txt", "f1 a text"), ("Sun.png", "f2 a picture"), ("Harbour", "f3 a folder"), ("Odd.zzz", "f4 nothing to see")] { let i = row(&a, n); a.act(Act::Row(i), none); rest(&mut a); shot(&mut a, &out, s); } let has = |a: &App, s: &str| a.cv.told.as_ref().unwrap().iter().any(|t| t.1.contains(s)); assert!(has(&a, "There is no quick look"));
    // The wheel over it rolls the text, not the list. The quick look still opens above it.
    let i = row(&a, "Notes.txt"); a.act(Act::Row(i), none); rest(&mut a); let p = a.panel_at; a.moved(p.x + 40, p.y + 60); a.wheel(-9); a.draw(1180, 760); assert!(a.panel.as_ref().unwrap().top == 9 && a.scroll == 0); assert!(has(&a, "Line 9 about") && !has(&a, "Line 8 about")); a.key(Key::Letter('A'), ctrl); shot(&mut a, &out, "f5 several"); a.sel.clear(); let i = row(&a, "Notes.txt"); a.act(Act::Row(i), none); a.act(Act::Look, none); rest(&mut a); assert!(a.look.is_some()); shot(&mut a, &out, "f6 the look above it"); a.act(Act::Look, none);
    // No room: only the list. With two folders side by side as well.
    a.draw(760, 500); assert_eq!(a.panel_at.w, 0); a.draw(980, 560); assert!(a.panel_at.w > 0); a.cv.png(&out.join("f7 small.png")); a.key(Key::F9, none); calm(&mut a); a.draw(1180, 760); assert!(a.both() && a.panel_at.w == 0); a.key(Key::F9, none); like::set(K::Counts, 1); rest(&mut a); assert!(!has(&a, "7 things")); like::set(K::Counts, 0); a.key(Key::Letter('P'), alt); a.draw(1180, 760); assert_eq!(a.panel_at.w, 0); a.work.end(); a.pics.end();
}

/// The pictures of the public page. By hand: `pictures/make.py` makes the folders up and calls this.
#[test]
#[ignore]
fn pictures_for_the_page() {
    let (d, out) = (std::path::PathBuf::from(std::env::var("KAIDO_PAGE").unwrap()), std::path::PathBuf::from(std::env::var("KAIDO_DOCS").unwrap())); let none = Mods::default(); let ctrl = Mods { ctrl: true, ..none }; let p = |n: &str| d.join(n).to_str().unwrap().to_string(); let root = d.to_str().unwrap().to_string();
    let say = |a: &mut App, s: &str| for c in s.encode_utf16() { a.letter(c); };
    let rest = |a: &mut App| { let s = Instant::now(); let mut quiet = Instant::now(); while quiet.elapsed().as_millis() < 500 && s.elapsed().as_secs() < 15 { a.draw(1770, 1140); if a.news() || a.work.busy() || a.pics.busy() || a.logos.busy() { quiet = Instant::now(); } std::thread::sleep(Duration::from_millis(4)); } };
    let take = |a: &mut App, n: &str| { rest(a); a.draw(1770, 1140); a.cv.png(&out.join(format!("{n}.png"))); };
    let mut a = App::new(Arc::new(|| {}), 1.5); a.go(&root); rest(&mut a); a.new_tab(&p("Photos"), false); a.act(Act::Row(row(&a, "Cover.png")), none); take(&mut a, "kaido window");
    let i = row(&a, "Cover.png"); a.draw(1770, 1140); let r = a.hits.iter().rev().find(|h| h.1 == Act::Row(i)).unwrap().0; a.context(r.x + 560, r.y + 14); take(&mut a, "kaido menu"); a.menu = None;
    a.key(Key::Letter('P'), Mods { alt: true, ..none }); take(&mut a, "kaido preview"); a.key(Key::Letter('P'), Mods { alt: true, ..none });
    a.key(Key::Letter('P'), ctrl); say(&mut a, "co"); take(&mut a, "kaido box"); a.key(Key::Escape, none);
    a.key(Key::F9, none); rest(&mut a); a.next_to(&p("Letters")); take(&mut a, "kaido two sides"); a.key(Key::F9, none);
    a.go(&p("Camera")); rest(&mut a); a.key(Key::Letter('A'), ctrl); a.key(Key::F2, none); a.key(Key::Tab, none); a.key(Key::Tab, none); a.key(Key::Letter('A'), ctrl); say(&mut a, "Island ??"); take(&mut a, "kaido names"); a.key(Key::Escape, none);
    a.go(&p("Photos")); rest(&mut a); a.act(Act::View(View::Large), none); a.act(Act::Theme(6), none); take(&mut a, "kaido pictures");
    a.act(Act::Space(root.clone()), none); let s = Instant::now(); while a.space.as_ref().is_none_or(|s| s.tree.is_none()) { a.news(); assert!(s.elapsed().as_secs() < 20); std::thread::sleep(Duration::from_millis(2)); } a.act(Act::Theme(3), none); take(&mut a, "kaido space"); a.act(Act::Theme(0), none); a.work.end(); a.pics.end();
}

/// The edges of the left side and of the panel go where the mouse goes, stay there, and twice puts them back.
#[test]
fn edges_can_be_moved() {
    let (_g, d) = ground("Edges"); let out = d.parent().unwrap().parent().unwrap().join("shots"); fs::create_dir_all(&out).unwrap(); let none = Mods::default(); fs::write(d.join("a letter.txt"), "Dear harbour").unwrap(); let f = crate::bin::home().join("widths.txt"); let _ = fs::remove_file(&f); like::set(K::Panel, 1);
    let mut a = App::new(Arc::new(|| {}), 1.0); a.go(d.to_str().unwrap()); calm(&mut a); a.act(Act::Row(0), none); let edge = |a: &mut App, n: u8| { a.draw(1180, 760); a.hits.iter().find(|h| h.1 == Act::Edge(n)).map(|h| (h.0.x + h.0.w / 2, h.0.y + h.0.h / 2)) }; let (x0, y0) = edge(&mut a, 0).unwrap(); let (x1, y1) = edge(&mut a, 1).unwrap(); assert_eq!((x0, a.panel_at.w), (214, 303)); shot(&mut a, &out, "e0 as it came");
    let pull = |a: &mut App, from: (i32, i32), to: i32| { a.press(from.0, from.1, none, false); assert!(a.on_edge(to, 1)); a.moved(to, from.1 + 3); a.draw(1180, 760); a.release(); a.draw(1180, 760); assert!(a.pulls.is_none()); };
    pull(&mut a, (x1, y1), x1 - 150); assert_eq!((a.panel_at.w, edge(&mut a, 1).unwrap().0), (453, x1 - 150)); pull(&mut a, (x0, y0), x0 + 90); assert!((edge(&mut a, 0).unwrap().0 - x0 - 90).abs() < 2); shot(&mut a, &out, "e1 both wider"); let w = a.wide; assert!(w.side > 280.0 && w.panel.is_some());
    // Never so far that the list has no room, in a small window either. In a large one it is as before.
    pull(&mut a, (x0 + 90, y0), 1100); let s = edge(&mut a, 0).unwrap().0; assert!(s <= 460 && a.list_at.w >= 330, "{s} {}", a.list_at.w); let far = edge(&mut a, 1).unwrap(); pull(&mut a, far, 5); assert!(a.list_at.w >= 330 && a.panel_at.w > 250, "{:?} {:?}", a.list_at, a.panel_at); let far = edge(&mut a, 1).unwrap(); pull(&mut a, far, 1179); assert_eq!(a.panel_at.w, 200); let far = edge(&mut a, 0).unwrap(); pull(&mut a, far, 0); assert_eq!(edge(&mut a, 0).unwrap().0, 168); shot(&mut a, &out, "e2 both narrow");
    a.wide = wide::Wide { side: 440.0, panel: Some(460.0) }; for (w, h) in [(640, 420), (820, 500), (1000, 600), (1180, 760), (1900, 1000)] { a.draw(w, h); assert!(a.list_at.w >= 260 && a.list_at.right() <= w, "{w}: {:?}", a.list_at); a.cv.png(&out.join(format!("e3 {w}.png"))); } a.key(Key::F9, none); a.draw(1180, 760); assert!(a.both()); shot(&mut a, &out, "e4 with two sides"); a.draw(860, 560); assert!(a.both()); a.key(Key::F9, none);
    // Kept, and back with two clicks.
    a.wide = w; let h = edge(&mut a, 0).unwrap(); pull(&mut a, h, h.0 + 4); let kept = a.wide; crate::app::side::written(); let mut b = App::new(Arc::new(|| {}), 1.0); assert!((b.wide.side - kept.side).abs() < 1.0 && (b.wide.panel.unwrap() - kept.panel.unwrap()).abs() < 1.0, "{:?} {kept:?}", b.wide); b.work.end(); b.pics.end();
    for n in [0, 1] { let h = edge(&mut a, n).unwrap(); a.press(h.0, h.1, none, true); a.release(); } assert_eq!(a.wide, wide::Wide::default()); crate::app::side::written(); assert_eq!(fs::read_to_string(&f).unwrap(), "side 196\nmiddle 50.0\n"); fs::write(&f, "side NaN\npanel -3\nmiddle 9999\nother 7\nside").unwrap(); let mut b = App::new(Arc::new(|| {}), 1.0); assert_eq!((b.wide, b.pair.share), (wide::Wide::default(), 0.5)); b.work.end(); b.pics.end();
    let t = a.describe(); assert!(t.nodes.iter().any(|n| n.name == "The edge of the left side")); let _ = fs::remove_file(&f); like::set(K::Panel, 0); a.work.end(); a.pics.end();
}

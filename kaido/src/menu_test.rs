//! The menu of the right button and the box drawn with the mouse, without a window. What other programs would say is made up here.
use crate::{gfx::R, like::{self, K}, app::{menu::More, *}, others::{Entry, Pic, Said, WITH}, safe_test::ground};
use std::{fs, path::Path, sync::Arc, time::{Duration, Instant}};

fn calm(a: &mut App) { let t = Instant::now(); let (mut quiet, mut looks) = (Instant::now(), 0); while looks < 40 || quiet.elapsed() < Duration::from_millis(250) { looks += 1; a.news(); if a.work.busy() || a.waits.is_some() { quiet = Instant::now(); looks = 0; } assert!(t.elapsed() < Duration::from_secs(20), "never came to rest"); std::thread::sleep(Duration::from_millis(2)); } }
fn shot(a: &mut App, d: &Path, n: &str) { a.draw(1180, 760); a.cv.png(&d.join(format!("{n}.png"))); }
fn at(a: &mut App, what: &Act) -> (i32, i32) { a.draw(1180, 760); let r = a.hits.iter().rev().find(|h| h.1 == *what).unwrap_or_else(|| panic!("no {what:?}")).0; (r.x + r.w / 2, r.y + r.h / 2) }
fn click(a: &mut App, what: Act) { let p = at(a, &what); a.press(p.0, p.1, Mods::default(), false); a.release(); }
fn row(a: &App, n: &str) -> usize { a.shown.iter().position(|i| a.rows[*i as usize].name == n).unwrap_or_else(|| panic!("no row {n}")) }
fn on(a: &mut App, n: &str) { let i = row(a, n); let p = at(a, &Act::Row(i)); a.context(p.0, p.1); a.draw(1180, 760); }
fn e(id: u32, verb: &str, words: &str) -> Entry { Entry { id, verb: verb.into(), words: words.into(), ..Default::default() } }
fn words(a: &App, c: usize) -> Vec<String> { a.menu.as_ref().unwrap().cards[c].lines.iter().map(|l| l.words.clone()).collect() }
fn say(a: &mut App, of: Option<u32>, v: Vec<Entry>) { let ticket = a.asked_others; a.others(Said::Menu { ticket, of, v }); a.draw(1180, 760); }
fn rest(a: &mut App, x: i32, y: i32) { a.moved(x, y); for _ in 0..12 { a.menu_settles(); std::thread::sleep(Duration::from_millis(30)); } a.draw(1180, 760); }
fn town(d: &Path) { for n in ["Harbour", "Market"] { fs::create_dir(d.join(n)).unwrap(); } for i in 1..=30 { fs::write(d.join(format!("Ship {i:02}.txt")), "made up").unwrap(); } fs::write(d.join("Boats.zip"), "made up").unwrap(); fs::write(d.join("Film.mp4"), "made up").unwrap(); }

#[test]
fn the_menu() {
    let (_g, d) = ground("Menu"); let out = d.join("pictures"); let d = d.join("Town"); fs::create_dir_all(&out).unwrap(); fs::create_dir(&d).unwrap(); town(&d); let root = d.to_str().unwrap().to_string(); let none = Mods::default(); fs::create_dir_all(crate::bin::home()).unwrap(); like::set(K::Others, 1);
    let mut a = App::new(Arc::new(|| {}), 1.0); a.go(&root); calm(&mut a);
    // A text: Zakki, and the row at the top. There at once, before anybody else has said a word.
    let t = Instant::now(); on(&mut a, "Ship 01.txt"); let took = t.elapsed(); let w = words(&a, 0); assert_eq!(&w[..5], ["Cut", "Copy", "Rename", "Delete", "Open"]); assert!(w.contains(&"Edit in Zakki".into()) && w[5] == "Edit in Zakki" && w.contains(&"Compress".into()) && w.contains(&"What's locking this?".into()), "{w:?}"); assert_eq!(a.menu.as_ref().unwrap().cards.len(), 1);
    // Another program's lines come beside it. What is there already doesn't come twice, whatever it is called in this language.
    let pic = Arc::new(Pic { w: 16, h: 16, px: (0..256).map(|i| if i % 16 < 8 { 0xffe0a050 } else { 0x80402010 }).collect() }); let first = a.menu.as_ref().unwrap().cards[0].at;
    say(&mut a, None, vec![e(1, "open", "&Öffnen"), Entry { line: true, ..Default::default() }, e(2, "Zakki", "Edit in Zakki"), e(3, "", "Shoko"), Entry { pic: Some(pic), more: Some(0), ..e(4, "", "Bitdefender") }, e(5, "openas", "Öffnen mit"), Entry { line: true, ..Default::default() }, Entry { more: Some(1), ..e(6, "", "Send to") }, Entry { off: true, ..e(7, "PreviousVersions", "Restore previous versions") }, Entry { on: true, ..e(8, "x", "Always on") }, e(9, "delete", "Löschen")]);
    assert_eq!(words(&a, 1), ["Bitdefender", "Send to", "Restore previous versions", "Always on"]); let m = a.menu.as_ref().unwrap(); assert_eq!(m.cards[0].at, first); assert!(m.cards[1].lines[1].gap && !m.cards[1].lines[0].gap); assert!(m.cards[1].at.x >= first.right() || m.cards[1].at.right() <= first.x); shot(&mut a, &out, "01 a text");
    // An answer to an older question is nobody's any more.
    a.menu_at = None; for (c, w) in [("prop", "Properties"), ("c", "Copy"), ("path", "Copy the path")] { if w == "Copy" { std::thread::sleep(Duration::from_millis(1250)); a.menu_at = None; } for u in c.encode_utf16() { a.letter(u); } let i = a.menu_at.unwrap(); if w != "Copy" { assert_eq!(words(&a, 0)[i], w); } } a.menu_at = None;
    let old = a.asked_others; a.others(Said::Menu { ticket: old.wrapping_sub(1), of: None, v: vec![e(1, "", "Late")] }); assert_eq!(a.menu.as_ref().unwrap().cards.len(), 2);
    // The mouse rests on a line: its menu opens. "Open with" waits for the programs, and has a way out in any case.
    let i = w.iter().position(|w| w == "Open with").unwrap(); let p = at(&mut a, &Act::Fold(0, i)); rest(&mut a, p.0, p.1); assert_eq!(words(&a, 2), ["Looking …"]); say(&mut a, Some(WITH), vec![e(WITH, "", "Paper"), e(WITH + 1, "", "Pencil")]); assert_eq!(words(&a, 2), ["Paper", "Pencil", "Another program …"]); shot(&mut a, &out, "02 open with");
    // Over to another line with a menu: the first one closes, and only that. Then one of the other card.
    let i = w.iter().position(|w| w == "Compress").unwrap(); let p = at(&mut a, &Act::Fold(0, i)); rest(&mut a, p.0, p.1); assert_eq!(words(&a, 2), ["Compress to zip", "Compress to 7z", "Compress to .shoko"]); let k = a.menu.as_ref().unwrap().cards[2].at; rest(&mut a, k.x + 30, k.y + 20); assert_eq!(a.menu.as_ref().unwrap().cards.len(), 3);
    let k = a.menu.as_ref().unwrap().cards[1].at; let p = at(&mut a, &Act::Fold(1, 1)); assert!(k.has(p.0, p.1)); rest(&mut a, p.0, p.1); say(&mut a, Some(1), vec![e(20, "", "Desktop"), e(21, "", "Documents")]); let m = a.menu.as_ref().unwrap(); assert_eq!((m.cards.len(), m.cards[2].from), (3, Some((1, 1)))); shot(&mut a, &out, "03 send to");
    // A line that can't be used does nothing, and the menu stays. One that can closes it.
    let r = a.menu.as_ref().unwrap().cards[1].at; a.press(r.x + 40, r.y + 6 + 32 + 9 + 32 + 10, none, false); assert!(a.menu.is_some()); click(&mut a, Act::Other(8)); assert!(a.menu.is_none());
    // Nobody answers: the menu goes on without them.
    on(&mut a, "Ship 02.txt"); let i = words(&a, 0).iter().position(|w| w == "Open with").unwrap(); click(&mut a, Act::Fold(0, i)); assert_eq!(words(&a, 1), ["Looking …"]); a.others(Said::Lost); assert_eq!(words(&a, 1), ["Another program …"]); a.key(Key::Escape, none); assert!(a.menu.is_none());
    // With the keys: into a menu, back, over to the other card, and by its first letter.
    on(&mut a, "Boats.zip"); say(&mut a, None, vec![e(4, "", "Weigh it"), e(5, "", "Paint it")]); for _ in 0..2 { a.key(Key::Down, none); } assert_eq!((a.menu.as_ref().unwrap().card, a.menu_at), (0, Some(4))); a.key(Key::Up, none); a.key(Key::Right, none); assert_eq!(a.menu_at, Some(1)); assert!(words(&a, 0).iter().skip(5).take(4).eq(["Open with", "Extract here", "Extract to its own folder", "Extract to …"].iter()), "{:?}", words(&a, 0)); a.letter('m' as u16); assert_eq!(words(&a, 0)[a.menu_at.unwrap()], "More with Shoko"); a.key(Key::Right, none); assert_eq!(words(&a, a.menu.as_ref().unwrap().card), ["Open"]); shot(&mut a, &out, "04 an archive, by keys"); a.key(Key::Left, none); assert_eq!(words(&a, 0)[a.menu_at.unwrap()], "More with Shoko");
    a.key(Key::Down, none); a.key(Key::Right, none); let m = a.menu.as_ref().unwrap(); assert_eq!((m.card, a.menu_at, m.cards.len()), (1, Some(0), 2)); a.key(Key::Down, none); assert_eq!(words(&a, 1)[a.menu_at.unwrap()], "Paint it"); a.key(Key::Enter, none); assert!(a.menu.is_none());
    // The other button beside an open menu is about what lies there, not about the menu.
    on(&mut a, "Ship 03.txt"); let m = a.menu.as_ref().unwrap().cards[0].at; let i = (0..a.shown.len()).find(|i| { a.menu = None; let p = at(&mut a, &Act::Row(*i)); p.1 > m.bottom() || p.1 < m.y }).unwrap(); on(&mut a, "Ship 03.txt"); a.menu = None; let p = at(&mut a, &Act::Row(i)); on(&mut a, "Ship 03.txt"); a.context(p.0, p.1); assert_eq!(a.sel.iter().copied().collect::<Vec<_>>(), [a.shown[i]]); a.menu = None;
    // A folder, several, and empty space: view, order, new.
    on(&mut a, "Harbour"); say(&mut a, None, vec![e(4, "git_shell", "Open Git Bash here")]); shot(&mut a, &out, "05 a folder"); a.menu = None; a.sel = (3..6).collect(); let four = a.rows[4].name.clone(); on(&mut a, &four); assert_eq!(a.sel.len(), 3); assert!(words(&a, 0).contains(&"Rename".into())); shot(&mut a, &out, "06 several"); a.menu = None;
    let empty = (1150, 700); a.go(&format!("{root}\\Market")); calm(&mut a); a.draw(1180, 760); a.context(700, 600); a.draw(1180, 760); let w = words(&a, 0); let f = |n: &str| w.iter().position(|x| x == n).unwrap_or_else(|| panic!("{n} in {w:?}")); assert_eq!(w[0], "View"); let p = at(&mut a, &Act::Fold(0, f("Sort by"))); rest(&mut a, p.0, p.1); shot(&mut a, &out, "07 the folder itself"); click(&mut a, Act::Head(crate::list::By::Size)); assert!(a.menu.is_none() && a.by == crate::list::By::Size); let _ = empty;
    // A new file, named at once, and taken back into the bin. Not when somebody has worked on it.
    let mk = |a: &mut App| { a.draw(1180, 760); a.context(700, 600); a.draw(1180, 760); let i = words(a, 0).iter().position(|x| x == "New file").unwrap(); click(a, Act::Fold(0, i)); let Some(More::Here(v)) = a.menu.as_ref().unwrap().cards[0].lines[i].more.clone() else { panic!() }; click(a, v[0].act.clone()); calm(a); };
    mk(&mut a); let f = d.join("Market/New Text Document.txt"); assert!(f.exists() && a.naming.is_some()); shot(&mut a, &out, "08 a new file"); a.key(Key::Escape, none); a.act(Act::Undo, none); calm(&mut a); assert!(!f.exists()); mk(&mut a); a.key(Key::Escape, none); fs::write(&f, "worked on").unwrap(); a.act(Act::Undo, none); calm(&mut a); assert!(f.exists());
    // Longer than the window: it rolls, and the keys reach the end.
    a.menu = None; a.draw(700, 300); a.context(300, 200); a.draw(700, 300); let c = a.menu.as_ref().unwrap().cards[0].at; assert!(c.y >= 0 && c.bottom() <= 300, "{c:?}"); a.key(Key::End, none); a.draw(700, 300); assert!(a.hits.iter().any(|h| h.1 == Act::Props && h.0.h > 20)); a.cv.png(&out.join("09 a small window.png"));
    // Too narrow for two cards beside each other: one more line instead.
    a.menu = None; a.draw(470, 600); a.context(200, 420); a.draw(470, 600); let ticket = a.asked_others; let n = words(&a, 0).len(); a.others(Said::Menu { ticket, of: None, v: vec![e(1, "", "A line of another program"), e(2, "", "And one more")] }); a.draw(470, 600); let m = a.menu.as_ref().unwrap(); assert_eq!((m.cards.len(), m.cards[0].lines.len()), (1, n + 1)); println!("menu there in {took:.1?}");
}

#[test]
fn a_box_with_the_mouse() {
    let (_g, d) = ground("Box"); let out = d.join("pictures"); let d = d.join("Town"); fs::create_dir_all(&out).unwrap(); fs::create_dir(&d).unwrap(); town(&d); let none = Mods::default(); let ctrl = Mods { ctrl: true, ..none };
    let mut a = App::new(Arc::new(|| {}), 1.0); a.go(d.to_str().unwrap()); calm(&mut a); a.draw(1180, 760); let r = |a: &mut App, i: usize| { a.draw(1180, 760); a.hits.iter().find(|h| h.1 == Act::Row(i)).unwrap().0 };
    // From beside a name over four rows. Files are chosen as it goes, and the last box is what counts.
    let (p, q) = (r(&mut a, 3), r(&mut a, 6)); let x = p.right() - 30; a.press(x, p.y + 5, none, false); assert!(a.lasso.is_some() && a.grip.is_none()); a.moved(x - 300, q.y + 8); assert_eq!(a.sel.len(), 4); shot(&mut a, &out, "01 a box"); a.moved(x - 200, p.y + 40); assert_eq!(a.sel.len(), 2); a.release(); assert!(a.lasso.is_none() && a.sel.len() == 2);
    // Ctrl turns round what it touches, and without it everything begins anew.
    let p = r(&mut a, 4); a.press(x, p.y + 5, ctrl, false); let q = r(&mut a, 7); a.moved(x - 90, q.y + 5); let s: Vec<usize> = (0..12).filter(|i| a.sel.contains(&a.shown[*i])).collect(); assert_eq!(s, [3, 5, 6, 7]); a.release();
    // On a name dragging takes the file along, chosen or not. A short click beside it still chooses that one.
    let n = a.names.iter().find(|n| n.0 == 9).unwrap().1; a.press(n.x + 30, n.y + 9, none, false); assert!(a.lasso.is_none() && a.grip.is_some()); a.release(); let p = r(&mut a, 10); a.press(x, p.y + 9, none, false); a.release(); assert_eq!(a.sel.iter().copied().collect::<Vec<_>>(), [a.shown[10]]);
    // Over the edge the list rolls on, and all of it on the way is chosen.
    let p = r(&mut a, 8); a.press(x, p.y + 5, none, false); a.moved(x - 50, 759); let l = a.cells.r; a.moved(x - 50, l.bottom() + 60); for _ in 0..40 { assert!(a.lasso_rolls()); a.draw(1180, 760); } let last = a.shown.len() - 1; assert!(a.sel.contains(&a.shown[last]) && a.sel.contains(&a.shown[8]) && !a.sel.contains(&a.shown[7])); assert_eq!(a.sel.len(), last - 7); assert_eq!(a.lasso_to(), true); shot(&mut a, &out, "02 rolled on"); a.release(); assert!(!a.lasso_rolls());
    // The same with pictures.
    a.act(Act::View(View::Large), none); calm(&mut a); a.scroll = 0; a.draw(1180, 760); let c = a.cells; let gap = (c.r.x + 2, c.r.y + 2); a.press(gap.0, gap.1, none, false); assert!(a.lasso.is_some()); a.moved(c.r.x + c.w * 2 - 20, c.r.y + c.h + 60); assert_eq!(a.sel.len(), 4); shot(&mut a, &out, "03 pictures"); a.release();
}

#[test]
fn the_path_as_text() {
    for (t, w) in [("C:", "C:\\"), ("C:/Some/folder/", "C:\\Some\\folder\\"), ("file:///C:/a", "C:\\a"), ("..\\b", "D:\\x\\b"), ("sub", "D:\\x\\y\\sub"), ("\\top", "D:\\top"), ("\\\\pc\\share", "\\\\pc\\share"), ("100% sure", "D:\\x\\y\\100% sure"), ("%SystemDrive%\\a", "C:\\a")] { assert_eq!(crate::app::whole(t, "D:\\x\\y"), w, "{t}"); }
    let (_g, d) = ground("Address"); let out = d.join("pictures"); let d = d.join("Town"); fs::create_dir_all(&out).unwrap(); fs::create_dir(&d).unwrap(); town(&d); let root = d.to_str().unwrap().to_string(); let none = Mods::default(); let ctrl = Mods { ctrl: true, ..none };
    let mut a = App::new(Arc::new(|| {}), 1.0); a.go(&root); calm(&mut a); let text = |a: &App| a.address.as_ref().unwrap().text.iter().collect::<String>();
    // All of it is chosen: copied at once, or typed and pasted over.
    a.draw(1180, 760); let r = a.hits.iter().find(|h| h.1 == Act::Address).unwrap().0; a.press(r.right() - 4, r.y + 9, none, false); assert!(text(&a) == root && a.address.as_ref().unwrap().some()); shot(&mut a, &out, "01 the path"); a.key(Key::Letter('C'), ctrl); assert_eq!(a.copy.take().unwrap(), root); assert!(!a.can_paste());
    a.paste(&format!("\"{root}\\Harbour\"\r\n")); assert_eq!(text(&a), format!("{root}\\Harbour")); a.key(Key::Enter, none); calm(&mut a); assert!(a.address.is_none() && a.path == format!("{root}\\Harbour"));
    // A file is chosen in its folder. What isn't there is said, and the text stays to be put right.
    a.key(Key::Letter('L'), ctrl); a.paste(&format!("{root}\\Ship 07.txt")); a.key(Key::Enter, none); calm(&mut a); assert_eq!((a.path.as_str(), a.chosen()[0].name.as_str()), (root.as_str(), "Ship 07.txt")); a.key(Key::Letter('D'), Mods { alt: true, ..none }); for c in "Nowhere".chars() { a.letter(c as u16); } a.key(Key::Enter, none); assert!(text(&a) == "Nowhere" && a.said.is_some()); a.key(Key::Home, none); for _ in 0..7 { a.key(Key::Delete, none); } for c in "market".chars() { a.letter(c as u16); } a.key(Key::Enter, none); calm(&mut a); assert!(a.path.to_lowercase().ends_with("\\market"));
    // Esc leaves everything as it was, and so does a click somewhere else.
    let p = a.path.clone(); a.key(Key::Letter('L'), ctrl); a.key(Key::Escape, none); assert!(a.address.is_none() && a.path == p); a.key(Key::Letter('L'), ctrl); a.draw(1180, 760); a.press(700, 600, none, false); a.release(); assert!(a.address.is_none() && a.path == p);
}

/// Everything of other programs behind one line at the end, as it comes. It opens at once, whether they have answered or not.
#[test]
fn show_more() {
    let (_g, d) = ground("More"); let out = d.join("pictures"); let d = d.join("Town"); fs::create_dir_all(&out).unwrap(); fs::create_dir(&d).unwrap(); town(&d); fs::create_dir_all(crate::bin::home()).unwrap(); let none = Mods::default();
    let mut a = App::new(Arc::new(|| {}), 1.0); a.go(d.to_str().unwrap()); calm(&mut a); let last = |a: &App| words(a, 0).len() - 2; /* the very last is Windows' own */ let theirs = || vec![e(1, "open", "Open"), e(2, "", "Weigh it"), e(3, "Zakki", "Edit in Zakki"), Entry { more: Some(4), ..e(4, "", "Paint it") }, e(5, "", "Send it away")];
    // They answer first: nothing moves and no second card comes by itself. Then the mouse rests on the line.
    on(&mut a, "Film.mp4"); let was = a.menu.as_ref().unwrap().cards[0].at; let i = last(&a); assert_eq!(words(&a, 0)[i], "Show more"); assert!(!words(&a, 0).contains(&"Edit in Zakki".into())); say(&mut a, None, theirs()); let m = a.menu.as_ref().unwrap(); assert_eq!((m.cards.len(), m.cards[0].at), (1, was)); let p = at(&mut a, &Act::Fold(0, i)); rest(&mut a, p.0, p.1);
    assert_eq!(words(&a, 1), ["Weigh it", "Paint it", "Send it away"]); shot(&mut a, &out, "11 show more"); let p = at(&mut a, &Act::Fold(1, 1)); rest(&mut a, p.0, p.1); say(&mut a, Some(4), vec![e(9, "", "Red")]); assert_eq!(words(&a, 2), ["Red"]); click(&mut a, Act::Other(9)); assert!(a.menu.is_none());
    // Opened before they answer: it says so, and fills while it is open. Nobody answers, or nobody has anything.
    on(&mut a, "Ship 01.txt"); let i = last(&a); click(&mut a, Act::Fold(0, i)); a.draw(1180, 760); assert_eq!(words(&a, 1), ["Looking …"]); say(&mut a, None, theirs()); assert_eq!(words(&a, 1), ["Weigh it", "Paint it", "Send it away"]); a.menu = None;
    on(&mut a, "Ship 01.txt"); click(&mut a, Act::Fold(0, i)); a.others(Said::Lost); assert_eq!(words(&a, 1), ["Nothing here"]); a.menu = None; on(&mut a, "Ship 01.txt"); say(&mut a, None, vec![]); click(&mut a, Act::Fold(0, i)); assert_eq!(words(&a, 1), ["Nothing here"]); a.menu = None;
    // By keys: the last line, into it, and back.
    on(&mut a, "Ship 02.txt"); say(&mut a, None, theirs()); a.key(Key::End, none); a.key(Key::Up, none); a.key(Key::Right, none); assert_eq!((a.menu.as_ref().unwrap().card, a.menu_at), (1, Some(0))); a.key(Key::Left, none); assert_eq!(a.menu_at, Some(last(&a))); a.menu = None;
    // A line that isn't wanted stays away, and comes back. Our own apps can be left out as well, wherever they would stand.
    assert_eq!(like::lines(), [("Paint it".into(), true), ("Send it away".into(), true), ("Weigh it".into(), true)]); a.act(Act::Line("Paint it".into()), none); like::set(K::Zakki, 1); on(&mut a, "Ship 03.txt"); say(&mut a, None, theirs()); let i = last(&a); assert!(!words(&a, 0).contains(&"Edit in Zakki".into()) && words(&a, 0).contains(&"Compress".into())); click(&mut a, Act::Fold(0, i)); assert_eq!(words(&a, 1), ["Weigh it", "Send it away"]); a.menu = None;
    a.act(Act::Settings, none); a.act(Act::Part(like::Part::Menu), none); shot(&mut a, &out, "12 the menu in the settings"); click(&mut a, Act::Line("Paint it".into())); assert!(like::wanted("Paint it")); click(&mut a, Act::AsItCame(like::Part::Menu)); assert_eq!(like::get(K::Zakki), 0);
    // Never: no line and no card, but what Windows does for Kaidō itself still works.
    like::set(K::Others, 2); a.act(Act::Settings, none); a.key(Key::Escape, none); on(&mut a, "Ship 04.txt"); say(&mut a, None, theirs()); assert!(a.menu.as_ref().unwrap().cards.len() == 1 && !words(&a, 0).contains(&"Show more".into())); a.menu = None; a.work.end(); a.pics.end();
}

/// On a screen the menu opens with its corner at the mouse, wherever the window ends, and only as far as the screen goes.
#[test]
fn the_menu_opens_at_the_mouse() {
    let (_g, d) = ground("Corner"); fs::write(d.join("a letter.txt"), "Dear harbour").unwrap(); let mut a = App::new(Arc::new(|| {}), 1.0); a.go(d.to_str().unwrap()); calm(&mut a); let row = at(&mut a, &Act::Row(0));
    // The window stands in the middle of a large screen, seen from its own corner.
    let desk = R::new(-700, -300, 2560, 1400); for (x, y) in [row, (600, 640), (1100, 650), (600, 200)] { a.desk = Some(desk); a.menu = None; a.draw(1180, 760); a.context(x, y); a.desk = Some(desk); a.draw(1180, 760); let c = a.menu.as_ref().unwrap().cards[0].at; let full = a.sheets[0].h == c.h; assert_eq!((c.x, c.y, full), (x, y.min(desk.bottom() - c.h), true));
        // What is drawn there is where it can be clicked, and heard.
        let v: Vec<R> = a.hits.iter().filter(|h| !matches!(h.1, Act::Shut | Act::Nothing | Act::Win(_))).map(|h| h.0).collect(); assert!(v.len() > 4 && v.iter().all(|r| c.has(r.x, r.y) && c.has(r.right() - 1, r.bottom() - 1)), "{c:?} {v:?}"); let t = a.describe(); assert!(t.nodes.iter().any(|n| n.name.starts_with("Properties")));
        // A menu behind a line stands beside it, on a sheet of its own.
        let i = a.menu.as_ref().unwrap().cards[0].lines.iter().position(|l| matches!(l.more, Some(crate::app::menu::More::Here(_)))); if let Some(i) = i { let r = a.hits.iter().find(|h| h.1 == Act::Fold(0, i)).unwrap().0; a.act(Act::Fold(0, i), Mods::default()); a.draw(1180, 760); let k = a.menu.as_ref().unwrap().cards[1].at; assert!(k.x >= c.right() - 6 && (k.y - r.y).abs() < 12 && a.sheets[1].w == k.w, "{c:?} {r:?} {k:?}"); } }
    // Near the end of the screen it moves up and aside just as far as it has to, and never beyond.
    let small = R::new(-20, -20, 1220, 800); a.menu = None; a.draw(1180, 760); a.context(1150, 700); a.desk = Some(small); a.draw(1180, 760); let c = a.menu.as_ref().unwrap().cards[0].at; assert_eq!((c.right(), c.bottom()), (small.right(), small.bottom())); assert!(c.has(1150, 700));
    // One that is longer than the screen rolls. A line more doesn't move it.
    let low = R::new(-20, 0, 1220, 300); a.desk = Some(low); a.draw(1180, 760); let c = a.menu.as_ref().unwrap().cards[0].at; assert_eq!((c.y, c.h), (0, 300)); a.desk = Some(desk); a.menu = None; a.draw(1180, 760); a.context(600, 400); a.desk = Some(desk); a.draw(1180, 760); let was = a.menu.as_ref().unwrap().cards[0].at; let l = a.menu.as_ref().unwrap().cards[0].lines[1].clone(); for _ in 0..4 { a.menu.as_mut().unwrap().cards[0].lines.push(l.clone()); } a.draw(1180, 760); let c = a.menu.as_ref().unwrap().cards[0].at; assert_eq!((c.x, c.y), (was.x, was.y)); assert!(c.h > was.h);
    a.work.end(); a.pics.end();
}

/// Each kind of file has lines of its own, with our programs. Several at once as well, as far as one program takes all of them.
#[test]
fn every_kind_has_its_own() {
    let (_g, d) = ground("Kinds"); let out = d.join("pictures"); let t = d.join("Town"); fs::create_dir_all(&out).unwrap(); fs::create_dir(&t).unwrap(); fs::create_dir(t.join("Harbour")).unwrap(); let none = Mods::default();
    for n in ["a.mp4", "b.mkv", "c.png", "d.flac", "e.pdf", "f.zip", "g.7z", "h.exe", "i.lnk", "j.iso", "k.txt", "l.xyz"] { fs::write(t.join(n), "made up").unwrap(); }
    // To a program, to a text, and to a program that isn't there any more.
    for (n, to) in [("m.lnk", "C:\\Windows\\System32\\cmd.exe".to_string()), ("n.lnk", t.join("k.txt").to_str().unwrap().into()), ("o.lnk", t.join("gone.BAT").to_str().unwrap().into())] { crate::setup::tests::foreign(Path::new(&to), &t.join(n)); }
    let mut a = App::new(Arc::new(|| {}), 1.0); a.go(t.to_str().unwrap()); calm(&mut a);
    for (n, w) in [("m.lnk", vec!["Run as administrator", "Go where it leads"]), ("n.lnk", vec!["Go where it leads"]), ("o.lnk", vec!["Run as administrator", "Go where it leads"]), ("a.mp4", vec!["Play in Dōga"]), ("c.png", vec!["Look at it in Gazou", "Use as desktop background"]), ("d.flac", vec!["Play in Ongaku"]), ("e.pdf", vec!["Read in Shorui"]), ("h.exe", vec!["Run as administrator"]), ("i.lnk", vec!["Go where it leads"]), ("j.iso", vec!["Open as a drive"]), ("k.txt", vec!["Edit in Zakki"]), ("l.xyz", vec![])] {
        on(&mut a, n); let all = words(&a, 0); let mut want = w.clone(); want.push("Open with"); assert_eq!(all[5..5 + want.len()], want[..], "{n}: {all:?}"); shot(&mut a, &out, &format!("kind {n}")); a.menu = None;
    }
    on(&mut a, "f.zip"); let all = words(&a, 0); assert_eq!(all[6..9], ["Extract here", "Extract to its own folder", "Extract to …"]); shot(&mut a, &out, "kind f.zip"); a.menu = None; on(&mut a, "Harbour"); assert!(words(&a, 0).contains(&"Compress".into()));  a.menu = None;
    // Several.
    let mut many = |v: &[&str], first: &[&str]| { a.sel.clear(); for n in v { let i = a.rows.iter().position(|r| r.name == *n).unwrap() as u32; a.sel.insert(i); } let i = a.shown.iter().position(|i| a.rows[*i as usize].name == v[0]).unwrap(); a.draw(1180, 760); let p = at(&mut a, &Act::Row(i)); a.context(p.0, p.1); a.draw(1180, 760); let w = words(&a, 0); assert_eq!(w[4..4 + first.len()], *first, "{v:?}: {w:?}"); assert!(!w.contains(&"Extract to...".into()) && !w.contains(&"Run as administrator".into())); shot(&mut a, &out, &format!("many {}", v.join(" "))); a.menu = None; };
    many(&["a.mp4", "b.mkv"], &["Play in Dōga", "Compress"]); many(&["f.zip", "g.7z"], &["Extract here", "Extract each to its own folder", "Extract all to …"]); many(&["a.mp4", "Harbour"], &["Compress"]); many(&["f.zip", "k.txt"], &["Compress"]);
    // Somebody doesn't want them.
    like::set(K::Openers, 1); on(&mut a, "a.mp4"); assert_eq!(words(&a, 0)[5], "Open with"); a.menu = None; on(&mut a, "k.txt"); assert_eq!(words(&a, 0)[5], "Edit in Zakki"); a.act(Act::Settings, none); a.act(Act::Part(like::Part::Menu), none); shot(&mut a, &out, "the settings"); like::reset(like::Part::Menu);
}

/// Programs can be pinned if Noren is there, and only programs. The menu asks once, says how it is now, and Windows' own lines for the same thing stay away.
#[test]
fn a_program_is_pinned() {
    use crate::pins::{MADE_UP, Place}; use crate::app::menu::Deed;
    let (_g, d) = ground("Pins"); let out = d.join("pictures"); let d = d.join("Tools"); fs::create_dir_all(&out).unwrap(); fs::create_dir(&d).unwrap(); fs::create_dir(d.join("Harbour")).unwrap(); for n in ["Ship 01.txt", "Anchor light.exe", "Ring bell.BAT", "Winch.cmd", "Old chart.lnk", "Crane.msi"] { fs::write(d.join(n), "made up").unwrap(); } let root = d.to_str().unwrap().to_string(); let none = Mods::default(); fs::create_dir_all(crate::bin::home()).unwrap(); like::set(K::Others, 1);
    let mut a = App::new(Arc::new(|| {}), 1.0); a.go(&root); calm(&mut a); let pins = |a: &App| words(a, 0).into_iter().filter(|w| w.contains("in to ") || w.contains("npin ")).collect::<Vec<_>>(); let asked = || std::mem::take(&mut MADE_UP.lock().unwrap().1); let be = |n: u32| MADE_UP.lock().unwrap().0 = n; let exe = d.join("Anchor light.exe").to_str().unwrap().to_string();
    // No Noren, or an older one.
    on(&mut a, "Anchor light.exe"); assert_eq!(asked(), [(0x4e80, exe.clone())]); assert!(pins(&a).is_empty()); say(&mut a, None, vec![e(1, "PinToStartScreen", "Pin to Start"), e(2, "taskbarpin", "Pin to tas&kbar")]); assert_eq!(words(&a, 1).len(), 2, "then Windows' own are as good"); a.key(Key::Escape, none);
    // Without its taskbar only the one, and with it both. What is pinned can be taken off.
    for (n, want) in [(1, vec!["Pin to Start"]), (3, vec!["Unpin from Start"]), (5, vec!["Pin to Start", "Pin to taskbar"]), (15, vec!["Unpin from Start", "Unpin from taskbar"])] { be(n); on(&mut a, "Anchor light.exe"); assert_eq!(pins(&a), want, "{n}"); a.key(Key::Escape, none); }
    be(5); for n in ["Ring bell.BAT", "Winch.cmd", "Old chart.lnk"] { on(&mut a, n); assert_eq!(pins(&a).len(), 2, "{n}"); a.key(Key::Escape, none); } asked(); for n in ["Crane.msi", "Harbour", "Ship 01.txt"] { on(&mut a, n); assert!(pins(&a).is_empty(), "{n}"); a.key(Key::Escape, none); } assert!(asked().is_empty(), "nobody is asked about those");
    // Windows' own stay away as far as ours are there.
    on(&mut a, "Anchor light.exe"); say(&mut a, None, vec![e(1, "PinToStartScreen", "An Start anheften"), e(2, "taskbarpin", "An Taskleiste anheften"), e(3, "", "Weigh it")]); assert_eq!(words(&a, 1), ["Weigh it"]); shot(&mut a, &out, "p1 pins"); asked();
    for (w, yes, no, s1, s2) in [(Place::Start, 0x4e81, 0x4e82, "“Anchor light.exe” is pinned to Start.", "“Anchor light.exe” is no longer pinned to Start."), (Place::Bar, 0x4e83, 0x4e84, "“Anchor light.exe” is pinned to the taskbar.", "“Anchor light.exe” is no longer pinned to the taskbar.")] { for (b, num, s) in [(true, yes, s1), (false, no, s2)] {
        if a.menu.is_none() { on(&mut a, "Anchor light.exe"); } asked(); click(&mut a, Act::Deed(Deed::Pin(w, b))); assert!(a.menu.is_none()); calm(&mut a); assert_eq!(asked(), [(num, exe.clone())]); assert_eq!(a.said.as_ref().unwrap().0, s); } }
    // It was gone in between: that is said, and nothing else happens.
    on(&mut a, "Anchor light.exe"); be(0); click(&mut a, Act::Deed(Deed::Pin(Place::Start, true))); calm(&mut a); let t = a.said.as_ref().unwrap(); assert!(t.0.starts_with("Noren couldn't do that") && t.1 == Tone::Bad, "{}", t.0); shot(&mut a, &out, "p2 not now");
    be(13); for l in crate::words::Lang::ALL { crate::words::set(l); on(&mut a, "Anchor light.exe"); shot(&mut a, &out, &format!("p3 {}", l.tag())); let w = words(&a, 0); assert!(l.tag() == "en" || !w.iter().any(|w| w == "Pin to Start" || w == "Unpin from taskbar"), "{w:?}"); a.key(Key::Escape, none); } crate::words::set(crate::words::Lang::En);
}

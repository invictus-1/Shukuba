//! Columns, what a folder is sorted by, holding something at the edge, tabs taken along, and pins.
use crate::{app::{columns::ALL, side::{Group, One}, *}, like::{self, K}, list::By, safe_test::ground};
use std::{fs, path::Path, sync::Arc, time::{Duration, Instant}};

fn calm(a: &mut App) { let t = Instant::now(); let (mut quiet, mut looks) = (Instant::now(), 0); while looks < 20 || quiet.elapsed() < Duration::from_millis(60) { looks += 1; if a.news() || a.work.busy() || a.work.courier.busy() || a.waits.is_some() || !a.pair.far.as_ref().is_none_or(|o| o.is_calm()) { quiet = Instant::now(); looks = 0; } assert!(t.elapsed().as_secs() < 20, "never came to rest"); std::thread::sleep(Duration::from_millis(1)); } }
fn shot(a: &mut App, d: &Path, n: &str) { a.draw(1180, 760); a.cv.png(&d.join(format!("{n}.png"))); }
fn new() -> App { let mut a = App::new(Arc::new(|| {}), 1.0); a.places = vec![]; a }
fn spot(a: &mut App, w: &Act) -> crate::gfx::R { a.draw(1180, 760); a.hits.iter().rev().find(|h| h.1 == *w).unwrap_or_else(|| panic!("no {w:?}")).0 }
fn mid(a: &mut App, w: &Act) -> (i32, i32) { let r = spot(a, w); (r.x + r.w / 2, r.y + r.h / 2) }
fn heads(a: &mut App) -> Vec<By> { a.draw(1180, 760); a.headed.iter().map(|h| h.0).collect() }
fn wide(a: &mut App, b: By) -> i32 { a.draw(1180, 760); a.headed.iter().find(|h| h.0 == b).unwrap().2 }
fn drag(a: &mut App, from: (i32, i32), to: (i32, i32)) { let none = Mods::default(); a.press(from.0, from.1, none, false); for i in 1..=6 { a.moved(from.0 + (to.0 - from.0) * i / 6, from.1 + (to.1 - from.1) * i / 6); a.draw(1180, 760); } a.release(); }
fn end(mut a: App) { a.leaves(); side::written(); a.work.end(); a.pics.end(); }

/// A file from before yesterday shows its year, in every language and every width, and nothing of it is cut off.
#[test]
fn the_year_is_always_there() {
    use crate::words::{self, Lang}; let (_g, d) = ground("Years"); let out = d.parent().unwrap().parent().unwrap().join("shots"); fs::create_dir_all(&out).unwrap();
    let day = std::time::Duration::from_secs(86_400); let years = d.join("Logbook"); fs::create_dir(&years).unwrap();
    for (i, n) in [0u32, 1, 20, 95, 130, 400, 2000].into_iter().enumerate() { let f = years.join(format!("{i} entry.txt")); fs::write(&f, b"made up").unwrap(); fs::File::options().write(true).open(&f).unwrap().set_modified(std::time::SystemTime::now() - day * n).unwrap(); }
    for l in Lang::ALL { words::set(l); let mut a = new(); a.go(years.to_str().unwrap()); calm(&mut a);
        for w in [1180, 760] { a.cv.cut.clear(); a.draw(w, 620); a.cv.png(&out.join(format!("d9 years {l:?} {w}.png"))); let dates: Vec<_> = a.cv.cut.iter().filter(|c| c.0.contains("20") && c.0.contains(':')).collect(); assert!(dates.is_empty(), "{l:?} {w}: {dates:?}"); }
        for i in &a.shown { let r = &a.rows[*i as usize]; let s = crate::list::day(r.time, a.now); if !r.name.starts_with(['0', '1']) { assert!(s.contains("20"), "{l:?} {s}"); } } end(a); }
    words::set(Lang::En);
}
#[test]
fn columns_and_what_a_folder_is_sorted_by() {
    let (_g, d) = ground("Columns"); let out = d.parent().unwrap().parent().unwrap().join("shots"); fs::create_dir_all(&out).unwrap(); let none = Mods::default(); let p = |n: &str| d.join(n).to_str().unwrap().to_string(); for f in ["Boats", "Nets"] { fs::create_dir(d.join(f)).unwrap(); for (i, e) in ["txt", "png", "zip", "mp3"].iter().enumerate() { fs::write(d.join(f).join(format!("{} {f}.{e}", ["d", "a", "c", "b"][i])), vec![b'x'; 10 * (i + 1)]).unwrap(); } }
    let mut a = new(); a.go(&p("Boats")); calm(&mut a); let names = |a: &App| a.shown.iter().map(|i| a.rows[*i as usize].name[..1].to_string()).collect::<String>(); assert_eq!(heads(&mut a), [By::Name, By::Kind, By::Time, By::Size]); assert_eq!(names(&a), "abcd"); shot(&mut a, &out, "d0 columns");
    // A click sorts, and the folder keeps it. Another one doesn't get it.
    let click = |a: &mut App, b: By| { let h = spot(a, &Act::Head(b)); a.press(h.x + 5, h.y + h.h / 2, none, false); a.release(); }; click(&mut a, By::Size); assert_eq!((names(&a), a.by, a.down), ("bcad".into(), By::Size, true)); click(&mut a, By::Size); assert_eq!(names(&a), "dacb"); a.go(&p("Nets")); calm(&mut a); assert_eq!((names(&a), a.by), ("abcd".into(), By::Name)); a.go(&p("Boats")); calm(&mut a); assert_eq!((names(&a), a.by, a.down), ("dacb".into(), By::Size, false));
    a.go(&p("Boats").to_uppercase()); calm(&mut a); assert_eq!((names(&a), a.path == p("Boats")), ("dacb".into(), true));
    // The edge between two moves with the mouse: one gets what the other gives, and all together stay as wide.
    let all = |a: &App| a.headed.iter().map(|h| h.2).sum::<i32>(); let (n, k, t) = (wide(&mut a, By::Name), wide(&mut a, By::Kind), wide(&mut a, By::Time)); let sum = all(&a); let e = mid(&mut a, &Act::Rim(By::Name)); drag(&mut a, e, (e.0 - 100, e.1)); assert_eq!((wide(&mut a, By::Name), wide(&mut a, By::Kind), wide(&mut a, By::Time), all(&a)), (n - 100, k + 100, t, sum));
    let e = mid(&mut a, &Act::Rim(By::Kind)); drag(&mut a, e, (e.0 + 60, e.1)); assert_eq!((wide(&mut a, By::Name), wide(&mut a, By::Kind), wide(&mut a, By::Time)), (n - 100, k + 160, t - 60)); assert_eq!(names(&a), "dacb");
    // Pulled too far it stops, and the name never goes.
    let e = mid(&mut a, &Act::Rim(By::Name)); drag(&mut a, e, (0, e.1)); assert_eq!(wide(&mut a, By::Name), 114); assert_eq!(all(&a), sum); shot(&mut a, &out, "d1 name narrow"); let e = mid(&mut a, &Act::Rim(By::Name)); drag(&mut a, e, (1500, e.1)); assert_eq!((wide(&mut a, By::Kind), wide(&mut a, By::Time), wide(&mut a, By::Size), all(&a)), (56, 56, 56, sum));
    let e = mid(&mut a, &Act::Rim(By::Name)); a.press(e.0, e.1, none, true); a.release(); assert_eq!((wide(&mut a, By::Name), wide(&mut a, By::Kind)), (n, k)); let e = mid(&mut a, &Act::Rim(By::Kind)); a.press(e.0, e.1, none, true); a.release(); assert!(wide(&mut a, By::Kind) < k);
    // Taken along to another place. Let go where it was, it neither moves nor sorts.
    let h = mid(&mut a, &Act::Head(By::Size)); let to = spot(&mut a, &Act::Head(By::Name)); a.press(h.0, h.1, none, false); a.moved(to.x + 200, h.1); a.moved(to.x + 4, h.1); shot(&mut a, &out, "d2 taken along"); a.release(); assert_eq!(heads(&mut a), [By::Size, By::Name, By::Kind, By::Time]); assert_eq!(a.by, By::Size); shot(&mut a, &out, "d3 size in front"); let t = a.describe(); assert!(t.nodes.iter().any(|n| n.name.starts_with("a Boats.png, 20 B")), "{:?}", t.nodes.iter().map(|n| &n.name).collect::<Vec<_>>());
    let h = mid(&mut a, &Act::Head(By::Name)); let to = spot(&mut a, &Act::Head(By::Time)); drag(&mut a, h, (to.right() + 5, h.1)); assert_eq!(heads(&mut a), [By::Size, By::Kind, By::Time, By::Name]); shot(&mut a, &out, "d4 name last"); let h = mid(&mut a, &Act::Head(By::Kind)); drag(&mut a, h, (h.0 + 12, h.1)); assert_eq!((heads(&mut a), a.by), (vec![By::Size, By::Kind, By::Time, By::Name], By::Size));
    // More of them, from the menu on a heading.
    let h = mid(&mut a, &Act::Head(By::Kind)); a.context(h.0, h.1); a.draw(1180, 760); let w: Vec<String> = a.menu.as_ref().unwrap().items().iter().map(|l| l.words.clone()).collect(); assert_eq!(w, ["Kind", "Changed", "Size", "Made", "Last opened", "Ending", "Attributes", "As it came"]); shot(&mut a, &out, "d5 menu"); a.menu = None; for b in [By::Made, By::End, By::Marks] { a.act(Act::Shown(b), none); } a.act(Act::Shown(By::Kind), none); shot(&mut a, &out, "d6 others"); assert!(!heads(&mut a).contains(&By::Kind) && heads(&mut a).contains(&By::End));
    let i = a.rows.iter().position(|r| r.name.starts_with('a')).unwrap(); assert_eq!(a.said_in(By::End, i), ".png"); assert!(!a.said_in(By::Made, i).is_empty()); assert_eq!(a.said_in(By::Marks, i), ""); a.act(Act::Head(By::End), none); assert_eq!(names(&a), "badc"); assert_eq!(crate::list::marks(0x23), "Read-only, Hidden");
    // All of them in every width, and in every view.
    for b in [By::Kind, By::Seen] { a.act(Act::Shown(b), none); } for w in [1600, 1180, 800, 560, 420] { a.draw(w, 700); assert!(a.headed.iter().any(|h| h.0 == By::Name && h.2 >= 100), "{w}"); let v = a.headed.clone(); assert!(v.windows(2).all(|p| p[0].1 + p[0].2 == p[1].1)); } a.draw(1600, 700); a.cv.png(&out.join("d7 all.png"));
    // Kept for the next start. The path is told to nobody but this file.
    end(a); let mut b = new(); b.go(&p("Boats")); calm(&mut b); assert_eq!((names(&b), b.by), ("badc".into(), By::End)); b.draw(1600, 700); assert_eq!(b.headed.len(), 8); b.act(Act::ShownBack, none); assert_eq!(heads(&mut b), [By::Name, By::Kind, By::Time, By::Size]); assert_eq!(ALL.len(), 8); end(b);
}

#[test]
fn held_at_the_edge_it_rolls_on() {
    let (_g, d) = ground("Held"); let p = |n: &str| d.join(n).to_str().unwrap().to_string(); for f in ["Far", "Near"] { fs::create_dir(d.join(f)).unwrap(); for i in 0..200 { fs::write(d.join(f).join(format!("{f} {i:03}.txt")), "x").unwrap(); } }
    let mut a = new(); a.go(&p("Near")); calm(&mut a); a.draw(1180, 760); let v = vec![format!("{}\\Far 001.txt", p("Far"))]; let (r, c) = (a.list_at, a.cells); let x = c.r.x + 300;
    let roll = |a: &mut App, x: i32, y: i32| { let was = a.scroll; a.over(x, y, &v, 0, 3); for _ in 0..4 { std::thread::sleep(Duration::from_millis(50)); a.held_rolls(); } a.scroll - was };
    // In the middle it rests. Near the end and on the headings it rolls, further out faster.
    assert_eq!(roll(&mut a, x, c.r.y + 200), 0); let slow = roll(&mut a, x, c.r.bottom() - 20); assert!(slow > 0); let fast = roll(&mut a, x, r.bottom() + 0); assert!(fast >= slow, "{slow} {fast}"); a.wheel(-60); assert!(a.scroll > 60); let up = roll(&mut a, x, c.r.y + 10); assert!(up < 0); let more = roll(&mut a, x, r.y + 2); assert!(more <= up && more < 0, "{up} {more}");
    // The wheel turns too, but only while something is held.
    let was = a.scroll; assert!(a.held_wheel(-6)); assert!(a.scroll > was); a.pulled(); assert!(!a.held_wheel(-6)); assert!(!a.held_rolls()); calm(&mut a);
    // Over the other half that one rolls, and not this one.
    a.key(Key::F9, Mods::default()); a.draw(1180, 760); calm(&mut a); a.next_to(&p("Far")); calm(&mut a); a.draw(1180, 760); let o = a.pair.far.as_ref().unwrap(); let (ox, oy) = (o.list_at.x + 100, o.list_at.bottom() - 12); let (mine, theirs) = (a.scroll, a.far_scroll()); roll(&mut a, ox, oy); assert_eq!(a.scroll, mine); assert!(a.far_scroll() > theirs); let t = a.far_scroll(); assert!(a.held_wheel(-3)); assert!(a.far_scroll() > t && a.scroll == mine); a.pulled(); end(a);
}

#[test]
fn over_to_the_other_half() {
    let (_g, d) = ground("Over"); let out = d.parent().unwrap().parent().unwrap().join("shots"); fs::create_dir_all(&out).unwrap(); let none = Mods::default(); let p = |n: &str| d.join(n).to_str().unwrap().to_string(); for f in ["Boats", "Nets", "Ropes"] { fs::create_dir(d.join(f)).unwrap(); for i in 0..5 { fs::write(d.join(f).join(format!("{f} {i}.txt")), "x").unwrap(); } }
    let mut a = new(); a.go(&p("Boats")); calm(&mut a); a.key(Key::F9, none); a.draw(1180, 760); calm(&mut a); a.draw(1180, 760);
    // Both show the same folder: it says so, instead of doing nothing.
    let o = a.pair.far.as_ref().unwrap().list_at; let there = (o.x + 120, o.y + 200); let v = vec![format!("{}\\Boats 1.txt", p("Boats"))]; assert_eq!(a.over(there.0, there.1, &v, 0, 3), 0); assert!(a.aimed.as_ref().unwrap().words.contains("is in “Boats” already")); shot(&mut a, &out, "e0 already there"); a.dropped(&v, 0); a.pulled(); calm(&mut a); a.next_to(&p("Nets")); calm(&mut a); a.draw(1180, 760);
    // Taken beside its name and pulled over there, the file comes along. Inside the own half it stays the box that chooses.
    let r = spot(&mut a, &Act::Row(2)); let from = (r.right() - 30, r.y + r.h / 2); a.press(from.0, from.1, none, false); a.moved(from.0 - 60, from.1 + 60); a.draw(1180, 760); assert!(a.pull_out.is_none() && a.sel.len() > 1); a.moved(there.0, there.1); let got = a.pull_out.take().unwrap(); assert_eq!(got.0, [format!("{}\\Boats 2.txt", p("Boats"))]); assert_eq!(a.sel.len(), 1);
    let e = a.over(there.0, there.1, &got.0, 0, 3); assert_eq!(e, 2); a.dropped(&got.0, e); a.pulled(); calm(&mut a); assert!(d.join("Nets/Boats 2.txt").exists() && !d.join("Boats/Boats 2.txt").exists());
    // From the empty space it only chooses, however far it is pulled.
    let l = a.list_at; let low = (l.x + 200, l.bottom() - 40); a.press(low.0, low.1, none, false); a.moved(low.0 + 40, low.1 - 40); a.moved(there.0, there.1); assert!(a.pull_out.is_none()); a.release();
    // Tabs: into another order, and over to the other half.
    a.new_tab(&p("Ropes"), true); calm(&mut a); let tabs = |a: &App| (0..a.tabs.len()).map(|i| last(a.tab_path(i)).to_string()).collect::<Vec<_>>(); assert_eq!(tabs(&a), ["Boats", "Ropes"]); let h = mid(&mut a, &Act::Tab(1)); let to = spot(&mut a, &Act::Tab(0)); a.press(h.0, h.1, none, false); a.moved(h.0 - 20, h.1); a.moved(to.x + 5, h.1); assert!(a.tab_taken()); shot(&mut a, &out, "e1 a tab taken"); a.release(); assert_eq!((tabs(&a), a.tab, a.path == p("Ropes")), (vec!["Ropes".into(), "Boats".into()], 0, true));
    let h = mid(&mut a, &Act::Tab(0)); a.press(h.0, h.1, none, false); a.moved(h.0 + 40, h.1 + 20); a.moved(there.0, there.1); shot(&mut a, &out, "e2 a tab over there"); a.release(); calm(&mut a); assert_eq!((a.path == p("Ropes"), a.pair.second, tabs(&a)), (true, true, vec!["Boats".into(), "Nets".into(), "Ropes".into()])); a.turn(); assert_eq!(tabs(&a), ["Boats"]); a.turn(); calm(&mut a); assert_eq!(a.rows.len(), 5);
    // A small move is only a click.
    let h = mid(&mut a, &Act::Tab(0)); a.press(h.0, h.1, none, false); a.moved(h.0 + 3, h.1); a.release(); calm(&mut a); assert_eq!(a.path, p("Boats")); end(a);
}

#[test]
fn pinned_under_what_is_used_often() {
    let (_g, d) = ground("Pins"); let out = d.parent().unwrap().parent().unwrap().join("shots"); fs::create_dir_all(&out).unwrap(); let none = Mods::default(); let p = |n: &str| d.join(n).to_str().unwrap().to_string(); let all = ["Boats", "Nets", "Ropes", "Sails", "Tides", "Winds", "Reefs", "Piers", "Lamps", "Docks", "Coves", "Tar"]; for f in all { fs::create_dir(d.join(f)).unwrap(); } fs::write(d.join("log.txt"), "x").unwrap(); let go = |n: &str| Act::Go(p(n));
    let often = |a: &mut App| -> Vec<Act> { a.draw(1180, 760); let i = a.hits.iter().position(|h| h.1 == Act::Group(Group::Often)); i.map_or(vec![], |i| a.hits[i + 1..].iter().map(|h| h.1.clone()).take_while(|a| matches!(a, Act::Go(_) | Act::Run(_))).collect()) };
    let mut a = new(); for n in &all[..6] { for _ in 0..2 { a.go(&p(n)); calm(&mut a); a.draw(1180, 760); a.stayed_long(); a.go(d.to_str().unwrap()); calm(&mut a); a.draw(1180, 760); } } assert_eq!((like::often(), often(&mut a).len()), (4, 4));
    // One pinned: it comes first, three others are left. Four, and there is nothing else.
    a.act(Act::Pin(p("Piers"), false), none); let v = often(&mut a); assert_eq!((v.len(), v[0].clone()), (4, go("Piers"))); shot(&mut a, &out, "f0 one pin"); for n in ["Lamps", "Docks", "Coves"] { a.act(Act::Pin(p(n), false), none); } assert_eq!(often(&mut a), ["Piers", "Lamps", "Docks", "Coves"].map(&go)); a.act(Act::Pin(p("Tar"), false), none); assert_eq!(often(&mut a).len(), 4); assert_eq!(a.said.as_ref().unwrap().0, "4 are pinned already. The settings can make room for up to 10.");
    // Room for ten: four pins, and six that are used often. As small again, no pin goes.
    a.act(Act::Like(K::Often, 6), none); let v = often(&mut a); assert_eq!((v.len(), &v[..4]), (10, &["Piers", "Lamps", "Docks", "Coves"].map(&go)[..])); shot(&mut a, &out, "f1 ten"); a.act(Act::Pin(p("Tar"), false), none); assert_eq!(often(&mut a)[4], go("Tar")); a.act(Act::Like(K::Often, 0), none); assert_eq!(often(&mut a).len(), 5); a.act(Act::Pin(p("Tar"), false), none);
    // From the menu of a folder, and dropped on the heading.
    a.act(Act::Pin(p("Coves"), false), none); assert_eq!(often(&mut a).len(), 4); let i = a.shown.iter().position(|i| a.rows[*i as usize].name == "Reefs").unwrap(); a.act(Act::Row(i), none); let h = spot(&mut a, &Act::Row(i)); a.context(h.x + 60, h.y + 9); a.draw(1180, 760); let x = a.menu.as_ref().unwrap().items().iter().find(|l| l.words == "Pin under “Used often”").unwrap().act.clone(); a.act(x, none); assert_eq!(often(&mut a)[3], go("Reefs")); a.act(Act::Pin(p("Reefs"), false), none);
    let g = spot(&mut a, &Act::Group(Group::Often)); let v = vec![p("Sails")]; assert_eq!(a.over(g.x + 20, g.y + 5, &v, 0, 7), 4); assert_eq!(a.aimed.as_ref().unwrap().words, "Pin “Sails” under “Used often”"); a.dropped(&v, 4); a.pulled(); calm(&mut a); assert_eq!(often(&mut a)[3], go("Sails")); assert!(d.join("Sails").exists()); assert_eq!(a.over(g.x + 20, g.y + 5, &vec![p("log.txt")], 0, 7), 0); a.pulled(); calm(&mut a);
    // Into another order, and out of the places to there.
    a.keep_place(&p("Winds")); let h = mid(&mut a, &go("Sails")); let t = spot(&mut a, &go("Piers")); drag(&mut a, h, (h.0, t.y + 3)); assert_eq!(often(&mut a), ["Sails", "Piers", "Lamps", "Docks"].map(&go)); a.act(Act::Pin(p("Docks"), false), none); a.keep_place(&p("Tar")); let h = mid(&mut a, &go("Tar")); let t = spot(&mut a, &go("Lamps")); drag(&mut a, h, (h.0, t.y + 3)); assert_eq!(often(&mut a), ["Sails", "Piers", "Tar", "Lamps"].map(&go)); assert!(!a.stands(false).iter().any(|s| s.1 == One::Path(p("Tar")) && s.2));
    // Kept for the next start, and when everything counted is forgotten.
    a.forget_all(); assert_eq!(often(&mut a).len(), 4); a.side_reset(); assert_eq!(often(&mut a).len(), 4); end(a); let mut b = new(); b.go(d.to_str().unwrap()); calm(&mut b); assert_eq!(often(&mut b), ["Sails", "Piers", "Tar", "Lamps"].map(&go)); b.act(Act::Like(K::Often, 7), none); assert!(often(&mut b).is_empty()); b.act(Act::Like(K::Often, 0), none); assert_eq!(often(&mut b).len(), 4); end(b);
}
/// What another program puts into an open folder is there by itself, in both halves. Whoever has a menu open is left in peace until it is closed.
#[test]
fn others_change_an_open_folder() {
    let (_g, d) = crate::safe_test::ground("Others change"); let (p, q) = (d.join("One"), d.join("Two")); for x in [&p, &q] { fs::create_dir(x).unwrap(); } for i in 0..60 { fs::write(p.join(format!("f {i:02}.txt")), "x").unwrap(); } let s = |p: &Path| p.to_str().unwrap().to_string();
    let mut a = new(); a.heed.on = true; a.go(&s(&p)); calm(&mut a); a.draw(1180, 760); a.next_to(&s(&q)); calm(&mut a); a.draw(1180, 760); if a.path != s(&p) { a.turn(); calm(&mut a); } a.draw(1180, 760); let far = |a: &App| a.pair.far.as_ref().unwrap().path.clone(); assert_eq!((a.path.clone(), far(&a)), (s(&p), s(&q)));
    let i = a.shown.iter().position(|i| a.rows[*i as usize].name == "f 30.txt").unwrap(); a.act(Act::Row(i), Mods::default()); a.scroll = 12; a.draw(1180, 760); let stood = a.scroll;
    let until = |a: &mut App, ms: u64, f: &dyn Fn(&App) -> bool| { let t = Instant::now(); while t.elapsed() < Duration::from_millis(ms) { a.news(); a.draw(1180, 760); if f(a) { return true; } std::thread::sleep(Duration::from_millis(5)); } false }; let has = |a: &App, n: &str| a.rows.iter().any(|r| r.name == n);
    std::thread::sleep(Duration::from_millis(750)); fs::create_dir(p.join("a box")).unwrap(); assert!(until(&mut a, 9000, &|a| has(a, "a box"))); assert_eq!((a.sel.len(), a.scroll), (1, stood)); assert_eq!(a.rows[*a.sel.iter().next().unwrap() as usize].name, "f 30.txt");
    fs::write(q.join("there"), "x").unwrap(); let z = std::cell::Cell::new(false); assert!(until(&mut a, 9000, &|a| { z.set(a.pair.far.as_ref().is_some_and(|o| o.has("there"))); z.get() })); assert_eq!(a.path, s(&p));
    let i = a.shown.iter().position(|i| a.rows[*i as usize].name == "f 15.txt").unwrap(); a.act(Act::Row(i), Mods::default()); let m = mid(&mut a, &Act::Row(i)); a.context(m.0, m.1); assert!(a.menu.is_some()); fs::write(p.join("b late.txt"), "x").unwrap(); assert!(!until(&mut a, 1300, &|a| has(a, "b late.txt"))); assert!(a.menu.is_some());
    a.key(Key::Escape, Mods::default()); assert!(a.menu.is_none()); assert!(until(&mut a, 9000, &|a| has(a, "b late.txt"))); end(a);
}

/// The slider for the icons' colours: pulled, clicked, step by step, back to its middle, and kept. The signs of programs go along, photos don't.
#[test]
fn icons_more_or_less_colourful() {
    let (_g, d) = ground("Vivid"); let out = d.parent().unwrap().parent().unwrap().join("shots"); fs::create_dir_all(&out).unwrap(); fs::create_dir_all(crate::bin::home()).unwrap(); let none = Mods::default(); fs::create_dir(d.join("Harbour")).unwrap();
    for n in ["plan.txt", "ferry.mp4", "bells.wav", "boats.zip", "tide.rs", "lamp.exe", "sail.blend"] { fs::write(d.join(n), [7u8; 900]).unwrap(); } fs::write(d.join("dusk.ico"), crate::mark::file(3, &[64])).unwrap();
    let mut a = new(); a.go(d.to_str().unwrap()); let waits = |a: &mut App| { let t = Instant::now(); let mut quiet = Instant::now(); while quiet.elapsed() < Duration::from_millis(200) { a.draw(1180, 760); if a.news() || a.pics.busy() || a.logos.busy() { quiet = Instant::now(); } assert!(t.elapsed().as_secs() < 20); std::thread::sleep(Duration::from_millis(4)); } }; waits(&mut a);
    let far = |a: &mut App| -> u64 { a.draw(1180, 760); a.cv.pixels().iter().map(|p| { let v = [16, 8, 0].map(|s| p >> s & 255); (v.iter().max().unwrap() - v.iter().min().unwrap()) as u64 }).sum() };
    let set = |a: &mut App, n: u8| a.act(Act::Like(K::Vivid, n), none); let mut sums = vec![]; for (n, s) in [(0, "h0 pale"), (8, "h1 as it came"), (18, "h2 colourful")] { set(&mut a, n); sums.push(far(&mut a)); shot(&mut a, &out, s); a.act(Act::View(crate::app::View::Large), none); waits(&mut a); shot(&mut a, &out, &format!("{s}, large")); a.act(Act::View(crate::app::View::Details), none); waits(&mut a); } assert!(sums[0] < sums[1] && sums[1] < sums[2], "{sums:?}");
    // The page itself. A pull goes with the mouse, also beyond the ends, and nothing is written before it is let go.
    set(&mut a, 8); a.act(Act::Settings, none); a.act(Act::Part(crate::like::Part::Look), none); shot(&mut a, &out, "h3 slider"); let file = || fs::read_to_string(crate::bin::home().join("settings.txt")).unwrap_or_default(); let b = spot(&mut a, &Act::Vivid); let y = b.y + b.h / 2;
    a.press(b.x + b.w / 2, y, none, false); assert_eq!(like::get(K::Vivid), 9); assert!(a.moved(b.right() + 300, y + 90)); assert_eq!(like::get(K::Vivid), 18); assert!(file().contains("vivid 8")); shot(&mut a, &out, "h4 pulled"); a.moved(-50, y); assert_eq!(like::get(K::Vivid), 0); a.moved(b.x + b.w * 3 / 4, y); let n = like::get(K::Vivid); assert!((12..=15).contains(&n)); a.release(); assert!(file().contains(&format!("vivid {n}"))); a.moved(b.x, y); assert_eq!(like::get(K::Vivid), n);
    let t = Instant::now(); a.press(b.x + 20, y, none, false); for i in 0..60 { a.moved(b.x + i * b.w / 60, y); a.draw(1180, 760); } a.release(); println!("a pull: {:.1?} a picture", t.elapsed() / 60);
    // Twice is the middle. The two ends, one step each and never beyond. A screen reader hears how much.
    a.press(b.x + 3, y, none, true); a.release(); assert_eq!((like::get(K::Vivid), crate::theme::vivid()), (8, 100)); let m = mid(&mut a, &Act::Tinge(true)); a.press(m.0, m.1, none, false); a.release(); assert_eq!(like::get(K::Vivid), 9); a.act(Act::Tinge(false), none); a.act(Act::Tinge(false), none); assert_eq!(like::get(K::Vivid), 7); for _ in 0..30 { a.act(Act::Tinge(false), none); } assert_eq!(like::get(K::Vivid), 0); for _ in 0..30 { a.act(Act::Tinge(true), none); } assert_eq!(like::get(K::Vivid), 18);
    a.draw(1180, 760); let says = |a: &App| a.describe().nodes.iter().map(|n| n.name.clone()).collect::<Vec<_>>(); assert!(says(&a).iter().any(|s| s == "Colour of the icons: 200 %")); a.ring = None; for _ in 0..60 { a.round(false); assert_ne!(a.ring, Some(Act::Vivid)); }
    for t in [3, 4, 7] { a.act(Act::Theme(t), none); shot(&mut a, &out, &format!("h5 {}", crate::theme::ALL[t].name)); } a.act(Act::Theme(0), none); a.draw(560, 420); a.cv.png(&out.join("h6 narrow.png")); a.act(Act::AsItCame(crate::like::Part::Look), none); assert_eq!((like::get(K::Vivid), crate::theme::sign(crate::theme::Hue::Folder)), (8, crate::theme::more(crate::theme::Hue::Folder))); end(a);
}
/// Right after the PC was switched on there is no time "twenty seconds ago", and asking for it ends the program.
#[test]
fn no_time_before_the_start() {
    let bad = ["Instant::now()", " - "].concat(); for f in fs::read_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/src")).unwrap().flatten() { let s = fs::read_to_string(f.path()).unwrap_or_default(); assert!(!s.contains(&bad), "{:?}", f.file_name()); }
}

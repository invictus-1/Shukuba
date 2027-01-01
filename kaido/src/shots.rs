//! Pictures of every page, and the way through them, without a window.
use crate::{app::*, bin::*, like::{self, K}, safe_test::ground};
use std::{fs, path::Path, sync::Arc, time::{Duration, Instant}};

fn calm(a: &mut App) { let t = Instant::now(); let (mut quiet, mut looks) = (Instant::now(), 0); while looks < 40 || quiet.elapsed() < Duration::from_millis(250) { looks += 1; if a.news() || a.work.busy() || a.pics.busy() || a.logos.busy() || a.deep.as_ref().is_some_and(|d| !d.done()) || a.waits.is_some() || a.work.freeing.lock().unwrap().is_some() { quiet = Instant::now(); looks = 0; } assert!(t.elapsed() < Duration::from_secs(20), "never came to rest"); std::thread::sleep(Duration::from_millis(2)); } }
fn shot(a: &mut App, d: &Path, n: &str) { a.draw(1180, 760); a.cv.png(&d.join(format!("{n}.png"))); }
fn click(a: &mut App, what: Act, m: Mods, twice: bool) { a.draw(1180, 760); let r = a.hits.iter().rev().find(|h| h.1 == what).unwrap_or_else(|| panic!("no {what:?}")).0; a.press(r.x + r.w / 2, r.y + r.h / 2, m, twice); if a.lift.is_some() { a.release(); } }
fn row(a: &App, n: &str) -> usize { a.shown.iter().position(|i| a.rows[*i as usize].name == n).unwrap_or_else(|| panic!("no row {n}")) }

#[test]
fn the_way_through() {
    let (_g, d) = ground("Harbor town"); let out = d.parent().unwrap().parent().unwrap().join("shots"); fs::create_dir_all(&out).unwrap();
    for f in ["Characters", "Landscapes", "Old copy", "写真 2026"] { fs::create_dir(d.join(f)).unwrap(); }
    for i in 0..300 { fs::create_dir_all(d.join("Old copy").join(format!("part {}", i % 9))).unwrap(); fs::write(d.join("Old copy").join(format!("part {}", i % 9)).join(format!("item {i}.uasset")), vec![1u8; 3000]).unwrap(); }
    for (f, n) in [("Harbor at dusk.uasset", 21400), ("Lantern street.umap", 8840), ("Lighthouse.blend", 41200), ("Moss wall.png", 2400), ("Moss wall normal.png", 2160), ("Notes for the harbor.md", 60), ("Rain on roof.wav", 3820), ("桜の庭.png", 1890), ("setup.exe", 9), ("build.rs", 700), ("a very long name that goes on and on, because somebody wrote a whole sentence into it and then another one, just to see what happens.txt", 5)] { fs::write(d.join(f), vec![0u8; n]).unwrap(); }
    let mut a = App::new(Arc::new(|| {}), 1.0); a.places = vec![("Desktop", d.to_str().unwrap().into()), ("Downloads", "C:\\none".into()), ("Home", "C:\\".into())];
    a.go(d.to_str().unwrap()); calm(&mut a); assert_eq!(a.rows.len(), 15); shot(&mut a, &out, "1 folder");
    // Typing sifts, a click chooses, Delete puts a file away without a question.
    for c in ".png".encode_utf16() { a.letter(c); } assert_eq!(a.shown.len(), 3); shot(&mut a, &out, "2 sifted"); a.key(Key::Escape, Mods::default()); assert_eq!(a.shown.len(), 15);
    let i = row(&a, "Moss wall.png"); click(&mut a, Act::Row(i), Mods::default(), false); a.key(Key::Delete, Mods::default()); assert!(a.question.is_none()); assert_eq!(a.rows.len(), 14); calm(&mut a); assert_eq!(a.rows.len(), 14); assert!(!d.join("Moss wall.png").exists());
    a.key(Key::Letter('Z'), Mods { ctrl: true, ..Default::default() }); calm(&mut a); assert!(d.join("Moss wall.png").exists()); assert_eq!(a.rows.len(), 15);
    // A folder asks first, with its whole path. "Keep it" keeps it.
    let i = row(&a, "Old copy"); click(&mut a, Act::Row(i), Mods::default(), false); a.key(Key::Delete, Mods::default()); calm(&mut a); shot(&mut a, &out, "3 question"); click(&mut a, Act::No, Mods::default(), false); calm(&mut a); assert!(d.join("Old copy").exists() && a.question.is_none());
    a.key(Key::Delete, Mods::default()); a.key(Key::Enter, Mods::default()); assert_eq!(a.rows.len(), 14); let t = Instant::now(); calm(&mut a); assert!(!d.join("Old copy").exists(), "{:?} after {:?}", a.said.as_ref().map(|s| &s.0), t.elapsed()); println!("{:?}", a.said.as_ref().map(|s| &s.0)); shot(&mut a, &out, "4 gone");
    let t = Instant::now(); while a.batches[0].sum.is_none() && t.elapsed().as_secs() < 15 { calm(&mut a); } a.act(Act::Bin, Mods::default()); shot(&mut a, &out, "5 bin"); assert_eq!(a.batches[0].sum, Some((300, 900_000)));
    // For good: Enter alone never does it.
    click(&mut a, Act::Entry(0), Mods::default(), false); click(&mut a, Act::ForGood, Mods::default(), false); shot(&mut a, &out, "6 for good"); a.key(Key::Enter, Mods::default()); calm(&mut a); assert_eq!(a.batches[0].state, State::Here);
    click(&mut a, Act::ForGood, Mods::default(), false); click(&mut a, Act::Yes, Mods::default(), false); calm(&mut a); assert!(matches!(a.batches[0].state, State::Gone(_))); shot(&mut a, &out, "7 emptied");
    // Shift + Delete on several at once.
    a.key(Key::Escape, Mods::default()); let (i, j) = (row(&a, "Characters"), row(&a, "写真 2026")); click(&mut a, Act::Row(i), Mods::default(), false); click(&mut a, Act::Row(j), Mods { shift: true, ..Default::default() }, false); assert_eq!(a.sel.len(), 3);
    a.key(Key::Delete, Mods { shift: true, ..Default::default() }); calm(&mut a); a.key(Key::Tab, Mods::default()); a.key(Key::Enter, Mods::default()); calm(&mut a); assert_eq!(fs::read_dir(&d).unwrap().count(), 11); assert!(a.undoable().is_none());
    // Into a folder and up again: on that folder, and everything where it was.
    fs::create_dir(d.join("New")).unwrap(); a.again(); calm(&mut a); let i = row(&a, "New"); click(&mut a, Act::Row(i), Mods::default(), true); calm(&mut a); assert!(a.path.ends_with("New") && a.rows.is_empty()); shot(&mut a, &out, "8 empty");
    a.key(Key::Back, Mods::default()); calm(&mut a); assert_eq!(a.rows[*a.sel.iter().next().unwrap() as usize].name, "New"); a.key(Key::Left, Mods { alt: true, ..Default::default() }); calm(&mut a); assert!(a.path.ends_with("New")); a.key(Key::Left, Mods { alt: true, ..Default::default() }); calm(&mut a); assert!(!a.path.ends_with("New"));
    // The folder one is in goes away: the one above opens. A folder of Windows' own is refused before any question.
    a.key(Key::Right, Mods { alt: true, ..Default::default() }); calm(&mut a); fs::remove_dir(d.join("New")).unwrap(); a.again(); calm(&mut a); assert_eq!(a.path, d.to_str().unwrap());
    for c in "C:".encode_utf16() { a.letter(c); } a.key(Key::Enter, Mods::default()); calm(&mut a); assert_eq!(a.path, "C:\\"); let i = row(&a, "Windows"); a.act(Act::Row(i), Mods::default()); a.key(Key::Delete, Mods::default()); assert!(a.question.is_none()); shot(&mut a, &out, "9 locked"); assert!(a.said.as_ref().unwrap().0.starts_with("Nothing was deleted"));
    // Small and large.
    a.act(Act::Before, Mods::default()); calm(&mut a); a.draw(640, 420); a.cv.png(&out.join("10 small.png")); a.cv.set_scale(1.5); a.draw(1770, 1140); a.cv.png(&out.join("11 large.png")); a.cv.set_scale(1.0);
    a.act(Act::Problems, Mods::default()); shot(&mut a, &out, "12 problems");
    a.work.end();
}
/// A folder with 100,000 names: how long everything takes. Made as empty files.
#[test]
fn a_large_folder() {
    let (_g, d) = ground("large"); let n = 20_000; let at = std::sync::atomic::AtomicUsize::new(0);
    std::thread::scope(|s| for _ in 0..8 { s.spawn(|| loop { let i = at.fetch_add(1, std::sync::atomic::Ordering::Relaxed); if i >= n { break; } fs::File::create(d.join(format!("写真 item_{i}.{}", ["png", "txt", "uasset"][i % 3]))).unwrap(); }); });
    let mut a = App::new(Arc::new(|| {}), 1.0); let t = Instant::now(); a.go(d.to_str().unwrap()); while a.waits.is_some() { a.news(); std::thread::sleep(Duration::from_micros(200)); } a.draw(1600, 1000); let open = t.elapsed();
    let t = Instant::now(); for c in "_199".encode_utf16() { a.letter(c); } let sift = t.elapsed() / 4; a.key(Key::Escape, Mods::default()); let t = Instant::now(); a.sort(crate::list::By::Size); let sort = t.elapsed(); a.draw(1600, 1000); let t = Instant::now(); for i in 0..50 { a.wheel(-37 - i); a.draw(1600, 1000); } let draw = t.elapsed() / 50;
    println!("{n} files: open and drawn {open:.1?}, sift {sift:.1?}, sort {sort:.1?}, picture {draw:.1?}"); assert!(open < Duration::from_millis(500)); a.work.end();
}
/// How many at once is fastest, with files that another program made: that is real life, and slower than files of our own.
///     cargo test --release -- --ignored how_many --nocapture
#[test]
#[ignore]
fn how_many_at_once() {
    let (_g, d) = ground("many");
    let made = std::process::Command::new("python").args(["-c", "import os,sys\nfor k in range(6):\n  for f in range(60):\n    p=os.path.join(sys.argv[1],f'set {k}',f'folder {f}'); os.makedirs(p)\n    for i in range(50): open(os.path.join(p,f'item {i}.'+['png','txt','json','uasset','rs'][i%5]),'wb').write(b'made up '*400)"]).arg(&d).status().unwrap(); assert!(made.success());
    for (k, n) in [16, 32, 64, 64, 32, 16].into_iter().enumerate() {
        let name = format!("set {k}"); let r = away(d.to_str().unwrap(), &[Item { name, dir: true, size: 0 }], &crate::safe::Tally::default()); let b = all().into_iter().find(|b| b.id == r.id).unwrap(); give_up(&b).unwrap();
        crate::safe::AT_ONCE.store(n, std::sync::atomic::Ordering::Relaxed); let t = Instant::now(); let y = crate::safe::Tally::default(); assert!(finish(&b.bin, &format!("{}.going", b.id), &y)); println!("{n} at once: {:.0?} for 3,000 files, {:.2} ms each", t.elapsed(), t.elapsed().as_secs_f64() / 3.0);
    }
}
/// Pictures as large as a phone takes them, made by another program: how soon a window full of them is there, and whether they are right.
#[test]
fn small_pictures() {
    let (_g, d) = ground("Photos"); let out = d.parent().unwrap().parent().unwrap().join("shots"); fs::create_dir_all(&out).unwrap();
    let make = r#"
import sys, os, shutil
from PIL import Image, ImageDraw
d = sys.argv[1]; j = lambda n: os.path.join(d, n)
im = Image.effect_noise((1000, 750), 60).convert('RGB').resize((4000, 3000)); g = ImageDraw.Draw(im); g.ellipse((900, 500, 3100, 2500), fill=(240, 150, 60)); im.save(j('photo 0.jpg'), quality=92)
for i in range(1, 60): shutil.copy(j('photo 0.jpg'), j(f'photo {i}.jpg'))
s = Image.new('RGB', (1200, 800), (0, 0, 255)); s.paste((255, 0, 0), (0, 0, 600, 800)); e = Image.Exif(); e[274] = 6; s.save(j('a turned.jpg'), exif=e, quality=95)
t = Image.new('RGBA', (900, 900), (0, 0, 0, 0)); ImageDraw.Draw(t).ellipse((100, 100, 800, 800), fill=(0, 255, 0, 255)); t.save(j('a round.png'))
open(j('a broken.png'), 'wb').write(b'\x89PNG\r\n\x1a\n' + b'nothing in here' * 40); open(j('a empty.jpg'), 'wb').close(); Image.new('RGB', (16, 12), (255, 255, 0)).save(j('a tiny.bmp')); os.mkdir(j('A folder')); os.mkdir(j('Old photos')); shutil.copy(j('photo 0.jpg'), os.path.join(d, 'Old photos', 'one.jpg')); open(j('notes.txt'), 'w').write('made up')
"#;
    assert!(std::process::Command::new("python").args(["-X", "utf8", "-c", make]).arg(&d).status().unwrap().success());
    let mut a = App::new(Arc::new(|| {}), 1.0); a.places = vec![]; a.go(d.to_str().unwrap()); calm(&mut a); assert!(a.view == View::Details);
    // What can be seen counts, not what is made ahead.
    let full = |a: &App| a.shown.iter().take(a.cols * (a.room.0 as usize + 1)).map(|i| &a.rows[*i as usize]).filter(|r| crate::pics::can(r.ext(), r.attr)).all(|r| a.pics.get(&(join(&a.path, &r.name), r.time, r.size, box_of(a))).is_some());
    let t = Instant::now(); a.key(Key::Letter('2'), Mods { ctrl: true, ..Default::default() }); a.draw(1180, 760); assert!(a.view == View::Large && a.cols > 2); while !full(&a) { a.pics.take(); std::thread::sleep(Duration::from_millis(1)); assert!(t.elapsed().as_secs() < 20); } a.draw(1180, 760); println!("a window full of photos: {:.0?}", t.elapsed()); calm(&mut a); a.draw(1180, 760); calm(&mut a); shot(&mut a, &out, "20 pictures");
    let t = Instant::now(); a.draw(1180, 760); println!("the picture again {:.1?}", t.elapsed());
    let k = |a: &App, n: &str| { let r = a.rows.iter().find(|r| r.name == n).unwrap(); (join(&a.path, n), r.time, r.size, box_of(a)) };
    let p = a.pics.get(&k(&a, "a turned.jpg")).unwrap().unwrap(); assert!(p.h > p.w, "it stands"); let (top, low) = (p.px[(p.w / 2 + p.w * 5) as usize], p.px[(p.w / 2 + p.w * (p.h - 6)) as usize]); assert!(top >> 16 & 255 > 200 && low & 255 > 200, "{top:x} {low:x}");
    let p = a.pics.get(&k(&a, "a round.png")).unwrap().unwrap(); assert_eq!(p.px[0], 0); assert_eq!(p.px[(p.w * p.h / 2 + p.w / 2) as usize], 0xff00ff00);
    let p = a.pics.get(&k(&a, "a tiny.bmp")).unwrap().unwrap(); assert_eq!((p.w, p.h), (16, 12)); for n in ["a broken.png", "a empty.jpg"] { assert!(a.pics.get(&k(&a, n)).unwrap().is_none()); }
    // Keys go sideways and down. The folder keeps its view, others don't get it.
    a.key(Key::Home, Mods::default()); a.key(Key::Right, Mods::default()); assert_eq!(a.at, 1); a.key(Key::Down, Mods::default()); assert_eq!(a.at, 1 + a.cols); a.key(Key::Up, Mods::default()); assert_eq!(a.at, 1); a.key(Key::End, Mods::default()); a.draw(1180, 760); assert_eq!(a.at, a.shown.len() - 1); shot(&mut a, &out, "21 end"); assert!(a.scroll > 0);
    let i = row(&a, "Old photos"); a.enter(i); calm(&mut a); assert!(a.view == View::Details); a.key(Key::Letter('2'), Mods { ctrl: true, ..Default::default() }); a.draw(1180, 760); calm(&mut a); a.key(Key::Back, Mods::default()); calm(&mut a); assert!(a.view == View::Large); assert_eq!(a.name_here(), "Old photos");
    // Deleting while pictures are being made: nothing stands in the way.
    for n in 0..12 { a.draw(1180 + n * 3, 760); a.pics.wish((0..60).map(|i| k(&a, &format!("photo {i}.jpg"))).map(|mut q| { q.3 = (90 + n, 90); q }).chain([(join(&a.path, "Old photos\\one.jpg"), 0, n as u64, (80, 80))]).rev().collect()); std::thread::sleep(Duration::from_millis(n as u64 * 3)); let i = row(&a, "Old photos"); a.act(Act::Row(i), Mods::default()); a.key(Key::Delete, Mods::default()); a.key(Key::Enter, Mods::default()); let t = Instant::now(); while a.work.busy() { a.news(); std::thread::sleep(Duration::from_millis(1)); assert!(t.elapsed().as_secs() < 10); } a.news(); assert!(!d.join("Old photos").exists(), "{:?}", a.said.as_ref().map(|s| &s.0)); a.act(Act::Undo, Mods::default()); calm(&mut a); assert!(d.join("Old photos").join("one.jpg").exists()); }
    // Out of sight for a while the pictures leave the memory, and are there again when somebody looks.
    a.draw(1180, 760); calm(&mut a); a.draw(1180, 760); let q = k(&a, "a tiny.bmp"); let had = a.pics.get(&q).is_some(); a.lighten(); assert!(a.pics.get(&q).is_none()); a.draw(1180, 760); calm(&mut a); a.draw(1180, 760); assert_eq!(a.pics.get(&q).is_some(), had); shot(&mut a, &out, "22 looked at again");
    // Hands with nothing to do go home, and come back.
    assert!(a.pics.hands()[0] > 1); let t = Instant::now(); while a.pics.hands() != [0, 0] { std::thread::sleep(Duration::from_millis(20)); assert!(t.elapsed().as_secs() < 8, "{:?}", a.pics.hands()); } a.lighten(); a.draw(1180, 760); calm(&mut a); a.draw(1180, 760); assert_eq!(a.pics.get(&q).is_some(), had);
    let again = App::new(Arc::new(|| {}), 1.0); drop(again); a.key(Key::Letter('1'), Mods { ctrl: true, ..Default::default() }); a.draw(1180, 760); assert!(a.view == View::Details && a.cols == 1); a.work.end(); a.pics.end();
}
fn box_of(a: &App) -> (i32, i32) { a.boxed }
/// Every way Windows shows a folder in, with photos, videos, programs and folders. By mouse, keys and wheel.
#[test]
fn the_eight_views() {
    let (_g, d) = ground("Views"); let out = d.parent().unwrap().parent().unwrap().join("shots"); fs::create_dir_all(&out).unwrap(); let none = Mods::default(); let ctrl = Mods { ctrl: true, ..none }; let both = Mods { ctrl: true, shift: true, ..none };
    let make = "import sys, os\nfrom PIL import Image, ImageDraw\nfor i, (w, h) in enumerate([(1600, 1000), (900, 1400), (1200, 1200), (2000, 700)] * 3):\n    im = Image.linear_gradient('L').resize((w, h)); im = Image.merge('RGB', (im, im.rotate(180), Image.new('L', (w, h), 60 + i * 14))); ImageDraw.Draw(im).ellipse((w // 4, h // 4, w // 2, h // 2), fill=(250, 210, 120)); im.save(os.path.join(sys.argv[1], f'Coast {i + 1}.jpg'))\n";
    assert!(std::process::Command::new("python").args(["-X", "utf8", "-c", make]).arg(&d).status().unwrap().success());
    for n in ["Harbour", "Maps of the northern islands", "写真"] { fs::create_dir(d.join(n)).unwrap(); } for (n, k) in [("Sailing out.mp4", 900_000), ("Storm.mkv", 70_000), ("broken film.avi", 300), ("Tide table.pdf", 9000), ("Shanty.mp3", 50_000), ("Compass.exe", 80_000), ("Log of the voyage, part two, as told by the cook.txt", 1200), ("boats.zip", 500), ("tide.rs", 90)] { fs::write(d.join(n), vec![65u8; k]).unwrap(); } for i in 0..60 { fs::write(d.join(format!("note {i:02}.txt")), "x").unwrap(); }
    let mut a = App::new(Arc::new(|| {}), 1.0); a.places = vec![]; a.go(d.to_str().unwrap()); calm(&mut a); let n = a.shown.len();
    for (i, v) in View::ALL.into_iter().enumerate() {
        a.key(Key::Home, none); a.key(Key::Letter((b'1' + i as u8) as char), both); assert_eq!(a.view, v); a.draw(1180, 760); calm(&mut a); let t = Instant::now(); a.draw(1180, 760); println!("{v:?}: drawn in {:.1?}, {} beside each other", t.elapsed(), a.cols); shot(&mut a, &out, &format!("c{i} {v:?}"));
        // Everything can be reached by keys, and is on the screen then.
        a.key(Key::Home, none); assert_eq!(a.at, 0); let mut m = 0; while a.at + 1 < n { let was = a.at; a.key(if v.many() && !v.down() { Key::Right } else { Key::Down }, none); assert_eq!(a.at, was + 1); a.draw(1180, 760); assert!(a.hits.iter().any(|h| h.1 == Act::Row(a.at)), "{v:?} {}", a.at); m += 1; } assert_eq!(m, n - 1); a.key(Key::Home, none); a.draw(1180, 760);
        if v.many() { a.key(if v.down() { Key::Right } else { Key::Down }, none); assert_eq!(a.at, a.cols); a.key(if v.down() { Key::Left } else { Key::Up }, none); assert_eq!(a.at, 0); }
        a.key(Key::End, none); a.draw(1180, 760); assert_eq!(a.at, n - 1); a.key(Key::PageUp, none); a.draw(1180, 760); assert!(a.at < n - 1 && a.hits.iter().any(|h| h.1 == Act::Row(a.at)));
        // A box over the first four places, and a name that is typed in place.
        a.scroll = 0; a.sel.clear(); a.draw(1180, 760); let c = a.cells; let (x, y) = if v == View::Details || v == View::Content { (c.r.right() - 60, c.r.y + 2) } else { (c.r.x + 2, c.r.y + 2) }; a.press(x, y, none, false); if a.lasso.is_some() { let to = if c.cols == 1 { (x - 90, c.r.y + c.h * 4 - 6) } else { (c.r.x + c.w * 2 - 20, c.r.y + c.h * 2 - 8) }; a.moved(to.0, to.1); assert_eq!(a.sel.len(), 4, "{v:?}"); a.lasso_rolls(); a.release(); } else { println!("{v:?}: no box from there"); }
        a.sel.clear(); a.key(Key::Home, none); a.key(Key::F2, none); assert!(a.naming.is_some()); a.draw(1180, 760); assert!(a.hits.iter().any(|h| h.1 == Act::Nothing), "{v:?}: the field"); a.key(Key::Escape, none);
        // The bar, wherever it is, and the wheel.
        let (_, most, g) = a.room; if most > 0 { a.press(g.right() - 1, g.bottom() - 1, none, false); a.release(); assert_eq!(a.scroll, most, "{v:?}"); a.wheel(3); assert_eq!(a.scroll, most - if v.tall() { 1 } else { 3 }); a.scroll = 0; }
        // Narrow and low: nothing falls over.
        for (w, h) in [(560, 420), (700, 300), (2600, 1400)] { a.draw(w, h); if (w, h) == (560, 420) { a.cv.png(&out.join(format!("d{i} {v:?} small.png"))); } } calm(&mut a);
    }
    // Ctrl and the wheel: from one to the next, both ways, and it stops at the ends.
    a.act(Act::View(View::Details), none); let mut seen = vec![]; for up in [true; 7].into_iter().chain([false; 9]) { std::thread::sleep(Duration::from_millis(95)); a.zoom(up); seen.push(a.view); } use View::*; assert_eq!(seen, [List, Small, Medium, Large, Huge, Huge, Huge, Large, Medium, Small, List, Details, Tiles, Content, Content, Content]);
    // All of them behind the small arrow. What was chosen stays with the folder, and the last one is offered again.
    a.draw(1180, 760); a.act(Act::Views, none); assert_eq!(a.menu.as_ref().unwrap().cards[0].lines.iter().filter(|l| l.on).map(|l| l.act.clone()).collect::<Vec<_>>(), [Act::View(Content)]); shot(&mut a, &out, "e all of them"); a.act(Act::View(Tiles), none); a.menu = None; a.go(d.join("Harbour").to_str().unwrap()); calm(&mut a); assert_eq!((a.view, a.other), (Details, Tiles)); a.key(Key::Letter('1'), ctrl); a.key(Key::Letter('2'), ctrl); assert_eq!(a.view, Large); a.work.end(); a.pics.end(); drop(a);
    let mut a = App::new(Arc::new(|| {}), 1.5); a.places = vec![]; a.go(d.to_str().unwrap()); calm(&mut a); assert_eq!(a.view, Tiles); a.draw(1770, 1140); calm(&mut a); a.draw(1770, 1140); a.cv.png(&out.join("f large.png")); a.act(Act::Up, none); calm(&mut a); assert_eq!(a.view, Details); a.work.end(); a.pics.end();
    // Those of an older Kaidō are taken over.
    let h = crate::bin::home(); fs::remove_file(h.join("folder views.txt")).unwrap(); fs::write(h.join("views.txt"), "C:\\a\nC:\\b").unwrap(); fs::write(h.join("lists.txt"), "C:\\c").unwrap(); let v = crate::app::view::Views::load(); assert_eq!((v.of("C:\\a"), v.of("C:\\c"), v.of("C:\\d")), (Large, Details, Details)); fs::write(h.join("folder views.txt"), "9 C:\\x\nrubbish\n5 C:\\y\n6 ").unwrap(); let v = crate::app::view::Views::load(); assert_eq!((v.of("C:\\x"), v.of("C:\\y"), v.of("C:\\a")), (Details, Huge, Details)); for f in ["folder views.txt", "views.txt", "lists.txt"] { fs::remove_file(h.join(f)).unwrap(); }
}
/// Renaming, new folders, moving and the right mouse button, each taken back again, in the right order.
#[test]
fn names_and_places() {
    let (_g, d) = ground("Harbor"); let out = d.parent().unwrap().parent().unwrap().join("shots"); fs::create_dir_all(&out).unwrap(); let none = Mods::default(); let ctrl = Mods { ctrl: true, ..none };
    for f in ["Ships", "Lamps"] { fs::create_dir(d.join(f)).unwrap(); } for f in ["old.name.txt", "second.txt", "third.png", ".hidden"] { fs::write(d.join(f), f).unwrap(); } fs::write(d.join("Ships").join("third.png"), "another").unwrap();
    let mut a = App::new(Arc::new(|| {}), 1.0); a.places = vec![]; a.go(d.to_str().unwrap()); calm(&mut a); let word = |a: &mut App, s: &str| for c in s.encode_utf16() { a.letter(c); };
    // F2: the first letter replaces the name and keeps the ending. Enter counts, Esc doesn't.
    let i = row(&a, "old.name.txt"); click(&mut a, Act::Row(i), none, false); a.key(Key::F2, none); assert!(a.naming.is_some()); shot(&mut a, &out, "30 naming"); word(&mut a, "桜"); a.key(Key::Enter, none); calm(&mut a); assert!(d.join("桜.txt").exists() && !d.join("old.name.txt").exists()); assert_eq!(a.name_here(), "桜.txt"); assert!(a.sel.len() == 1 && a.ask.is_empty());
    a.key(Key::F2, none); word(&mut a, "no"); a.key(Key::Escape, none); calm(&mut a); assert!(d.join("桜.txt").exists());
    for c in "third".encode_utf16() { a.letter(c); } a.key(Key::Enter, none); a.key(Key::F2, none); word(&mut a, "fourth"); a.key(Key::Enter, none); calm(&mut a); assert_eq!((a.name_here(), a.ask.len(), a.sel.len()), ("fourth.png".into(), 0, 1)); a.key(Key::Letter('Z'), ctrl); calm(&mut a); assert!(d.join("third.png").exists()); let i = row(&a, "桜.txt"); a.act(Act::Row(i), none);
    // The letters, one by one: Home, Right, Delete, End, Back.
    a.key(Key::F2, none); a.key(Key::Home, none); word(&mut a, "a"); a.key(Key::Right, none); word(&mut a, "b"); a.key(Key::End, none); a.key(Key::Back, none); assert_eq!(a.naming.as_ref().unwrap().text.iter().collect::<String>(), "a桜b.tx"); a.key(Key::Home, none); a.key(Key::Delete, none); a.key(Key::Enter, none); calm(&mut a); assert!(d.join("桜b.tx").exists());
    // A name that can't be stays open; one that is taken changes nothing.
    a.key(Key::F2, none); word(&mut a, "a:b"); a.key(Key::Enter, none); assert!(a.naming.is_some()); a.key(Key::Escape, none); a.key(Key::F2, none); a.paste("second.txt"); a.key(Key::Delete, none); a.key(Key::Delete, none); a.key(Key::Delete, none); a.key(Key::Enter, none); calm(&mut a); assert_eq!(fs::read_to_string(d.join("second.txt")).unwrap(), "second.txt"); assert!(d.join("桜b.tx").exists() && a.said.as_ref().unwrap().0.contains("already"), "{}", a.said.as_ref().unwrap().0);
    // A new folder is named at once. A click somewhere else counts like Enter.
    a.key(Key::Letter('N'), Mods { ctrl: true, shift: true, ..none }); calm(&mut a); assert!(a.naming.is_some() && d.join("New folder").exists()); word(&mut a, "Maps v1.2"); shot(&mut a, &out, "31 new folder"); let i = row(&a, "second.txt"); click(&mut a, Act::Row(i), none, false); calm(&mut a); assert!(d.join("Maps v1.2").is_dir() && !d.join("New folder").exists());
    // Cut here, move there. Something of the same name there stays, and so does this one.
    let (i, j) = (row(&a, "second.txt"), row(&a, "third.png")); a.act(Act::Row(i), none); a.act(Act::Row(j), ctrl); a.key(Key::Letter('X'), ctrl); assert!(!a.can_paste()); shot(&mut a, &out, "32 cut"); let i = row(&a, "Ships"); a.enter(i); calm(&mut a); assert!(a.can_paste()); shot(&mut a, &out, "33 there"); a.act(Act::Paste, none); calm(&mut a); assert!(!a.can_paste()); a.alive(); assert!(matches!(&a.question, Some(Question { about: About::Clash(_), .. }))); a.act(Act::No, none); calm(&mut a); shot(&mut a, &out, "34 moved");
    assert_eq!(fs::read_to_string(d.join("Ships/third.png")).unwrap(), "another"); assert!(d.join("third.png").exists() && d.join("Ships/second.txt").exists() && !d.join("second.txt").exists());
    // Deleting after that, then everything back, newest first.
    let i = row(&a, "second.txt"); a.act(Act::Row(i), none); a.key(Key::Delete, none); calm(&mut a); assert!(!d.join("Ships/second.txt").exists()); assert_eq!(a.undo_words().unwrap(), "Put back “second.txt”");
    a.key(Key::Letter('Z'), ctrl); calm(&mut a); assert!(d.join("Ships/second.txt").exists()); assert_eq!(a.undo_words().unwrap(), "Undo moving"); a.key(Key::Letter('Z'), ctrl); calm(&mut a); assert!(d.join("second.txt").exists() && !d.join("Ships/second.txt").exists());
    a.key(Key::Back, none); calm(&mut a); a.key(Key::Letter('Z'), ctrl); calm(&mut a); assert!(d.join("New folder").exists()); a.key(Key::Letter('Z'), ctrl); calm(&mut a); assert!(!d.join("New folder").exists()); for _ in 0..3 { a.key(Key::Letter('Z'), ctrl); calm(&mut a); } assert!(d.join("old.name.txt").exists()); assert_eq!(a.undo_words(), None); assert_eq!(fs::read_dir(&d).unwrap().count(), 6);
    // The right mouse button: on something, and on nothing.
    a.draw(1180, 760); let i = row(&a, "Lamps"); let r = a.hits.iter().rev().find(|h| h.1 == Act::Row(i)).unwrap().0; a.context(r.x + 60, r.y + 10); shot(&mut a, &out, "35 menu"); click(&mut a, Act::Rename, none, false); assert!(a.menu.is_none() && a.naming.is_some()); word(&mut a, "Lights"); a.key(Key::Enter, none); calm(&mut a); assert!(d.join("Lights").exists());
    a.draw(1180, 760); a.context(700, 600); assert!(a.sel.is_empty()); shot(&mut a, &out, "36 menu"); a.key(Key::Escape, none); assert!(a.menu.is_none()); a.context(700, 600); click(&mut a, Act::NewFolder, none, false); calm(&mut a); a.key(Key::Enter, none); calm(&mut a); assert!(d.join("New folder").exists());
    // In pictures too. What is locked keeps its name.
    a.act(Act::View(View::Large), none); calm(&mut a); a.key(Key::F2, none); shot(&mut a, &out, "37 naming in pictures"); a.key(Key::Escape, none); a.go("C:\\"); calm(&mut a); let i = row(&a, "Windows"); a.act(Act::Row(i), none); a.key(Key::F2, none); assert!(a.naming.is_none()); a.key(Key::Letter('X'), ctrl); assert!(a.cut.is_none());
    a.work.end(); a.pics.end();
}
/// Finding in all folders below: everything that fits, nothing through a link, and nothing deleted by mistake from there.
#[test]
fn finds_below() {
    let (_g, d) = ground("Harbor"); let out = d.parent().unwrap().parent().unwrap().join("shots"); fs::create_dir_all(&out).unwrap(); let none = Mods::default(); let ctrl = Mods { ctrl: true, ..none };
    for i in 0..40 { let p = d.join(format!("set {i}")).join("Deep").join("写真"); fs::create_dir_all(&p).unwrap(); for k in 0..250 { fs::write(p.join(format!("Item {k}.{}", ["PNG", "txt", "uasset", "png", "md"][k % 5])), "x").unwrap(); } }
    fs::write(d.join("lantern.png"), "x").unwrap(); fs::write(d.join("set 3").join("Lantern two.md"), "x").unwrap(); let outside = d.parent().unwrap().join("outside of it"); let _ = fs::create_dir(&outside); fs::write(outside.join("lantern outside.txt"), "x").unwrap(); assert!(std::process::Command::new("cmd").args(["/c", "mklink", "/J"]).arg(d.join("set 1").join("way out")).arg(&outside).output().unwrap().status.success());
    let mut a = App::new(Arc::new(|| {}), 1.0); a.places = vec![]; a.go(d.to_str().unwrap()); calm(&mut a); for c in "lantern".encode_utf16() { a.letter(c); } assert_eq!(a.shown.len(), 1); shot(&mut a, &out, "40 here");
    let t = Instant::now(); a.key(Key::Enter, ctrl); while !a.deep.as_ref().unwrap().done() { a.news(); std::thread::sleep(Duration::from_micros(300)); } let read = t.elapsed(); calm(&mut a); let all = a.deep.as_ref().unwrap().count(); assert_eq!(all, (2, 10_000 + 40 * 3 + 3)); assert_eq!(a.shown.len(), 2); shot(&mut a, &out, "41 below");
    // Another word: from memory.
    let t = Instant::now(); a.ask.clear(); a.ask.push_str("item"); a.letter(b' ' as u16); a.letter(b'9' as u16); let each = t.elapsed() / 2; assert_eq!(a.shown.len(), 40 * (0..250).filter(|k| k.to_string().contains('9')).count()); a.ask = ".pn".into(); a.letter(b'g' as u16); assert_eq!(a.shown.len(), 40 * 100 + 1); shot(&mut a, &out, "42 png"); println!("{} names read in {read:.0?}, a letter {each:.1?}", all.1);
    // Nothing is deleted, renamed or moved from here.
    a.act(Act::Row(0), none); for k in [Key::Delete, Key::F2, Key::Letter('X'), Key::Letter('N')] { a.key(k, Mods { shift: k == Key::Letter('N'), ..ctrl }); calm(&mut a); } a.key(Key::Delete, none); calm(&mut a); assert!(a.question.is_none() && a.naming.is_none() && a.cut.is_none() && a.batches.is_empty()); assert!(a.said.as_ref().unwrap().0.starts_with("Go to its folder"));
    // To its folder: on that file. And Esc: this folder again.
    let i = a.shown.iter().position(|i| a.rows[*i as usize].name == "set 7\\Deep\\写真\\Item 8.png").unwrap(); a.act(Act::Row(i), none); a.act(Act::Where, none); calm(&mut a); assert!(a.path.ends_with("写真") && a.deep.is_none()); assert_eq!(a.name_here(), "Item 8.png"); a.key(Key::Left, Mods { alt: true, ..none }); calm(&mut a); assert_eq!(a.rows.len(), 41);
    for c in "nothing like it".encode_utf16() { a.letter(c); } a.act(Act::Deep, none); calm(&mut a); assert!(a.shown.is_empty()); shot(&mut a, &out, "43 nothing"); a.key(Key::Escape, none); calm(&mut a); assert!(a.deep.is_none()); assert_eq!(a.shown.len(), 41);
    for c in "lantern".encode_utf16() { a.letter(c); } a.act(Act::Deep, none); calm(&mut a); let i = a.shown.iter().position(|i| a.rows[*i as usize].name == "lantern.png").unwrap(); a.act(Act::Row(i), none); a.act(Act::Where, none); calm(&mut a); assert_eq!(a.name_here(), "lantern.png"); assert_eq!(a.rows.len(), 41);
    a.work.end(); a.pics.end();
}
/// How long the names of a really large heap take. KAIDO_LOOK says where; it is only read.
#[test]
#[ignore]
fn a_large_heap() {
    let Ok(top) = std::env::var("KAIDO_LOOK") else { return }; for _ in 0..3 { let t = Instant::now(); let mut d = crate::deep::Deep::start(&top, "item 17", Arc::new(|| {})); while !d.done() { d.pull(); std::thread::sleep(Duration::from_millis(1)); } let read = t.elapsed(); let mut l = vec![]; for q in ["i", "it", "item", "item 1", ".png", "lighthouse"] { let t = Instant::now(); let n = d.ask(q).len(); l.push(format!("{q}: {n} in {:.1?}", t.elapsed())); } println!("{:?} read in {read:.1?}; {}", d.count().1, l.join(", ")); }
}
/// How many at once is fastest for files that somebody else made. KAIDO_SETS: a folder with "set 0", "set 1" …, made beforehand by a program that isn't a child of this one.
#[test]
#[ignore]
fn for_good_from_others() {
    let Ok(d) = std::env::var("KAIDO_SETS") else { return }; assert!(d.contains("To Delete") || d.contains("suite-work"));
    for (k, n) in std::env::var("KAIDO_HANDS").unwrap().split(',').map(|n| n.parse::<usize>().unwrap()).enumerate() {
        let r = away(&d, &[Item { name: format!("set {k}"), dir: true, size: 0 }], &crate::safe::Tally::default()); assert_eq!(r.moved, 1); let b = all().into_iter().find(|b| b.id == r.id).unwrap(); give_up(&b).unwrap();
        crate::safe::AT_ONCE.store(n, std::sync::atomic::Ordering::Relaxed); let t = Instant::now(); let y = crate::safe::Tally::default(); assert!(finish(&b.bin, &format!("{}.going", b.id), &y)); let f = y.files.load(std::sync::atomic::Ordering::Relaxed); println!("{n:3} at once: {f} files in {:.1?}, {:.2} ms each", t.elapsed(), t.elapsed().as_secs_f64() * 1000.0 / f as f64);
    }
}
/// How long counting takes with more or fewer hands. KAIDO_LOOK says where; it is only read.
#[test]
#[ignore]
fn how_fast_it_counts() {
    use std::sync::atomic::Ordering::Relaxed; let Ok(top) = std::env::var("KAIDO_LOOK") else { return };
    for n in [8, 16, 32, 48, 8, 16, 32, 48] { crate::space::HANDS.store(n, Relaxed); let mut l = vec![]; for keep in [false, true] { let v = crate::space::Live::default(); let t = Instant::now(); crate::space::run(&[top.clone()], keep, &v); l.push(format!("{:.0?}", t.elapsed())); if keep { l.push(format!("{} files, {} folders", v.files.load(Relaxed), v.folders.load(Relaxed))); let r = v.tree.lock().unwrap(); let t = Instant::now(); let m = r.as_ref().unwrap().map(0, (0.0, 0.0, 1400.0, 900.0), 1.0); l.push(format!("map of {} blocks {:.1?}", m.len(), t.elapsed())); } } println!("{n:2} hands: {}", l.join(", ")); }
    let h = crate::safe::exactly(&top).unwrap(); let y = crate::safe::Tally::default(); let t = Instant::now(); let o = crate::room::Once::on(&h); crate::safe::count(h, &y, &o); println!("the old way: {:.0?}", t.elapsed());
}
/// The space view and Properties, by mouse and by key.
#[test]
fn space_and_properties() {
    use crate::space::Bit; let (_g, d) = ground("Harbor"); let out = d.parent().unwrap().parent().unwrap().join("shots"); fs::create_dir_all(&out).unwrap(); let none = Mods::default(); let alt = Mods { alt: true, ..none };
    let mut all = 0u64; let mut files = 0; for (i, n) in ["Voyages", "Photos of the harbour", "Songs", "Maps", "Notes"].iter().enumerate() { for j in 0..6usize { let p = d.join(n).join(format!("Part {j}")); fs::create_dir_all(&p).unwrap(); for k in 0..(6 + j * 4) { let z = 200_000 / (i + 1) / (k + 1) + 300 * j; fs::write(p.join(format!("item {k}.{}", ["mp4", "jpg", "mp3", "png", "txt"][(i + k / 4) % 5])), vec![7u8; z]).unwrap(); all += z as u64; files += 1; } } }
    fs::write(d.join("Old sea charts.zip"), vec![1u8; 400_000]).unwrap(); all += 400_000; files += 1;
    let mut a = App::new(Arc::new(|| {}), 1.0); a.places = vec![]; a.go(d.to_str().unwrap()); calm(&mut a);
    let settle = |a: &mut App| { let t = Instant::now(); while a.alive() || a.space.as_ref().is_some_and(|s| s.tree.is_none()) { a.news(); assert!(t.elapsed() < Duration::from_secs(10)); std::thread::sleep(Duration::from_millis(1)); } calm(a); };
    // Properties of one folder, of several things, of a file, and of the folder one is in.
    let val = |a: &App, k: &str| a.props.as_ref().unwrap().rows.iter().find(|r| r.0 == k).map(|r| r.1.clone());
    let i = row(&a, "Songs"); a.act(Act::Row(i), none); a.key(Key::Enter, alt); settle(&mut a); assert_eq!(val(&a, "Kind").as_deref(), Some("Folder")); assert!(a.props.as_ref().unwrap().live.is_some()); shot(&mut a, &out, "50 properties folder"); a.key(Key::Escape, none); assert!(a.props.is_none()); assert_eq!(a.sel.len(), 1);
    let i = row(&a, "Old sea charts.zip"); a.act(Act::Row(i), none); a.key(Key::Enter, alt); assert!(val(&a, "Kind").unwrap().contains(".zip") || val(&a, "Kind").unwrap().to_lowercase().contains("zip")); assert!(a.props.as_ref().unwrap().live.is_none()); assert_eq!(a.props.as_ref().unwrap().add, (1, 400_000)); shot(&mut a, &out, "51 properties file"); a.key(Key::Enter, none); assert!(a.props.is_none()); assert_eq!(a.path, d.to_str().unwrap());
    a.key(Key::Letter('A'), Mods { ctrl: true, ..none }); a.key(Key::Enter, alt); settle(&mut a); { let p = a.props.as_ref().unwrap(); let l = p.live.as_ref().unwrap(); use std::sync::atomic::Ordering::Relaxed; assert_eq!((l.files.load(Relaxed) + p.add.0, l.bytes.load(Relaxed) + p.add.1), (files, all)); } shot(&mut a, &out, "52 properties of all");
    // Nothing behind the window can be reached while it is open.
    a.press(300, 160, none, false); assert!(a.props.is_none()); a.key(Key::Escape, none); a.act(Act::Props, none); settle(&mut a); let p = a.props.as_ref().unwrap().place.clone().unwrap(); assert_eq!(p.trim_end_matches('\\'), d.to_str().unwrap()); click(&mut a, Act::Space(p), none, false); assert!(a.props.is_none() && a.page == Page::Space); settle(&mut a);
    shot(&mut a, &out, "53 space"); { let s = a.space.as_ref().unwrap(); let t = s.tree.as_ref().unwrap(); use std::sync::atomic::Ordering::Relaxed; assert_eq!((t.v[0].files as u64, t.v[0].size, s.live.bytes.load(Relaxed)), (files, s.live.disk.load(Relaxed), all)); assert!(s.map.len() > 100); assert_eq!(s.list.len(), 6); assert_eq!(s.image.len() as i32, s.made.unwrap().1.w * s.made.unwrap().1.h); }
    // By key: down to the first folder, into it, and back out onto it.
    a.key(Key::Down, none); let first = a.space.as_ref().unwrap().pick.unwrap(); assert_eq!(a.spot_path(first).unwrap(), d.join("Voyages").to_str().unwrap()); shot(&mut a, &out, "54 chosen"); a.key(Key::Enter, none); let Bit::Dir(v) = first else { panic!() }; assert_eq!(a.space.as_ref().unwrap().at, v); shot(&mut a, &out, "55 inside"); a.key(Key::Back, none); assert_eq!((a.space.as_ref().unwrap().at, a.space.as_ref().unwrap().pick), (0, Some(first)));
    // By mouse on the map: a click chooses, two go into the folder it lies in. The same for a row.
    a.draw(1180, 760); let b = *a.space.as_ref().unwrap().map.iter().find(|b| matches!(b.bit, Bit::File(x, _) if x != 0)).unwrap(); let (x, y) = ((b.x + b.w / 2.0) as i32, (b.y + b.h / 2.0) as i32); a.moved(x, y); shot(&mut a, &out, "56 under the mouse"); a.press(x, y, none, false); assert_eq!(a.space.as_ref().unwrap().pick, Some(b.bit)); a.press(x, y, none, true); assert_ne!(a.space.as_ref().unwrap().at, 0); a.key(Key::Escape, none); assert_eq!(a.space.as_ref().unwrap().at, 0); assert!(a.page == Page::Space);
    // The menu, its properties, and to the thing in its own folder.
    a.draw(1180, 760); a.context(x, y); assert_eq!(a.menu.as_ref().unwrap().items().len(), 2); shot(&mut a, &out, "57 menu"); let w = a.spot_path(b.bit).unwrap(); click(&mut a, Act::Props, none, false); assert_eq!(a.props.as_ref().unwrap().title, format!("“{}”", w.rsplit('\\').next().unwrap())); a.key(Key::Escape, none); assert!(a.page == Page::Space);
    // Nothing is deleted from here.
    a.key(Key::Delete, none); assert!(a.question.is_none() && a.batches.is_empty()); a.act(Act::Where, none); calm(&mut a); assert!(a.page == Page::Folder); assert_eq!(format!(r"{}\{}", a.path, a.name_here()), w);
    // Another look: remembered. F5 counts again and sees what is new.
    a.act(Act::Space(d.to_str().unwrap().into()), none); assert!(a.space.as_ref().unwrap().tree.is_some()); fs::write(d.join("new.bin"), vec![0u8; 5000]).unwrap(); a.key(Key::F5, none); settle(&mut a); assert_eq!(a.space.as_ref().unwrap().live.bytes.load(std::sync::atomic::Ordering::Relaxed), all + 5000);
    for (w, h) in [(700, 420), (420, 300), (1900, 1000)] { a.draw(w, h); } a.key(Key::Escape, none); assert!(a.page == Page::Folder);
    a.work.end(); a.pics.end();
}
/// Where the time goes for each file somebody else made: opening, deleting, closing. KAIDO_SETS as above, KAIDO_SAY: a file for the answers.
#[test]
#[ignore]
fn where_the_time_goes() {
    use std::{io::Write, os::windows::{ffi::OsStrExt, fs::OpenOptionsExt, io::AsRawHandle}, sync::{atomic::{AtomicU64, AtomicUsize, Ordering::Relaxed}, Mutex}}; use windows_sys::Win32::Storage::FileSystem::*;
    let Ok(d) = std::env::var("KAIDO_SETS") else { return }; assert!(d.contains("To Delete") || d.contains("suite-work")); let mut say = fs::File::create(std::env::var("KAIDO_SAY").unwrap()).unwrap();
    for (k, how) in std::env::var("KAIDO_HANDS").unwrap().split(',').enumerate() {
        let (way, n) = how.split_at(1); let n: usize = n.parse().unwrap(); let mut v = vec![]; for f in fs::read_dir(format!(r"{d}\set {k}")).unwrap().flatten() { for g in fs::read_dir(f.path()).unwrap().flatten() { v.push(g.path()); } } let all = v.len();
        let q = Mutex::new(v); let (o, e, c) = (AtomicU64::new(0), AtomicU64::new(0), AtomicU64::new(0)); let bad = AtomicUsize::new(0); let kinds: Mutex<std::collections::BTreeMap<String, (u64, u64)>> = Default::default(); let t = Instant::now();
        std::thread::scope(|s| for _ in 0..n { s.spawn(|| loop { let Some(p) = q.lock().unwrap().pop() else { break }; let t0 = Instant::now();
            if way == "D" { let w: Vec<u16> = p.as_os_str().encode_wide().chain([0]).collect(); if unsafe { DeleteFileW(w.as_ptr()) } == 0 { bad.fetch_add(1, Relaxed); } e.fetch_add(t0.elapsed().as_micros() as u64, Relaxed); }
            else { let share = FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE; let Ok(f) = fs::OpenOptions::new().access_mode(0x0001_0000).share_mode(share).custom_flags(FILE_FLAG_OPEN_REPARSE_POINT).open(&p) else { bad.fetch_add(1, Relaxed); continue }; let t1 = Instant::now();
                let ok = if way == "P" { let i = FILE_DISPOSITION_INFO_EX { Flags: FILE_DISPOSITION_FLAG_DELETE | FILE_DISPOSITION_FLAG_POSIX_SEMANTICS | FILE_DISPOSITION_FLAG_IGNORE_READONLY_ATTRIBUTE }; unsafe { SetFileInformationByHandle(f.as_raw_handle() as _, FileDispositionInfoEx, &i as *const _ as _, 4) } } else { let i = FILE_DISPOSITION_INFO { DeleteFile: true as _ }; unsafe { SetFileInformationByHandle(f.as_raw_handle() as _, FileDispositionInfo, &i as *const _ as _, std::mem::size_of_val(&i) as u32) } }; if ok == 0 { bad.fetch_add(1, Relaxed); }
                let t2 = Instant::now(); drop(f); let t3 = Instant::now(); o.fetch_add((t1 - t0).as_micros() as u64, Relaxed); e.fetch_add((t2 - t1).as_micros() as u64, Relaxed); c.fetch_add((t3 - t2).as_micros() as u64, Relaxed); }
            let x = p.extension().unwrap().to_string_lossy().to_string(); let mut m = kinds.lock().unwrap(); let r = m.entry(x).or_default(); r.0 += 1; r.1 += t0.elapsed().as_micros() as u64; }); });
        let w = t.elapsed().as_secs_f64(); let a = |x: &AtomicU64| x.load(Relaxed) as f64 / all as f64 / 1000.0; writeln!(say, "{way}{n:<4} {all} files {w:5.2} s = {:.2} ms each | for one: open {:.2}, delete {:.2}, close {:.2} ms | failed {} | {}", w * 1000.0 / all as f64, a(&o), a(&e), a(&c), bad.load(Relaxed), kinds.lock().unwrap().iter().map(|(k, v)| format!("{k} {:.1}", v.1 as f64 / v.0 as f64 / 1000.0)).collect::<Vec<_>>().join(", ")).unwrap();
    }
}
/// How soon the space is free, with files somebody else made. KAIDO_SETS, KAIDO_SAY as above.
#[test]
#[ignore]
fn how_soon_the_space_is_free() {
    use std::{io::Write, sync::atomic::Ordering::Relaxed}; let Ok(d) = std::env::var("KAIDO_SETS") else { return }; assert!(d.contains("To Delete") || d.contains("suite-work")); let mut say = fs::File::create(std::env::var("KAIDO_SAY").unwrap()).unwrap();
    let r = away(&d, &[Item { name: "set 0".into(), dir: true, size: 0 }], &crate::safe::Tally::default()); assert_eq!(r.moved, 1); let b = all().into_iter().find(|b| b.id == r.id).unwrap(); let c = crate::safe::Tally::default(); let (files, bytes) = crate::bin::measure(&b, &c).unwrap(); give_up(&b).unwrap();
    let y = Arc::new(crate::safe::Tally::default()); let (z, id, bin) = (y.clone(), b.id.clone(), b.bin.clone()); let t = Instant::now(); let h = std::thread::spawn(move || finish(&bin, &format!("{id}.going"), &z)); let mut marks = vec![50, 90, 99];
    while !h.is_finished() { let n = y.bytes.load(Relaxed); while marks.first().is_some_and(|m| n * 100 >= bytes * m) { writeln!(say, "{} % of {} free after {:.2?}, {} of {files} files", marks.remove(0), crate::list::size(bytes), t.elapsed(), y.files.load(Relaxed)).unwrap(); } std::thread::sleep(Duration::from_millis(2)); }
    writeln!(say, "all gone after {:.2?}: {}, failed {}", t.elapsed(), h.join().unwrap(), y.failed.load(Relaxed)).unwrap();
}
/// A whole drive, only its numbers. KAIDO_LOOK: the drive. KAIDO_HANDS: how many at once.
#[test]
#[ignore]
fn a_whole_drive() {
    use std::sync::atomic::Ordering::Relaxed; let Ok(top) = std::env::var("KAIDO_LOOK") else { return };
    for n in std::env::var("KAIDO_HANDS").unwrap().split(',') { crate::space::HANDS.store(n.parse().unwrap(), Relaxed); let v = crate::space::Live::default(); let t = Instant::now(); crate::space::run(&[top.clone()], true, &v); let g = |a: &std::sync::atomic::AtomicU64| a.load(Relaxed); println!("{n} hands: {:.2?}, {} files, {} folders, {} by size, {} on the drive, {} links, {} shut", t.elapsed(), g(&v.files), g(&v.folders), crate::list::size(g(&v.bytes)), crate::list::size(g(&v.disk)), g(&v.links), g(&v.shut)); }
}
/// What walking costs: opening by path or through the parent, asking once more at the end or not. Only read. KAIDO_LOOK, KAIDO_WAYS like "p16,r16,R16,R32".
#[test]
#[ignore]
fn what_walking_costs() {
    use std::{ffi::c_void, ptr::null_mut, sync::{atomic::{AtomicU64, AtomicUsize, Ordering::*}, Mutex}}; use windows_sys::{Wdk::{Foundation::OBJECT_ATTRIBUTES, Storage::FileSystem::*}, Win32::{Foundation::*, Storage::FileSystem::*, System::IO::IO_STATUS_BLOCK}};
    struct H(HANDLE); unsafe impl Send for H {} unsafe impl Sync for H {} impl Drop for H { fn drop(&mut self) { unsafe { NtClose(self.0); } } }
    #[link(name = "ntdll")] unsafe extern "system" { fn NtClose(h: HANDLE) -> i32; }
    let Ok(top) = std::env::var("KAIDO_LOOK") else { return };
    for way in std::env::var("KAIDO_WAYS").unwrap().split(',') {
        let (w, n) = way.split_at(1); let n: usize = n.parse().unwrap(); let t = Instant::now(); let (files, bytes, dirs, shut, opening, reading) = Default::default(); let _: [&AtomicU64; 6] = [&files, &bytes, &dirs, &shut, &opening, &reading]; let open = AtomicUsize::new(1);
        let q: Mutex<Vec<(Option<Arc<H>>, Vec<u16>)>> = Mutex::new(vec![(None, format!(r"\??\{top}").encode_utf16().collect())]);
        std::thread::scope(|s| for _ in 0..n { s.spawn(|| { let mut b = vec![0u64; 16384]; while open.load(Acquire) > 0 { let Some((up, name)) = q.lock().unwrap().pop() else { std::thread::sleep(Duration::from_micros(50)); continue };
            unsafe { let t0 = Instant::now(); let u = UNICODE_STRING { Length: name.len() as u16 * 2, MaximumLength: name.len() as u16 * 2, Buffer: name.as_ptr() as *mut _ }; let a = OBJECT_ATTRIBUTES { Length: size_of::<OBJECT_ATTRIBUTES>() as u32, RootDirectory: up.as_ref().map_or(null_mut(), |h| h.0), ObjectName: &u, Attributes: 0x40, SecurityDescriptor: null_mut(), SecurityQualityOfService: null_mut() };
                let (mut h, mut i): (HANDLE, IO_STATUS_BLOCK) = (null_mut(), std::mem::zeroed()); let r = NtCreateFile(&mut h, FILE_LIST_DIRECTORY | SYNCHRONIZE, &a, &mut i, null_mut(), 0, 7, FILE_OPEN, FILE_DIRECTORY_FILE | FILE_SYNCHRONOUS_IO_NONALERT | FILE_OPEN_REPARSE_POINT | FILE_OPEN_FOR_BACKUP_INTENT, null_mut(), 0); opening.fetch_add(t0.elapsed().as_nanos() as u64, Relaxed);
                if r < 0 { shut.fetch_add(1, Relaxed); open.fetch_sub(1, AcqRel); continue; } let h = Arc::new(H(h)); let (mut f, mut z, mut d) = (0, 0u64, vec![]); let t1 = Instant::now();
                loop { let r = NtQueryDirectoryFile(h.0, null_mut(), None, null_mut(), &mut i, b.as_mut_ptr() as *mut c_void, 131072, FileFullDirectoryInformation, false, null_mut(), false); if r != 0 { break; } let got = i.Information; let mut p = b.as_ptr() as *const u8;
                    loop { let e = &*(p as *const FILE_FULL_DIR_INFORMATION); let nm = std::slice::from_raw_parts(e.FileName.as_ptr(), e.FileNameLength as usize / 2); if e.FileAttributes & 0x10 != 0 { if e.FileAttributes & 0x400 == 0 && nm != [46] && nm != [46, 46] { d.push(nm.to_vec()); } } else { f += 1; z += e.EndOfFile as u64; } if e.NextEntryOffset == 0 { break; } p = p.add(e.NextEntryOffset as usize); }
                    if w == "R" && got < 100_000 { break; } }
                reading.fetch_add(t1.elapsed().as_nanos() as u64, Relaxed); files.fetch_add(f, Relaxed); bytes.fetch_add(z, Relaxed); dirs.fetch_add(d.len() as u64, Relaxed); open.fetch_add(d.len(), AcqRel);
                q.lock().unwrap().extend(d.into_iter().map(|n| if w == "p" { let mut x = name.clone(); if x.last() != Some(&92) { x.push(92); } x.extend(n); (None, x) } else { (Some(h.clone()), n) })); open.fetch_sub(1, AcqRel); } } }); });
        let g = |a: &AtomicU64| a.load(Relaxed); let d = g(&dirs).max(1); println!("{way}: {:.2?}, {} files, {} folders, {}, {} shut; for one folder: open {:.0} us, read {:.0} us", t.elapsed(), g(&files), d, crate::list::size(g(&bytes)), g(&shut), g(&opening) as f64 / d as f64 / 1000.0, g(&reading) as f64 / d as f64 / 1000.0);
    }
}
/// Every file of a drive, by its table and by its folders. Needs administrator rights, so it runs in the throwaway Windows. KAIDO_DRIVE: the letter.
#[test]
#[ignore]
fn table_against_folders() {
    use crate::{ntfs, safe}; use std::{collections::HashMap, sync::Mutex}; let Ok(c) = std::env::var("KAIDO_DRIVE") else { return }; let c = c.chars().next().unwrap();
    let all = Mutex::new(vec![]); let t = Instant::now(); let s = ntfs::read(c, 8, &|v| { all.lock().unwrap().extend(v.to_vec()); true }).unwrap(); println!("table: {} records in {:.2?}, {} damaged", s.records, t.elapsed(), s.damaged); let all = all.into_inner().unwrap();
    let mut m: HashMap<u32, ntfs::Found> = HashMap::new(); let mut parts = 0; for f in all.iter().cloned() { if f.part { parts += 1; } let e = m.entry(f.rec).or_default(); e.size = e.size.max(f.size); e.disk += f.disk; e.dir |= f.dir; e.link |= f.link; e.names += f.names; if !f.name.is_empty() && (e.name.is_empty() || !f.part) { e.name = f.name; e.up = f.up; } }
    let path = |r: u32| { let (mut r, mut s) = (r, String::new()); for _ in 0..500 { if r == ntfs::ROOT { return Some(s); } let f = m.get(&r)?; s = format!(r"\{}{s}", f.name); r = f.up; } None };
    let mut by: HashMap<String, (u64, u64, u16)> = m.iter().filter(|(r, f)| !f.dir && !f.link && !f.name.is_empty() && **r != ntfs::ROOT).filter_map(|(r, f)| Some((path(*r)?, (f.size, f.disk, f.names)))).collect(); let in_table = by.len();
    let (mut walked, mut same, mut twice, mut size, mut disk, mut none, mut shown) = (0, 0, 0, 0, 0, 0, 0); let mut q = vec![String::new()]; let t = Instant::now(); let mut lost = vec![];
    while let Some(d) = q.pop() { let Ok(h) = safe::look(&if d.is_empty() { format!("{c}:\\") } else { format!("{c}:{d}") }) else { continue }; let _ = safe::list(&h, |e| { let p = format!(r"{d}\{}", String::from_utf16_lossy(e.name)); if safe::is_link(e.attr, e.tag) { return; } if e.attr & 16 != 0 { q.push(p); return; } walked += 1;
        match by.remove(&p) { None => lost.push(p), Some((z, k, n)) => { /* The folder can say something old about a file with several names. */ let real = if n > 1 { fs::metadata(format!("{c}:{p}")).map_or(e.size, |m| m.len()) } else { e.size }; if p.ends_with("like pressed.exe") { println!("  {p}: {z} bytes, takes {k}, folder {}", e.disk); assert_eq!((z, k), (5 << 20, 409_600)); } let kept = k == 0 && e.size <= 1024; if z != real { size += 1; if shown < 6 { shown += 1; println!("  size {p}: table {z}, folder {}", e.size); } } else if k != e.disk && !kept && !takes(&format!("{c}:{p}"), k) { disk += 1; if shown < 6 { shown += 1; println!("  on the drive {p}: table {k}, folder {}", e.disk); } } else { same += 1; } } } }); }
    // A file with several names stands in the table once, and in the folders under each of them.
    let several: HashMap<String, ()> = m.values().filter(|f| f.names > 1).map(|f| (f.name.clone(), ())).collect(); for p in lost { if fs::metadata(format!("{c}:{p}")).is_ok() && !several.is_empty() && links(&format!("{c}:{p}")) > 1 { twice += 1; } else { none += 1; if shown < 12 { shown += 1; println!("  only in its folder: {p}"); } } }
    let hidden = by.keys().filter(|p| !p.starts_with(r"\$") && !p.starts_with(r"\System Volume")).count(); println!("{walked} files in folders in {:.2?}; {in_table} in the table, {parts} parts; same {same}, more names {twice}, other size {size}, other room {disk}, only in folders {none}, only in the table {hidden}", t.elapsed());
    for p in by.keys().filter(|p| !p.starts_with(r"\$") && !p.starts_with(r"\System Volume")).take(5) { println!("  only in the table: {p}"); }
    let (mut free, mut full) = (0, 0); assert!(unsafe { windows_sys::Win32::Storage::FileSystem::GetDiskFreeSpaceExW(crate::safe::wide(&format!("{c}:\\")).as_ptr(), std::ptr::null_mut(), &mut full, &mut free) } != 0); let sum: u64 = m.values().map(|f| f.disk).sum(); println!("all together: table {sum}, the drive says {} are taken", full - free);
    if c != 'C' { assert_eq!((size, disk, none, hidden), (0, 0, 0, 0)); assert!(sum <= full - free); }
}
/// Whether a file with several streams, or a pressed one, really takes `k`: asked of the file itself, since a folder's list only knows its first stream.
fn takes(p: &str, k: u64) -> bool { use std::os::windows::io::AsRawHandle; use windows_sys::Win32::Storage::FileSystem::*; let Ok(f) = fs::File::open(p) else { return false }; let mut b = vec![0u64; 512]; let mut sum = 0u64; unsafe {
    if GetFileInformationByHandleEx(f.as_raw_handle() as _, FileStreamInfo, b.as_mut_ptr() as *mut _, 4096) != 0 { let mut q = b.as_ptr() as *const u8; loop { let i = &*(q as *const FILE_STREAM_INFO); /* What isn't whole clusters lies in the table itself. */ if i.StreamAllocationSize % 4096 == 0 { sum += i.StreamAllocationSize as u64; } if i.NextEntryOffset == 0 { break; } q = q.add(i.NextEntryOffset as usize); } }
    let mut high = 0; let low = GetCompressedFileSizeW(crate::safe::wide(p).as_ptr(), &mut high); let pressed = ((high as u64) << 32 | low as u64).next_multiple_of(4096); let ok = k == sum || k == pressed; println!("  {} {p}: table {k}, its streams {sum}, pressed {pressed}", if ok { "right:" } else { "WRONG:" }); ok } }
fn links(p: &str) -> u32 { use std::os::windows::io::AsRawHandle; use windows_sys::Win32::Storage::FileSystem::*; let Ok(f) = fs::File::open(p) else { return 0 }; unsafe { let mut i: BY_HANDLE_FILE_INFORMATION = std::mem::zeroed(); if GetFileInformationByHandle(f.as_raw_handle() as _, &mut i) == 0 { 0 } else { i.nNumberOfLinks } } }
/// As much as a full drive holds: ten million records read, packed, sent, put together and laid out. All in memory, made up.
#[test]
#[ignore]
fn ten_million() {
    use crate::{ntfs::{self, Found}, space::{Gather, Live}}; let n = 10_000_000u32; let t = Instant::now();
    let one = ntfs::tests::made(1, 0, &[ntfs::tests::name(40, 1, "Harbour photograph 12.png"), ntfs::tests::outside(0x80, false, 0, 8192, 5000, None)]); std::thread::scope(|s| for _ in 0..8 { s.spawn(|| { let mut b = one.clone(); let mut z = 0; for i in 0..n / 8 { b.copy_from_slice(&one); z += ntfs::record(i + 16, &mut b).unwrap().unwrap().size; } assert!(z > 0); }); }); println!("read out: {:.2?}", t.elapsed());
    let l = Live::default(); let mut g = Gather::default(); let mut x = 9u64; let t = Instant::now(); let mut making = Duration::ZERO; let mut v: Vec<Found> = Vec::with_capacity(4096); let mut i = 16;
    while i < n { let m = Instant::now(); while v.len() < 4096 && i < n { x ^= x << 13; x ^= x >> 7; x ^= x << 17; let dir = i % 5 == 0; let up = if i < 5000 { 5 } else { (x % (i as u64 / 5)) as u32 * 5 }; v.push(Found { rec: i, up: if up < 16 { 5 } else { up }, dir, size: x >> 44, disk: (x >> 44) & !4095, names: 1, name: format!("Harbour thing {i}.png"), ..Default::default() }); i += 1; } making += m.elapsed(); for f in v.drain(..) { g.take(f, &l); } }
    println!("put together: {:.2?}", t.elapsed() - making); let t = Instant::now(); let tree = g.end(&l); println!("in order: {:.2?}, {} files, {} folders", t.elapsed(), tree.v[0].files, tree.v[0].dirs); let t = Instant::now(); let m = tree.map(0, (0.0, 0.0, 1400.0, 900.0), 1.0); println!("map: {:.1?}, {} blocks", t.elapsed(), m.len()); let t = Instant::now(); let w = tree.within(0).len(); println!("list of {w}: {:.1?}", t.elapsed());
}
#[test]
fn a_drive_can_be_given() { for (a, b) in [("V:\"", "V:\\"), ("V:\" ", "V:\\"), ("", ""), ("V:", "V:\\"), ("V:\\", "V:\\"), ("C:\\Some folder", "C:\\Some folder"), ("C:\\Some folder\"", "C:\\Some folder")] { assert_eq!(crate::given(a), b); } }
/// The search on all drives, with one made-up drive.
#[test]
fn the_search() {
    use crate::{hunt::{How, Hunt}, names::{self, Kinds, Names, Order, Walk}}; let none = Mods::default(); let ctrl = Mods { ctrl: true, ..none };
    let (_g, d) = ground("Everything"); let out = d.parent().unwrap().parent().unwrap().join("shots"); fs::create_dir_all(&out).unwrap();
    for i in 0..60 { let p = d.join(["Harbor town", "Old harbor", "Songs", "AppData"][i % 4]).join(format!("set {}", i % 7)); fs::create_dir_all(&p).unwrap(); fs::write(p.join(format!("{} {i}.{}", ["Harbor at dusk", "Lantern street", "写真", "Rain on roof"][i / 4 % 4], ["png", "uasset", "wav", "txt", "mp4", "zip", "exe"][i % 7])), vec![0u8; i * 3111]).unwrap(); } fs::write(d.join("harbor.txt"), "x").unwrap();
    let top = d.to_str().unwrap().to_string(); let wake: crate::work::Wake = Arc::new(|| {}); let mut a = App::new(wake.clone(), 1.0); a.places = vec![("Desktop", top.clone())]; a.go(&top); calm(&mut a);
    let list = Names::read(top.chars().next().unwrap(), &top, &Walk::default(), 4).unwrap(); let c = list.letter;
    a.hunt = Some(Find { hunt: Hunt::of(list, wake), ask: names::Ask::default(), got: None, at: 0, picked: false, here: String::new(), left: None });
    let wait = |a: &mut App| { let t = Instant::now(); loop { a.news(); if a.hunt.as_ref().unwrap().got.as_ref().is_some_and(|g| g.ask == a.hunt.as_ref().unwrap().ask) { break; } assert!(t.elapsed().as_secs() < 10); std::thread::sleep(Duration::from_millis(1)); } }; let n = |a: &App| a.hunt.as_ref().unwrap().got.as_ref().unwrap().v.len();
    a.key(Key::Letter('F'), Mods { ctrl: true, shift: true, ..none }); assert!(a.page == Page::Find && a.ask_on); wait(&mut a); shot(&mut a, &out, "60 search empty");
    for c in "harbor".encode_utf16() { a.letter(c); } wait(&mut a); let all = n(&a); assert!(all > 10); shot(&mut a, &out, "61 search"); assert_eq!(a.found(0).unwrap().0.rsplit('\\').next().unwrap(), "harbor.txt");
    click(&mut a, Act::Kinds(Kinds::Folders), none, false); wait(&mut a); assert_eq!(n(&a), 2); click(&mut a, Act::Kinds(Kinds::Folders), none, false); wait(&mut a); assert_eq!(n(&a), all); click(&mut a, Act::Column(Order::Size), none, false); wait(&mut a); shot(&mut a, &out, "62 by size"); assert!(a.found(0).unwrap().2 >= a.found(1).unwrap().2); click(&mut a, Act::Column(Order::Size), none, false); wait(&mut a); assert!(a.found(all - 1).unwrap().2 >= a.found(all - 2).unwrap().2); click(&mut a, Act::Column(Order::Size), none, false); wait(&mut a); assert_eq!(a.hunt.as_ref().unwrap().ask.order, Order::Best);
    // One folder up from where one is, the found thing is chosen, and not the folder one came from. Going up still chooses that.
    { let mut b = App::new(Arc::new(|| {}), 1.0); let deep = d.join("Songs").join("set 2"); let q = d.join("Songs"); fs::create_dir_all(&deep).unwrap(); fs::write(q.join("zither.txt"), "x").unwrap(); let p = q.join("zither.txt").to_str().unwrap().to_string(); let deep = deep.to_str().unwrap(); b.go(deep); calm(&mut b); b.pointed(&[p.clone()]); calm(&mut b); assert_eq!(b.name_here(), "zither.txt"); assert_eq!(b.sel.len(), 1);
      b.go(deep); calm(&mut b); b.act(Act::Up, none); calm(&mut b); assert_eq!(b.name_here(), "set 2"); b.go(deep); b.pointed(&[p]); calm(&mut b); assert_eq!(b.name_here(), "zither.txt"); }
    // Windows names three, one after the other. Then one anew. A folder that is long: into the middle.
    { let mut b = App::new(Arc::new(|| {}), 1.0); let q = d.join("Named"); fs::create_dir_all(&q).unwrap(); for i in 0..200 { fs::write(q.join(format!("n {i:03}.txt")), "x").unwrap(); } let p = |i: u32| q.join(format!("n {i:03}.txt")).to_str().unwrap().to_string(); b.go(q.to_str().unwrap()); calm(&mut b); b.draw(1180, 760);
      let names = |b: &App| { let mut v: Vec<_> = b.sel.iter().map(|i| b.rows[*i as usize].name.clone()).collect(); v.sort(); v.join("|") };
      b.told_these(&[(p(120), true)]); b.told_these(&[(p(121), false)]); b.told_these(&[(p(122), false)]); calm(&mut b); b.draw(1180, 760); assert_eq!(names(&b), "n 120.txt|n 121.txt|n 122.txt"); assert!(b.scroll > 100 && b.scroll < 118, "{}", b.scroll); for i in 120..123 { assert!(b.hits.iter().any(|h| h.1 == Act::Row(i))); }
      let stood = b.scroll; b.told_these(&[(p(119), true)]); calm(&mut b); b.draw(1180, 760); assert_eq!((names(&b).as_str(), b.scroll), ("n 119.txt", stood)); b.work.end(); b.pics.end(); }
    // To a found file's folder, where it is chosen, and back to the search as it was.
    a.key(Key::Down, none); a.key(Key::Down, none); shot(&mut a, &out, "63 picked"); let (p, ..) = a.found(1).unwrap(); click(&mut a, Act::Where, none, false); calm(&mut a); assert!(a.page == Page::Folder && format!("{}\\{}", a.path, a.name_here()).ends_with(&p[3..].rsplit('\\').next().unwrap().to_string()) || !Path::new(&p).exists());
    a.act(Act::Find(None), none); wait(&mut a); assert_eq!(a.typed(), "harbor"); a.key(Key::Enter, none); a.key(Key::Delete, none); assert!(a.question.is_none()); a.context(400, 330); shot(&mut a, &out, "64 menu"); a.key(Key::Escape, none);
    a.key(Key::Back, ctrl); assert_eq!(a.typed(), ""); a.paste("写真 .png"); wait(&mut a); shot(&mut a, &out, "65 words"); for _ in 0..12 { a.key(Key::Back, none); } for c in "nothing like it".encode_utf16() { a.letter(c); } wait(&mut a); assert_eq!(n(&a), 0); shot(&mut a, &out, "66 nothing");
    // What isn't ready is said, also in a small window.
    a.hunt.as_ref().unwrap().hunt.set(How::First, 1_234_567); a.key(Key::Back, ctrl); a.paste("lantern"); wait(&mut a); a.draw(700, 480); a.cv.png(&out.join("67 small.png")); a.hunt.as_ref().unwrap().hunt.set(How::Older, 99_000); shot(&mut a, &out, "68 older"); a.hunt.as_ref().unwrap().hunt.set(How::Failed, 0); shot(&mut a, &out, "69 failed"); a.hunt.as_ref().unwrap().hunt.set(How::Still, 0); shot(&mut a, &out, "69b still"); assert_eq!(a.hunt.as_ref().unwrap().hunt.asked_again(), 0); a.key(Key::F5, none); assert_eq!(a.hunt.as_ref().unwrap().hunt.asked_again(), 1); a.hunt.as_ref().unwrap().hunt.set(How::Ready, 0);
    // What is typed in a folder comes along.
    a.key(Key::Escape, none); a.key(Key::Escape, none); assert!(a.page == Page::Folder); a.ask.clear(); for c in "rain".encode_utf16() { a.letter(c); } shot(&mut a, &out, "70 on all drives"); click(&mut a, Act::Find(None), none, false); assert_eq!(a.typed(), "rain"); wait(&mut a); a.act(Act::Find(Some(format!("{c}:\\Songs"))), none); wait(&mut a); shot(&mut a, &out, "71 only in"); assert!(n(&a) > 0 && (0..n(&a)).all(|i| a.found(i).unwrap().0.starts_with(&format!("{c}:\\Songs\\")))); click(&mut a, Act::Only, none, false); wait(&mut a); assert!((0..n(&a)).any(|i| !a.found(i).unwrap().0.contains("Songs")));
}

/// The quick look: pictures, text, folders, and what can't be shown. The arrows go on, and it never changes anything.
#[test]
fn quick_look() {
    let (_g, d) = ground("Gallery"); let out = d.parent().unwrap().parent().unwrap().join("shots"); fs::create_dir_all(&out).unwrap(); let none = Mods::default();
    let mut a = App::new(Arc::new(|| {}), 1.0); a.places = vec![]; a.go(d.parent().unwrap().to_str().unwrap()); calm(&mut a); shot(&mut a, &d, "a picture"); shot(&mut a, &d, "b picture");
    fs::write(d.join("c words.txt"), (1..=300).map(|i| format!("Line {i}\tof the harbour, 街道\r\n")).collect::<String>()).unwrap(); fs::write(d.join("d program.exe"), b"MZ\x90\0\x03\0").unwrap(); fs::write(d.join("e empty.txt"), "").unwrap(); fs::create_dir(d.join("f folder")).unwrap(); fs::write(d.join("f folder/x"), "x").unwrap(); fs::write(d.join("g broken.png"), "no picture").unwrap();
    a.go(d.to_str().unwrap()); calm(&mut a); let space = |a: &mut App| a.letter(32); space(&mut a); assert!(a.look.is_none(), "nothing is chosen");
    let look = |a: &mut App| { a.draw(1180, 760); let t = Instant::now(); loop { calm(a); a.draw(1180, 760); if a.look.as_ref().is_none_or(|l| l.seen.is_some()) || t.elapsed().as_millis() > 1500 { break; } } let l = a.look.as_ref().expect("closed"); (l.path.rsplit('\\').next().unwrap().to_string(), match &l.seen { Some(crate::look::Seen::Text(v, _)) => v.len() as i64, Some(crate::look::Seen::Folder(f, n)) => -(*f as i64) - *n as i64 * 100, Some(crate::look::Seen::Nothing) => -9999, None => 0 }) };
    let i = row(&a, "a picture.png"); a.act(Act::Row(i), none); space(&mut a); assert!(a.ask.is_empty()); assert_eq!(look(&mut a), ("a picture.png".into(), 0)); shot(&mut a, &out, "50 picture"); a.key(Key::Down, none); assert_eq!(look(&mut a).0, "b picture.png");
    a.key(Key::Right, none); assert_eq!(look(&mut a), ("c words.txt".into(), 300)); shot(&mut a, &out, "51 text"); a.wheel(-3); a.draw(1180, 760); assert_eq!(a.look.as_ref().unwrap().top, 3); a.wheel(-5000); a.draw(1180, 760); let t = a.look.as_ref().unwrap().top; assert!((200..300).contains(&t), "{t}"); shot(&mut a, &out, "52 the end");
    a.key(Key::Down, none); assert_eq!(look(&mut a).1, -9999); shot(&mut a, &out, "53 nothing"); a.key(Key::Down, none); assert_eq!(look(&mut a).1, 0); a.key(Key::Down, none); assert_eq!(look(&mut a).0, "g broken.png"); shot(&mut a, &out, "55 broken"); a.key(Key::Home, none); assert_eq!(look(&mut a), ("f folder".into(), -1)); shot(&mut a, &out, "54 folder");
    // Delete, and the look goes on to what comes next. Letters, Esc, a click beside it and Space close it.
    a.key(Key::Down, none); assert_eq!(look(&mut a).0, "a picture.png"); a.key(Key::Delete, none); calm(&mut a); assert!(!d.join("a picture.png").exists()); a.key(Key::Letter('Z'), Mods { ctrl: true, ..none }); calm(&mut a); assert!(d.join("a picture.png").exists() && a.look.is_none());
    let i = row(&a, "c words.txt"); a.act(Act::Row(i), none); space(&mut a); look(&mut a); space(&mut a); assert!(a.look.is_none()); space(&mut a); look(&mut a); a.key(Key::Escape, none); assert!(a.look.is_none() && a.sel.len() == 1); space(&mut a); look(&mut a); a.press(5, 5, none, false); assert!(a.look.is_none() && a.path.ends_with(d.file_name().unwrap().to_str().unwrap()));
    // While words are typed, Space is a letter.
    for c in "c w".encode_utf16() { a.letter(c); } assert_eq!((a.ask.as_str(), a.shown.len()), ("c w", 1)); a.act(Act::View(View::Large), none); a.key(Key::Escape, none); calm(&mut a); let i = row(&a, "b picture.png"); a.act(Act::Row(i), none); space(&mut a); assert_eq!(look(&mut a).0, "b picture.png"); assert_eq!(fs::read_dir(&d).unwrap().count(), 7);
    a.work.end(); a.pics.end();
}

/// Dragging, as far as it goes without a real mouse: where things may go, what the keys change, and what happens then.
#[test]
fn dragging() {
    let (_g, d) = ground("Slip"); let out = d.parent().unwrap().parent().unwrap().join("shots"); fs::create_dir_all(&out).unwrap(); let none = Mods::default(); let ctrl = Mods { ctrl: true, ..none };
    for f in ["Boxes", "Crates"] { fs::create_dir(d.join(f)).unwrap(); } for f in ["one.txt", "two.txt", "three.txt"] { fs::write(d.join(f), f).unwrap(); } let other = d.parent().unwrap().join("Outside"); fs::create_dir(&other).unwrap(); fs::write(other.join("guest.txt"), "guest").unwrap();
    let mut a = App::new(Arc::new(|| {}), 1.0); a.places = vec![("Outside".into(), other.to_str().unwrap().into())]; a.go(d.to_str().unwrap()); calm(&mut a); a.draw(1180, 760);
    let at = |a: &App, w: &Act| { let r = a.hits.iter().rev().find(|h| h.1 == *w).unwrap_or_else(|| panic!("no {w:?}")).0; (r.x + 60, r.y + r.h / 2) }; let place = |a: &App, n: &str| at(a, &Act::Row(row(a, n)));
    let rest = |a: &mut App| { let t = Instant::now(); while a.work.courier.busy() { a.news(); assert!(t.elapsed().as_secs() < 20); std::thread::sleep(Duration::from_millis(2)); } calm(a); a.draw(1180, 760); };
    // Two are chosen. Pressing one keeps both; only letting go chooses it alone. A small tremble is no dragging.
    let (o, t) = (place(&a, "one.txt"), place(&a, "two.txt")); a.press(o.0, o.1, none, false); a.release(); a.press(t.0, t.1, ctrl, false); a.release(); assert_eq!(a.sel.len(), 2); a.press(o.0, o.1, none, false); assert_eq!(a.sel.len(), 2); a.moved(o.0 + 2, o.1 + 2); assert!(a.pull_out.is_none()); a.release(); assert_eq!(a.sel.len(), 1);
    a.press(t.0, t.1, ctrl, false); a.release(); a.press(o.0, o.1, none, false); a.moved(o.0 + 30, o.1 + 4); let v = a.pull_out.take().unwrap().0; a.release(); assert!(v.len() == 2 && a.sel.len() == 2);
    // Over a folder: move. With Ctrl: copy. Over the list itself or one of its files: nothing to do. Where only copying is allowed: copy.
    let b = place(&a, "Boxes"); assert_eq!((a.over(b.0, b.1, &v, 0, 3), a.over(b.0, b.1, &v, 8, 3), a.over(b.0, b.1, &v, 0, 1), a.over(b.0, b.1, &v, 0, 0)), (2, 1, 1, 0)); a.over(b.0, b.1, &v, 0, 7); assert_eq!(a.aimed.as_ref().unwrap().words, "Move “one.txt” and 1 more to “Boxes”"); shot(&mut a, &out, "60 over a folder"); let h = place(&a, "three.txt"); assert_eq!((a.over(h.0, h.1, &v, 0, 3), a.over(600, 500, &v, 0, 3), a.over(5, 5, &v, 0, 3)), (0, 0, 0)); assert_eq!(a.over(600, 500, &v, 8, 3), 1); shot(&mut a, &out, "61 over the list");
    // A folder never goes into itself.
    let c = [d.join("Boxes").to_str().unwrap().to_string()]; assert_eq!(a.over(b.0, b.1, &c, 0, 3), 0); let e = a.over(b.0, b.1, &v, 0, 3); a.dropped(&v, e); a.pulled(); rest(&mut a); assert!(d.join("Boxes/one.txt").exists() && d.join("Boxes/two.txt").exists() && !d.join("one.txt").exists()); assert_eq!(a.undo_words().unwrap(), "Undo moving"); a.act(Act::Undo, none); rest(&mut a); assert!(d.join("one.txt").exists());
    // From another program into the open folder: moved on the same drive, copied with Ctrl. To a place on the left.
    let g = [other.join("guest.txt").to_str().unwrap().to_string()]; let e = a.over(600, 500, &g, 8, 3); a.dropped(&g, e); rest(&mut a); assert!(d.join("guest.txt").exists() && other.join("guest.txt").exists()); let l = at(&a, &Act::Go(other.to_str().unwrap().into())); let o = [d.join("one.txt").to_str().unwrap().to_string()]; let e = a.over(l.0, l.1, &o, 0, 3); assert_eq!(e, 2); a.dropped(&o, e); rest(&mut a); assert!(other.join("one.txt").exists() && !d.join("one.txt").exists());
    // Onto the bin, only from Kaidō itself.
    let p = place(&a, "three.txt"); let bin = { let r = a.hits.iter().rev().find(|h| h.1 == Act::Bin).unwrap().0; (r.x + r.w / 2, r.y + r.h / 2) }; let o = [d.join("three.txt").to_str().unwrap().to_string()]; assert_eq!(a.over(bin.0, bin.1, &o, 0, 3), 0); a.press(p.0, p.1, none, false); a.moved(p.0 + 40, p.1); let v = a.pull_out.take().unwrap().0; let e = a.over(bin.0, bin.1, &v, 0, 3); assert_eq!(e, 2); a.dropped(&v, e); a.pulled(); rest(&mut a); assert!(!d.join("three.txt").exists()); assert_eq!(a.undo_words().unwrap(), "Put back “three.txt”");
    a.work.end(); a.pics.end();
}

/// Several folders in one window: each keeps where it was, from outside nothing pushes the open one away.
#[test]
fn several_tabs() {
    let (_g, d) = ground("Tabs"); let out = d.parent().unwrap().parent().unwrap().join("shots"); fs::create_dir_all(&out).unwrap(); let none = Mods::default(); let ctrl = Mods { ctrl: true, ..none }; let both = Mods { ctrl: true, shift: true, ..none };
    for f in ["Harbour", "Market", "Station"] { fs::create_dir(d.join(f)).unwrap(); for i in 0..60 { fs::write(d.join(f).join(format!("{f} {i:02}.txt")), f).unwrap(); } } let p = |n: &str| d.join(n).to_str().unwrap().to_string(); let root = d.to_str().unwrap().to_string();
    let mut a = App::new(Arc::new(|| {}), 1.0); a.go(&root); calm(&mut a); a.draw(1180, 760); let some = |a: &App| (a.hits.iter().filter(|h| matches!(h.1, Act::Tab(_))).count(), a.hits.iter().filter(|h| matches!(h.1, Act::NoTab(_))).count()); assert_eq!(some(&a), (1, 0)); fs::create_dir_all(home()).unwrap(); like::set(K::Tabs, 1); a.draw(1180, 760); assert_eq!(some(&a), (0, 0)); a.new_tab(&root, false); shot(&mut a, &out, "64 tabs above the list"); assert_eq!(some(&a), (2, 2)); a.close_tab(1); like::set(K::Tabs, 0); a.draw(1180, 760); let at = |a: &App, w: &Act| { let r = a.hits.iter().rev().find(|h| h.1 == *w).unwrap_or_else(|| panic!("no {w:?}")).0; (r.x + r.w / 2, r.y + r.h / 2) };
    // The middle button opens behind. Ctrl + Tab goes there, and round.
    let h = at(&a, &Act::Row(row(&a, "Harbour"))); a.middle(h.0, h.1); let h = at(&a, &Act::Row(row(&a, "Market"))); a.middle(h.0, h.1); assert_eq!((a.tabs.len(), a.tab, a.path == root), (3, 0, true)); a.key(Key::Tab, ctrl); calm(&mut a); assert_eq!(a.path, p("Harbour")); assert_eq!(a.rows.len(), 60); shot(&mut a, &out, "65 tabs");
    // What is chosen, looked for and scrolled stays with its tab.
    a.act(Act::Row(20), none); a.wheel(-7); a.draw(1180, 760); let was = (a.scroll, a.sel.clone()); a.key(Key::Tab, ctrl); calm(&mut a); assert_eq!(a.path, p("Market")); a.key(Key::Letter('F'), ctrl); for c in "07".encode_utf16() { a.letter(c); } assert_eq!(a.shown.len(), 1); a.key(Key::Tab, both); assert_eq!((a.path == p("Harbour"), a.scroll, a.sel == was.1, a.rows.len()), (true, was.0, true, 60)); calm(&mut a); assert_eq!((a.scroll, a.sel == was.1), (was.0, true)); a.key(Key::Tab, ctrl); assert_eq!((a.ask.as_str(), a.shown.len()), ("07", 1)); calm(&mut a);
    // Each has a way back of its own.
    a.act(Act::Up, none); calm(&mut a); assert_eq!(a.path, root); a.key(Key::Tab, both); calm(&mut a); assert!(!a.can_before()); a.key(Key::Tab, ctrl); calm(&mut a); a.act(Act::Before, none); calm(&mut a); assert_eq!(a.path, p("Market"));
    // From outside: a tab that is there already, or a new one. For "Show in folder" the file is chosen.
    a.sent(&p("Harbour").to_uppercase()); calm(&mut a); assert_eq!((a.tab, a.tabs.len()), (1, 3)); a.sent(&p("Station")); calm(&mut a); assert_eq!((a.path == p("Station"), a.tabs.len(), a.tab), (true, 4, 2)); a.pointed(&[format!("{}\\Market 33.txt", p("Market"))]); calm(&mut a); assert_eq!(a.path, p("Market")); assert_eq!(a.chosen()[0].name, "Market 33.txt"); assert_eq!(a.tabs.len(), 4);
    // Quick changes while a folder is still being read.
    for _ in 0..9 { a.key(Key::Tab, ctrl); } calm(&mut a); let i = a.tab; assert_eq!(a.path, a.tab_path(i)); a.go(&p("Station")); a.key(Key::Tab, ctrl); a.key(Key::Tab, both); calm(&mut a); assert_eq!(a.path, p("Station"));
    // Closing one, getting it back. The last one stays.
    let n = a.tabs.len(); a.key(Key::Letter('W'), ctrl); calm(&mut a); assert_eq!(a.tabs.len(), n - 1); a.key(Key::Letter('T'), both); calm(&mut a); assert_eq!((a.tabs.len(), a.path == p("Station")), (n, true)); a.draw(1180, 760); let t = at(&a, &Act::Tab(0)); a.middle(t.0, t.1); assert_eq!(a.tabs.len(), n - 1); assert_eq!(a.path, p("Station")); for _ in 0..9 { a.key(Key::Letter('W'), ctrl); } calm(&mut a); assert_eq!(a.tabs.len(), 1); assert!(!a.path.is_empty());
    // A folder that is gone, very many, and dragging onto a tab.
    a.go(&root); calm(&mut a); a.new_tab(&p("Station"), false); fs::rename(d.join("Station"), d.join("Depot")).unwrap(); a.key(Key::Tab, ctrl); calm(&mut a); assert_eq!(a.path, root); a.new_tab(&p("Market"), false); a.draw(1180, 760); let t = at(&a, &Act::Tab(2)); let v = [format!("{}\\Harbour 01.txt", p("Harbour"))]; let e = a.over(t.0, t.1, &v, 0, 3); assert_eq!(e, 2); shot(&mut a, &out, "66 onto a tab"); a.dropped(&v, e); let s = Instant::now(); while a.work.courier.busy() || !d.join("Market/Harbour 01.txt").exists() { a.news(); assert!(s.elapsed().as_secs() < 20); std::thread::sleep(Duration::from_millis(2)); } calm(&mut a);
    // The path of what is chosen, or of the folder.
    a.go(&p("Harbour")); calm(&mut a); a.act(Act::Row(1), none); a.key(Key::Letter('C'), both); assert_eq!(a.copy.take().unwrap(), format!("{}\\Harbour 02.txt", p("Harbour"))); a.copied(true); assert_eq!(a.said.as_ref().unwrap().0, "The path is copied."); let h = at(&a, &Act::Row(1)); a.context(h.0, h.1); assert!(a.menu.as_ref().unwrap().items().iter().any(|i| i.act == Act::OpenWith)); shot(&mut a, &out, "69 menu of a file"); a.menu = None; a.context(700, 640); a.menu = None; a.key(Key::Escape, none); a.sel.clear(); a.act(Act::CopyPath, none); assert_eq!(a.copy.take().unwrap(), p("Harbour"));
    a.go(&root); calm(&mut a); a.draw(1180, 760); let h = at(&a, &Act::Row(row(&a, "Market"))); a.context(h.0, h.1); assert!(a.menu.as_ref().unwrap().items().iter().any(|i| matches!(i.act, Act::NewTab(_)))); a.menu = None; a.sel.clear(); a.context(700, 640); shot(&mut a, &out, "70 menu of the folder"); a.menu = None;
    for _ in 0..60 { a.new_tab(&root, false); } a.to_tab(20); calm(&mut a); assert_eq!(a.tabs.len(), 40); shot(&mut a, &out, "67 forty"); a.act(Act::Bin, none); shot(&mut a, &out, "68 in the bin"); a.work.end(); a.pics.end();
}

/// An accent of one's own: for this theme only, kept, taken back, and everything is drawn in it. Also a colour nobody could read.
#[test]
fn the_accent() {
    let (_g, d) = ground("Accents"); let out = d.parent().unwrap().parent().unwrap().join("shots"); fs::create_dir_all(&out).unwrap(); fs::create_dir_all(home()).unwrap(); let none = Mods::default(); fs::create_dir(d.join("Harbour")).unwrap(); for (n, k) in [("plan.txt", 400), ("dusk.png", 9000), ("ferry.mp4", 30000), ("bells.wav", 14000), ("boats.zip", 20000), ("tide.rs", 3000), ("lamp.exe", 8000), ("sail.blend", 700)] { fs::write(d.join(n), vec![7u8; k]).unwrap(); }
    let mut a = App::new(Arc::new(|| {}), 1.0); a.go(d.to_str().unwrap()); calm(&mut a); let road = || crate::theme::road(); a.act(Act::Theme(7), none); let red = road();
    for (i, c) in [(1, 0xf2c14eu32), (2, 0x74c6ff), (3, 0x8fd67a)] { a.dressed = false; a.act(Act::Accent(Some(c)), none); assert!(a.dressed); assert_eq!(road(), c); a.act(Act::Tab(0), none); calm(&mut a); a.act(Act::Row(3), none); shot(&mut a, &out, &format!("85 sumi {i}")); }
    a.act(Act::Settings, none); shot(&mut a, &out, "86 settings"); click(&mut a, Act::Accent(Some(0xc7acff)), none, false); a.release(); assert_eq!(road(), 0xc7acff); a.act(Act::Accent(Some(0x102040)), none); assert_ne!(road(), 0x102040); shot(&mut a, &out, "87 a dark one"); assert!(a.describe().nodes.iter().any(|n| n.name == "Accent colour: Violet"));
    a.act(Act::Theme(3), none); let snow = road(); a.act(Act::Accent(Some(0xffa364)), none); assert_ne!(road(), snow); a.act(Act::Tab(0), none); calm(&mut a); a.act(Act::Row(3), none); shot(&mut a, &out, "88 snow in orange"); a.act(Act::Theme(0), none); assert_eq!(road(), crate::theme::ALL[0].road);
    // The next start, a file somebody wrote nonsense into, and back to the theme's own.
    a.act(Act::Theme(7), none); let dark = road(); crate::theme::try_on(0); crate::theme::load(); assert_eq!(road(), dark); a.act(Act::Accent(None), none); assert_eq!(road(), red); crate::theme::load(); assert_eq!(road(), red);
    fs::write(home().join("accents.txt"), "Sumi zzz\nMoon ffffff\n\nSumi\nSnow 1ffffff\nUmi 8fd67a\n").unwrap(); crate::theme::load(); assert_eq!(road(), red); a.act(Act::Theme(5), none); assert_eq!(road(), 0x8fd67a);
    // Windows' own window is asked for, not opened from in here.
    a.act(Act::OwnAccent, none); assert!(std::mem::take(&mut a.colour)); a.act(Act::Theme(0), none); a.work.end(); a.pics.end();
}

/// Logos of programs instead of drawings: in every view, in the search of a folder, the bin and "Used often", pale ones, and off again.
#[test]
fn the_logos() {
    let (_g, d) = ground("Logos"); let out = d.parent().unwrap().parent().unwrap().join("shots"); fs::create_dir_all(&out).unwrap(); fs::create_dir_all(home()).unwrap(); let none = Mods::default(); fs::create_dir(d.join("Harbour")).unwrap();
    for n in ["plan.txt", "data.json", "ferry.mp4", "bells.wav", "boats.zip", "tide.rs", "lamp.exe", "dusk.png", "no ending", "odd.xyz"] { fs::write(d.join(n), "made up").unwrap(); } fs::write(d.join("quiet.txt"), "made up").unwrap(); assert!(std::process::Command::new("attrib").arg("+h").arg(d.join("quiet.txt")).status().unwrap().success());
    let mut a = App::new(Arc::new(|| {}), 1.0); a.places = vec![]; a.go(d.to_str().unwrap()); a.draw(1180, 760); calm(&mut a); a.draw(1180, 760); calm(&mut a);
    let gold = |a: &mut App| { a.draw(1180, 760); calm(a); a.draw(1180, 760); let n = a.cv.w as usize; a.cv.pixels().chunks(n).skip(110).flat_map(|r| r[230..].to_vec()).filter(|p| p & 0xffffff == 0xd8a24a).count() };
    for (i, v) in View::ALL.into_iter().enumerate() { a.act(Act::View(v), none); let n = gold(&mut a); assert!(n > 300, "{v:?}: {n}"); shot(&mut a, &out, &format!("70 {i} {v:?}")); }
    // Chosen, being looked at, and what stands in the bin.
    a.act(Act::View(View::Details), none); let k = gold(&mut a); a.act(Act::Like(K::Logos, 1), none); assert_eq!(gold(&mut a), 0); shot(&mut a, &out, "71 drawings"); a.act(Act::View(View::Large), none); assert_eq!(gold(&mut a), 0); a.act(Act::View(View::Details), none); a.act(Act::Like(K::Logos, 0), none); assert_eq!(gold(&mut a), k);
    // What was chosen by hand stays, also when it was the same as the rule and the rule changes. Others follow it.
    let sub = d.join("Harbour").to_str().unwrap().to_string(); a.act(Act::Like(K::View, View::Large.number()), none); assert_eq!(a.view, View::Details); let v = crate::app::view::Views::load(); assert_eq!((v.of(d.to_str().unwrap()), v.of(&sub)), (View::Details, View::Large)); a.act(Act::Like(K::View, 0), none);
    // Windows says that other programs open them now: nothing blinks.
    a.logos.again(); a.draw(1180, 760); let n = a.cv.w as usize; assert!(a.cv.pixels().chunks(n).skip(110).flat_map(|r| r[230..].to_vec()).filter(|p| p & 0xffffff == 0xd8a24a).count() == k); calm(&mut a); a.work.end(); a.pics.end();
}

/// Every theme with a folder, a menu, a question and the space map; one is kept for the next start.
#[test]
fn themes() {
    let (_g, d) = ground("Themes"); let out = d.parent().unwrap().parent().unwrap().join("shots"); fs::create_dir_all(&out).unwrap(); let none = Mods::default(); fs::create_dir(d.join("Harbour")).unwrap(); for (n, k) in [("plan.txt", 400), ("dusk.png", 9000), ("ferry.mp4", 30000), ("bells.wav", 14000), ("boats.zip", 20000), ("tide.rs", 3000), ("lamp.exe", 8000)] { fs::write(d.join(n), vec![7u8; k]).unwrap(); fs::write(d.join("Harbour").join(n), vec![7u8; k * 2]).unwrap(); }
    let mut a = App::new(Arc::new(|| {}), 1.0); a.go(d.to_str().unwrap()); calm(&mut a); a.new_tab(d.join("Harbour").to_str().unwrap(), false);
    for (i, t) in crate::theme::ALL.iter().enumerate() {
        a.act(Act::Theme(i), none); assert!(std::mem::take(&mut a.dressed)); a.act(Act::Tab(0), none); calm(&mut a); a.draw(1180, 760); let h = a.hits.iter().rev().find(|h| h.1 == Act::Row(3)).unwrap().0; a.act(Act::Row(3), none); a.moved(h.x + 9, h.y + 40); a.context(h.x + 400, h.y + 9); shot(&mut a, &out, &format!("80 {i} {}", t.name)); a.menu = None;
    }
    a.act(Act::Space(d.to_str().unwrap().into()), none); let s = Instant::now(); while a.space.as_ref().is_none_or(|s| s.tree.is_none()) { a.news(); assert!(s.elapsed().as_secs() < 20); std::thread::sleep(Duration::from_millis(2)); } a.act(Act::Theme(3), none); shot(&mut a, &out, "81 map in snow"); a.act(Act::Theme(6), none); shot(&mut a, &out, "82 map in momiji");
    a.act(Act::Settings, none); a.act(Act::Theme(4), none); shot(&mut a, &out, "83 settings"); a.draw(700, 420); a.wheel(-99); a.draw(700, 420); assert!(a.bin_scroll > 0); shot(&mut a, &out, "84 settings small"); crate::theme::load(); assert_eq!(crate::theme::now().name, "Sakura"); a.act(Act::Theme(0), none); a.work.end(); a.pics.end();
}

/// The window in words, and every button without a mouse.
#[test]
fn in_words() {
    use crate::access::{Node, Role, Tree}; let (_g, d) = ground("Words"); let none = Mods::default(); let ctrl = Mods { ctrl: true, ..none }; fs::create_dir(d.join("Harbour")).unwrap(); fs::write(d.join("a plan.txt"), vec![b'x'; 400]).unwrap(); fs::write(d.join("z tide.png"), vec![7u8; 9000]).unwrap();
    let mut a = App::new(Arc::new(|| {}), 1.0); a.go(d.to_str().unwrap()); calm(&mut a);
    fn told(a: &mut App) -> Tree { a.draw(1180, 760); a.describe() } fn find<'a>(t: &'a Tree, s: &str) -> &'a Node { t.nodes.iter().find(|n| n.name == s).unwrap_or_else(|| panic!("nothing is called {s:?}: {:#?}", t.nodes.iter().map(|n| (n.role, &n.name)).collect::<Vec<_>>())) }
    // Every button has a name, no two are called alike, and nothing on the window goes unsaid.
    let all = |a: &mut App, what: &str| { let t = told(a); let mut names = std::collections::HashSet::new(); for n in t.nodes.iter().skip(1).filter(|n| matches!(n.role, Role::Button | Role::Choice | Role::Item | Role::Tab | Role::Edit)) { assert!(!n.name.trim().is_empty(), "{what}: {n:?}"); assert!(n.role == Role::Tab || names.insert((n.role as u8, n.name.clone())), "{what}: two are called {:?}", n.name); }
        for (_, s) in a.cv.told.as_ref().unwrap() { assert!(t.nodes.iter().any(|n| n.name.contains(s.as_str()) || n.value.as_ref().is_some_and(|v| v.contains(s.as_str())) || matches!(n.role, Role::Edit)), "{what}: {s:?} isn't said"); } t };
    let t = all(&mut a, "folder"); for s in ["Up one folder", "View: Large", "All views", "Find in this folder", "Settings", "Bin"] { find(&t, s); } let r = t.nodes.iter().find(|n| n.name.starts_with("a plan.txt, Text, Today")).unwrap(); assert!(r.name.ends_with("400 B") && r.role == Role::Row && r.place == (2, 3, 0) && r.chosen == Some(false), "{r:?}"); assert_eq!(t.nodes[r.up].role, Role::List); assert!(t.nodes[t.focus].name.starts_with("Harbour, Folder"));
    // The arrows, a name being typed, the list sorted the other way: the number stays with the file.
    // The first arrow chooses where one is, the second goes on.
    a.key(Key::Down, none); if a.name_here() != "a plan.txt" { a.key(Key::Down, none); } let t = told(&mut a); let r = &t.nodes[t.focus]; assert!(r.name.starts_with("a plan.txt") && r.chosen == Some(true), "{r:?}"); let id = r.id; a.act(Act::Head(crate::list::By::Name), none); calm(&mut a); let t = told(&mut a); assert!(t.nodes[t.at(id).unwrap()].name.starts_with("a plan.txt")); a.act(Act::Head(crate::list::By::Name), none); calm(&mut a);
    a.key(Key::F2, none); let t = told(&mut a); assert_eq!((t.nodes[t.focus].role, t.nodes[t.focus].value.as_deref()), (Role::Edit, Some("a plan.txt"))); a.key(Key::Escape, none);
    // The menu by keyboard.
    told(&mut a); a.menu_key(); let t = all(&mut a, "menu"); assert!(t.nodes[t.focus].role == Role::Item && t.nodes[t.focus].name.starts_with("Open"), "{:?}", t.nodes[t.focus]); while !{ let t = told(&mut a); t.nodes[t.focus].name.starts_with("Copy the path") } { a.key(Key::Down, none); } a.key(Key::Enter, none); assert!(a.menu.is_none() && a.copy.take().unwrap().ends_with("a plan.txt")); assert!(a.sel.len() == 1);
    // Tab goes round all buttons and comes back to the list. Enter presses.
    let mut seen = vec![]; for _ in 0..60 { a.key(Key::Tab, none); let t = told(&mut a); if a.ring.is_none() { break; } seen.push(t.nodes[t.focus].name.clone()); } assert!(a.ring.is_none() && seen.len() > 12 && seen.iter().any(|s| s == "Settings"), "{seen:?}"); while !{ a.key(Key::Tab, none); let t = told(&mut a); t.nodes[t.focus].name == "Settings" } {} a.key(Key::Enter, none); assert!(a.page == Page::Settings); a.key(Key::Escape, none); assert!(a.page == Page::Folder, "one Esc goes back"); a.act(Act::Settings, none); for p in like::Part::ALL { a.act(Act::Part(p), none); all(&mut a, p.words()); } a.act(Act::Part(like::Part::Windows), none); let t = all(&mut a, "with Windows"); find(&t, "Close the window"); find(&t, "Kaidō's folder in “Save as” windows: Switch on"); a.act(Act::Part(like::Part::Look), none); let t = all(&mut a, "settings"); find(&t, "Colours: Snow"); assert_eq!(find(&t, "Transparency: Soft").chosen, Some(true)); assert_eq!(find(&t, "Colours: Kaidō").chosen, Some(true));
    // What a screen reader does: press, write, choose.
    let id = find(&t, "Colours: Umi").id; a.told_to(crate::access::FOCUS, id); a.told_to(crate::access::PRESS, id); assert_eq!(crate::theme::now().name, "Umi"); assert!(a.ring.is_some()); a.key(Key::Escape, none); assert!(a.page == Page::Folder, "one Esc goes back from a colour as well"); a.act(Act::Settings, none); a.act(Act::Theme(0), none); a.act(Act::Go(d.to_str().unwrap().into()), none); calm(&mut a); let t = told(&mut a); let id = t.nodes.iter().find(|n| n.name.starts_with("z tide.png")).unwrap().id; a.told_to(crate::access::FOCUS, id); assert_eq!(a.chosen()[0].name, "z tide.png");
    // A question, what is asked and the button the keyboard is on.
    a.sel.clear(); a.act(Act::Row(0), none); a.key(Key::Delete, none); assert!(a.question.is_some()); let t = all(&mut a, "question"); let q = &t.nodes[1]; assert!(q.role == Role::Dialog && q.name == "Delete “Harbour”?", "{q:?}"); assert_eq!(t.nodes[t.focus].name, "Delete"); a.key(Key::Tab, none); let t = told(&mut a); assert_eq!(t.nodes[t.focus].name, "Keep it"); let id = t.nodes[t.focus].id; a.told_to(crate::access::PRESS, id); assert!(a.question.is_none() && d.join("Harbour").exists());
    // The other pages, a tab, properties, the quick look, the search.
    a.new_tab(d.join("Harbour").to_str().unwrap(), false); a.key(Key::Tab, ctrl); calm(&mut a); a.key(Key::Tab, ctrl); calm(&mut a); all(&mut a, "tabs"); a.act(Act::Row(1), none); a.act(Act::Props, none); let t = all(&mut a, "properties"); assert_eq!(t.nodes[1].role, Role::Dialog); a.key(Key::Escape, none); a.act(Act::Look, none); calm(&mut a); all(&mut a, "look"); a.key(Key::Escape, none); for p in [Act::Bin, Act::Problems, Act::View(View::Large)] { let s = format!("{p:?}"); a.act(p, none); if s.starts_with("View") { a.page = Page::Folder; } all(&mut a, &s); } a.act(Act::View(View::Details), none); a.work.end(); a.pics.end();
}

/// How long dragging holds the window up with very many files. Run by hand.
#[test]
#[ignore]
fn dragging_ten_thousand() {
    let (_g, d) = ground("Many"); for i in 0..10_000 { fs::write(d.join(format!("wave {i:05}.txt")), "x").unwrap(); } let to = d.parent().unwrap().join("Calm water"); fs::create_dir_all(&to).unwrap(); let mut a = App::new(Arc::new(|| {}), 1.0); a.places = vec![("Calm".into(), to.to_str().unwrap().into())]; a.go(d.to_str().unwrap()); calm(&mut a); a.draw(1180, 760);
    let v: Vec<String> = a.rows.iter().map(|r| join(d.to_str().unwrap(), &r.name)).collect(); let r = a.hits.iter().find(|h| h.1 == Act::Go(to.to_str().unwrap().into())).unwrap().0; let t = Instant::now(); for i in 0..100 { assert_eq!(a.over(r.x + 5 + i % 9, r.y + 5, &v, 0, 3), 2); } println!("each movement {:.2} ms", t.elapsed().as_secs_f64() * 10.0);
    let t = Instant::now(); drop(crate::drag::load(&v)); println!("ready for Windows after {:.0} ms", t.elapsed().as_secs_f64() * 1000.0); a.work.end(); a.pics.end();
}

/// Every page in one language. Whatever Kaidō says itself has to have room, only names may be cut.
fn spoken_in(l: crate::words::Lang) {
    use crate::{hunt::{How, Hunt}, names::{self, Names, Walk}, words::{self, Lang}}; words::set(l); let none = Mods::default(); let ctrl = Mods { ctrl: true, ..none };
    let (_g, d) = ground("Tongue"); let out = d.parent().unwrap().parent().unwrap().join("shots"); fs::create_dir_all(&out).unwrap(); let tag = l.tag();
    fs::create_dir_all(d.join("Harbour").join("Boats")).unwrap(); for (n, k) in [("plan.txt", 400), ("dusk.png", 9000), ("ferry.mp4", 30000), ("bells.wav", 14000), ("boats.zip", 20000), ("tide.rs", 3000), ("lamp.exe", 8000), ("map.xyz", 700)] { fs::write(d.join(n), vec![7u8; k]).unwrap(); fs::write(d.join("Harbour").join(n), vec![7u8; k * 2]).unwrap(); }
    let top = d.to_str().unwrap().to_string(); let wake: crate::work::Wake = Arc::new(|| {}); let mut a = App::new(wake.clone(), 1.0); a.go(&top); calm(&mut a); let mut short: Vec<String> = vec![];
    let mut see = |a: &mut App, n: &str| for (w, h, s) in [(1180, 760, ""), (900, 620, " small")] { a.draw(w, h); a.cv.cut.clear(); a.draw(w, h); a.cv.png(&out.join(format!("{tag} {n}{s}.png"))); for (t, need, has) in a.cv.cut.drain(..) { if ![":\\", "Tongue", "plan", "Harbour", "Boats", "\\", ".txt", ".png"].iter().any(|k| t.contains(k)) { short.push(format!("{n}{s}: {t:?} needs {need} and has {has}")); } } };
    a.act(Act::Row(0), none); a.act(Act::Row(3), ctrl); see(&mut a, "1 folder"); a.key(Key::Letter('C'), ctrl); see(&mut a, "2 copied"); let r = a.hits.iter().rev().find(|h| h.1 == Act::Row(0)).unwrap().0; a.act(Act::Row(0), none); a.draw(1180, 760); a.context(r.x + 200, r.y + 8); see(&mut a, "3 menu"); a.menu = None; a.draw(1180, 760); a.context(r.x + 200, 640); see(&mut a, "4 menu of the folder"); a.menu = None;
    a.act(Act::Row(0), none); a.act(Act::Props, none); calm(&mut a); std::thread::sleep(Duration::from_millis(200)); see(&mut a, "5 properties"); a.key(Key::Escape, none); a.act(Act::Row(0), none); a.key(Key::Delete, none); calm(&mut a); see(&mut a, "6 question"); a.key(Key::Escape, none);
    let i = row(&a, "plan.txt"); a.act(Act::Row(i), none); a.key(Key::Delete, none); calm(&mut a); see(&mut a, "7 deleted"); a.act(Act::Bin, none); a.act(Act::Entry(0), none); see(&mut a, "8 bin"); a.act(Act::ForGood, none); see(&mut a, "9 for good"); a.key(Key::Escape, none);
    a.placed = true; a.act(Act::Settings, none); a.placed = true; see(&mut a, "10 settings"); a.wheel(-99); see(&mut a, "11 settings below"); crate::problems::start(&d.join("Problems")); for p in crate::problem_list::Problem::ALL { crate::problems::note(*p, crate::problems::Detail::System(5)); } a.act(Act::Problems, none); see(&mut a, "12 problems"); a.wheel(-3); see(&mut a, "13 problems below"); a.wheel(-9); see(&mut a, "14 problems end");
    a.act(Act::Space(top.clone()), none); let s = Instant::now(); while a.space.as_ref().is_none_or(|s| s.tree.is_none()) { a.news(); assert!(s.elapsed().as_secs() < 20); std::thread::sleep(Duration::from_millis(2)); } see(&mut a, "15 space");
    let list = Names::read(top.chars().next().unwrap(), &top, &Walk::default(), 4).unwrap(); a.hunt = Some(Find { hunt: Hunt::of(list, wake), ask: names::Ask::default(), got: None, at: 0, picked: false, here: String::new(), left: None }); a.act(Act::Find(None), none);
    let wait = |a: &mut App| { let t = Instant::now(); loop { a.news(); if a.hunt.as_ref().unwrap().got.as_ref().is_some_and(|g| g.ask == a.hunt.as_ref().unwrap().ask) { break; } assert!(t.elapsed().as_secs() < 10); std::thread::sleep(Duration::from_millis(1)); } }; wait(&mut a); see(&mut a, "16 search empty"); a.paste("a"); wait(&mut a); a.key(Key::Down, none); see(&mut a, "17 search");
    for (h, n) in [(How::First, "18 first"), (How::Older, "19 older"), (How::Still, "20 still"), (How::Failed, "21 failed")] { a.hunt.as_ref().unwrap().hunt.set(h, 1_234_567); see(&mut a, n); }
    a.key(Key::Escape, none); a.key(Key::Escape, none); a.act(Act::Settings, none); a.key(Key::Escape, none); a.go(&top); calm(&mut a); let (tx, _rx) = std::sync::mpsc::channel(); a.question = Some(Question { about: About::Clash(crate::courier::Clash { n: 12, first: "plan.txt".into(), gone: true, to: top.clone(), tell: crate::courier::Tell::Engine(tx) }), yes: true }); see(&mut a, "22 there already"); a.question = Some(Question { about: About::Close, yes: false }); see(&mut a, "23 close"); a.question = None; a.choosing = Some((0, false)); a.said = None; a.draw(1180, 760); see(&mut a, "26 choosing"); a.choosing = None;
    a.act(Act::Row(1), none); a.draw(1180, 760); a.said = None; for c in "zz".encode_utf16() { a.letter(c); } see(&mut a, "24 nothing here");
    for (w, went) in [(900, None), (420, None), (420, Some((0, crate::savebar::Went::Stayed))), (900, Some((1, crate::savebar::Went::Done)))] { let mut b = crate::savebar::Bar { to: vec![top.clone(), format!("{top}\\Harbour"), format!("{top}\\Harbour\\Boats")], hot: Some(0), went, ..Default::default() }; let w = b.wide(&mut a.cv, w); a.cv.cut.clear(); b.draw(&mut a.cv, w); a.cv.png(&out.join(format!("{tag} 25 bar {w} {}.png", went.is_some()))); for (t, need, has) in a.cv.cut.drain(..) { if !["Tongue", "Harbour", "Boats"].iter().any(|k| t.contains(k)) { short.push(format!("bar: {t:?} needs {need} and has {has}")); } } }
    // What is said along the bottom may take three small lines there, in a narrow window too.
    let font = crate::gfx::CAPTION; for (k, _) in crate::words_list::used() { let k: &'static str = Box::leak(k.into_boxed_str()); let t = words::tr(k); if t.ends_with(['.', '。']) && !k.contains("are still in Kaidō's bin") { let h = a.cv.words_h(font, 620, 17.0, t); if h > 56 { short.push(format!("said: {t:?} is {h} high")); } } }
    if l == Lang::Long { println!("{} without room: {short:#?}", short.len()); } else { assert!(short.is_empty(), "{} without room: {short:#?}", short.len()); } a.work.end(); a.pics.end();
}
#[test] fn spoken_en() { spoken_in(crate::words::Lang::En); }
#[test] fn spoken_de() { spoken_in(crate::words::Lang::De); }
#[test] fn spoken_es() { spoken_in(crate::words::Lang::Es); }
#[test] fn spoken_ru() { spoken_in(crate::words::Lang::Ru); }
#[test] fn spoken_zh() { spoken_in(crate::words::Lang::Zh); }
#[test] fn spoken_ja() { spoken_in(crate::words::Lang::Ja); }
#[test] fn spoken_ko() { spoken_in(crate::words::Lang::Ko); }
#[test] fn spoken_long() { spoken_in(crate::words::Lang::Long); }

/// Every page under Settings and every choice on it: each does what it says, and stays.
#[test]
fn the_settings() {
    let (_g, d) = ground("Choices"); let out = d.parent().unwrap().parent().unwrap().join("shots"); fs::create_dir_all(&out).unwrap(); fs::create_dir_all(home()).unwrap(); let none = Mods::default(); let part = |a: &mut App, p| { a.act(Act::Settings, Mods::default()); a.act(Act::Part(p), Mods::default()); };
    for n in ["alpha", "omega"] { fs::create_dir(d.join(n)).unwrap(); } for n in ["beta.txt", "gamma.tar.gz", ".quiet", "none"] { fs::write(d.join(n), "made up").unwrap(); } fs::write(d.join("hidden.txt"), "made up").unwrap(); assert!(std::process::Command::new("attrib").arg("+h").arg(d.join("hidden.txt")).status().unwrap().success());
    let mut a = App::new(Arc::new(|| {}), 1.0); a.go(d.to_str().unwrap()); calm(&mut a); let names = |a: &App| a.shown.iter().map(|i| a.rows[*i as usize].called().to_string()).collect::<Vec<_>>(); assert_eq!(names(&a).len(), 7);
    // Every way of every choice can be clicked, on all pages, in a large and a small window and in a long language.
    for p in like::Part::ALL { part(&mut a, p); shot(&mut a, &out, &format!("90 {p:?}")); for w in like::ALL.iter().filter(|w| w.part == p && w.k != K::Size && w.k != K::Vivid) { for v in (0..w.ways.len()).rev() { a.wheel(99); for _ in 0..30 { a.draw(1180, 760); if a.hits.iter().any(|h| h.1 == Act::Like(w.k, v as u8)) { break; } a.wheel(-1); } click(&mut a, Act::Like(w.k, v as u8), none, false); a.release(); assert_eq!(like::get(w.k), v as u8, "{:?}", w.k); } } let was = like::as_it_came(p); if !was { a.wheel(-99); click(&mut a, Act::AsItCame(p), none, false); a.wheel(99); } assert!(like::as_it_came(p)); a.draw(1180, 760); assert!(!a.hits.iter().any(|h| h.1 == Act::AsItCame(p))); }
    let was = crate::words::chosen(); for l in [crate::words::Lang::Ru, crate::words::Lang::De, crate::words::Lang::Ja] { a.act(Act::Speak(Some(l)), none); for p in like::Part::ALL { part(&mut a, p); shot(&mut a, &out, &format!("91 {p:?} {}", l.tag())); a.draw(640, 420); a.cv.png(&out.join(format!("92 {p:?} {} small.png", l.tag()))); a.wheel(-99); a.draw(640, 420); let r = a.hits.iter().filter(|h| matches!(h.1, Act::Like(..) | Act::Speak(_))).map(|h| h.0.right()).max().unwrap_or(0); assert!(r <= 640); } } a.act(Act::Speak(was), none);
    // Tab reaches what is further down as well, once each, and it rolls there.
    a.cv.set_scale(1.0); part(&mut a, like::Part::Folders); a.draw(640, 420); let mut seen = vec![]; for _ in 0..80 { a.key(Key::Tab, none); let Some(r) = a.ring.clone() else { break }; a.draw(640, 420); let b = a.hits.iter().rev().find(|h| h.1 == r).unwrap_or_else(|| panic!("{r:?} isn't seen")).0; assert!(b.h > 14, "{r:?} {b:?}"); assert!(!seen.contains(&r)); seen.push(r); } assert!(a.ring.is_none()); assert_eq!(seen.iter().filter(|a| matches!(a, Act::Like(..))).count(), 28); assert!(a.bin_scroll > 0);
    // Nothing on the left lies over anything else, however low the window is.
    for (w, h) in [(640, 420), (640, 480), (900, 560), (1180, 760)] { a.draw(w, h); let v: Vec<_> = a.hits.iter().filter(|b| b.0.x < 40 && b.0.y > 60 && matches!(b.1, Act::Go(_) | Act::Find(_) | Act::Bin | Act::Space(_) | Act::Problems | Act::Settings)).cloned().collect(); assert!(v.len() >= 6, "{w} {h} {}", v.len()); for (i, x) in v.iter().enumerate() { for y in &v[i + 1..] { let b = x.0.and(y.0); assert!(b.w <= 0 || b.h <= 0, "{w} {h}: {x:?} over {y:?}"); } } }
    // Hidden files, endings, the order and the dates.
    a.key(Key::Escape, none); assert_eq!(names(&a), ["alpha", "omega", ".quiet", "beta.txt", "gamma.tar.gz", "hidden.txt", "none"]); a.act(Act::Like(K::Hidden, 1), none); calm(&mut a); assert_eq!(names(&a).len(), 6); a.act(Act::Like(K::Ends, 1), none); assert_eq!(names(&a), ["alpha", "omega", ".quiet", "beta", "gamma.tar", "none"]); shot(&mut a, &out, "93 without endings"); a.act(Act::Like(K::First, 1), none); calm(&mut a); assert_eq!(names(&a), [".quiet", "alpha", "beta", "gamma.tar", "none", "omega"]); a.act(Act::Like(K::Dates, 1), none); assert_eq!(crate::list::day(a.now, a.now).len(), 16); a.act(Act::AsItCame(like::Part::Folders), none); calm(&mut a); assert_eq!(names(&a).len(), 7);
    // A name being typed is whole, even when its ending isn't shown.
    a.act(Act::Like(K::Ends, 1), none); let i = row(&a, "beta.txt"); a.act(Act::Row(i), none); a.act(Act::Rename, none); assert_eq!(a.naming.as_ref().unwrap().text.iter().collect::<String>(), "beta.txt"); a.key(Key::Escape, none); a.act(Act::Like(K::Ends, 0), none);
    // One click opens, on the name. Beside it, or with Ctrl, it chooses. Pulling the name doesn't open it.
    a.act(Act::Like(K::Open, 1), none); a.sel.clear(); a.draw(1180, 760); let i = row(&a, "alpha"); let r = a.hits.iter().find(|h| h.1 == Act::Row(i)).unwrap().0; let p = (r.x + 45, r.y + 12); a.press(p.0, p.1, Mods { ctrl: true, ..none }, false); a.release(); assert!(a.sel.len() == 1 && a.path == d.to_str().unwrap()); a.press(r.right() - 20, p.1, none, false); a.release(); calm(&mut a); assert!(a.path == d.to_str().unwrap()); a.press(p.0, p.1, none, false); a.moved(p.0 + 30, p.1); a.pull_out.take(); a.release(); a.pulled(); calm(&mut a); assert!(a.path == d.to_str().unwrap()); a.draw(1180, 760); a.press(p.0, p.1, none, false); a.moved(p.0, p.1); a.release(); calm(&mut a); assert!(a.path.ends_with("alpha")); a.act(Act::Up, none); calm(&mut a); a.act(Act::Like(K::Open, 0), none); a.draw(1180, 760); a.press(p.0, p.1, none, false); a.release(); calm(&mut a); assert!(!a.path.ends_with("alpha"));
    // Pictures as the rule, and what was chosen for one folder.
    a.act(Act::Like(K::View, 1), none); assert!(a.view == View::Large); a.act(Act::View(View::Details), none); a.go(d.join("alpha").to_str().unwrap()); calm(&mut a); assert!(a.view == View::Large); a.act(Act::Up, none); calm(&mut a); assert!(a.view == View::Details); a.act(Act::Like(K::View, 0), none); assert!(a.view == View::Details); a.go(d.join("alpha").to_str().unwrap()); calm(&mut a); assert!(a.view == View::Details); a.act(Act::Up, none); calm(&mut a);
    // A folder goes into the bin at once. For good it still asks.
    a.act(Act::Like(K::Ask, 1), none); let i = row(&a, "omega"); a.act(Act::Row(i), none); a.key(Key::Delete, Mods { shift: true, ..none }); assert!(a.question.is_some()); a.key(Key::Escape, none); a.key(Key::Delete, none); assert!(a.question.is_none()); calm(&mut a); assert!(!d.join("omega").exists());
    // From other programs, and at the next start.
    a.act(Act::Like(K::From, 1), none); let n = a.tabs.len(); a.sent(d.join("alpha").to_str().unwrap()); calm(&mut a); assert!(a.tabs.len() == n && a.path.ends_with("alpha")); a.act(Act::Like(K::From, 0), none); a.sent(d.to_str().unwrap()); calm(&mut a); assert_eq!(a.tabs.len(), n + 1); a.keep_open(); assert!(!home().join("open folders.txt").exists()); a.act(Act::Like(K::Start, 1), none); a.keep_open(); let v = a.open_now(); assert_eq!(v.lines().count(), n + 1, "{v}");
    let mut b = App::new(Arc::new(|| {}), 1.0); assert!(b.last_time()); calm(&mut b); assert!(b.tabs.len() == n + 1 && b.path == d.to_str().unwrap(), "{} {}", b.tabs.len(), b.path); fs::write(home().join("open folders.txt"), ">C:\\nowhere at all\n \\\\server\\far\n").unwrap(); assert!(!b.last_time()); a.act(Act::Like(K::Start, 0), none); a.keep_open(); assert!(!home().join("open folders.txt").exists());
    // Larger: the window is told, and everything is still reachable.
    a.dressed = false; a.act(Act::Like(K::Size, 3), none); assert!(a.dressed && like::scale() == 1.3); a.cv.set_scale(1.3); part(&mut a, like::Part::Look); shot(&mut a, &out, "94 larger"); a.draw(832, 546); a.wheel(99); let mut seen = false; for _ in 0..60 { a.draw(832, 546); seen |= a.hits.iter().any(|h| h.1 == Act::Like(K::Size, 1) && h.0.h > 30); a.wheel(-1); } assert!(seen); b.work.end(); b.pics.end(); a.work.end(); a.pics.end();
}
/// The bin says what is in it. What is over stands in the history, and only that can be cleared.
#[test]
fn the_bin_and_its_history() {
    let (_g, d) = ground("Bins"); let out = d.parent().unwrap().parent().unwrap().join("shots"); fs::create_dir_all(&out).unwrap(); let none = Mods::default(); for n in ["one.txt", "two.txt", "three.txt", "four.txt"] { fs::write(d.join(n), "made up").unwrap(); } let mut a = App::new(Arc::new(|| {}), 1.0); a.go(d.to_str().unwrap()); calm(&mut a);
    a.act(Act::Bin, none); shot(&mut a, &out, "95 an empty bin"); assert!(a.binned().is_empty()); a.key(Key::Delete, none); a.key(Key::Down, none); assert!(a.question.is_none()); a.key(Key::Escape, none);
    for n in ["one.txt", "two.txt", "three.txt", "four.txt"] { let i = row(&a, n); a.act(Act::Row(i), none); a.key(Key::Delete, none); calm(&mut a); } a.act(Act::Bin, none); assert_eq!(a.binned().len(), 4); let item = |a: &App, i: usize| a.batches[i].items[0].name.clone(); let e = a.entry; assert_eq!(item(&a, e), "four.txt");
    // One goes back, one goes for good: both leave the list and stand in the history.
    a.key(Key::Down, none); click(&mut a, Act::PutBack, none, false); calm(&mut a); assert!(d.join("three.txt").exists()); assert_eq!(a.binned().len(), 3); let e = a.entry; assert!(a.binned().contains(&e) && item(&a, e) == "two.txt", "{}", item(&a, e)); click(&mut a, Act::ForGood, none, false); click(&mut a, Act::Yes, none, false); calm(&mut a); /* On a full PC freeing may begin late. */ for _ in 0..20 { if a.batches.iter().any(|b| b.state == crate::bin::State::Going) { calm(&mut a); } } assert_eq!(a.binned().len(), 2); shot(&mut a, &out, "96 in the bin");
    click(&mut a, Act::Past(true), none, false); assert_eq!(a.binned().len(), 2); let e = a.entry; assert!(a.binned().contains(&e)); shot(&mut a, &out, "97 history"); assert!(!a.hits.iter().any(|h| matches!(h.1, Act::ForGood | Act::PutBack | Act::EmptyAll))); a.key(Key::Delete, none); assert!(a.question.is_none());
    // Clearing touches nothing else: what is in the bin stays there and can still be put back.
    click(&mut a, Act::Forget, none, false); calm(&mut a); assert!(a.binned().is_empty()); assert_eq!(a.batches.len(), 2); shot(&mut a, &out, "98 history cleared"); a.key(Key::Left, none); assert!(!a.past); assert_eq!(a.binned().len(), 2); click(&mut a, Act::PutBack, none, false); calm(&mut a); assert!(d.join("four.txt").exists()); assert_eq!(fs::read_to_string(d.join("four.txt")).unwrap(), "made up"); a.key(Key::Escape, none); a.act(Act::Bin, none); assert!(!a.past); a.work.end(); a.pics.end();
}
/// Two workers send the list of the bin. The last one that arrives is the newest, or the page would go on showing what is long gone.
#[test]
fn the_newest_list_of_the_bin_arrives_last() {
    let (_g, d) = ground("Lists"); let none = Mods::default(); let mut a = App::new(Arc::new(|| {}), 1.0); a.go(d.to_str().unwrap()); calm(&mut a); let mut old = 0;
    for n in 0..8 { fs::write(d.join("one.txt"), "made up").unwrap(); a.again(); calm(&mut a); let i = row(&a, "one.txt"); a.act(Act::Row(i), none); a.key(Key::Delete, Mods { shift: true, ..none }); click(&mut a, Act::Yes, none, false); calm(&mut a); /* A busy PC may bring the last one a moment later. One that stays is wrong. */ let t = Instant::now(); loop { a.news(); let v = crate::bin::all(); assert_eq!(v.len(), n + 1); if a.batches.iter().map(|b| (&b.id, b.state)).eq(v.iter().map(|b| (&b.id, b.state))) { break; } if t.elapsed().as_secs() >= 2 { old += 1; break; } std::thread::sleep(Duration::from_millis(20)); } }
    assert_eq!(old, 0, "times an older list stayed"); a.work.end(); a.pics.end();
}
/// What is free on a drive and how large it is, in every language, never cut off. In a narrow left side it is said shorter.
#[test]
fn how_large_a_drive_is() {
    use crate::{app::side::Group, words::{self, Lang}}; let (_g, d) = ground("Large"); crate::theme::load(); let out = d.parent().unwrap().parent().unwrap().join("shots"); fs::create_dir_all(&out).unwrap(); let mut a = App::new(Arc::new(|| {}), 1.0); a.places = vec![("Desktop", d.to_str().unwrap().into())]; a.go(d.to_str().unwrap()); calm(&mut a);
    a.drives = [("C:\\", 420u64 << 30, 1862u64 << 30), ("D:\\", 5 << 30, 931 << 30), ("E:\\", 88_888 << 30, 98_888 << 30), ("F:\\", 999 << 30, 999 << 30), ("G:\\", 0, 0)].iter().map(|c| crate::work::Drive { at: c.0.into(), free: c.1, all: c.2 }).collect(); a.draw(1180, 760); click(&mut a, Act::Group(Group::Drives), Mods::default(), false);
    let mut said = |a: &mut App| -> Vec<String> { a.cv.told = Some(vec![]); a.cv.cut.clear(); a.draw(1180, 760); let edge = a.side_wide(a.cv.w); assert!(a.cv.cut.iter().all(|c| !c.0.contains('/') && !c.0.contains("GB")), "{} {:?}", a.wide.side, a.cv.cut); a.cv.told.take().unwrap().into_iter().filter(|t| t.0.x < edge && ["GB", "ГБ", "TB", "ТБ", " B", " Б"].iter().any(|u| t.1.contains(u))).map(|t| t.1).collect() };
    for l in Lang::ALL { words::set(l); a.wide.side = 196.0; let v = said(&mut a); assert_eq!(v.len(), 5, "{v:?}"); let full = |f: u64, z: u64| fill!("{a} free of {b}||a drive", a = crate::list::size(f << 30), b = crate::list::size(z << 30)); println!("{} {v:?}", l.tag()); assert_eq!(v[..4], [full(420, 1862), full(5, 931), full(88_888, 98_888), full(999, 999)]); assert_eq!(v[4], fill!("{s} free", s = crate::list::size(0))); shot(&mut a, &out, &format!("drives {}", l.tag()));
        a.wide.side = 150.0; assert_eq!(said(&mut a), v, "a screen reader hears all of it"); shot(&mut a, &out, &format!("narrow {}", l.tag())); }
    words::set(Lang::En); a.wide.side = 440.0; assert_eq!(said(&mut a)[0], "420 GB free of 1.81 TB");
    // One among the places has a single line for its letter and this.
    a.wide.side = 196.0; a.draw(1180, 760); let at = |a: &App, x: Act| a.hits.iter().find(|h| h.1 == x).unwrap().0; let to = at(&a, Act::Go(d.to_str().unwrap().into())); let r = at(&a, Act::Go("C:\\".into())); a.press(r.x + 20, r.y + 10, Mods::default(), false); a.moved(to.x + 30, to.y + 4); a.release(); let v = said(&mut a); println!("   place {v:?}"); assert_eq!(v[0], "420 GB free of 1.81 TB"); shot(&mut a, &out, "drives place");
}

/// The left side: any order, folded, taken off and brought back, and it stays that way.
#[test]
fn the_left_side() {
    use crate::app::side::{Group, One, Tool}; let (_g, d) = ground("Left"); let out = d.parent().unwrap().parent().unwrap().join("shots"); fs::create_dir_all(&out).unwrap(); let none = Mods::default(); let ctrl = Mods { ctrl: true, ..none };
    let p = |n: &str| d.join(n).to_str().unwrap().to_string(); for n in ["Desk", "Load", "Paper", "Tunes", "Boats", "Nets"] { fs::create_dir_all(d.join(n)).unwrap(); } fs::write(d.join("Boats").join("log.txt"), "made up").unwrap(); let places = || vec![("Desktop", p("Desk")), ("Downloads", p("Load")), ("Documents", p("Paper")), ("Music", p("Tunes"))];
    let new = || { crate::app::side::written(); let mut a = App::new(Arc::new(|| {}), 1.0); a.places = places(); a.go(d.to_str().unwrap()); calm(&mut a); a.drives = ["C:\\", "D:\\", "E:\\"].iter().map(|c| crate::work::Drive { at: c.to_string(), free: 5 << 30, all: 9 << 30 }).collect(); if !a.side_open(Group::Buttons) { a.act(Act::Group(Group::Buttons), Mods::default()); } a.draw(1180, 760); a };
    let left = |a: &mut App| -> Vec<Act> { a.draw(1180, 760); a.hits.iter().filter(|h| h.0.x < 60 && h.0.y > 60 && h.0.w > 100).map(|h| h.1.clone()).collect() }; let at = |a: &App, x: &Act| a.hits.iter().find(|h| h.1 == *x).unwrap_or_else(|| panic!("no {x:?}")).0; let go = |n: &str| Act::Go(p(n));
    let mut a = new(); let v = left(&mut a); assert_eq!(v, [Act::Group(Group::Places), go("Desk"), go("Load"), go("Paper"), Act::Group(Group::Often), Act::Group(Group::Drives), Act::Find(None), Act::Bin, Act::Space(d.to_str().unwrap().into()), Act::Problems, Act::Settings]); shot(&mut a, &out, "a0 as it came");
    // Taken along: before the middle of another one, and what is clicked stays a click.
    let drag = |a: &mut App, x: Act, to: (i32, i32), pic: Option<&str>| { a.draw(1180, 760); let r = at(a, &x); a.press(r.x + 20, r.y + 10, none, false); assert!(!a.lifting()); a.moved(r.x + 22, r.y + 11); assert!(!a.lifting()); a.moved(to.0, to.1); assert!(a.lifting()); if let Some(n) = pic { shot(a, &out, n); } a.release(); assert!(a.lift.is_none()); };
    let r = at(&a, &go("Desk")); drag(&mut a, go("Paper"), (r.x + 30, r.y + 4), Some("a1 taken along")); assert_eq!(left(&mut a)[1..4], [go("Paper"), go("Desk"), go("Load")]); let here = a.path.clone(); assert_eq!(here, d.to_str().unwrap());
    // Down to the buttons, a button up to the places, and a group above another.
    let r = at(&a, &Act::Bin); drag(&mut a, go("Load"), (r.x + 30, r.y + 4), None); let v = left(&mut a); assert_eq!(v[5..8], [Act::Find(None), go("Load"), Act::Bin]); let r = at(&a, &go("Paper")); drag(&mut a, Act::Problems, (r.x + 30, r.y + 4), None); assert_eq!(left(&mut a)[1..4], [Act::Problems, go("Paper"), go("Desk")]);
    let r = at(&a, &Act::Group(Group::Places)); drag(&mut a, Act::Group(Group::Drives), (r.x + 30, r.y + 4), Some("a2 a group")); assert_eq!(left(&mut a)[0], Act::Group(Group::Drives));
    // Esc, far away and letting go where it was change nothing.
    let v = left(&mut a); let r = at(&a, &go("Desk")); drag(&mut a, go("Desk"), (r.x + 40, r.y + 14), None); drag(&mut a, go("Desk"), (700, 300), None); assert_eq!(left(&mut a), v); a.press(r.x + 20, r.y + 10, none, false); a.moved(r.x + 20, r.y + 200); assert!(a.lifting()); a.key(Key::Escape, none); assert!(a.lift.is_none()); a.release(); assert_eq!(left(&mut a), v);
    // Folded and opened by its heading. The drives among themselves, and one with a place of its own isn't there twice.
    click(&mut a, Act::Group(Group::Drives), none, false); let drive = |c: &str| Act::Go(format!("{c}:\\")); assert_eq!(left(&mut a)[..4], [Act::Group(Group::Drives), drive("C"), drive("D"), drive("E")]); let r = at(&a, &drive("C")); drag(&mut a, drive("E"), (r.x + 30, r.y + 4), None); assert_eq!(left(&mut a)[1..4], [drive("E"), drive("C"), drive("D")]); shot(&mut a, &out, "a3 drives first");
    let r = at(&a, &go("Paper")); drag(&mut a, drive("D"), (r.x + 30, r.y + 4), None); let v = left(&mut a); assert_eq!(v.iter().filter(|x| **x == drive("D")).count(), 1); assert_eq!(v[1..3], [drive("E"), drive("C")]); assert!(v.iter().position(|x| *x == drive("D")) < v.iter().position(|x| *x == go("Paper")));
    // Taken off with the right mouse button, and back from the empty space. A folder out of the list gets a place.
    let menu = |a: &mut App, x: i32, y: i32| { a.draw(1180, 760); a.context(x, y); a.draw(1180, 760); }; let line = |a: &App, w: &str| { let m = a.menu.as_ref().unwrap(); m.items().iter().find(|l| l.words == w).unwrap_or_else(|| panic!("no line {w}: {:?}", m.items().iter().map(|l| &l.words).collect::<Vec<_>>())).act.clone() };
    let r = at(&a, &go("Desk")); menu(&mut a, r.x + 9, r.y + 9); shot(&mut a, &out, "a4 menu of one"); let x = line(&a, "Take it off the left side"); a.act(x, none); assert!(!left(&mut a).contains(&go("Desk"))); let r = at(&a, &Act::Group(Group::Often)); menu(&mut a, r.x + 9, r.y + 9); shot(&mut a, &out, "a5 what stands there"); let m = a.menu.as_ref().unwrap(); assert!(m.items().iter().any(|l| l.words == "Desktop" && !l.on) && m.items().iter().any(|l| l.words == "Music" && !l.on) && m.items().iter().any(|l| l.words == "Problems" && l.on)); let x = line(&a, "Desktop"); a.act(x, none); assert!(left(&mut a).contains(&go("Desk")));
    a.keep_place(&p("Tunes")); assert!(left(&mut a).contains(&go("Tunes"))); a.stand(One::Known("Music".into())); a.keep_place(&p("Boats")); a.stand(One::Path(p("Boats"))); assert!(!left(&mut a).contains(&go("Boats")) && a.stands(false).iter().any(|s| s.1 == One::Path(p("Boats")) && !s.2)); a.stand(One::Path(p("Boats"))); assert!(left(&mut a).contains(&go("Boats"))); a.stand(One::Path(p("Boats")));
    let i = row(&a, "Boats"); a.act(Act::Row(i), none); let r = a.hits.iter().find(|h| h.1 == Act::Row(i)).unwrap().0; menu(&mut a, r.x + 60, r.y + 9); let x = line(&a, "Keep it on the left side"); a.act(x, none); assert!(left(&mut a).contains(&go("Boats")));
    let r = at(&a, &Act::Group(Group::Places)); let v = vec![p("Nets")]; assert_eq!(a.over(r.x + 20, r.y + 5, &v, 0, 7), 4); assert_eq!(a.aimed.as_ref().unwrap().words, "Keep “Nets” on the left side"); a.dropped(&v, 4); assert!(left(&mut a).contains(&go("Nets")) && d.join("Nets").exists()); assert_eq!(a.over(r.x + 20, r.y + 5, &vec![p("Boats/log.txt")], 0, 7), 0); a.pulled(); calm(&mut a);
    // Settings can't be lost.
    a.stand(One::Tool(Tool::Settings)); let r = at(&a, &Act::Settings); menu(&mut a, r.x + 9, r.y + 9); assert!(!a.menu.as_ref().unwrap().items().iter().any(|l| l.words == "Take it off the left side")); a.menu = None;
    // Without a mouse.
    let v = left(&mut a); a.ring = Some(go("Desk")); let i = v.iter().position(|x| *x == go("Desk")).unwrap(); a.key(Key::Up, ctrl); let w = left(&mut a); assert_eq!(w.iter().position(|x| *x == go("Desk")), Some(i - 1)); a.key(Key::Down, ctrl); assert_eq!(left(&mut a), v); a.ring = None;
    // It stays so for the next start.
    let r = at(&a, &go("Boats")); click(&mut a, go("Boats"), none, false); calm(&mut a); assert_eq!(a.path, p("Boats")); assert!(r.w > 0); a.work.end(); a.pics.end(); let mut b = new(); b.go(d.to_str().unwrap()); calm(&mut b); assert_eq!(left(&mut b), v);
    // The page about it, and everything as it came: only the folders somebody picked stay.
    b.act(Act::SideSettings, none); shot(&mut b, &out, "a6 the page"); assert!(!b.side_as_it_came()); b.act(Act::AsItCame(crate::like::Part::Side), none); assert!(b.side_as_it_came()); b.act(Act::Group(Group::Buttons), none); b.key(Key::Escape, none); assert_eq!(left(&mut b)[..8], [Act::Group(Group::Places), go("Desk"), go("Load"), go("Paper"), drive("D"), go("Boats"), go("Nets"), Act::Group(Group::Often)]);
    // A low window: the upper part rolls, the buttons below stay, and the keyboard reaches all of it.
    b.act(Act::Group(Group::Drives), none); b.draw(640, 420); b.mouse = (60, 150); b.wheel(-9); b.draw(640, 420); b.cv.png(&out.join("a7 low.png")); assert!(b.hits.iter().any(|h| h.1 == drive("E") && h.0.h > 10) && b.hits.iter().any(|h| h.1 == Act::Settings && h.0.h > 10)); b.wheel(9); let mut seen = 0; for _ in 0..80 { b.key(Key::Tab, none); let Some(r) = b.ring.clone() else { break }; b.draw(640, 420); if matches!(r, Act::Go(_)) && b.hits.iter().any(|h| h.1 == r && h.0.h > 14) { seen += 1; } } assert!(seen >= 8, "{seen}"); b.work.end(); b.pics.end();
}
/// The buttons at the bottom fold into a row of icons, or into Settings alone, with the arrow always in the same place.
#[test]
fn the_buttons_fold() {
    use crate::{app::side::{Group, One, Tool}, like::K, words::{self, Lang}}; let (_g, d) = ground("Feet"); crate::theme::load(); let out = d.parent().unwrap().parent().unwrap().join("shots"); fs::create_dir_all(&out).unwrap(); let none = Mods::default(); let p = |n: &str| d.join(n).to_str().unwrap().to_string(); for n in ["Desk", "Load", "Paper", "Nets"] { fs::create_dir_all(d.join(n)).unwrap(); } fs::write(d.join("one.txt"), "made up").unwrap();
    let new = || { crate::app::side::written(); let mut a = App::new(Arc::new(|| {}), 1.0); a.places = vec![("Desktop", p("Desk")), ("Downloads", p("Load")), ("Documents", p("Paper"))]; a.go(d.to_str().unwrap()); calm(&mut a); a.drives = ["C:\\", "D:\\", "E:\\", "F:\\"].iter().map(|c| crate::work::Drive { at: c.to_string(), free: 500 << 30, all: 900 << 30 }).collect(); a.draw(1180, 760); if !a.side_open(Group::Drives) { a.act(Act::Group(Group::Drives), none); } a.draw(1180, 760); a };
    let knob = Act::Group(Group::Buttons); let at = |a: &App, x: &Act| a.hits.iter().find(|h| h.1 == *x).unwrap_or_else(|| panic!("no {x:?}")).0; let tools = [Act::Find(None), Act::Bin, Act::Space(d.to_str().unwrap().into()), Act::Problems, Act::Settings]; let seen = |a: &mut App| { a.draw(1180, 760); tools.iter().filter(|t| a.hits.iter().any(|h| h.1 == **t)).count() };
    let mut a = new(); assert!(!a.side_open(Group::Buttons), "as it comes they are folded"); a.act(knob.clone(), none); assert_eq!(seen(&mut a), 5); shot(&mut a, &out, "f0 open"); let k = at(&a, &knob); let s = at(&a, &Act::Settings); assert_eq!((k.y, k.x), (s.y, s.right())); let drives = |a: &App| a.hits.iter().filter(|h| matches!(&h.1, Act::Go(p) if p.len() == 3) && h.0.h > 40).count(); a.draw(1180, 520); let few = drives(&a);
    // Folded: one row, each of them a click away, and the arrow where it was.
    a.draw(1180, 760); click(&mut a, knob.clone(), none, false); assert_eq!(seen(&mut a), 5); assert_eq!(at(&a, &knob), k); let v: Vec<crate::gfx::R> = tools.iter().map(|t| at(&a, t)).collect(); assert!(v.iter().all(|r| r.y == k.y && r.h == k.h) && v.windows(2).all(|w| w[0].right() == w[1].x) && v[4].right() <= k.x); shot(&mut a, &out, "f1 a row"); a.draw(1180, 520); assert!(drives(&a) > few, "more room for the drives"); a.cv.png(&out.join("f1 a row low.png"));
    let names = |a: &mut App| -> Vec<String> { a.draw(1180, 760); let t = a.describe(); t.nodes.iter().map(|n| n.name.clone()).collect() }; for hot in [None, Some(Act::Bin), Some(knob.clone())] { a.hot = hot; let v = names(&mut a); for n in ["Search", "Bin", "Space", "Problems", "Settings", "Buttons"] { assert_eq!(v.iter().filter(|x| *x == n).count(), 1, "{n} {v:?}"); } } a.hot = Some(Act::Space(d.to_str().unwrap().into())); shot(&mut a, &out, "f2 its name"); a.hot = None;
    click(&mut a, Act::Bin, none, false); assert!(a.page == Page::Bin); shot(&mut a, &out, "f3 in the bin"); a.page = Page::Folder;
    // Narrow, large, and in a long language nothing lies over anything else.
    for l in [Lang::En, Lang::Ru, Lang::Long] { words::set(l); for (wide, scale) in [(150.0, 1.0), (196.0, 1.5), (440.0, 1.0)] { a.wide.side = wide; a.cv.set_scale(scale); for h in [420, 760] { let (w, h) = ((900.0 * scale) as i32, (h as f32 * scale) as i32); a.hot = Some(Act::Problems); a.draw(w, h); let v: Vec<crate::gfx::R> = tools.iter().chain([&knob]).map(|t| at(&a, t)).collect(); for (i, x) in v.iter().enumerate() { assert!(x.w > 14 && x.h > 14); for y in &v[i + 1..] { let b = x.and(*y); assert!(b.w <= 0 || b.h <= 0, "{x:?} {y:?}"); } } a.cv.png(&out.join(format!("f4 {} {wide} {h}.png", l.tag()))); } } } words::set(Lang::En); a.cv.set_scale(1.0); a.wide.side = 196.0; a.hot = None;
    // One that is taken along finds all of them open, and a place that is brought there too. After that they are folded again.
    a.draw(1180, 760); let r = at(&a, &Act::Problems); a.press(r.x + 9, r.y + 9, none, false); a.moved(r.x + 9, r.y - 12); a.draw(1180, 760); let b = at(&a, &Act::Bin); let s = at(&a, &Act::Find(None)); assert!(s.y < b.y && b.w > 100); a.moved(s.x + 20, s.y + 3); shot(&mut a, &out, "f5 taken along"); a.release(); assert_eq!(seen(&mut a), 5); assert!(at(&a, &Act::Problems).x < at(&a, &Act::Find(None)).x && at(&a, &Act::Bin).y == k.y);
    // Let go right after the first move, before anything else was drawn.
    let r = at(&a, &Act::Settings); a.press(r.x + 9, r.y + 9, none, false); a.moved(r.x + 9, r.y + 20); a.draw(1180, 760); a.release(); a.draw(1180, 760); let l = at(&a, &Act::Settings); assert!(tools[..4].iter().all(|t| at(&a, t).x < l.x));
    let r = at(&a, &Act::Go(p("Load"))); a.press(r.x + 20, r.y + 9, none, false); a.moved(r.x + 20, r.y + 40); a.draw(1180, 760); assert!(at(&a, &Act::Bin).w < 60); a.moved(r.x + 20, k.y + 9); a.draw(1180, 760); let b = at(&a, &Act::Bin); assert!(b.w > 100); a.moved(b.x + 20, b.y + 3); a.draw(1180, 760); a.release(); a.draw(1180, 760); assert_eq!(at(&a, &Act::Go(p("Load"))).y, k.y); a.stand(One::Known("Downloads".into())); a.stand(One::Known("Downloads".into()));
    // A file goes straight into the bin from there. With Settings alone the arrow opens for it.
    let f = vec![p("one.txt")]; a.own = true; a.draw(1180, 760); let b = at(&a, &Act::Bin); assert_eq!(a.over(b.x + 5, b.y + 5, &f, 0, 7), 2); a.pulled(); calm(&mut a); a.act(Act::Like(K::Feet, 1), none); assert_eq!(seen(&mut a), 1); assert_eq!(at(&a, &knob), k); shot(&mut a, &out, "f6 settings alone"); a.own = true; a.over(k.x + 5, k.y + 5, &f, 0, 7); std::thread::sleep(Duration::from_millis(500)); a.over(k.x + 5, k.y + 5, &f, 0, 7); assert_eq!(seen(&mut a), 5); let b = at(&a, &Act::Bin); assert_eq!(a.over(b.x + 5, b.y + 5, &f, 0, 7), 2); a.pulled(); calm(&mut a); assert_eq!(seen(&mut a), 1); assert!(d.join("one.txt").exists());
    // The keyboard reaches the arrow and opens them.
    a.ring = None; let mut n = 0; while a.ring != Some(knob.clone()) { a.key(Key::Tab, none); a.draw(1180, 760); n += 1; assert!(n < 80); } a.key(Key::Enter, none); a.ring = None; assert_eq!(seen(&mut a), 5); a.act(knob.clone(), none);
    // A low window, where the buttons roll along with the rest when they are open.
    a.act(knob.clone(), none); a.draw(640, 300); a.mouse = (60, 120); a.wheel(-40); a.draw(640, 300); a.cv.png(&out.join("f7 very low.png")); let r = at(&a, &knob); assert!(r.h > 10); a.press(r.x + 5, r.y + 5, none, false); a.release(); a.draw(640, 300); assert!(at(&a, &Act::Settings).h > 14 && !a.side_open(Group::Buttons)); a.mouse = (700, 200);
    // It stays so for the next start, a group taken along changes nothing there, and everything can be as it came.
    a.act(Act::Like(K::Feet, 0), none); a.work.end(); a.pics.end(); let mut b = new(); assert!(!b.side_open(Group::Buttons)); let r = at(&b, &Act::Group(Group::Places)); let last = at(&b, &Act::Bin); b.press(r.x + 20, r.y + 9, none, false); b.moved(r.x + 20, last.y - 3); b.draw(1180, 760); assert!(at(&b, &Act::Bin).w < 60); b.release(); b.draw(1180, 760); assert_eq!(at(&b, &knob), k); b.act(Act::SideSettings, none); assert!(!b.side_as_it_came()); shot(&mut b, &out, "f8 the page"); b.act(Act::AsItCame(crate::like::Part::Side), none); assert!(b.side_as_it_came() && !b.side_open(Group::Buttons));
    // Only one left there: nothing to fold.
    b.page = Page::Folder; for t in [Tool::Search, Tool::Bin, Tool::Space, Tool::Problems] { b.stand(One::Tool(t)); } b.draw(1180, 760); assert!(!b.hits.iter().any(|h| h.1 == knob)); b.act(Act::AsItCame(crate::like::Part::Side), none); b.work.end(); b.pics.end();
}
/// What is used often shows up by itself, and only that.
#[test]
fn what_is_used_often() {
    use crate::{app::side::Group, like::{self, K}}; let (_g, d) = ground("Often"); let out = d.parent().unwrap().parent().unwrap().join("shots"); fs::create_dir_all(&out).unwrap(); let none = Mods::default(); let p = |n: &str| d.join(n.replace('/', "\\")).to_str().unwrap().to_string(); for n in ["Reef", "Tide", "Other/Reef", "Once"] { fs::create_dir_all(d.join(n)).unwrap(); }
    let mut a = App::new(Arc::new(|| {}), 1.0); a.places = vec![]; let visit = |a: &mut App, n: &str, long: bool| { a.go(&p(n)); calm(a); a.draw(1180, 760); if long { a.stayed_long(); } }; let often = |a: &mut App| -> Vec<Act> { a.draw(1180, 760); let i = a.hits.iter().position(|h| h.1 == Act::Group(Group::Often)); i.map_or(vec![], |i| a.hits[i + 1..].iter().map(|h| h.1.clone()).take_while(|a| matches!(a, Act::Go(_) | Act::Run(_))).collect()) }; let go = |n: &str| Act::Go(p(n));
    shot(&mut a, &out, "b0 nothing yet"); visit(&mut a, "Reef", true); visit(&mut a, "Once", true); visit(&mut a, "Tide", false); visit(&mut a, "Other", false); assert!(often(&mut a).is_empty()); visit(&mut a, "Reef", true); visit(&mut a, "Tide", false); visit(&mut a, "Tide", false); assert_eq!(often(&mut a), [go("Reef")]);
    // One that comes later stands behind it, even when it is used more. Two with the same name say where they are.
    for _ in 0..3 { visit(&mut a, "Other/Reef", true); visit(&mut a, "Once", false); } assert_eq!(often(&mut a), [go("Reef"), go("Other/Reef")]); shot(&mut a, &out, "b1 often"); assert!(a.cv.told.as_ref().unwrap().iter().any(|t| t.1 == "Reef · Other"), "{:?}", a.cv.told.as_ref().unwrap().iter().map(|t| &t.1).collect::<Vec<_>>());
    // Kept for the next start. One with a place of its own isn't there twice, and one can be left out for good.
    a.leaves(); crate::app::side::written(); let mut b = App::new(Arc::new(|| {}), 1.0); b.places = vec![]; b.go(d.to_str().unwrap()); calm(&mut b); assert_eq!(often(&mut b).len(), 2); b.act(Act::Keep(p("Reef")), none); assert_eq!(often(&mut b), [go("Other/Reef")]); b.act(Act::Aside(p("Other/Reef")), none); assert!(often(&mut b).is_empty());
    // One that is gone is forgotten. Off, nothing is counted.
    for _ in 0..2 { visit(&mut b, "Tide", true); visit(&mut b, "Once", false); } assert_eq!(often(&mut b), [go("Tide")]); fs::remove_dir(d.join("Tide")).unwrap(); b.act(go("Tide"), none); calm(&mut b); assert!(often(&mut b).is_empty()); b.act(Act::Like(K::Often, 7), none); b.draw(1180, 760); assert!(!b.hits.iter().any(|h| h.1 == Act::Group(Group::Often))); for _ in 0..3 { visit(&mut b, "Other", true); visit(&mut b, "Once", true); } b.act(Act::Like(K::Often, 0), none); let v = often(&mut b); assert!(!v.contains(&go("Other")), "{v:?}");
    b.act(Act::ForgetOften, none); crate::app::side::written(); assert!(fs::read_to_string(home().join("often.txt")).unwrap().is_empty()); assert!(!b.has_habits()); assert_eq!(like::get(K::Often), 0); a.work.end(); a.pics.end(); b.work.end(); b.pics.end();
}
/// The top of the window: its three buttons, and where it can be taken along.
#[test]
fn the_title_bar() {
    let (_g, d) = ground("Bar"); fs::write(d.join("one.txt"), "made up").unwrap(); let mut a = App::new(Arc::new(|| {}), 1.0); a.go(d.to_str().unwrap()); calm(&mut a); a.draw(1180, 760); assert!(a.on_bar(700, 12) && !a.on_bar(60, 16) && !a.on_bar(700, 60) && !a.on_bar(1170, 12)); a.press(1170, 12, Mods::default(), false); assert_eq!(a.win.take(), Some(2)); a.press(1080 - 25, 12, Mods::default(), false); assert_eq!(a.win.take(), Some(0));
    // They work while a question is open, and a menu that lies on the bar keeps its own clicks.
    a.act(Act::Row(0), Mods::default()); a.act(Act::Props, Mods::default()); a.draw(1180, 760); a.press(1110, 12, Mods::default(), false); assert!(a.win.take() == Some(1) && a.props.is_some()); a.key(Key::Escape, Mods::default()); a.draw(1180, 200); a.context(1150, 150); a.draw(1180, 200); assert!(a.menu.as_ref().unwrap().covers(a.trio[2])); assert!(!a.on_bar(1140, 12)); a.press(1150, 20, Mods::default(), false); assert!(a.win.is_none()); a.work.end(); a.pics.end();
}
/// The background seen through: a menu lets the page through, and nothing drawn on the page forgets that it is see-through.
#[test]
fn soft_glass() {
    let (_g, d) = ground("Glass"); let out = d.parent().unwrap().parent().unwrap().join("shots"); fs::create_dir_all(&out).unwrap(); fs::create_dir_all(home()).unwrap(); for i in 0..30 { fs::write(d.join(format!("lamp {i}.txt")), "made up").unwrap(); } let mut a = App::new(Arc::new(|| {}), 1.0); a.go(d.to_str().unwrap()); calm(&mut a); a.draw(1180, 760); assert!(a.cv.pixels().iter().all(|p| p >> 24 == 0), "solid without Windows' leave"); let none = Mods::default(); let t = Instant::now(); for _ in 0..10 { a.draw(1180, 760); } let solid = t.elapsed() / 10;
    crate::theme::may(true); assert!(crate::theme::glass());
    for v in [1u8, 2] { a.act(Act::Like(K::Glass, v), none); for i in [0, 3, 4, 7] { a.act(Act::Theme(i), none); a.act(Act::Row(3), none); a.context(500, 300); a.draw(1180, 760); let w = a.cv.w; let p = a.cv.pixels(); let g = crate::theme::ground() >> 24; let s = crate::theme::sheet() >> 24; assert!(g > 0 && s > 0); assert_eq!(p[(90 * w + 1000) as usize] >> 24, g); assert_eq!(p[(740 * w - 60) as usize - 300] >> 24, g); assert!(p.iter().all(|p| { let t = p >> 24; let most = 255 - t; /* Words cover each colour by a share of its own, and what is seen through is their middle. */ t <= g && [0, 8, 16].iter().all(|s| p >> s & 255 <= most + g / 2 + 1) }), "a colour brighter than its share");
        // Over white and over black, as Windows would put it together.
        let copy = p.to_vec(); for (n, back) in [("white", 0x929292u32), ("black", 0x363636)] { if !crate::theme::now().dark { continue; } let q = a.cv.pixels(); for (o, c) in q.iter_mut().zip(&copy) { let t = c >> 24; let f = |s: u32| ((c >> s & 255) + (back >> s & 255) * t / 255).min(255) << s; *o = f(0) | f(8) | f(16); } a.cv.png(&out.join(format!("99 glass {v} {} over {n}.png", crate::theme::now().name))); } a.menu = None; } }
    let t = Instant::now(); for _ in 0..10 { a.draw(1180, 760); a.cv.for_windows(); } let glass = t.elapsed() / 10; a.context(500, 300); let t = Instant::now(); for _ in 0..10 { a.draw(1180, 760); } println!("solid {solid:.1?}, glass {glass:.1?}, with a menu {:.1?}", t.elapsed() / 10); a.act(Act::Like(K::Glass, 0), none); a.menu = None; a.draw(1180, 760); assert!(a.cv.pixels().iter().all(|p| p >> 24 == 0)); a.work.end(); a.pics.end();
}

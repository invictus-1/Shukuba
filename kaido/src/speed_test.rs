//! How long every action takes, without a window. Only prints numbers; run by hand on a finished build:
//!     cargo test --release --features place -- --ignored how_snappy --nocapture
//! KAIDO_MANY: how many files the largest folder has. KAIDO_STAY: a folder in which the files stay for the next run.
use crate::{app::*, list::By, theme};
use std::{fs, sync::Arc, time::{Duration, Instant}};

/// The middle one of several, in milliseconds.
fn mid(n: usize, mut f: impl FnMut(usize)) -> f64 { let mut v: Vec<f64> = (0..n).map(|i| { let t = Instant::now(); f(i); t.elapsed().as_secs_f64() * 1e3 }).collect(); v.sort_by(f64::total_cmp); v[n / 2] }
fn there(a: &mut App) { let t = Instant::now(); while a.waits.is_some() { a.news(); std::thread::yield_now(); assert!(t.elapsed().as_secs() < 30); } }
fn quiet(a: &mut App) { let t = Instant::now(); let mut still = Instant::now(); while still.elapsed() < Duration::from_millis(300) && t.elapsed().as_secs() < 8 { if a.news() || a.pics.busy() || a.logos.busy() || a.work.busy() { still = Instant::now(); } a.draw(1600, 1000); std::thread::sleep(Duration::from_millis(5)); } }

#[test]
#[ignore]
fn how_snappy() {
    let (_g, d) = crate::safe_test::ground("snappy"); let d = std::env::var("KAIDO_STAY").map_or(d, Into::into); let most: usize = std::env::var("KAIDO_MANY").ok().and_then(|n| n.parse().ok()).unwrap_or(100_000); let none = Mods::default();
    for n in [10, 5000, most] { let p = d.join(format!("with {n}")); if p.exists() { continue; } fs::create_dir_all(&p).unwrap(); let at = std::sync::atomic::AtomicUsize::new(0); let ends = ["png", "txt", "uasset", "json", "mp4", "rs", "zip", "wav"];
        std::thread::scope(|s| for _ in 0..8 { s.spawn(|| loop { let i = at.fetch_add(1, std::sync::atomic::Ordering::Relaxed); if i >= n { break; } if i % 50 == 3 { fs::create_dir(p.join(format!("part {i}"))).unwrap(); } else { fs::write(p.join(format!("{} item_{i}.{}", ["Harbour", "写真", "Lantern street", "moss"][i % 4], ends[i % 8])), &b"made up made up made up"[..i % 23]).unwrap(); } }); }); }
    let t = Instant::now(); let mut a = App::new(Arc::new(|| {}), 1.5); println!("app made                {:8.2} ms", t.elapsed().as_secs_f64() * 1e3); let (w, h) = (1770, 1140); let t = Instant::now(); a.draw(w, h); println!("first picture           {:8.2} ms", t.elapsed().as_secs_f64() * 1e3);
    for n in [10, 5000, most] {
        let p = d.join(format!("with {n}")); let p = p.to_str().unwrap().to_string(); let up = d.to_str().unwrap().to_string(); a.go(&up); there(&mut a);
        let read = mid(5, |_| { std::hint::black_box(crate::list::read(&p).unwrap()); }); let (mut opened, mut drawn) = (vec![], vec![]);
        for _ in 0..5 { let t = Instant::now(); a.go(&p); there(&mut a); opened.push(t.elapsed()); let t = Instant::now(); a.draw(w, h); drawn.push(t.elapsed()); a.go(&up); there(&mut a); } opened.sort(); drawn.sort(); a.go(&p); there(&mut a); quiet(&mut a);
        println!("--- {n} files\nread {read:.2} ms, open {:.2} ms and its first picture {:.2} ms", opened[2].as_secs_f64() * 1e3, drawn[2].as_secs_f64() * 1e3);
        println!("the same again (F5)     {:8.2} ms", mid(5, |_| { a.again(); there(&mut a); }));
        for v in View::ALL { a.act(Act::View(v), none); quiet(&mut a); a.draw(w, h); println!("picture {:15} {:8.2} ms, rolling {:.2} ms", format!("{v:?}"), mid(15, |_| a.draw(w, h)), mid(25, |i| { a.wheel(if i % 12 < 6 { -3 } else { 3 }); a.draw(w, h); })); if n == 5000 { a.cv.png(&d.join(format!("{v:?}.png"))); } } a.act(Act::View(View::Details), none);
        for b in [By::Size, By::Time, By::Kind, By::Name] { println!("sort by {:15} {:8.2} ms", format!("{b:?}"), mid(5, |_| a.sort(b))); }
        println!("typing, each letter     {:8.2} ms", mid(20, |i| if i % 5 == 4 { a.key(Key::Escape, none); } else { a.letter("item"[i % 5..].encode_utf16().next().unwrap()); })); a.key(Key::Escape, none); a.key(Key::Escape, none);
        println!("one down                {:8.2} ms", mid(20, |_| a.key(Key::Down, none))); println!("choose all              {:8.2} ms", mid(5, |_| a.key(Key::Letter('A'), Mods { ctrl: true, ..none }))); println!("picture, all chosen     {:8.2} ms", mid(10, |_| a.draw(w, h))); a.key(Key::Escape, none);
    }
    for i in 0..theme::ALL.len() { theme::try_on(i); a.draw(w, h); println!("theme {:17} {:8.2} ms", theme::ALL[i].name, mid(10, |_| a.draw(w, h))); } theme::try_on(0);
    let p = d.join("with 5000").to_str().unwrap().to_string(); a.go(&p); there(&mut a); for (s, x) in [("Settings", Act::Settings), ("Bin", Act::Bin), ("Problems", Act::Problems)] { a.act(x, none); a.draw(w, h); println!("page {s:18} {:8.2} ms", mid(10, |_| a.draw(w, h))); } a.page = Page::Folder;
    a.new_tab(&p, true); there(&mut a); println!("other tab, with picture {:8.2} ms", mid(10, |_| { a.key(Key::Tab, Mods { ctrl: true, ..none }); a.draw(w, h); })); there(&mut a); println!("two sides, on or off    {:8.2} ms", mid(6, |_| { a.key(Key::F9, none); a.draw(w, h); })); quiet(&mut a);
    let mut m = 0.0f64; for _ in 0..8 { let r = a.hits.iter().find(|h| matches!(h.1, Act::Row(_))).unwrap().0; let t = Instant::now(); a.context(r.x + 60, r.y + 5); a.draw(w, h); m = m.max(t.elapsed().as_secs_f64() * 1e3); a.key(Key::Escape, none); a.draw(w, h); } println!("right click, slowest    {m:8.2} ms");
    a.work.end(); a.pics.end();
}

/// An open folder that nobody touches: how often something wakes the window, and how often it is painted for that.
#[test]
#[ignore]
fn at_rest() {
    let (_g, d) = crate::safe_test::ground("rest"); for i in 0..3000 { fs::write(d.join(format!("wave {i}.{}", ["png", "txt", "json", "mp4"][i % 4])), "x").unwrap(); } use std::sync::atomic::{AtomicU32, Ordering::*};
    for wait in [0, 1500] { std::thread::sleep(Duration::from_millis(wait)); let n = Arc::new(AtomicU32::new(0)); let m = n.clone(); let mut a = App::new(Arc::new(move || { m.fetch_add(1, SeqCst); }), 1.5); a.heed.on = true; a.go(d.to_str().unwrap()); let t = Instant::now(); let (mut last, mut woke, mut drawn, mut read) = (0, 0, 0, 0); let mut second = 1;
        while t.elapsed() < Duration::from_secs(8) { std::thread::sleep(Duration::from_millis(5)); let k = n.load(SeqCst); if k != last { woke += 1; last = k; let was = a.waits.is_some(); if a.news() { drawn += 1; a.draw(1770, 1140); } read += (!was && a.waits.is_some()) as u32; } if a.alive() { drawn += 1; a.draw(1770, 1140); } if t.elapsed().as_secs() >= second { println!("second {second}: woken {woke}, painted {drawn}, read again {read}"); (woke, drawn, read) = (0, 0, 0); second += 1; } } }
}

/// What the look for a cloud costs before folders are deleted or moved.
#[test]
#[ignore]
fn cloud_look() {
    let (_g, d) = crate::safe_test::ground("clouds"); for i in 0..1000 { fs::create_dir(d.join(format!("{i}"))).unwrap(); } let n: Vec<String> = (0..1000).map(|i| format!("{i}")).collect(); let p: Vec<&str> = n.iter().map(|n| n.as_str()).collect(); let d = d.to_str().unwrap();
    println!("1000 folders, in a cloud or not {:8.2} ms", mid(5, |_| { std::hint::black_box(crate::safe::torn(d, &p, None)); }));
}

//! Pictures of the menu with made-up programs, and what clicks and keys do. No window, no Windows menu.
use crate::{recent::Recent, theme, words::{self, Lang}, apps::*, find::{Hit, How as Is, Reply}, launch::Power, menu::*, sign::*};
use std::{path::PathBuf, sync::Arc};

fn out() -> PathBuf { let d = std::env::var_os("NOREN_HOME").map(PathBuf::from).unwrap_or_else(std::env::temp_dir); std::fs::create_dir_all(&d).unwrap(); d }
fn face(i: usize, s: i32) -> Pic { let c = [0x3f7bd9, 0xc2553f, 0x5a5fc7, 0xd9822b, 0x4c8c5b, 0x8c4a9e, 0x23808c, 0xb8628a][i % 8]; let r = s as f32 / 2.0; Pic { w: s, h: s, px: (0..s * s).map(|p| { let (x, y) = ((p % s) as f32 + 0.5 - r, (p / s) as f32 + 0.5 - r); let q = (x.abs().max(y.abs()) / r).powi(6) + (x.abs().min(y.abs()) / r).powi(6); if q < 0.9 { 0xff000000 | crate::gfx::blend(0xffffff, c, ((r - y) / s as f32 * 60.0) as u32) } else { 0 } }).collect() } }
const NAMES: [&str; 30] = ["Browser", "Kaidō", "Harbor game", "Paint room", "Zakki", "Tasogare", "Shorui", "Dōga", "Modeller", "Hizou", "Hikyaku", "Saihai", "Radio", "Shimatsu", "Chess club", "Studio of Seven Lamps 2026", "MAP PAINTER DELUXE", "Mail desk", "Calculator", "Terminal", "Kanade", "Ongaku", "Garden planner", "Lantern", "地図", "Uninstall Harbor game", "Harbor map maker", "Notes", "Gazou", "7 Lakes"];
pub fn made(k: f32) -> Menu {
    let mut m = Menu::new(k); let s = m.cv.px(ICON);
    let mut v: Vec<App> = NAMES.iter().enumerate().map(|(i, n)| App { key: format!("k{i}"), name: (*n).into(), plain: plain(n), how: if i % 5 == 0 { How::Store(format!("x!{i}")) } else { How::Direct { exe: format!(r"C:\made up\{i}.exe"), args: "".into(), dir: "".into(), show: 1, link: "".into() } }, stamp: 0, pic: (i != 11).then(|| Arc::new(face(i, s))), aside: n.starts_with("Uninstall"), loose: false }).collect();
    v.sort_by(|a, b| a.plain.cmp(&b.plain)); m.pins = (0..24).map(|i| Pin { key: format!("k{i}"), name: NAMES[i].into(), group: String::new() }).collect();
    m.places = vec![("Documents", "d".into(), crate::path::NOTE), ("Downloads", "l".into(), crate::path::UPDATE), ("Pictures", "p".into(), PICTURE), ("Music", "m".into(), MUSIC), ("Videos", "v".into(), FILM), ("Own folder", "o".into(), crate::path::FOLDER), ("This PC", "t".into(), SCREEN), ("Settings", "s".into(), GEAR), ("Control Panel", "c".into(), crate::path::SETTINGS)];
    let now = crate::recent::now(); let h = 36_000_000_000; m.recent = [("harbour plan 2026.docx", r"C:\Users\Aya\Documents", false, 0, 7), ("harbour.png", r"D:\Pictures\Trips", false, 1, 3), ("Harbour", r"D:\Pictures\Trips", true, 26, 0), ("Harbour song.flac", r"D:\Music", false, 30, 3), ("harbour film.mp4", "E:", false, 200, 7), ("harvest", r"D:\Game", true, 300, 0), ("港 har.txt", r"D:\写真", false, 2000, 3)].into_iter().map(|(n, d, dir, t, by)| Recent { name: n.into(), path: format!("{d}\\{n}"), dir, at: now - t * h, by: (String::new(), format!(r"c:\made up\{by}.exe")) }).collect();
    m.set_apps(v); show(&mut m); m
}
fn grouped(m: &mut Menu) { for (i, p) in m.pins.iter_mut().enumerate() { p.group = ["", "Making", "Every day", "Evening"][if i < 5 { 0 } else { 1 + i % 3 }].into(); } m.regroup(); }
fn show(m: &mut Menu) { let (w, h) = m.size(); let (w, h) = (m.cv.px(w), m.cv.px(h)); m.draw(w, h); }
fn click(m: &mut Menu, a: Act) { show(m); let r = m.spot_of(&a).unwrap_or_else(|| panic!("{a:?} isn't there")); let (x, y) = (r.x + r.w / 2, r.y + r.h / 2); m.moved(x, y); m.press(x, y); m.release(x, y); show(m); }
fn typed(m: &mut Menu, s: &str) { for c in s.encode_utf16() { m.letter(c); } show(m); }

const FILES: [(&str, &str, bool); 12] = [("Harbour", r"D:\Pictures\Trips", true), ("harbour.png", r"D:\Pictures\Trips\Harbour", false), ("Harbour song.flac", r"D:\Music\Seven Lamps", false), ("harbour plan 2026, the last one, really the last one this time, with all corrections and remarks.docx", r"C:\Users\Aya\Documents\Work\Plans\Older ones\Before the summer", false), ("harbour film.mp4", r"E:\", false), ("harbour.rs", r"D:\Code\harbour\src", false), ("harbour.zip", r"C:\Users\Aya\Downloads", false), ("Harbour Setup.exe", r"C:\Users\Aya\Downloads", false), ("SM_Harbour.uasset", r"D:\Game\Content\Meshes", false), ("Harfe.pdf", r"C:\Users\Aya\Documents", false), ("harvest", r"D:\Game\Content", true), ("港 har.txt", r"D:\写真", false)];
/// The helper's answer to the last question.
fn answer(m: &mut Menu, f: &[(&str, &str, bool)], all: u64, how: Is) { let id = m.jobs.iter().rev().find_map(|j| if let Job::Find(i, w) = j { (!w.is_empty()).then_some(*i) } else { None }).expect("nothing was asked"); assert!(m.set_files(Reply { id, all, how, hits: f.iter().map(|f| Hit { name: f.0.into(), folder: f.1.into(), dir: f.2 }).collect() })); show(m); }
#[test]
fn files_come_below_and_nothing_moves() {
    let mut m = made(1.0); typed(&mut m, "h"); assert!(!m.jobs.iter().any(|j| matches!(j, Job::Find(_, w) if !w.is_empty())), "one letter asks for no files"); typed(&mut m, "ar"); let before: Vec<Row> = m.rows().to_vec(); assert!(matches!(m.rows()[m.sel.unwrap()], Row::App(_)));
    let old = m.jobs.iter().rev().find_map(|j| if let Job::Find(i, _) = j { Some(*i) } else { None }).unwrap(); typed(&mut m, "b"); assert!(!m.set_files(Reply { id: old, all: 1, how: Is::Ready, hits: vec![Hit { name: "old".into(), folder: "C:\\".into(), dir: false }] }), "an answer to an older question"); m.key(Key::Back, Mods::default());
    answer(&mut m, &FILES, 12, Is::Ready); assert_eq!(m.rows()[..before.len()], before[..]); assert_eq!(m.rows().len(), before.len() + 12);
    // One is chosen, and a newer answer has it elsewhere: it stays the chosen one.
    let at = |m: &Menu, f: usize| m.rows().iter().position(|x| *x == Row::File(f)).unwrap(); while m.sel != Some(at(&m, 2)) { m.key(Key::Down, Mods::default()); show(&mut m); assert!(m.spot_of(&Act::Row(m.sel.unwrap())).is_some()); } let mut f = FILES; f.swap(2, 5); answer(&mut m, &f, 12, Is::Ready); assert_eq!(m.sel, Some(at(&m, 5)));
    m.jobs.clear(); m.key(Key::Enter, Mods::default()); assert!(matches!(&m.jobs[..], [Job::Start { key, how: How::Shell(p), admin: false }] if key == p && p == r"D:\Music\Seven Lamps\Harbour song.flac"), "{:?}", m.jobs); m.started(r"D:\Music\Seven Lamps\Harbour song.flac", Err(2)); assert!(m.said.as_ref().unwrap().0.contains("Harbour song.flac") && m.busy.is_none());
    // Another letter: what still fits stays until the new answer is there. Back to nothing: the helper hears that nobody waits.
    typed(&mut m, "bour s"); assert_eq!(m.rows().iter().filter(|r| matches!(r, Row::File(_))).count(), 5, "{:?}", m.rows()); m.jobs.clear(); for _ in 0..12 { m.key(Key::Back, Mods::default()); } assert!(m.view == View::Home && matches!(m.jobs.last(), Some(Job::Find(_, w)) if w.is_empty()));
    // Only files, and Enter before they are there.
    m.fresh(); m.jobs.clear(); typed(&mut m, "zzz"); m.key(Key::Enter, Mods::default()); assert!(m.said.is_some() && !m.jobs.iter().any(|j| matches!(j, Job::Start { .. }))); m.key(Key::Down, Mods::default()); assert_eq!(m.sel, None); answer(&mut m, &[("zzz.txt", "C:\\", false)], 1, Is::Ready); assert_eq!(m.sel, Some(1)); m.key(Key::Enter, Mods { ctrl: true, shift: true }); assert!(matches!(m.jobs.last(), Some(Job::Start { admin: false, .. })), "a text is never opened as administrator");
    // Switched off: no question at all.
    m.fresh(); m.jobs.clear(); m.act(Act::Files); assert_eq!(m.jobs, [Job::Files(false)]); m.jobs.clear(); typed(&mut m, "har"); assert!(m.jobs.is_empty() && !m.rows().contains(&Row::Files));
}
#[test]
fn sums_settings_and_more_apps() {
    let mut m = made(1.0); typed(&mut m, "12*12"); assert_eq!(m.rows()[..2], [Row::Head("Sum"), Row::Sum]); m.jobs.clear(); m.key(Key::Enter, Mods::default()); assert_eq!(m.jobs, [Job::Copy("144".into())]); m.fresh(); typed(&mut m, "3-10"); m.jobs.clear(); m.key(Key::Enter, Mods::default()); assert_eq!(m.jobs, [Job::Copy("-7".into())]);
    m.fresh(); typed(&mut m, "night light"); m.jobs.clear(); m.key(Key::Enter, Mods::default()); assert!(matches!(&m.jobs[..], [Job::Start { how: How::Shell(p), .. }] if p == "ms-settings:nightlight"), "{:?}", m.jobs);
    m.fresh(); m.busy = None; typed(&mut m, "a"); let n = m.rows().iter().filter(|r| matches!(r, Row::App(_))).count(); let Some(&Row::More(more)) = m.rows().iter().find(|r| matches!(r, Row::More(_))) else { panic!("{:?}", m.rows()) }; assert_eq!(n, 6); let i = m.rows().iter().position(|r| matches!(r, Row::More(_))).unwrap(); m.act(Act::Row(i)); assert_eq!(m.rows().iter().filter(|r| matches!(r, Row::App(_))).count(), n + more);
    // Every line can be reached with the arrows, and is seen then.
    for _ in 0..60 { m.key(Key::Down, Mods::default()); show(&mut m); assert!(m.spot_of(&Act::Row(m.sel.unwrap())).is_some()); } for _ in 0..60 { m.key(Key::Up, Mods::default()); show(&mut m); assert!(m.spot_of(&Act::Row(m.sel.unwrap())).is_some()); } assert_eq!(m.sel, Some(1));
}
#[test]
fn pictures() {
    for k in [1.0, 1.5] {
        let d = out(); let shot = |m: &mut Menu, n: &str| { show(m); m.cv.png(&d.join(format!("{n} {k}.png"))); };
        let mut m = made(k); let r = m.spot_of(&Act::Pin(8)).unwrap(); m.moved(r.x + 9, r.y + 9); shot(&mut m, "1 home"); m.right(r.x + 40, r.y + 40); let c = m.spot_of(&Act::Pin(8)).unwrap(); m.moved(c.x + 60, c.y + 60); shot(&mut m, "2 right button"); m.key(Key::Escape, Mods::default());
        typed(&mut m, "har"); shot(&mut m, "3 typed"); answer(&mut m, &FILES, 1234567, Is::Ready); shot(&mut m, "3 with files"); for _ in 0..12 { m.key(Key::Down, Mods::default()); } shot(&mut m, "3 further down"); let i = m.rows().iter().position(|x| *x == Row::File(8)).unwrap(); let c = m.spot_of(&Act::Row(i)).unwrap(); m.right(c.x + 90, c.y + 20); shot(&mut m, "3 right button"); m.key(Key::Escape, Mods::default());
        typed(&mut m, "zzz"); shot(&mut m, "4 looking"); answer(&mut m, &[], 0, Is::Reading(1_204_551)); shot(&mut m, "4 first time"); answer(&mut m, &[], 0, Is::Ready); shot(&mut m, "4 nothing"); m.fresh(); typed(&mut m, "1,250 * (3 + 4)"); shot(&mut m, "4 sum"); m.act(Act::Row(1)); m.said = Some(("Copied: 8750".into(), false)); m.fresh(); typed(&mut m, "sound"); answer(&mut m, &FILES[..2], 2, Is::Ready); shot(&mut m, "4 settings"); m.go(View::All); m.key(Key::Down, Mods::default()); m.key(Key::Down, Mods::default()); shot(&mut m, "5 all"); m.go(View::Set); shot(&mut m, "6 settings"); m.go(View::Home); m.act(Act::Power(Power::ShutDown)); shot(&mut m, "7 shut down"); m.act(Act::No); m.act(Act::Pin(0)); shot(&mut m, "8 starting"); m.started("k0", Err(2)); shot(&mut m, "9 failed");
        // Whatever had no room, but for names in the tiles and of files, which may be cut.
        let cut: Vec<_> = m.cv.cut.iter().filter(|c| !FILES.iter().any(|f| f.0.starts_with(c.0.trim_end_matches('…')) || f.1.starts_with(c.0.trim_end_matches('…')))).filter(|c| !NAMES.iter().any(|n| n.contains(c.0.trim_end_matches('…')))).cloned().collect(); assert!(cut.is_empty(), "{cut:?}");
    }
}
#[test]
fn every_look() {
    for k in [1.0, 1.5] { for l in Look::ALL {
        let d = out(); let shot = |m: &mut Menu, n: &str| { show(m); m.cv.png(&d.join(format!("{} {n} {k}.png", l.name()))); }; let mut m = made(k); m.look = l; shot(&mut m, "1");
        let i = 7; let r = m.spot_of(&Act::Pin(i)).unwrap(); m.right(r.x + 40, r.y + 20); shot(&mut m, "2 right button"); m.key(Key::Escape, Mods::default()); if l == Look::Classic { click(&mut m, Act::Arrow(3)); shot(&mut m, "3 arrow"); m.key(Key::Escape, Mods::default()); click(&mut m, Act::Power2); shot(&mut m, "4 power"); m.key(Key::Escape, Mods::default()); }
        grouped(&mut m); shot(&mut m, "5 groups"); let r = m.spot_of(&Act::Group(1)).unwrap(); m.right(r.x + 5, r.y + 5); shot(&mut m, "6 group"); m.key(Key::Escape, Mods::default()); click(&mut m, Act::Group(1)); m.word(" at night"); shot(&mut m, "7 name"); m.key(Key::Escape, Mods::default()); m.act(Act::Power(Power::ShutDown)); shot(&mut m, "8 shut down"); m.act(Act::No); m.said = Some(("Studio of Seven Lamps 2026 isn't where it was. It may have been moved or taken away.".into(), true)); shot(&mut m, "9 said"); m.fresh();
        typed(&mut m, "har"); answer(&mut m, &FILES, 1234567, Is::Ready); shot(&mut m, "typed"); m.go(View::Set); shot(&mut m, "settings"); m.scroll_to_end(); shot(&mut m, "settings below"); m.go(View::All); shot(&mut m, "all");
        let cut: Vec<_> = m.cv.cut.iter().filter(|c| { let c = c.0.trim_end_matches('…'); !FILES.iter().any(|f| f.0.starts_with(c) || f.1.starts_with(c)) && !m.recent.iter().any(|r| r.name.starts_with(c)) && !NAMES.iter().any(|n| n.contains(c)) }).cloned().collect(); assert!(cut.is_empty(), "{l:?} {k}: {cut:?}");
        if k == 1.0 { m.go(View::Home); for i in 0..8 { theme::wear(i); show(&mut m); m.cv.png(&d.join(format!("colours {} {}.png", l.name(), theme::now().name))); } theme::wear(0); }
    } }
}
/// All the room there is, in every language. One test for each, so that they run side by side.
#[test] fn has_room_en() { has_room(Lang::En); }
#[test] fn has_room_de() { has_room(Lang::De); }
#[test] fn has_room_es() { has_room(Lang::Es); }
#[test] fn has_room_ru() { has_room(Lang::Ru); }
#[test] fn has_room_zh() { has_room(Lang::Zh); }
#[test] fn has_room_ja() { has_room(Lang::Ja); }
#[test] fn has_room_ko() { has_room(Lang::Ko); }
fn has_room(lang: Lang) {
    let mut short = std::collections::BTreeSet::new(); let d = out();
    { words::set(lang); for l in Look::ALL { for k in [1.0, 1.25, 1.5] { let mut m = made(k); m.look = l; let tag = lang.tag(); let shot = |m: &mut Menu, n: &str| { show(m); if k == 1.0 { m.cv.png(&d.join(format!("{tag} {} {n}.png", l.name()))); } };
        shot(&mut m, "1"); let r = m.spot_of(&Act::Pin(7)).unwrap(); m.right(r.x + 40, r.y + 20); shot(&mut m, "2 right button"); m.key(Key::Escape, Mods::default()); let r = m.spot_of(&Act::Recent(1)).unwrap(); m.right(r.x + 40, r.y + 20); shot(&mut m, "3 file"); m.key(Key::Escape, Mods::default()); if m.spot_of(&Act::Power2).is_some() { click(&mut m, Act::Power2); shot(&mut m, "4 power"); m.key(Key::Escape, Mods::default()); } grouped(&mut m); shot(&mut m, "5 groups"); m.act(Act::Group(1)); shot(&mut m, "6 name"); m.key(Key::Escape, Mods::default());
        for p in [Power::ShutDown, Power::Restart, Power::SignOut] { m.act(Act::Power(p)); shot(&mut m, "7 question"); m.act(Act::No); } for c in [2, 5, 1155, 0x80070490] { m.act(Act::Pin(m.pins.iter().position(|p| p.name.starts_with("Studio of")).unwrap())); show(&mut m); m.started("k15", Err(c)); shot(&mut m, "8 failed"); } for s in ["Noren ended three times in two minutes, so Windows' own menu took over. Now it is back.", "Windows' clipboard didn't work. Try again.", "The pinned programs couldn't be saved."] { m.said = Some((words::tr(s).into(), true)); shot(&mut m, "9 said"); } m.fresh();
        typed(&mut m, "har"); answer(&mut m, &FILES, 1234567, Is::Ready); shot(&mut m, "a typed"); typed(&mut m, "zz"); shot(&mut m, "b looking"); answer(&mut m, &[], 0, Is::Reading(7_204_551)); shot(&mut m, "b first time"); answer(&mut m, &[], 0, Is::Failed); shot(&mut m, "b failed"); m.fresh(); typed(&mut m, "12*12"); shot(&mut m, "c sum"); m.fresh(); typed(&mut m, "a"); shot(&mut m, "c more"); m.fresh(); m.go(View::Set); shot(&mut m, "d settings"); m.behind = Some(Arc::new(Pic { w: 2, h: 2, px: vec![0; 4] })); m.scroll_to_end(); shot(&mut m, "e settings below"); { let (one, last) = (m.spot_of(&Act::Look(Look::Classic)).or(m.spot_of(&Act::Daily)).unwrap(), m.spot_of(&Act::Licences).unwrap()); assert!(last.right() <= one.right(), "{tag} {}: the row of buttons is too long, {} of {}", l.name(), last.right(), one.right()); } { m.bar_on = true; m.day = crate::date::Day::Us4; m.weekday = true; m.wheel(100_000); for i in 0..40 { show(&mut m); let _ = i; if m.spot_of(&Act::Weekday).is_some() && m.spot_of(&Act::Days).is_some() { shot(&mut m, "e settings date"); click(&mut m, Act::Days); assert!(m.spot_of(&Act::Item(11)).is_some()); shot(&mut m, "e settings dates"); m.key(Key::Escape, Mods::default()); break; } m.wheel(-1); } for _ in 0..40 { show(&mut m); m.wheel(-1); } m.bar_on = false; } m.go(View::All); shot(&mut m, "f all");
        // Every page of the settings, a few at a time.
        for p in crate::pages::PAGES { m.fresh(); typed(&mut m, words::tr(p.name)); } 
        for c in &m.cv.cut { let t = c.0.trim_end_matches('…'); if !FILES.iter().any(|f| f.0.starts_with(t) || f.1.starts_with(t)) && !m.recent.iter().any(|r| r.name.starts_with(t)) && !NAMES.iter().any(|n| n.contains(t)) { short.insert(format!("{tag} {}: {:?} needs {} and has {}", l.name(), c.0, c.1, c.2)); } }
    } } } words::set(Lang::En); assert!(short.is_empty(), "{} short\n{}", short.len(), short.into_iter().collect::<Vec<_>>().join("\n"));
}
#[test]
fn a_setting_is_found_in_every_language() {
    use crate::pages::{find, PAGES}; let mut wrong = vec![]; for l in Lang::ALL { words::set(l); for (i, p) in PAGES.iter().enumerate() { let n = words::tr(p.name); if !find(n).iter().take(4).any(|x| *x == i) { wrong.push(format!("{}: {n}", l.tag())); } if !find(p.name).contains(&i) { wrong.push(format!("{}: {} in English", l.tag(), p.name)); } for w in words::tr(p.words).split(' ') { if w.len() > 1 && !find(w).contains(&i) { wrong.push(format!("{}: {w} for {n}", l.tag())); } } } } words::set(Lang::En); assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}
/// Whatever can be clicked can be reached with Tab, seen then, and pressed. Lines and pinned ones have the arrows, the arrow of a pinned one the right key.
#[test]
fn everything_without_a_mouse() {
    for l in Look::ALL { for v in [View::Home, View::All, View::Set] { let mut m = made(1.0); m.look = l; grouped(&mut m); if v != View::Home { m.go(v); } m.cv.told = Some(vec![]); show(&mut m); let mut want: Vec<Act> = vec![]; for s in 0..12 { m.wheel(-(s.min(1))); show(&mut m); for a in m.acts() { if !want.contains(&a) { want.push(a); } } } if v != View::Home { let was = m.view; m.go(was); } else { m.fresh(); } show(&mut m);
        let mut seen: Vec<Act> = vec![]; loop { m.key(Key::Tab, Mods::default()); show(&mut m); let Some(a) = m.ring.clone() else { break }; assert!(m.spot_of(&a).is_some_and(|r| r.h > 12), "{l:?} {v:?}: {a:?} isn't seen"); let t = m.describe(); assert!(t.nodes[t.focus].press && !t.nodes[t.focus].name.is_empty(), "{a:?}"); assert!(!seen.contains(&a), "{a:?} twice"); seen.push(a); assert!(seen.len() < 160); }
        for a in &want { assert!(seen.contains(a), "{l:?} {v:?}: Tab doesn't reach {a:?}, only {seen:?}, wanted {want:?}"); } let n = seen.len(); for i in (0..n).rev() { m.key(Key::Tab, Mods { shift: true, ctrl: false }); show(&mut m); assert_eq!(m.ring.as_ref(), Some(&seen[i])); } m.key(Key::Tab, Mods { shift: true, ctrl: false }); assert_eq!(m.ring, None); } }
    // Pressing: Enter and the space bar, a switch, a question. Enter alone still never shuts down, going to the button and pressing it does.
    let mut m = made(1.0); let to = |m: &mut Menu, a: Act| { for _ in 0..120 { show(m); if m.ring.as_ref() == Some(&a) { return; } m.key(Key::Tab, Mods::default()); } panic!("{a:?} isn't reached"); };
    m.go(View::Set); to(&mut m, Act::Files); m.jobs.clear(); m.word(" "); assert_eq!(m.jobs, [Job::Files(false)]); assert_eq!(m.ring, Some(Act::Files)); m.key(Key::Enter, Mods::default()); assert_eq!(m.jobs.last(), Some(&Job::Files(true)));
    m.cv.told = Some(vec![]); m.go(View::Home); m.jobs.clear(); to(&mut m, Act::Power(Power::ShutDown)); m.key(Key::Enter, Mods::default()); show(&mut m); assert!(m.jobs.is_empty() && m.ring.is_none()); let t = m.describe(); assert_eq!(t.nodes[t.focus].name, "Stay here"); m.key(Key::Enter, Mods::default()); show(&mut m); assert!(m.jobs.is_empty() && m.spot_of(&Act::Yes).is_none()); m.act(Act::Power(Power::ShutDown)); to(&mut m, Act::Yes); m.key(Key::Enter, Mods::default()); assert_eq!(m.jobs, [Job::Hide, Job::Power(Power::ShutDown)]);
    // The menu key on a file opened last. Then a letter: the button is let go of, and what was typed is looked for.
    let mut m = made(1.0); m.cv.told = Some(vec![]); to(&mut m, Act::Recent(1)); m.key(Key::Menu, Mods::default()); show(&mut m); let t = m.describe(); assert_eq!(t.nodes[t.focus].name, "Open"); m.key(Key::Escape, Mods::default()); typed(&mut m, "har"); assert!(m.ring.is_none() && m.view == View::Find && m.ask == "har");
}
/// What a screen reader is told, and that it can do the same as a click.
#[test]
fn in_words() {
    use crate::access::{self, Role}; let mut m = made(1.0); m.cv.told = Some(vec![]); show(&mut m); let t = m.describe(); let at = |t: &access::Tree, n: &str| t.nodes.iter().find(|x| x.name == n).unwrap_or_else(|| panic!("{n} isn't there: {:?}", t.nodes.iter().map(|n| &n.name).collect::<Vec<_>>())).clone();
    assert_eq!((t.nodes[t.focus].role, t.nodes[t.focus].name.as_str()), (Role::Edit, "Search")); assert_eq!(at(&t, "MAP PAINTER DELUXE").place, (17, 24, 0)); for n in ["Shut down", "All apps", "Settings", "Documents"] { assert_eq!(at(&t, n).role, Role::Button, "{n}"); } assert!(t.nodes.iter().any(|n| n.name.starts_with("harbour.png, ")));
    for l in Look::ALL { for v in [View::Home, View::All, View::Find, View::Set] { let mut m = made(1.0); m.look = l; m.cv.told = Some(vec![]); if v == View::Find { typed(&mut m, "har"); answer(&mut m, &FILES, 12, Is::Ready); } else { m.go(v); } show(&mut m); let t = m.describe(); let mut ids = std::collections::HashSet::new(); let mut names = std::collections::HashSet::new(); for n in &t.nodes[1..] { assert!(ids.insert(n.id)); assert!(!n.name.trim().is_empty() && !n.name.contains("暖簾"), "{l:?} {v:?} {n:?}"); if n.press && n.role != Role::Row { assert!(names.insert(n.name.clone()), "{l:?} {v:?}: two are called {}", n.name); } }
        for s in m.acts() { assert!(t.nodes.iter().any(|n| n.press && n.r == m.spot_of(&s).unwrap()), "{l:?} {v:?}: {s:?} isn't told"); } } }
    // Typing: the keyboard stays in the field and the first one is said. The arrows go to the lines.
    typed(&mut m, "dog"); let t = m.describe(); assert_eq!((t.nodes[t.focus].role, t.nodes[t.focus].value.as_deref(), t.news.as_str()), (Role::Edit, Some("dog"), "Dōga, App")); m.key(Key::Down, Mods::default()); show(&mut m); let t = m.describe(); assert_eq!(t.nodes[t.focus].role, Role::Row);
    let mut m = made(1.0); m.cv.told = Some(vec![]); m.go(View::Set); show(&mut m); let t = m.describe(); let k = at(&t, "The Windows key opens Noren"); assert!(k.on == Some(true) && k.help.starts_with("Ctrl + Esc")); m.jobs.clear(); assert!(m.told_to(access::PRESS, k.id)); assert_eq!(m.jobs, [Job::Key(false)]); assert_eq!(at(&t, "Colours: Pine").chosen, Some(true)); assert!(!m.told_to(access::PRESS, 12345));
    m.go(View::Home); show(&mut m); m.jobs.clear(); let t = m.describe(); let p = at(&t, "Paint room"); assert!(m.told_to(access::FOCUS, p.id) && m.sel.is_some() && m.jobs.is_empty()); assert!(m.told_to(access::PRESS, p.id)); assert!(matches!(&m.jobs[..], [Job::Start { key, .. }] if key == "k3")); m.busy = None; show(&mut m); let t = m.describe(); let p = at(&t, "Restart"); assert!(m.told_to(access::FOCUS, p.id) && m.ring.is_some()); show(&mut m); assert!(m.told_to(access::PRESS, p.id)); show(&mut m); let t = m.describe(); assert_eq!(t.nodes[t.focus].name, "Stay here"); assert!(t.nodes.iter().any(|n| n.role == Role::Dialog && n.name.starts_with("Restart now?")) && !t.nodes.iter().any(|n| n.name == "Paint room"));
    m.act(Act::No); m.said = Some(("Something was said.".into(), true)); show(&mut m); assert_eq!(m.describe().news, "Something was said."); let was = m.cv.told.clone(); m.sway(0.5); assert_eq!(m.cv.told.as_ref().map(|t| t.len()), was.map(|t| t.len()));
}
/// What lies behind shines through, as Windows would show it: over a white, a dark and a colourful screen.
#[test]
fn it_shines_through() {
    let over = |m: &mut Menu, back: &dyn Fn(i32, i32) -> u32| { let w = m.cv.w; for (i, o) in m.cv.pixels().iter_mut().enumerate() { let n = *o >> 24; let b = back(i as i32 % w, i as i32 / w); let f = |s: u32| ((*o >> s & 255) + (b >> s & 255) * n / 255).min(255) << s; *o = f(0) | f(8) | f(16); } };
    for l in Look::ALL { for t in [0, 3, 7] { for v in [View::Home, View::Set] { theme::wear(t); let mut m = made(1.0); m.look = l; if l == Look::Hall { grouped(&mut m); } if v == View::Set { m.go(v); } theme::tune(0); m.glass = 0; show(&mut m); assert!(m.cv.pixels().iter().all(|p| p >> 24 == 0)); let solid = std::time::Instant::now(); for _ in 0..5 { show(&mut m); } let solid = solid.elapsed() / 5;
        for step in [5u8, 10] { m.glass = step; theme::tune(step); show(&mut m); let time = std::time::Instant::now(); for _ in 0..5 { show(&mut m); } let time = time.elapsed() / 5; if v == View::Home { println!("{l:?} {}: solid {solid:.1?}, see-through {time:.1?}", theme::now().name); } let g = theme::ground() >> 24; let p = m.cv.pixels(); assert!(p.iter().any(|p| if l == Look::Seven && v == View::Home { p >> 24 > 0 } else { p >> 24 == g }) && p.iter().any(|p| p >> 24 == 0)); assert!(p.iter().all(|p| p >> 24 <= g.max(theme::side() >> 24)));
            if m.sway(0.5).is_some() { m.sway(1.0); } let keep = m.cv.pixels().to_vec(); let dark = theme::now().dark; let glow = |x: i32, y: i32| { let t = ((x as f32 / 300.0).sin() * 0.5 + 0.5, (y as f32 / 240.0).cos() * 0.5 + 0.5); let (hi, lo) = if dark { (0x92, 0x36) } else { (0xe3, 0x87) }; let c = |a: f32| (lo as f32 + (hi - lo) as f32 * a) as u32; c(t.0) << 16 | c(t.1 * 0.6) << 8 | c(1.0 - t.0 * 0.7) };
            for (n, b) in [("white", 0), ("colours", 1)] { let white = if dark { 0x929292 } else { 0xe3e3e3 }; m.cv.pixels().copy_from_slice(&keep); over(&mut m, &|x, y| if b == 0 { white } else { glow(x, y) }); m.cv.png(&out().join(format!("glass {step} {} {} {v:?} on {n}.png", l.name(), theme::now().name))); } } } } }
    theme::wear(0); theme::tune(0); let mut m = made(1.0); m.go(View::Set); show(&mut m); m.jobs.clear(); let at = |m: &Menu, n: u8| { let r = m.spot_of(&Act::Glass(n)).unwrap(); (r.x + r.w / 2, r.y + r.h / 2) };
    let (x, y) = at(&m, 8); m.moved(x, y); m.press(x, y); let (x, y) = at(&m, 3); m.moved(x, y); assert_eq!((m.glass, m.jobs.len()), (3, 1)); let (x, y) = at(&m, 0); m.moved(x, y); m.release(x, y); assert_eq!((m.glass, m.jobs.len()), (0, 2)); assert!(m.jobs.iter().all(|j| *j == Job::Look));
}
#[test]
fn a_picture_behind_it() {
    // Made up: hills in the evening, with a bright sky.
    let (w, h) = (1600, 900); let px = (0..w * h).map(|i| { let (x, y) = ((i % w) as f32, (i / w) as f32); let hill = |a: f32, b: f32, c: f32| y > a + b * (x / c).sin() + b * 0.4 * (x / c * 2.7).sin(); if hill(700.0, 60.0, 190.0) { 0x1d2b3a } else if hill(560.0, 90.0, 260.0) { 0x47506b } else if (x - 1150.0).hypot(y - 260.0) < 90.0 { 0xfff3d0 } else { let t = (y / 560.0).min(1.0); (((120.0 + 125.0 * t) as u32) << 16) | (((140.0 + 30.0 * t) as u32) << 8) | (190.0 - 70.0 * t) as u32 } }).collect(); let pic = std::sync::Arc::new(Pic { w, h, px });
    for l in Look::ALL { for t in [0, 4, 5] { let mut m = made(1.0); m.look = l; if l == Look::Hall { grouped(&mut m); } theme::wear(t); m.behind = Some(pic.clone()); show(&mut m); m.cv.png(&out().join(format!("{} {}.png", l.name(), theme::now().name))); let was = m.cv.pixels().to_vec(); let s = std::time::Instant::now(); for _ in 0..10 { show(&mut m); } println!("{l:?}: drawn in {:.1} ms", s.elapsed().as_secs_f64() * 100.0); if m.sway(0.5).is_some() { m.sway(1.0); } assert!(m.cv.pixels() == &was[..]); } } theme::wear(0);
    // Chosen with the right mouse button, taken away with the switch.
    let mut m = made(1.0); show(&mut m); let r = m.spot_of(&Act::Recent(1)).unwrap(); m.right(r.x + 9, r.y + 9); m.jobs.clear(); click(&mut m, Act::Item(4)); assert!(matches!(&m.jobs[..], [Job::Behind(Some(p))] if p.ends_with("harbour.png")), "{:?}", m.jobs); let r = { show(&mut m); m.spot_of(&Act::Recent(0)).unwrap() }; m.right(r.x + 9, r.y + 9); show(&mut m); assert!(m.spot_of(&Act::Item(9)).is_some() && m.spot_of(&Act::Item(10)).is_none()); m.key(Key::Escape, Mods::default());
    m.jobs.clear(); m.act(Act::Behind); assert!(m.jobs.is_empty()); m.behind = Some(pic); m.act(Act::Behind); assert!(matches!(&m.jobs[..], [Job::Behind(None)]));
}
/// Somebody clicks, types, drags and turns the wheel without any sense: nothing may break, no pinned one may get lost by itself, and groups stay in one piece.
#[test]
fn a_restless_hand() {
    let mut r: u64 = 0x9e37_79b9_7f4a_7c15; let mut dice = move |n: usize| { r ^= r << 13; r ^= r >> 7; r ^= r << 17; (r % n.max(1) as u64) as usize }; let keys = [Key::Tab, Key::Tab, Key::Menu, Key::Up, Key::Down, Key::Left, Key::Right, Key::Home, Key::End, Key::PageUp, Key::PageDown, Key::Enter, Key::Escape, Key::Back, Key::Tab, Key::Enter, Key::Down];
    for l in Look::ALL { for k in [1.0, 1.5] { let mut m = made(k); m.look = l; grouped(&mut m); for step in 0..1500 {
        show(&mut m); let (w, h) = (m.cv.w, m.cv.h); let (x, y) = (dice(w as usize + 40) as i32 - 20, dice(h as usize + 40) as i32 - 20); let n = m.pins.len(); let mut may = false;
        match dice(12) { 0 | 1 => { m.key(keys[dice(keys.len())], Mods { ctrl: dice(4) == 0, shift: dice(5) == 0 }); may = true; } 2 => typed(&mut m, ["h", "ar", " ", "2+2", "写", "zz"][dice(6)]), 3 => m.right(x, y), 4 => m.wheel(dice(9) as i32 - 4), 5 => { m.press(x, y); m.moved(x + 30, y); show(&mut m); let (a, b) = (dice(w as usize) as i32, dice(h as usize) as i32); m.moved(a, b); show(&mut m); m.release(a, b); may = m.pins.len() != n; assert!(!may || m.pins.len() > n, "dragging lost one"); } 6 => m.fresh(), 7 => { m.sway(dice(11) as f32 / 10.0); } 8 => { let v = m.recent[..dice(m.recent.len() + 1)].to_vec(); m.set_recent(v, dice(2) == 0); } _ => { m.moved(x, y); m.press(x, y); m.release(x, y); may = true; } }
        assert!(may || m.pins.len() == n, "{l:?} {step}"); let g: Vec<String> = m.pins.iter().map(|p| p.group.clone()).collect(); let mut one = g.clone(); one.dedup(); assert_eq!(one.len(), m.groups().len(), "{l:?} {step}: {g:?}"); for _ in m.jobs.drain(..) {} if m.look != l { m.look = l; } if step % 200 == 0 { let was = m.recent.is_empty(); if was { m.recent = made(k).recent; m.recent_on = true; } if m.pins.len() < 6 { m.pins = made(k).pins; } }
    } } } theme::wear(0);
}
#[test]
fn it_ends_as_it_began() {
    for l in Look::ALL { let mut m = made(1.0); m.look = l; show(&mut m); let was = m.cv.pixels().to_vec(); let spots = m.spot_of(&Act::Pin(0)); if !matches!(l, Look::Curtain | Look::Hall) { assert!(m.sway(0.5).is_none()); continue; } assert!(m.sway(0.5).is_some()); assert!(m.cv.pixels() != &was[..]); m.sway(1.0); assert!(m.cv.pixels() == &was[..], "{l:?}"); m.sway(0.0); assert!(m.cv.pixels() == &was[..]); assert_eq!(m.spot_of(&Act::Pin(0)), spots); let t = std::time::Instant::now(); for _ in 0..20 { m.sway(0.4); } println!("{l:?}: one picture {:.1} ms", t.elapsed().as_secs_f64() * 50.0); m.moves = false; assert!(m.sway(0.5).is_none()); }
}
#[test]
fn groups_and_their_names() {
    let mut m = made(1.0); let names = |m: &Menu| m.groups(); assert_eq!(names(&m), [""]); let pick = |m: &mut Menu, i: usize, what: usize| { show(m); let r = m.spot_of(&Act::Pin(i)).unwrap(); m.right(r.x + 9, r.y + 9); click(m, Act::Item(what)); };
    // The third one is k2, a program with administrator rights to choose: open, administrator, unpin, folder, new group.
    m.jobs.clear(); pick(&mut m, 2, 4); assert!(m.naming.is_some() && m.jobs.is_empty()); typed(&mut m, "Evenin"); m.key(Key::Back, Mods::default()); typed(&mut m, "ng "); m.key(Key::Enter, Mods::default()); assert_eq!(names(&m), ["", "Evening"]); assert!(m.pins.len() == 24 && m.pins[23].key == "k2" && m.pins[23].group == "Evening" && m.view == View::Home); assert!(matches!(&m.jobs[..], [Job::Pins(v)] if v.len() == 24));
    // Another one into the group that is there, then dragged back.
    pick(&mut m, 2, 4); assert_eq!((m.pins[23].key.as_str(), m.pins[23].group.as_str()), ("k3", "Evening")); show(&mut m); while m.spot_of(&Act::Pin(23)).is_none() { m.wheel(-1); show(&mut m); } let a = m.spot_of(&Act::Pin(23)).unwrap(); let b = m.spot_of(&Act::Pin(8)).unwrap(); m.press(a.x + 9, a.y + 9); m.moved(b.x + 9, b.y + 9); show(&mut m); m.release(b.x + 9, b.y + 9); assert_eq!((m.pins[8].key.as_str(), m.pins[8].group.as_str()), ("k3", "")); assert_eq!(names(&m), ["", "Evening"]);
    // Another name, no name, taken apart.
    while { show(&mut m); m.spot_of(&Act::Group(1)).is_none() } { m.wheel(-1); } click(&mut m, Act::Group(1)); m.key(Key::Back, Mods { ctrl: true, shift: false }); typed(&mut m, "Night"); click(&mut m, Act::Name(true)); assert_eq!(names(&m), ["", "Night"]); show(&mut m); m.act(Act::Group(1)); m.key(Key::Back, Mods { ctrl: true, shift: false }); m.key(Key::Enter, Mods::default()); assert_eq!(names(&m), ["", "Night"]); m.act(Act::Group(1)); typed(&mut m, "x"); m.key(Key::Escape, Mods::default()); assert_eq!(names(&m), ["", "Night"]);
    while { show(&mut m); m.spot_of(&Act::Group(1)).is_none() } { m.wheel(-1); } let r = m.spot_of(&Act::Group(1)).unwrap(); m.right(r.x + 3, r.y + 3); click(&mut m, Act::Item(1)); assert_eq!(names(&m), [""]); assert_eq!(m.pins.len(), 24);
    // Kept, with the group.
    grouped(&mut m); let d = out(); assert!(keep_pins(&d, &m.pins)); assert_eq!(pins(&d).unwrap(), m.pins);
}
#[test]
fn every_pin_can_be_reached_in_every_look() {
    for l in Look::ALL { for g in [false, true] { let mut m = made(1.0); m.look = l; if g { grouped(&mut m); } show(&mut m); let mut seen = std::collections::HashSet::new();
        m.key(Key::Home, Mods::default()); for _ in 0..30 { show(&mut m); let i = m.sel.unwrap(); seen.insert(i); let r = m.spot_of(&Act::Pin(i)).unwrap_or_else(|| panic!("{l:?} {g}: {i} isn't seen")); assert!(r.h > 30); if l.lists() { m.key(Key::Down, Mods::default()); } else { m.key(Key::Right, Mods::default()); } } assert_eq!(seen.len(), 24, "{l:?} {g}");
        for k in [Key::Up, Key::Down, Key::PageUp, Key::PageDown, Key::Up, Key::PageDown, Key::Home, Key::End] { for _ in 0..9 { m.key(k, Mods::default()); show(&mut m); assert!(m.spot_of(&Act::Pin(m.sel.unwrap())).is_some(), "{l:?} {g} {k:?}"); } } } }
}
#[test]
fn files_opened_last() {
    let mut m = made(1.0); m.jobs.clear(); click(&mut m, Act::Recent(1)); assert!(matches!(&m.jobs[..], [Job::Start { how: How::Shell(p), admin: false, .. }] if p == r"D:\Pictures\Trips\harbour.png"), "{:?}", m.jobs);
    // The arrow in the classic look, with the mouse and with the keys.
    let mut m = made(1.0); m.look = Look::Classic; show(&mut m); assert!(m.spot_of(&Act::Arrow(3)).is_some() && m.spot_of(&Act::Arrow(4)).is_none()); m.jobs.clear(); click(&mut m, Act::Arrow(3)); click(&mut m, Act::Item(2)); assert!(matches!(&m.jobs[..], [Job::Start { how: How::Shell(p), .. }] if p.ends_with("港 har.txt")), "{:?}", m.jobs);
    let mut m = made(1.0); m.look = Look::Classic; show(&mut m); m.jobs.clear(); for k in [Key::Home, Key::Down, Key::Down, Key::Down, Key::Right, Key::Down, Key::Enter] { m.key(k, Mods::default()); show(&mut m); } assert!(matches!(&m.jobs[..], [Job::Start { how: How::Shell(p), .. }] if p.ends_with("Harbour song.flac")), "{:?}", m.jobs);
    // While somebody looks nothing moves. Switched off: nothing is shown.
    let mut m = made(1.0); let v = m.recent.clone(); m.set_recent(vec![], true); assert_eq!(m.recent, v); m.fresh(); assert!(m.recent.is_empty()); m.set_recent(v, false); show(&mut m); assert!(m.spot_of(&Act::Recent(0)).is_some()); m.act(Act::RecentOn); show(&mut m); assert!(m.spot_of(&Act::Recent(0)).is_none() && matches!(m.jobs.last(), Some(Job::Recent(false))));
}
#[test]
fn a_click_starts_once() {
    let mut m = made(1.0); click(&mut m, Act::Pin(2)); click(&mut m, Act::Pin(2)); click(&mut m, Act::Pin(3)); let j = std::mem::take(&mut m.jobs); assert!(matches!(&j[..], [Job::Start { key, admin: false, .. }] if key == "k2"), "{j:?}");
    { let mut n = made(1.0); click(&mut n, Act::Pin(2)); n.jobs.clear(); n.no_answer(); assert!(n.busy.is_none() && n.said.is_some()); assert!(!n.started("k2", Ok(())) && n.jobs.is_empty()); click(&mut n, Act::Pin(3)); assert_eq!(n.jobs.len(), 1); }
    m.started("k2", Ok(())); assert_eq!(m.jobs, [Job::Hide]); m.jobs.clear(); click(&mut m, Act::Pin(3)); m.jobs.clear(); m.started("k3", Err(5)); assert!(m.jobs.is_empty() && m.said.is_some() && m.busy.is_none());
}
#[test]
fn letting_go_elsewhere_starts_nothing() { let mut m = made(1.0); let (a, b) = (m.spot_of(&Act::Place(0)).unwrap(), m.spot_of(&Act::Place(3)).unwrap()); m.press(a.x + 5, a.y + 5); m.release(b.x + 5, b.y + 5); assert!(m.jobs.is_empty()); }
#[test]
fn typing_and_enter() {
    let mut m = made(1.0); typed(&mut m, "dog"); assert!(m.view == View::Find); m.key(Key::Enter, Mods::default()); m.jobs.retain(|j| !matches!(j, Job::Find(..))); assert!(matches!(&m.jobs[..], [Job::Start { key, .. }] if key == "k7"), "{:?}", m.jobs);
    m.fresh(); m.jobs.clear(); typed(&mut m, " "); assert!(m.view == View::Home); typed(&mut m, "har"); m.key(Key::Digit(2), Mods::default()); m.jobs.retain(|j| !matches!(j, Job::Find(..))); assert!(matches!(&m.jobs[..], [Job::Start { key, .. }] if key == "k26"), "{:?}", m.jobs);
    m.fresh(); m.jobs.clear(); typed(&mut m, "ha"); m.key(Key::Back, Mods::default()); m.key(Key::Back, Mods::default()); assert!(m.view == View::Home); m.key(Key::Escape, Mods::default()); m.jobs.retain(|j| !matches!(j, Job::Find(..))); assert_eq!(m.jobs, [Job::Hide]);
}
#[test]
fn no_bar_beside_one_at_another_edge() {
    let mut m = made(1.0); m.go(View::Set); m.bar_aside = true; for _ in 0..200 { show(&mut m); if m.spot_of(&Act::Bar).is_some() { break; } m.wheel(-40); } m.jobs.clear(); click(&mut m, Act::Bar); assert!(!m.bar_on && m.jobs.is_empty()); m.bar_on = true; click(&mut m, Act::Bar); assert!(!m.bar_on && !m.jobs.is_empty(), "switching off always works");
}
#[test]
fn the_licences_are_in_it() {
    for s in ["GNU GENERAL PUBLIC LICENSE", "minisign-verify", "windows-sys", "The standard library of Rust", "IBM Corp", "SIL OPEN FONT LICENSE", "Permission is hereby granted"] { assert!(crate::LICENCES.contains(s), "{s}"); } assert!(!crate::LICENCES.contains("Zakki") && !crate::LICENCES.contains("Kaid"));
    let mut m = made(1.0); m.go(View::Set); for _ in 0..200 { show(&mut m); if m.spot_of(&Act::Licences).is_some() { break; } m.wheel(-40); } m.jobs.clear(); click(&mut m, Act::Licences); assert!(matches!(&m.jobs[..], [Job::Licences, Job::Hide]));
}
#[test]
fn the_menu_stands_by_the_taskbar() {
    let m = (0, 0, 1920, 1080); let f = |r| crate::beside_taskbar(r, m, (12, 400), (600, 660), 12); assert_eq!(f((0, 0, 1920, 1040)), (12, 400)); assert_eq!(f((0, 40, 1920, 1080)), (12, 52)); assert_eq!(f((0, 0, 1858, 1080)), (1246, 12)); assert_eq!(f((62, 0, 1920, 1080)), (12, 12)); assert_eq!(f(m), (12, 400));
}
#[test]
fn a_hiding_taskbar_has_its_room() {
    let m = (0, 0, 1920, 1080); let f = |r, b: &[_]| crate::beyond(r, m, b); let at = (0, 1032, 1920, 1080);
    assert_eq!(f((0, 0, 1920, 1032), &[at]), (0, 0, 1920, 1032), "one that stays has it already"); assert_eq!(f(m, &[at]), (0, 0, 1920, 1032), "it is there just now"); assert_eq!(f(m, &[(0, 1078, 1920, 1126)]), (0, 0, 1920, 1032), "and away");
    assert_eq!(f(m, &[(0, -46, 1920, 2)]), (0, 48, 1920, 1080)); assert_eq!(f(m, &[(-60, 0, 2, 1080)]), (62, 0, 1920, 1080)); assert_eq!(f(m, &[(1918, 0, 1980, 1080)]), (0, 0, 1858, 1080));
    assert_eq!(f(m, &[]), m); assert_eq!(f(m, &[(0, 0, 0, 0)]), m); assert_eq!(f(m, &[(1920, 1032, 3840, 1080)]), m, "it is the other screen's"); assert_eq!(f(m, &[(1920, 1078, 3840, 1126), at]), (0, 0, 1920, 1032));
    assert_eq!(f((60, 0, 1920, 1080), &[at]), (60, 0, 1920, 1032), "another program keeps the left edge, and Windows forgot the taskbar"); assert_eq!(f((0, 30, 1920, 1080), &[at]), (0, 30, 1920, 1032));
    assert_eq!(f((0, 0, 1920, 1032), &[(0, -46, 1920, 2), at]), (0, 0, 1920, 1032), "a hidden one of the screen above"); assert_eq!(f(m, &[(0, -46, 1920, 2), at]), (0, 0, 1920, 1032)); assert_eq!(f((0, 0, 1920, 1032), &[(0, 1032, 1920, 1080), (0, -48, 1920, 0)]), (0, 0, 1920, 1032));
}
#[test]
fn a_double_click_never_shuts_down() {
    let mut m = made(1.0); m.calm = std::time::Duration::from_millis(500); let hit = |m: &mut Menu, r: crate::gfx::R| { let (x, y) = (r.x + r.w / 2, r.y + r.h / 2); m.press(x, y); m.release(x, y); };
    click(&mut m, Act::Power(Power::ShutDown)); let (yes, no) = (m.spot_of(&Act::Yes).unwrap(), m.spot_of(&Act::No).unwrap()); assert!(yes.x < no.x); hit(&mut m, yes); assert!(m.jobs.is_empty(), "too soon");
    std::thread::sleep(std::time::Duration::from_millis(550)); hit(&mut m, yes); assert_eq!(m.jobs, [Job::Hide, Job::Power(Power::ShutDown)]);
}
#[test]
fn the_little_menu_goes_with_its_row() {
    let mut m = made(1.0); typed(&mut m, "har"); answer(&mut m, &FILES, 12, Is::Ready); let i = m.rows().iter().position(|r| matches!(r, Row::File(_))).unwrap(); show(&mut m); let r = m.spot_of(&Act::Row(i)).unwrap(); m.right(r.x + 9, r.y + 9); show(&mut m); assert!(m.spot_of(&Act::Item(0)).is_some());
    for _ in 0..3 { m.key(Key::Back, Mods::default()); } show(&mut m); assert!(m.spot_of(&Act::Item(0)).is_none()); m.jobs.clear(); m.act(Act::Item(0)); m.act(Act::Item(3));
}
#[test]
fn shutting_down_asks_and_enter_never_does_it() {
    let mut m = made(1.0); for p in [Power::ShutDown, Power::Restart, Power::SignOut] {
        click(&mut m, Act::Power(p)); assert!(m.jobs.is_empty()); m.key(Key::Enter, Mods::default()); assert!(m.jobs.is_empty()); show(&mut m); assert!(m.spot_of(&Act::Yes).is_none());
        click(&mut m, Act::Power(p)); click(&mut m, Act::No); assert!(m.jobs.is_empty()); click(&mut m, Act::Power(p)); click(&mut m, Act::Yes); assert_eq!(std::mem::take(&mut m.jobs), [Job::Hide, Job::Power(p)]);
    }
}
#[test]
fn pinning_and_moving() {
    let mut m = made(1.0); m.key(Key::Right, Mods::default()); m.key(Key::Letter('P'), Mods { ctrl: true, shift: false }); assert!(m.pins.len() == 23 && m.pins[0].key == "k1"); m.jobs.clear();
    show(&mut m); let (a, b) = (m.spot_of(&Act::Pin(0)).unwrap(), m.spot_of(&Act::Pin(3)).unwrap()); m.press(a.x + 9, a.y + 9); m.moved(b.x + 9, b.y + 9); show(&mut m); m.release(b.x + 9, b.y + 9); assert!(m.pins[3].key == "k1" && m.pins.len() == 23); assert!(matches!(&m.jobs[..], [Job::Pins(_)]), "{:?}", m.jobs);
    m.fresh(); typed(&mut m, "browser"); m.key(Key::Letter('P'), Mods { ctrl: true, shift: false }); assert!(m.pins.last().unwrap().key == "k0");
}
#[test]
fn walking_with_the_arrows() {
    let mut m = made(1.0); m.key(Key::Down, Mods::default()); assert_eq!(m.sel, Some(0)); m.key(Key::Down, Mods::default()); assert_eq!(m.sel, Some(6)); m.key(Key::Up, Mods::default()); m.key(Key::Up, Mods::default()); assert_eq!(m.sel, Some(0));
    m.key(Key::Tab, Mods::default()); show(&mut m); m.key(Key::Enter, Mods::default()); assert!(m.view == View::All); for _ in 0..200 { m.key(Key::Down, Mods::default()); show(&mut m); assert!(m.spot_of(&Act::Row(m.sel.unwrap())).is_some()); } for _ in 0..200 { m.key(Key::Up, Mods::default()); show(&mut m); assert!(m.spot_of(&Act::Row(m.sel.unwrap())).is_some()); }
}
/// Not a test of the PC: a limit so wide that only a real mistake breaks it.
#[test]
fn drawing_is_quick() { let mut m = made(1.5); typed(&mut m, "h"); m.fresh(); show(&mut m); let t = std::time::Instant::now(); for _ in 0..20 { show(&mut m); } let a = t.elapsed().as_secs_f64() * 50.0; m.go(View::Home); let t = std::time::Instant::now(); for i in 0..20 { m.fresh(); m.word(["a", "h", "s", "p"][i % 4]); show(&mut m); } let b = t.elapsed().as_secs_f64() * 50.0; println!("drawing it all {a:.1} ms, a letter {b:.1} ms"); assert!(a < 200.0); }
/// By hand only: how the first start goes with the programs of this PC. Reads, opens nothing. Says numbers, and draws a picture into the folder named by NOREN_HOME.
#[test]
#[ignore]
fn first_start_here() {
    unsafe { let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_APARTMENTTHREADED); }
    let d = out(); let mut t = std::time::Instant::now(); let mut lap = |s: &str| { println!("{s}: {:.0} ms", t.elapsed().as_secs_f64() * 1000.0); t = std::time::Instant::now(); };
    let v = scan(&[], &[]); lap("looking"); let pins = first_pins(&d, &v); let mut v = scan(&v, &pins); lap("pins"); let got = std::sync::Mutex::new(vec![]); let px = 60; icons(&v, px, &Default::default(), |i, p| got.lock().unwrap().push((i, p))); lap("icons"); for (i, p) in got.into_inner().unwrap() { v[i].pic = Some(Arc::new(p)); } keep(&d, &v); lap("keeping"); let k = kept(&d); lap("reading it again");
    let count = |f: fn(&App) -> bool| v.iter().filter(|a| f(a)).count(); println!("{} apps: {} direct, {} store, {} by Windows; {} aside, {} without an icon, {} pinned ones not in the Start menu; kept {}, {} MB", v.len(), count(|a| matches!(a.how, How::Direct { .. })), count(|a| matches!(a.how, How::Store(_))), count(|a| matches!(a.how, How::Shell(_))), count(|a| a.aside), count(|a| a.pic.is_none()), count(|a| a.loose), k.len(), d.join("apps.bin").metadata().unwrap().len() >> 20);
    println!("{} pins, {} of them found, {} with an icon", pins.len(), pins.iter().filter(|p| v.iter().any(|a| a.key == p.key)).count(), pins.iter().filter(|p| v.iter().any(|a| a.key == p.key && a.pic.is_some())).count());
    let mut m = Menu::new(1.5); m.pins = pins; m.places = places(); m.set_apps(v); show(&mut m); m.cv.png(&d.join("here.png")); m.go(View::All); show(&mut m); m.cv.png(&d.join("here all.png"));
}

/// What was done is said, and the search can still be clicked: in three looks it is at the bottom, where the word stood on top of it until the menu was shut (up to 1.1.5).
#[test]
fn a_word_never_lies_on_the_search() {
    for k in [1.0, 1.5] { for l in Look::ALL { for (what, bad) in [("", false), ("Studio of Seven Lamps 2026 is pinned, and this goes on for much longer than there is room.", false), ("The pinned programs couldn't be saved.", true)] {
        let mut m = made(k); m.look = l; show(&mut m);
        // Pinned as a hand does it, from the little menu.
        if what.is_empty() { let i = m.pins.iter().position(|p| p.name == "Browser").unwrap(); m.pins.remove(i); m.go(View::All); show(&mut m); let r = m.spot_of(&Act::Row(m.row_named("Browser"))).unwrap(); m.right(r.x + 40, r.y + 9); let pin = m.pin_line(); click(&mut m, Act::Item(pin)); assert!(m.said.as_ref().is_some_and(|s| s.0 == "Browser is pinned." && !s.1)); m.view = View::Home; } else { m.said = Some((what.into(), bad)); }
        m.cv.told = Some(vec![]); show(&mut m); let said = m.said.clone().unwrap().0; assert!(m.cv.told.as_ref().unwrap().iter().any(|t| said.starts_with(t.1.trim_end_matches('…')) && !t.1.is_empty()), "{l:?}: it isn't to be seen");
        m.cv.png(&out().join(format!("word {} {} {k}.png", l.name(), if what.is_empty() { "pinned" } else if bad { "bad" } else { "long" })));
        let (x, y) = m.caret; for (dx, dy) in [(4, 2), (120, 10)] { assert!(m.spots_at(x + m.cv.px(dx as f32), y + m.cv.px(dy as f32)).is_none(), "{l:?} {k}: something lies on the search"); }
        m.press(x + 30, y + 6); m.release(x + 30, y + 6); show(&mut m); assert!(m.has_line() && m.said.is_none(), "{l:?} {k}: a click into the search"); typed(&mut m, "har"); assert!(m.view == View::Find && !m.rows().is_empty());
    } } }
}
/// A click into the empty field: the hint goes, a line comes and blinks, and all of it is as before once one goes elsewhere.
#[test]
fn the_field_shows_where_one_types() {
    use crate::words::tr;
    for l in Look::ALL { let mut m = made(1.0); m.look = l; m.cv.told = Some(vec![]); show(&mut m); let hint = |m: &Menu| m.cv.told.as_ref().unwrap().iter().any(|t| [tr("Type to find apps, settings and files, or a sum"), tr("Search apps and files"), tr("Just start typing")].contains(&t.1.as_str())); assert!(hint(&m) && !m.has_line());
        let (x, y) = m.caret; let click = |m: &mut Menu| { m.press(x + 30, y + 6); m.release(x + 30, y + 6); show(m); }; click(&mut m); assert!(!hint(&m) && m.has_line(), "{l:?}"); m.cv.png(&out().join(format!("field {}.png", l.name())));
        let with = m.cv.pixels().to_vec(); let r = m.blink().unwrap(); let without = m.cv.pixels().to_vec(); let w = m.cv.w; let differ: Vec<(i32, i32)> = (0..with.len() as i32).filter(|i| with[*i as usize] != without[*i as usize]).map(|i| (i % w, i / w)).collect(); assert!(!differ.is_empty() && differ.iter().all(|p| r.has(p.0, p.1))); m.blink().unwrap(); assert!(m.cv.pixels() == with);
        m.word("p"); show(&mut m); assert!(m.has_line()); m.key(Key::Back, Mods::default()); show(&mut m); assert!(m.view == View::Home && !hint(&m) && m.has_line()); m.key(Key::Down, Mods::default()); show(&mut m); assert!(hint(&m) && !m.has_line() && m.sel.is_some()); click(&mut m); assert!(m.sel.is_none() && m.has_line()); m.key(Key::Tab, Mods::default()); show(&mut m); assert!(hint(&m) && !m.has_line()); click(&mut m); m.fresh(); show(&mut m); assert!(hint(&m) && !m.has_line()); }
    for v in [View::All, View::Set] { let mut m = made(1.0); m.go(v); show(&mut m); let (x, y) = m.caret; m.press(x + 30, y + 6); m.release(x + 30, y + 6); show(&mut m); assert!(m.has_line() && m.view == v); }
}

/// What one does comes softly, and always ends as the menu looks at rest. Letters, the wheel and dragging come at once.
#[test]
fn changes_come_softly_and_end_exactly() {
    for l in Look::ALL { let mut m = made(1.5); m.look = l; show(&mut m); let rest = |m: &mut Menu| { let (w, h) = (m.cv.w, m.cv.h); let now = m.cv.pixels().to_vec(); m.draw(w, h); assert!(m.cv.pixels() == now, "{l:?}"); };
        let r = m.spot_of(&Act::Pin(0)).unwrap(); m.moved(r.x + 9, r.y + 9); assert_eq!(m.comes("hover"), Some(false)); m.keep(); show(&mut m); assert!(m.soften(0, 0.5)); let t = std::time::Instant::now(); for i in 1..10 { let d = m.softer(i as f64 / 10.0).unwrap(); assert!(d.w <= r.w + 2 && d.h <= r.h + 2, "only the tile: {d:?}"); } let light = t.elapsed(); m.softer(1.0); assert!(m.softer(1.0).is_none()); rest(&mut m);
        m.press(r.x + 9, r.y + 9); m.keep(); show(&mut m); assert!(m.soften(0, 0.5)); m.softer(1.0); rest(&mut m); m.lost(); show(&mut m);
        m.go(View::All); assert_eq!(m.comes("click"), Some(true)); let k = std::time::Instant::now(); m.keep_ground(); let k = k.elapsed(); show(&mut m); let s = std::time::Instant::now(); let up = m.cv.px(10.0); assert!(m.soften(up, 0.4)); let s = s.elapsed(); m.cv.png(&out().join(format!("page {}.png", l.name()))); let t = std::time::Instant::now(); for i in 0..10 { m.softer(0.4 + i as f64 / 20.0); } println!("{l:?}: keeping {k:?}, the first picture {s:?}, each later one {:?}, a light {:?}", t.elapsed() / 10, light / 9); m.softer(1.0); rest(&mut m);
        m.wheel(-3); assert_eq!(m.comes(""), None); assert_eq!(m.comes("hover"), None); show(&mut m); assert_eq!(m.comes("hover"), Some(false)); m.word("p"); assert_eq!(m.comes("letter"), None); show(&mut m); m.word("a"); assert_eq!(m.comes("letter"), None); show(&mut m); m.key(Key::Back, Mods::default()); assert_eq!(m.comes("key"), None); m.forget_old(); assert!(!m.soften(0, 0.5)); }
}

/// Our other apps, as if they were installed.
fn near(m: &mut Menu) {
    m.installed = crate::installed::made_up();
    use crate::kin::*; let w = |words: &str, args: &str| Way { words: words.into(), exe: r"C:\nowhere\none.exe".into(), args: format!("{args}\"%1\"") }; let k = |name: &'static str, words: &str, ways: Vec<Way>| Kin { name, words: words.into(), ways };
    let locked = || k("Saihai", "What's locking this?", vec![w("What's locking this?", "--locking ")]); let pack = || k("Shoko", "Shoko", vec![w("Compress to zip", "--zip "), w("Compress to 7z", "--7z ")]);
    m.kin = All { remove: Some(w("Remove with Shimatsu", "--remove-link ")), file: vec![k("Zakki", "Edit in Zakki", vec![w("Edit in Zakki", "")]), pack(), locked()], folder: vec![pack(), locked()], ends: [("zip".to_string(), vec![k("Shoko", "Shoko", vec![w("Open", ""), w("Extract here", "--extract-here ")])]), ("exe".to_string(), vec![k("Shimatsu", "Install with Shimatsu", vec![w("Install with Shimatsu", "--watch ")])])].into() };
}
fn right(m: &mut Menu, a: Act) { show(m); let r = m.spot_of(&a).unwrap_or_else(|| panic!("{a:?} isn't there")); m.right(r.x + r.w / 2, r.y + r.h / 2); m.jobs.clear(); show(m); }
fn lines(m: &Menu) -> usize { (0..40).take_while(|i| m.spot_of(&Act::Item(*i)).is_some()).count() }
#[test]
fn the_right_button_on_everything() {
    use crate::theirs::What; let mut m = made(1.5); near(&mut m); let save = |m: &mut Menu, n: &str| { show(m); m.cv.png(&out().join(format!("right {n}.png"))); };
    // A program with a shortcut goes to Shimatsu, one from the Store to Windows' page.
    let build = |link: bool| { let mut m = made(1.5); near(&mut m); if link { let i = m.apps.iter().position(|a| a.key == "k1").unwrap(); let k = r"C:\made up\Kaido.lnk"; let mut v = m.apps.clone(); v[i].key = k.into(); m.pins[1].key = k.into(); m.set_apps(v); } m };
    let each = |link: bool, pin: usize| -> Vec<Vec<Job>> { let mut m = build(link); right(&mut m, Act::Pin(pin)); (0..lines(&m)).map(|i| { let mut m = build(link); right(&mut m, Act::Pin(pin)); click(&mut m, Act::Item(i)); std::mem::take(&mut m.jobs) }).collect() };
    m = build(true); right(&mut m, Act::Pin(1)); save(&mut m, "pin"); m.cv.told = Some(vec![]); show(&mut m); let t = m.describe(); for n in ["Open", "Uninstall with Shimatsu", "Properties"] { assert!(t.nodes.iter().any(|x| x.name == n), "{n}: {:?}", t.nodes.iter().map(|x| &x.name).collect::<Vec<_>>()); } let all = each(true, 1);
    assert!(all.iter().any(|j| matches!(&j[..], [Job::Run(e, a), Job::Hide] if e.ends_with("none.exe") && a == "--remove-link \"C:\\made up\\Kaido.lnk\"")), "{all:?}"); assert!(all.iter().any(|j| matches!(&j[..], [Job::Theirs(What::Properties, p, ..), Job::Hide] if p.ends_with("Kaido.lnk"))) && all.iter().any(|j| matches!(&j[..], [Job::Others(1, p)] if p.ends_with("Kaido.lnk"))), "{all:?}");
    let all = each(false, 0); assert!(all.iter().any(|j| matches!(&j[..], [Job::Place(p), Job::Hide] if p == "ms-settings:appsfeatures")) && all.iter().any(|j| matches!(&j[..], [Job::Others(1, p)] if p.starts_with(r"shell:AppsFolder\x!"))), "{all:?}");
    // A folder: Shoko has several things to do, they come in a second one, with the keys too.
    let mut m = made(1.5); near(&mut m); typed(&mut m, "har"); answer(&mut m, &FILES, 12, Is::Ready); let row = |m: &Menu, name: &str| m.rows().iter().position(|r| matches!(r, Row::File(f) if FILES[*f].0 == name)).unwrap();
    let i = row(&m, "Harbour"); right(&mut m, Act::Row(i)); save(&mut m, "folder"); let (n, mut got) = (lines(&m), false); for k in 0..n { if lines(&m) > 0 { m.key(Key::Escape, Mods::default()); show(&mut m); } right(&mut m, Act::Row(i)); click(&mut m, Act::Item(k)); if m.jobs.is_empty() && lines(&m) == 2 { save(&mut m, "folder, Shoko"); click(&mut m, Act::Item(1)); assert!(matches!(&m.jobs[..], [Job::Run(_, a), Job::Hide] if a == "--7z \"D:\\Pictures\\Trips\\Harbour\""), "{:?}", m.jobs); got = true; } } assert!(got); m.key(Key::Escape, Mods::default()); show(&mut m);
    // A picture: no Zakki. A program: no "Open with", but installing under Shimatsu's eyes.
    let i = row(&m, "harbour.png"); right(&mut m, Act::Row(i)); save(&mut m, "picture"); let pic = lines(&m); let i = row(&m, "harbour.rs"); m.key(Key::Escape, Mods::default()); show(&mut m); while m.spot_of(&Act::Row(i)).is_none() { m.key(Key::Down, Mods::default()); show(&mut m); } right(&mut m, Act::Row(i)); save(&mut m, "code"); assert_eq!(lines(&m), pic); // One line more, one less.
    // Folders on the right side, and nothing at all of ours on this PC.
    m.fresh(); m.places[0].1 = r"C:\Users\Aya\Documents".into(); right(&mut m, Act::Place(0)); assert_eq!(lines(&m), 5); m.key(Key::Escape, Mods::default()); right(&mut m, Act::Place(7)); assert_eq!(lines(&m), 1); m.key(Key::Escape, Mods::default()); m.kin = Default::default(); right(&mut m, Act::Recent(1)); assert!(lines(&m) >= 6);
    for (lang, k) in [(Lang::De, 1.0), (Lang::Ru, 1.5)] { words::set(lang); let mut m = made(k); near(&mut m); grouped(&mut m); right(&mut m, Act::Pin(1)); save(&mut m, &format!("{lang:?}")); }
}

/// An installed program is uninstalled, one that is only a file can be deleted, and one of Windows' neither. What other programs offer comes into our own menu.
#[test]
fn installed_or_not_and_what_others_offer() {
    use crate::theirs::{Entry, What}; let save = |m: &mut Menu, n: &str| { show(m); m.cv.png(&out().join(format!("right {n}.png"))); };
    let of = |path: &str, name: &str| { let mut m = made(1.5); near(&mut m); let k = r"C:\made up\one.lnk"; let i = m.apps.iter().position(|a| a.key == "k1").unwrap(); let mut v = m.apps.clone(); v[i].key = k.into(); v[i].name = name.into(); v[i].how = How::Direct { exe: path.into(), args: String::new(), dir: String::new(), show: 1, link: k.into() }; m.pins[1].key = k.into(); m.set_apps(v); right(&mut m, Act::Pin(1)); m };
    let said = |m: &mut Menu| { m.cv.told = Some(vec![]); show(m); let t: Vec<String> = m.describe().nodes.iter().map(|n| n.name.clone()).collect(); m.cv.told = None; t }; let has = |v: &[String], s: &str| v.iter().any(|x| x == s);
    let mut m = of(r"C:\made up\x\one.exe", "One"); let t = said(&mut m); assert!(has(&t, "Uninstall with Shimatsu") && !has(&t, "Delete the shortcut"), "{t:?}"); save(&mut m, "installed");
    let mut m = of(r"D:\Tools\one.exe", "One"); let t = said(&mut m); assert!(!has(&t, "Uninstall with Shimatsu") && has(&t, "Delete the shortcut"), "{t:?}"); save(&mut m, "only a file");
    let mut m = of(r"C:\Windows\one.exe", "One"); let t = said(&mut m); assert!(!has(&t, "Uninstall with Shimatsu") && !has(&t, "Delete the shortcut"), "{t:?}");
    // Asked for: a line that waits, then theirs, without what ours has already.
    let n = lines(&m); click(&mut m, Act::Item(n - 1)); let at = m.jobs.iter().find_map(|j| match j { Job::Others(n, _) => Some(*n), _ => None }).unwrap(); m.jobs.clear(); assert_eq!(lines(&m), 2); click(&mut m, Act::Item(0)); assert_eq!(lines(&m), 2); assert!(m.jobs.is_empty());
    let e = |id, of, off, verb: &str, words: &str| Entry { id, of, off, verb: verb.into(), words: words.into() }; let v = vec![e(1, None, false, "open", "Open"), e(2, None, false, "", "Scan with a scanner"), e(0, None, false, "", "Send to"), e(9, Some(2), false, "", "Bluetooth"), e(10, Some(2), false, "", "Documents"), e(4, None, true, "", "Not now"), e(5, None, false, "properties", "Properties"), e(6, None, false, "pintostartscreen", "Pin to Start")];
    assert!(!m.set_theirs(at + 1, v.clone()) && m.set_theirs(at, v.clone())); let t = said(&mut m); assert_eq!(lines(&m), 4, "{t:?}"); assert!(has(&t, "Scan with a scanner") && has(&t, "Send to") && !has(&t, "Pin to Start") && has(&t, "Windows' own menu…"), "{t:?}"); save(&mut m, "others");
    click(&mut m, Act::Item(2)); assert!(m.jobs.is_empty() && lines(&m) == 4); click(&mut m, Act::Item(1)); assert_eq!(lines(&m), 2); save(&mut m, "others, inside"); click(&mut m, Act::Item(1)); assert!(matches!(&m.jobs[..], [Job::Chosen(10), Job::Hide]), "{:?}", m.jobs);
    // Too late: the little menu is gone, or another one is open.
    let mut m = of(r"D:\Tools\one.exe", "One"); let n = lines(&m); click(&mut m, Act::Item(n - 1)); m.key(Key::Escape, Mods::default()); assert!(!m.set_theirs(1, v)); 
    let mut m = of(r"D:\Tools\one.exe", "One"); let mut seen = vec![]; for i in 0..lines(&m) { let mut m = of(r"D:\Tools\one.exe", "One"); click(&mut m, Act::Item(i)); seen.extend(m.jobs.iter().filter_map(|j| match j { Job::Theirs(w, p, n, ..) => Some((*w, p.clone(), n.clone())), _ => None })); } let k = r"C:\made up\one.lnk".to_string(); assert!(seen.contains(&(What::Delete, k.clone(), "One".into())) && seen.contains(&(What::Desktop, k, "One".into())), "{seen:?}"); m.fresh();
}
/// Every state of the update line, in every language, with room for its words.
#[test]
fn the_look_for_an_update() {
    use crate::{menu::{Fresh, Step}, update::{Fail, Release}}; let new = Release { version: "99.0.0".into(), page: "https://github.com/invictus-1/Shukuba/releases/tag/v99.0.0".into(), ..Release::default() };
    let fresh = |f: Fresh| { let mut m = made(1.0); m.go(View::Set); m.fresh_ = f; show(&mut m); m }; let press = |f: Fresh, a: Act| { let mut m = fresh(f); m.jobs.clear(); click(&mut m, a); (m.fresh_.clone(), std::mem::take(&mut m.jobs)) };
    let (f, j) = press(Fresh::Quiet, Act::Update); assert!(f == Fresh::Asking && matches!(&j[..], [Job::Update(Step::Ask)]), "{j:?}"); let (f, j) = press(Fresh::There(new.clone()), Act::Update); assert!(f == Fresh::Loading("99.0.0".into()) && matches!(&j[..], [Job::Update(Step::Fetch(r))] if *r == new), "{j:?}");
    let (_, j) = press(Fresh::There(new.clone()), Act::Notes); assert!(matches!(&j[..], [Job::Place(p), Job::Hide] if p.starts_with("https://github.com/invictus-1/Shukuba/")), "{j:?}"); let (_, j) = press(Fresh::Ready("99.0.0".into()), Act::Update); assert!(matches!(&j[..], [Job::Update(Step::Launch), Job::Hide]), "{j:?}");
    for f in [Fresh::Asking, Fresh::Loading("1".into())] { assert!(fresh(f).spot_of(&Act::Update).is_none()); }
    let (_, j) = { let mut m = made(1.0); m.go(View::Set); for _ in 0..200 { show(&mut m); if m.spot_of(&Act::Daily).is_some() { break; } m.wheel(-40); } m.jobs.clear(); click(&mut m, Act::Daily); (m.daily, std::mem::take(&mut m.jobs)) }; assert!(matches!(&j[..], [Job::Daily]));
    let (on, j) = { let mut m = made(1.0); m.go(View::Set); for _ in 0..200 { show(&mut m); if m.spot_of(&Act::Bar).is_some() { break; } m.wheel(-40); } assert!(!m.bar_on); m.jobs.clear(); click(&mut m, Act::Bar); (m.bar_on, std::mem::take(&mut m.jobs)) }; assert!(on && matches!(&j[..], [Job::Bar(true)]));
    // Its look can be chosen only while it is on.
    let mut m = made(1.0); m.go(View::Set); m.bar_on = true; for _ in 0..200 { show(&mut m); if m.spot_of(&Act::Bars(crate::bar::Style::Islands)).is_some() { break; } m.wheel(-40); } assert!(m.style == crate::bar::Style::Cloths); m.jobs.clear(); click(&mut m, Act::Bars(crate::bar::Style::Cloths)); assert!(m.jobs.is_empty()); click(&mut m, Act::Bars(crate::bar::Style::Islands)); assert!(m.style == crate::bar::Style::Islands && matches!(&m.jobs[..], [Job::Daily])); show(&mut m); m.cv.png(&std::env::var_os("NOREN_HOME").map(std::path::PathBuf::from).unwrap_or_else(std::env::temp_dir).join("rod choice.png")); 
    m.act(Act::Bars(crate::bar::Style::Cloths)); show(&mut m); m.jobs.clear(); click(&mut m, Act::Veil(4)); assert!(m.veil == 4 && matches!(&m.jobs[..], [Job::Daily])); show(&mut m); m.cv.png(&std::env::var_os("NOREN_HOME").map(std::path::PathBuf::from).unwrap_or_else(std::env::temp_dir).join("rod choice 2.png"));
    m.wheel(100_000); for _ in 0..200 { show(&mut m); if m.spot_of(&Act::Seconds).is_some() { break; } m.wheel(-1); } m.jobs.clear(); click(&mut m, Act::Seconds); assert!(m.seconds && matches!(&m.jobs[..], [Job::Daily])); use crate::date::Day; let find = |m: &mut Menu, a: Act| { m.wheel(100_000); for _ in 0..200 { show(m); if m.spot_of(&a).is_some() { break; } m.wheel(-1); } }; m.day = Day::Words; assert!({ find(&mut m, Act::Weekday); m.spot_of(&Act::Weekday).is_none() }); for (i, d) in Day::ALL.into_iter().enumerate().rev() { find(&mut m, Act::Days); m.jobs.clear(); m.cv.told = Some(vec![]); click(&mut m, Act::Days); let t = m.describe(); m.cv.told = None; assert_eq!(t.nodes.iter().filter(|n| n.chosen == Some(true)).count(), 1); assert_eq!(t.nodes.iter().filter(|n| n.chosen.is_some()).count(), 12); click(&mut m, Act::Item(i)); assert!(m.day == d && matches!(&m.jobs[..], [Job::Daily]) && m.spot_of(&Act::Item(0)).is_none(), "{d:?}"); }
    // A click beside it changes nothing, and with the keyboard it begins at the chosen one.
    click(&mut m, Act::Days); m.jobs.clear(); m.press(5, 5); m.release(5, 5); show(&mut m); assert!(m.spot_of(&Act::Item(0)).is_none() && m.day == Day::Words && m.jobs.is_empty()); let none = Mods::default(); for _ in 0..200 { if m.ring == Some(Act::Days) { break; } m.key(Key::Tab, none); show(&mut m); } assert!(m.ring == Some(Act::Days)); for k in [Key::Enter, Key::Down, Key::Down, Key::Enter] { m.key(k, none); show(&mut m); } assert_eq!(m.day, Day::Comma); for _ in 0..200 { if m.ring == Some(Act::Days) { break; } m.key(Key::Tab, none); show(&mut m); } for k in [Key::Enter, Key::Down, Key::Enter] { m.key(k, none); show(&mut m); } assert_eq!(m.day, Day::Windows); m.act(Act::Day(Day::Us2)); find(&mut m, Act::Weekday); m.jobs.clear(); click(&mut m, Act::Weekday); assert!(m.weekday && matches!(&m.jobs[..], [Job::Daily])); m.act(Act::Weekday); click(&mut m, Act::Days); m.cv.png(&std::env::var_os("NOREN_HOME").map(std::path::PathBuf::from).unwrap_or_else(std::env::temp_dir).join("date choice.png")); m.key(Key::Escape, Mods::default());
    m.bar_on = false; show(&mut m); assert!(m.spot_of(&Act::Seconds).is_none() && m.spot_of(&Act::Days).is_none() && m.spot_of(&Act::Bars(crate::bar::Style::Cloths)).is_none() && m.spot_of(&Act::Veil(4)).is_none());
    // A colour of one's own: for this theme only, and back.
    theme::wear(7); let mut m = made(1.0); m.go(View::Set); show(&mut m); m.jobs.clear(); click(&mut m, Act::Accent(Some(0x74c6ff))); assert!(theme::acc() == 0x74c6ff && matches!(&m.jobs[..], [Job::Look])); show(&mut m); m.cv.png(&std::env::var_os("NOREN_HOME").map(std::path::PathBuf::from).unwrap_or_else(std::env::temp_dir).join("colours.png")); theme::wear(0); assert_ne!(theme::acc(), 0x74c6ff); theme::wear(7); m.jobs.clear(); click(&mut m, Act::OwnAccent); assert!(matches!(&m.jobs[..], [Job::Colour])); m.act(Act::Accent(Some(0x3377aa))); show(&mut m); m.cv.png(&std::env::var_os("NOREN_HOME").map(std::path::PathBuf::from).unwrap_or_else(std::env::temp_dir).join("own colour.png")); click(&mut m, Act::Accent(None)); assert_eq!(theme::accents(), ""); theme::wear(0);
    let all = [Fresh::Quiet, Fresh::Asking, Fresh::Newest, Fresh::Nothing, Fresh::There(new.clone()), Fresh::Loading("99.0.0".into()), Fresh::Ready("99.0.0".into()), Fresh::Bad(Fail::Reach), Fresh::Bad(Fail::Limit), Fresh::Bad(Fail::Http(500)), Fresh::Bad(Fail::NoSetup), Fresh::Bad(Fail::Save), Fresh::Bad(Fail::Open), Fresh::Bad(Fail::Unsigned)];
    let mut cut = vec![]; for l in Lang::ALL { words::set(l); for (i, f) in all.iter().enumerate() { let mut m = fresh(f.clone()); if matches!(l, Lang::En | Lang::Ru) { m.cv.png(&out().join(format!("update {} {i}.png", l.tag()))); } cut.extend(m.cv.cut.drain(..).map(|c| format!("{} {i}: {c:?}", l.tag()))); } } words::set(Lang::En); assert!(cut.is_empty(), "{}", cut.join("\n"));
    let mut m = made(1.5); m.fresh_ = Fresh::There(new); for l in Look::ALL { m.look = l; show(&mut m); m.cv.png(&out().join(format!("update light {}.png", l.name()))); }
}
/// The narrow list of all apps rolls by itself, and does what a list of apps does.
#[test]
fn the_narrow_list_of_all_apps() {
    let mut m = made(1.0); m.look = Look::Ten; m.recent.clear(); m.cv.told = Some(vec![]); show(&mut m); let there = |m: &Menu| (0..m.apps.len()).filter(|i| m.spot_of(&Act::App(*i)).is_some()).collect::<Vec<_>>(); let first = there(&m); assert!(first.len() > 5); let r = m.spot_of(&Act::App(first[2])).unwrap(); let pin = m.spot_of(&Act::Pin(0)).unwrap();
    m.moved(r.x + 9, r.y + 9); let mut seen: std::collections::HashSet<usize> = first.iter().copied().collect(); for _ in 0..30 { m.wheel(-1); show(&mut m); seen.extend(there(&m)); } assert_eq!(seen.len(), m.apps.iter().filter(|a| !a.aside && !a.loose).count()); assert_eq!(m.spot_of(&Act::Pin(0)), Some(pin), "the tiles stay"); for _ in 0..30 { m.wheel(1); } show(&mut m); assert_eq!(there(&m), first);
    m.jobs.clear(); click(&mut m, Act::App(first[1])); let k = m.apps[first[1]].key.clone(); assert!(matches!(&m.jobs[..], [Job::Start { key, .. }] if *key == k)); m.busy = None; m.right(r.x + 9, r.y + 9); show(&mut m); assert!(m.describe().nodes.iter().any(|n| n.name == "Open")); m.key(Key::Escape, Mods::default()); show(&mut m); assert!(m.describe().nodes.iter().any(|n| n.name == "All apps" && n.role == crate::access::Role::List));
    // Everything in the row at the left has a name although it is only a picture, and shutting down asks first.
    let t = m.describe(); for n in ["Documents", "Noren, Settings", "Shut down, Restart, sign out, sleep or lock"] { assert!(t.nodes.iter().any(|x| x.press && x.name == n), "{n}"); } click(&mut m, Act::Power2); show(&mut m); m.jobs.clear(); click(&mut m, Act::Item(4)); assert!(m.jobs.is_empty()); show(&mut m); assert!(m.spot_of(&Act::Yes).is_some());
}
/// The weather asks nobody until somebody named a place.
#[test]
fn the_place_for_the_weather() {
    let mut m = made(1.0); m.bar_on = true; m.view = View::Set; m.cv.told = Some(vec![]); show(&mut m); m.jobs.clear(); m.act(Act::Music); assert!(!m.music && m.jobs == [Job::Daily]); m.jobs.clear(); m.act(Act::Weather); assert!(!m.weather && m.jobs.is_empty()); show(&mut m); assert!(m.describe().nodes.iter().any(|n| n.name == "Town or city")); typed(&mut m, "Lantern Bay"); assert_eq!(m.view, View::Set); show(&mut m); m.cv.png(&out().join("town.png"));
    m.key(Key::Escape, Mods::default()); assert!(m.jobs.is_empty() && m.naming.is_none()); m.act(Act::Weather); typed(&mut m, "Lantern Bay"); m.key(Key::Enter, Mods::default()); assert_eq!(m.jobs, [Job::Town("Lantern Bay".into())]); assert!(!m.weather); m.town = "Lantern Bay".into(); m.jobs.clear(); m.act(Act::Weather); assert!(m.weather && m.jobs == [Job::Daily]); show(&mut m); m.scroll_to_end(); show(&mut m); m.cv.png(&out().join("weather settings.png")); m.act(Act::Town); assert!(m.naming.is_some());
}
/// A program is carried out of the menu: what goes along, and that letting go outside is no click.
#[test]
fn onto_the_taskbar_by_the_right_button() {
    // The little menu is shut first: a click on it isn't one on what lies behind.
    let right = |m: &mut Menu, x: i32, y: i32| { m.right(1, 1); show(m); m.right(x, y); };
    for look in crate::menu::Look::ALL { for has in [None, Some(false), Some(true)] { for where_ in 0..3 {
        let mut m = made(1.0); m.look = look; m.bar_has = has; match where_ { 1 => m.act(Act::Go(View::All)), 2 => typed(&mut m, "har"), _ => {} } show(&mut m);
        let Some((x, y)) = (0..80).flat_map(|i| [Act::Pin(i), Act::App(i), Act::Row(i)]).find_map(|a| { let r = m.spot_of(&a)?; let (x, y) = (r.x + r.w / 2, r.y + r.h / 2); right(&mut m, x, y); m.cv.told = Some(vec![]); show(&mut m); let t = m.cv.told.take().unwrap(); t.iter().any(|t| ["Pin", "Unpin", "Pin to Start", "Unpin from Start"].contains(&t.1.as_str())).then_some((x, y)).filter(|_| m.spot_of(&Act::Item(0)).is_some()) }) else { panic!("{look:?} {where_}: no program") };
        right(&mut m, x, y); m.cv.told = Some(vec![]); show(&mut m); let t = m.cv.told.take().unwrap(); let said = |s: &str| t.iter().any(|t| t.1 == s);
        assert!(said("Pin to taskbar") == (has == Some(false)) && said("Unpin from taskbar") == (has == Some(true)), "{look:?} {where_} {has:?}: {t:?}"); assert_eq!(has.is_none(), said("Pin") || said("Unpin"), "{t:?}");
        let Some(on) = has else { continue }; m.jobs.clear(); let n = (0..30).find(|n| { right(&mut m, x, y); m.jobs.clear(); show(&mut m); m.spot_of(&Act::Item(*n)).is_some() && { m.act(Act::Item(*n)); m.jobs.iter().any(|j| matches!(j, Job::OnBar(..))) } }); assert!(n.is_some()); assert!(matches!(&m.jobs[..], [Job::OnBar(b, k, n)] if *b != on && !k.is_empty() && !n.is_empty()), "{:?}", m.jobs.len());
    } } }
}
#[test]
fn carried_out_of_the_menu() {
    let mid = |m: &mut Menu, a: &Act| { show(m); let r = m.spot_of(a).unwrap_or_else(|| panic!("{a:?} isn't there")); (r.x + r.w / 2, r.y + r.h / 2) }; let starts = |m: &Menu| m.jobs.iter().filter(|j| matches!(j, Job::Start { .. })).count();
    // One of the pinned ones: inside it only moves, outside it goes along, and the pinned ones stay as they are.
    let mut m = made(1.0); let was = m.pins.clone(); let (x, y) = mid(&mut m, &Act::Pin(3)); m.press(x, y); assert!(m.carried().is_none()); m.moved(x + 3, y); assert!(m.carried().is_none(), "not far enough to be meant"); m.moved(x + 20, y); let c = m.carried().unwrap(); assert!(c.pin && c.key == "k3" && c.name == NAMES[3] && c.about == r"C:\made up\3.exe" && c.pic.is_some());
    assert!(m.moved(-50, 5000), "it leaves the picture of the menu"); assert!(!m.moved(-60, 5000), "and then nothing is drawn again"); m.release(-60, 5000); assert!(m.carried().is_none() && m.pins == was && starts(&m) == 0);
    // In the list of all, with a Store's one: about it is its name in Windows' list.
    let mut m = made(1.0); m.act(Act::Go(View::All)); show(&mut m); let row = (0..60).find(|i| m.spot_of(&Act::Row(*i)).is_some() && { let r = m.spot_of(&Act::Row(*i)).unwrap(); let (x, y) = (r.x + r.w / 2, r.y + r.h / 2); m.press(x, y); m.moved(x + 30, y); let s = m.carried().is_some_and(|c| c.about.starts_with("shell:AppsFolder\\x!")); m.lost(); s }).expect("a Store's one"); let (x, y) = mid(&mut m, &Act::Row(row));
    m.press(x, y); m.moved(x + 30, y); assert!(!m.carried().unwrap().pin); m.moved(x, -400); m.release(x, -400); assert_eq!(starts(&m), 0); m.press(x, y); m.moved(x, -400); m.moved(x, y); m.release(x, y); assert_eq!(starts(&m), 0, "it was outside: brought back it is no click");
    m.press(x, y); m.moved(x + 12, y); m.release(x + 12, y); assert_eq!(starts(&m), 1, "a hand that shakes still clicks");
    // Found by typing, and in the narrow list. Taken back with Esc, or by Windows, nothing happens.
    let mut m = made(1.0); typed(&mut m, "har"); let i = m.sel.unwrap(); let (x, y) = mid(&mut m, &Act::Row(i)); m.press(x, y); m.moved(x + 30, y); assert!(m.carried().is_some()); m.lost(); assert!(m.carried().is_none()); m.release(-9, -9); assert_eq!(starts(&m), 0);
    let mut m = made(1.0); m.look = crate::menu::Look::Seven; show(&mut m); let i = (0..30).find(|i| m.spot_of(&Act::App(*i)).is_some()); if let Some(i) = i { let (x, y) = mid(&mut m, &Act::App(i)); m.press(x, y); m.moved(x + 30, y); assert_eq!(m.carried().unwrap().key, m.apps[i].key); }
    // What is no program isn't carried.
    let mut m = made(1.0); let (x, y) = mid(&mut m, &Act::Go(View::Set)); m.press(x, y); m.moved(x - 60, y); assert!(m.carried().is_none());
}
/// Windows' own Recycle Bin: found under its names in every language, pinned like a program, and never emptied without a yes.
#[test]
fn the_bin_is_found_and_asks_first() {
    use crate::apps; let with_bin = || { let mut m = made(1.0); let mut v = m.apps.clone(); v.push(apps::bin()); m.set_apps(v); m };
    for (l, asks) in [(Lang::En, ["recycle", "trash", "bin"]), (Lang::De, ["papierkorb", "müll", "recycle bin"]), (Lang::Es, ["papelera", "basura", "trash"]), (Lang::Ja, ["ごみ箱", "ゴミ箱", "recycle"]), (Lang::Ko, ["휴지통", "쓰레기통", "bin"]), (Lang::Ru, ["корзина", "мусор", "recycle"]), (Lang::Zh, ["回收站", "垃圾桶", "trash"])] {
        words::choose(Some(l)); for a in asks { let mut m = with_bin(); typed(&mut m, a); let i = m.line_of(apps::BIN); assert!(i.is_some(), "{l:?} {a}"); }
    }
    words::choose(Some(Lang::En)); let mut m = with_bin(); typed(&mut m, "recycle bin"); m.key(Key::Enter, Mods::default()); assert!(matches!(&m.jobs[..], [.., Job::Start { key, how: How::Shell(s), admin: false }] if key == apps::BIN && s == apps::BIN), "Enter opens it");
    for look in crate::menu::Look::ALL {
        let mut m = with_bin(); m.look = look; m.bar_has = Some(false); typed(&mut m, "recycle bin"); let i = m.line_of(apps::BIN).unwrap();
        m.cv.told = Some(vec![]); right(&mut m, Act::Row(i)); let t = m.cv.told.take().unwrap(); let said = |s: &str| t.iter().any(|t| t.1 == s); for s in ["Open", "Pin to Start", "Pin to taskbar", "Empty…", "Shortcut on the desktop"] { assert!(said(s), "{look:?}: no {s} in {t:?}"); } for s in ["Run as administrator", "Show its folder", "Uninstall in Windows' settings", "Uninstall with Shimatsu", "Copy its path"] { assert!(!said(s), "{look:?}: {s}"); }
        let empty = |m: &mut Menu| { let n = (0..lines(m)).find(|n| { m.right(1, 1); show(m); right(m, Act::Row(i)); m.act(Act::Item(*n)); show(m); m.spot_of(&Act::Yes).is_some() }); assert!(n.is_some(), "{look:?}: nothing asks"); m.jobs.clear(); };
        empty(&mut m); m.key(Key::Enter, Mods::default()); show(&mut m); assert!(m.jobs.is_empty() && m.spot_of(&Act::Yes).is_none(), "Enter alone empties nothing");
        m.right(1, 1); show(&mut m); right(&mut m, Act::Row(i)); empty(&mut m); click(&mut m, Act::No); assert!(m.jobs.is_empty()); m.right(1, 1); show(&mut m); right(&mut m, Act::Row(i)); empty(&mut m); click(&mut m, Act::Yes); assert_eq!(m.jobs, [Job::Hide, Job::Power(Power::Bin)]);
    }
    // After a no the little menu works as before.
    let mut m = with_bin(); m.bar_has = Some(false); typed(&mut m, "recycle bin"); let i = m.line_of(apps::BIN).unwrap(); let at = |m: &mut Menu, s: &str| { right(m, Act::Row(i)); m.cv.told = Some(vec![]); show(m); let t = m.cv.told.take().unwrap(); let n = (0..lines(m)).find(|n| { let r = m.spot_of(&Act::Item(*n)).unwrap(); t.iter().any(|t| t.1 == s && r.has(t.0.x, t.0.y + t.0.h / 2)) }); click(m, Act::Item(n.unwrap_or_else(|| panic!("{s} in {t:?}")))); };
    at(&mut m, "Empty…"); click(&mut m, Act::No); at(&mut m, "Pin to Start"); assert!(m.pins.iter().any(|p| p.key == apps::BIN), "pinned after a no");
    // Pinned in one language, called by its name in the next. And what is kept for the next start knows its names too.
    let mut m = with_bin(); m.pins.push(Pin { key: apps::BIN.into(), name: "Windows' Recycle Bin".into(), group: String::new() }); m.act(Act::Speak(Some(Lang::De))); assert_eq!(m.pins.last().unwrap().name, "Papierkorb von Windows"); assert!(m.apps.iter().any(|a| a.name == "Papierkorb von Windows"));
    let d = crate::home(); apps::keep(&d, &m.apps); assert!(apps::kept(&d).iter().any(|a| a.key == apps::BIN && a.plain.contains("trash"))); let b = crate::who::app(apps::BIN, "old name").unwrap(); assert_eq!((b.name.as_str(), b.how), ("Papierkorb von Windows", How::Shell(apps::BIN.into()))); words::choose(Some(Lang::En));
}
/// A program that stands in no Start menu: pinned from its file, by the menu or by another program of ours, and taken off again.
#[test]
fn a_file_that_runs_is_pinned() {
    use crate::apps;
    for (p, yes) in [(r"D:\Tools\Anchor.exe", true), (r"D:\Tools\a.BAT", true), (r"D:\Tools\a.cmd", true), (r"\\made-up\share\a.lnk", true), (r"D:\Tools\a.msi", false), (r"D:\Tools\a.txt", false), (r"D:\Tools\exe", false), ("Anchor.exe", false), ("", false), ("D:\\a\tb.exe", false), ("D:\\a\nb.exe", false)] { assert_eq!(apps::runs(p), yes, "{p:?}"); }
    let files = [("Harbour.exe", r"D:\Tools", false), ("Harbour.bat", r"D:\Tools", false), ("Harbour notes.txt", r"D:\Tools", false), ("Harbour.exe", r"D:\Folders", true)]; let p = r"D:\Tools\Harbour.exe";
    let open = |bar: Option<bool>| { let mut m = made(1.0); near(&mut m); m.bar_has = bar; typed(&mut m, "har"); answer(&mut m, &files, 4, Is::Ready); m }; let row = |m: &Menu, n: usize| m.rows().iter().position(|r| matches!(r, Row::File(f) if *f == n)).unwrap();
    let said = |m: &mut Menu| { m.cv.told = Some(vec![]); show(m); m.cv.told.take().unwrap().into_iter().map(|t| t.1).collect::<Vec<String>>() }; let click_on = |m: &mut Menu, s: &str| { let n = said(m).iter().position(|t| t == s).unwrap_or_else(|| panic!("no {s}")); let _ = n; let before = m.pins.len(); for i in 0..lines(m) { let mut t = vec![]; let r = m.spot_of(&Act::Item(i)).unwrap(); m.cv.told = Some(vec![]); show(m); for x in m.cv.told.take().unwrap() { if x.0.y >= r.y && x.0.y < r.y + r.h && x.0.x >= r.x && x.0.x < r.x + r.w { t.push(x.1); } } if t.iter().any(|x| x == s) { m.jobs.clear(); click(m, Act::Item(i)); return before; } } panic!("no line {s}") };
    // Only what runs can be pinned: no text, and no folder that is called like a program.
    for (n, yes) in [(0, true), (1, true), (2, false), (3, false)] { let mut m = open(Some(false)); let i = row(&m, n); right(&mut m, Act::Row(i)); let t = said(&mut m); assert_eq!(t.iter().any(|x| x == "Pin to Start") && t.iter().any(|x| x == "Pin to taskbar"), yes, "{n}: {t:?}"); if n == 0 { m.cv.png(&out().join("a file that runs.png")); } }
    let mut m = open(Some(false)); let i = row(&m, 0); right(&mut m, Act::Row(i)); let before = click_on(&mut m, "Pin to Start"); assert!(m.pins.len() == before + 1 && m.pins.last().unwrap().key == p && m.pins.last().unwrap().name == "Harbour" && matches!(&m.jobs[..], [Job::Pins(_)]), "{:?}", m.jobs); assert!(said(&mut m).iter().any(|t| t == "Harbour is pinned."));
    right(&mut m, Act::Row(i)); assert!(said(&mut m).iter().any(|t| t == "Unpin from Start")); click_on(&mut m, "Unpin from Start"); assert!(m.pins.len() == before && !m.has_file(p));
    right(&mut m, Act::Row(i)); click_on(&mut m, "Pin to taskbar"); assert!(matches!(&m.jobs[..], [Job::OnBar(true, k, n)] if k == p && n == "Harbour"), "{:?}", m.jobs);
    // With the keys too. And at home it stands there and starts.
    let ctrl = Mods { ctrl: true, shift: false }; let mut m = open(None); m.sel = Some(row(&m, 0)); m.key(Key::Letter('P'), ctrl); assert!(m.has_file(p)); m.key(Key::Letter('P'), ctrl); assert!(!m.has_file(p)); m.sel = Some(row(&m, 2)); let n = m.pins.len(); m.key(Key::Letter('P'), ctrl); assert_eq!(m.pins.len(), n);
    m.pin_file(p, true); m.pin_file(p, true); m.pin_file(r"d:\tools\HARBOUR.exe", true); assert_eq!(m.pins.len(), n + 1, "never twice"); m.fresh(); m.jobs.clear(); m.act(Act::Pin(n)); assert!(matches!(&m.jobs[..], [Job::Start { key, how: How::Direct { exe, .. }, admin: false }] if key == p && exe == p), "{:?}", m.jobs);
    // One that has an entry in the Start menu is pinned as that, with its name, and known as pinned however it got there.
    let mut m = made(1.0); let n = m.pins.len(); assert!(m.pins.iter().any(|p| p.key == "k3") && m.has_file(r"C:\made up\3.exe")); m.pin_file(r"C:\made up\3.exe", true); assert_eq!(m.pins.len(), n); m.pin_file(r"C:\MADE UP\3.exe", false); assert!(m.pins.len() == n - 1 && m.pins.iter().all(|p| p.key != "k3")); m.pin_file(r"C:\made up\3.exe", true); assert!(m.pins.last().unwrap().key == "k3" && m.pins.last().unwrap().name == NAMES[3]);
    // The list of all programs is looked at again: it is still itself, and stands in no list of the Start menu.
    let d = std::env::temp_dir().join(format!("noren file {}", std::process::id())); std::fs::create_dir_all(&d).unwrap(); let f = d.join("Lantern tool.exe"); std::fs::write(&f, b"made up").unwrap(); let key = f.to_string_lossy().into_owned(); let pins = vec![apps::Pin { key: key.clone(), name: "Lantern tool".into(), group: String::new() }];
    let v = apps::scan(&[], &pins); let a = v.iter().find(|a| a.key == key).expect("it is there"); assert!(a.loose && a.name == "Lantern tool" && matches!(&a.how, How::Direct { exe, .. } if *exe == key)); std::fs::remove_file(&f).unwrap(); assert!(apps::scan(&[], &pins).iter().all(|a| a.key != key));
}

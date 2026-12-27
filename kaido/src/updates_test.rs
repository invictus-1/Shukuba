use super::*;
use crate::safe_test::ground;

fn there(v: &str) -> Release { let u = |e: &str| format!("https://github.com/{}/releases/download/v{v}/Kaido-Setup-{v}.exe{e}", update::REPO); Release { version: v.into(), notes: String::new(), page: format!("https://github.com/{}/releases/tag/v{v}", update::REPO), setup: Some((format!("Kaido-Setup-{v}.exe"), u(""))), sig: Some(u(".sig")) } }
/// Nothing here ever goes online: what comes back is made up.
#[test]
fn a_newer_one_is_only_told() {
    let (_g, d) = ground("Updates"); let out = d.parent().unwrap().parent().unwrap().join("shots"); std::fs::create_dir_all(&out).unwrap(); std::fs::create_dir_all(crate::bin::home()).unwrap(); let none = Mods::default(); let mut a = App::new(Arc::new(|| {}), 1.0); a.cv.told = Some(vec![]);
    let has = |a: &mut App, s: &str| { a.draw(1000, 700); a.cv.told.as_ref().unwrap().iter().any(|t| t.1.contains(s)) }; let can = |a: &mut App, n: Now| { a.draw(1000, 700); a.hits.iter().any(|h| h.1 == Act::Update(n)) };
    // Nobody touched it: nothing is asked, however often it is drawn. The first click of the day asks, the second doesn't.
    for _ in 0..5 { a.draw(1000, 700); a.news(); } assert_eq!(a.updates.asked, 0); a.updates.made_up = Some(Up::Fresh); a.press(500, 400, none, false); a.release(); a.key(Key::Down, none); a.news(); assert_eq!(a.updates.asked, 1); assert!(a.said.is_none() && !a.newer());
    a.updates.seen = None; a.key(Key::Down, none); assert_eq!(a.updates.asked, 1); // the same day
    // A day later, and there is one. It says so once, and nothing was downloaded.
    let ago = || std::fs::write(asked_file(), (unix() - 90_000).to_string()).unwrap(); ago(); a.updates.seen = None; a.updates.made_up = Some(Up::Newer(there("99.0.0"))); a.key(Key::Down, none); assert!(a.news()); assert!(a.newer() && a.updates.asked == 2 && a.said.as_ref().unwrap().0.contains("99.0.0")); a.cv.png(&out.join("g0 told.png"));
    a.act(Act::SettingsAt(like::Part::Updates), none); assert!(has(&mut a, "Kaidō 99.0.0 is there.") && can(&mut a, Now::Get) && can(&mut a, Now::News)); a.cv.png(&out.join("g1 newer.png")); a.updates.made_up = Some(Up::Failed(Fail::Unsigned, Some(there("99.0.0")))); a.act(Act::Update(Now::Get), none); assert!(has(&mut a, "being downloaded") && !can(&mut a, Now::Get)); a.news(); assert!(has(&mut a, "isn't Kaidō's own setup") && can(&mut a, Now::Get)); a.cv.png(&out.join("g2 not ours.png"));
    a.act(Act::Update(Now::Licences), none); let s = std::fs::read_to_string(crate::bin::home().join("Licences.txt")).unwrap(); assert!(s.contains("GNU GENERAL PUBLIC LICENSE") && s.contains("minisign-verify") && s.contains("HashLib4CPP") && s.contains("IBM Corp"));
    // Without internet the daily look stays silent, a click doesn't. Switched off, it never looks.
    a.updates.up = Up::Idle; a.said = None; ago(); a.updates.seen = None; a.updates.made_up = Some(Up::Failed(Fail::Reach, None)); a.key(Key::Down, none); a.news(); assert!(a.said.is_none() && matches!(a.updates.up, Up::Idle)); a.updates.made_up = Some(Up::Failed(Fail::Reach, None)); a.act(Act::Update(Now::Check), none); a.news(); assert!(has(&mut a, "couldn't be reached")); let n = a.updates.asked; like::set(K::Daily, 1); ago(); a.updates.seen = None; a.key(Key::Down, none); assert_eq!(a.updates.asked, n); like::set(K::Daily, 0);
    for f in [Fail::Limit, Fail::Http(500), Fail::Answer, Fail::Sent, Fail::Big, Fail::NoSetup, Fail::NotNewer, Fail::Save, Fail::Open] { a.updates.up = Up::Failed(f, None); a.draw(1000, 700); assert!(!why(f).is_empty()); } a.work.end(); a.pics.end();
}

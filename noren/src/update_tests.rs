// SPDX-License-Identifier: GPL-3.0-only

//! Made-up releases only. Nothing here goes online.
use super::*;
const WHO: Who = Who { app: "Noren", setup: "Noren-Setup-", version: "2.3.4" };

fn answer(tag: &str, assets: &[(&str, &str)]) -> String {
    let a: Vec<String> = assets.iter().map(|(n, u)| format!(r#"{{"name":"{n}","browser_download_url":"{u}","size":4000000,"uploader":{{"login":"x"}}}}"#)).collect();
    format!(r###"{{"tag_name":"{tag}","name":"Noren {tag}","draft":false,"prerelease":false,"id":12,"html_url":"https://github.com/invictus-1/Shukuba/releases/tag/{tag}","body":"## What's new\r\n- The list is there at once — \"quick\"\r\n- 始末 😀","assets":[{}]}}"###, a.join(","))
}
const DL: &str = "https://github.com/invictus-1/Shukuba/releases/download";

#[test]
fn a_made_up_release_is_read() {
    let t = answer("v9.0.0", &[("Noren-Setup-9.0.0.exe", &format!("{DL}/v9.0.0/Noren-Setup-9.0.0.exe")), ("Noren-Setup-9.0.0.exe.sig", &format!("{DL}/v9.0.0/Noren-Setup-9.0.0.exe.sig")), ("Noren-Portable-9.0.0.exe", &format!("{DL}/v9.0.0/Noren-Portable-9.0.0.exe"))]);
    let r = release_of(&WHO, t.as_bytes()).unwrap();
    assert_eq!(r.version, "9.0.0");
    assert!(r.newer(&WHO));
    assert_eq!(r.notes, "## What's new\n- The list is there at once — \"quick\"\n- 始末 😀");
    assert_eq!(r.setup.as_ref().unwrap().0, "Noren-Setup-9.0.0.exe");
    assert!(r.sig.as_ref().unwrap().ends_with(".exe.sig"));
    assert_eq!(r.page, "https://github.com/invictus-1/Shukuba/releases/tag/v9.0.0");
    // This version itself, and an older one, are nothing new.
    assert!(!release_of(&WHO, answer(&format!("v{}", WHO.version), &[]).as_bytes()).unwrap().newer(&WHO));
    assert!(!release_of(&WHO, answer("v1.0.0", &[]).as_bytes()).unwrap().newer(&WHO));
}
/// A setup from anywhere but Noren's own releases is left out, and a page elsewhere isn't opened.
#[test]
fn downloads_only_from_our_own_releases() {
    for bad in ["https://evil.example/invictus-1/Shukuba/releases/download/v9/Noren-Setup-9.0.0.exe", "http://github.com/invictus-1/Shukuba/releases/download/v9/Noren-Setup-9.0.0.exe",
        "https://github.com/someone/Shukuba/releases/download/v9/Noren-Setup-9.0.0.exe", "https://github.com/invictus-1/Shukuba/releases/download/v9/../../x/Noren-Setup-9.0.0.exe",
        "https://github.com:8443/invictus-1/Shukuba/releases/download/v9/Noren-Setup-9.0.0.exe", "https://user@github.com/invictus-1/Shukuba/releases/download/v9/Noren-Setup-9.0.0.exe",
        "https://github.com/invictus-1/Shukuba/releases/download/v9/%2e%2e/Noren-Setup-9.0.0.exe", "https://github.com.evil.example/invictus-1/Shukuba/releases/download/v9/Noren-Setup-9.0.0.exe"] {
        assert!(!download_ok(bad), "{bad}");
        let r = release_of(&WHO, answer("v9.0.0", &[("Noren-Setup-9.0.0.exe", bad)]).as_bytes()).unwrap();
        assert!(r.setup.is_none(), "{bad}");
    }
    assert!(download_ok(&format!("{DL}/v9.0.0/Noren-Setup-9.0.0.exe")));
    let t = answer("v9.0.0", &[]).replace("https://github.com/invictus-1/Shukuba/releases/tag/v9.0.0", "https://evil.example/");
    assert_eq!(release_of(&WHO, t.as_bytes()).unwrap().page, "https://github.com/invictus-1/Shukuba/releases/latest");
    for hop in ["https://objects.githubusercontent.com/x", "https://release-assets.githubusercontent.com/x?y=1", "https://api.github.com/repos"] { assert!(hop_ok(hop), "{hop}"); }
    for hop in ["http://objects.githubusercontent.com/x", "https://githubusercontent.com.evil.example/x", "https://evil.example/github.com", "https://xgithub.com/"] { assert!(!hop_ok(hop), "{hop}"); }
}
/// One release has the setups of both. Each program finds its own, however they are sorted, and never takes the other's.
#[test]
fn each_finds_its_own() {
    let kaido = Who { app: "Kaido", setup: "Kaido-Setup-", version: "2.3.4" }; let n: Vec<String> = ["Noren-Setup-9.0.0.exe", "Kaido-Setup-9.0.0.exe", "Noren-Setup-9.0.0.exe.sig", "Kaido-Setup-9.0.0.exe.sig"].map(String::from).into(); let u: Vec<String> = n.iter().map(|n| format!("{DL}/v9.0.0/{n}")).collect();
    for turn in 0..4 { let mut a: Vec<(&str, &str)> = n.iter().zip(&u).map(|(a, b)| (a.as_str(), b.as_str())).collect(); a.rotate_left(turn); let t = answer("v9.0.0", &a); for w in [&WHO, &kaido] { let r = release_of(w, t.as_bytes()).unwrap(); let (name, url) = r.setup.unwrap(); assert!(name.starts_with(w.setup) && url.contains(w.setup) && r.sig.unwrap().contains(w.setup)); } }
    assert!(newer_setup(&kaido, "Kaido-Setup-9.0.0.exe") && !newer_setup(&kaido, "Noren-Setup-9.0.0.exe"));
}
#[test]
fn odd_answers_are_no_release() {
    for t in ["", "{", "[]", r#"{"tag_name":5}"#, r#"{"tag_name":"v1","body":"\x"}"#, "{\"tag_name\":\"v1\",\"body\":\"a\nb\"}", r#"{"tag_name":"v1"} x"#] { assert!(release_of(&WHO, t.as_bytes()).is_none(), "{t}"); }
    let deep = "[".repeat(10_000);
    assert!(json(deep.as_bytes()).is_none());
    assert_eq!(release_of(&WHO, br#"{"tag_name":"v2.0.0","assets":null,"body":null}"#).unwrap().version, "2.0.0");
}
#[test]
fn versions_compare_as_numbers() {
    assert!(parse("v1.10.0") > parse("1.9.9"));
    assert_eq!(parse("1.2.0-beta"), (1, 2, 0));
    assert_eq!(parse("nonsense"), (0, 0, 0));
    assert!(newer_setup(&WHO, "Noren-Setup-99.0.0.exe"));
    for n in ["99.extra", "99.0.0.1", r"99.0.0-\part", "99.0.0:other", "99.0.0/other"] {
        assert!(!newer_setup(&WHO, &format!("Noren-Setup-{n}.exe")));
    }
    for n in ["Noren-Setup-1.0.0.exe", &format!("Noren-Setup-{}.exe", WHO.version), "Noren-Portable-99.0.0.exe", "Gazou-Setup-99.0.0.exe", "Noren-Setup-99.0.0.exe.sig"] { assert!(!newer_setup(&WHO, n), "{n}"); }
}
/// The real key's other half isn't here, and a real setup would make this file large. So: what isn't signed is refused, whatever it says.
#[test]
fn unsigned_is_refused() {
    assert_eq!(base64("aGVsbG8=").unwrap(), b"hello"); assert_eq!(base64("aGVsbG8hIQ==").unwrap(), b"hello!!"); assert!(base64("a$==").is_none());
    assert!(minisign_verify::PublicKey::decode(KEY).is_ok());
    for sig in [&b"bm9uc2Vuc2U="[..], b"", b"\xff\xff"] { assert_eq!(keep(&WHO, b"setup", sig.to_vec(), "Noren-Setup-99.0.0.exe", &std::env::temp_dir()).unwrap_err(), Fail::Unsigned); }
    let none = Release { version: "99.0.0".into(), ..Release::default() }; assert_eq!(fetch(&WHO, &none, &std::env::temp_dir()).unwrap_err(), Fail::NoSetup);
    let away = Release { setup: Some(("Noren-Setup-99.0.0.exe".into(), "https://evil.example/x".into())), sig: Some("https://evil.example/y".into()), ..none }; assert_eq!(fetch(&WHO, &away, &std::env::temp_dir()).unwrap_err(), Fail::Sent);
}
#[test]
fn once_a_day_at_most() {
    let day = 24 * 3600;
    assert!(due(true, 0, 1_800_000_000));
    assert!(!due(true, 1_800_000_000, 1_800_000_000 + day - 1));
    assert!(due(true, 1_800_000_000, 1_800_000_000 + day));
    assert!(!due(false, 0, 1_800_000_000));
    // The clock went back: asked again rather than never.
    assert!(due(true, 1_900_000_000, 1_800_000_000));
}
#[test]
fn only_old_setups_of_updates_are_swept() {
    use std::{fs, time::Duration};
    let tmp = std::env::temp_dir().join(format!("noren sweep {}", std::process::id()));
    let put = |d: &str, files: &[&str]| { let d = tmp.join(d); fs::create_dir_all(&d).unwrap(); for f in files { fs::write(d.join(f), "x").unwrap(); } };
    put("noren-update-12-0", &["Noren-Setup-1.4.0.exe"]);
    put("noren-update-12-1", &[]);
    let stay = ["noren-update-12-2", "noren-update-12-3", "noren-update-x-0", "noren-update-12", "other"];
    put(stay[0], &["Noren-Setup-1.4.0.exe", "notes.txt"]);
    put(stay[1], &["notes.txt"]);
    for s in &stay[2..] { put(s, &["Noren-Setup-1.4.0.exe"]); }
    sweep(&WHO, &tmp, Duration::from_secs(3600));
    assert_eq!(fs::read_dir(&tmp).unwrap().count(), 7, "all of them are fresh");
    std::thread::sleep(Duration::from_millis(30));
    sweep(&WHO, &tmp, Duration::from_millis(1));
    let mut left: Vec<String> = fs::read_dir(&tmp).unwrap().map(|e| e.unwrap().file_name().into_string().unwrap()).collect();
    left.sort();
    let mut want = stay.map(String::from);
    want.sort();
    assert_eq!(left, want);
    assert!(tmp.join(stay[0]).join("Noren-Setup-1.4.0.exe").exists());
    fs::remove_dir_all(tmp).unwrap();
}

#[test]
fn a_substituted_file_is_never_ready() {
    let fake = Receipt { who: WHO, path: std::env::current_exe().unwrap(), signature: vec![3, 4] };
    assert!(fake.checked().is_none());
    assert!(hold_dirs(std::path::Path::new("relative")).is_err());
}


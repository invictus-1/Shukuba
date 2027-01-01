//! The weather beside the clock, for one place that somebody names. Off until then: before that nothing here talks to the internet.
//!
//! It asks Open-Meteo, as Tenki does, with no key and no account: once for the place when it is named, and then every half hour for its weather. What goes there
//! is the name as it was typed, afterwards its rounded position, and the word "Noren". Nothing else, and to nobody else.
use crate::{home, signs, update::{json, J}, words::{lang, tr}};
use std::{sync::{atomic::{AtomicBool, Ordering::*}, mpsc, Mutex, OnceLock}, time::{Duration, Instant}};
use windows_sys::Win32::{Globalization::*, Networking::WinHttp::*};

const FIND: &str = "geocoding-api.open-meteo.com"; const ASK: &str = "api.open-meteo.com";
/// How often it asks, how soon again if there was no answer, and how long an old answer still counts.
const EVERY: Duration = Duration::from_secs(1800); const AGAIN: Duration = Duration::from_secs(300); const OLD: Duration = Duration::from_secs(3 * 3600);
#[derive(Clone, PartialEq, Debug)]
pub struct Place { pub name: String, /** In hundredths of a degree: about a kilometre is enough. */ lat: i32, lon: i32 }
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind { Clear, Some, Clouds, Fog, Rain, Snow, Storm }
#[derive(Clone, PartialEq, Debug)]
pub struct Sky { pub place: String, pub warm: i32, pub kind: Kind, pub day: bool }
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Fail { Reach, Answer, /** No place is called that. */ Nowhere }

// ---- the place ----

fn file() -> std::path::PathBuf { home().join("weather.txt") }
fn line(p: &Place) -> String { format!("{}\t{}\t{}\n", p.name.replace(['\t', '\n', '\r'], " "), p.lat, p.lon) }
fn of(s: &str) -> Option<Place> { let mut v = s.lines().next()?.split('\t'); let p = Place { name: v.next()?.into(), lat: v.next()?.trim().parse().ok()?, lon: v.next()?.trim().parse().ok()? }; (!p.name.is_empty() && p.lat.abs() <= 9000 && p.lon.abs() <= 18000).then_some(p) }
pub fn place() -> Option<Place> { of(&std::fs::read_to_string(file()).ok()?) }
pub fn keep(p: &Place) -> bool { std::fs::write(file(), line(p)).is_ok() }
/// Looks for a place by its name. Only on a click of somebody who just typed it.
pub fn find(name: &str) -> Result<Place, Fail> { let q = format!("/v1/search?name={}&count=1&format=json&language={}", quoted(name.trim()), &lang().locale()[..2]); found(&get(FIND, &q)?) }
fn found(b: &[u8]) -> Result<Place, Fail> { let j = json(b).ok_or(Fail::Answer)?; let Some(J::List(v)) = j.get("results") else { return Err(Fail::Nowhere) }; let r = v.first().ok_or(Fail::Nowhere)?; let at = |k| num(r, k).map(|x| (x * 100.0).round() as i32).ok_or(Fail::Answer); of(&line(&Place { name: r.str("name").ok_or(Fail::Answer)?.chars().take(60).collect(), lat: at("latitude")?, lon: at("longitude")? })).ok_or(Fail::Answer) }

// ---- its weather ----

fn num(j: &J, k: &str) -> Option<f64> { if let Some(J::Num(n)) = j.get(k) { Some(*n) } else { None } }
fn address(p: &Place, hot: bool) -> String { let d = |v: i32| format!("{}{}.{:02}", if v < 0 { "-" } else { "" }, v.abs() / 100, v.abs() % 100); format!("/v1/forecast?latitude={}&longitude={}&current=temperature_2m,weather_code,is_day{}", d(p.lat), d(p.lon), if hot { "&temperature_unit=fahrenheit" } else { "" }) }
fn sky(p: &Place, b: &[u8]) -> Result<Sky, Fail> { let j = json(b).ok_or(Fail::Answer)?; let c = j.get("current").ok_or(Fail::Answer)?; let n = |k| num(c, k).ok_or(Fail::Answer); Ok(Sky { place: p.name.clone(), warm: n("temperature_2m")?.round() as i32, kind: kind(n("weather_code")? as u32), day: n("is_day")? != 0.0 }) }
/// The numbers weather services have agreed on.
fn kind(code: u32) -> Kind { match code { 0 | 1 => Kind::Clear, 2 => Kind::Some, 45 | 48 => Kind::Fog, 71..=77 | 85 | 86 => Kind::Snow, 51..=67 | 80..=82 => Kind::Rain, 95..=99 => Kind::Storm, _ => Kind::Clouds } }
impl Sky {
    pub fn degrees(&self) -> String { format!("{}°", self.warm).replace('-', "−") }
    pub fn words(&self) -> &'static str { match self.kind { Kind::Clear => tr("Clear||weather"), Kind::Some => tr("Some clouds||weather"), Kind::Clouds => tr("Cloudy||weather"), Kind::Fog => tr("Fog||weather"), Kind::Rain => tr("Rain||weather"), Kind::Snow => tr("Snow||weather"), Kind::Storm => tr("Thunderstorm||weather") } }
    pub fn line(&self) -> String { format!("{}, {}, {}", self.place, self.degrees(), self.words()) }
    pub fn picture(&self) -> &'static str { match (self.kind, self.day) { (Kind::Clear, true) => SUN, (Kind::Clear, false) => crate::sign::MOON, (Kind::Some, true) => HALF, (Kind::Some, false) | (Kind::Clouds, _) => CLOUD, (Kind::Fog, _) => FOG, (Kind::Rain, _) => RAIN, (Kind::Snow, _) => SNOW, (Kind::Storm, _) => STORM } }
}
const SUN: &str = "M12 8a4 4 0 1 0 0 8 4 4 0 0 0 0-8zM12 2v2.500M12 19.500V22M2 12h2.500M19.500 12H22M5 5l1.700 1.700M17.300 17.300 19 19M19 5l-1.700 1.700M6.700 17.300 5 19";
const CLOUD: &str = "M7 18a4 4 0 0 1 0-8 5.500 5.500 0 0 1 10.500 1.500A3.300 3.300 0 0 1 17.500 18z";
const HALF: &str = "M8 19a3.500 3.500 0 0 1 0-7 4.800 4.800 0 0 1 9.200 1.300A2.900 2.900 0 0 1 17.500 19zM12 5a4 4 0 0 1 6 5M13 1.500v1M19.500 4l-.7.700M22 9.500h-1M6.500 4l.7.700";
const FOG: &str = "M7 13a3.500 3.500 0 0 1 0-7 5 5 0 0 1 9.500 1.500A2.800 2.800 0 0 1 17 13zM4 17h16M7 21h10";
const RAIN: &str = "M7 14a4 4 0 0 1 0-8 5.500 5.500 0 0 1 10.500 1.500A3.300 3.300 0 0 1 17.500 14zM8 17l-1 4M12.500 17l-1 4M17 17l-1 4";
const SNOW: &str = "M7 14a4 4 0 0 1 0-8 5.500 5.500 0 0 1 10.500 1.500A3.300 3.300 0 0 1 17.500 14zM8 18v.01M12 18v.01M16 18v.01M10 21v.01M14 21v.01";
const STORM: &str = "M7 14a4 4 0 0 1 0-8 5.500 5.500 0 0 1 10.500 1.500A3.300 3.300 0 0 1 17.500 14zM13 14l-3 4h4l-2.500 4";

// ---- asking ----

static IS: Mutex<Option<Sky>> = Mutex::new(None); static ON: AtomicBool = AtomicBool::new(false); static TO: OnceLock<mpsc::Sender<()>> = OnceLock::new();
pub fn now() -> Option<Sky> { IS.lock().unwrap_or_else(|e| e.into_inner()).clone() }
/// The switch, as the settings say. Also after another place was named.
pub fn want(on: bool) { let was = ON.swap(on, SeqCst); if !on && !was { return; } let t = TO.get_or_init(|| { let (tx, rx) = mpsc::channel(); std::thread::spawn(move || listen(rx)); tx }); let _ = t.send(()); }
fn listen(rx: mpsc::Receiver<()>) {
    let mut last: Option<(Place, Instant)> = None; let mut due = Instant::now(); let hot = fahrenheit();
    loop {
        let p = if ON.load(SeqCst) { place() } else { None }; if last.as_ref().map(|l| &l.0) != p.as_ref() { due = Instant::now(); }
        let new = match &p { None => { last = None; None } Some(p) => {
            if Instant::now() >= due { match answer(&address(p, hot)).and_then(|b| sky(p, &b)) { Ok(s) => { crate::log("weather", &[1]); last = Some((p.clone(), Instant::now())); due = Instant::now() + EVERY; say(Some(s)); } Err(_) => { crate::log("weather", &[0]); due = Instant::now() + AGAIN; } } }
            if last.as_ref().is_some_and(|l| l.0 == *p && l.1.elapsed() < OLD) { now() } else { None } } }; say(new);
        // Asleep the PC counts no time here: a minute at most, then it looks at the clock again.
        if p.is_some() { if rx.recv_timeout(due.saturating_duration_since(Instant::now()).clamp(Duration::from_secs(1), Duration::from_secs(60))) == Err(mpsc::RecvTimeoutError::Disconnected) { return; } } else if rx.recv().is_err() { return; } while rx.try_recv().is_ok() {}
    }
}
fn say(new: Option<Sky>) { let mut i = IS.lock().unwrap_or_else(|e| e.into_inner()); if *i != new { *i = new; drop(i); signs::news(); } }
/// Whether this PC measures as people in the United States do.
fn fahrenheit() -> bool { let mut b = [0u16; 4]; unsafe { GetLocaleInfoEx(std::ptr::null(), LOCALE_IMEASURE, b.as_mut_ptr(), 4) > 0 && b[0] == b'1' as u16 } }

/// Our own weather app, if it is there: a click opens it. Where its entry in Windows' list of programs says, and if that entry is gone, where its setup puts it.
pub fn tenki() -> Option<std::path::PathBuf> { first([listed(), Some(crate::local().join("Tenki"))]) }
fn first(at: [Option<std::path::PathBuf>; 2]) -> Option<std::path::PathBuf> { at.into_iter().flatten().map(|d| d.join("tenki.exe")).find(|f| f.is_absolute() && f.is_file()) }
fn listed() -> Option<std::path::PathBuf> { use windows_sys::Win32::System::Registry::*; let mut b = [0u16; 1024]; let mut n = 2048u32; if unsafe { RegGetValueW(HKEY_CURRENT_USER, crate::wide(r"Software\Microsoft\Windows\CurrentVersion\Uninstall\Tenki").as_ptr(), crate::wide("InstallLocation").as_ptr(), RRF_RT_REG_SZ, std::ptr::null_mut(), b.as_mut_ptr() as _, &mut n) } != 0 { return None; } Some(String::from_utf16_lossy(&b[..(n as usize / 2).saturating_sub(1)]).trim_matches('"').into()) }
/// Letters as an address wants them.
fn quoted(s: &str) -> String { s.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect() }
struct H(*mut core::ffi::c_void);
impl Drop for H { fn drop(&mut self) { if !self.0.is_null() { unsafe { WinHttpCloseHandle(self.0); } } } }
/// `NOREN_SKY`: a file with a made-up answer, for a test where there is no internet.
fn answer(path: &str) -> Result<Vec<u8>, Fail> { match std::env::var_os("NOREN_SKY") { Some(f) => std::fs::read(f).map_err(|_| Fail::Reach), None => get(ASK, path) } }
/// One short answer, over https, from one of the two names above. It is never sent on to another one.
fn get(host: &str, path: &str) -> Result<Vec<u8>, Fail> { unsafe {
    let w = crate::wide; let no = std::ptr::null; let s = H(WinHttpOpen(w("Noren").as_ptr(), WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, no(), no(), 0)); if s.0.is_null() { return Err(Fail::Reach); } WinHttpSetTimeouts(s.0, 8000, 8000, 10_000, 10_000);
    let c = H(WinHttpConnect(s.0, w(host).as_ptr(), INTERNET_DEFAULT_HTTPS_PORT, 0)); if c.0.is_null() { return Err(Fail::Reach); } let r = H(WinHttpOpenRequest(c.0, w("GET").as_ptr(), w(path).as_ptr(), no(), no(), std::ptr::null(), WINHTTP_FLAG_SECURE)); if r.0.is_null() { return Err(Fail::Reach); }
    let off = WINHTTP_DISABLE_REDIRECTS | WINHTTP_DISABLE_COOKIES; if WinHttpSetOption(r.0, WINHTTP_OPTION_DISABLE_FEATURE, &off as *const u32 as _, 4) == 0 || WinHttpSendRequest(r.0, no(), 0, std::ptr::null(), 0, 0, 0) == 0 || WinHttpReceiveResponse(r.0, std::ptr::null_mut()) == 0 { return Err(Fail::Reach); }
    let (mut code, mut n) = (0u32, 4u32); if WinHttpQueryHeaders(r.0, WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER, no(), &mut code as *mut u32 as _, &mut n, std::ptr::null_mut()) == 0 || code != 200 { return Err(Fail::Answer); }
    let mut out = vec![0u8; 65536]; let mut at = 0; loop { let mut got = 0; if at == out.len() { return Err(Fail::Answer); } if WinHttpReadData(r.0, out[at..].as_mut_ptr() as _, (out.len() - at) as u32, &mut got) == 0 { return Err(Fail::Reach); } if got == 0 { out.truncate(at); return Ok(out); } at += got as usize; }
} }

#[cfg(test)]
pub fn made(warm: i32) -> Sky { Sky { place: "Lantern Bay".into(), warm, kind: Kind::Rain, day: true } }
#[cfg(test)]
mod tests {
    use super::*;
    fn p() -> Place { Place { name: "Lantern Bay".into(), lat: -105, lon: 7 } }
    #[test]
    fn a_place_is_kept_and_asked_for() {
        assert_eq!(of(&line(&p())), Some(p())); assert_eq!(of("Lantern Bay\t9100\t0"), None); assert_eq!(of("Lantern Bay\tx\t0"), None); assert_eq!(of(""), None);
        assert_eq!(address(&p(), false), "/v1/forecast?latitude=-1.05&longitude=0.07&current=temperature_2m,weather_code,is_day"); assert!(address(&p(), true).ends_with("&temperature_unit=fahrenheit")); assert_eq!(quoted("Lantern Bay/&港"), "Lantern%20Bay%2F%26%E6%B8%AF");
    }
    #[test]
    fn answers_are_read() {
        let f = br#"{"results":[{"id":1,"name":"Lantern\tBay","latitude":-1.0512,"longitude":0.0689,"country":"x"}],"generationtime_ms":0.5}"#; let q = found(f).unwrap(); assert_eq!((q.lat, q.lon, q.name.as_str()), (-105, 7, "Lantern Bay"));
        assert_eq!(found(br#"{"generationtime_ms":0.5}"#), Err(Fail::Nowhere)); assert_eq!(found(b"<html>"), Err(Fail::Answer)); assert_eq!(found(br#"{"results":[{"name":"x","latitude":999,"longitude":0}]}"#), Err(Fail::Answer));
        let s = sky(&p(), br#"{"latitude":-1,"current":{"time":"x","temperature_2m":-3.6,"weather_code":73,"is_day":0}}"#).unwrap(); assert_eq!((s.warm, s.kind, s.day, s.degrees().as_str()), (-4, Kind::Snow, false, "−4°")); assert_eq!(sky(&p(), br#"{"current":{}}"#), Err(Fail::Answer));
        for (c, k) in [(0, Kind::Clear), (2, Kind::Some), (3, Kind::Clouds), (48, Kind::Fog), (61, Kind::Rain), (81, Kind::Rain), (86, Kind::Snow), (95, Kind::Storm), (4000, Kind::Clouds)] { assert_eq!(kind(c), k); }
    }
    #[test]
    fn the_weather_app_is_found_without_its_entry() {
        let d = std::env::temp_dir().join(format!("noren-tenki-{}", std::process::id())); let (a, b) = (d.join("listed"), d.join("usual")); for p in [&a, &b] { std::fs::create_dir_all(p).unwrap(); }
        assert_eq!(first([None, Some(b.clone())]), None); std::fs::write(b.join("tenki.exe"), b"x").unwrap(); let usual = Some(b.join("tenki.exe"));
        assert_eq!(first([None, Some(b.clone())]), usual); assert_eq!(first([Some(a.clone()), Some(b.clone())]), usual); assert_eq!(first([Some("".into()), Some(b.clone())]), usual);
        std::fs::write(a.join("tenki.exe"), b"x").unwrap(); assert_eq!(first([Some(a.clone()), Some(b)]), Some(a.join("tenki.exe"))); let _ = std::fs::remove_dir_all(d);
    }
    /// Only by hand: `NOREN_ASK=1`. In the middle of the sea, and a name nobody has.
    #[test]
    fn the_real_one_answers() { if std::env::var_os("NOREN_ASK").is_none() { return; } let sea = Place { name: "Sea".into(), lat: 0, lon: 0 }; println!("{:?}", get(ASK, &address(&sea, false)).and_then(|b| sky(&sea, &b)).unwrap()); assert_eq!(find("qqzzxxqqzz"), Err(Fail::Nowhere)); }
}

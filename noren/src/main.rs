//! 暖簾 Noren: a Start menu that opens with the Windows key, without being inside Explorer. Always running, always drawn.
//!
//! Four runs of one program: `Noren.exe` is the doorman (`door.rs`), which starts `--menu <doorman>`, the menu. `--door <menu>` is a new doorman for a menu that lost its own.
//! `--find` knows the names of all files, and is only there while somebody looks for some (`find.rs`).
#![cfg_attr(not(test), windows_subsystem = "windows")]
#![allow(dead_code)] // gfx.rs and path.rs come from Zakki whole
mod access; mod apps; mod bar; mod peek; mod signs; mod tongue; mod who; mod button; mod cloth; mod date; mod disk; mod door; mod early; mod ear; mod find; mod gfx; mod hook; mod installed; mod jumps; mod kin; mod launch; mod logo; mod motion; mod menu; mod music; mod pages; mod paper; mod path; mod problem_list; mod problems; mod recent; mod setup; mod sign; mod sums; mod theirs; mod theme; mod update; mod wall; mod weather; mod welcome; mod words;
// The list of all names is one with Kaidō's: these two files belong to both programs.
#[path = "../../shared/kept.rs"] mod kept; #[path = "../../shared/names.rs"] mod names; use disk as list; use disk as safe;
#[cfg(test)] mod bin { pub fn home() -> std::path::PathBuf { crate::home() } }
#[cfg(test)] mod shots; #[cfg(test)] mod words_list;
use apps::{App, Pic, Pin};
use menu::{Job, Key, Menu, Mods};
use words::{key, tr};
use problem_list::Problem; use problems::Detail;
use std::{cell::RefCell, collections::HashSet, path::PathBuf, ptr::{null, null_mut}, sync::{atomic::{AtomicBool, AtomicI64, AtomicIsize, Ordering::*}, mpsc, Mutex, OnceLock}, time::{Duration, Instant}};
use windows_sys::Win32::{Foundation::*, Graphics::{Dwm::*, Gdi::*}, System::{DataExchange::*, LibraryLoader::GetModuleHandleW, Memory::*, Performance::QueryPerformanceCounter, Threading::*}, UI::{Input::{Ime::*, KeyboardAndMouse::*}, WindowsAndMessaging::*}};

pub fn wide(s: &str) -> Vec<u16> { s.encode_utf16().chain([0]).collect() }
pub fn now() -> i64 { let mut t = 0; unsafe { QueryPerformanceCounter(&mut t); } t }
fn per_ms() -> f64 { let mut f = 0; unsafe { windows_sys::Win32::System::Performance::QueryPerformanceFrequency(&mut f); } f as f64 / 1000.0 }
/// Where Noren keeps its few files. Tests get a place of their own.
pub fn home() -> PathBuf { static H: OnceLock<PathBuf> = OnceLock::new(); H.get_or_init(|| std::env::var_os("NOREN_HOME").map(PathBuf::from).unwrap_or_else(|| local().join("Noren"))).clone() }
/// Where programs keep what is theirs. A test that was started without a home of its own gets an empty one: it never reaches what somebody uses.
pub fn local() -> PathBuf { if cfg!(test) { let d = std::env::temp_dir().join(format!("noren-tests-{}", std::process::id())); let _ = std::fs::create_dir_all(d.join("Noren")); d } else { PathBuf::from(std::env::var_os("LOCALAPPDATA").unwrap_or_default()) } }
#[test]
fn tests_stay_with_themselves() { let real = PathBuf::from(std::env::var_os("LOCALAPPDATA").unwrap_or_default()); for n in ["Noren", "Kaido"] { assert!(!home().starts_with(real.join(n)) && !find::kaido().starts_with(real.join(n))); } assert!(local().starts_with(std::env::temp_dir()) && local() != real); }
/// A name of its own for each home, so that a test never meets the Noren somebody uses.
pub fn class() -> String { let m = home().to_string_lossy().bytes().fold(0xcbf29ce484222325u64, |h, b| (h ^ b.to_ascii_lowercase() as u64).wrapping_mul(0x100000001b3)); format!("Noren-{m:x}") }
/// For the speed test: names of moments and numbers, into the file it names. Nothing without that.
pub fn log(what: &str, n: &[i64]) {
    static F: OnceLock<Option<Mutex<std::fs::File>>> = OnceLock::new(); let Some(f) = F.get_or_init(|| std::env::var_os("NOREN_LOG").and_then(|p| std::fs::OpenOptions::new().create(true).append(true).open(p).ok()).map(Mutex::new)) else { return };
    use std::io::Write; let _ = f.lock().map(|mut f| f.write_all(format!("{what}\t{}\n", n.iter().map(|x| x.to_string()).collect::<Vec<_>>().join("\t")).as_bytes()));
}

/// For the hub: opens the settings.
pub const SETTINGS: &str = "--settings";
/// The timer for a start that Windows never answers. With administrator rights a question may stand there for a while.
const WAITED: usize = 7;
const NEWS: u32 = WM_APP + 3; pub const OPEN: u32 = WM_APP + 4; /** The setup asks it to end, all of it. */ pub const LEAVE: u32 = WM_APP + 21;
/// What the other threads have for the window.
enum News { Apps(Vec<App>), Icon(String, Pic), Pins(Vec<Pin>), Places(Vec<(&'static str, String, &'static str)>), Started(String, Result<(), u32>), SignIn(bool), Files(find::Reply), Recent(Vec<recent::Recent>), Behind(Option<Pic>), Say(&'static str), /** What came of a line of the little menu, and whether it is bad news. */ Said(String, bool), /** Our other apps. */ Kin(kin::All, installed::List), /** What other programs offer for a file. */ Theirs(u32, Vec<theirs::Entry>), Fresh(menu::Fresh, /** By a click. */ bool), /** The place somebody named. */ Town(Result<weather::Place, weather::Fail>) }
static POST: Mutex<Vec<News>> = Mutex::new(vec![]); static WINDOW: AtomicIsize = AtomicIsize::new(0);
fn tell(n: News) { let first = { let mut p = POST.lock().unwrap_or_else(|e| e.into_inner()); p.push(n); p.len() == 1 }; if first { unsafe { PostMessageW(WINDOW.load(SeqCst) as HWND, NEWS, 0, 0); } } }
/// Work for the thread that may wait for the drive.
enum Work { Look, /** Whether Windows' Recycle Bin is full or empty now. */ Bin, Pins(Vec<Pin>), /** What `set.txt` says from now on. */ Set(String), SignIn(bool), /** The files opened last. */ Recent, Behind(Option<String>) }
static WORK: OnceLock<mpsc::Sender<Work>> = OnceLock::new();
/// Everything of the working thread. What is to be kept is written by a thread of its own: looking through all programs may take long, if one lies on a server that is off.
fn work(w: Work) {
    static LOOKS: OnceLock<mpsc::Sender<(Work, PathBuf)>> = OnceLock::new();
    if matches!(w, Work::Pins(_) | Work::Set(_)) { SAVES.fetch_add(1, SeqCst); let t = LOOKS.get_or_init(|| { let (t, r) = mpsc::channel(); std::thread::spawn(move || saver(r)); t }); let w = match &w { Work::Pins(v) => Work::Pins(v.clone()), Work::Set(s) => Work::Set(s.clone()), _ => unreachable!() }; if t.send((w, home())).is_err() { SAVES.fetch_sub(1, SeqCst); } }
    if matches!(w, Work::Set(_)) { return; } if matches!(w, Work::Look) && DUE.swap(true, SeqCst) { return; } if let Some(t) = WORK.get() { let _ = t.send(w); }
}
/// How much isn't written yet, and whether a look at all programs is waiting already.
static SAVES: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0); static DUE: AtomicBool = AtomicBool::new(false);
fn saver(r: mpsc::Receiver<(Work, PathBuf)>) { while let Ok((w, home)) = r.recv() { match w {
    Work::Pins(v) => if !apps::keep_pins(&home, &v) { problems::note(Problem::Pins, Detail::None); tell(News::Say(key("The pinned programs couldn't be saved."))); },
    Work::Set(s) => if !apps::write(&home.join("set.txt"), s.as_bytes()) { tell(News::Say(key("The settings couldn't be saved."))); }, _ => {} } SAVES.fetch_sub(1, SeqCst); } }
/// Before the end: what was changed last is written, two seconds at most.
fn settle() { let t = Instant::now(); while SAVES.load(SeqCst) > 0 && t.elapsed() < Duration::from_secs(2) { std::thread::sleep(Duration::from_millis(5)); } }
/// Moments for the measuring thread: asked, drawn, in front or not.
static CLOCK: OnceLock<mpsc::Sender<(&'static str, i64, i64, i64)>> = OnceLock::new();

thread_local! { static MENU: RefCell<Option<Menu>> = const { RefCell::new(None) }; }
/// The switches, as they are kept.
fn switches() -> String { with(|m| format!("key={}\nbutton={}\nfiles={}\nrecent={}\nmoves={}\ndaily={}\nseconds={}\nyear={}\ndate={}\nweekday={}\nmusic={}\nweather={}\nbar={}\nveil={}\naccents={}\nglass={}\nlook={}\ncolours={}\n{}", m.key_on as u8, m.button_on as u8, m.files_on as u8, m.recent_on as u8, m.moves as u8, m.daily as u8, m.seconds as u8, /* For a version before 1.1.9. */ (m.day == date::Day::Year) as u8, m.day.line(), m.weekday as u8, m.music as u8, m.weather as u8, m.style.line(), m.veil, theme::accents(), m.glass, m.look.name(), theme::now().name, words::line())).unwrap_or_default() }
/// The last question about files: its number, and when its letter was typed.
static ASKED: AtomicI64 = AtomicI64::new(0); static ASKED_AT: AtomicI64 = AtomicI64::new(0);
/// Whether the files opened last are shown. Otherwise that folder isn't even looked at.
static RECENT: AtomicBool = AtomicBool::new(true);
/// The short movement when it opens: when it began, and its last picture.
const BLINK: usize = 10; /** Since when the window rises, and the picture turns into a new one. 0: not. */ static ROSE: AtomicI64 = AtomicI64::new(0); static TURNS: AtomicI64 = AtomicI64::new(0); static LASTS: AtomicI64 = AtomicI64::new(0); static LAST_TURN: AtomicI64 = AtomicI64::new(0); static LAST_RISE: AtomicI64 = AtomicI64::new(0); static SHARE: AtomicI64 = AtomicI64::new(0); const FRESH: usize = 9; static BEGAN: AtomicI64 = AtomicI64::new(0); static LAST: AtomicI64 = AtomicI64::new(0); static PICTURES: AtomicI64 = AtomicI64::new(0);
fn with<T>(f: impl FnOnce(&mut Menu) -> T) -> Option<T> { MENU.with(|a| a.try_borrow_mut().ok().and_then(|mut a| a.as_mut().map(f))) }
static SHOWN: AtomicBool = AtomicBool::new(false); static LOOKED: AtomicI64 = AtomicI64::new(0);

fn main() {
    // Never the folder it was started from: an open folder can't be moved.
    let _ = std::env::set_current_dir(std::env::var_os("SystemRoot").unwrap_or("C:\\".into()));
    if let Some(c) = setup::run() { std::process::exit(c); }
    let a: Vec<String> = std::env::args().skip(1).collect(); let has = |s: &str| a.iter().any(|x| x == s); let id = || a.get(1).and_then(|x| x.parse().ok());
    if has(early::MAKE) { std::process::exit(early::make_for(a.get(1))); } if has(early::FLAG) && !early::wait() { return; }
    let _ = std::fs::create_dir_all(home());
    match a.first().map(String::as_str) {
        Some("--menu") => run(id(), has(door::QUIET)),
        Some(find::FLAG) => find::serve(), Some(theirs::FLAG) => theirs::serve(&a),
        Some(bar::FLAG) => bar::watch(std::env::args().nth(2).as_deref() == Some(bar::KEPT)), Some(bar::RUN) => { let c = bar::run(id().unwrap_or(0), std::env::args().nth(3).as_deref() == Some(bar::KEPT)); /* At once: whoever switches it on again waits for this, and an orderly end waits for whatever other programs' parts are doing in here. */ unsafe { use windows_sys::Win32::System::Threading::*; TerminateProcess(GetCurrentProcess(), c as u32); } }
        Some("--door") => door::watch(id(), true),
        // Somebody starts it a second time: the menu that runs opens.
        _ => unsafe { let h = FindWindowW(wide(&class()).as_ptr(), null()); if !h.is_null() { if has(door::QUIET) || has(early::FLAG) { return; } let mut p = 0; GetWindowThreadProcessId(h, &mut p); AllowSetForegroundWindow(p); PostMessageW(h, OPEN, has(SETTINGS) as usize, 0); return; }
            // It opens at its settings once it is there.
            if has(SETTINGS) { std::thread::spawn(|| for _ in 0..100 { std::thread::sleep(Duration::from_millis(100)); let h = FindWindowW(wide(&class()).as_ptr(), null()); if !h.is_null() { std::thread::sleep(Duration::from_millis(300)); PostMessageW(h, OPEN, 1, 0); return; } }); }
            door::watch(None, has(door::QUIET) || has(early::FLAG) || has(SETTINGS)) },
    }
}

fn run(door: Option<u32>, quiet: bool) { unsafe {
    if !door::first("menu") { return; }
    // Windows slows down programs without a window in front. This one has to be awake at once.
    let s = PROCESS_POWER_THROTTLING_STATE { Version: 1, ControlMask: 1 | 4, StateMask: 0 }; SetProcessInformation(GetCurrentProcess(), ProcessPowerThrottling, &s as *const _ as _, size_of_val(&s) as u32);
    // Its memory stays where it is, even if everything else is short of it: otherwise the first opening after a while would wait for the drive.
    windows_sys::Win32::System::Memory::SetProcessWorkingSetSizeEx(GetCurrentProcess(), 48 << 20, 256 << 20, 1 | 8);
    let crashed = problems::start(&home().join("Problems")); let gave_up = door::gave_up(); if gave_up { problems::note(Problem::GaveUp, Detail::None); }
    let me = GetModuleHandleW(null()); let class = wide(&class());
    let c = WNDCLASSW { style: 0, lpfnWndProc: Some(proc), hInstance: me, hCursor: LoadCursorW(null_mut(), IDC_ARROW), hIcon: LoadIconW(me, 1 as _), lpszClassName: class.as_ptr(), ..std::mem::zeroed() }; RegisterClassW(&c);
    let h = CreateWindowExW(WS_EX_TOOLWINDOW | WS_EX_TOPMOST, class.as_ptr(), wide("Noren").as_ptr(), WS_POPUP, 0, 0, 10, 10, null_mut(), null_mut(), me, null());
    if h.is_null() { problems::note(Problem::Page, Detail::System(GetLastError() as i32)); problems::finish(); std::process::exit(3); }
    WINDOW.store(h as isize, SeqCst); for (k, v) in [(DWMWA_TRANSITIONS_FORCEDISABLED, 1u32), (DWMWA_WINDOW_CORNER_PREFERENCE, 2), (DWMWA_CLOAK, 1)] { DwmSetWindowAttribute(h, k as u32, &v as *const _ as _, 4); }
    SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_HIGHEST);
    let mut m = Menu::new(1.0); m.calm = Duration::from_millis(windows_sys::Win32::UI::Input::KeyboardAndMouse::GetDoubleClickTime() as u64); let set = std::fs::read_to_string(home().join("set.txt")).unwrap_or_default(); words::load(&set); theme::load(&set); if let Some(n) = set.lines().find_map(|l| l.strip_prefix("veil=")?.trim().parse::<u8>().ok()) { m.veil = n.min(bar::VEILS); } m.key_on = !set.contains("key=0"); m.button_on = button::wanted(&set); m.files_on = !set.contains("files=0"); m.recent_on = !set.contains("recent=0"); m.moves = !set.contains("moves=0"); m.daily = !set.contains("daily=0"); m.seconds = set.lines().any(|l| l.trim() == "seconds=1"); m.day = date::Day::of(&set); m.weekday = set.lines().any(|l| l.trim() == "weekday=1"); m.music = !set.contains("music=0"); m.town = weather::place().map(|p| p.name).unwrap_or_default(); m.weather = !m.town.is_empty() && set.lines().any(|l| l.trim() == "weather=1"); m.style = bar::Style::of(&set); if let Some(n) = set.lines().find_map(|l| l.strip_prefix("glass=")).and_then(|n| n.trim().parse::<u8>().ok()).filter(|n| *n <= theme::CLEAR) { m.glass = n; } RECENT.store(m.recent_on, SeqCst); let said = |k: &str| set.lines().find_map(|l| l.strip_prefix(k)).unwrap_or_default(); m.look = menu::Look::named(said("look=")); theme::wear(theme::named(said("colours="))); motion::prepare(); hook::ON.store(m.key_on, SeqCst); bar::heard(); bar::begin_once(); MENU.with(|x| *x.borrow_mut() = Some(m)); dress(h); ready(h);
    hook::begin(h);
    let (tx, rx) = mpsc::channel(); let _ = CLOCK.set(tx); std::thread::spawn(move || clock(rx));
    let px = with(|m| m.cv.px(menu::ICON)).unwrap_or(40); let (tx, rx) = mpsc::channel(); let _ = WORK.set(tx); std::thread::spawn(move || keeper(rx, px)); std::thread::spawn(watch); std::thread::spawn(watch_recent); std::thread::spawn(access::prepare); SetTimer(h, FRESH, 600_000, None); find::begin(|r| { log("answer", &[r.id as i64, r.all as i64, match r.how { find::How::Ready => 0, find::How::Opening => 1, find::How::Reading(_) => 2, find::How::Failed => 3 }, r.hits.len() as i64, now()]); tell(News::Files(r)) }); ear::listen(with(|m| m.files_on).unwrap_or(false));
    door::look_after(door.unwrap_or(0)); log("ready", &[now()]);
    if gave_up { with(|m| m.said = Some((tr("Noren ended three times in two minutes, so Windows' own menu took over. Now it is back.").into(), true))); } let _ = crashed;
    if !quiet { PostMessageW(h, OPEN, 0, 0); }
    let mut g = std::mem::zeroed(); while GetMessageW(&mut g, null_mut(), 0, 0) > 0 { TranslateMessage(&g); DispatchMessageW(&g); } bar::leave(); settle(); ear::end();
    problems::finish(); std::process::exit(0)
} }

/// Where the menu goes: above the taskbar, on the left or in the middle, as the taskbar has it. For the key the main screen, for a click the one with the button.
static SCREEN: AtomicIsize = AtomicIsize::new(0); static THERE: AtomicBool = AtomicBool::new(false); static MIDDLE: AtomicBool = AtomicBool::new(false);
unsafe fn spot(h: HWND) -> (RECT, f32) { unsafe {
    let ((wide, high), hall) = with(|m| (m.size(), m.look == menu::Look::Hall)).unwrap_or(((menu::W, menu::H), false));
    let mut m: MONITORINFO = std::mem::zeroed(); m.cbSize = size_of::<MONITORINFO>() as u32; let mut s = SCREEN.load(SeqCst) as HMONITOR; let mut middle = THERE.load(SeqCst); if s.is_null() || GetMonitorInfoW(s, &mut m) == 0 { s = MonitorFromPoint(POINT { x: 0, y: 0 }, MONITOR_DEFAULTTOPRIMARY); GetMonitorInfoW(s, &mut m); middle = if bar::wanted() { with(|m| m.style == bar::Style::Islands).unwrap_or(false) } else { MIDDLE.load(SeqCst) }; } let r = free(s, &m);
    let (mut dx, mut dy) = (96, 96); windows_sys::Win32::UI::HiDpi::GetDpiForMonitor(s, 0, &mut dx, &mut dy); let _ = h; let k = dx as f32 / 96.0; let g = (12.0 * k) as i32;
    let (w, hh) = (((wide * k) as i32).min(r.right - r.left - 2 * g), ((high * k) as i32).min(r.bottom - r.top - 2 * g)); let left = if middle || hall { (r.left + r.right - w) / 2 } else { r.left + g }; let (left, top) = beside_taskbar((r.left, r.top, r.right, r.bottom), (m.rcMonitor.left, m.rcMonitor.top, m.rcMonitor.right, m.rcMonitor.bottom), (left, r.bottom - g - hh), (w, hh), g); (RECT { left, top, right: left + w, bottom: top + hh }, k)
} }
/// What the taskbar leaves free of a screen. Windows keeps no room for one that hides by itself, and sometimes forgets that of one that stays: ours would lie across it. Then its own size counts.
unsafe fn free(s: HMONITOR, m: &MONITORINFO) -> RECT { unsafe {
    let first = s == MonitorFromPoint(POINT { x: 0, y: 0 }, MONITOR_DEFAULTTOPRIMARY); let four = |r: &RECT| (r.left, r.top, r.right, r.bottom); let main = wide("Shell_TrayWnd"); let mut v = vec![];
    for h in button::bars() { let mut c = [0u16; 32]; let n = GetClassNameW(h, c.as_mut_ptr(), 32).max(0) as usize; let mut b: RECT = std::mem::zeroed(); if (c[..n] == main[..main.len() - 1]) == first && GetWindowRect(h, &mut b) != 0 { v.push(four(&b)); } }
    let (left, top, right, bottom) = beyond(four(&m.rcWork), four(&m.rcMonitor), &v);
    // Ours is as high as ever then, even where Windows' has small buttons.
    let (mut dx, mut dy) = (96, 96); windows_sys::Win32::UI::HiDpi::GetDpiForMonitor(s, 0, &mut dx, &mut dy); let bottom = if bar::wanted() && m.rcWork.bottom == m.rcMonitor.bottom && bottom < m.rcMonitor.bottom { bottom.min(m.rcMonitor.bottom - 48 * dx as i32 / 96) } else { bottom }; RECT { left, top, right, bottom }
} }
/// `r`: what Windows says is free of the screen `m`. `bars`: the taskbars that may be on it. A hidden one lies almost wholly past its edge, so it counts for the edge it reaches over,
/// but only if none stands on the screen and nothing is kept free there: it may be that of the screen beside it.
fn beyond(r: (i32, i32, i32, i32), m: (i32, i32, i32, i32), bars: &[(i32, i32, i32, i32)]) -> (i32, i32, i32, i32) {
    let on = |b: &&(i32, i32, i32, i32)| b.0 >= m.0 && b.1 >= m.1 && b.2 <= m.2 && b.3 <= m.3 && b.2 > b.0 && b.3 > b.1;
    if let Some(b) = bars.iter().find(on) { let (w, h) = (b.2 - b.0, b.3 - b.1); let low = h < (m.3 - m.1) / 3; let slim = w < (m.2 - m.0) / 3;
        return if w > h && low && b.3 == m.3 && r.3 == m.3 { (r.0, r.1, r.2, b.1) } else if w > h && low && b.1 == m.1 && r.1 == m.1 { (r.0, b.3, r.2, r.3) } else if h > w && slim && b.0 == m.0 && r.0 == m.0 { (b.2, r.1, r.2, r.3) } else if h > w && slim && b.2 == m.2 && r.2 == m.2 { (r.0, r.1, b.0, r.3) } else { r }; }
    if r != m { return r; }
    for b in bars { let (w, h) = (b.2 - b.0, b.3 - b.1); let across = b.0 < m.2 && b.2 > m.0; let along = b.1 < m.3 && b.3 > m.1; if w <= 0 || h <= 0 { continue; }
        if w > h && across && h < (m.3 - m.1) / 3 { if b.1 <= m.3 && b.3 >= m.3 { return (r.0, r.1, r.2, r.3 - h); } if b.1 <= m.1 && b.3 >= m.1 { return (r.0, r.1 + h, r.2, r.3); } }
        if h > w && along && w < (m.2 - m.0) / 3 { if b.0 <= m.0 && b.2 >= m.0 { return (r.0 + w, r.1, r.2, r.3); } if b.0 <= m.2 && b.2 >= m.2 { return (r.0, r.1, r.2 - w, r.3); } } }
    r
}
/// Beside the taskbar when it stands at the top or on the right. `r`: what it leaves free of the screen `m`. `at`: the place for one at the bottom or on the left.
fn beside_taskbar(r: (i32, i32, i32, i32), m: (i32, i32, i32, i32), at: (i32, i32), size: (i32, i32), g: i32) -> (i32, i32) { if r.3 < m.3 { at } else if r.1 > m.1 { (at.0, r.1 + g) } else if r.2 < m.2 { (r.2 - g - size.0, r.1 + g) } else if r.0 > m.0 { (at.0, r.1 + g) } else { at } }
/// While nobody sees it: puts it in its place and draws it as it will look when it opens.
unsafe fn ready(h: HWND) { unsafe { let (r, k) = spot(h); with(|m| { m.cv.set_scale(k); listen(m); m.draw(r.right - r.left, r.bottom - r.top); }); SetWindowPos(h, HWND_TOPMOST, r.left, r.top, r.right - r.left, r.bottom - r.top, SWP_NOACTIVATE); if !SHOWN.load(SeqCst) { wait(h); } } }
/// See-through, it waits shown but cloaked: nobody sees it, and clicks go to what lies there. Windows prepares its blurred background only for a shown window, and
/// one that was put away for good comes back with a plain grey for a moment, or for as long as it is open (measured: `glassways`).
unsafe fn wait(h: HWND) { unsafe {
    let there = IsWindowVisible(h) != 0; if !theme::glass() { if there { ShowWindow(h, SW_HIDE); } return; }
    if !there { cloak(h, 1); SetWindowPos(h, HWND_TOPMOST, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW); DefWindowProcW(h, WM_NCACTIVATE, 0, -1); DefWindowProcW(h, WM_NCACTIVATE, 1, -1); } paint(h);
} }
/// The thin line around the window, in the theme's colour. Windows wants it the other way round.
unsafe fn rim(h: HWND) { let c = theme::edge(); let v = (c & 0xff) << 16 | c & 0xff00 | c >> 16; unsafe { DwmSetWindowAttribute(h, DWMWA_BORDER_COLOR as u32, &v as *const _ as _, 4); } }
/// Which Windows this is, by its number. 22000 is the first Windows 11. Not known counts as new.
pub fn build() -> u32 { static B: OnceLock<u32> = OnceLock::new(); *B.get_or_init(|| { use windows_sys::Win32::System::Registry::*; let (mut b, mut n) = ([0u16; 16], 32u32); if unsafe { RegGetValueW(HKEY_LOCAL_MACHINE, wide(r"SOFTWARE\Microsoft\Windows NT\CurrentVersion").as_ptr(), wide("CurrentBuildNumber").as_ptr(), RRF_RT_REG_SZ, null_mut(), b.as_mut_ptr() as _, &mut n) } != 0 { return u32::MAX; } String::from_utf16_lossy(&b).trim_end_matches('\0').parse().unwrap_or(u32::MAX) }) }
/// Before that one Windows can't blur what lies behind a window of ours: it would be see-through without it, and hard to read.
pub fn blurs() -> bool { build() >= 22621 }
/// Windows' own switch for transparency, and whether it can do it at all.
pub fn see_through() -> bool { if !blurs() { return false; } use windows_sys::Win32::System::Registry::*; let (mut on, mut n) = (0u32, 4u32); unsafe { RegGetValueW(HKEY_CURRENT_USER, wide(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize").as_ptr(), wide("EnableTransparency").as_ptr(), RRF_RT_REG_DWORD, null_mut(), &mut on as *mut _ as _, &mut n) == 0 && on != 0 } }
/// The line, and Windows' blurred background behind the menu, if somebody wants that, Windows' own switch for transparency is on, and there is no picture of one's own.
/// True if the menu has to be drawn again for it.
unsafe fn dress(h: HWND) -> bool { unsafe {
    rim(h); let may = see_through(); let step = with(|m| { m.clear = may; if may && m.behind.is_none() { m.glass } else { 0 } }).unwrap_or(0); let was = theme::ground(); theme::tune(step); let g = theme::glass();
    let look = 1 + g as i64 * 2 + theme::now().dark as i64; if DRESSED.swap(look, SeqCst) != look {
        for (k, v) in [(20u32, theme::now().dark as u32), (38, if g { 3 } else { 1 })] { DwmSetWindowAttribute(h, k, &v as *const _ as _, 4); } let m = if g { -1 } else { 0 }; DwmExtendFrameIntoClientArea(h, &windows_sys::Win32::UI::Controls::MARGINS { cxLeftWidth: m, cxRightWidth: m, cyTopHeight: m, cyBottomHeight: m });
        // Windows blurs only behind a window it takes for the one in front.
        DefWindowProcW(h, WM_NCACTIVATE, 1, -1); }
    was != theme::ground()
} }
static DRESSED: AtomicI64 = AtomicI64::new(0);
unsafe fn still(_: HWND) { BEGAN.store(0, SeqCst); TURNS.store(0, SeqCst); }
fn moving() -> bool { [&BEGAN, &ROSE, &TURNS].iter().any(|x| x.load(SeqCst) != 0) || motion::GHOSTLY.load(SeqCst) }
/// Whether anything may move: the switch in Noren's settings, and Windows' own.
unsafe fn moves() -> bool { let mut on: i32 = 1; unsafe { SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, 0, &mut on as *mut _ as _, 0); } on != 0 && with(|m| m.moves).unwrap_or(false) }
/// How far below its place the window begins to rise.
fn below() -> i32 { with(|m| m.cv.px(10.0)).unwrap_or(0) }
/// The next picture of everything that moves just now.
unsafe fn tick(h: HWND) { unsafe {
    motion::heard(); if motion::GHOSTLY.load(SeqCst) { motion::fade(); } if !SHOWN.load(SeqCst) { ROSE.store(0, SeqCst); still(h); return; }
    let since = |t: &AtomicI64, last: &AtomicI64, whole: f64| { let n = now(); let late = (n - last.swap(n, SeqCst)) as f64 / per_ms() > motion::LATE; let t = (n - t.load(SeqCst)) as f64 / per_ms() / whole; (late || t >= 1.0, t) };
    if ROSE.load(SeqCst) != 0 { let (_, t) = since(&ROSE, &LAST_RISE, motion::RISE); let end = t >= 1.0; if end { let b = ROSE.swap(0, SeqCst); log("rise", &[b, now()]); } let (r, _) = spot(h); let d = if end { 0 } else { (below() as f64 * (1.0 - motion::ease(t))).round() as i32 }; SetWindowPos(h, null_mut(), r.left, r.top + d, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE); }
    if TURNS.load(SeqCst) != 0 { let (end, t) = since(&TURNS, &LAST_TURN, LASTS.load(SeqCst) as f64); let from = SHARE.load(SeqCst) as f64 / 100.0; let t = if end { TURNS.store(0, SeqCst); 1.0 } else { from + (1.0 - from) * motion::ease(t) }; match with(|m| m.softer(t)).flatten() { Some(r) => strip(h, r), None => { TURNS.store(0, SeqCst); paint(h); } } }
    if BEGAN.load(SeqCst) != 0 { sway(h); }
} }
/// Shows only this part.
unsafe fn strip(h: HWND, r: gfx::R) { unsafe { let d = GetDC(h); with(|m| m.cv.onto(d, r)); ReleaseDC(h, d); } }
/// The next picture of the movement. If the last one is long ago the PC is busy: then it ends at once, as it looks at rest.
unsafe fn sway(h: HWND) { unsafe {
    let b = BEGAN.load(SeqCst); if b == 0 { return; } let n = now(); let late = (n - LAST.swap(n, SeqCst)) as f64 / per_ms() > 45.0; let t = (n - b) as f64 / per_ms() / 160.0; let end = late || t >= 1.0; if end { still(h); }
    if let Some(Some(r)) = with(|m| m.sway(if end { 0.0 } else { t as f32 })) { let d = GetDC(h); with(|m| m.cv.onto(d, r)); ReleaseDC(h, d); }
    let k = PICTURES.fetch_add(1, SeqCst) + 1; if end { log("sway", &[b, n, k, late as i64]); }
} }
/// The words of what is drawn are only noted while a screen reader is there.
fn listen(m: &mut Menu) { let on = access::listening(); if on != m.cv.told.is_some() { m.cv.told = on.then(Vec::new); } }
fn in_words(m: &mut Menu) -> access::Tree { if m.cv.told.is_none() { m.cv.told = Some(vec![]); let (w, h) = (m.cv.w, m.cv.h); m.draw(w, h); } m.describe() }
unsafe fn paint(h: HWND) { unsafe { let d = GetDC(h); with(|m| { let r = m.cv.full(); m.cv.onto(d, r) }); ReleaseDC(h, d); } }
/// The previews over the taskbar, once one of its icons was clicked, and the overview of all windows hold the front and give it to nobody. Esc shuts them, as a hand
/// would do it, and then it is our turn.
unsafe fn past_previews(h: HWND) -> bool { unsafe {
    let theirs = || { let f = GetForegroundWindow(); let mut c = [0u16; 40]; let n = GetClassNameW(f, c.as_mut_ptr(), 40).max(0) as usize; "XamlExplorerHostIslandWindow".encode_utf16().eq(c[..n].iter().copied()) };
    if !theirs() { return false; } let t = now(); button::keys(&[VK_ESCAPE]); for i in 0..20 { std::thread::sleep(std::time::Duration::from_millis(8)); if !theirs() && SetForegroundWindow(h) != 0 { log("previews", &[t, now(), i]); return true; } } log("previews", &[t, now(), -1]); false
} }
unsafe fn cloak(h: HWND, on: u32) { unsafe { DwmSetWindowAttribute(h, DWMWA_CLOAK as u32, &on as *const _ as _, 4); } }
unsafe fn open(h: HWND, asked: i64) { unsafe {
    SHOWN.store(true, SeqCst); let (r, k) = spot(h); if with(|m| (m.cv.scale, m.cv.w, m.cv.h)) != Some((k, r.right - r.left, r.bottom - r.top)) { ready(h); }
    let lively = moves(); let d = if lively { below() } else { 0 }; SetWindowPos(h, HWND_TOPMOST, r.left, r.top + d, r.right - r.left, r.bottom - r.top, SWP_SHOWWINDOW | SWP_NOACTIVATE); paint(h); cloak(h, 0); let drawn = now(); motion::unghost();
    let may = SetForegroundWindow(h) != 0 || past_previews(h); let asked_front = now();
    // While Windows' own menu holds the front, or did until just now and nothing else was clicked since, Windows lets nobody else there, however it asks. A menu
    // that can't be typed in is none: then an open one of theirs is shut, as its own key would do, and otherwise theirs opens. Something always happens.
    if !may && !GetShellWindow().is_null() { let theirs = hook::LAUNCHER.load(SeqCst); log("refused", &[asked, now(), theirs as i64]); shut(h); if theirs { button::keys(&[VK_ESCAPE]); } else { button::keys(&[VK_CONTROL, VK_ESCAPE]); } return; }
    let front = GetForegroundWindow() == h; SetFocus(h); log("steps", &[asked, drawn, asked_front, now()]);
    if let Some(c) = CLOCK.get() { let _ = c.send(("open", asked, drawn, front as i64)); }
    if lively { let t = now(); ROSE.store(t, SeqCst); LAST_RISE.store(t, SeqCst); if with(|m| m.sways()).unwrap_or(false) { BEGAN.store(t, SeqCst); LAST.store(t, SeqCst); PICTURES.store(0, SeqCst); } motion::beat(h, moving); }
    access::drawn(|| with(in_words));
    // Store apps come and go without a sign. So the list is looked at again now and then, in the background.
    if (now() - LOOKED.load(SeqCst)) as f64 / per_ms() > 300_000.0 { LOOKED.store(now(), SeqCst); work(Work::Look); }
    work(Work::Bin);
} }
/// Closes it. The menu is gone at once, its picture fades.
unsafe fn hide(h: HWND) { unsafe { daily(); *THEIR.lock().unwrap_or_else(|e| e.into_inner()) = (0, None); if SHOWN.load(SeqCst) && moves() { let mut r = std::mem::zeroed(); GetWindowRect(h, &mut r); if with(|m| motion::ghost(&mut m.cv, &r)).unwrap_or(false) { motion::beat(h, moving); } } shut(h); } }
unsafe fn shut(h: HWND) { unsafe { if !SHOWN.swap(false, SeqCst) { return; } still(h); ROSE.store(0, SeqCst); KillTimer(h, BLINK); cloak(h, 1); ShowWindow(h, SW_HIDE); if ASKED.swap(0, SeqCst) != 0 { find::ask(0, ""); } if GetCapture() == h { ReleaseCapture(); } with(|m| { m.forget_old(); m.fresh(); }); SCREEN.store(0, SeqCst); ready(h); log("hidden", &[now()]); } }
/// The helper that offers other programs' lines, by the number of the question. Letting go of it ends it.
static THEIR: Mutex<(u32, Option<std::process::ChildStdin>)> = Mutex::new((0, None));
/// Noren's own licence, and those of what it is built with. The second part is made by licenses/make.py.
pub const LICENCES: &str = concat!(include_str!("../LICENSE"), "\n\n", include_str!("../licenses/THIRD-PARTY.txt"));
// ---- updates ----

const ME: update::Who = update::Who { app: "Noren", setup: "Noren-Setup-", version: env!("CARGO_PKG_VERSION") };
static TAKEN: Mutex<Option<update::Receipt>> = Mutex::new(None);
fn asks() -> menu::Fresh { use menu::Fresh::*; match update::latest(&ME) { Ok(None) => Nothing, Ok(Some(r)) if r.newer(&ME) => There(r), Ok(Some(_)) => Newest, Err(e) => Bad(e) } }
fn step(s: menu::Step) { use menu::{Fresh::*, Step}; if matches!(s, Step::Launch) { unsafe { AllowSetForegroundWindow(u32::MAX); } } std::thread::spawn(move || { let f = match s {
    Step::Ask => { mark(); asks() }
    Step::Fetch(r) => match update::fetch(&ME, &r, &std::env::temp_dir()) { Ok(p) => { *TAKEN.lock().unwrap_or_else(|e| e.into_inner()) = Some(p); Ready(r.version) } Err(e) => Bad(e) },
    Step::Launch => { let p = TAKEN.lock().unwrap_or_else(|e| e.into_inner()).clone(); match p.map(|p| p.launch()) { Some(Ok(())) => return, Some(Err(e)) => Bad(e), None => Quiet } }
}; tell(News::Fresh(f, true)); }); }
fn seconds() -> u64 { std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs()) }
fn mark() { apps::write(&home().join("asked.txt"), seconds().to_string().as_bytes()); }
/// Once a day, right after the menu was closed: somebody uses it, and nobody waits for it. What went wrong then isn't said.
fn daily() {
    static NEXT: AtomicI64 = AtomicI64::new(0); let t = seconds() as i64; if t < NEXT.swap(t + 3600, SeqCst) || !with(|m| m.daily).unwrap_or(false) { return; }
    std::thread::spawn(|| unsafe { SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_BELOW_NORMAL); let at = std::fs::read_to_string(home().join("asked.txt")).ok().and_then(|s| s.trim().parse().ok()).unwrap_or(0); update::sweep(&ME, &std::env::temp_dir(), Duration::from_secs(86_400)); if !update::due(true, at, seconds()) { return; } mark(); let f = asks(); if matches!(f, menu::Fresh::There(_)) { tell(News::Fresh(f, false)); } });
}
/// Windows' own window for any colour is there: the menu stays below it.
static CHOOSING: AtomicBool = AtomicBool::new(false);
/// It begins with the colour that is worn, and offers some of ours beside it.
unsafe fn own_colour(h: HWND) -> Option<u32> { unsafe {
    use windows_sys::Win32::UI::Controls::Dialogs::*; let turned = |c: u32| (c & 0xff) << 16 | c & 0xff00 | c >> 16 & 0xff; let mut beside = [0xffffffu32; 16]; for (a, b) in beside.iter_mut().zip(&theme::ACCENTS) { *a = turned(b.1[1]); }
    let mut c: CHOOSECOLORW = std::mem::zeroed(); c.lStructSize = size_of::<CHOOSECOLORW>() as u32; c.hwndOwner = h; c.rgbResult = turned(theme::accent(theme::index()).unwrap_or(theme::acc())); c.lpCustColors = beside.as_mut_ptr(); c.Flags = CC_FULLOPEN | CC_RGBINIT;
    if CHOOSING.swap(true, SeqCst) { return None; } let ok = ChooseColorW(&mut c) != 0; CHOOSING.store(false, SeqCst); if SHOWN.load(SeqCst) { SetForegroundWindow(h); } ok.then(|| turned(c.rgbResult))
} }
/// After every click and key: does what is to be done, and shows how it looks now.
unsafe fn after(h: HWND, what: &'static str, t: i64) { unsafe {
    still(h); let Some(jobs) = with(|m| std::mem::take(&mut m.jobs)) else { return };
    // Starting comes first, but the light on the tile is drawn before anybody waits for it.
    for j in jobs { match j {
        Job::Start { key, how, admin } => { SetTimer(h, WAITED, if admin { 60_000 } else { 5_000 }, None); std::thread::spawn(move || { let a = now(); let r = launch::start(&how, admin); log("start", &[t, a, now(), r.err().unwrap_or(0) as i64]); if let Err(c) = r { problems::note(Problem::Start, Detail::System(c as i32)); } tell(News::Started(key, r)); }); }
        Job::Show(how) => { std::thread::spawn(move || { let _ = launch::show(&how); }); }
        Job::Licences => { std::thread::spawn(|| { let f = home().join("Licences.txt"); let r = std::fs::write(&f, LICENCES).map_err(|e| e.raw_os_error().unwrap_or(0) as u32).and_then(|_| launch::shell(&f.to_string_lossy(), false)); if let Err(c) = r { problems::note(Problem::Start, Detail::System(c as i32)); } }); }
        Job::Place(p) => { std::thread::spawn(move || { if let Err(c) = launch::shell(&p, false) { problems::note(Problem::Start, Detail::System(c as i32)); } }); }
        Job::Run(exe, args) => { AllowSetForegroundWindow(u32::MAX); std::thread::spawn(move || { if let Err(c) = launch::run(&exe, &args) { problems::note(Problem::Start, Detail::System(c as i32)); } }); }
        Job::Others(n, path) => { *THEIR.lock().unwrap_or_else(|e| e.into_inner()) = (n, None); std::thread::spawn(move || { let (v, to) = theirs::list(&path).map_or((vec![], None), |x| (x.0, Some(x.1))); { let mut g = THEIR.lock().unwrap_or_else(|e| e.into_inner()); if g.0 != n { return; } g.1 = to; } tell(News::Theirs(n, v)); }); }
        Job::Chosen(id) => { AllowSetForegroundWindow(u32::MAX); if let Some(mut to) = std::mem::take(&mut *THEIR.lock().unwrap_or_else(|e| e.into_inner())).1 { use std::io::Write; let _ = writeln!(to, "{id}"); } }
        Job::Theirs(what, path, name, x, y) => { AllowSetForegroundWindow(u32::MAX); let mut p = POINT { x, y }; ClientToScreen(h, &mut p); std::thread::spawn(move || { { use theirs::What; let r = theirs::ask(what, &path, &name, p.x, p.y); if let Err(c) = r { problems::note(Problem::Start, Detail::System(c as i32)); }
            match (r, what) { (Ok(true), What::Copy) => tell(News::Said(fill!("Copied: {s}", s = name), false)), (Ok(true), What::Cut) => tell(News::Said(fill!("Cut: {s}", s = name), false)), (Ok(true), What::Desktop | What::Drop) => tell(News::Said(fill!("{s} is on the desktop.", s = name), false)), (Ok(true), _) => {} _ => tell(News::Said(tr("Windows didn't do that.").into(), true)) } } }); }
        Job::Power(p) => { std::thread::spawn(move || { log("power asks", &[p as i64]); let r = launch::power(p); log("power", &[p as i64, r.err().unwrap_or(0) as i64]); if p == launch::Power::Bin { work(Work::Bin); if r.is_err() { tell(News::Say(key("Windows didn't empty its Recycle Bin."))); } return; } if let Err(c) = r { problems::note(Problem::Power, Detail::System(c as i32)); if c == launch::OTHERS { tell(News::Say(key("Somebody else is still signed in, so Windows stays on."))); } } }); }
        Job::Pins(v) => work(Work::Pins(v)), Job::Key(on) => { hook::ON.store(on, SeqCst); work(Work::Set(switches())); }
        Job::Button(on) => { PostMessageW(FindWindowW(wide(&button::keeper_class()).as_ptr(), null()), button::SWITCH, on as usize, 0); work(Work::Set(switches())); } Job::SignIn(on) => work(Work::SignIn(on)),
        Job::Report => { let ok = copy(h, &problems::report()); if !ok { problems::note(Problem::Clipboard, Detail::None); } with(|m| m.said = Some(if ok { (tr("The report is copied.").into(), false) } else { (tr("Windows' clipboard didn't work. Try again.").into(), true) })); }
        Job::Find(id, w) => { ASKED.store(if w.is_empty() { 0 } else { id as i64 }, SeqCst); ASKED_AT.store(t, SeqCst); find::ask(id, &w); }
        Job::Look => { dress(h); PostMessageW(FindWindowW(wide(&button::keeper_class()).as_ptr(), null()), button::WEAR, theme::index(), 0); work(Work::Set(switches())); let (r, _) = spot(h); with(|m| m.draw(r.right - r.left, r.bottom - r.top)); SetWindowPos(h, HWND_TOPMOST, r.left, r.top, r.right - r.left, r.bottom - r.top, SWP_NOACTIVATE); }
        Job::Colour => { if let Some(c) = own_colour(h) { with(|m| m.act(menu::Act::Accent(Some(c)))); after(h, what, t); return; } }
        Job::Update(s) => step(s), Job::Daily => work(Work::Set(switches())), Job::Bar(on) => bar::want(on), Job::Town(n) => { std::thread::spawn(move || tell(News::Town(weather::find(&n)))); }
        Job::Moves => work(Work::Set(switches())), Job::Behind(p) => work(Work::Behind(p)), Job::Recent(on) => { RECENT.store(on, SeqCst); work(Work::Set(switches())); if on { work(Work::Recent); } }
        Job::Files(on) => { if !on { find::stop(); } ear::listen(on); work(Work::Set(switches())); }
        Job::OnBar(on, key, name) => { let ok = bar::pinned(&key, &name, on); with(|m| m.said = Some(match (ok, on) { (false, _) => (tr("The taskbar didn't answer. Try again.").into(), true), (_, true) => (fill!("{n} is on the taskbar.", n = name), false), _ => (fill!("{n} is no longer pinned to the taskbar.", n = name), false) })); }
        Job::Copy(s) => { let ok = copy(h, &s); if !ok { problems::note(Problem::Clipboard, Detail::None); } with(|m| m.said = Some(if ok { (fill!("Copied: {s}", s = s), false) } else { (tr("Windows' clipboard didn't work. Try again.").into(), true) })); }
        // What stands after it is still to be done: sleeping, locking and shutting down come after the menu is gone.
        Job::Hide => hide(h), Job::End => { shut(h); PostQuitMessage(0); return; }
    } }
    if !SHOWN.load(SeqCst) { return; }
    // What a hand did comes softly: a new page, a light, a little menu. The very first picture is half the new one already.
    let page = with(|m| m.comes(what)).flatten().filter(|_| moves()); let share = if page == Some(true) { 45 } else { 50 };
    let soft = with(|m| { let (w, hh) = (m.cv.w, m.cv.h); match page { Some(true) => m.keep_ground(), Some(false) => m.keep(), None => {} } listen(m); m.draw(w, hh); page.is_some() && { let rise = if page == Some(true) { m.cv.px(10.0) } else { 0 }; m.soften(rise, share as f64 / 100.0) } }).unwrap_or(false); paint(h);
    if soft { let t = now(); SHARE.store(share, SeqCst); LASTS.store(if page == Some(true) { motion::PAGE } else { motion::LIGHT } as i64, SeqCst); LAST_TURN.store(t, SeqCst); TURNS.store(t, SeqCst); motion::beat(h, moving); } if t != 0 { if let Some(c) = CLOCK.get() { let _ = c.send((what, t, now(), 1)); } }
    line(h); access::drawn(|| with(in_words));
} }
/// The line where one types: it stands still at first, and then comes and goes as fast as Windows' own.
unsafe fn line(h: HWND) { unsafe { let t = GetCaretBlinkTime(); if with(|m| m.has_line()).unwrap_or(false) && t != 0 && t != u32::MAX { SetTimer(h, BLINK, t, None); } else { KillTimer(h, BLINK); } } }
unsafe fn copy(h: HWND, s: &str) -> bool { unsafe {
    let w = wide(&s.replace('\n', "\r\n")); if OpenClipboard(h) == 0 { return false; } EmptyClipboard();
    let g = GlobalAlloc(GMEM_MOVEABLE, w.len() * 2); let mut ok = false; if !g.is_null() { let p = GlobalLock(g) as *mut u16; if !p.is_null() { std::ptr::copy_nonoverlapping(w.as_ptr(), p, w.len()); GlobalUnlock(g); ok = !SetClipboardData(13, g).is_null(); } } CloseClipboard(); ok
} }
// ---- carrying a program out of the menu ----

/// Where it would land. `Bar`: one of our own taskbars.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Over { Menu, Bar(isize), Desktop, Theirs, Nothing }
/// Its picture beside the mouse, our taskbar while it is over that, and whether that one said no.
static GHOST: AtomicIsize = AtomicIsize::new(0); static GUEST: AtomicIsize = AtomicIsize::new(0); static REFUSED: AtomicBool = AtomicBool::new(false);
unsafe fn over(h: HWND, p: POINT) -> Over { unsafe {
    let mut r: RECT = std::mem::zeroed(); GetWindowRect(h, &mut r); if p.x >= r.left && p.x < r.right && p.y >= r.top && p.y < r.bottom { return Over::Menu; }
    let w = GetAncestor(WindowFromPoint(p), GA_ROOT); if w.is_null() { return Over::Nothing; } let mut b = [0u16; 80]; let n = GetClassNameW(w, b.as_mut_ptr(), 80).max(0) as usize;
    match String::from_utf16_lossy(&b[..n]).as_str() { c if c == bar::class() => Over::Bar(w as isize), "Progman" | "WorkerW" => beside_bar(p).map_or(Over::Desktop, Over::Bar), "Shell_TrayWnd" | "Shell_SecondaryTrayWnd" => Over::Theirs, _ => Over::Nothing }
} }
/// The desktop shows between the islands of our taskbar. As high as they are it still counts as the taskbar.
unsafe fn beside_bar(p: POINT) -> Option<isize> { unsafe {
    let c = wide(&bar::class()); let mut w = null_mut(); for _ in 0..50 { w = FindWindowExW(null_mut(), w, c.as_ptr(), null()); if w.is_null() { break; } let mut r: RECT = std::mem::zeroed(); if IsWindowVisible(w) != 0 && GetWindowRect(w, &mut r) != 0 && p.y >= r.top && p.y < r.bottom && r.right - r.left > 1 && MonitorFromWindow(w, MONITOR_DEFAULTTONEAREST) == MonitorFromPoint(p, MONITOR_DEFAULTTONEAREST) { return Some(w as isize); } } None
} }
fn at(p: POINT) -> LPARAM { ((p.y as u16 as u32) << 16 | p.x as u16 as u32) as LPARAM }
/// The mouse moved with a program in hand: its picture goes along, and our taskbar makes room where it would stand.
unsafe fn carry(h: HWND) { unsafe {
    let Some((pin, pic, text)) = with(|m| m.carried().map(|c| (c.pin, c.pic.clone(), (GUEST.load(SeqCst) == 0).then(|| format!("{}\t{}", c.key, c.name))))).flatten() else { return }; let mut p = POINT { x: 0, y: 0 }; GetCursorPos(&mut p); let o = over(h, p);
    // Inside the menu the pinned ones are drawn by the menu itself.
    let g = GHOST.load(SeqCst) as HWND; let show = !(pin && o == Over::Menu);
    if show && g.is_null() { if let Some(pic) = &pic { let g = CreateWindowExW(WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_LAYERED | WS_EX_TRANSPARENT, wide("STATIC").as_ptr(), wide("Noren").as_ptr(), WS_POPUP, 0, 0, 1, 1, null_mut(), null_mut(), GetModuleHandleW(null()), null()); if !g.is_null() { bar::float(g, pic, p); ShowWindow(g, SW_SHOWNA); GHOST.store(g as isize, SeqCst); } } log("carry", &[p.x as i64, p.y as i64]); }
    else if !g.is_null() { let half = pic.map_or(0, |p| p.w / 2); SetWindowPos(g, HWND_TOPMOST, p.x - half, p.y - half, 0, 0, SWP_NOSIZE | SWP_NOACTIVATE | if show { SWP_SHOWWINDOW } else { SWP_HIDEWINDOW }); }
    if let Over::Bar(b) = o {
        if let Some(t) = text.filter(|_| !REFUSED.load(SeqCst)) { let v: Vec<u16> = t.encode_utf16().collect(); let c = COPYDATASTRUCT { dwData: bar::GUEST, cbData: v.len() as u32 * 2, lpData: v.as_ptr() as _ }; let mut r = 0usize; let ok = SendMessageTimeoutW(b as HWND, WM_COPYDATA, h as WPARAM, &c as *const _ as LPARAM, SMTO_ABORTIFHUNG | SMTO_BLOCK, 500, &mut r) != 0 && r != 0; if ok { GUEST.store(b, SeqCst); } else { REFUSED.store(true, SeqCst); } }
        let g = GUEST.load(SeqCst); if g != 0 { PostMessageW(g as HWND, bar::HELD, bar::OVER_IT, at(p)); }
    } else { REFUSED.store(false, SeqCst); let g = GUEST.swap(0, SeqCst); if g != 0 { PostMessageW(g as HWND, bar::HELD, bar::GONE, 0); } }
    SetCursor(LoadCursorW(null_mut(), if matches!(o, Over::Nothing | Over::Theirs) || REFUSED.load(SeqCst) { IDC_NO } else { IDC_ARROW }));
} }
/// Let go, or taken back. What it leads to is done by whoever it was given to.
unsafe fn put_down(h: HWND, put: bool, x: i32, y: i32) { unsafe {
    let g = GHOST.swap(0, SeqCst); if g != 0 { DestroyWindow(g as HWND); } let bar = GUEST.swap(0, SeqCst); REFUSED.store(false, SeqCst); let mut p = POINT { x, y }; ClientToScreen(h, &mut p); let c = with(|m| m.carried().map(|c| (c.about.clone(), c.name.clone()))).flatten();
    if bar != 0 { PostMessageW(bar as HWND, bar::HELD, if put && c.is_some() { bar::PUT } else { bar::GONE }, at(p)); } let Some((about, name)) = c.filter(|_| put) else { return };
    let o = over(h, p); log("put", &[p.x as i64, p.y as i64, bar as i64]); match o { Over::Desktop => { with(|m| m.jobs.push(Job::Theirs(theirs::What::Drop, about, name, x, y))); } Over::Theirs => { with(|m| m.said = Some((tr("Noren can only pin to its own taskbar.").into(), true))); } _ => {} }
} }
fn mods() -> (Mods, bool) { let d = |k: u16| unsafe { GetKeyState(k as i32) < 0 }; (Mods { ctrl: d(VK_CONTROL), shift: d(VK_SHIFT) }, d(VK_MENU)) }

/// Another program of ours (Kaidō) asks whether a file is pinned, or wants it pinned: a WM_COPYDATA with its whole path in UTF-16. These numbers never change.
const ASKS: usize = 0x4e80; const PIN: usize = 0x4e81; const UNPIN: usize = 0x4e82; const BAR_PIN: usize = 0x4e83; const BAR_UNPIN: usize = 0x4e84;
/// The answer, as it is afterwards. 0: Noren can't just now, or that file can't be pinned. Otherwise 1, and 2 if it is pinned in the menu, 4 if our taskbar is there, 8 if it is pinned to that.
unsafe fn from_outside(h: HWND, l: LPARAM) -> LRESULT { unsafe {
    if l == 0 { return 0; } let c = &*(l as *const COPYDATASTRUCT); if !(ASKS..=BAR_UNPIN).contains(&c.dwData) || c.lpData.is_null() || c.cbData > 8192 || c.cbData % 2 != 0 { return 0; }
    let v: Vec<u16> = (0..c.cbData as usize / 2).map(|i| (c.lpData as *const u16).add(i).read_unaligned()).collect(); let Ok(p) = String::from_utf16(&v) else { return 0 }; let p = p.trim_end_matches('\0');
    if !apps::runs(p) || matches!(c.dwData, PIN | BAR_PIN) && !apps::away(p) && !std::path::Path::new(p).is_file() { return 0; }
    let Some(a) = with(|m| { if matches!(c.dwData, PIN | UNPIN) { m.pin_file(p, c.dwData == PIN); } m.as_program(p) }) else { return 0 };
    if matches!(c.dwData, PIN | UNPIN) { after(h, "news", 0); if !SHOWN.load(SeqCst) { ready(h); } } else if c.dwData != ASKS { bar::pinned(&a.key, &a.name, c.dwData == BAR_PIN); }
    1 + if with(|m| m.has_file(p)).unwrap_or(false) { 2 } else { 0 } + match bar::has(&a.key, &a.name) { None => 0, Some(false) => 4, Some(true) => 12 }
} }
unsafe extern "system" fn proc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT { unsafe {
    let (x, y) = ((l & 0xffff) as i16 as i32, (l >> 16 & 0xffff) as i16 as i32); let t = now();
    match m {
        hook::PING => { hook::HEARD.store(w as u32, SeqCst); return 0; }
        WM_HOTKEY | hook::ASK => { if SHOWN.load(SeqCst) { hide(h); } else { open(h, hook::AT.load(SeqCst)); } return 0; }
        button::CLICK => { if SHOWN.load(SeqCst) { hide(h); } else { SCREEN.store(w as isize, SeqCst); THERE.store(l != 0, SeqCst); open(h, t); } return 0; }
        button::SIDE => { MIDDLE.store(w != 0, SeqCst); if !SHOWN.load(SeqCst) { ready(h); } return 0; }
        LEAVE => { shut(h); PostQuitMessage(0); return 0; }
        WM_COPYDATA => return from_outside(h, l),
        OPEN => { if !SHOWN.load(SeqCst) { open(h, t); } if w == 1 && SHOWN.load(SeqCst) { with(|m| m.go(menu::View::Set)); after(h, "news", 0); } return 0; }
        NEWS => {
            let v = std::mem::take(&mut *POST.lock().unwrap_or_else(|e| e.into_inner()));
            // Answers about files that nobody waits for any more change nothing.
            let mut late = 0; let mut only = true; let mut town = false;
            with(|m| for n in v { if !matches!(n, News::Files(_)) { only = false; } match n { News::Files(r) => { let id = r.id as i64; if SHOWN.load(SeqCst) && m.set_files(r) { only = false; if ASKED.load(SeqCst) == id { late = ASKED_AT.swap(0, SeqCst); } } } News::Apps(v) => m.set_apps(v), News::Icon(k, p) => m.set_icon(&k, p), News::Pins(v) => { m.pins = v; m.bin_named(); } News::Places(v) => m.places = v, News::Behind(p) => m.behind = p.map(std::sync::Arc::new), News::Recent(v) => if m.recent_on { m.set_recent(v, SHOWN.load(SeqCst)); }, News::Started(k, r) => { m.started(&k, r); } News::SignIn(on) => m.sign_in = on, News::Said(s, bad) => if SHOWN.load(SeqCst) { m.said = Some((s, bad)); }, News::Kin(k, l) => { m.kin = k; m.installed = l; } News::Theirs(n, v) => { m.set_theirs(n, v); } News::Fresh(f, asked) => if asked || matches!(m.fresh_, menu::Fresh::Quiet | menu::Fresh::Newest | menu::Fresh::Nothing) { m.fresh_ = f; }, News::Say(s) => m.said = Some((tr(s).into(), true)), News::Town(r) => m.said = Some(match r { Ok(p) if weather::keep(&p) => { m.town = p.name; m.weather = true; town = true; (fill!("The weather is that of {p} now.", p = m.town), false) } Ok(_) => (tr("That couldn't be saved. Is the drive full?").into(), true), Err(weather::Fail::Nowhere) => (tr("No place is called that.").into(), true), Err(_) => (tr("The weather service didn't answer. Try again later.").into(), true) }) } });
            if town { work(Work::Set(switches())); }
            if only { return 0; } dress(h); if SHOWN.load(SeqCst) { after(h, if late != 0 { "files" } else { "news" }, late); } else { with(|m| m.jobs.clear()); ready(h); } return 0;
        }
        WM_TIMER if w == WAITED => { KillTimer(h, WAITED); if with(|m| { let b = m.busy.is_some(); m.no_answer(); b }).unwrap_or(false) { problems::note(Problem::Start, Detail::None); after(h, "", 0); } return 0; }
        motion::TICK => { tick(h); return 0; }
        // Only the line itself is painted.
        WM_TIMER if w == BLINK => { if let Some(r) = with(|m| m.blink()).flatten() { let d = GetDC(h); with(|m| m.cv.onto(d, r)); ReleaseDC(h, d); } else { KillTimer(h, BLINK); } return 0; }
        // "Today" becomes "yesterday" while nobody looks.
        WM_TIMER if w == FRESH => { if !SHOWN.load(SeqCst) { ready(h); } return 0; }
        WM_PAINT => { let mut p = std::mem::zeroed(); let d = BeginPaint(h, &mut p); with(|m| { let r = m.cv.full(); m.cv.onto(d, r) }); EndPaint(h, &p); return 0; }
        WM_ERASEBKGND => return 1,
        // Never as if it lay behind: there the blurred background turns into a plain grey, seen for a moment while it opens.
        WM_NCACTIVATE => return DefWindowProcW(h, m, 1, -1),
        WM_GETOBJECT => if let Some(r) = access::ask(h, w, l) { return r; },
        access::WM_ACCESS => { if w != access::LOOK { if SHOWN.load(SeqCst) && with(|m| m.told_to(w, l as u64)).unwrap_or(false) { after(h, "", 0); } } else { access::looked(h, with(in_words)); } return 0; }
        WM_SETFOCUS => { access::front(); return 0; }
        // Somebody clicked elsewhere, or another program came to the front.
        WM_ACTIVATE => { if w & 0xffff == 0 && !CHOOSING.load(SeqCst) { hide(h); } return 0; }
        WM_LBUTTONDOWN => { SetCapture(h); with(|m| m.press(x, y)); after(h, "lit", t); return 0; }
        WM_LBUTTONUP => { put_down(h, true, x, y); with(|m| m.release(x, y)); if GetCapture() == h { ReleaseCapture(); } after(h, "click", t); return 0; }
        WM_CAPTURECHANGED => { put_down(h, false, 0, 0); with(|m| m.lost()); return 0; }
        WM_RBUTTONUP => { with(|m| m.right(x, y)); after(h, "right", t); return 0; }
        WM_MOUSEMOVE => { TrackMouseEvent(&mut TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: h, dwHoverTime: 0 }); let new = with(|m| m.moved(x, y)).unwrap_or(false); carry(h); if new { after(h, "hover", t); } return 0; }
        0x02A3 => { if with(|m| m.moved(-1, -1)).unwrap_or(false) { after(h, "hover", 0); } return 0; }
        WM_MOUSEWHEEL => { let n = (w >> 16) as u16 as i16 as i32; with(|m| { let rows = if m.view == menu::View::Home { 1 } else { 3 }; m.wheel(if n.abs() >= 120 { n / 120 * rows } else { n.signum() }) }); after(h, "", 0); return 0; }
        WM_KEYDOWN | WM_SYSKEYDOWN => {
            let (md, alt) = mods(); if alt && w as u16 == VK_F4 { hide(h); return 0; }
            // Esc while something is carried is meant for that alone.
            if w as u16 == VK_ESCAPE && with(|m| m.carried().is_some()).unwrap_or(false) { ReleaseCapture(); after(h, "", 0); return 0; }
            let k = match w as u16 { VK_UP => Key::Up, VK_DOWN => Key::Down, VK_LEFT => Key::Left, VK_RIGHT => Key::Right, VK_PRIOR => Key::PageUp, VK_NEXT => Key::PageDown, VK_HOME => Key::Home, VK_END => Key::End, VK_RETURN if l >> 30 & 1 == 0 => Key::Enter, VK_ESCAPE => Key::Escape, VK_BACK => Key::Back, VK_TAB => Key::Tab, VK_APPS => Key::Menu, VK_F10 if md.shift => Key::Menu, c @ 0x31..=0x39 if md.ctrl && !alt => Key::Digit((c - 0x30) as usize), c @ 0x41..=0x5a if md.ctrl && !alt => Key::Letter(c as u8 as char), _ => return DefWindowProcW(h, m, w, l) };
            with(|m| m.key(k, md)); after(h, "key", t); return 0;
        }
        WM_CHAR => { let (md, alt) = mods(); if !(md.ctrl ^ alt) && w >= 32 { with(|m| if (0xd800..0xe000).contains(&w) { half(m, w as u16) } else { m.letter(w as u16) }); after(h, "letter", t); } return 0; }
        // Typing Japanese: the word being made stands where the next letter comes.
        WM_IME_STARTCOMPOSITION => { let c = ImmGetContext(h); if !c.is_null() { let (cx, cy) = with(|m| m.caret).unwrap_or((0, 0)); ImmSetCompositionWindow(c, &COMPOSITIONFORM { dwStyle: CFS_POINT, ptCurrentPos: POINT { x: cx, y: cy }, rcArea: std::mem::zeroed() }); ImmReleaseContext(h, c); } }
        WM_DISPLAYCHANGE | WM_DPICHANGED | WM_SETTINGCHANGE => { if m == WM_SETTINGCHANGE && l != 0 { let p = l as *const u16; if "Environment\0".encode_utf16().enumerate().all(|(i, c)| *p.add(i) == c) { std::thread::spawn(launch::around); } if dress(h) { if SHOWN.load(SeqCst) { after(h, "", 0); } else { ready(h); } } } if m != WM_SETTINGCHANGE || w as u32 == SPI_SETWORKAREA { if SHOWN.load(SeqCst) { hide(h); } else { ready(h); } } return 0; }
        // After sleeping, Windows may have taken the listener away.
        WM_POWERBROADCAST => { hook::again(); if !SHOWN.load(SeqCst) { ready(h); } return 1; }
        WM_ENDSESSION if w != 0 => { settle(); problems::finish(); std::process::exit(0); }
        WM_CLOSE => { hide(h); return 0; }
        WM_DESTROY => { access::close(h); PostQuitMessage(0); return 0; }
        _ => {}
    }
    DefWindowProcW(h, m, w, l)
} }
/// Rare characters come in two halves.
fn half(m: &mut Menu, c: u16) { static FIRST: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0); if c < 0xdc00 { FIRST.store(c as u32, SeqCst); } else if let Some(Ok(c)) = char::decode_utf16([FIRST.swap(0, SeqCst) as u16, c]).next() { m.word(&c.to_string()); } }

// ---- the other threads ----

/// Reads and writes, one thing after the other, so that the window never waits for a drive.
fn keeper(rx: mpsc::Receiver<Work>, px: i32) { unsafe {
    let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_APARTMENTTHREADED); let home = home();
    let mut apps = apps::kept(&home); let pins = apps::pins(&home); let first = pins.is_none(); let mut pins = pins.unwrap_or_default(); let had = !apps.is_empty();
    if had { tell(News::Apps(apps.clone())); } tell(News::Pins(pins.clone())); tell(News::Places(apps::places())); tell(News::SignIn(door::with_windows())); log("kept", &[now(), apps.len() as i64]); launch::around(); if let Some(p) = wall::kept(&home) { tell(News::Behind(Some(p))); }
    SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_BELOW_NORMAL); let mut todo = Some(Work::Look); let mut near: Option<(kin::All, installed::List)> = None; let mut first = first; let mut known = recent::Known::default(); let mut lately = || { if let Some(d) = recent::folder().filter(|_| RECENT.load(SeqCst)) { let v = recent::read(&d, &mut known); log("recent", &[now(), v.len() as i64]); tell(News::Recent(v)); } }; lately();
    loop {
        let w = match todo.take() { Some(w) => w, None => match rx.recv() { Ok(w) => w, Err(_) => return } };
        match w {
            Work::Look => { DUE.store(false, SeqCst);
                { let k = (kin::read(), installed::read()); if near.as_ref() != Some(&k) { near = Some(k.clone()); tell(News::Kin(k.0, k.1)); } }
                LOOKED.store(now(), SeqCst); let mut v = apps::scan(&apps, &pins); if first { first = false; pins = apps::first_pins(&home, &v); apps::keep_pins(&home, &pins); v = apps::scan(&v, &pins); tell(News::Pins(pins.clone())); } /* So that nobody waits for it at the first right click. */ for a in &v { launch::may_admin(&a.how); }
                let same = v.len() == apps.len() && v.iter().zip(&apps).all(|(a, b)| a.key == b.key && a.stamp == b.stamp && a.how == b.how); if !same { tell(News::Apps(v.clone())); } log("looked", &[now(), v.len() as i64]);
                let top: HashSet<String> = pins.iter().map(|p| p.key.clone()).collect(); let got = Mutex::new(vec![]); apps::icons(&v, px, &top, |i, p| { tell(News::Icon(v[i].key.clone(), Pic { w: p.w, h: p.h, px: p.px.clone() })); got.lock().unwrap().push((i, p)); });
                let got = got.into_inner().unwrap(); let new = !got.is_empty(); for (i, p) in got { v[i].pic = Some(std::sync::Arc::new(p)); } apps = v; if new || !same { apps::keep(&home, &apps); } log("icons", &[now(), new as i64]); todo = Some(Work::Bin);
            }
            Work::Bin => if let Some(a) = apps.iter_mut().find(|a| a.key == apps::BIN) { let s = 1 + apps::bin_full() as u64; if s != a.stamp { if let Some(p) = apps::icon(a, px) { tell(News::Icon(a.key.clone(), Pic { w: p.w, h: p.h, px: p.px.clone() })); a.pic = Some(std::sync::Arc::new(p)); a.stamp = s; log("bin", &[s as i64]); apps::keep(&home, &apps); } } },
            // One that was pinned from a file is no program of the list yet.
            Work::Pins(v) => { if v.iter().any(|p| pins.iter().all(|o| o.key != p.key) && apps.iter().all(|a| a.key != p.key)) { todo = Some(Work::Look); } pins = v; }
            Work::Recent => lately(),
            Work::Behind(None) => { if wall::keep(&home, None) { tell(News::Behind(None)); } else { tell(News::Say(key("The picture couldn't be taken away."))); } }
            Work::Behind(Some(f)) => match wall::make(&f) { Some(p) => { if !wall::keep(&home, Some(&p)) { tell(News::Say(key("The picture couldn't be kept."))); } tell(News::Behind(Some(p))); } None => tell(News::Say(key("Windows can't read that picture."))) },
            Work::Set(_) => {}
            Work::SignIn(on) => { if let Err(c) = door::set_with_windows(on) { problems::note(Problem::SignIn, Detail::System(c as i32)); tell(News::Say(key("Windows didn't change that."))); } tell(News::SignIn(door::with_windows())); }
        }
    }
} }
/// Something was installed or removed: the two Start menu folders changed.
fn watch() { unsafe {
    use windows_sys::Win32::Storage::FileSystem::*; let mut h: Vec<HANDLE> = apps::roots().iter().map(|r| FindFirstChangeNotificationW(wide(&r.to_string_lossy()).as_ptr(), 1, FILE_NOTIFY_CHANGE_FILE_NAME | FILE_NOTIFY_CHANGE_DIR_NAME | FILE_NOTIFY_CHANGE_LAST_WRITE)).filter(|h| *h != INVALID_HANDLE_VALUE).collect(); if h.is_empty() { return; }
    loop { let r = WaitForMultipleObjects(h.len() as u32, h.as_ptr(), 0, INFINITE); if r as usize >= h.len() { return; } std::thread::sleep(Duration::from_millis(1500)); /* A folder that is gone says so for ever. */ h.retain(|x| WaitForSingleObject(*x, 0) != WAIT_OBJECT_0 || FindNextChangeNotification(*x) != 0 || { FindCloseChangeNotification(*x); false }); work(Work::Look); if h.is_empty() { return; } }
} }
/// A file was opened: Windows noted it.
fn watch_recent() { unsafe {
    use windows_sys::Win32::Storage::FileSystem::*; let Some(d) = recent::folder() else { return }; let h = FindFirstChangeNotificationW(wide(&d.to_string_lossy()).as_ptr(), 0, FILE_NOTIFY_CHANGE_FILE_NAME | FILE_NOTIFY_CHANGE_LAST_WRITE); if h == INVALID_HANDLE_VALUE { return; }
    loop { if WaitForSingleObject(h, INFINITE) != WAIT_OBJECT_0 { return; } std::thread::sleep(Duration::from_millis(1000)); if FindNextChangeNotification(h) == 0 { return; } if RECENT.load(SeqCst) { work(Work::Recent); } }
} }
/// How long opening took until it was on the screen. One line a day, numbers only, so that a slow moment can be seen afterwards.
fn clock(rx: mpsc::Receiver<(&'static str, i64, i64, i64)>) { unsafe {
    let k = per_ms(); let mut day = String::new(); let mut v: Vec<f64> = vec![]; let f = home().join("speed.txt"); /* Never a time before now: right after a start of the PC there is none. */ let mut wrote: Option<Instant> = None;
    while let Ok(first) = rx.recv() {
        // What was drawn by now is on the screen after one wait, all of it together. What comes during the wait has to wait for the next.
        let mut lot = vec![first]; lot.extend(rx.try_iter()); DwmFlush(); let t = now(); for (what, asked, drawn, more) in &lot { log(what, &[*asked, *drawn, t, *more]); }
        let Some((_, asked, ..)) = lot.iter().find(|x| x.0 == "open" && x.1 != 0) else { continue };
        let mut s = std::mem::zeroed(); windows_sys::Win32::System::SystemInformation::GetLocalTime(&mut s); let d = format!("{:04}-{:02}-{:02}", s.wYear, s.wMonth, s.wDay); if d != day { day = d; v.clear(); } v.push((t - asked) as f64 / k);
        if wrote.is_none_or(|w| w.elapsed() > Duration::from_secs(30)) { wrote = Some(Instant::now()); let mut o = v.clone(); o.sort_by(f64::total_cmp); let line = format!("{day}  opened {}, middle {:.0} ms, slowest {:.0} ms, over 100 ms: {}", o.len(), o[o.len() / 2], o[o.len() - 1], o.iter().filter(|x| **x > 100.0).count()); let old: Vec<String> = std::fs::read_to_string(&f).unwrap_or_default().lines().filter(|l| !l.starts_with(&day)).map(Into::into).collect(); let from = old.len().saturating_sub(60); let mut all = old[from..].join("\n"); if !all.is_empty() { all.push('\n'); } apps::write(&f, (all + &line + "\n").as_bytes()); }
    }
} }

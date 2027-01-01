//! What stands at the right of our taskbar: the small signs of other programs, sound and network. And how far a program has got, for its icon.
//!
//! Programs look for a window named as Windows' own taskbar and tell it about their sign. Ours goes by that name, stands before Windows' own, and hands
//! everything on to it: so nothing is lost when ours ends. It lives on a thread of its own, and a hanging Explorer holds up nobody but the one who asks.
use crate::{apps::Pic, now, wide};
use std::{collections::HashMap, ptr::{null, null_mut}, sync::{atomic::{AtomicBool, AtomicI64, AtomicIsize, AtomicU32, Ordering::*}, mpsc, Arc, Mutex, MutexGuard, OnceLock}, time::Duration};
use windows_sys::Win32::{Foundation::*, Graphics::Gdi::*, System::{DataExchange::COPYDATASTRUCT, LibraryLoader::GetModuleHandleW, Registry::*, Threading::*}, UI::WindowsAndMessaging::*};

/// By it our window is told from Windows' own of the same name, from any program of ours.
pub const OURS: &str = "NorenBar";
pub fn ours(h: HWND) -> bool { !unsafe { GetPropW(h, wide(OURS).as_ptr()) }.is_null() }

#[derive(Clone)]
pub struct Sign { /** What it is known by after a new start: its program and number, or the number it gave itself. Empty: nobody knows. */ pub name: String, wnd: isize, id: u32, guid: Option<[u8; 16]>, call: u32, version: u32, hidden: bool, pub tip: String, pub pic: Option<Arc<Pic>>, /** Windows shows it without the arrow. */ pub shown: bool }
impl Sign { pub fn key(&self) -> (isize, u32) { (self.wnd, self.id) } }
/// How far a program has got. `kind`: 1 without an end, 2 ordinary, 4 failed, 8 paused.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Way { pub part: f32, pub kind: u32 }
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub enum Net { #[default] None, Cable, Air }
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct Ears { pub net: Net, /** In hundredths. None: nothing to hear with. */ pub loud: Option<u8>, pub mute: bool, /** How full the battery is, and whether it is being filled. None: there is none. */ pub power: Option<(u8, bool)> }
static SIGNS: Mutex<Vec<Sign>> = Mutex::new(vec![]); static WAYS: Mutex<Option<HashMap<isize, Way>>> = Mutex::new(None); static NOTES: Mutex<Option<HashMap<isize, Arc<Pic>>>> = Mutex::new(None); static EARS: Mutex<Ears> = Mutex::new(Ears { net: Net::None, loud: None, mute: false, power: None });
static TO: AtomicIsize = AtomicIsize::new(0); static SAYS: AtomicU32 = AtomicU32::new(0); static SIZE: AtomicU32 = AtomicU32::new(16); static SLOW: AtomicI64 = AtomicI64::new(0); static TOLD: AtomicI64 = AtomicI64::new(0); static SECOND: AtomicBool = AtomicBool::new(false);
fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> { m.lock().unwrap_or_else(|e| e.into_inner()) }
/// Said once, however much changes until it is heard: a program that never stops changing must not keep the bar from everything else.
static SAID: AtomicBool = AtomicBool::new(false); pub fn heard() { SAID.store(false, SeqCst); }
/// Before anybody listens nothing is said: Windows takes a message to nobody without a complaint, and then nothing would ever be heard again.
pub fn news() { unsafe { if TO.load(SeqCst) == 0 { return; } if !SAID.swap(true, SeqCst) && PostMessageW(TO.load(SeqCst) as HWND, SAYS.load(SeqCst), 0, 0) == 0 { heard(); } } }
/// All there are, those Windows shows without the arrow last, beside the clock.
pub fn all() -> Vec<Sign> { let mut v: Vec<Sign> = lock(&SIGNS).iter().filter(|s| !s.hidden && s.pic.is_some()).cloned().collect(); ordered(&mut v, &lock(&MINE)); v }
/// What somebody put in its place by hand, in that order: its name, and whether it stands beside the clock. Kept in a file of ours, Windows' own list stays as it is.
static MINE: Mutex<Vec<(String, bool)>> = Mutex::new(vec![]);
fn ordered(v: &mut [Sign], mine: &[(String, bool)]) { let at = |s: &Sign| if s.name.is_empty() { None } else { mine.iter().position(|m| m.0 == s.name) }; for s in v.iter_mut() { if let Some(i) = at(s) { s.shown = mine[i].1; } } v.sort_by_key(|s| (s.shown, at(s).unwrap_or(usize::MAX))); }
/// The new order. Those that aren't there just now stay behind the one they stood behind.
fn merged(old: &[(String, bool)], new: Vec<(String, bool)>) -> Vec<(String, bool)> { let mut v: Vec<(String, bool)> = vec![]; for n in new { if !n.0.is_empty() && !v.iter().any(|x| x.0 == n.0) { v.push(n); } }
    for (i, o) in old.iter().enumerate() { if v.iter().any(|x| x.0 == o.0) { continue; } let at = old[..i].iter().rev().find_map(|b| v.iter().position(|x| x.0 == b.0)).map_or(0, |p| p + 1); v.insert(at, o.clone()); } v.truncate(500); v }
fn list() -> std::path::PathBuf { crate::home().join("bar signs.txt") }
pub fn keep(new: Vec<(String, bool)>) { let mut m = lock(&MINE); *m = merged(&m, new); crate::apps::write(&list(), m.iter().map(|(n, on)| format!("{}\t{n}\n", *on as u8)).collect::<String>().as_bytes()); }
fn kept(s: &str) -> Vec<(String, bool)> { s.lines().filter_map(|l| l.split_once('\t')).filter(|x| !x.1.is_empty()).map(|(on, n)| (n.to_string(), on == "1")).take(500).collect() }
pub fn way(wins: &[isize]) -> Option<Way> { let w = lock(&WAYS); let m = w.as_ref()?; wins.iter().filter_map(|h| m.get(h)).copied().next() }
/// The small picture a program has put on its icon.
pub fn note(wins: &[isize]) -> Option<Arc<Pic>> { let n = lock(&NOTES); let m = n.as_ref()?; wins.iter().find_map(|h| m.get(h)).cloned() }
pub fn ears() -> Ears { *lock(&EARS) }

// ---- what programs send ----

/// As Windows documents NOTIFYICONDATAW, with handles of 32 bits whatever the program is. Two numbers come before it.
#[repr(C)] #[derive(Clone, Copy)]
struct Note { size: u32, wnd: u32, id: u32, flags: u32, call: u32, icon: u32, tip: [u16; 128], state: u32, mask: u32, info: [u16; 256], version: u32, info_title: [u16; 64], info_flags: u32, guid: [u8; 16], balloon: u32 }
/// Takes a message apart. Whatever is cut off counts as empty.
fn apart(b: &[u8]) -> Option<(u32, Note)> {
    if b.len() < 8 + 24 { return None; } let mut all = vec![0u8; 8 + size_of::<Note>()]; let n = b.len().min(all.len()); all[..n].copy_from_slice(&b[..n]); let what = u32::from_ne_bytes(all[4..8].try_into().unwrap());
    Some((what, unsafe { std::ptr::read_unaligned(all[8..].as_ptr() as *const Note) }))
}
/// Sound, network and battery of Windows itself: ours has its own for them.
fn windows_own(g: &[u8; 16]) -> bool { matches!(u32::from_ne_bytes(g[..4].try_into().unwrap()), 0x7820ae73..=0x7820ae76) }
/// Keeps the list. Some only change their sign when a taskbar is new (Windows Security): with everything in it that counts as a new one, with less they are told no, and add it. True: the program hears that it worked. The second one: something to be seen changed.
fn take(v: &mut Vec<Sign>, what: u32, d: &Note, pic: impl FnOnce(isize) -> Option<Pic>, of: impl FnOnce(isize) -> (String, bool)) -> (bool, bool) {
    let guid = (d.flags & 0x20 != 0).then_some(d.guid); if guid.is_some_and(|g| windows_own(&g)) { return (false, false); } let wnd = d.wnd as i32 as isize; let at = v.iter().position(|s| if guid.is_some() { s.guid == guid } else { s.guid.is_none() && s.wnd == wnd && s.id == d.id });
    match what {
        2 => { if let Some(i) = at { v.remove(i); } (at.is_some(), at.is_some()) } 4 => { if let Some(i) = at { v[i].version = d.version; } (at.is_some(), false) } 0 | 1 => {
            let i = match at { Some(i) => i, None if (what == 0 || d.flags & 3 == 3) && v.len() < 512 && v.iter().filter(|s| s.wnd == wnd).count() < 64 => { let (exe, shown) = of(wnd); let name = match guid { Some(g) => g.iter().map(|b| format!("{b:02x}")).collect(), None if exe.is_empty() => String::new(), None => format!("{}|{}", exe.replace(['\t', '\n', '\r'], " "), d.id) }; v.push(Sign { name, wnd, id: d.id, guid, call: 0, version: 0, hidden: false, tip: String::new(), pic: None, shown }); v.len() - 1 } None => return (false, false) }; let s = &mut v[i]; let mut new = at.is_none(); if d.wnd != 0 { s.wnd = wnd; }
            if d.flags & 1 != 0 { s.call = d.call; } if d.flags & 2 != 0 { let p = pic(d.icon as i32 as isize).map(Arc::new); new |= p != s.pic; s.pic = p; } if d.flags & 4 != 0 { s.tip = String::from_utf16_lossy(&d.tip[..d.tip.iter().position(|c| *c == 0).unwrap_or(128)]); }
            if d.flags & 8 != 0 && d.mask & 1 != 0 { let h = d.state & 1 != 0; new |= h != s.hidden; s.hidden = h; } (true, new)
        } _ => (at.is_some(), false)
    }
}
/// Drawn on black and on white: the difference says what is see-through. As Kaidō does it.
pub fn of_icon(h: HICON, size: i32) -> Option<Pic> { unsafe {
    if h.is_null() { return None; } let mut f: BITMAPINFO = std::mem::zeroed(); f.bmiHeader = BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: size, biHeight: -size, biPlanes: 1, biBitCount: 32, ..std::mem::zeroed() }; let mut p = null_mut(); let dc = CreateCompatibleDC(null_mut()); let b = CreateDIBSection(dc, &f, DIB_RGB_COLORS, &mut p, null_mut(), 0); if b.is_null() { DeleteDC(dc); return None; } let old = SelectObject(dc, b as _);
    let s = std::slice::from_raw_parts_mut(p as *mut u32, (size * size) as usize); let mut ok = true; let mut one = |back: u32| { s.fill(back); ok &= DrawIconEx(dc, 0, 0, h, size, size, 0, null_mut(), DI_NORMAL) != 0; GdiFlush(); s.iter().map(|p| p & 0xffffff).collect::<Vec<_>>() }; let (k, l) = (one(0), one(0xffffff));
    SelectObject(dc, old); DeleteObject(b as _); DeleteDC(dc); ok.then(|| Pic { w: size, h: size, px: k.iter().zip(&l).map(|(k, l)| (255 - ((l >> 8 & 255) as i32 - (k >> 8 & 255) as i32).clamp(0, 255) as u32) << 24 | k).collect() })
} }
/// Whether Windows shows the signs of this program without its arrow. Only read.
fn promoted(wnd: isize) -> (String, bool) { let e = exe_of(wnd); let on = !e.is_empty() && listed(&e); (e, on) }
fn exe_of(wnd: isize) -> String { unsafe {
    let mut p = 0; GetWindowThreadProcessId(wnd as HWND, &mut p); let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, p); if h.is_null() { return String::new(); } let mut b = vec![0u16; 32768]; let mut n = b.len() as u32; let ok = QueryFullProcessImageNameW(h, 0, b.as_mut_ptr(), &mut n); CloseHandle(h); if ok == 0 { return String::new(); } String::from_utf16_lossy(&b[..n as usize]).to_lowercase()
} }
fn listed(exe: &str) -> bool { unsafe {
    let mut k = null_mut(); if RegOpenKeyExW(HKEY_CURRENT_USER, wide(r"Control Panel\NotifyIconSettings").as_ptr(), 0, KEY_READ, &mut k) != 0 { return false; } let mut found = false;
    for i in 0..2000 { let mut name = [0u16; 64]; let mut len = 64; if RegEnumKeyExW(k, i, name.as_mut_ptr(), &mut len, null(), null_mut(), null_mut(), null_mut()) != 0 { break; } let (mut on, mut four) = (0u32, 4u32); if RegGetValueW(k, name.as_ptr(), wide("IsPromoted").as_ptr(), RRF_RT_REG_DWORD, null_mut(), &mut on as *mut _ as _, &mut four) != 0 || on == 0 { continue; }
        let mut v = [0u16; 1024]; let mut len = 2048u32; if RegGetValueW(k, name.as_ptr(), wide("ExecutablePath").as_ptr(), RRF_RT_REG_SZ, null_mut(), v.as_mut_ptr() as _, &mut len) == 0 { let v = String::from_utf16_lossy(&v[..(len as usize / 2).saturating_sub(1)]).to_lowercase(); if same(exe, &v) { found = true; break; } } } RegCloseKey(k); found
} }
/// Windows writes a known folder as its number in brackets.
fn same(exe: &str, kept: &str) -> bool { match kept.strip_prefix('{').and_then(|k| k.split_once('}')) { Some((_, rest)) => rest.len() > 4 && exe.ends_with(rest), None => exe == kept } }

fn real() -> HWND { let mut h = null_mut(); loop { h = unsafe { FindWindowExW(null_mut(), h, wide("Shell_TrayWnd").as_ptr(), null()) }; if h.is_null() || !ours(h) { return h; } } }
/// Handed on to Windows' own. One that doesn't answer isn't asked again for a while.
unsafe fn on(to: HWND, m: u32, w: WPARAM, l: LPARAM) -> Option<usize> { unsafe { if to.is_null() || now() < SLOW.load(SeqCst) { return None; } let mut r = 0; if SendMessageTimeoutW(to, m, w, l, SMTO_ABORTIFHUNG, 400, &mut r) != 0 { return Some(r); } SLOW.store(now() + (5000.0 * crate::per_ms()) as i64, SeqCst); None } }
unsafe extern "system" fn proc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT { unsafe {
    match m {
        WM_COPYDATA if l != 0 => {
            let c = &*(l as *const COPYDATASTRUCT); let theirs = on(real(), m, w, l); if c.dwData != 1 || c.lpData.is_null() || c.cbData > 65536 { return theirs.unwrap_or(0) as LRESULT; }
            let Some((what, d)) = apart(std::slice::from_raw_parts(c.lpData as *const u8, c.cbData as usize)) else { return theirs.unwrap_or(0) as LRESULT };
            let own = d.flags & 0x20 != 0 && windows_own(&d.guid); let (ok, new) = take(&mut lock(&SIGNS), what, &d, |i| of_icon(i as HICON, SIZE.load(SeqCst) as i32), promoted); if new { news(); } return (ok || theirs.unwrap_or(0) != 0 && (own || what != 1)) as LRESULT;
        }
        // Among them the question whether programs may disturb just now. An answer that isn't Windows' own silences them (Discord).
        WM_USER..=0xbfff => return on(real(), m, w, l).unwrap_or(0) as LRESULT,
        WM_TIMER => { stand(h); lead(GetPropW(h, wide(ROW).as_ptr()) as HWND); let mut v = lock(&SIGNS); let n = v.len(); v.retain(|s| IsWindow(s.wnd as HWND) != 0); let gone = n != v.len(); drop(v); if let Some(w) = lock(&WAYS).as_mut() { w.retain(|h, _| IsWindow(*h as HWND) != 0); } if let Some(n) = lock(&NOTES).as_mut() { n.retain(|h, _| IsWindow(*h as HWND) != 0); } if DIRTY.swap(false, SeqCst) { let _ = std::fs::write(marks(), packed()); } if gone { news(); } return 0; }
        WM_CLOSE => return 0, _ => {}
    } DefWindowProcW(h, m, w, l)
} }
/// Windows' own row of programs. It is asked about them, its taskbar about everything else.
fn band() -> HWND { unsafe { let r = real(); if r.is_null() { return r; } let b = GetPropW(r, wide(WAS).as_ptr()) as HWND; if b.is_null() { GetPropW(r, wide(ROW).as_ptr()) as HWND } else { b } } }
/// Programs look for the row once, by this mark on the taskbar they find, and keep to it for as long as it lives. One that found Windows' own taskbar instead of
/// ours, in the moment that one stood in front, would never be heard here again (Discord's number). So both lead to ours, and Windows' own mark is kept beside it.
const ROW: &str = "TaskbandHWND"; const WAS: &str = "NorenRow";
unsafe fn lead(ours: HWND) { unsafe { let r = real(); if r.is_null() || crate::bar::over() { return; } let b = GetPropW(r, wide(ROW).as_ptr()) as HWND; if b == ours { return; } if !b.is_null() && IsWindow(b) != 0 && { let of = |h: HWND| { let mut p = 0; GetWindowThreadProcessId(h, &mut p); p }; of(b) == of(r) } { SetPropW(r, wide(WAS).as_ptr(), b as _); } if !GetPropW(r, wide(WAS).as_ptr()).is_null() { SetPropW(r, wide(ROW).as_ptr(), ours as _); } } }
/// Nobody finds a row for now: programs look again the next time they have something to say. For the moments in which ours is still on its way, at sign-in and
/// between two of them: whoever finds Windows' own then keeps to it, and is never heard here (Discord, started in the same second as ours).
pub fn hold() { unsafe { let r = real(); if r.is_null() || !crate::bar::finished(r) { return; } let b = GetPropW(r, wide(ROW).as_ptr()) as HWND; if b.is_null() { return; } if IsWindow(b) != 0 { if owner(b) != owner(r) { return; } SetPropW(r, wide(WAS).as_ptr(), b as _); } if !GetPropW(r, wide(WAS).as_ptr()).is_null() { RemovePropW(r, wide(ROW).as_ptr()); } } }
unsafe fn owner(h: HWND) -> u32 { let mut p = 0; unsafe { GetWindowThreadProcessId(h, &mut p) }; p }
/// Windows' own taskbar leads to ours.
pub fn led() -> bool { unsafe { let r = real(); if r.is_null() { return false; } let b = GetPropW(r, wide(ROW).as_ptr()) as HWND; !b.is_null() && IsWindow(b) != 0 && owner(b) != owner(r) } }
/// Another one of ours comes at once: meanwhile programs are to find none, instead of Windows' own.
pub static AGAIN: AtomicBool = AtomicBool::new(false);
pub fn unlead_all() { AGAIN.store(false, SeqCst); let r = real(); if !r.is_null() { unlead(r); } }
/// Windows' own mark back in its place.
pub fn unlead(taskbar: HWND) { if AGAIN.load(SeqCst) { hold(); return; } unsafe { let b = GetPropW(taskbar, wide(WAS).as_ptr()); if !b.is_null() { SetPropW(taskbar, wide(ROW).as_ptr(), b); RemovePropW(taskbar, wide(WAS).as_ptr()); } } }
/// What programs say about their own place in the row. A window of its own, as with Windows: the same numbers mean something else to the taskbar itself.
unsafe extern "system" fn row(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT { unsafe {
    match m {
        // How far a program has got: the value of 65534, and its kind.
        0x440 | 0x441 => { let mut g = lock(&WAYS); let v = g.get_or_insert_with(HashMap::new); let e = v.entry(w as isize).or_insert(Way { part: 0.0, kind: 2 }); let was = *e; if m == 0x440 { e.part = (l as u32 as f32 / 65534.0).clamp(0.0, 1.0); if e.kind < 2 { e.kind = 2; } } else { e.kind = l as u32 & 15; } let e = *e; if e.kind == 0 { v.remove(&(w as isize)); } let new = (was.part * 60.0) as i32 != (e.part * 60.0) as i32 || was.kind != e.kind; drop(g); if new { news(); } on(band(), m, w, l); return 1; }
        // The small picture on an icon, the number of messages for example. Looked at first: Windows' own may throw it away.
        0x44f => { let p = if l == 0 { None } else { /* larger than needed, so that its edge is smooth */ of_icon(l as HICON, 32).map(|p| Arc::new(crate::apps::shrink(&p, SIZE.load(SeqCst) as i32))) }; crate::log("badge", &[p.is_some() as i64]); DIRTY.store(true, SeqCst); let mut g = lock(&NOTES); let v = g.get_or_insert_with(HashMap::new); let was = match &p { Some(p) => v.insert(w as isize, p.clone()), None => v.remove(&(w as isize)) }; let new = was != p; drop(g); if new { news(); } return on(band(), m, w, l).unwrap_or(0) as LRESULT; }
        WM_USER..=0xbfff => return on(band(), m, w, l).unwrap_or(0) as LRESULT, _ => {}
    } DefWindowProcW(h, m, w, l)
} }
// ---- what outlives an end ----

/// A program puts its number on once, and not again until there is another one. So the numbers, and who wants something, are kept for the next taskbar: after an update, or if this one was ended.
static WANTS: Mutex<Vec<isize>> = Mutex::new(vec![]); static DIRTY: AtomicBool = AtomicBool::new(false); const MARKS: &[u8; 4] = b"NRM1";
fn marks() -> std::path::PathBuf { crate::home().join("bar marks.bin") }
/// Who wants something now. Written down by another thread a moment later.
pub fn wanting<'a>(v: impl Iterator<Item = &'a isize>) { let mut v: Vec<isize> = v.copied().collect(); v.sort(); let mut w = lock(&WANTS); if *w != v { *w = v; DIRTY.store(true, SeqCst); } }
fn packed() -> Vec<u8> {
    let w = lock(&WANTS).clone(); let n = lock(&NOTES); let mut all: Vec<isize> = w.clone(); if let Some(n) = n.as_ref() { all.extend(n.keys()); } all.sort(); all.dedup(); let mut o = MARKS.to_vec();
    for h in all.into_iter().take(64) { let p = n.as_ref().and_then(|n| n.get(&h)); o.extend((h as i64).to_le_bytes()); o.extend(unsafe { owner(h as HWND) }.to_le_bytes()); o.extend((w.contains(&h) as u32).to_le_bytes()); let (x, y) = p.map_or((0, 0), |p| (p.w, p.h)); o.extend((x as u32).to_le_bytes()); o.extend((y as u32).to_le_bytes()); if let Some(p) = p { for c in &p.px { o.extend(c.to_le_bytes()); } } } o
}
type Mark = (isize, u32, bool, Option<Pic>);
/// Whatever isn't whole ends it there.
fn unpacked(b: &[u8]) -> Vec<Mark> {
    let mut v = vec![]; let Some(mut b) = b.strip_prefix(MARKS.as_slice()) else { return v }; let four = |b: &[u8], i: usize| u32::from_le_bytes([b[i], b[i + 1], b[i + 2], b[i + 3]]);
    while b.len() >= 24 && v.len() < 64 {
        let h = (four(b, 0) as u64 | (four(b, 4) as u64) << 32) as isize; let (p, w, x, y) = (four(b, 8), four(b, 12) == 1, four(b, 16), four(b, 20)); b = &b[24..]; if x > 256 || y > 256 || (x == 0) != (y == 0) { return v; } let n = (x * y) as usize; if b.len() < n * 4 { return v; }
        v.push((h, p, w, (n > 0).then(|| Pic { w: x as i32, h: y as i32, px: (0..n).map(|i| four(b, i * 4)).collect() }))); b = &b[n * 4..];
    } v
}
/// What the one before knew, as far as those windows are still there and belong to the same program. Gives back who wants something.
pub fn recall() -> Vec<isize> {
    let v = std::fs::metadata(marks()).ok().filter(|m| m.len() < 20_000_000).and_then(|_| std::fs::read(marks()).ok()).map(|b| unpacked(&b)).unwrap_or_default(); let mut w = vec![]; let mut n = 0i64; let mut g = lock(&NOTES); let all = g.get_or_insert_with(HashMap::new);
    for (h, p, wants, pic) in v { if p == 0 || unsafe { owner(h as HWND) } != p { continue; } n += 1; if wants { w.push(h); } if let Some(p) = pic { all.insert(h, Arc::new(p)); } } crate::log("recalled", &[n, w.len() as i64]); w
}

/// First of that name again. Whatever came to Windows' own meanwhile is asked for once more.
unsafe fn stand(h: HWND) { unsafe { let c = wide("Shell_TrayWnd"); if FindWindowW(c.as_ptr(), null()) == h { if SECOND.load(SeqCst) && now() - TOLD.load(SeqCst) > (30_000.0 * crate::per_ms()) as i64 { SECOND.store(false, SeqCst); ask(); } return; } SetWindowPos(h, HWND_TOPMOST, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE); SECOND.store(true, SeqCst); } }
/// Asks every program to show its sign again, as Windows does after a new start of its taskbar.
fn ask() { TOLD.store(now(), SeqCst); unsafe { SendNotifyMessageW(HWND_BROADCAST, RegisterWindowMessageW(wide("TaskbarCreated").as_ptr()), 0, 0); } }
/// `to` gets `says` whenever something changed.
pub fn begin(to: HWND, says: u32, size: i32, (x, y, w, h): (i32, i32, i32, i32)) {
    SAYS.store(says, SeqCst); SIZE.store(size as u32, SeqCst); *lock(&MINE) = kept(&std::fs::read_to_string(list()).unwrap_or_default()); TO.store(to as isize, SeqCst); /* Music and weather may have come already. */ news();
    std::thread::spawn(move || unsafe {
        let me = GetModuleHandleW(null()); let (a, b) = (wide("Shell_TrayWnd"), wide("TrayNotifyWnd")); let e = wide("MSTaskSwWClass"); for (c, does) in [(&a, proc as unsafe extern "system" fn(HWND, u32, WPARAM, LPARAM) -> LRESULT), (&b, proc), (&e, row)] { RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(does), hInstance: me, lpszClassName: c.as_ptr(), ..std::mem::zeroed() }); }
        loop {
            // An Explorer that is still building its taskbar must not find ours by that name: its own would stay blank for ever, also when it is shown again
            // (measured: `box-test.py <name> bar`). So ours comes when Explorer's is finished, and goes the moment that Explorer ends.
            let r = loop { let r = real(); if !r.is_null() && crate::bar::finished(r) { hold(); break r; } std::thread::sleep(Duration::from_millis(200)); };
            let mut p = 0; GetWindowThreadProcessId(r, &mut p); let lives = OpenProcess(PROCESS_SYNCHRONIZE, 0, p); if lives.is_null() { std::thread::sleep(Duration::from_secs(1)); continue; }
            // Never shown. The child is what some programs measure.
            let t = CreateWindowExW(WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE, a.as_ptr(), null(), WS_POPUP, x, y, w, h, null_mut(), null_mut(), me, null()); if t.is_null() { CloseHandle(lives); return; } SetPropW(t, wide(OURS).as_ptr(), 1 as _); CreateWindowExW(0, b.as_ptr(), null(), WS_CHILD, (w - 300).max(0), 0, 300, h, t, null_mut(), me, null());
            let q = CreateWindowExW(0, e.as_ptr(), null(), WS_CHILD, 0, 0, (w - 300).max(0), h, t, null_mut(), me, null()); SetPropW(t, wide(ROW).as_ptr(), q as _); lead(q); ChangeWindowMessageFilterEx(t, WM_COPYDATA, MSGFLT_ALLOW, null_mut()); SetWindowPos(t, HWND_TOPMOST, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE); ask(); SetTimer(t, 1, 700, None); let mut m = std::mem::zeroed();
            while MsgWaitForMultipleObjectsEx(1, &lives, INFINITE, QS_ALLINPUT, MWMO_INPUTAVAILABLE) != WAIT_OBJECT_0 { while PeekMessageW(&mut m, null_mut(), 0, 0, PM_REMOVE) != 0 { DispatchMessageW(&m); } }
            DestroyWindow(t); CloseHandle(lives);
        }
    });
    std::thread::spawn(listen); crate::tongue::begin();
}

// ---- a click ----

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Hand { Over, Left, Twice, Right, Middle }
/// What a program hears for it, one message after the other. Newer ones (version 3 and 4) want one more, version 4 also the place.
fn words(version: u32, id: u32, hand: Hand, x: i32, y: i32) -> Vec<(usize, isize)> {
    let v: &[u32] = match (hand, version >= 3) { (Hand::Over, _) => &[WM_MOUSEMOVE], (Hand::Left, false) => &[WM_LBUTTONDOWN, WM_LBUTTONUP], (Hand::Left, true) => &[WM_LBUTTONDOWN, WM_LBUTTONUP, WM_USER], (Hand::Twice, _) => &[WM_LBUTTONDBLCLK, WM_LBUTTONUP], (Hand::Right, false) => &[WM_RBUTTONDOWN, WM_RBUTTONUP], (Hand::Right, true) => &[WM_RBUTTONDOWN, WM_RBUTTONUP, WM_CONTEXTMENU], (Hand::Middle, _) => &[WM_MBUTTONDOWN, WM_MBUTTONUP] };
    v.iter().map(|m| if version >= 4 { ((x as u16 as usize) | (y as u16 as usize) << 16, (*m | (id & 0xffff) << 16) as i32 as isize) } else { (id as usize, *m as isize) }).collect()
}
pub fn click(key: (isize, u32), hand: Hand) { let Some(s) = lock(&SIGNS).iter().find(|s| s.key() == key).cloned() else { return }; unsafe {
    // The message comes from us, so it must be one Windows lets anybody send: never a command or a close for a window whoever made the sign only named. And none to ourselves.
    if !(0x400..=0xffff).contains(&s.call) || exe_of(s.wnd) == std::env::current_exe().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default() { return; }
    let mut p = POINT { x: 0, y: 0 }; GetCursorPos(&mut p); if hand != Hand::Over { let mut o = 0; GetWindowThreadProcessId(s.wnd as HWND, &mut o); AllowSetForegroundWindow(o); } for (w, l) in words(s.version, s.id, hand, p.x, p.y) { SendNotifyMessageW(s.wnd as HWND, s.call, w, l); }
} }

// ---- sound and network ----

pub enum Do { /** So many hundredths louder. */ Louder(i32), Mute }
static ASK: OnceLock<mpsc::Sender<Do>> = OnceLock::new();
pub fn sound(d: Do) { if let Some(a) = ASK.get() { let _ = a.send(d); } }
/// Which way leads out. Only Windows' own table is asked, nothing is sent.
fn net() -> Net { unsafe { use windows_sys::Win32::NetworkManagement::IpHelper::*; let mut i = 0; if GetBestInterface(u32::from_ne_bytes([1, 1, 1, 1]), &mut i) != 0 { return Net::None; } let mut r: MIB_IF_ROW2 = std::mem::zeroed(); r.InterfaceIndex = i; if GetIfEntry2(&mut r) != 0 { return Net::None; } if r.Type == 71 { Net::Air } else { Net::Cable } } }
/// What Windows says about the battery. `NOREN_BATTERY` is for tests: "63" or "63+", it takes the place of a real one.
fn battery() -> Option<(u8, bool)> { static MADE_UP: OnceLock<Option<(u8, bool)>> = OnceLock::new(); if let Some(b) = *MADE_UP.get_or_init(|| { let s = std::env::var("NOREN_BATTERY").ok()?; Some((s.trim_end_matches('+').parse().ok()?, s.ends_with('+'))) }) { return Some(b); } let mut s: windows_sys::Win32::System::Power::SYSTEM_POWER_STATUS = unsafe { std::mem::zeroed() }; if unsafe { windows_sys::Win32::System::Power::GetSystemPowerStatus(&mut s) } == 0 { return None; } full(s.BatteryFlag, s.BatteryLifePercent, s.ACLineStatus) }
/// 128: no battery. 255: not known. A PC with a cable and without a battery has nothing to show.
fn full(flag: u8, part: u8, line: u8) -> Option<(u8, bool)> { (flag != 255 && flag & 128 == 0 && part <= 100).then_some((part, line == 1)) }
/// The number of new things a program says in its title: "(3) Name | …" or "Name (3)". Only beside the program's own name: "(2) notes - Editor" is a file, and a page in a browser isn't the browser.
pub fn count(title: &str, name: &str) -> u32 {
    let (t, name) = (title.trim(), name.trim().to_lowercase()); if name.is_empty() { return 0; } let own = |s: &str| s.trim().to_lowercase().strip_prefix(&name).is_some_and(|r| !r.starts_with(char::is_alphanumeric)); let num = |s: &str| { let d = s.trim_end_matches('+'); if d.is_empty() || d.len() > 5 || !d.bytes().all(|b| b.is_ascii_digit()) { 0 } else { d.parse().unwrap_or(0) } };
    for (a, z) in [('(', ')'), ('[', ']')] { if let Some((n, rest)) = t.strip_prefix(a).and_then(|r| r.split_once(z)) { if own(rest) { return num(n); } } if let Some((rest, n)) = t.strip_suffix(z).and_then(|r| r.rsplit_once(a)) { if rest.trim().to_lowercase() == name { return num(n); } } } 0
}
fn listen() { unsafe {
    use windows::Win32::{Media::Audio::{*, Endpoints::*}, System::Com::*}; let _ = CoInitializeEx(None, COINIT_MULTITHREADED); let (tx, rx) = mpsc::channel(); let _ = ASK.set(tx);
    // Another device may be the one in use by now, so it is asked for anew each time. That costs next to nothing.
    let e: Option<IMMDeviceEnumerator> = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).ok(); let ear = || -> Option<IAudioEndpointVolume> { e.as_ref()?.GetDefaultAudioEndpoint(eRender, eMultimedia).ok()?.Activate(CLSCTX_ALL, None).ok() }; let mut turn = 0u32; let mut n = Net::None;
    loop {
        let v = ear(); if turn % 4 == 0 { n = net(); } turn += 1; let new = Ears { net: n, loud: v.as_ref().and_then(|v| v.GetMasterVolumeLevelScalar().ok()).map(|x| (x * 100.0).round() as u8), mute: v.as_ref().and_then(|v| v.GetMute().ok()).is_some_and(|m| m.as_bool()), power: battery() };
        let mut e = lock(&EARS); if *e != new { *e = new; drop(e); news(); } else { drop(e); }
        match rx.recv_timeout(Duration::from_millis(1500)) { Ok(mut d) => loop { if let Some(v) = ear() { match d { Do::Louder(by) => { let a = v.GetMasterVolumeLevelScalar().unwrap_or(0.0); let _ = v.SetMasterVolumeLevelScalar((a + by as f32 / 100.0).clamp(0.0, 1.0), std::ptr::null()); if by > 0 { let _ = v.SetMute(false, std::ptr::null()); } } Do::Mute => { let m = v.GetMute().is_ok_and(|m| m.as_bool()); let _ = v.SetMute(!m, std::ptr::null()); } } } match rx.try_recv() { Ok(x) => d = x, Err(_) => break } }, Err(mpsc::RecvTimeoutError::Timeout) => {} Err(_) => return }
    }
} }

#[cfg(test)]
pub fn made(i: usize, pic: Arc<Pic>) -> Sign { Sign { name: format!("s{i}"), wnd: i as isize + 1, id: i as u32, guid: None, call: 0, version: 0, hidden: false, tip: format!("Sign {i}"), pic: Some(pic), shown: i % 2 == 0 } }
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn marks_outlive_an_end() {
        let p = |n: i32| Pic { w: n, h: n, px: (0..(n * n) as u32).map(|i| i * 0x01010101).collect() }; let mut b = MARKS.to_vec(); for (h, o, w, q) in [(-5isize, 7u32, 1u32, Some(p(3))), (1 << 40, 9, 0, Some(p(2))), (11, 12, 1, None)] { b.extend((h as i64).to_le_bytes()); b.extend(o.to_le_bytes()); b.extend(w.to_le_bytes()); let s = q.as_ref().map_or(0, |q| q.w as u32); b.extend(s.to_le_bytes()); b.extend(s.to_le_bytes()); if let Some(q) = q { for c in q.px { b.extend(c.to_le_bytes()); } } }
        assert_eq!(unpacked(&b), vec![(-5, 7, true, Some(p(3))), (1 << 40, 9, false, Some(p(2))), (11, 12, true, None)]);
        // Cut anywhere, or made up: never more than what is whole, and no end of the program.
        for n in 0..b.len() { assert!(unpacked(&b[..n]).len() < 3); } let mut big = b.clone(); big[20..24].copy_from_slice(&u32::MAX.to_le_bytes()); assert!(unpacked(&big).is_empty()); assert!(unpacked(b"something else").is_empty());
    }
    fn note(id: u32, flags: u32) -> Note { let mut n: Note = unsafe { std::mem::zeroed() }; n.wnd = 7; n.id = id; n.flags = flags; n.call = 0x8001; n.icon = 5; n.tip[0] = b'x' as u16; n }
    #[test]
    fn what_is_said_before_anybody_listens_blocks_nothing() { news(); assert!(!SAID.load(SeqCst)); }
    #[test]
    fn a_battery_or_none() { assert_eq!(full(128, 255, 1), None); assert_eq!(full(255, 50, 1), None); assert_eq!(full(0, 255, 0), None); assert_eq!(full(1, 63, 0), Some((63, false))); assert_eq!(full(9, 100, 1), Some((100, true))); }
    #[test]
    fn numbers_in_titles() { for (t, n, c) in [("(3) Lantern | harbour", "Lantern", 3), ("(99+) Lantern", "lantern", 99), ("Lantern (5)", "Lantern", 5), ("[2] Lantern", "Lantern", 2), ("Lantern", "Lantern", 0), ("(2) notes - Editor", "Editor", 0), ("notes (2) - Editor", "Editor", 0), ("(3) Films - Browser", "Browser", 0), ("(x) Lantern", "Lantern", 0), ("(3) Lanterns", "Lantern", 0), ("(123456) Lantern", "Lantern", 0), ("(0) Lantern", "Lantern", 0), ("(3)", "", 0), ("(3", "Lantern", 0), ("(4) 港 app", "港 app", 4)] { assert_eq!(count(t, n), c, "{t}"); } }
    #[test]
    fn never_more_than_so_many() { let mut v = vec![]; for i in 0..200 { take(&mut v, 0, &note(i, 7), |_| None, |_| (String::new(), false)); } assert_eq!(v.len(), 64); for w in 0..20 { for i in 0..64 { let mut n = note(i, 7); n.wnd = 100 + w; take(&mut v, 0, &n, |_| None, |_| (String::new(), false)); } } assert_eq!(v.len(), 512); }
    #[test]
    fn signs_come_change_and_go() {
        let mut v = vec![]; let pic = |i: isize| Some(Pic { w: 1, h: 1, px: vec![i as u32] }); let say = |v: &mut Vec<Sign>, w, n: &Note| take(v, w, n, pic, |_| ("x.exe".into(), true));
        assert_eq!(say(&mut v, 1, &note(1, 6)), (false, false)); assert!(v.is_empty(), "changed before it was there, and nobody knows how to call it"); assert_eq!(say(&mut v, 1, &note(1, 7)), (true, true)); assert_eq!(v.len(), 1); v.clear(); assert_eq!(say(&mut v, 0, &note(1, 7)), (true, true)); assert_eq!((v[0].tip.as_str(), v[0].call, v[0].key()), ("x", 0x8001, (7, 1))); assert_eq!(say(&mut v, 0, &note(1, 7)), (true, false)); assert_eq!(v.len(), 1, "told twice, there once");
        let mut n = note(1, 2); n.icon = 6; assert_eq!(say(&mut v, 1, &n), (true, true)); let mut n = note(1, 8); (n.state, n.mask) = (1, 1); assert_eq!(say(&mut v, 1, &n), (true, true)); assert!(v[0].hidden); let mut n = note(1, 0); n.version = 4; assert_eq!(say(&mut v, 4, &n), (true, false)); assert_eq!(v[0].version, 4); assert_eq!(say(&mut v, 2, &note(1, 0)), (true, true)); assert_eq!(say(&mut v, 2, &note(1, 0)), (false, false));
        // By a number of its own it is known whatever window it has. Windows' own sound sign is left out.
        let mut n = note(1, 0x27); n.guid[0] = 9; say(&mut v, 0, &n); n.wnd = 8; say(&mut v, 1, &n); assert_eq!((v.len(), v[0].wnd), (1, 8)); n.guid[..4].copy_from_slice(&0x7820ae73u32.to_ne_bytes()); assert_eq!(say(&mut v, 0, &n), (false, false));
    }
    #[test]
    fn what_was_put_by_hand_stays_there() {
        let p = Arc::new(Pic { w: 1, h: 1, px: vec![1] }); let mine = |s: &str| s.split(' ').filter(|x| !x.is_empty()).map(|x| (x.trim_end_matches('*').to_string(), x.ends_with('*'))).collect::<Vec<_>>(); let say = |v: &[Sign]| v.iter().map(|s| format!("{}{}", s.name, if s.shown { "*" } else { "" })).collect::<Vec<_>>().join(" ");
        // Without a hand: the shown ones last, else as they came.
        let mut v: Vec<Sign> = (0..5).map(|i| made(i, p.clone())).collect(); ordered(&mut v, &[]); assert_eq!(say(&v), "s1 s3 s0* s2* s4*"); let mut v: Vec<Sign> = (0..5).map(|i| made(i, p.clone())).collect(); ordered(&mut v, &mine("s3 s0 gone* s4* s1*")); assert_eq!(say(&v), "s3 s0 s4* s1* s2*");
        // Nobody's name takes no place, and one that isn't running keeps its own.
        let m = merged(&mine("a b c* d*"), mine("b x d* b*")); assert_eq!(m, mine("a b c* x d*")); assert_eq!(merged(&[], vec![(String::new(), true)]), []); assert_eq!(kept("1\tc:\\a b.exe|3\n0\tx\nrubbish\n1\t\n"), [("c:\\a b.exe|3".to_string(), true), ("x".to_string(), false)]);
        let mut v = vec![]; take(&mut v, 0, &note(4, 7), |_| None, |_| ("c:\\a.exe".into(), false)); assert_eq!(v[0].name, "c:\\a.exe|4"); let mut n = note(1, 0x27); n.guid[0] = 9; take(&mut v, 0, &n, |_| None, |_| (String::new(), false)); assert!(v[1].name.starts_with("0900") && v[1].name.len() == 32);
    }
    #[test]
    fn cut_off_or_made_up() { assert!(apart(&[]).is_none()); assert!(apart(&[1; 20]).is_none()); assert_eq!(size_of::<Note>(), 956); for n in [32, 100, 963, 964, 5000] { let (_, d) = apart(&vec![0xff; n]).unwrap(); let mut v = vec![]; take(&mut v, 0, &d, |_| None, |_| (String::new(), false)); } }
    #[test]
    fn what_a_program_hears() { assert_eq!(words(0, 5, Hand::Right, 9, 9), [(5, 0x204), (5, 0x205)]); assert_eq!(words(4, 5, Hand::Right, 3, -2), [(3 | 0xfffe << 16, 0x50204), (3 | 0xfffe << 16, 0x50205), (3 | 0xfffe << 16, 0x5007b)]); assert_eq!(words(3, 5, Hand::Left, 0, 0).last(), Some(&(5, 0x400))); }
    #[test]
    fn known_folders() { assert!(same(r"c:\program files\a\a.exe", r"{6d809377-6af0-444b-8957-a3773f02200e}\a\a.exe")); assert!(!same(r"c:\program files\b\a.exe", r"{6d809377-6af0-444b-8957-a3773f02200e}\a\a.exe")); assert!(same(r"c:\x\a.exe", r"c:\x\a.exe")); assert!(!same("x", "{1}")); }
}

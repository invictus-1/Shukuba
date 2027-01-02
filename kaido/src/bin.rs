//! Kaidō's own bin: a folder on the same drive, so that what is deleted only gets a new place, however big it is.
//! Each deletion has a folder of its own there: `note.txt` says where everything was and is written first, the things are called 0, 1, 2 …
//! So after a crash or a power cut it is always clear what is where. Whatever is deleted for good lies in here first: nothing else can be.
use crate::{room::{self, Gauge, Room}, words::key};
use crate::safe::{self, count, erase, exactly, put, sweep, Handle, Res, Tally, Why};
use std::{fs, io::Write, os::windows::fs::OpenOptionsExt, path::PathBuf, ptr::null_mut, sync::{atomic::{AtomicUsize, Ordering::*}, Mutex, OnceLock}, thread, time::{Duration, Instant, SystemTime, UNIX_EPOCH}};
use windows_sys::Win32::{Foundation::*, Security::{Authorization::*, *}, Storage::FileSystem::*, System::Threading::{GetCurrentProcess, OpenProcessToken}, UI::Shell::*};

#[derive(Clone, Debug, PartialEq)]
pub struct Item { pub name: String, pub dir: bool, pub size: u64 }
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum State { Here, /** Being deleted for good. */ Going, Gone(u64), Back(u64) }
/// One deletion.
#[derive(Clone, Debug)]
pub struct Batch { pub id: String, /** The bin it is in. */ pub bin: String, pub from: String, pub when: u64, pub items: Vec<Item>, pub state: State, /** Files and bytes, once counted. */ pub sum: Option<(u64, u64)>, /** How much space that gives back, once counted; gave back, once it is gone. */ pub room: Option<Room> }
#[derive(Debug, Default)]
pub struct Report { pub id: String, pub moved: usize, pub failed: Vec<(String, Why)>, /** The folder it was in had gone, and is there again. */ pub made: bool, /** Neither in the bin any more nor where they were. */ pub lost: Vec<String> }

pub fn now() -> u64 { SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs()) }

// ---- where things are ----

/// Kaidō's own folder. Tests give it another one.
pub fn home() -> &'static PathBuf { static H: OnceLock<PathBuf> = OnceLock::new(); H.get_or_init(|| std::env::var_os("KAIDO_HOME").map(PathBuf::from).unwrap_or_else(|| PathBuf::from(known(&FOLDERID_LocalAppData).or_else(|| std::env::var("LOCALAPPDATA").ok()).unwrap_or_default()).join("Kaido"))) }
fn past() -> PathBuf { home().join("History") }
pub fn known(id: &windows_sys::core::GUID) -> Option<String> { unsafe {
    let mut p = null_mut();
    let r = SHGetKnownFolderPath(id, KF_FLAG_DONT_VERIFY as u32, null_mut(), &mut p);
    let s = (r == 0 && !p.is_null()).then(|| { let mut n = 0; while *p.add(n) != 0 { n += 1; } String::from_utf16_lossy(std::slice::from_raw_parts(p, n)) });
    windows_sys::Win32::System::Com::CoTaskMemFree(p as *const _);
    s
} }
pub fn who() -> Option<String> { unsafe {
    let mut t = null_mut();
    if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut t) == 0 { return None; }
    let (mut b, mut n) = (vec![0u64; 64], 0);
    let ok = GetTokenInformation(t, TokenUser, b.as_mut_ptr() as *mut _, 512, &mut n) != 0;
    CloseHandle(t);
    if !ok { return None; }
    let mut p = null_mut();
    if ConvertSidToStringSidW((*(b.as_ptr() as *const TOKEN_USER)).User.Sid, &mut p) == 0 { return None; }
    let mut n = 0; while *p.add(n) != 0 { n += 1; }
    let s = String::from_utf16_lossy(std::slice::from_raw_parts(p, n));
    LocalFree(p as *mut _);
    Some(s)
} }
fn drive_of(p: &str) -> Option<char> { let b = p.as_bytes(); (b.len() > 2 && b[0].is_ascii_alphabetic() && b[1] == b':' && b[2] == b'\\').then(|| b[0].to_ascii_uppercase() as char) }
/// Drives that can do what the bin needs.
fn able(d: char) -> bool { unsafe {
    let root = safe::wide(&format!("{d}:\\"));
    if !matches!(GetDriveTypeW(root.as_ptr()), 2 | 3) { return false; } // removable or fixed
    let mut f = [0u16; 32];
    GetVolumeInformationW(root.as_ptr(), null_mut(), 0, null_mut(), null_mut(), null_mut(), f.as_mut_ptr(), 32) != 0 && matches!(String::from_utf16_lossy(&f).trim_end_matches('\0'), "NTFS" | "ReFS")
} }
/// Where the bin of a drive lies. The tests have one of their own, each run another: they empty bins, and whoever builds this has a real one.
pub fn top(d: char) -> String { if cfg!(test) { format!(r"{d}:\.kaido test {}", std::process::id()) } else { format!(r"{d}:\.kaido") } }
/// The folder with the bin of a drive. It isn't shown, like Windows' own: with "choose all" it would come along, and then nothing could be deleted.
pub fn ours(dir: &str, name: &str) -> bool { dir.trim_end_matches('\\').len() == 2 && name == ".kaido" }
/// The bin on a drive, open, and where it is. `make` makes it if it isn't there yet.
pub fn open_bin(d: char, make: bool) -> Res<(String, Handle)> {
    let own = fs::canonicalize(home()).ok().and_then(|p| p.to_str().map(|s| s.trim_start_matches(r"\\?\").to_string()));
    let place = match own {
        Some(h) if drive_of(&h) == Some(d) => { let p = format!(r"{h}\Bin"); if make { let _ = fs::create_dir(&p); } p }
        _ => {
            if !able(d) { return Err(Why::NoBin); }
            let (top, sid) = (top(d), who().ok_or(Why::NoBin)?);
            let p = format!(r"{top}\{sid}");
            if make && exactly(&p).is_err() {
                if !std::path::Path::new(&top).is_dir() { fs::create_dir(&top).map_err(|_| Why::NoBin)?; unsafe { SetFileAttributesW(safe::wide(&top).as_ptr(), FILE_ATTRIBUTE_HIDDEN | FILE_ATTRIBUTE_DIRECTORY); } }
                exactly(&top)?;
                private(&p, &sid)?;
            }
            p
        }
    };
    if !able(d) { return Err(Why::NoBin); }
    let h = exactly(&place).map_err(|w| if w == Why::NotThere || w.torn() { w } else { Why::NoBin })?;
    Ok((place, h))
}
/// A new folder that only this person, Windows and administrators may look into.
fn private(p: &str, sid: &str) -> Res<()> { unsafe {
    let mut sd = null_mut();
    if ConvertStringSecurityDescriptorToSecurityDescriptorW(safe::wide(&format!("D:P(A;OICI;FA;;;{sid})(A;OICI;FA;;;SY)(A;OICI;FA;;;BA)")).as_ptr(), SDDL_REVISION_1, &mut sd, null_mut()) == 0 { return Err(Why::last()); }
    let a = SECURITY_ATTRIBUTES { nLength: size_of::<SECURITY_ATTRIBUTES>() as u32, lpSecurityDescriptor: sd, bInheritHandle: 0 };
    let ok = CreateDirectoryW(safe::wide(p).as_ptr(), &a) != 0;
    let w = Why::last();
    LocalFree(sd);
    if ok { Ok(()) } else { Err(w) }
} }
fn bins() -> Vec<(String, Handle)> { let m = unsafe { GetLogicalDrives() }; (0..26).filter(|i| m >> i & 1 == 1).filter_map(|i| open_bin((b'A' + i as u8) as char, false).ok()).collect() }

// ---- what is never touched ----

/// Whether something may go into the bin: `Err` says what it is. Paths are the real ones, as Windows names them.
pub fn may(path: &str) -> Result<(), Why> {
    let p = path.trim_end_matches('\\');
    if drive_of(path).is_none() || path.starts_with(r"\\") { return Err(Why::Lock(key("it is not on a drive of this PC"))); }
    let parts = p[2..].split('\\').filter(|s| !s.is_empty()).count();
    if parts == 0 { return Err(Why::Lock(key("it is a whole drive"))); }
    let low = p.to_lowercase(); if parts == 1 && theirs(&low) { return Err(Why::Lock(key("it belongs to Windows"))); }
    let is = |q: &str| low == q; let inside = |q: &str| low.strip_prefix(q).is_some_and(|r| r.starts_with('\\')); let above = |q: &str| q.strip_prefix(&low).is_some_and(|r| r.starts_with('\\'));
    for (q, whole, name) in locks() { if is(q) || above(q) || *whole && inside(q) { return Err(Why::Lock(name)); } }
    Ok(())
}
/// The folder of the 生活 Suite, directly on any drive. It isn't locked, as a copy of it may have to go, but it is asked about in words of its own.
pub fn suite(path: &str) -> bool { let p = path.trim_end_matches('\\').to_lowercase(); p.get(1..).is_some_and(|r| r == r":\生活 suite") }
/// What Windows keeps directly on a drive: on every one, and more on one it is installed on, also if that isn't the one that runs. All else there is the person's,
/// and on a stick nearly everything lies there.
fn theirs(low: &str) -> bool {
    let n = &low[3..]; if matches!(n, "system volume information" | "$recycle.bin" | "$extend" | "pagefile.sys" | "hiberfil.sys" | "swapfile.sys" | "dumpstack.log" | "dumpstack.log.tmp") { return true; }
    // Programs can be on any drive, but on a stick these are only copies. And a drive to start from can have a letter.
    let has = |p: &str| std::path::Path::new(&format!(r"{}\{p}", &low[..2])).exists(); let stick = unsafe { GetDriveTypeW(safe::wide(&format!("{}\\", &low[..2])).as_ptr()) } == 2;
    if !stick && (matches!(n, "program files" | "program files (x86)" | "windowsapps") || matches!(n, "boot" | "bootmgr" | "bootnxt" | "efi" | "recovery") && (has("bootmgr") || has(r"EFI\Microsoft"))) { return true; }
    (n.starts_with('$') || matches!(n, "windows" | "windows.old" | "program files" | "program files (x86)" | "windowsapps" | "programdata" | "users" | "documents and settings" | "recovery" | "boot" | "bootmgr" | "bootnxt" | "bootsect.bak" | "efi" | "perflogs" | "config.msi" | "msocache" | "inetpub")) && has(r"Windows\System32\ntoskrnl.exe")
}
/// What is locked, in small letters: only itself and what it lies in, or also everything in it.
fn locks() -> &'static Vec<(String, bool, &'static str)> { static L: OnceLock<Vec<(String, bool, &'static str)>> = OnceLock::new(); L.get_or_init(|| {
    let mut v: Vec<(String, bool, &'static str)> = vec![];
    let mut add = |p: Option<String>, whole: bool, name: &'static str| if let Some(p) = p { let p = p.trim_end_matches('\\').to_string(); if p.len() < 4 { return; }
        // Both as it is written and where it really is.
        if let Some(r) = safe::follow(&p).ok().and_then(|h| safe::real(&h).ok()) { v.push((r.to_lowercase(), whole, name)); } v.push((p.to_lowercase(), whole, name)); };
    add(home().to_str().map(String::from), true, key("it belongs to Kaidō"));
    for d in b'A'..=b'Z' { add(Some(format!(r"{}:\.kaido", d as char)), true, key("it belongs to Kaidō")); }
    for (id, name) in [(&FOLDERID_Windows, key("it belongs to Windows")), (&FOLDERID_ProgramFiles, key("it belongs to installed programs")), (&FOLDERID_ProgramFilesX86, key("it belongs to installed programs")), (&FOLDERID_ProgramData, key("it belongs to installed programs"))] { add(known(id), true, name); }
    for id in [&FOLDERID_Profile, &FOLDERID_Public, &FOLDERID_Desktop, &FOLDERID_Documents, &FOLDERID_Downloads, &FOLDERID_Pictures, &FOLDERID_Music, &FOLDERID_Videos, &FOLDERID_RoamingAppData, &FOLDERID_LocalAppData, &FOLDERID_LocalAppDataLow, &FOLDERID_SkyDrive] { add(known(id), false, key("it is one of Windows' own folders, or holds one")); }
    add(std::env::current_exe().ok().and_then(|p| p.to_str().map(String::from)), false, key("Kaidō itself is in it"));
    v
}) }

// ---- the notes ----

fn write_note(b: &Batch) -> String {
    let mut s = format!("kaido 1\nwhen={}\nfrom={}\n", b.when, b.from);
    match b.state { State::Going => s += "going=1\n", State::Gone(t) => s += &format!("gone={t}\n"), State::Back(t) => s += &format!("back={t}\n"), State::Here => {} }
    if let Some((f, n)) = b.sum { s += &format!("sum={f} {n}{}\n", b.room.map_or(String::new(), |r| format!(" {}", r.line()))); } else if let Some(r) = b.room { s += &format!("sum=- - {}\n", r.line()); }
    for i in &b.items { s += &format!("{} {} {}\n", if i.dir { "folder" } else { "file" }, i.size, i.name); }
    s + "end\n"
}
fn read_note(id: &str, bin: &str, s: &str) -> Option<Batch> {
    let mut b = Batch { id: id.into(), bin: bin.into(), from: String::new(), when: 0, items: vec![], state: State::Here, sum: None, room: None };
    let mut l = s.split('\n');
    if l.next() != Some("kaido 1") { return None; }
    for l in l {
        if l == "end" { return (!b.from.is_empty() && !b.items.is_empty()).then_some(b); }
        if let Some((k, v)) = l.split_once('=').filter(|x| !x.0.contains(' ')) { match k {
            "when" => b.when = v.parse().ok()?, "from" => b.from = v.into(), "going" => b.state = State::Going, "gone" => b.state = State::Gone(v.parse().ok()?), "back" => b.state = State::Back(v.parse().ok()?),
            "sum" => (b.sum, b.room) = sums(v), _ => return None } continue; }
        let mut p = l.splitn(3, ' ');
        let (k, n, name) = (p.next()?, p.next()?.parse().ok()?, p.next()?);
        b.items.push(Item { name: name.into(), dir: match k { "folder" => true, "file" => false, _ => return None }, size: n });
    }
    None // cut off: nothing had been moved yet
}
/// Files, bytes, and then how much space. A Kaidō from before 1.1.11 doesn't understand a line with all of it, and counts once more.
fn sums(s: &str) -> (Option<(u64, u64)>, Option<Room>) { let mut p = s.trim().splitn(3, ' '); let mut n = || p.next().and_then(|x| x.parse().ok()); let (a, b) = (n(), n()); (a.zip(b), p.next().and_then(Room::of)) }
/// Writes a file completely, or not at all.
fn keep(p: &std::path::Path, s: &str) -> std::io::Result<()> { let n = p.with_extension("new"); let mut f = fs::OpenOptions::new().write(true).create(true).truncate(true).share_mode(0).open(&n)?; f.write_all(s.as_bytes())?; f.sync_all()?; drop(f); fs::rename(&n, p) }
fn remember(b: &Batch) { let _ = fs::create_dir_all(past()); let _ = keep(&past().join(format!("{}.txt", b.id)), &write_note(b)); }
/// Forgets what is over: put back, or gone for good. Only our own notes about that. What is in a bin has its note there, and isn't touched.
pub fn forget_past() -> usize { fs::read_dir(past()).into_iter().flatten().flatten().filter(|e| e.file_name().to_str().and_then(|n| n.strip_suffix(".txt")).filter(|i| is_id(i)).and_then(|i| read_note(i, "", &fs::read_to_string(e.path()).ok()?)).is_some_and(|b| matches!(b.state, State::Gone(_) | State::Back(_)))).filter(|e| fs::remove_file(e.path()).is_ok()).count() }
/// Only names that we gave ourselves.
fn is_id(s: &str) -> bool { s.len() == 26 && s.bytes().all(|c| c.is_ascii_digit() || c == b'-') }
fn new_id() -> String { static N: AtomicUsize = AtomicUsize::new(0); let d = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default(); format!("{:013}-{:06}-{:05}", d.as_millis(), std::process::id() % 1_000_000, N.fetch_add(1, Relaxed) % 100_000) }

// ---- into the bin, and back ----

/// Puts things from one folder into the bin. Everything that didn't work stays where it was.
pub fn away(from: &str, items: &[Item], stop: &Tally) -> Report { away_as(from, items, stop, false) }
/// `good`: it is to go for good, so nothing has to be kept for coming back.
pub fn away_as(from: &str, items: &[Item], stop: &Tally, good: bool) -> Report {
    let mut rep = Report::default();
    let all = |w: Why| Report { failed: items.iter().map(|i| (i.name.clone(), w)).collect(), ..Default::default() };
    let mut ok = vec![];
    for i in items { let bad = i.name.is_empty() || i.name.chars().any(|c| (c as u32) < 32 || c == '\\' || c == '/'); let p = format!(r"{}\{}", from.trim_end_matches('\\'), i.name); match if bad { Err(Why::Other(123)) } else { may(&p) } { Ok(()) => ok.push(i.clone()), Err(w) => rep.failed.push((i.name.clone(), w)) } }
    if !good { let dirs: Vec<&str> = ok.iter().filter(|i| i.dir).map(|i| i.name.as_str()).collect(); let mut torn = safe::torn(from, &dirs, None).into_iter(); ok.retain(|i| { let t = i.dir && torn.next() == Some(true); if t { rep.failed.push((i.name.clone(), Why::Cloud)); } !t }); }
    if ok.is_empty() { return rep; }
    let Some(d) = drive_of(from) else { return all(Why::Lock(key("it is not on a drive of this PC"))) };
    let src = match exactly(from) { Ok(h) => h, Err(w) => return all(w) };
    let (bin, bh) = match open_bin(d, true) { Ok(b) => b, Err(_) => return all(Why::NoBin) };
    let b = Batch { id: new_id(), bin, from: from.into(), when: now(), items: ok, state: State::Here, sum: None, room: None };
    let to = match safe::new_dir(&bh, &b.id) { Ok(h) => h, Err(w) => return all(w) };
    if keep(&PathBuf::from(format!(r"{}\{}\note.txt", b.bin, b.id)), &write_note(&b)).is_err() { let _ = erase(&to); return all(Why::NoBin); }
    let t = Instant::now();
    let r = many(b.items.len(), |i| { let it = &b.items[i]; loop {
        if stop.stopped() { return Err(Why::Stopped); }
        let r = safe::child(&src, &it.name).and_then(|h| { let (a, g) = safe::kind(&h)?; if (a & safe::DIR != 0) != it.dir { return Err(Why::Changed); } let _ = g; put(&h, &to, &i.to_string()) });
        // A virus scanner or the search may be looking at it for a moment.
        if matches!(r, Err(Why::Denied | Why::InUse)) && t.elapsed() < Duration::from_secs(2) { thread::sleep(Duration::from_millis(100)); continue; }
        return r;
    } });
    for (i, r) in r.into_iter().enumerate() { match r { Ok(()) => rep.moved += 1, Err(w) => rep.failed.push((b.items[i].name.clone(), w)) } }
    if rep.moved == 0 { clear(&to); } else { rep.id = b.id; }
    rep
}
/// What was in a drive when a folder on it was read: which one, by its number, and whether it can't have a bin, like a stick with FAT32 or exFAT.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Card { pub number: u32, pub bare: bool }
/// It is asked whenever a list is read, so away from the window: a drive that sleeps takes seconds. And it stays with that list: another stick can have the same letter a moment later.
/// None: nobody knows, and then it is never taken for one without a bin.
pub fn card_in(h: &Handle, path: &str) -> Option<Card> { let d = drive_of(path)?; let (number, kind) = safe::volume(h)?; let own = matches!(unsafe { GetDriveTypeW(safe::wide(&format!("{d}:\\")).as_ptr()) }, 2 | 3); Some(Card { number, bare: own && !matches!(kind.as_str(), "NTFS" | "ReFS") || cfg!(test) && path.ends_with("(no bin)") }) }
/// Whether the drive that was asked about is still the one that is in.
pub fn same(path: &str, c: Card) -> bool { exactly(path).ok().and_then(|h| card_in(&h, path)) == Some(c) }
/// Deletes for good, only on a drive that can't have a bin, only on the very one that was asked about (`card`) and only what was asked about. Folders one after the other, files side by side.
pub fn burn(from: &str, items: &[Item], card: Card, t: &Tally) -> Report {
    let mut rep = Report::default(); let all = |w: Why| Report { failed: items.iter().map(|i| (i.name.clone(), w)).collect(), ..Default::default() }; if !card.bare { return all(Why::NoBin); }
    let src = match exactly(from) { Ok(h) => h, Err(w) => return all(w) }; if card_in(&src, from) != Some(card) { return all(Why::Changed); }
    let (files, bytes) = (std::sync::atomic::AtomicU64::new(0), std::sync::atomic::AtomicU64::new(0)); let had = || t.files.load(Relaxed) + t.folders.load(Relaxed) + t.links.load(Relaxed);
    let one = |it: &Item| -> Res<()> {
        if it.name.is_empty() || it.name.chars().any(|c| (c as u32) < 32 || c == '\\' || c == '/') { return Err(Why::Other(123)); } may(&format!(r"{}\{}", from.trim_end_matches('\\'), it.name))?; let start = Instant::now(); let was = (t.files.load(Relaxed), t.bytes.load(Relaxed), had()); let mut begun = false;
        loop {
            // Whatever ends it: once something of a folder is gone, nobody may hear that nothing was deleted.
            let end = |w: Why| Err(if it.dir && had() > was.2 { Why::Part } else { w }); if t.stopped() { return end(Why::Stopped); }
            let r = if it.dir { match safe::child_dir(&src, &it.name) { Err(Why::NotThere) if begun => Ok(()), Err(w) => Err(w), Ok(h) => { begun = true; sweep(h, t, None); match safe::child(&src, &it.name) { Err(Why::NotThere) => Ok(()), Err(w) => Err(w), Ok(_) => Err(Why::InUse) } } } }
                else { safe::child(&src, &it.name).and_then(|h| { if safe::kind(&h)?.0 & safe::DIR != 0 { return Err(Why::Changed); } erase(&h) }) };
            match r {
                Ok(()) => { let (f, b) = if it.dir { (t.files.load(Relaxed) - was.0, t.bytes.load(Relaxed) - was.1) } else { t.files.fetch_add(1, Relaxed); t.bytes.fetch_add(it.size, Relaxed); (1, it.size) }; files.fetch_add(f, Relaxed); bytes.fetch_add(b, Relaxed); return Ok(()); }
                // A virus scanner or the search may be looking at it for a moment.
                Err(Why::Denied | Why::InUse) if start.elapsed() < Duration::from_secs(2) => thread::sleep(Duration::from_millis(100)), Err(w) => return end(w)
            }
        }
    };
    let (dirs, single): (Vec<&Item>, Vec<&Item>) = items.iter().partition(|i| i.dir); let mut r = many(single.len(), |i| one(single[i])); r.extend(dirs.iter().map(|i| one(i))); let mut gone = vec![];
    for (i, r) in single.into_iter().chain(dirs).zip(r) { match r { Ok(()) => { rep.moved += 1; gone.push(i.clone()); } Err(w) => rep.failed.push((i.name.clone(), w)) } }
    if !gone.is_empty() { let n = now(); remember(&Batch { id: new_id(), bin: String::new(), from: from.into(), when: n, items: gone, state: State::Gone(n), sum: Some((files.into_inner(), bytes.into_inner())), room: None }); } rep
}
/// Whether this is a real stick or card with an old kind of drive on it. Some programs show their cloud as a drive with FAT32 and small stand-ins on it: those aren't the thing itself, so nothing may be taken away there.
pub fn stick(path: &str) -> bool {
    use windows_sys::Win32::System::{Ioctl::{IOCTL_STORAGE_GET_DEVICE_NUMBER, STORAGE_DEVICE_NUMBER}, IO::DeviceIoControl}; if cfg!(test) && path.ends_with("(no bin)") { return true; }
    let Some(d) = drive_of(path) else { return false }; if !exactly(path).ok().and_then(|h| safe::volume(&h)).is_some_and(|v| matches!(v.1.as_str(), "FAT" | "FAT32" | "exFAT")) { return false; }
    unsafe { let h = CreateFileW(safe::wide(&format!(r"\\.\{d}:")).as_ptr(), 0, FILE_SHARE_READ | FILE_SHARE_WRITE, std::ptr::null(), OPEN_EXISTING, 0, null_mut()); if h == INVALID_HANDLE_VALUE { return false; } let h = Handle::new(h); let (mut b, mut n): (STORAGE_DEVICE_NUMBER, u32) = (std::mem::zeroed(), 0); DeviceIoControl(h.get(), IOCTL_STORAGE_GET_DEVICE_NUMBER, std::ptr::null(), 0, &mut b as *mut _ as _, size_of_val(&b) as u32, &mut n, null_mut()) != 0 && b.DeviceType == 7 /* A disk. */ }
}
/// Takes things off a drive that can't have a bin, after they were copied somewhere else and checked: exactly those files, one after the other, and only from the drive they were read from.
/// What came or changed since then stays (`Why::Changed`). Nothing of it is in the history, since nothing is gone.
pub fn shed(from: &str, items: &[(Item, safe::Known)], card: Card, t: &Tally, hold: &dyn Fn()) -> Report {
    let mut rep = Report::default(); let all = |w: Why| Report { failed: items.iter().map(|i| (i.0.name.clone(), w)).collect(), ..Default::default() }; if !card.bare { return all(Why::NoBin); }
    let src = match exactly(from) { Ok(h) => h, Err(w) => return all(w) }; if card_in(&src, from) != Some(card) { return all(Why::Changed); }
    for (i, known) in items { hold(); let was = t.files.load(Relaxed); let p = format!(r"{}\{}", from.trim_end_matches('\\'), i.name); let n: Vec<u16> = i.name.encode_utf16().collect();
        let r = if t.stopped() { Err(Why::Stopped) } else { may(&p).and_then(|_| if i.dir { safe::shed(&src, &n, "", known, t, hold) } else { let is = known.get("").and_then(|k| k.as_ref()).ok_or(Why::Changed)?; let start = Instant::now(); loop { match safe::shed_file(&src, &n, is, t, hold) { Err(w) if safe::patient(w, start, t) => {} r => return r } } }) };
        match r { Ok(()) | Err(Why::NotThere) => rep.moved += 1, Err(w) => rep.failed.push((i.name.clone(), if w != Why::Changed && t.files.load(Relaxed) > was { Why::Part } else { w })) } } rep
}
/// Does many small things side by side, and gives every answer in its place.
fn many(n: usize, f: impl Fn(usize) -> Res<()> + Sync) -> Vec<Res<()>> {
    let (at, out) = (AtomicUsize::new(0), Mutex::new(vec![Ok(()); n]));
    let work = || loop { let i = at.fetch_add(1, Relaxed); if i >= n { break; } let r = f(i); if r.is_err() { out.lock().unwrap()[i] = r; } };
    if n < 3 { work(); } else { thread::scope(|s| for _ in 0..8.min(n) { s.spawn(work); }); }
    out.into_inner().unwrap()
}
/// Removes the folder of a deletion that holds nothing any more. False: there is still something in it, so its note stays too.
fn clear(dir: &Handle) -> bool { let mut more = false; if safe::list(dir, |e| { let n = String::from_utf16_lossy(e.name); more |= !matches!(n.as_str(), "." | ".." | "note.txt" | "count.txt"); }).is_err() || more { return false; } let _ = safe::child(dir, "note.txt").and_then(|h| erase(&h)); let _ = safe::child(dir, "count.txt").and_then(|h| erase(&h)); let _ = erase(dir); true }
fn open_batch(b: &Batch) -> Res<(Handle, Handle)> { if !is_id(&b.id) { return Err(Why::Changed); } let bh = exactly(&b.bin)?; let h = safe::child_dir(&bh, &b.id)?; Ok((bh, h)) }

/// The folder something goes back to. If that has gone meanwhile it is made anew, and with it what is missing above it.
fn way_back(path: &str) -> Res<(Handle, Vec<Handle>)> {
    match exactly(path) { Err(Why::NotThere) => {} r => return r.map(|h| (h, vec![])) }
    let Some((up, name)) = path.trim_end_matches('\\').rsplit_once('\\').filter(|x| !x.1.is_empty()) else { return Err(Why::NoDrive) }; let up = if up.len() == 2 { format!("{up}\\") } else { up.into() };
    let (h, mut made) = way_back(&up)?; let new = safe::new_dir(&h, name)?; made.push(h); Ok((new, made))
}
/// Puts everything of a deletion back where it was. Never over something that is there now.
pub fn back(b: &Batch) -> Report {
    let all = |w: Why| Report { id: b.id.clone(), failed: b.items.iter().map(|i| (i.name.clone(), w)).collect(), ..Default::default() };
    let (_bh, h) = match open_batch(b) { Ok(x) => x, Err(w) => return all(w) };
    let (to, made) = match way_back(&b.from) { Ok(h) => h, Err(w) => return all(w) };
    let t = Instant::now();
    let r = many(b.items.len(), |i| loop {
        let r = safe::child(&h, &i.to_string()).and_then(|x| put(&x, &to, &b.items[i].name).map_err(|w| /* Its folder went that very moment. The thing itself is still here. */ if w == Why::NotThere { Why::Changed } else { w }));
        if matches!(r, Err(Why::Denied | Why::InUse)) && t.elapsed() < Duration::from_secs(2) { thread::sleep(Duration::from_millis(100)); continue; }
        return r;
    });
    let mut rep = Report { id: b.id.clone(), made: !made.is_empty(), ..Default::default() };
    let mut left = 0;
    for (i, r) in r.into_iter().enumerate() { match r { Ok(()) => rep.moved += 1, /* never got here, or is back already */ Err(Why::NotThere) => if matches!(safe::child(&to, &b.items[i].name), Err(Why::NotThere)) { rep.lost.push(b.items[i].name.clone()); }, Err(w) => { left += 1; rep.failed.push((b.items[i].name.clone(), w)); } } }
    if left == 0 { if clear(&h) { remember(&Batch { state: State::Back(now()), room: None, ..b.clone() }); } else { rep.failed.push((String::new(), Why::Changed)); } }
    // Nothing came: then no empty folders stay behind either.
    if rep.moved == 0 && rep.made { rep.made = false; let _ = erase(&to); drop(to); for h in made.iter().rev().take(made.len() - 1) { let _ = erase(h); } }
    rep
}

// ---- for good ----

/// Marks a deletion: from here on it can't be put back. The work itself is `finish`.
pub fn give_up(b: &Batch) -> Res<()> {
    let (bh, h) = open_batch(b)?;
    put(&h, &bh, &format!("{}.going", b.id))?;
    remember(&Batch { state: State::Going, room: Some(Room::default()), ..b.clone() });
    Ok(())
}
/// The same for the originals of a move. They aren't deleted, they are somewhere else: so the history has nothing about them.
pub fn let_go(b: &Batch) -> Res<()> { let (bh, h) = open_batch(b)?; put(&h, &bh, &format!("{}.going", b.id)) }
/// Whether what lies in a deletion is exactly what went in, by its marks, and nobody is writing to it.
pub fn as_marked(b: &Batch, marks: &[(Item, u64)]) -> bool { let d = format!(r"{}\{}", b.bin, b.id); b.items.iter().enumerate().all(|(i, it)| match marks.iter().find(|m| m.0.name == it.name) { Some(m) => crate::courier::mark_alone(&d, &i.to_string()) == Some(m.1), /* It couldn't come, so it has to be missing here. */ None => fs::symlink_metadata(format!(r"{d}\{i}")).is_err() }) }
/// Deletions that were given up and aren't gone yet, also from before the last restart.
pub fn waiting() -> Vec<(String, String)> { let mut v = vec![]; for (p, h) in bins() { let _ = safe::list(&h, |e| { let n = String::from_utf16_lossy(e.name); if n.strip_suffix(".going").is_some_and(is_id) { v.push((p.clone(), n)); } }); } v.sort(); v }
/// What became of one that was deleted for good: nothing of it is left, how much space it gave back, and what another program still has open, by number.
#[derive(Default)]
pub struct Ended { pub gone: bool, pub room: Option<Room>, pub open: Vec<(u64, u64)>, /** The originals of a move: nobody asked about these. */ pub moved: bool }
/// Deletes one of `waiting` for good. True if nothing of it is left.
#[cfg(test)]
pub fn finish(bin: &str, name: &str, t: &Tally) -> bool { end(bin, name, t).gone }
/// The same, and says what came of it.
pub fn end(bin: &str, name: &str, t: &Tally) -> Ended {
    let Some(id) = name.strip_suffix(".going").filter(|n| is_id(n)) else { return Ended::default() };
    let Ok((on, h)) = exactly(bin).and_then(|b| safe::child_dir(&b, name).map(|h| (b, h))) else { return Ended::default() };
    let old = fs::read_to_string(past().join(format!("{id}.txt"))).ok().and_then(|s| read_note(id, bin, &s));
    // Its own notes go first. Whoever finds none knows that somebody began before, and what that one freed is only known if it could still write it down.
    let mut first = false; for _ in 0..10 { match safe::child(&h, "note.txt").and_then(|f| erase(&f)) { Ok(()) => { first = true; break; } Err(Why::Denied | Why::InUse) => thread::sleep(Duration::from_millis(50)), Err(_) => break } } let _ = safe::child(&h, "count.txt").and_then(|f| erase(&f));
    let moved = old.is_none(); let mut was = old.as_ref().and_then(|b| b.room).unwrap_or(Room { unread: 1, ..Default::default() }); if !first && was.parts == 0 { was.unread += 1; }
    if was.parts > 0 { was.parts = 0; if let Some(b) = &old { remember(&Batch { room: Some(was), ..b.clone() }); } }
    let g = Gauge::on(&on); sweep(h, t, g.as_ref()); let (mut room, open) = g.as_ref().map_or((Room { mute: true, ..Default::default() }, vec![]), |g| g.did(&|| t.stopped())); room.back += was.back; room.unread += was.unread;
    let gone = !t.stopped() && /* A drive that was pulled out is no proof. */ matches!(exactly(bin), Ok(b) if matches!(safe::child_dir(&b, name), Err(Why::NotThere)));
    if let Some(b) = old {
        // Nobody may have counted it before. Then this was the count, if it was done in one go.
        let sum = b.sum.or((first && gone).then(|| (t.files.load(Relaxed), t.bytes.load(Relaxed))));
        if gone { remember(&Batch { state: State::Gone(now()), sum, room: Some(room), ..b }); } else if t.stopped() { remember(&Batch { room: Some(Room { parts: 1, open: 0, held: 0, unread: room.unread + room.open, ..room }), ..b }); }
    }
    Ended { gone, room: Some(room), open, moved }
}
/// Another program let go of something that was deleted: so that much more came back.
pub fn freed(id: &str, open: &[(u64, u64)]) { let Some(mut b) = fs::read_to_string(past().join(format!("{id}.txt"))).ok().and_then(|s| read_note(id, "", &s)) else { return }; if let (State::Gone(_), Some(r)) = (b.state, &mut b.room) { let n: u64 = open.iter().map(|f| f.1).sum(); r.back += r.held.saturating_sub(n); (r.open, r.held) = (open.len() as u64, n); remember(&b); } }
/// Counts a deletion and writes it down, for the list. The third sign says that each file was counted once: before 1.1.11 there was none, and those are counted again. Stops when `t.stop` is set.
pub fn measure(b: &Batch, t: &Tally) -> Option<(u64, u64)> {
    let (_bh, h) = open_batch(b).ok()?; let o = room::Once::on(&h);
    for (i, it) in b.items.iter().enumerate() { if t.stopped() { return None; } if it.dir { if let Ok(x) = safe::child_dir(&h, &i.to_string()) { count(x, t, &o); } } else if safe::child(&h, &i.to_string()).is_ok() { t.files.fetch_add(1, Relaxed); t.bytes.fetch_add(o.size(&h, &i.to_string().encode_utf16().collect::<Vec<_>>(), it.size).0, Relaxed); } }
    if t.stopped() { return None; }
    let s = (t.files.load(Relaxed), t.bytes.load(Relaxed));
    let _ = keep(&PathBuf::from(format!(r"{}\{}\count.txt", b.bin, b.id)), &format!("{} {} -\n", s.0, s.1));
    Some(s)
}

/// What is known in this run. Where a file has another name elsewhere, that can change at any time: then it is never written down, and counted again.
static ROOMS: Mutex<Option<std::collections::HashMap<String, Room>>> = Mutex::new(None);
/// Something was deleted for good, or somebody looks: what shares its files with others has to be counted again. True if there is such a one.
pub fn unsure() -> bool { ROOMS.lock().unwrap().as_mut().is_some_and(|m| { let n = m.len(); m.retain(|_, r| r.shared == 0); m.len() < n }) }
/// How much space these deletions give back together. A file that lies in two of them counts once. None: it was broken off.
pub fn weigh(v: &[Batch], t: &Tally) -> Option<Room> {
    let mut by: Vec<(&str, Vec<&Batch>)> = vec![]; for b in v { match by.iter_mut().find(|x| x.0 == b.bin) { Some(x) => x.1.push(b), None => by.push((&b.bin, vec![b])) } }
    let (mut sum, mut mute) = (Room::default(), 0); let n = by.len();
    for (bin, v) in by { let Some(g) = exactly(bin).ok().and_then(|h| Gauge::on(&h)) else { mute += 1; continue };
        for b in v { let Ok((_bh, h)) = open_batch(b) else { g.missed(); continue }; let names: Vec<(String, bool)> = b.items.iter().enumerate().map(|(i, it)| (i.to_string(), it.dir)).collect(); weigh_in(&h, &names, t, &g); if t.stopped() { return None; } }
        let r = g.would(); sum.back += r.back; sum.shared += r.shared; sum.unread += r.unread; }
    if mute == n { sum.mute = true; } else if mute > 0 { sum.unread += 1; } Some(sum)
}
/// Looks at some things in an open folder. What never got here, or is a link, frees nothing.
pub fn weigh_in(h: &Handle, v: &[(String, bool)], t: &Tally, g: &Gauge) { for (n, dir) in v { if t.stopped() { return; } match if *dir { safe::child_dir(h, n).map(|x| room::weigh(x, t, g)) } else { safe::child(h, n).and_then(|x| { let k = safe::kind(&x)?; g.look(&x, k.0, k.1); Ok(()) }) } { Ok(()) | Err(Why::NotThere | Why::Link) => {} Err(_) => g.missed() } } }
/// The same for one in the bin, and keeps it for the list. False: it was broken off.
pub fn weigh_one(b: &Batch, t: &Tally) -> bool {
    let Some(r) = weigh(std::slice::from_ref(b), t) else { return false }; ROOMS.lock().unwrap().get_or_insert_default().insert(b.id.clone(), r);
    if r.shared == 0 && r.unread == 0 { let p = PathBuf::from(format!(r"{}\{}\count.txt", b.bin, b.id)); if let Some((f, n)) = fs::read_to_string(&p).ok().and_then(|s| sums(&s).0) { let _ = keep(&p, &format!("{f} {n} {}\n", r.line())); } } true
}

/// So many deletions have a note that can't be read, though it is there: they are never taken for gone. And drives whose bin can't be read at all.
pub static TORN: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
#[cfg(not(test))]
fn note_in(d: &str) -> std::io::Result<String> { fs::read_to_string(format!(r"{d}\note.txt")) }
#[cfg(test)]
fn note_in(d: &str) -> std::io::Result<String> { if std::path::Path::new(d).join("torn").exists() { Err(std::io::Error::from_raw_os_error(1392)) } else { fs::read_to_string(format!(r"{d}\note.txt")) } }
fn torn_code(e: &std::io::Error) -> bool { e.raw_os_error().is_some_and(|c| Why::of(c as u32).torn()) }
/// Everything that was deleted, the newest first: what is in the bins, and what is gone or back.
pub fn all() -> Vec<Batch> {
    let mut v = vec![]; let m = unsafe { GetLogicalDrives() }; let mut torn = (0..26).filter(|i| m >> i & 1 == 1).filter(|i| open_bin((b'A' + *i as u8) as char, false).is_err_and(|w| w.torn())).count();
    for (p, h) in bins() {
        let mut ids = vec![];
        let r = safe::list(&h, |e| { let n = String::from_utf16_lossy(e.name); if is_id(&n) { ids.push(n); } }); torn += r.is_err_and(|w| w.torn()) as usize;
        for id in ids { let d = format!(r"{p}\{id}"); let s = note_in(&d); torn += s.as_ref().is_err_and(torn_code) as usize; if let Some(mut b) = s.ok().and_then(|s| read_note(&id, &p, &s)) { /* A bin belongs to its own drive, and that can have another letter by now. */ if b.from.as_bytes().get(1) == Some(&b':') && p.as_bytes().get(1) == Some(&b':') { b.from.replace_range(..1, &p[..1]); } (b.sum, b.room) = fs::read_to_string(format!(r"{d}\count.txt")).ok().filter(|s| s.split_whitespace().count() > 2).map_or((None, None), |s| sums(&s)); if let Some(r) = ROOMS.lock().unwrap().as_ref().and_then(|m| m.get(&b.id)) { b.room = Some(*r); } v.push(b); } }
    }
    let mut old: Vec<Batch> = fs::read_dir(past()).into_iter().flatten().flatten().filter_map(|e| { let n = e.file_name().into_string().ok()?; let id = n.strip_suffix(".txt").filter(|i| is_id(i))?; read_note(id, "", &fs::read_to_string(e.path()).ok()?) }).collect();
    old.sort_by(|a, b| b.id.cmp(&a.id));
    // The list keeps the last 500. Only our own notes about what is gone or back.
    for b in old.iter().skip(500).filter(|b| b.state != State::Going) { let _ = fs::remove_file(past().join(format!("{}.txt", b.id))); }
    old.truncate(500);
    old.retain(|b| !v.iter().any(|x| x.id == b.id));
    v.extend(old);
    v.sort_by(|a, b| b.id.cmp(&a.id));
    TORN.store(torn, std::sync::atomic::Ordering::Relaxed); v
}

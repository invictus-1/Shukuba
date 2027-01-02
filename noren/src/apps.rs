//! Which programs there are, their icons, and what is pinned. Everything here runs on threads of its own: nothing may hold up the window.
//!
//! Two sources, so that one of them can be missing: the shortcuts in the two Start menu folders, and Windows' own list of apps.
use std::{collections::{HashMap, HashSet}, os::windows::fs::MetadataExt, path::{Path, PathBuf}, sync::{atomic::{AtomicUsize, Ordering::*}, Arc}};
use windows::{core::{Interface, HSTRING, PCWSTR, PWSTR}, Win32::{Foundation::SIZE, Graphics::Gdi::*, Storage::FileSystem::WIN32_FIND_DATAW, System::Com::*, UI::Shell::*}};
use windows_sys::Win32::System::Threading as th;

/// How a program is started.
#[derive(Clone, PartialEq, Debug)]
pub enum How {
    /** By ourselves, without Windows' shell. */ Direct { exe: String, args: String, dir: String, show: u16, link: String },
    /** Something only the shell understands: a document, a link that asks for more rights, a place. */ Shell(String),
    /** A Store app, by its id. */ Store(String),
}
/// Ready to draw, see-through parts multiplied in.
#[derive(PartialEq, Debug)]
pub struct Pic { pub w: i32, pub h: i32, pub px: Vec<u32> }
#[derive(Clone, Debug)]
pub struct App { /** Never changes: the shortcut's path or the id. */ pub key: String, pub name: String, /** For looking it up while typing. */ pub plain: String, pub how: How, /** When the shortcut was changed last. */ pub stamp: u64, pub pic: Option<Arc<Pic>>, /** Found by typing, but not in the list: uninstallers and the like. */ pub aside: bool, /** Not in the Start menu itself, only pinned. */ pub loose: bool }
#[derive(Clone, PartialEq, Debug)]
pub struct Pin { pub key: String, pub name: String, /** The group it stands in. Empty: none. */ pub group: String }

/// Small letters without marks: "Dōga" is found by "doga".
pub fn plain(s: &str) -> String {
    s.chars().flat_map(char::to_lowercase).map(|c| match c {
        'à'..='å' | 'ā' | 'ă' | 'ą' => 'a', 'ç' | 'ć' | 'č' => 'c', 'è'..='ë' | 'ē' | 'ę' | 'ě' => 'e', 'ё' => 'е', 'ì'..='ï' | 'ī' | 'ı' => 'i', 'ñ' | 'ń' | 'ň' => 'n',
        'ò'..='ö' | 'ø' | 'ō' | 'ő' => 'o', 'ù'..='ü' | 'ū' | 'ů' | 'ű' => 'u', 'ý' | 'ÿ' => 'y', 'š' | 'ś' => 's', 'ž' | 'ź' | 'ż' => 'z', 'ł' => 'l', 'đ' => 'd', '\u{300}'..='\u{36f}' => '\u{0}', c => c,
    }).filter(|c| *c != '\u{0}').collect()
}
/// How well a name fits what was typed: smaller is better, None not at all. Several words may come in any order.
pub fn fits(name: &str, ask: &str) -> Option<u32> {
    if ask.is_empty() { return None; }
    if name == ask { return Some(0); }
    if name.starts_with(ask) { return Some(1); }
    let words: Vec<&str> = name.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).collect();
    if words.iter().any(|w| w.starts_with(ask)) { return Some(2); }
    let first: String = words.iter().filter_map(|w| w.chars().next()).collect();
    if ask.chars().count() > 1 && first.starts_with(ask) { return Some(3); }
    if ask.contains(' ') && ask.split_whitespace().all(|a| words.iter().any(|w| w.starts_with(a))) { return Some(4); }
    if name.contains(ask) { return Some(5); }
    if ask.contains(' ') && ask.split_whitespace().all(|a| name.contains(a)) { return Some(6); }
    None
}
/// The apps that fit, best first. Pinned ones win among equals.
pub fn find(apps: &[App], pins: &HashSet<&str>, ask: &str) -> Vec<usize> {
    let ask = plain(ask.trim());
    let mut v: Vec<(u32, bool, bool, usize, usize)> = apps.iter().enumerate().filter_map(|(i, a)| fits(&a.plain, &ask).map(|f| (f, a.aside, !pins.contains(a.key.as_str()), a.plain.len(), i))).collect();
    v.sort_unstable_by_key(|x| (x.1, x.0, x.2, x.3, x.4)); v.into_iter().map(|x| x.4).collect()
}

fn w(s: &str) -> HSTRING { HSTRING::from(s) }
unsafe fn taken(p: windows::core::Result<PWSTR>) -> Option<String> { unsafe { let p = p.ok()?; let s = p.to_string().ok(); CoTaskMemFree(Some(p.0 as _)); s } }
fn expand(s: &str) -> String { if !s.contains('%') { return s.into(); } unsafe { let i = crate::wide(s); let mut b = vec![0u16; 32768]; let n = windows_sys::Win32::System::Environment::ExpandEnvironmentStringsW(i.as_ptr(), b.as_mut_ptr(), b.len() as u32) as usize; if n == 0 || n > b.len() { s.into() } else { String::from_utf16_lossy(&b[..n - 1]) } } }
/// Reads a shortcut. Never searches for a target that has moved, and never asks anything.
/// Whether it lies on a drive of this PC. A server that is off would let everybody wait who only asks whether something is there.
pub fn near(p: &str) -> bool { p.get(..3).is_none_or(|r| !r.starts_with(r"\\") && unsafe { windows_sys::Win32::Storage::FileSystem::GetDriveTypeW(crate::wide(r).as_ptr()) } != 4) }
/// On a server, or on a drive that isn't plugged in just now: nobody can say that it is gone.
pub fn away(p: &str) -> bool { !near(p) || p.as_bytes().get(1) == Some(&b':') && p.get(..3).is_some_and(|r| unsafe { windows_sys::Win32::Storage::FileSystem::GetDriveTypeW(crate::wide(r).as_ptr()) } == 1) }
pub fn link(path: &str) -> Option<How> { unsafe {
    let l: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).ok()?;
    l.cast::<IPersistFile>().ok()?.Load(&w(path), STGM_READ).ok()?;
    let flags = l.cast::<IShellLinkDataList>().ok().and_then(|d| d.GetFlags().ok()).unwrap_or(0);
    let mut b = vec![0u16; 4096]; let text = |b: &[u16]| String::from_utf16_lossy(&b[..b.iter().position(|c| *c == 0).unwrap_or(0)]);
    let _ = l.GetPath(&mut b, &mut WIN32_FIND_DATAW::default(), 0); let exe = expand(&text(&b));
    // Asks for administrator rights, belongs to an installer, or isn't a program: the shell knows how.
    if flags & (0x2000 | 0x1000) != 0 || !exe.to_lowercase().ends_with(".exe") || !away(&exe) && !Path::new(&exe).is_file() { return Some(How::Shell(path.into())); }
    b.fill(0); let _ = l.GetArguments(&mut b); let args = expand(&text(&b)); b.fill(0); let _ = l.GetWorkingDirectory(&mut b); let dir = expand(&text(&b));
    let show = l.GetShowCmd().map_or(1, |s| s.0 as u16);
    Some(How::Direct { exe, args, dir, show, link: path.into() })
} }
pub fn known(id: *const windows_sys::core::GUID) -> Option<PathBuf> { unsafe { let mut p = std::ptr::null_mut(); let r = windows_sys::Win32::UI::Shell::SHGetKnownFolderPath(id, 0, std::ptr::null_mut(), &mut p); let s = (r == 0 && !p.is_null()).then(|| { let n = (0..).take_while(|i| *p.add(*i) != 0).count(); PathBuf::from(String::from_utf16_lossy(std::slice::from_raw_parts(p, n))) }); CoTaskMemFree(Some(p as _)); s } }
/// The two Start menu folders: this person's and everybody's.
pub fn roots() -> Vec<PathBuf> { use windows_sys::Win32::UI::Shell::*; [&FOLDERID_Programs, &FOLDERID_CommonPrograms, &FOLDERID_StartMenu, &FOLDERID_CommonStartMenu].into_iter().filter_map(|i| known(i)).collect() }
/// Folders for the right side: a name, where it is, and its sign.
pub fn places() -> Vec<(&'static str, String, &'static str)> {
    use windows_sys::Win32::UI::Shell::*; use crate::{sign::*, words::key};
    let mut v: Vec<_> = [(key("Documents"), &FOLDERID_Documents, crate::path::NOTE), (key("Downloads"), &FOLDERID_Downloads, crate::path::UPDATE), (key("Pictures"), &FOLDERID_Pictures, PICTURE), (key("Music"), &FOLDERID_Music, MUSIC), (key("Videos"), &FOLDERID_Videos, FILM), (key("Own folder"), &FOLDERID_Profile, crate::path::FOLDER)].into_iter().filter_map(|(n, i, s)| known(i).map(|p| (n, p.to_string_lossy().into_owned(), s))).collect();
    v.push((key("This PC"), "shell:MyComputerFolder".into(), SCREEN)); v.push((key("Settings"), "ms-settings:".into(), GEAR)); v.push((key("Control Panel"), "shell:ControlPanelFolder".into(), crate::path::SETTINGS)); v
}
fn stamp(p: &Path) -> u64 { p.metadata().map_or(0, |m| m.last_write_time()) }
/// All shortcuts below a folder. Links to other folders aren't followed.
fn walk(d: &Path, out: &mut Vec<PathBuf>, deep: u8) {
    let Ok(r) = std::fs::read_dir(d) else { return };
    for e in r.flatten() { let Ok(t) = e.file_type() else { continue }; if t.is_dir() { if deep < 8 { walk(&e.path(), out, deep + 1); } } else if e.path().extension().is_some_and(|x| ["lnk", "url", "appref-ms"].iter().any(|k| x.eq_ignore_ascii_case(k))) && out.len() < 5000 { out.push(e.path()); } }
}
fn aside(n: &str) -> bool { let n = plain(n); ["uninstall", "deinstall", "readme", "read me", "release notes", "website", "license", "desinstal", "удал", "卸载", "アンインストール", "제거"].iter().any(|k| n.contains(k)) }
fn from_link(p: &Path, loose: bool) -> Option<App> {
    if p.extension().is_some_and(|x| x.eq_ignore_ascii_case("exe")) { return Some(App { stamp: stamp(p), loose, ..file(&p.to_string_lossy()) }); }
    let key = p.to_string_lossy().into_owned(); let name = p.file_stem()?.to_string_lossy().into_owned();
    let how = if p.extension().is_some_and(|x| x.eq_ignore_ascii_case("lnk")) { link(&key)? } else { How::Shell(key.clone()) };
    Some(App { plain: plain(&name), aside: aside(&name), stamp: stamp(p), key, name, how, pic: None, loose })
}
/// Whether a file can be pinned though it stands in no Start menu: a program, or a shortcut. Only its name is looked at.
pub fn runs(p: &str) -> bool { let b = p.as_bytes(); p.len() < 4096 && (b.get(1) == Some(&b':') && b.get(2) == Some(&b'\\') || p.starts_with(r"\\")) && !p.contains(['\t', '\n', '\r']) && Path::new(p).extension().is_some_and(|x| ["exe", "bat", "cmd", "lnk"].iter().any(|k| x.eq_ignore_ascii_case(k))) }
/// Such a file as a program, without asking the drive. A shortcut is read the next time all programs are looked at.
pub fn file(p: &str) -> App {
    let name = Path::new(p).file_stem().map_or(String::new(), |n| n.to_string_lossy().into_owned()); let exe = Path::new(p).extension().is_some_and(|x| x.eq_ignore_ascii_case("exe"));
    App { key: p.into(), plain: plain(&name), aside: aside(&name), name, how: if exe { How::Direct { exe: p.into(), args: String::new(), dir: String::new(), show: 1, link: p.into() } } else { How::Shell(p.into()) }, stamp: 0, pic: None, loose: true }
}
/// Whether this program is that file: by its own place, or because its shortcut starts just that and nothing more.
pub fn is_file(a: &App, p: &str) -> bool { a.key.eq_ignore_ascii_case(p) || matches!(&a.how, How::Direct { exe, args, .. } if args.is_empty() && exe.eq_ignore_ascii_case(p)) }
/// Windows' own list of apps: Store apps, and whatever has no shortcut.
fn windows_list() -> Vec<(String, String)> { unsafe {
    let mut v = vec![];
    let Ok(f) = SHCreateItemFromParsingName::<_, _, IShellItem>(&w("shell:AppsFolder"), None) else { return v };
    let Ok(e) = f.BindToHandler::<_, IEnumShellItems>(None, &BHID_EnumItems) else { return v };
    loop {
        let mut one = [None]; let mut n = 0; if e.Next(&mut one, Some(&mut n)).is_err() || n == 0 || v.len() > 5000 { break; }
        let Some(i) = one[0].take() else { break };
        if let (Some(n), Some(id)) = (taken(i.GetDisplayName(SIGDN_NORMALDISPLAY)), taken(i.GetDisplayName(SIGDN_PARENTRELATIVEPARSING))) { v.push((n, id)); }
    }
    v
} }
/// Windows' own Recycle Bin: no program, but it is found, pinned and dragged like one. Its stamp says how full it was: 1 empty, 2 not.
pub const BIN: &str = "shell:RecycleBinFolder";
pub fn bin_name() -> &'static str { crate::words::tr("Windows' Recycle Bin") }
/// What a program is found by. The bin has other names too, and the English one in every language.
fn sought(key: &str, name: &str) -> String { if key != BIN { return plain(name); } let w = crate::words::key("recycle bin trash deleted files"); format!("{} {} {w}", plain(name), plain(crate::words::tr(w))) }
/// The bin is called as the menu's language has it now.
pub fn named(a: &mut App) { if a.key == BIN { a.name = bin_name().into(); a.plain = sought(BIN, &a.name); } }
pub fn bin() -> App { let mut a = App { key: BIN.into(), name: String::new(), plain: String::new(), how: How::Shell(BIN.into()), stamp: 0, pic: None, aside: false, loose: false }; named(&mut a); a }
/// Whether something lies in it. Only the first thing is asked for: counting all of it can take long.
pub fn bin_full() -> bool { unsafe {
    let Ok(f) = SHCreateItemFromParsingName::<_, _, IShellItem>(&w(BIN), None) else { return false }; let Ok(e) = f.BindToHandler::<_, IEnumShellItems>(None, &BHID_EnumItems) else { return false };
    let mut one = [None]; let mut n = 0; e.Next(&mut one, Some(&mut n)).is_ok() && n > 0
} }
/// Everything that can be started. `old` gives the icons it has already.
pub fn scan(old: &[App], pins: &[Pin]) -> Vec<App> {
    let mut files = vec![]; let mut seen = HashSet::new(); for r in roots() { walk(&r, &mut files, 0); }
    let mut v: Vec<App> = files.iter().filter(|p| seen.insert(p.to_string_lossy().to_lowercase())).filter_map(|p| from_link(p, false)).collect();
    // The same program in both folders, or twice under one name.
    let mut same = HashSet::new(); v.retain(|a| same.insert((a.plain.clone(), match &a.how { How::Direct { exe, args, .. } => format!("{}|{args}", exe.to_lowercase()), h => format!("{h:?}") })));
    let names: HashSet<String> = v.iter().map(|a| a.plain.clone()).collect();
    for (n, id) in windows_list() {
        let store = id.contains('!'); let p = plain(&n); if !store && names.contains(&p) || n.is_empty() { continue; }
        let how = if store { How::Store(id.clone()) } else { How::Shell(format!(r"shell:AppsFolder\{id}")) };
        v.push(App { key: id, aside: aside(&n), plain: p, name: n, how, stamp: 0, pic: None, loose: false });
    }
    v.push(bin()); let have: HashSet<String> = v.iter().map(|a| a.key.clone()).collect();
    for p in pins { if !have.contains(&p.key) && Path::new(&p.key).is_file() { if let Some(a) = from_link(Path::new(&p.key), true) { v.push(a); } } }
    let was: HashMap<&str, &App> = old.iter().map(|a| (a.key.as_str(), a)).collect();
    for a in &mut v { if let Some(o) = was.get(a.key.as_str()) { if a.key == BIN { a.stamp = o.stamp; } if o.stamp == a.stamp { a.pic = o.pic.clone(); } } }
    v.sort_by(|a, b| a.plain.cmp(&b.plain).then_with(|| a.key.cmp(&b.key))); v
}

// ---- icons ----

pub fn icon(a: &App, px: i32) -> Option<Pic> { unsafe {
    let from = match &a.how { How::Store(id) => format!(r"shell:AppsFolder\{id}"), How::Shell(s) if s.starts_with("shell:") => s.clone(), _ => a.key.clone() };
    let f: IShellItemImageFactory = SHCreateItemFromParsingName(&w(&from), None).ok()?;
    let b = f.GetImage(SIZE { cx: px, cy: px }, SIIGBF_ICONONLY).ok()?;
    let mut m = BITMAP::default(); GetObjectW(b.into(), size_of::<BITMAP>() as i32, Some(&mut m as *mut _ as _));
    let (iw, ih) = (m.bmWidth, m.bmHeight.abs()); let mut r = None;
    if iw > 0 && ih > 0 && iw <= 1024 && ih <= 1024 {
        let mut p = vec![0u32; (iw * ih) as usize]; let mut i = BITMAPINFO { bmiHeader: BITMAPINFOHEADER { biSize: 40, biWidth: iw, biHeight: -ih, biPlanes: 1, biBitCount: 32, ..Default::default() }, ..Default::default() };
        let d = GetDC(None); let n = GetDIBits(d, b, 0, ih as u32, Some(p.as_mut_ptr() as _), &mut i, DIB_RGB_COLORS); ReleaseDC(None, d);
        if n == ih { mixed(&mut p); r = Some(Pic { w: iw, h: ih, px: p }); }
    }
    let _ = DeleteObject(b.into()); r.map(|p| if p.w != px || p.h != px { shrink(&p, px) } else { p })
} }
/// Some icons come without see-through parts, some with them not multiplied in yet.
fn mixed(p: &mut [u32]) {
    if p.iter().all(|c| c >> 24 == 0) { for c in p { *c |= 0xff00_0000; } return; }
    if p.iter().any(|c| { let a = c >> 24; (c >> 16 & 255) > a || (c >> 8 & 255) > a || (c & 255) > a }) { for c in p { let a = *c >> 24; let m = |s: u32| ((*c >> s & 255) * a + 127) / 255 << s; *c = a << 24 | m(16) | m(8) | m(0); } }
}
/// Another size, each new point the middle of what it covers.
pub fn shrink(p: &Pic, to: i32) -> Pic {
    let (kx, ky) = (p.w as f32 / to as f32, p.h as f32 / to as f32); let mut px = Vec::with_capacity((to * to) as usize);
    for y in 0..to { for x in 0..to {
        let (x0, x1, y0, y1) = (x as f32 * kx, (x + 1) as f32 * kx, y as f32 * ky, (y + 1) as f32 * ky); let (mut s, mut all) = ([0f32; 4], 0f32);
        for q in y0 as i32..(y1.ceil() as i32).min(p.h) { let hy = (y1.min((q + 1) as f32) - y0.max(q as f32)).max(0.0); for o in x0 as i32..(x1.ceil() as i32).min(p.w) { let t = hy * (x1.min((o + 1) as f32) - x0.max(o as f32)).max(0.0); let c = p.px[(q * p.w + o) as usize]; for (i, v) in s.iter_mut().enumerate() { *v += t * (c >> (i * 8) & 255) as f32; } all += t; } }
        px.push(s.iter().enumerate().fold(0, |a, (i, v)| a | ((v / all.max(1e-6)).round() as u32).min(255) << (i * 8)));
    } }
    Pic { w: to, h: to, px }
}
/// Gets the missing icons, a few at a time and quietly. `done` hears of each.
pub fn icons(v: &[App], px: i32, first: &HashSet<String>, done: impl Fn(usize, Pic) + Sync) {
    let mut need: Vec<usize> = (0..v.len()).filter(|i| v[*i].pic.as_ref().is_none_or(|p| p.w != px)).collect(); need.sort_by_key(|i| !first.contains(&v[*i].key));
    let at = AtomicUsize::new(0);
    std::thread::scope(|s| for _ in 0..need.len().min(4) { s.spawn(|| unsafe {
        th::SetThreadPriority(th::GetCurrentThread(), th::THREAD_PRIORITY_BELOW_NORMAL); let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE);
        while let Some(&i) = need.get(at.fetch_add(1, Relaxed)) { if let Some(p) = icon(&v[i], px) { done(i, p); } }
        CoUninitialize();
    }); });
}

// ---- kept from last time ----

const HEAD: &[u8; 8] = b"noren 01";
/// The list with its icons in one file, so that the menu is complete at once after signing in.
pub fn keep(home: &Path, v: &[App]) {
    let mut b = HEAD.to_vec(); let put = |b: &mut Vec<u8>, s: &str| { b.extend((s.len() as u32).to_le_bytes()); b.extend(s.as_bytes()); };
    for a in v {
        b.push(1); put(&mut b, &a.key); put(&mut b, &a.name); b.extend(a.stamp.to_le_bytes()); b.push(a.aside as u8 | (a.loose as u8) << 1);
        match &a.how { How::Direct { exe, args, dir, show, link } => { b.push(0); for s in [exe, args, dir, link] { put(&mut b, s); } b.extend(show.to_le_bytes()); } How::Shell(s) => { b.push(1); put(&mut b, s); } How::Store(s) => { b.push(2); put(&mut b, s); } }
        match &a.pic { Some(p) => { b.extend((p.w as u16).to_le_bytes()); b.extend((p.h as u16).to_le_bytes()); for c in &p.px { b.extend(c.to_le_bytes()); } } None => b.extend([0; 4]) }
    }
    b.push(0); write(&home.join("apps.bin"), &b);
}
/// What `keep` wrote. A damaged file is no file.
pub fn kept(home: &Path) -> Vec<App> { std::fs::read(home.join("apps.bin")).ok().and_then(|b| read(&b)).unwrap_or_default() }
pub fn read(b: &[u8]) -> Option<Vec<App>> {
    struct In<'a>(&'a [u8]);
    impl<'a> In<'a> {
        fn n(&mut self, n: usize) -> Option<&'a [u8]> { if self.0.len() < n { return None; } let (a, r) = self.0.split_at(n); self.0 = r; Some(a) }
        fn u16(&mut self) -> Option<u16> { Some(u16::from_le_bytes(self.n(2)?.try_into().ok()?)) }
        fn text(&mut self) -> Option<String> { let n = u32::from_le_bytes(self.n(4)?.try_into().ok()?) as usize; String::from_utf8(self.n(n)?.to_vec()).ok() }
    }
    let mut i = In(b.strip_prefix(HEAD)?); let mut v = vec![];
    while i.n(1)?[0] == 1 {
        let (key, name) = (i.text()?, i.text()?); let stamp = u64::from_le_bytes(i.n(8)?.try_into().ok()?); let f = i.n(1)?[0];
        let how = match i.n(1)?[0] { 0 => { let (exe, args, dir, link) = (i.text()?, i.text()?, i.text()?, i.text()?); How::Direct { exe, args, dir, link, show: i.u16()? } } 1 => How::Shell(i.text()?), 2 => How::Store(i.text()?), _ => return None };
        let (pw, ph) = (i.u16()? as i32, i.u16()? as i32); if pw > 1024 || ph > 1024 { return None; }
        let pic = if pw * ph > 0 { Some(Arc::new(Pic { w: pw, h: ph, px: i.n((pw * ph * 4) as usize)?.chunks_exact(4).map(|c| u32::from_le_bytes(c.try_into().unwrap())).collect() })) } else { None };
        v.push(App { plain: sought(&key, &name), key, name, how, stamp, pic, aside: f & 1 != 0, loose: f & 2 != 0 });
    }
    i.0.is_empty().then_some(v)
}
/// Written beside it first, so that there is always a whole one.
/// And on the drive for good before it takes the old one's place: after a power cut there is one or the other.
pub fn write(p: &Path, b: &[u8]) -> bool { let t = p.with_extension("new"); let put = || -> std::io::Result<()> { let mut f = std::fs::File::create(&t)?; std::io::Write::write_all(&mut f, b)?; f.sync_all()?; drop(f); std::fs::rename(&t, p) }; put().is_ok() }

// ---- pinned ----

/// None only if there never were any. A list that can't be read just now (somebody holds it) is not the first start: it is put aside before a new one is written.
pub fn pins(home: &Path) -> Option<Vec<Pin>> { let f = home.join("pins.txt"); let mut n = 0; let b = loop { match std::fs::read(&f) { Ok(b) => break b, Err(e) if e.kind() == std::io::ErrorKind::NotFound => return None, Err(_) if n < 20 => { n += 1; std::thread::sleep(std::time::Duration::from_millis(100)); } Err(_) => { UNREAD.store(true, std::sync::atomic::Ordering::SeqCst); return Some(vec![]); } } };
    Some(String::from_utf8_lossy(&b).lines().filter_map(|l| { let mut p = l.split('\t'); let (n, k) = (p.next()?, p.next()?); Some(Pin { key: k.into(), name: n.into(), group: p.next().unwrap_or_default().into() }) }).collect()) }
static UNREAD: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
pub fn keep_pins(home: &Path, v: &[Pin]) -> bool { if UNREAD.load(std::sync::atomic::Ordering::SeqCst) { if std::fs::rename(home.join("pins.txt"), home.join("pins.old")).is_err() { return false; } UNREAD.store(false, std::sync::atomic::Ordering::SeqCst); } write(&home.join("pins.txt"), v.iter().map(|p| if p.group.is_empty() { format!("{}\t{}\n", p.name, p.key) } else { format!("{}\t{}\t{}\n", p.name, p.key, p.group) }).collect::<String>().as_bytes()) }
/// The first start. What Start11 has pinned, in its order. Only read, once. Shortcuts that lie in no Start menu are copied to us, so they stay if Start11 goes.
pub fn first_pins(home: &Path, apps: &[App]) -> Vec<Pin> {
    let mut v: Vec<Pin> = vec![];
    for p in start11() {
        let p = Path::new(&p); let Some(a) = from_link(p, true) else { continue };
        let same = |b: &&App| !b.loose && (matches!((&a.how, &b.how), (How::Direct { exe: x, args: y, .. }, How::Direct { exe: r, args: s, .. }) if x.eq_ignore_ascii_case(r) && y == s));
        let key = match apps.iter().filter(same).min_by_key(|b| b.plain != a.plain) { Some(b) => b.key.clone(), None => {
            let d = home.join("Pinned"); let _ = std::fs::create_dir_all(&d); let Ok(b) = std::fs::read(p) else { continue }; let n = p.file_stem().unwrap_or_default().to_string_lossy(); let e = p.extension().unwrap_or_default().to_string_lossy();
            // Two of the same name from different folders are two.
            let Some(to) = (1..100).map(|i| d.join(if i == 1 { format!("{n}.{e}") } else { format!("{n} {i}.{e}") })).find(|t| std::fs::read(t).map_or(true, |o| o == b)) else { continue }; if std::fs::write(&to, &b).is_err() { continue; } to.to_string_lossy().into_owned() } };
        if v.iter().all(|x| x.key != key) { v.push(Pin { key, name: a.name, group: String::new() }); }
    }
    if v.is_empty() { for n in ["Seikatsu", "Kaidō", "Zakki", "Shorui", "Tasogare", "Ongaku", "Dōga", "Hizou", "Hikyaku", "Saihai", "Calculator", "Notepad", "Paint", "Settings"] { if let Some(a) = apps.iter().find(|a| a.plain == plain(n)).or_else(|| apps.iter().find(|a| is_windows(n, a))) { v.push(Pin { key: a.key.clone(), name: a.name.clone(), group: String::new() }); } } }
    v
}
/// Windows' own programs have another name in every language: by what they are.
fn is_windows(n: &str, a: &App) -> bool {
    let (store, file) = match n { "Calculator" => ("microsoft.windowscalculator_", ""), "Notepad" => ("microsoft.windowsnotepad_", r"\notepad.exe"), "Paint" => ("microsoft.paint_", r"\mspaint.exe"), "Settings" => ("windows.immersivecontrolpanel_", ""), _ => return false };
    match &a.how { How::Store(i) => i.to_lowercase().starts_with(store), How::Direct { exe, args, .. } => !file.is_empty() && args.is_empty() && exe.to_lowercase().ends_with(file), How::Shell(_) => false }
}
/// The value's name is a shortcut, its text the place in the order.
fn start11() -> Vec<String> { unsafe {
    use windows::Win32::System::Registry::*; let mut h = HKEY::default(); let mut v: Vec<(u32, String)> = vec![];
    if RegOpenKeyExW(HKEY_CURRENT_USER, &w(r"Software\Stardock\Start8\Start8.ini\Pinned"), None, KEY_READ, &mut h).0 != 0 { return vec![]; }
    for i in 0..200 {
        let (mut n, mut d) = (vec![0u16; 2048], vec![0u8; 64]); let (mut nn, mut dn) = (n.len() as u32, d.len() as u32);
        if RegEnumValueW(h, i, Some(PWSTR(n.as_mut_ptr())), &mut nn, None, None, Some(d.as_mut_ptr()), Some(&mut dn)).0 != 0 { break; }
        let t = String::from_utf16_lossy(&d[..dn as usize].chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect::<Vec<_>>());
        let p = String::from_utf16_lossy(&n[..nn as usize]); if p.to_lowercase().ends_with(".lnk") && Path::new(&p).is_file() { v.push((t.trim_end_matches('\0').parse().unwrap_or(999), p)); }
    }
    let _ = RegCloseKey(h); let _ = PCWSTR::null(); v.sort(); v.into_iter().map(|x| x.1).collect()
} }

#[cfg(test)]
mod tests {
    use super::*;
    pub fn app(n: &str) -> App { App { key: format!(r"C:\links\{n}.lnk"), name: n.into(), plain: plain(n), how: How::Shell("x".into()), stamp: 7, pic: None, aside: aside(n), loose: false } }
    #[test]
    fn the_right_one_comes_first() {
        let v: Vec<App> = ["Paint room", "Harbor game", "Dōga", "Visual Studio Code", "Uninstall Dōga", "Repaint", "Studio", "Mail desk"].map(app).into(); let none = HashSet::new();
        let f = |a: &str| find(&v, &none, a).iter().map(|i| v[*i].name.clone()).collect::<Vec<_>>();
        assert_eq!(f("doga"), ["Dōga", "Uninstall Dōga"]); assert_eq!(f("paint"), ["Paint room", "Repaint"]); assert_eq!(f("vsc"), ["Visual Studio Code"]);
        assert_eq!(f("studio"), ["Studio", "Visual Studio Code"]); assert_eq!(f("code vis"), ["Visual Studio Code"]); assert_eq!(f(" GAME "), ["Harbor game"]); assert!(f("").is_empty() && f("  ").is_empty() && f("zzz").is_empty());
        let one = HashSet::from([v[5].key.as_str()]); assert_eq!(find(&v, &one, "p")[0], 0);
    }
    #[test]
    fn pins_somebody_holds_are_never_written_over() {
        use std::os::windows::fs::OpenOptionsExt; let h = crate::home(); std::fs::create_dir_all(&h).unwrap(); let f = h.join("pins.txt"); let _ = std::fs::remove_file(&f); assert!(pins(&h).is_none()); let one = |n: &str| vec![Pin { key: format!("k{n}"), name: n.into(), group: String::new() }]; assert!(keep_pins(&h, &one("a"))); assert_eq!(pins(&h).unwrap().len(), 1);
        let held = std::fs::OpenOptions::new().read(true).share_mode(0).open(&f).unwrap(); assert_eq!(pins(&h).map(|v| v.len()), Some(0), "not the first start"); assert!(!keep_pins(&h, &one("b"))); drop(held);
        assert!(keep_pins(&h, &one("b"))); assert_eq!(pins(&h).unwrap()[0].name, "b"); assert!(std::fs::read_to_string(h.join("pins.old")).unwrap().contains("ka"));
    }
    #[test]
    fn windows_programs_in_any_language() {
        let made = |name: &str, how: How| App { how, ..app(name) }; let v = [made("Rechner", How::Store("Microsoft.WindowsCalculator_8wekyb3d8bbwe!App".into())), made("Einstellungen", How::Store(r"windows.immersivecontrolpanel_cw5n1h2txyewy!microsoft.windows.immersivecontrolpanel".into())), made("Editor", How::Direct { exe: r"C:\WINDOWS\system32\notepad.exe".into(), args: String::new(), dir: String::new(), show: 1, link: "x".into() }), made("Editor mit Datei", How::Direct { exe: r"C:\WINDOWS\system32\notepad.exe".into(), args: "a.txt".into(), dir: String::new(), show: 1, link: "x".into() })];
        for (n, i) in [("Calculator", 0), ("Settings", 1), ("Notepad", 2)] { assert_eq!(v.iter().position(|a| is_windows(n, a)), Some(i), "{n}"); } assert!(!v.iter().any(|a| is_windows("Paint", a) || is_windows("Kaid\u{14d}", a)));
    }
    #[test]
    fn a_server_is_never_asked() { assert!(away(r"\\nobody\share\a.exe") && !away(r"C:\nothing here.exe") && !away("") && !away("Some.App_x!App")); assert!(!near(r"\\nobody\share\a.exe") && near(r"C:\Windows\explorer.exe") && near("") && near("a")); }
    #[test]
    fn the_kept_list_comes_back_and_a_damaged_one_is_refused() {
        let mut v: Vec<App> = ["A", "Ōsaka 地図"].map(app).into(); v[0].pic = Some(Arc::new(Pic { w: 2, h: 1, px: vec![0xff010203, 0] })); v[1].how = How::Direct { exe: "e".into(), args: "a b".into(), dir: "".into(), show: 3, link: "l".into() }; v[1].loose = true;
        let d = std::env::temp_dir().join(format!("noren-test-{}", std::process::id())); std::fs::create_dir_all(&d).unwrap(); keep(&d, &v);
        let b = std::fs::read(d.join("apps.bin")).unwrap(); let r = read(&b).unwrap(); assert_eq!(r.len(), 2); assert!(r[0].pic == v[0].pic && r[1].how == v[1].how && r[1].loose && r[1].plain == v[1].plain);
        for n in 0..b.len() { assert!(read(&b[..n]).is_none(), "{n}"); }
        for i in 0..b.len() { let mut c = b.clone(); c[i] ^= 0xff; let _ = read(&c); }
        let p = vec![Pin { key: "k".into(), name: "n".into(), group: String::new() }, Pin { key: "l".into(), name: "o".into(), group: "Every day".into() }]; assert!(keep_pins(&d, &p) && pins(&d).unwrap() == p); assert!(kept(&d.join("nowhere")).is_empty());
    }
    #[test]
    fn a_smaller_icon_keeps_its_colour() { let p = shrink(&Pic { w: 4, h: 4, px: vec![0xff204060; 16] }, 3); assert!(p.px.iter().all(|c| *c == 0xff204060)); }
    #[test]
    fn icons_without_or_with_open_parts() { let mut a = [0x102030u32]; mixed(&mut a); assert_eq!(a, [0xff102030]); let mut b = [0x80ffffff, 0]; mixed(&mut b); assert_eq!(b, [0x80808080, 0]); let mut c = [0x80808080, 0]; mixed(&mut c); assert_eq!(c, [0x80808080, 0]); }
}

//! What other programs put into the menu of the right button. They bring code of their own for it, and that code runs inside whoever asks.
//! Kaidō never lets it in: this same program, started with `--others`, asks for it, one level apart. If something in there hangs or falls,
//! only that helper is lost, and the menu simply has fewer lines.
//!
//! It is started with the first press of the right button and ends after a few minutes without one, and always together with Kaidō.
//! Both talk over the pipes Windows gives a program for its input and output. Each message begins with its length.
use crate::{problem_list::Problem, problems::{note, Detail}, safe::wide, work::{News, Wake}};
use std::{io::{Read, Write}, os::windows::process::CommandExt, process::{Child, ChildStdin, Command, Stdio}, sync::{atomic::{AtomicBool, AtomicIsize, Ordering::*}, mpsc::*, Arc}, time::{Duration, Instant}};

/// A small picture, each point with how much it covers.
#[derive(Debug, PartialEq, Clone)]
pub struct Pic { pub w: i32, pub h: i32, pub px: Vec<u32> }
#[derive(Debug, PartialEq, Clone, Default)]
pub struct Entry { pub id: u32, /** Its place in Windows, the same in every language. Often empty. */ pub verb: String, pub words: String, pub line: bool, pub off: bool, pub on: bool, /** Opens another menu: its number. */ pub more: Option<u32>, pub pic: Option<Arc<Pic>> }
/// An answer. `of`: the menu inside another one, or none for the first.
pub enum Said { Menu { ticket: u32, of: Option<u32>, v: Vec<Entry> }, Done(u32, i32), /** The helper is gone, and nobody asked it to go. */ Lost }
pub enum Ask { /** The button is down: be ready. */ Warm, /** For these things in a folder; without names for the folder itself. */ Menu { ticket: u32, folder: String, names: Vec<String>, all: bool }, More(u32, u32), Do { ticket: u32, id: u32, shift: bool, ctrl: bool }, DoNamed(u32, &'static str), /** All of it, as Windows itself shows it. */ Whole(u32), /** It doesn't answer. */ Drop, End }
/// The number of the menu with the programs for a kind of file. It is asked for like the menus inside others, and so are their numbers.
pub const WITH: u32 = 0x10000;
/// The main menu of `of`, in the messages.
const FIRST: u32 = u32::MAX;
const MOST: usize = 80 << 20;

// ---- how it is written down on the way ----

#[derive(Default)] pub struct Out(pub Vec<u8>);
impl Out { pub fn n(mut self, n: u32) -> Out { self.0.extend(n.to_le_bytes()); self } pub fn s(self, s: &str) -> Out { let mut o = self.n(s.len() as u32); o.0.extend(s.as_bytes()); o } pub fn send(self, to: &mut impl Write) -> bool { let mut b = (self.0.len() as u32).to_le_bytes().to_vec(); b.extend(self.0); to.write_all(&b).and_then(|_| to.flush()).is_ok() } }
pub struct In<'a>(pub &'a [u8]);
impl In<'_> { pub fn n(&mut self) -> Option<u32> { let (a, b) = self.0.split_at_checked(4)?; self.0 = b; Some(u32::from_le_bytes(a.try_into().ok()?)) } pub fn s(&mut self) -> Option<String> { let n = self.n()? as usize; let (a, b) = self.0.split_at_checked(n)?; self.0 = b; String::from_utf8(a.to_vec()).ok() } }
pub fn frame(from: &mut impl Read) -> Option<Vec<u8>> { let mut n = [0; 4]; from.read_exact(&mut n).ok()?; let n = u32::from_le_bytes(n) as usize; if n > MOST { return None; } let mut b = vec![0; n]; from.read_exact(&mut b).ok()?; Some(b) }
fn pack(o: Out, e: &Entry) -> Out {
    let mut o = o.n(e.id).n(e.line as u32 | (e.off as u32) << 1 | (e.on as u32) << 2 | (e.more.is_some() as u32) << 3).n(e.more.unwrap_or(0)).s(&e.verb).s(&e.words); let (w, h) = e.pic.as_ref().map_or((0, 0), |p| (p.w, p.h)); o = o.n(w as u32).n(h as u32); if let Some(p) = &e.pic { for x in &p.px { o.0.extend(x.to_le_bytes()); } } o
}
fn unpack(i: &mut In) -> Option<Entry> {
    let (id, f, more, verb, words, w, h) = (i.n()?, i.n()?, i.n()?, i.s()?, i.s()?, i.n()?, i.n()?); if w > 256 || h > 256 { return None; } let n = (w * h * 4) as usize; let (a, b) = i.0.split_at_checked(n)?; i.0 = b;
    let pic = (n > 0).then(|| Arc::new(Pic { w: w as i32, h: h as i32, px: a.chunks_exact(4).map(|c| u32::from_le_bytes(c.try_into().unwrap())).collect() })); Some(Entry { id, verb, words, line: f & 1 != 0, off: f & 2 != 0, on: f & 4 != 0, more: (f & 8 != 0).then_some(more), pic })
}
fn heard(b: &[u8]) -> Option<Said> { let mut i = In(b); Some(match i.n()? {
    0 => { let (ticket, of, n) = (i.n()?, i.n()?, i.n()?); if n > 2000 { return None; } let mut v = vec![]; for _ in 0..n { v.push(unpack(&mut i)?); } Said::Menu { ticket, of: (of != FIRST).then_some(of), v } } 2 => Said::Done(i.n()?, i.n()? as i32), _ => return None }) }

// ---- the side of Kaidō ----

struct Helper { child: Child, to: ChildStdin, meant: Arc<AtomicBool>, /** Something was started in it, and whether that has come back. */ busy: bool, back: Arc<AtomicBool>, used: Instant }
impl Helper {
    fn start(tell: &Sender<News>, wake: &Wake) -> Option<Helper> {
        let mut child = Command::new(std::env::current_exe().ok()?).arg("--others").stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).creation_flags(0x0800_0000).spawn().ok()?;
        let (to, mut from) = (child.stdin.take()?, child.stdout.take()?); let (meant, back) = (Arc::new(AtomicBool::new(false)), Arc::new(AtomicBool::new(true))); let (m, b, tell, wake) = (meant.clone(), back.clone(), tell.clone(), wake.clone());
        std::thread::spawn(move || { while let Some(s) = frame(&mut from).and_then(|b| heard(&b)) { if matches!(s, Said::Done(..)) { b.store(true, Release); } if m.load(Acquire) { return; } let _ = tell.send(News::Others(s)); wake(); } if !m.load(Acquire) { let _ = tell.send(News::Others(Said::Lost)); wake(); } }); Some(Helper { child, to, meant, busy: false, back, used: Instant::now() })
    }
    fn say(&mut self, o: Out) -> bool { o.send(&mut self.to) }
    /// Somebody still uses it: what was started hasn't come back, or has a window open.
    fn held(&self) -> bool { if !self.busy { return false; } if !self.back.load(Acquire) { return true; } unsafe {
        use windows_sys::Win32::{Foundation::{HWND, LPARAM}, UI::WindowsAndMessaging::*}; unsafe extern "system" fn each(h: HWND, l: LPARAM) -> i32 { unsafe { let v = &mut *(l as *mut (u32, bool)); let mut p = 0; GetWindowThreadProcessId(h, &mut p); if p == v.0 && IsWindowVisible(h) != 0 { v.1 = true; } } 1 }
        let mut v = (self.child.id(), false); EnumWindows(Some(each), &mut v as *mut _ as LPARAM); v.1 } }
    fn gone(&mut self) -> bool { !matches!(self.child.try_wait(), Ok(None)) }
    /// Its pipe closed means go. Whoever hangs is ended.
    fn leave(mut self) { self.meant.store(true, Release); drop(self.to); for _ in 0..20 { if !matches!(self.child.try_wait(), Ok(None)) { return; } std::thread::sleep(Duration::from_millis(10)); } let _ = self.child.kill(); let _ = self.child.wait(); }
}
/// The way to the helper. It is only there while somebody needs it.
pub fn start(tell: Sender<News>, wake: Wake) -> (Sender<Ask>, std::thread::JoinHandle<()>) {
    let (ask, todo) = channel::<Ask>(); (ask, std::thread::spawn(move || {
        // Those aside still have a window open, properties for example. They get no more work, and go after ten minutes.
        let mut it: Option<Helper> = None; let mut aside: Vec<Helper> = vec![]; let old = |h: &mut Helper| h.gone() || h.used.elapsed().as_secs() > if h.busy { 600 } else { 180 };
        loop {
            let a = if it.is_none() && aside.is_empty() { todo.recv().map_err(|_| RecvTimeoutError::Disconnected) } else { todo.recv_timeout(Duration::from_secs(20)) };
            let mut i = 0; while i < aside.len() { if old(&mut aside[i]) || aside.len() > 3 { aside.remove(i).leave(); } else { i += 1; } } if it.as_mut().is_some_and(old) { it.take().unwrap().leave(); }
            let a = match a { Ok(a) => a, Err(RecvTimeoutError::Timeout) => continue, Err(_) => Ask::End };
            match a { Ask::End => { for h in it.take().into_iter().chain(aside.drain(..)) { h.leave(); } return; } Ask::Drop => { if let Some(h) = it.take() { note(Problem::Others, Detail::None); h.leave(); } continue; } _ => {} }
            // Tests have no program that could be started for it.
            if cfg!(test) { continue; }
            if matches!(a, Ask::Menu { .. }) && it.as_ref().is_some_and(Helper::held) { let h = it.take().unwrap(); h.meant.store(true, Release); aside.push(h); }
            if it.is_none() { if matches!(a, Ask::More(..) | Ask::Do { .. } | Ask::DoNamed(..) | Ask::Whole(..)) { let _ = tell.send(News::Others(Said::Lost)); wake(); continue; } it = Helper::start(&tell, &wake); } let Some(h) = &mut it else { note(Problem::Others, Detail::None); let _ = tell.send(News::Others(Said::Lost)); wake(); continue }; h.used = Instant::now();
            let ok = match a {
                Ask::Menu { ticket, folder, names, all } => { let mut o = Out::default().n(1).n(ticket).n(all as u32).s(&folder).n(names.len() as u32); for n in &names { o = o.s(n); } h.say(o) }
                Ask::More(t, n) => h.say(Out::default().n(2).n(t).n(n)),
                Ask::Do { ticket, id, shift, ctrl } => { h.busy = true; h.back.store(false, Release); front(&h.child); h.say(Out::default().n(4).n(ticket).n(id).n(shift as u32 | (ctrl as u32) << 1)) } Ask::DoNamed(t, v) => { h.busy = true; h.back.store(false, Release); front(&h.child); h.say(Out::default().n(5).n(t).s(v)) } Ask::Whole(t) => { h.busy = true; h.back.store(false, Release); front(&h.child); h.say(Out::default().n(6).n(t)) } _ => true };
            if !ok { it.take().unwrap().leave(); note(Problem::Others, Detail::None); let _ = tell.send(News::Others(Said::Lost)); wake(); }
        }
    }))
}
/// What it starts may come to the front, as if Kaidō had started it. Windows forgets that permission at the next click or key, and then the window of
/// "Extract All" opened behind Kaidō, as if nothing had happened. So Kaidō, being in front itself, brings the first new one there.
fn front(c: &Child) { unsafe {
    use windows_sys::Win32::{Foundation::{HWND, LPARAM}, System::Threading::GetCurrentProcessId, UI::WindowsAndMessaging::*}; let id = c.id(); AllowSetForegroundWindow(id);
    unsafe extern "system" fn each(h: HWND, l: LPARAM) -> i32 { unsafe { let v = &mut *(l as *mut (u32, Vec<isize>)); let mut p = 0; GetWindowThreadProcessId(h, &mut p); if p == v.0 && IsWindowVisible(h) != 0 { v.1.push(h as isize); } } 1 }
    let all = move || { let mut v = (id, vec![]); EnumWindows(Some(each), &mut v as *mut _ as LPARAM); v.1 }; let was = all();
    std::thread::spawn(move || for _ in 0..160 { std::thread::sleep(Duration::from_millis(50)); let f = GetForegroundWindow(); let mut p = 0; if !f.is_null() { GetWindowThreadProcessId(f, &mut p); if p == id && !was.contains(&(f as isize)) { return; } }
        if let Some(h) = all().into_iter().find(|h| !was.contains(h)) { /* Somebody went to another program meanwhile: that one stays in front. */ if p == GetCurrentProcessId() || p == 0 { let h = h as HWND; if SetForegroundWindow(h) == 0 { SetWindowPos(h, std::ptr::null_mut(), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE); } } return; } });
} }

/// What came back for a line whose menu isn't there any more.
const GONE: i32 = 0x80070002u32 as i32;
/// It couldn't be done. Somebody who thought better of it is no fault: Windows has three words for that.
pub fn failed(r: i32) -> bool { r < 0 && !matches!(r as u32, 0x800704c7 | 0x80004004 | 0x80270000) }

// ---- the side of the helper ----

pub fn serve() -> bool { if std::env::args().nth(1).as_deref() != Some("--others") { return false; } inside::run(); true }

mod inside {
    use super::*;
    use std::cell::RefCell;
    use windows::{core::{Interface, HSTRING, PCSTR, PCWSTR, PSTR, w}, Win32::{Foundation::*, Graphics::Gdi::*, System::Ole::OleInitialize, UI::{Controls::{DRAWITEMSTRUCT, MEASUREITEMSTRUCT, ODT_MENU}, Shell::{*, Common::ITEMIDLIST}, WindowsAndMessaging::*}}};

    /// Its own window, for the messages between the two threads and those Windows sends to whoever shows a menu.
    static WINDOW: AtomicIsize = AtomicIsize::new(0);
    struct Now { ticket: u32, menu: IContextMenu, handle: HMENU, /** The menus inside it, by number, with their place in the one above. */ more: Vec<(HMENU, u32)>, folder: String, /** The only file, and the programs for it. */ file: Option<String>, with: Vec<IAssocHandler> }
    thread_local! { static NOW: RefCell<Option<Now>> = const { RefCell::new(None) }; }
    impl Drop for Now { fn drop(&mut self) { unsafe { let _ = DestroyMenu(self.handle); } } }

    /// Without a goodbye to the code of others: some of it hangs exactly there.
    fn end() -> ! { unsafe { let _ = windows::Win32::System::Threading::TerminateProcess(windows::Win32::System::Threading::GetCurrentProcess(), 0); } std::process::exit(0) }
    pub fn run() { unsafe {
        quiet(); let _ = OleInitialize(None); let me = HINSTANCE(windows_sys::Win32::System::LibraryLoader::GetModuleHandleW(std::ptr::null()) as _); let c = WNDCLASSW { lpfnWndProc: Some(proc), hInstance: me, lpszClassName: w!("KaidoOthers"), ..Default::default() }; RegisterClassW(&c);
        let Ok(h) = CreateWindowExW(WS_EX_TOOLWINDOW, w!("KaidoOthers"), w!(""), WS_POPUP, 0, 0, 0, 0, None, None, Some(me), None) else { return }; WINDOW.store(h.0 as isize, Release);
        std::thread::spawn(move || { let mut i = std::io::stdin().lock(); while let Some(b) = frame(&mut i) { let p = Box::into_raw(Box::new(b)); if PostMessageW(Some(HWND(WINDOW.load(Acquire) as _)), WM_APP, WPARAM(0), LPARAM(p as isize)).is_err() { break; } } end(); });
        let mut m = MSG::default(); while GetMessageW(&mut m, None, 0, 0).0 > 0 { let _ = TranslateMessage(&m); DispatchMessageW(&m); } end();
    } }
    /// No window of Windows' about a missing drive or a program that fell.
    fn quiet() { unsafe { windows_sys::Win32::System::Diagnostics::Debug::SetErrorMode(0x8003); } }
    unsafe extern "system" fn proc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT { unsafe {
        if m == WM_APP { let b = Box::from_raw(l.0 as *mut Vec<u8>); let _ = todo(&b); return LRESULT(0); }
        if matches!(m, WM_INITMENUPOPUP | WM_DRAWITEM | WM_MEASUREITEM | WM_MENUCHAR) { if let Some(c) = menu() { if let Some(r) = tell(&c, m, w, l) { return r; } } }
        DefWindowProcW(h, m, w, l)
    } }
    fn menu() -> Option<IContextMenu> { NOW.with(|n| n.try_borrow().ok()?.as_ref().map(|n| n.menu.clone())) }
    unsafe fn tell(c: &IContextMenu, m: u32, w: WPARAM, l: LPARAM) -> Option<LRESULT> { unsafe { if let Ok(c) = c.cast::<IContextMenu3>() { let mut r = LRESULT(0); return c.HandleMenuMsg2(m, w, l, Some(&mut r)).is_ok().then_some(r); } c.cast::<IContextMenu2>().ok()?.HandleMenuMsg(m, w, l).ok().map(|_| LRESULT(0)) } }
    fn answer(o: Out) { if !o.send(&mut std::io::stdout().lock()) { end(); } }

    unsafe fn todo(b: &[u8]) -> Option<()> { unsafe {
        let mut i = In(b); let (what, t) = (i.n()?, i.n()?); let here = || NOW.with(|n| n.borrow().as_ref().is_some_and(|n| n.ticket == t));
        match what {
            1 => { let (all, folder, n) = (i.n()? != 0, i.s()?, i.n()?); let mut names = vec![]; for _ in 0..n { names.push(i.s()?); } NOW.with(|n| n.borrow_mut().take()); if let Ok(n) = open(t, &folder, &names, all) { NOW.with(|x| *x.borrow_mut() = Some(n)); } let v = if here() { list(None) } else { vec![] }; menu_out(t, FIRST, &v); }
            2 => { let k = i.n()?; if here() { let v = if k == WITH { programs() } else { fill(k) }; menu_out(t, k, &v); } }
            4 => { let (id, k) = (i.n()?, i.n()?); let r = if !here() { GONE } else if id >= WITH { with(id - WITH) } else { go(Some(id), "", k) }; answer(Out::default().n(2).n(t).n(r as u32)); }
            5 => { let v = i.s()?; let r = if here() { go(None, &v, 0) } else { GONE }; answer(Out::default().n(2).n(t).n(r as u32)); } 6 => { let r = if here() { whole() } else { GONE }; answer(Out::default().n(2).n(t).n(r as u32)); } _ => {} } Some(())
    } }
    fn menu_out(t: u32, of: u32, v: &[Entry]) { let mut o = Out::default().n(0).n(t).n(of).n(v.len() as u32); for e in v { o = pack(o, e); } answer(o); }

    struct Id(*mut ITEMIDLIST); impl Drop for Id { fn drop(&mut self) { unsafe { ILFree(Some(self.0)); } } }
    unsafe fn id(p: &str) -> windows::core::Result<Id> { unsafe { let mut x = std::ptr::null_mut(); SHParseDisplayName(&HSTRING::from(p), None, &mut x, 0, None)?; Ok(Id(x)) } }
    unsafe fn open(ticket: u32, folder: &str, names: &[String], all: bool) -> windows::core::Result<Now> { unsafe {
        let h = HWND(WINDOW.load(Acquire) as _); let mut file = None;
        let menu: IContextMenu = if names.is_empty() { let at = id(folder)?; let f: IShellFolder = SHBindToObject(None::<&IShellFolder>, at.0, None::<&windows::Win32::System::Com::IBindCtx>)?; f.CreateViewObject(h)? } else {
            // A drive has no folder it lies in: then the name is the whole path.
            let whole = |n: &String| if folder.is_empty() { n.clone() } else { format!("{}\\{n}", folder.trim_end_matches('\\')) }; if names.len() == 1 { file = Some(whole(&names[0])); }
            let ids = names.iter().map(|n| id(&whole(n))).collect::<Result<Vec<_>, _>>()?; let v: Vec<*const ITEMIDLIST> = ids.iter().map(|i| ILFindLastID(i.0) as *const _).collect(); let f: IShellFolder = SHBindToParent(ids[0].0, None)?; f.GetUIObjectOf(h, &v, None)? };
        let handle = CreatePopupMenu()?; let now = Now { ticket, menu, handle, more: vec![], folder: folder.into(), file, with: vec![] }; now.menu.QueryContextMenu(handle, 0, 1, 0x7fff, CMF_NORMAL | if names.is_empty() { 0 } else { CMF_ITEMMENU } | if all { CMF_EXTENDEDVERBS } else { 0 }).ok()?; Ok(now)
    } }
    /// The programs Windows knows for this kind of file, the usual one first.
    unsafe fn programs() -> Vec<Entry> { unsafe {
        let own = |p: windows::core::PWSTR| { let s = p.to_string().unwrap_or_default(); windows::Win32::System::Com::CoTaskMemFree(Some(p.0 as _)); s };
        let Some(f) = NOW.with(|n| n.borrow().as_ref().and_then(|n| n.file.clone())) else { return vec![] }; let Some(end) = std::path::Path::new(&f).extension().map(|e| format!(".{}", e.to_string_lossy())) else { return vec![] };
        let Ok(e) = SHAssocEnumHandlers(&HSTRING::from(end), ASSOC_FILTER_RECOMMENDED) else { return vec![] }; let (mut v, mut all) = (vec![], vec![]);
        while all.len() < 24 { let mut one = [None]; let mut n = 0; if e.Next(&mut one, Some(&mut n)).is_err() || n == 0 { break; } let Some(h) = one[0].take() else { break }; let Ok(words) = h.GetUIName().map(own) else { continue }; if words.is_empty() || v.iter().any(|e: &Entry| e.words == words) { continue; }
            let (mut p, mut i) = (windows::core::PWSTR::null(), 0); let pic = h.GetIconLocation(&mut p, &mut i).is_ok().then(|| own(p)).and_then(|p| super::face(&p, i, 32)).or_else(|| h.GetName().ok().map(own).and_then(|p| super::face(&p, 0, 32)));
            v.push(Entry { id: WITH + all.len() as u32, words, pic: pic.map(Arc::new), ..Default::default() }); all.push(h); }
        NOW.with(|n| if let Some(n) = n.borrow_mut().as_mut() { n.with = all; }); v
    } }
    unsafe fn with(k: u32) -> i32 { unsafe {
        let Some((h, f)) = NOW.with(|n| n.borrow().as_ref().and_then(|n| Some((n.with.get(k as usize)?.clone(), n.file.clone()?)))) else { return -1 };
        let r = (|| { let i: IShellItem = SHCreateItemFromParsingName(&HSTRING::from(f), None::<&windows::Win32::System::Com::IBindCtx>)?; let d: windows::Win32::System::Com::IDataObject = i.BindToHandler(None::<&windows::Win32::System::Com::IBindCtx>, &BHID_DataObject)?; h.Invoke(&d) })(); r.map_or_else(|e: windows::core::Error| e.code().0, |_| 0)
    } }
    /// Fills a menu inside another one: most do it only when somebody opens them.
    unsafe fn fill(k: u32) -> Vec<Entry> { unsafe { let Some((c, m, at)) = NOW.with(|n| n.borrow().as_ref().and_then(|n| n.more.get(k as usize).map(|m| (n.menu.clone(), m.0, m.1)))) else { return vec![] }; tell(&c, WM_INITMENUPOPUP, WPARAM(m.0 as usize), LPARAM(at as isize)); let t = NOW.with(|n| n.borrow().as_ref().map(|n| n.ticket)); settled(m); /* Another file's menu can have come meanwhile. */ if NOW.with(|n| n.borrow().as_ref().map(|n| n.ticket)) == t { list(Some(k)) } else { vec![] } } }
    /// "Send to" goes on filling itself while messages are taken: until nothing has come for a while, 0.4 seconds at most. Kaidō's window doesn't wait for it.
    unsafe fn settled(m: HMENU) { unsafe {
        let began = Instant::now(); let (mut n, mut at) = (GetMenuItemCount(Some(m)), began); while at.elapsed().as_millis() < 60 && began.elapsed().as_millis() < 400 { let mut g = MSG::default(); while PeekMessageW(&mut g, None, 0, 0, PM_REMOVE).as_bool() { if g.message == WM_QUIT { PostQuitMessage(g.wParam.0 as i32); return; } let _ = TranslateMessage(&g); DispatchMessageW(&g); } std::thread::sleep(Duration::from_millis(4)); let now = GetMenuItemCount(Some(m)); if now != n { (n, at) = (now, Instant::now()); } }
    } }
    unsafe fn list(k: Option<u32>) -> Vec<Entry> { unsafe {
        let Some((c, m)) = NOW.with(|n| n.borrow().as_ref().and_then(|n| Some((n.menu.clone(), match k { None => n.handle, Some(k) => n.more.get(k as usize)?.0 })))) else { return vec![] };
        (0..GetMenuItemCount(Some(m)).clamp(0, 400) as u32).filter_map(|p| {
            let mut b = [0u16; 512]; let mut i = MENUITEMINFOW { cbSize: size_of::<MENUITEMINFOW>() as u32, fMask: MIIM_FTYPE | MIIM_ID | MIIM_STRING | MIIM_BITMAP | MIIM_SUBMENU | MIIM_STATE | MIIM_DATA, dwTypeData: windows::core::PWSTR(b.as_mut_ptr()), cch: 511, ..Default::default() }; GetMenuItemInfoW(m, p, true, &mut i).ok()?;
            if i.fType.contains(MFT_SEPARATOR) { return Some(Entry { line: true, ..Default::default() }); } let mut words = plain(&String::from_utf16_lossy(&b[..i.cch.min(511) as usize])); let ours = (1..0x8000).contains(&i.wID); let say = |k: u32| if ours { word(&c, i.wID - 1, k) } else { String::new() }; let verb = say(GCS_VERBW);
            // Drawn by the program itself: only its help says what it is.
            if words.is_empty() { words = say(GCS_HELPTEXTW); } if words.trim().is_empty() { return None; }
            let more = (!i.hSubMenu.is_invalid()).then(|| NOW.with(|n| { let mut n = n.borrow_mut(); let v = &mut n.as_mut().unwrap().more; v.iter().position(|x| x.0 == i.hSubMenu).unwrap_or_else(|| { v.push((i.hSubMenu, p)); v.len() - 1 }) as u32 }));
            Some(Entry { id: i.wID, verb, words, line: false, off: i.fState.0 & 3 != 0, on: i.fState.0 & 8 != 0, more, pic: pic(&c, &i).map(Arc::new) })
        }).collect()
    } }
    unsafe fn word(c: &IContextMenu, id: u32, kind: u32) -> String { unsafe { let mut b = [0u16; 512]; if c.GetCommandString(id as usize, kind, None, PSTR(b.as_mut_ptr() as _), 511).is_err() { return String::new(); } let n = b.iter().position(|x| *x == 0).unwrap_or(0); String::from_utf16_lossy(&b[..n]) } }
    /// Runs one of them. Its own mistakes are its own: it says them itself.
    unsafe fn go(id: Option<u32>, verb: &str, keys: u32) -> i32 { unsafe {
        // Its windows open where its own one is, so that goes to the mouse.
        let mut at = POINT::default(); let _ = GetCursorPos(&mut at); let _ = SetWindowPos(HWND(WINDOW.load(Acquire) as _), None, at.x, at.y, 0, 0, SWP_NOACTIVATE | SWP_NOZORDER | SWP_NOSIZE);
        let Some((c, dir)) = NOW.with(|n| n.borrow().as_ref().map(|n| (n.menu.clone(), n.folder.clone()))) else { return -1 }; let (va, vw) = (std::ffi::CString::new(verb).unwrap_or_default(), HSTRING::from(verb)); let d = HSTRING::from(dir.as_str()); let n = id.map(|i| i as usize - 1);
        let mut i = CMINVOKECOMMANDINFOEX { cbSize: size_of::<CMINVOKECOMMANDINFOEX>() as u32, fMask: /* The words are given twice, the second time in full. */ 0x4000 | CMIC_MASK_PTINVOKE | if keys & 1 != 0 { CMIC_MASK_SHIFT_DOWN } else { 0 } | if keys & 2 != 0 { CMIC_MASK_CONTROL_DOWN } else { 0 }, hwnd: HWND(WINDOW.load(Acquire) as _), nShow: SW_SHOWNORMAL.0, lpDirectoryW: PCWSTR(d.as_ptr()), ptInvoke: at, ..Default::default() };
        (i.lpVerb, i.lpVerbW) = match n { Some(n) => (PCSTR(n as *const u8), PCWSTR(n as *const u16)), None => (PCSTR(va.as_ptr() as _), PCWSTR(vw.as_ptr())) };
        match c.InvokeCommand(&i as *const _ as *const CMINVOKECOMMANDINFO) { Ok(()) => 0, Err(e) => e.code().0 }
    } }

    /// Windows' own menu at the mouse, drawn by Windows. It closes by itself when somebody clicks elsewhere, and for that its window has to be in front.
    unsafe fn whole() -> i32 { unsafe {
        use windows_sys::Win32::UI::Input::KeyboardAndMouse::GetKeyState; let h = HWND(WINDOW.load(Acquire) as _); let Some(m) = NOW.with(|n| n.borrow().as_ref().map(|n| n.handle)) else { return GONE }; let mut at = POINT::default(); let _ = GetCursorPos(&mut at); let was = GetForegroundWindow(); let _ = SetForegroundWindow(h);
        // Whoever was in front is so again, unless something else has come there meanwhile.
        let back = || if GetForegroundWindow() == h && !was.is_invalid() { let _ = SetForegroundWindow(was); };
        let k = TrackPopupMenuEx(m, (TPM_RETURNCMD | TPM_RIGHTBUTTON).0, at.x, at.y, h, None).0; let _ = PostMessageW(Some(h), WM_NULL, WPARAM(0), LPARAM(0)); if k <= 0 { back(); return 0; }
        let r = go(Some(k as u32), "", (GetKeyState(0x10) < 0) as u32 | ((GetKeyState(0x11) < 0) as u32) << 1); /* What it copied stays on the clipboard after this helper has gone. */ let _ = windows::Win32::System::Ole::OleFlushClipboard(); back(); r
    } }

    // ---- the small pictures ----

    unsafe fn pic(c: &IContextMenu, i: &MENUITEMINFOW) -> Option<Pic> { unsafe { let n = i.hbmpItem.0 as isize; if n == 0 { return None; } if n == -1 { return drawn(c, i); } if (1..=11).contains(&n) { return None; } points(i.hbmpItem) } }
    unsafe fn points(b: HBITMAP) -> Option<Pic> { unsafe {
        let mut s = BITMAP::default(); if GetObjectW(b.into(), size_of::<BITMAP>() as i32, Some(&mut s as *mut _ as _)) == 0 { return None; } let (w, h) = (s.bmWidth, s.bmHeight.abs()); if !(1..=256).contains(&w) || !(1..=256).contains(&h) { return None; }
        let mut px = vec![0u32; (w * h) as usize]; let mut f = head(w, h); let dc = CreateCompatibleDC(None); let n = GetDIBits(dc, b, 0, h as u32, Some(px.as_mut_ptr() as _), &mut f, DIB_RGB_COLORS); let _ = DeleteDC(dc); if n == 0 { return None; }
        // An old one knows nothing of transparency: then all of it covers.
        if s.bmBitsPixel < 32 || px.iter().all(|p| p >> 24 == 0) { for p in &mut px { *p |= 0xff00_0000; } } Some(Pic { w, h, px })
    } }
    fn head(w: i32, h: i32) -> BITMAPINFO { BITMAPINFO { bmiHeader: BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: w, biHeight: -h, biPlanes: 1, biBitCount: 32, ..Default::default() }, ..Default::default() } }
    /// The program draws it when asked. On black and on white: from the difference follows what it covers.
    unsafe fn drawn(c: &IContextMenu, i: &MENUITEMINFOW) -> Option<Pic> { unsafe {
        let mut m = MEASUREITEMSTRUCT { CtlType: ODT_MENU, itemID: i.wID, itemData: i.dwItemData, ..Default::default() }; tell(c, WM_MEASUREITEM, WPARAM(0), LPARAM(&mut m as *mut _ as isize))?; let (w, h) = (m.itemWidth as i32, m.itemHeight as i32); if !(1..=64).contains(&w) || !(1..=64).contains(&h) { return None; }
        let one = |back: u32| -> Option<Vec<u32>> { let mut p = std::ptr::null_mut(); let dc = CreateCompatibleDC(None); let b = CreateDIBSection(Some(dc), &head(w, h), DIB_RGB_COLORS, &mut p, None, 0).ok()?; let old = SelectObject(dc, b.into()); let s = std::slice::from_raw_parts_mut(p as *mut u32, (w * h) as usize); s.fill(back);
            let mut d = DRAWITEMSTRUCT { CtlType: ODT_MENU, itemID: i.wID, itemData: i.dwItemData, hDC: dc, rcItem: RECT { left: 0, top: 0, right: w, bottom: h }, ..Default::default() }; let r = tell(c, WM_DRAWITEM, WPARAM(0), LPARAM(&mut d as *mut _ as isize)); let _ = GdiFlush(); let v = s.iter().map(|p| p & 0xffffff).collect(); SelectObject(dc, old); let _ = DeleteObject(b.into()); let _ = DeleteDC(dc); r.map(|_| v) };
        let (k, l) = (one(0)?, one(0xffffff)?); let px: Vec<u32> = k.iter().zip(&l).map(|(k, l)| { let a = 255 - ((l >> 8 & 255) as i32 - (k >> 8 & 255) as i32).clamp(0, 255) as u32; a << 24 | k }).collect(); px.iter().any(|p| p >> 24 != 0).then_some(Pic { w, h, px })
    } }
}
/// Without the mark for the key under the letter, and without the keys behind it.
pub fn plain(s: &str) -> String { let s = s.split('\t').next().unwrap_or(""); let mut o = String::new(); let mut c = s.chars().peekable(); while let Some(x) = c.next() { if x == '&' { if c.peek() == Some(&'&') { o.push('&'); c.next(); } continue; } o.push(x); }
    // East Asian Windows writes the key behind the words: "Open(O)".
    if s.contains("(&") { if let Some(i) = o.rfind('(').filter(|i| o[*i..].chars().count() == 3 && o.ends_with(')')) { o.truncate(i); } } o.trim().into() }
/// The picture a program carries, for the lines of our own apps.
pub fn face(exe: &str, n: i32, size: i32) -> Option<Pic> { unsafe {
    use windows_sys::Win32::{Graphics::Gdi::*, UI::{Shell::SHDefExtractIconW, WindowsAndMessaging::*}}; let mut h = std::ptr::null_mut(); if SHDefExtractIconW(wide(exe).as_ptr(), n, 0, &mut h, std::ptr::null_mut(), size as u32) != 0 || h.is_null() { return None; } let p = of_icon(h, size); DestroyIcon(h); return p;
    unsafe fn of_icon(h: HICON, size: i32) -> Option<Pic> { unsafe {
        let mut f: BITMAPINFO = std::mem::zeroed(); f.bmiHeader = BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: size, biHeight: -size, biPlanes: 1, biBitCount: 32, ..std::mem::zeroed() }; let mut p = std::ptr::null_mut(); let dc = CreateCompatibleDC(std::ptr::null_mut()); let b = CreateDIBSection(dc, &f, DIB_RGB_COLORS, &mut p, std::ptr::null_mut(), 0); if b.is_null() { DeleteDC(dc); return None; } let old = SelectObject(dc, b as _);
        let s = std::slice::from_raw_parts_mut(p as *mut u32, (size * size) as usize); let mut one = |back: u32| { s.fill(back); DrawIconEx(dc, 0, 0, h, size, size, 0, std::ptr::null_mut(), DI_NORMAL); GdiFlush(); s.iter().map(|p| p & 0xffffff).collect::<Vec<_>>() }; let (k, l) = (one(0), one(0xffffff));
        SelectObject(dc, old); DeleteObject(b as _); DeleteDC(dc); Some(Pic { w: size, h: size, px: k.iter().zip(&l).map(|(k, l)| (255 - ((l >> 8 & 255) as i32 - (k >> 8 & 255) as i32).clamp(0, 255) as u32) << 24 | k).collect() })
    } }
} }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn what_is_sent_arrives() {
        let v = vec![Entry { id: 7, verb: "openas".into(), words: "Öffnen mit 街道".into(), more: Some(3), pic: Some(Arc::new(Pic { w: 2, h: 1, px: vec![0xff010203, 0] })), ..Default::default() }, Entry { line: true, ..Default::default() }, Entry { id: 9, words: "x".into(), off: true, on: true, ..Default::default() }];
        let mut o = Out::default().n(0).n(5).n(FIRST).n(3); for e in &v { o = pack(o, e); } let mut b = vec![]; assert!(o.send(&mut b)); let f = frame(&mut &b[..]).unwrap(); let Some(Said::Menu { ticket: 5, of: None, v: got }) = heard(&f) else { panic!() }; assert_eq!(got, v);
        // Anything cut off or made up is nothing at all.
        for n in 0..f.len() { assert!(heard(&f[..n]).is_none(), "{n}"); } assert!(heard(&[0xff; 40]).is_none()); assert!(frame(&mut &[0xffu8; 8][..]).is_none());
    }
    #[test]
    fn words_without_their_marks() { for (a, b) in [("&Open", "Open"), ("Ba&sh here", "Bash here"), ("A && B", "A & B"), ("Copy\tCtrl+C", "Copy"), ("開く(&O)", "開く"), ("Zip (new)", "Zip (new)"), ("", "")] { assert_eq!(plain(a), b); } }
}

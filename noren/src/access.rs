//! Screen readers, from Kaidō (`街道/src/access.rs`). One thing is different: what is said aloud goes out from a thread of its own, so that no other program
//! can hold up the menu by listening slowly.
//!
//! Windows asks a window to describe itself (UI Automation); this answers from a
//! picture of the window in words, made only when someone asks. Until then nothing here runs, and
//! Windows' library for it is not even loaded.
//!
//! Questions arrive on threads of Windows' own, so they read a shared copy. Whatever they want done
//! goes to the window as a message, and does exactly what a click would.
#![allow(non_upper_case_globals)] // Windows' own names, in patterns
use crate::gfx::R;
use std::{
    collections::HashMap,
    ffi::c_void,
    hash::{Hash, Hasher},
    ptr::null_mut,
    sync::{atomic::{AtomicIsize, Ordering::SeqCst}, Arc, Mutex, OnceLock},
};
use windows_core::IUnknownImpl;
use windows::{
    core::{implement, Error, IUnknown, Interface, Result, BOOL, BSTR, HRESULT, PCWSTR},
    Win32::{
        Foundation::E_FAIL,
        System::{Com::SAFEARRAY, Ole::{SafeArrayCreateVector, SafeArrayPutElement}, Variant::{VARIANT, VT_I4, VT_UNKNOWN}},
        UI::Accessibility::*,
    },
};
use windows_sys::Win32::{
    Foundation::{HWND, LPARAM, LRESULT, POINT, WPARAM},
    Graphics::Gdi::{ClientToScreen, ScreenToClient},
    System::LibraryLoader::{GetProcAddress, LoadLibraryExW, LOAD_LIBRARY_SEARCH_SYSTEM32},
    UI::WindowsAndMessaging::{GetForegroundWindow, PostMessageW, SendMessageTimeoutW, SMTO_ABORTIFHUNG, WM_APP},
};

/// What to do is in wparam, and to what in lparam.
pub const WM_ACCESS: u32 = WM_APP + 20;
/// Describe yourself.
pub const LOOK: usize = 0;
/// A click.
pub const PRESS: usize = 1;
/// A row's other half: fold it, or turn its switch.
pub const MORE: usize = 2;
/// Put the keyboard there.
pub const FOCUS: usize = 3;
/// Scroll it into sight.
pub const SHOW: usize = 4;
/// Take the text from `text()`.
pub const WRITE: usize = 5;
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Role { Window, Dialog, Button, Switch, Edit, List, Row, Menu, Item, Tabs, Tab, Text, Heading, Bar, Panel, Head, Column, /** Choices of which one holds. */ Group, Choice }

#[derive(Clone, Debug)]
pub struct Node {
    pub id: u64,
    pub role: Role,
    pub name: String,
    pub help: String,
    pub value: Option<String>,
    /// In the window. Nothing means: scrolled out of sight.
    pub r: R,
    pub on: Option<bool>,
    pub chosen: Option<bool>,
    pub open: Option<bool>,
    pub dead: bool,
    pub press: bool,
    pub key: &'static str,
    /// A field for a password: no reader says what is typed.
    pub secret: bool,
    /// Which one of how many, and how deep.
    pub place: (i32, i32, i32),
    /** The number of the group it is a choice of. */ pub of: Option<u64>,
   
    pub up: usize,
    pub kids: Vec<usize>,
}
impl Node {
    pub fn new(id: u64, role: Role, name: impl Into<String>, r: R) -> Node {
        Node { id, role, name: name.into(), help: String::new(), value: None, r, on: None, chosen: None, open: None, dead: false, press: false, key: "", secret: false, place: (0, 0, 0), of: None, up: 0, kids: vec![] }
    }
}
pub fn id(of: impl Hash) -> u64 { let mut h = std::collections::hash_map::DefaultHasher::new(); of.hash(&mut h); h.finish().max(2) }

/// The window in words. The first node is the window itself.
#[derive(Debug)]
pub struct Tree { pub nodes: Vec<Node>, pub focus: usize, /** Said aloud when it changes, unless `quiet`. */ pub news: String, pub quiet: bool, /** Bars above the page: said once, when one comes. */ pub bars: Vec<(u64, String)>, by: HashMap<u64, usize> }
impl Tree {
    pub fn new(name: &str, r: R) -> Tree { Tree { nodes: vec![Node::new(1, Role::Window, name, r)], focus: 0, news: String::new(), quiet: false, bars: vec![], by: HashMap::from([(1, 0)]) } }
    pub fn add(&mut self, up: usize, mut n: Node) -> usize {
        let i = self.nodes.len();
        // Two alike, such as lines of text: each still needs a number of its own.
        while self.by.contains_key(&n.id) { n.id = id((n.id, 7)); }
        self.by.insert(n.id, i);
        n.up = up;
        self.nodes.push(n);
        self.nodes[up].kids.push(i);
        i
    }
    /// The place of a node by its number.
    pub fn at(&self, id: u64) -> Option<usize> { self.by.get(&id).copied() }
    pub fn text(&mut self, up: usize, role: Role, s: impl Into<String>, r: R) {
        let s = s.into();
        if s.is_empty() { return; }
        let n = Node::new(id((self.nodes[up].id, self.nodes[up].kids.len())), role, s, r);
        self.add(up, n);
    }
}

/// What each window last said of itself, and whether it was drawn since. The menu has one window, the taskbar several.
#[derive(Default)]
struct Book { tree: Option<Arc<Tree>>, fresh: bool }
static BOOKS: Mutex<Option<HashMap<isize, Book>>> = Mutex::new(None);
fn book<T>(h: isize, f: impl FnOnce(&mut Book) -> T) -> T { f(BOOKS.lock().unwrap_or_else(|e| e.into_inner()).get_or_insert_default().entry(h).or_default()) }
static TEXT: Mutex<String> = Mutex::new(String::new());
/// The first window somebody asked about. The menu has no other.
static WINDOW: AtomicIsize = AtomicIsize::new(0);

pub fn text() -> String { std::mem::take(&mut *TEXT.lock().unwrap_or_else(|e| e.into_inner())) }
fn put(h: isize, t: Tree) -> (Option<Arc<Tree>>, Arc<Tree>) { let t = Arc::new(t); book(h, |b| { b.fresh = true; (b.tree.replace(t.clone()), t) }) }
fn send(h: isize, what: usize, id: u64) -> bool { let mut out = 0; unsafe { SendMessageTimeoutW(h as HWND, WM_ACCESS, what, id as LPARAM, SMTO_ABORTIFHUNG, 500, &mut out) != 0 } }
/// The newest description. The window makes a new one only if it has been drawn since the last.
fn tree(h: isize) -> Arc<Tree> {
    let old = book(h, |b| std::mem::replace(&mut b.fresh, true) && b.tree.is_some());
    if !old && !send(h, LOOK, 0) { book(h, |b| b.fresh = false); }
    book(h, |b| b.tree.clone()).unwrap_or_else(|| Arc::new(Tree::new("", R::default())))
}

// ---- the window's side ----

/// Windows' library, by hand: linking it would load it every time the setup opens.
struct Lib {
    give: unsafe extern "system" fn(HWND, WPARAM, LPARAM, *mut c_void) -> LRESULT,
    host: unsafe extern "system" fn(HWND, *mut *mut c_void) -> i32,
    listening: unsafe extern "system" fn() -> i32,
    event: unsafe extern "system" fn(*mut c_void, i32) -> i32,
    changed: unsafe extern "system" fn(*mut c_void, i32, *const VARIANT, *const VARIANT) -> i32,
    layout: unsafe extern "system" fn(*mut c_void, i32, *mut i32, i32) -> i32,
    /** Windows' own sign for "not known here". */ unknown: unsafe extern "system" fn(*mut *mut c_void) -> i32,
    notify: unsafe extern "system" fn(*mut c_void, i32, i32, *const c_void, *const c_void) -> i32,
}
static LIB: OnceLock<Option<Lib>> = OnceLock::new();
fn lib() -> Option<&'static Lib> {
    LIB.get_or_init(|| unsafe {
        let m = LoadLibraryExW(windows_sys::w!("UIAutomationCore.dll"), null_mut(), LOAD_LIBRARY_SEARCH_SYSTEM32);
        if m.is_null() { return None; }
        macro_rules! get { ($n:literal) => { std::mem::transmute(GetProcAddress(m, $n.as_ptr() as *const u8)?) } }
        Some(Lib { give: get!(c"UiaReturnRawElementProvider"), host: get!(c"UiaHostProviderFromHwnd"), listening: get!(c"UiaClientsAreListening"), event: get!(c"UiaRaiseAutomationEvent"), changed: get!(c"UiaRaiseAutomationPropertyChangedEvent"), layout: get!(c"UiaRaiseStructureChangedEvent"), unknown: get!(c"UiaGetReservedNotSupportedValue"), notify: get!(c"UiaRaiseNotificationEvent") })
    }).as_ref()
}

/// Answers WM_GETOBJECT, if it is for this.
pub unsafe fn ask(h: HWND, wp: WPARAM, lp: LPARAM) -> Option<LRESULT> {
    if lp as i32 != UiaRootObjectId { return None; }
    let l = lib()?;
    // Without it Windows gives a screen reader nothing.
    windows_sys::Win32::System::Com::CoInitializeEx(std::ptr::null(), 2);
    let _ = WINDOW.compare_exchange(0, h as isize, SeqCst, SeqCst); book(h as isize, |_| {});
    let e: IRawElementProviderSimple = El(1, h as isize).into();
    Some((l.give)(h, wp, lp, e.as_raw()))
}
/// The window is going away.
pub unsafe fn close(h: HWND) {
    if WINDOW.load(SeqCst) == 0 || BOOKS.lock().unwrap_or_else(|e| e.into_inner()).as_mut().and_then(|b| b.remove(&(h as isize))).is_none() { return; }
    let _ = WINDOW.compare_exchange(h as isize, 0, SeqCst, SeqCst); if let Some(l) = lib() { (l.give)(h, 0, 0, null_mut()); }
}
/// A new description, because a thread asked for one.
pub fn looked(h: HWND, t: Option<Tree>) { match t { Some(t) => { put(h as isize, t); } None => book(h as isize, |b| b.fresh = false) } }
/// Whether a screen reader is there.
pub fn listening() -> bool { WINDOW.load(SeqCst) != 0 && lib().is_some_and(|l| unsafe { (l.listening)() != 0 }) }
/// What the speaking thread has to look at: the window was drawn anew, or it came to the front.
enum Say { Drawn(isize, Arc<Tree>, Arc<Tree>), Front(isize) }
fn speaker(s: Say) {
    static TO: OnceLock<std::sync::mpsc::Sender<Say>> = OnceLock::new();
    let _ = TO.get_or_init(|| { let (tx, rx) = std::sync::mpsc::channel(); std::thread::spawn(move || unsafe { windows_sys::Win32::System::Com::CoInitializeEx(std::ptr::null(), 0); while let Ok(s) = rx.recv() { match s { Say::Drawn(h, a, b) => compare(h, &a, &b), Say::Front(h) => at_front(h) } } }); tx }).send(s);
}
/// Windows' library is read from the drive beforehand, so that the first question finds it there.
pub fn prepare() { lib(); }
/// After each drawing. If a screen reader is listening, tells it what is different.
/// `t` is only called then, and must not hold on to anything the window needs to answer questions.
pub fn drawn(t: impl FnOnce() -> Option<Tree>) { drawn_in(WINDOW.load(SeqCst) as HWND, t); }
/// The same for one window of several. One that nobody asked about costs nothing.
pub fn drawn_in(h: HWND, t: impl FnOnce() -> Option<Tree>) {
    if WINDOW.load(SeqCst) == 0 { return; } let h = h as isize;
    match BOOKS.lock().unwrap_or_else(|e| e.into_inner()).as_mut().and_then(|b| b.get_mut(&h)) { Some(b) => b.fresh = false, None => return }
    // Nobody listens any more: nothing of the page stays here either.
    if !listening() { book(h, |b| b.tree = None); return; }
    let Some(t) = t() else { return };
    let (old, new) = put(h, t);
    if let Some(old) = old { speaker(Say::Drawn(h, old, new)); }
}
unsafe fn compare(h: isize, old: &Tree, new: &Tree) {
    let Some(l) = lib() else { return };
    let raise = |id: u64, f: &dyn Fn(*mut c_void)| { let e: IRawElementProviderSimple = El(id, h).into(); f(e.as_raw()); };
    let (a, b) = (&old.nodes[old.focus], &new.nodes[new.focus]);
    // The page, or what lies over it, is another.
    let shape = |t: &Tree| t.nodes[0].kids.iter().map(|k| t.nodes[*k].id).collect::<Vec<_>>();
    if shape(&old) != shape(&new) { raise(1, &|e| { (l.layout)(e, StructureChangeType_ChildrenInvalidated.0, null_mut(), 0); }); }
    if a.id != b.id {
        if GetForegroundWindow() as isize == h { raise(b.id, &|e| { (l.event)(e, UIA_AutomationFocusChangedEventId.0); }); }
        if b.chosen == Some(true) { raise(b.id, &|e| { (l.event)(e, UIA_SelectionItem_ElementSelectedEventId.0); }); }
    } else {
        let state = |on: Option<bool>| VARIANT::from(on.map_or(0, |o| o as i32));
        // The same field asks for something else now, such as the password once more.
        if b.role == Role::Edit && a.name != b.name { raise(b.id, &|e| { (l.changed)(e, UIA_NamePropertyId.0, &VARIANT::from(a.name.as_str()), &VARIANT::from(b.name.as_str())); }); }
        if a.on != b.on { raise(b.id, &|e| { (l.changed)(e, UIA_ToggleToggleStatePropertyId.0, &state(a.on), &state(b.on)); }); }
        if a.open != b.open { raise(b.id, &|e| { (l.changed)(e, UIA_ExpandCollapseExpandCollapseStatePropertyId.0, &state(a.open), &state(b.open)); }); }
    }
    let mut say: Vec<(&str, NotificationProcessing)> = new.bars.iter().filter(|b| !old.bars.iter().any(|o| o.0 == b.0)).map(|b| (b.1.as_str(), NotificationProcessing_All)).collect();
    if old.news != new.news && !new.news.is_empty() && !new.quiet { say.push((new.news.as_str(), NotificationProcessing_MostRecent)); }
    for (say, how) in say {
        let (say, what) = (BSTR::from(say), BSTR::from("noren"));
        raise(1, &|e| { (l.notify)(e, NotificationKind_Other.0, how.0, *(&say as *const BSTR as *const *const c_void), *(&what as *const BSTR as *const *const c_void)); });
    }
}
/// The window came to the front: say where the keyboard is.
pub fn front() { if listening() { speaker(Say::Front(WINDOW.load(SeqCst))); } }
unsafe fn at_front(h: isize) {
    let Some(l) = lib() else { return };
    let t = tree(h);
    let e: IRawElementProviderSimple = El(t.nodes[t.focus].id, h).into();
    (l.event)(e.as_raw(), UIA_AutomationFocusChangedEventId.0);
}

// ---- the answers ----

#[implement(IRawElementProviderSimple, IRawElementProviderFragment, IRawElementProviderFragmentRoot, IInvokeProvider, IToggleProvider, IValueProvider, ISelectionProvider, ISelectionItemProvider, IExpandCollapseProvider, IScrollItemProvider)]
struct El(u64, /** Whose window. */ isize);

fn gone() -> Error { Error::from_hresult(HRESULT(UIA_E_ELEMENTNOTAVAILABLE as i32)) }
fn none<T>() -> Result<T> { Err(Error::empty()) }
fn array(n: &[i32]) -> Result<*mut SAFEARRAY> {
    unsafe {
        let a = SafeArrayCreateVector(VT_I4, 0, n.len() as u32);
        if a.is_null() { return Err(E_FAIL.into()); }
        for (i, v) in n.iter().enumerate() { SafeArrayPutElement(a, &(i as i32), v as *const i32 as *const c_void)?; }
        Ok(a)
    }
}
impl El {
    fn find(&self) -> Result<(Arc<Tree>, usize)> { let t = tree(self.1); let i = *t.by.get(&self.0).ok_or_else(gone)?; Ok((t, i)) }
    fn with<T>(&self, f: impl FnOnce(&Node) -> T) -> Result<T> { let (t, i) = self.find()?; Ok(f(&t.nodes[i])) }
    fn tell(&self, what: usize) -> Result<()> {
        if self.with(|n| n.dead)? { return Err(Error::from_hresult(HRESULT(UIA_E_ELEMENTNOTENABLED as i32))); }
        send(self.1, what, self.0);
        Ok(())
    }
}
impl IRawElementProviderSimple_Impl for El_Impl {
    fn ProviderOptions(&self) -> Result<ProviderOptions> { Ok(ProviderOptions_ServerSideProvider) }
    fn GetPatternProvider(&self, p: UIA_PATTERN_ID) -> Result<IUnknown> {
        let has = self.with(|n| match p {
            UIA_InvokePatternId => n.press && n.on.is_none() && n.chosen.is_none(),
            UIA_TogglePatternId => n.on.is_some(),
            UIA_ValuePatternId => n.value.is_some(),
            UIA_SelectionPatternId => matches!(n.role, Role::List | Role::Tabs | Role::Group),
            UIA_SelectionItemPatternId => n.chosen.is_some(),
            UIA_ExpandCollapsePatternId => n.open.is_some(),
            UIA_ScrollItemPatternId => n.role == Role::Row,
            _ => false,
        })?;
        if has { Ok(self.to_interface()) } else { none() }
    }
    fn GetPropertyValue(&self, p: UIA_PROPERTY_ID) -> Result<VARIANT> {
        let (t, i) = self.find()?;
        let n = &t.nodes[i];
        Ok(match p {
            UIA_ControlTypePropertyId => match n.role {
                Role::Window | Role::Panel => if i == 0 { UIA_WindowControlTypeId } else { UIA_GroupControlTypeId }, Role::Dialog => UIA_WindowControlTypeId, Role::Button => UIA_ButtonControlTypeId, Role::Switch => UIA_CheckBoxControlTypeId, Role::Edit => UIA_EditControlTypeId,
                Role::List => UIA_ListControlTypeId, Role::Row => UIA_ListItemControlTypeId, Role::Menu => UIA_MenuControlTypeId, Role::Item => UIA_MenuItemControlTypeId, Role::Tabs => UIA_TabControlTypeId, Role::Tab => UIA_TabItemControlTypeId,
                Role::Text | Role::Heading => UIA_TextControlTypeId, Role::Bar => UIA_ToolBarControlTypeId, Role::Head => UIA_HeaderControlTypeId, Role::Column => UIA_HeaderItemControlTypeId,
                Role::Group => UIA_GroupControlTypeId, Role::Choice => UIA_RadioButtonControlTypeId,
            }.0.into(),
            UIA_NamePropertyId => n.name.as_str().into(),
            UIA_HelpTextPropertyId if !n.help.is_empty() => n.help.as_str().into(),
            UIA_AcceleratorKeyPropertyId if !n.key.is_empty() => n.key.into(),
            UIA_AutomationIdPropertyId => format!("{:x}", n.id).as_str().into(),
            UIA_IsEnabledPropertyId => (!n.dead).into(),
            UIA_IsKeyboardFocusablePropertyId => (n.press || n.chosen.is_some() || n.on.is_some() || n.value.is_some() || i == t.focus).into(),
            UIA_HasKeyboardFocusPropertyId => (i == t.focus && unsafe { GetForegroundWindow() } as isize == self.1).into(),
            UIA_IsOffscreenPropertyId => (n.r.w <= 0 || n.r.h <= 0).into(),
            UIA_IsControlElementPropertyId | UIA_IsContentElementPropertyId => true.into(),
            UIA_IsPasswordPropertyId => n.secret.into(),
            // Without it a screen reader takes it for another program's, and says each typed letter twice.
            UIA_ProcessIdPropertyId => (std::process::id() as i32).into(),
            UIA_IsDialogPropertyId => (n.role == Role::Dialog).into(),
            UIA_HeadingLevelPropertyId if n.role == Role::Heading => HeadingLevel2.0.into(),
            UIA_PositionInSetPropertyId if n.place.0 > 0 => n.place.0.into(),
            UIA_SizeOfSetPropertyId if n.place.1 > 0 => n.place.1.into(),
            UIA_LevelPropertyId if n.place.2 > 0 => n.place.2.into(),
            _ => VARIANT::default(),
        })
    }
    fn HostRawElementProvider(&self) -> Result<IRawElementProviderSimple> {
        let (1, Some(l)) = (self.0, lib()) else { return none() };
        unsafe {
            let mut p = null_mut();
            let e = (l.host)(self.1 as HWND, &mut p);
            if e < 0 || p.is_null() { return Err(E_FAIL.into()); }
            Ok(IRawElementProviderSimple::from_raw(p))
        }
    }
}
impl IRawElementProviderFragment_Impl for El_Impl {
    fn Navigate(&self, d: NavigateDirection) -> Result<IRawElementProviderFragment> {
        let (t, i) = self.find()?;
        let (n, up) = (&t.nodes[i], &t.nodes[t.nodes[i].up]);
        let beside = |by: isize| { if i == 0 { return None; } let at = up.kids.iter().position(|k| *k == i)?; up.kids.get(at.checked_add_signed(by)?).copied() };
        let to = match d {
            NavigateDirection_Parent if i > 0 => Some(n.up),
            NavigateDirection_FirstChild => n.kids.first().copied(),
            NavigateDirection_LastChild => n.kids.last().copied(),
            NavigateDirection_NextSibling => beside(1),
            NavigateDirection_PreviousSibling => beside(-1),
            _ => None,
        };
        to.map_or_else(none, |k| Ok(El(t.nodes[k].id, self.1).into()))
    }
    fn GetRuntimeId(&self) -> Result<*mut SAFEARRAY> { if self.0 == 1 { return none(); } array(&[UiaAppendRuntimeId as i32, (self.0 >> 32) as i32, self.0 as i32]) }
    fn BoundingRectangle(&self) -> Result<UiaRect> {
        let r = self.with(|n| n.r)?;
        if r.w <= 0 || r.h <= 0 || self.0 == 1 { return Ok(UiaRect::default()); }
        let mut p = POINT { x: r.x, y: r.y };
        unsafe { ClientToScreen(self.1 as HWND, &mut p); }
        Ok(UiaRect { left: p.x as f64, top: p.y as f64, width: r.w as f64, height: r.h as f64 })
    }
    fn GetEmbeddedFragmentRoots(&self) -> Result<*mut SAFEARRAY> { none() }
    fn SetFocus(&self) -> Result<()> { self.tell(FOCUS) }
    fn FragmentRoot(&self) -> Result<IRawElementProviderFragmentRoot> { Ok(El(1, self.1).into()) }
}
impl IRawElementProviderFragmentRoot_Impl for El_Impl {
    fn ElementProviderFromPoint(&self, x: f64, y: f64) -> Result<IRawElementProviderFragment> {
        let t = tree(self.1);
        let mut p = POINT { x: x as i32, y: y as i32 };
        unsafe { ScreenToClient(self.1 as HWND, &mut p); }
        // Children come after their parents, so the last is the innermost. Lines in the side panel all claim its whole area.
        let at = t.nodes.iter().rposition(|n| n.r.has(p.x, p.y) && !matches!(n.role, Role::Text | Role::Heading | Role::Group)).unwrap_or(0);
        Ok(El(t.nodes[at].id, self.1).into())
    }
    fn GetFocus(&self) -> Result<IRawElementProviderFragment> { let t = tree(self.1); if t.focus == 0 { none() } else { Ok(El(t.nodes[t.focus].id, self.1).into()) } }
}
impl IInvokeProvider_Impl for El_Impl {
    // Posted, not sent: what it starts may take a while, such as Windows asking for an administrator.
    fn Invoke(&self) -> Result<()> { if self.with(|n| n.dead)? { return Err(Error::from_hresult(HRESULT(UIA_E_ELEMENTNOTENABLED as i32))); } unsafe { PostMessageW(self.1 as HWND, WM_ACCESS, PRESS, self.0 as LPARAM); } Ok(()) }
}
impl IToggleProvider_Impl for El_Impl {
    fn Toggle(&self) -> Result<()> { let row = self.with(|n| n.role == Role::Row)?; self.tell(if row { MORE } else { PRESS }) }
    fn ToggleState(&self) -> Result<ToggleState> { self.with(|n| if n.on == Some(true) { ToggleState_On } else { ToggleState_Off }) }
}
impl IValueProvider_Impl for El_Impl {
    fn SetValue(&self, v: &PCWSTR) -> Result<()> { *TEXT.lock().unwrap_or_else(|e| e.into_inner()) = if v.is_null() { String::new() } else { String::from_utf16_lossy(unsafe { v.as_wide() }) }; self.tell(WRITE) }
    fn Value(&self) -> Result<BSTR> { self.with(|n| BSTR::from(n.value.as_deref().unwrap_or(""))) }
    fn IsReadOnly(&self) -> Result<BOOL> { Ok(false.into()) }
}
impl ISelectionProvider_Impl for El_Impl {
    fn GetSelection(&self) -> Result<*mut SAFEARRAY> {
        let (t, i) = self.find()?;
        let on: Vec<u64> = t.nodes[i].kids.iter().map(|k| &t.nodes[*k]).filter(|n| n.chosen == Some(true)).map(|n| n.id).collect();
        unsafe {
            let a = SafeArrayCreateVector(VT_UNKNOWN, 0, on.len() as u32);
            if a.is_null() { return Err(E_FAIL.into()); }
            for (i, id) in on.into_iter().enumerate() { let e: IRawElementProviderSimple = El(id, self.1).into(); SafeArrayPutElement(a, &(i as i32), e.as_raw())?; }
            Ok(a)
        }
    }
    fn CanSelectMultiple(&self) -> Result<BOOL> { Ok(false.into()) }
    fn IsSelectionRequired(&self) -> Result<BOOL> { Ok(false.into()) }
}
impl ISelectionItemProvider_Impl for El_Impl {
    fn Select(&self) -> Result<()> { self.tell(PRESS) }
    fn AddToSelection(&self) -> Result<()> { self.tell(PRESS) }
    fn RemoveFromSelection(&self) -> Result<()> { Err(Error::from_hresult(HRESULT(UIA_E_INVALIDOPERATION as i32))) }
    fn IsSelected(&self) -> Result<BOOL> { self.with(|n| (n.chosen == Some(true)).into()) }
    fn SelectionContainer(&self) -> Result<IRawElementProviderSimple> { let (t, i) = self.find()?; Ok(El(t.nodes[t.nodes[i].up].id, self.1).into()) }
}
impl IExpandCollapseProvider_Impl for El_Impl {
    fn Expand(&self) -> Result<()> { if self.with(|n| n.open)? == Some(false) { self.tell(MORE)?; } Ok(()) }
    fn Collapse(&self) -> Result<()> { if self.with(|n| n.open)? == Some(true) { self.tell(MORE)?; } Ok(()) }
    fn ExpandCollapseState(&self) -> Result<ExpandCollapseState> { self.with(|n| if n.open == Some(true) { ExpandCollapseState_Expanded } else { ExpandCollapseState_Collapsed }) }
}
impl IScrollItemProvider_Impl for El_Impl { fn ScrollIntoView(&self) -> Result<()> { self.tell(SHOW) } }

/// Everything says which program it belongs to: else a screen reader says each typed letter twice.
#[cfg(test)]
#[test]
fn it_says_whose_window_it_is() {
    let e: IRawElementProviderSimple = El(1, 0).into();
    assert_eq!(i32::try_from(&unsafe { e.GetPropertyValue(UIA_ProcessIdPropertyId) }.unwrap()).unwrap(), std::process::id() as i32);
}

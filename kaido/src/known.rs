//! Lets Windows find Kaidō's window. For "Show in folder", in a browser for example, Windows looks through its list of open folder
//! windows (kept by Explorer), and asks the one with the right folder to choose the file. Without an entry there the browser would
//! wait up to 20 seconds, and nothing would be chosen.
//!
//! All of it happens on a thread of its own: the list belongs to Explorer, and Kaidō's window never waits for that.
use std::{ffi::c_void, sync::{atomic::{AtomicU32, Ordering::*}, Mutex}, time::Instant};
use windows::{core::*, Win32::{Foundation::*, System::{Com::*, Ole::*, Variant::*}, UI::{Controls::*, Shell::{Common::ITEMIDLIST, *}, WindowsAndMessaging::*}}};

static HERE: Mutex<String> = Mutex::new(String::new()); static THREAD: AtomicU32 = AtomicU32::new(0);
/// Files Windows wants chosen, until the window fetches them.
/// True: from here on the choice begins anew.
static CHOSEN: Mutex<Vec<(String, bool)>> = Mutex::new(Vec::new());
/// The folder another program just opened. It may wait for a window that shows it.
static EXPECTED: Mutex<Option<(String, Instant)>> = Mutex::new(None);
const MOVED: u32 = WM_APP + 7;

/// The window shows this folder now. `news` is the message it gets when something is to be chosen.
pub fn at(window: isize, news: u32, dir: &str) {
    *HERE.lock().unwrap() = dir.into();
    let t = THREAD.load(Acquire); if t != 0 { unsafe { let _ = PostThreadMessageW(t, MOVED, WPARAM(0), LPARAM(0)); } return; }
    let (tell, told) = std::sync::mpsc::channel(); std::thread::spawn(move || unsafe { serve(window, news, tell) }); if let Ok(t) = told.recv() { THREAD.store(t, Release); }
}
/// Out of the list again.
pub fn end() { let t = THREAD.swap(0, AcqRel); if t != 0 { unsafe { let _ = PostThreadMessageW(t, WM_QUIT, WPARAM(0), LPARAM(0)); } } }
/// Windows only tells those who wait when a window is new in its list, not when one of them goes to another folder. So for this folder Kaidō
/// signs in anew. Without that, whoever asked would wait for ten seconds and more, and the file would never be named.
pub fn expect(dir: &str) { *EXPECTED.lock().unwrap() = Some((dir.trim_end_matches('\\').to_lowercase(), Instant::now())); }
pub fn chosen() -> Vec<(String, bool)> { std::mem::take(&mut CHOSEN.lock().unwrap()) }

struct Entry { list: IShellWindows, id: i32, /** The way browsers write a folder. */ other: bool }
unsafe fn serve(window: isize, news: u32, tell: std::sync::mpsc::Sender<u32>) { unsafe {
    let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED); let mut m = MSG::default(); let _ = PeekMessageW(&mut m, None, WM_USER, WM_USER, PM_NOREMOVE); // now it has a queue
    let _ = tell.send(windows::Win32::System::Threading::GetCurrentThreadId()); let mut v: Vec<Entry> = vec![]; moved(window, news, &mut v);
    while GetMessageW(&mut m, None, 0, 0).0 > 0 { if m.hwnd.is_invalid() && m.message == MOVED { moved(window, news, &mut v); } else { DispatchMessageW(&m); } }
    for e in v { let _ = e.list.Revoke(e.id); }
    CoUninitialize();
} }
unsafe fn moved(window: isize, news: u32, v: &mut Vec<Entry>) { unsafe {
    let dir = HERE.lock().unwrap().clone(); let mut x = EXPECTED.lock().unwrap(); let anew = x.as_ref().is_some_and(|x| x.0 == dir.trim_end_matches('\\').to_lowercase()); if anew || x.as_ref().is_some_and(|x| x.1.elapsed().as_secs() > 20) { *x = None; } drop(x); if anew { for e in v.drain(..) { let _ = e.list.Revoke(e.id); } }
    for e in v.iter() { if let Some(p) = place(&dir, e.other) { let _ = e.list.OnNavigate(e.id, &p); } }
    // Explorer may have been missing until now.
    for other in [false, true] { if v.iter().any(|e| e.other == other) { continue; } let Some(p) = place(&dir, other) else { continue }; let Ok(list) = CoCreateInstance::<_, IShellWindows>(&ShellWindows, None, CLSCTX_ALL) else { return };
        let me: IWebBrowser2 = Window { window, news }.into(); let Ok(d) = me.cast::<IDispatch>() else { return }; let Ok(id) = list.Register(&d, window as i32, SWC_BROWSER) else { return };
        if list.OnNavigate(id, &p).is_ok() { v.push(Entry { list, id, other }); } else { let _ = list.Revoke(id); } }
} }
/// A folder the way Windows names it in its list. Browsers ask with a \ at the end, and get another name for the same folder.
unsafe fn place(dir: &str, other: bool) -> Option<VARIANT> { unsafe {
    let mut id = std::ptr::null_mut();
    if other { let mut w = crate::safe::wide(&format!("{}\\", dir.trim_end_matches('\\'))); SHGetDesktopFolder().ok()?.ParseDisplayName(HWND::default(), None, PWSTR(w.as_mut_ptr()), None, &mut id, std::ptr::null_mut()).ok()?; }
    else { SHParseDisplayName(PCWSTR(crate::safe::wide(dir).as_ptr()), None, &mut id, 0, None).ok()?; }
    let r = InitVariantFromBuffer(id as _, ILGetSize(Some(id))).ok(); CoTaskMemFree(Some(id as _)); r
} }
/// The path of what is to be chosen. It comes seen from the folder.
unsafe fn path(item: *const ITEMIDLIST) -> Option<String> { unsafe {
    let dir = HERE.lock().unwrap().clone(); let mut base = std::ptr::null_mut(); SHParseDisplayName(PCWSTR(crate::safe::wide(&dir).as_ptr()), None, &mut base, 0, None).ok()?;
    let all = ILCombine(Some(base), Some(item)); CoTaskMemFree(Some(base as _)); if all.is_null() { return None; }
    let r = SHGetNameFromIDList(all, SIGDN_FILESYSPATH).ok().and_then(|s| { let r = s.to_string().ok(); CoTaskMemFree(Some(s.0 as _)); r }); ILFree(Some(all)); r
} }

fn no<T>() -> Result<T> { Err(E_NOTIMPL.into()) }
#[implement(IWebBrowser2, IServiceProvider)] struct Window { window: isize, news: u32 }
#[implement(IShellBrowser)] struct Frame { window: isize, news: u32 }
#[implement(IDispatch, IServiceProvider)] struct Page { window: isize, news: u32 }
#[implement(IShellView)] struct View { window: isize, news: u32 }

unsafe fn give(window: isize, news: u32, want: *const GUID, out: *mut *mut c_void) -> Result<()> { unsafe {
    if want.is_null() || out.is_null() { return Err(E_POINTER.into()); } *out = std::ptr::null_mut();
    if *want == IShellBrowser::IID { let f: IShellBrowser = Frame { window, news }.into(); return f.query(want, out).ok(); }
    let v: IShellView = View { window, news }.into(); v.query(want, out).ok()
} }
impl IServiceProvider_Impl for Window_Impl { fn QueryService(&self, _: *const GUID, r: *const GUID, o: *mut *mut c_void) -> Result<()> { unsafe { give(self.window, self.news, r, o) } } }
impl IServiceProvider_Impl for Page_Impl { fn QueryService(&self, _: *const GUID, r: *const GUID, o: *mut *mut c_void) -> Result<()> { unsafe { give(self.window, self.news, r, o) } } }
impl IOleWindow_Impl for Frame_Impl { fn GetWindow(&self) -> Result<HWND> { Ok(HWND(self.window as _)) } fn ContextSensitiveHelp(&self, _: BOOL) -> Result<()> { Ok(()) } }
impl IOleWindow_Impl for View_Impl { fn GetWindow(&self) -> Result<HWND> { Ok(HWND(self.window as _)) } fn ContextSensitiveHelp(&self, _: BOOL) -> Result<()> { Ok(()) } }
impl IShellView_Impl for View_Impl {
    fn SelectItem(&self, item: *const ITEMIDLIST, how: u32) -> Result<()> { unsafe {
        // Only what is to be chosen, and never without an end.
        if item.is_null() || how & 1 == 0 { return Ok(()); } let p = path(item).ok_or(Error::from(E_FAIL))?;
        { let mut v = CHOSEN.lock().unwrap(); if v.len() < 1000 { v.push((p, how & 4 != 0)); } } PostMessageW(Some(HWND(self.window as _)), self.news, WPARAM(0), LPARAM(0))
    } }
    fn TranslateAccelerator(&self, _: *const MSG) -> HRESULT { E_NOTIMPL } fn EnableModeless(&self, _: BOOL) -> Result<()> { Ok(()) } fn UIActivate(&self, _: u32) -> Result<()> { Ok(()) } fn Refresh(&self) -> Result<()> { Ok(()) }
    fn CreateViewWindow(&self, _: Ref<IShellView>, _: *const FOLDERSETTINGS, _: Ref<IShellBrowser>, _: *const RECT) -> Result<HWND> { no() } fn DestroyViewWindow(&self) -> Result<()> { Ok(()) } fn GetCurrentInfo(&self) -> Result<FOLDERSETTINGS> { no() }
    fn AddPropertySheetPages(&self, _: u32, _: LPFNSVADDPROPSHEETPAGE, _: LPARAM) -> Result<()> { no() } fn SaveViewState(&self) -> Result<()> { Ok(()) } fn GetItemObject(&self, _: &_SVGIO, _: *const GUID, _: *mut *mut c_void) -> Result<()> { no() }
}
impl IShellBrowser_Impl for Frame_Impl {
    fn QueryActiveShellView(&self) -> Result<IShellView> { Ok(View { window: self.window, news: self.news }.into()) }
    fn InsertMenusSB(&self, _: HMENU, _: *mut OLEMENUGROUPWIDTHS) -> Result<()> { no() } fn SetMenuSB(&self, _: HMENU, _: isize, _: HWND) -> Result<()> { no() } fn RemoveMenusSB(&self, _: HMENU) -> Result<()> { no() } fn SetStatusTextSB(&self, _: &PCWSTR) -> Result<()> { Ok(()) }
    fn EnableModelessSB(&self, _: BOOL) -> Result<()> { Ok(()) } fn TranslateAcceleratorSB(&self, _: *const MSG, _: u16) -> Result<()> { no() } fn BrowseObject(&self, _: *const ITEMIDLIST, _: u32) -> Result<()> { no() } fn GetViewStateStream(&self, _: u32) -> Result<IStream> { no() }
    fn GetControlWindow(&self, _: u32) -> Result<HWND> { no() } fn SendControlMsg(&self, _: u32, _: u32, _: WPARAM, _: LPARAM, _: *mut LRESULT) -> Result<()> { no() } fn OnViewWindowActive(&self, _: Ref<IShellView>) -> Result<()> { Ok(()) } fn SetToolbarItems(&self, _: *const TBBUTTON, _: u32, _: u32) -> Result<()> { no() }
}
macro_rules! dispatch { ($($t:ty),*) => { $(impl IDispatch_Impl for $t {
    fn GetTypeInfoCount(&self) -> Result<u32> { Ok(0) } fn GetTypeInfo(&self, _: u32, _: u32) -> Result<ITypeInfo> { no() } fn GetIDsOfNames(&self, _: *const GUID, _: *const PCWSTR, _: u32, _: u32, _: *mut i32) -> Result<()> { no() }
    fn Invoke(&self, _: i32, _: *const GUID, _: u32, _: DISPATCH_FLAGS, _: *const DISPPARAMS, _: *mut VARIANT, _: *mut EXCEPINFO, _: *mut u32) -> Result<()> { no() }
})* } }
dispatch!(Window_Impl, Page_Impl);
type V = *const VARIANT; type Yes = VARIANT_BOOL;
impl IWebBrowser_Impl for Window_Impl {
    fn Document(&self) -> Result<IDispatch> { Ok(Page { window: self.window, news: self.news }.into()) }
    fn LocationName(&self) -> Result<BSTR> { Ok(crate::app::last(&HERE.lock().unwrap()).into()) } fn LocationURL(&self) -> Result<BSTR> { Ok(format!("file:///{}", HERE.lock().unwrap().replace('\\', "/")).into()) } fn Busy(&self) -> Result<Yes> { Ok(VARIANT_FALSE) }
    fn GoBack(&self) -> Result<()> { no() } fn GoForward(&self) -> Result<()> { no() } fn GoHome(&self) -> Result<()> { no() } fn GoSearch(&self) -> Result<()> { no() } fn Navigate(&self, _: &BSTR, _: V, _: V, _: V, _: V) -> Result<()> { no() } fn Refresh(&self) -> Result<()> { no() } fn Refresh2(&self, _: V) -> Result<()> { no() } fn Stop(&self) -> Result<()> { no() }
    fn Application(&self) -> Result<IDispatch> { no() } fn Parent(&self) -> Result<IDispatch> { no() } fn Container(&self) -> Result<IDispatch> { no() } fn TopLevelContainer(&self) -> Result<Yes> { Ok(VARIANT_TRUE) } fn Type(&self) -> Result<BSTR> { no() }
    fn Left(&self) -> Result<i32> { no() } fn SetLeft(&self, _: i32) -> Result<()> { no() } fn Top(&self) -> Result<i32> { no() } fn SetTop(&self, _: i32) -> Result<()> { no() } fn Width(&self) -> Result<i32> { no() } fn SetWidth(&self, _: i32) -> Result<()> { no() } fn Height(&self) -> Result<i32> { no() } fn SetHeight(&self, _: i32) -> Result<()> { no() }
}
impl IWebBrowserApp_Impl for Window_Impl {
    fn HWND(&self) -> Result<SHANDLE_PTR> { Ok(SHANDLE_PTR(self.window)) } fn Visible(&self) -> Result<Yes> { Ok(VARIANT_TRUE) } fn Name(&self) -> Result<BSTR> { Ok("Kaidō".into()) }
    fn Quit(&self) -> Result<()> { no() } fn ClientToWindow(&self, _: *mut i32, _: *mut i32) -> Result<()> { no() } fn PutProperty(&self, _: &BSTR, _: &VARIANT) -> Result<()> { no() } fn GetProperty(&self, _: &BSTR) -> Result<VARIANT> { no() } fn FullName(&self) -> Result<BSTR> { no() } fn Path(&self) -> Result<BSTR> { no() } fn SetVisible(&self, _: Yes) -> Result<()> { no() }
    fn StatusBar(&self) -> Result<Yes> { no() } fn SetStatusBar(&self, _: Yes) -> Result<()> { no() } fn StatusText(&self) -> Result<BSTR> { no() } fn SetStatusText(&self, _: &BSTR) -> Result<()> { no() } fn ToolBar(&self) -> Result<i32> { no() } fn SetToolBar(&self, _: i32) -> Result<()> { no() } fn MenuBar(&self) -> Result<Yes> { no() } fn SetMenuBar(&self, _: Yes) -> Result<()> { no() } fn FullScreen(&self) -> Result<Yes> { no() } fn SetFullScreen(&self, _: Yes) -> Result<()> { no() }
}
impl IWebBrowser2_Impl for Window_Impl {
    fn ReadyState(&self) -> Result<READYSTATE> { Ok(READYSTATE_COMPLETE) } fn Navigate2(&self, _: V, _: V, _: V, _: V, _: V) -> Result<()> { no() } fn QueryStatusWB(&self, _: OLECMDID) -> Result<OLECMDF> { no() } fn ExecWB(&self, _: OLECMDID, _: OLECMDEXECOPT, _: V, _: *mut VARIANT) -> Result<()> { no() } fn ShowBrowserBar(&self, _: V, _: V, _: V) -> Result<()> { no() }
    fn Offline(&self) -> Result<Yes> { no() } fn SetOffline(&self, _: Yes) -> Result<()> { no() } fn Silent(&self) -> Result<Yes> { no() } fn SetSilent(&self, _: Yes) -> Result<()> { no() } fn RegisterAsBrowser(&self) -> Result<Yes> { no() } fn SetRegisterAsBrowser(&self, _: Yes) -> Result<()> { no() } fn RegisterAsDropTarget(&self) -> Result<Yes> { no() } fn SetRegisterAsDropTarget(&self, _: Yes) -> Result<()> { no() }
    fn TheaterMode(&self) -> Result<Yes> { no() } fn SetTheaterMode(&self, _: Yes) -> Result<()> { no() } fn AddressBar(&self) -> Result<Yes> { no() } fn SetAddressBar(&self, _: Yes) -> Result<()> { no() } fn Resizable(&self) -> Result<Yes> { no() } fn SetResizable(&self, _: Yes) -> Result<()> { no() }
}

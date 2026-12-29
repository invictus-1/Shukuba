//! Dragging things in and out, the way every Windows program does it. What is to happen with them is decided in `app.rs`.
use crate::clip;
use std::cell::{Cell, RefCell};
use windows::{core::*, Win32::{Foundation::*, Graphics::Gdi::ScreenToClient, Storage::FileSystem::GetLongPathNameW, System::{Com::*, Memory::*, Ole::*, SystemServices::MODIFIERKEYS_FLAGS}, UI::Shell::SHCreateStdEnumFmtEtc}};

/// Place in the window, the paths, the keys held (4 Shift, 8 Ctrl), what the other side allows (1 copy, 2 move). The answer is one of these, or 0.
pub type Ask = fn(isize, i32, i32, &[String], u32, u32) -> u32;
#[implement(IDropTarget)] struct Door { window: isize, over: Ask, drop: Ask, /** Returns once everything is where it belongs. */ stay: fn(isize), gone: fn(isize), have: RefCell<Vec<String>> }
thread_local! { /** What is held is Kaidō's own. */ static OURS: Cell<bool> = const { Cell::new(false) }; }
/// As Windows writes a path out: a program may still use the short names of before, C:\Users\SOMEBO~1.
fn whole(p: &str) -> String { let mut b = [0u16; 2048]; let n = unsafe { GetLongPathNameW(&HSTRING::from(p), Some(&mut b)) } as usize; (if n == 0 || n >= b.len() { p.into() } else { String::from_utf16_lossy(&b[..n]) }).to_lowercase() }
/// Lies in Windows' folder for temporary files: a packer puts there what is dragged out of an archive, and deletes it right afterwards.
fn passing(p: &str) -> bool { let t = whole(&std::env::temp_dir().to_string_lossy()); let t = format!("{}\\", t.trim_end_matches('\\')); whole(p).starts_with(&t) }

unsafe fn paths(d: &IDataObject) -> Vec<String> { unsafe {
    let f = FORMATETC { cfFormat: CF_HDROP.0, ptd: std::ptr::null_mut(), dwAspect: DVASPECT_CONTENT.0, lindex: -1, tymed: TYMED_HGLOBAL.0 as u32 };
    let Ok(mut m) = d.GetData(&f) else { return vec![] }; let g = m.u.hGlobal; let p = GlobalLock(g) as *const u8; let v = if p.is_null() { vec![] } else { let v = clip::unpack(std::slice::from_raw_parts(p, GlobalSize(g))); let _ = GlobalUnlock(g); v }; ReleaseStgMedium(&mut m); v
} }
impl Door_Impl {
    fn ask(&self, f: Ask, k: MODIFIERKEYS_FLAGS, p: &POINTL, e: *mut DROPEFFECT) -> u32 { unsafe { let mut q = POINT { x: p.x, y: p.y }; let _ = ScreenToClient(HWND(self.window as _), &mut q); f(self.window, q.x, q.y, &self.have.borrow(), k.0, (*e).0) } }
}
impl IDropTarget_Impl for Door_Impl {
    fn DragEnter(&self, d: Ref<IDataObject>, k: MODIFIERKEYS_FLAGS, p: &POINTL, e: *mut DROPEFFECT) -> Result<()> { *self.have.borrow_mut() = d.as_ref().map_or(vec![], |d| unsafe { paths(d) }); self.DragOver(k, p, e) }
    fn DragOver(&self, k: MODIFIERKEYS_FLAGS, p: &POINTL, e: *mut DROPEFFECT) -> Result<()> { let r = self.ask(self.over, k, p, e); unsafe { *e = DROPEFFECT(r) }; Ok(()) }
    fn DragLeave(&self) -> Result<()> { self.have.borrow_mut().clear(); (self.gone)(self.window); Ok(()) }
    // Kaidō moves things itself. "Moved" would tell the other program to delete them, while they are still being copied.
    fn Drop(&self, _: Ref<IDataObject>, k: MODIFIERKEYS_FLAGS, p: &POINTL, e: *mut DROPEFFECT) -> Result<()> { let r = self.ask(self.drop, k, p, e); let v = std::mem::take(&mut *self.have.borrow_mut()); if r != 0 && !OURS.get() && v.iter().any(|p| passing(p)) { (self.stay)(self.window); } unsafe { *e = if r == 1 { DROPEFFECT_COPY } else { DROPEFFECT_NONE } }; Ok(()) }
}
/// Lets things be dropped on this window. Only on the thread it belongs to.
pub fn open(window: isize, over: Ask, drop: Ask, stay: fn(isize), gone: fn(isize)) { unsafe { if OleInitialize(None).is_ok() { let d: IDropTarget = Door { window, over, drop, stay, gone, have: RefCell::new(vec![]) }.into(); let _ = RegisterDragDrop(HWND(window as _), &d); } } }
pub fn close(window: isize) { unsafe { let _ = RevokeDragDrop(HWND(window as _)); } }
/// The files as Windows' plain list of paths. Asking Windows' shell for them instead took over a minute with 10,000 files.
/// No wish is given along, copy or move: Explorer then does what people know, a move on the same drive.
#[implement(IDataObject)] struct Load { files: Vec<u8> }
#[implement(IDropSource)] struct Hand;
fn shape(f: u16) -> FORMATETC { FORMATETC { cfFormat: f, ptd: std::ptr::null_mut(), dwAspect: DVASPECT_CONTENT.0, lindex: -1, tymed: TYMED_HGLOBAL.0 as u32 } }
impl Load { fn of(&self, f: *const FORMATETC) -> Option<Vec<u8>> { let f = unsafe { f.as_ref()? }; if f.tymed & TYMED_HGLOBAL.0 as u32 == 0 || f.dwAspect != DVASPECT_CONTENT.0 { return None; } if f.cfFormat == CF_HDROP.0 { Some(self.files.clone()) } else { None } } }
impl IDataObject_Impl for Load_Impl {
    fn GetData(&self, f: *const FORMATETC) -> Result<STGMEDIUM> { unsafe { let b = self.of(f).ok_or(Error::from(DV_E_FORMATETC))?; let g = GlobalAlloc(GMEM_MOVEABLE, b.len())?; let p = GlobalLock(g) as *mut u8; if p.is_null() { return Err(E_OUTOFMEMORY.into()); } std::ptr::copy_nonoverlapping(b.as_ptr(), p, b.len()); let _ = GlobalUnlock(g); Ok(STGMEDIUM { tymed: TYMED_HGLOBAL.0 as u32, u: STGMEDIUM_0 { hGlobal: g }, pUnkForRelease: std::mem::ManuallyDrop::new(None) }) } }
    fn GetDataHere(&self, _: *const FORMATETC, _: *mut STGMEDIUM) -> Result<()> { Err(E_NOTIMPL.into()) }
    fn QueryGetData(&self, f: *const FORMATETC) -> HRESULT { let ok = unsafe { f.as_ref() }.is_some_and(|f| f.tymed & TYMED_HGLOBAL.0 as u32 != 0 && f.cfFormat == CF_HDROP.0); if ok { S_OK } else { DV_E_FORMATETC } }
    fn GetCanonicalFormatEtc(&self, _: *const FORMATETC, o: *mut FORMATETC) -> HRESULT { if !o.is_null() { unsafe { (*o).ptd = std::ptr::null_mut(); } } E_NOTIMPL }
    fn SetData(&self, _: *const FORMATETC, _: *const STGMEDIUM, _: BOOL) -> Result<()> { Err(E_NOTIMPL.into()) }
    fn EnumFormatEtc(&self, d: u32) -> Result<IEnumFORMATETC> { if d == DATADIR_GET.0 as u32 { unsafe { SHCreateStdEnumFmtEtc(&[shape(CF_HDROP.0)]) } } else { Err(E_NOTIMPL.into()) } }
    fn DAdvise(&self, _: *const FORMATETC, _: u32, _: Ref<IAdviseSink>) -> Result<u32> { Err(OLE_E_ADVISENOTSUPPORTED.into()) }
    fn DUnadvise(&self, _: u32) -> Result<()> { Err(OLE_E_ADVISENOTSUPPORTED.into()) }
    fn EnumDAdvise(&self) -> Result<IEnumSTATDATA> { Err(OLE_E_ADVISENOTSUPPORTED.into()) }
}
impl IDropSource_Impl for Hand_Impl {
    fn QueryContinueDrag(&self, esc: BOOL, k: MODIFIERKEYS_FLAGS) -> HRESULT { if esc.as_bool() || k.0 & 2 != 0 { DRAGDROP_S_CANCEL } else if k.0 & 1 == 0 { DRAGDROP_S_DROP } else { S_OK } }
    fn GiveFeedback(&self, _: DROPEFFECT) -> HRESULT { DRAGDROP_S_USEDEFAULTCURSORS }
}
pub fn load(v: &[String]) -> IDataObject { Load { files: clip::pack(v) }.into() }
/// Drags files out. Comes back when the mouse was let go or Esc was pressed.
/// With a link among them, others may only copy: Windows moves a junction to another drive by emptying the folder it leads to.
/// One further down in a folder is safe there (`link-probe.ps1`).
pub fn out(v: &[String], link: bool) { unsafe { let mut e = DROPEFFECT_NONE; let may = if link { DROPEFFECT_COPY | DROPEFFECT_LINK } else { DROPEFFECT_COPY | DROPEFFECT_MOVE | DROPEFFECT_LINK }; OURS.set(true); let _ = DoDragDrop(&load(v), &IDropSource::from(Hand), may, &mut e); OURS.set(false); } }

#[cfg(test)]
#[test]
fn every_path_arrives() { let v: Vec<String> = (0..5000).map(|i| format!(r"C:\Made up\写真 {i}.png")).collect(); let d = load(&v); assert_eq!(unsafe { paths(&d) }, v); let n = unsafe { d.EnumFormatEtc(DATADIR_GET.0 as u32).unwrap() }; let mut f = [FORMATETC::default(); 3]; let mut k = 0; unsafe { let _ = n.Next(&mut f, Some(&mut k)); } assert_eq!(k, 1); assert!(unsafe { d.GetData(&shape(1)) }.is_err()); }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn what_only_passes_through() {
        let d = std::env::temp_dir().join(format!("Kai passing {}", std::process::id())); std::fs::create_dir_all(&d).unwrap(); let f = d.join("a.txt"); std::fs::write(&f, "x").unwrap();
        assert!(passing(f.to_str().unwrap()) && passing(&f.to_str().unwrap().to_uppercase()) && !passing(std::env::temp_dir().to_str().unwrap().trim_end_matches('\\')) && !passing(r"C:\Windows\win.ini") && !passing("")); std::fs::remove_dir_all(&d).unwrap();
    }
}

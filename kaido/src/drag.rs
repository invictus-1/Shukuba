//! Dragging things in and out, the way every Windows program does it. What is to happen with them is decided in `app.rs`.
use crate::{app::carry::Shade, clip};
use std::{cell::{Cell, RefCell}, mem::ManuallyDrop};
use windows::{core::*, Win32::{Foundation::*, Graphics::Gdi::{CreateDIBSection, DeleteObject, ScreenToClient, BITMAPINFO, BITMAPINFOHEADER, DIB_RGB_COLORS}, Storage::FileSystem::GetLongPathNameW, System::{Com::*, Memory::*, Ole::*, SystemServices::MODIFIERKEYS_FLAGS}, UI::Shell::{CLSID_DragDropHelper, IDragSourceHelper, IDropTargetHelper, SHCreateStdEnumFmtEtc, SHDRAGIMAGE}}};

/// Place in the window, the paths, the keys held (4 Shift, 8 Ctrl), what the other side allows (1 copy, 2 move). The answer is one of these, or 0.
pub type Ask = fn(isize, i32, i32, &[String], u32, u32) -> u32;
#[implement(IDropTarget)] struct Door { window: isize, over: Ask, drop: Ask, /** Returns once everything is where it belongs. */ stay: fn(isize), gone: fn(isize), have: RefCell<Vec<String>>, /** Shows the picture at the mouse while it is over this window. */ pic: Option<IDropTargetHelper> }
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
    fn DragEnter(&self, d: Ref<IDataObject>, k: MODIFIERKEYS_FLAGS, p: &POINTL, e: *mut DROPEFFECT) -> Result<()> { *self.have.borrow_mut() = d.as_ref().map_or(vec![], |d| unsafe { paths(d) }); let r = self.ask(self.over, k, p, e); unsafe { *e = DROPEFFECT(r); if let (Some(h), Some(d)) = (&self.pic, d.as_ref()) { let _ = h.DragEnter(HWND(self.window as _), d, &POINT { x: p.x, y: p.y }, *e); } } Ok(()) }
    fn DragOver(&self, k: MODIFIERKEYS_FLAGS, p: &POINTL, e: *mut DROPEFFECT) -> Result<()> { let r = self.ask(self.over, k, p, e); unsafe { *e = DROPEFFECT(r); if let Some(h) = &self.pic { let _ = h.DragOver(&POINT { x: p.x, y: p.y }, *e); } } Ok(()) }
    fn DragLeave(&self) -> Result<()> { if let Some(h) = &self.pic { let _ = unsafe { h.DragLeave() }; } self.have.borrow_mut().clear(); (self.gone)(self.window); Ok(()) }
    // Kaidō moves things itself. "Moved" would tell the other program to delete them, while they are still being copied.
    fn Drop(&self, d: Ref<IDataObject>, k: MODIFIERKEYS_FLAGS, p: &POINTL, e: *mut DROPEFFECT) -> Result<()> { if let (Some(h), Some(d)) = (&self.pic, d.as_ref()) { let _ = unsafe { h.Drop(d, &POINT { x: p.x, y: p.y }, *e) }; } let r = self.ask(self.drop, k, p, e); let v = std::mem::take(&mut *self.have.borrow_mut()); if r != 0 && !OURS.get() && v.iter().any(|p| passing(p)) { (self.stay)(self.window); } unsafe { *e = if r == 1 { DROPEFFECT_COPY } else { DROPEFFECT_NONE } }; Ok(()) }
}
/// Lets things be dropped on this window. Only on the thread it belongs to.
pub fn open(window: isize, over: Ask, drop: Ask, stay: fn(isize), gone: fn(isize)) { unsafe { if OleInitialize(None).is_ok() { let d: IDropTarget = Door { window, over, drop, stay, gone, have: RefCell::new(vec![]), pic: CoCreateInstance(&CLSID_DragDropHelper, None, CLSCTX_INPROC_SERVER).ok() }.into(); let _ = RegisterDragDrop(HWND(window as _), &d); } } }
pub fn close(window: isize) { unsafe { let _ = RevokeDragDrop(HWND(window as _)); } }
/// The files as Windows' plain list of paths. Asking Windows' shell for them instead took over a minute with 10,000 files.
/// No wish is given along, copy or move: Explorer then does what people know, a move on the same drive.
/// What Windows keeps in it for the picture at the mouse is given back as it came.
#[implement(IDataObject)] struct Load { files: Vec<u8>, kept: RefCell<Vec<(FORMATETC, STGMEDIUM)>> }
impl Drop for Load { fn drop(&mut self) { for (_, m) in self.kept.get_mut() { unsafe { ReleaseStgMedium(m); } } } }
/// The same once more, for somebody who will release it.
unsafe fn twin(f: u16, m: &STGMEDIUM) -> Option<STGMEDIUM> { unsafe { let u = match TYMED(m.tymed as i32) { TYMED_HGLOBAL => { let h = OleDuplicateData(HANDLE(m.u.hGlobal.0), CLIPBOARD_FORMAT(f), GMEM_MOVEABLE); if h.is_invalid() { return None; } STGMEDIUM_0 { hGlobal: HGLOBAL(h.0) } } TYMED_ISTREAM => STGMEDIUM_0 { pstm: m.u.pstm.clone() }, _ => return None }; Some(STGMEDIUM { tymed: m.tymed, u, pUnkForRelease: ManuallyDrop::new(None) }) } }
#[implement(IDropSource)] struct Hand;
fn shape(f: u16) -> FORMATETC { FORMATETC { cfFormat: f, ptd: std::ptr::null_mut(), dwAspect: DVASPECT_CONTENT.0, lindex: -1, tymed: TYMED_HGLOBAL.0 as u32 } }
impl Load { fn of(&self, f: *const FORMATETC) -> Option<Vec<u8>> { let f = unsafe { f.as_ref()? }; if f.tymed & TYMED_HGLOBAL.0 as u32 == 0 || f.dwAspect != DVASPECT_CONTENT.0 { return None; } if f.cfFormat == CF_HDROP.0 { Some(self.files.clone()) } else { None } } }
impl Load { fn has<T>(&self, f: *const FORMATETC, then: impl FnOnce(u16, &STGMEDIUM) -> T) -> Option<T> { let f = unsafe { f.as_ref()? }; self.kept.borrow().iter().find(|k| k.0.cfFormat == f.cfFormat && k.0.tymed & f.tymed != 0 && k.0.dwAspect == f.dwAspect).map(|k| then(f.cfFormat, &k.1)) } }
impl IDataObject_Impl for Load_Impl {
    fn GetData(&self, f: *const FORMATETC) -> Result<STGMEDIUM> { unsafe { if let Some(m) = self.has(f, |f, m| twin(f, m)) { return m.ok_or(E_OUTOFMEMORY.into()); } let b = self.of(f).ok_or(Error::from(DV_E_FORMATETC))?; let g = GlobalAlloc(GMEM_MOVEABLE, b.len())?; let p = GlobalLock(g) as *mut u8; if p.is_null() { return Err(E_OUTOFMEMORY.into()); } std::ptr::copy_nonoverlapping(b.as_ptr(), p, b.len()); let _ = GlobalUnlock(g); Ok(STGMEDIUM { tymed: TYMED_HGLOBAL.0 as u32, u: STGMEDIUM_0 { hGlobal: g }, pUnkForRelease: std::mem::ManuallyDrop::new(None) }) } }
    fn GetDataHere(&self, _: *const FORMATETC, _: *mut STGMEDIUM) -> Result<()> { Err(E_NOTIMPL.into()) }
    fn QueryGetData(&self, f: *const FORMATETC) -> HRESULT { let ok = unsafe { f.as_ref() }.is_some_and(|f| f.tymed & TYMED_HGLOBAL.0 as u32 != 0 && f.cfFormat == CF_HDROP.0) || self.has(f, |_, _| ()).is_some(); if ok { S_OK } else { DV_E_FORMATETC } }
    fn GetCanonicalFormatEtc(&self, _: *const FORMATETC, o: *mut FORMATETC) -> HRESULT { if !o.is_null() { unsafe { (*o).ptd = std::ptr::null_mut(); } } E_NOTIMPL }
    fn SetData(&self, f: *const FORMATETC, m: *const STGMEDIUM, own: BOOL) -> Result<()> { unsafe {
        let (Some(g), false) = (f.as_ref(), m.is_null()) else { return Err(E_INVALIDARG.into()) }; let mut v = self.kept.borrow_mut(); if g.cfFormat == CF_HDROP.0 || v.len() > 40 { return Err(E_NOTIMPL.into()); } let n = if own.as_bool() { std::ptr::read(m) } else { twin(g.cfFormat, &*m).ok_or(Error::from(DV_E_TYMED))? };
        if let Some(i) = v.iter().position(|x| x.0.cfFormat == g.cfFormat && x.0.tymed == g.tymed) { let mut old = v.remove(i); ReleaseStgMedium(&mut old.1); } v.push((*g, n)); Ok(()) } }
    fn EnumFormatEtc(&self, d: u32) -> Result<IEnumFORMATETC> { if d == DATADIR_GET.0 as u32 { unsafe { { let mut v = vec![shape(CF_HDROP.0)]; v.extend(self.kept.borrow().iter().map(|k| k.0)); SHCreateStdEnumFmtEtc(&v) } } } else { Err(E_NOTIMPL.into()) } }
    fn DAdvise(&self, _: *const FORMATETC, _: u32, _: Ref<IAdviseSink>) -> Result<u32> { Err(OLE_E_ADVISENOTSUPPORTED.into()) }
    fn DUnadvise(&self, _: u32) -> Result<()> { Err(OLE_E_ADVISENOTSUPPORTED.into()) }
    fn EnumDAdvise(&self) -> Result<IEnumSTATDATA> { Err(OLE_E_ADVISENOTSUPPORTED.into()) }
}
impl IDropSource_Impl for Hand_Impl {
    fn QueryContinueDrag(&self, esc: BOOL, k: MODIFIERKEYS_FLAGS) -> HRESULT { if esc.as_bool() || k.0 & 2 != 0 { DRAGDROP_S_CANCEL } else if k.0 & 1 == 0 { DRAGDROP_S_DROP } else { S_OK } }
    fn GiveFeedback(&self, _: DROPEFFECT) -> HRESULT { DRAGDROP_S_USEDEFAULTCURSORS }
}
pub fn load(v: &[String]) -> IDataObject { Load { files: clip::pack(v), kept: RefCell::new(vec![]) }.into() }
/// Gives the picture to what is dragged. Without it everything goes on as before.
fn wear(d: &IDataObject, s: &Shade, grip: i32) -> bool { unsafe {
    let i = BITMAPINFO { bmiHeader: BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: s.w, biHeight: -s.h, biPlanes: 1, biBitCount: 32, ..Default::default() }, ..Default::default() }; let mut p = std::ptr::null_mut(); if s.px.len() != (s.w * s.h) as usize { return false; }
    let Ok(b) = CreateDIBSection(None, &i, DIB_RGB_COLORS, &mut p, None, 0) else { return false }; std::ptr::copy_nonoverlapping(s.px.as_ptr(), p as *mut u32, s.px.len()); let h: Result<IDragSourceHelper> = CoCreateInstance(&CLSID_DragDropHelper, None, CLSCTX_INPROC_SERVER);
    /* If it is taken it is Windows' from then on. */ let ok = h.and_then(|h| h.InitializeFromBitmap(&SHDRAGIMAGE { sizeDragImage: SIZE { cx: s.w, cy: s.h }, ptOffset: POINT { x: grip, y: grip }, hbmpDragImage: b, crColorKey: COLORREF(0xffff_ffff) }, d)).is_ok(); if !ok { let _ = DeleteObject(b.into()); } ok
} }
/// Drags files out. Comes back when the mouse was let go or Esc was pressed.
/// With a link among them, others may only copy: Windows moves a junction to another drive by emptying the folder it leads to.
/// One further down in a folder is safe there (`link-probe.ps1`).
pub fn out(v: &[String], link: bool, look: Option<(Shade, i32)>) { unsafe { let d = load(v); if let Some((s, g)) = &look { wear(&d, s, *g); } let mut e = DROPEFFECT_NONE; let may = if link { DROPEFFECT_COPY | DROPEFFECT_LINK } else { DROPEFFECT_COPY | DROPEFFECT_MOVE | DROPEFFECT_LINK }; OURS.set(true); let _ = DoDragDrop(&d, &IDropSource::from(Hand), may, &mut e); OURS.set(false); } }

#[cfg(test)]
#[test]
fn every_path_arrives() { let v: Vec<String> = (0..5000).map(|i| format!(r"C:\Made up\写真 {i}.png")).collect(); let d = load(&v); assert_eq!(unsafe { paths(&d) }, v); let n = unsafe { d.EnumFormatEtc(DATADIR_GET.0 as u32).unwrap() }; let mut f = [FORMATETC::default(); 3]; let mut k = 0; unsafe { let _ = n.Next(&mut f, Some(&mut k)); } assert_eq!(k, 1); assert!(unsafe { d.GetData(&shape(1)) }.is_err()); }

#[cfg(test)]
mod tests {
    use super::*;
    /// Windows keeps the picture in what is dragged, and gets it back. The files are still there beside it.
    #[test]
    fn the_picture_goes_along() {
        unsafe { let _ = OleInitialize(None); } let v = vec![r"C:\Made up\a.txt".to_string()]; let d = load(&v); let s = Shade { w: 40, h: 30, px: vec![0x8040_2010; 1200] }; assert!(wear(&d, &s, 9)); let mut f = [FORMATETC::default(); 40]; let mut k = 0; unsafe { let _ = d.EnumFormatEtc(DATADIR_GET.0 as u32).unwrap().Next(&mut f, Some(&mut k)); } assert!(k > 1, "{k}");
        for f in &f[1..k as usize] { for _ in 0..2 { assert_eq!(unsafe { d.QueryGetData(f) }, S_OK); let mut m = unsafe { d.GetData(f) }.unwrap(); assert_eq!(m.tymed & f.tymed, m.tymed); unsafe { ReleaseStgMedium(&mut m); } } } assert_eq!(unsafe { paths(&d) }, v); assert!(!wear(&d, &Shade { w: 9, h: 9, px: vec![] }, 0));
    }
    #[test]
    fn what_only_passes_through() {
        let d = std::env::temp_dir().join(format!("Kai passing {}", std::process::id())); std::fs::create_dir_all(&d).unwrap(); let f = d.join("a.txt"); std::fs::write(&f, "x").unwrap();
        assert!(passing(f.to_str().unwrap()) && passing(&f.to_str().unwrap().to_uppercase()) && !passing(std::env::temp_dir().to_str().unwrap().trim_end_matches('\\')) && !passing(r"C:\Windows\win.ini") && !passing("")); std::fs::remove_dir_all(&d).unwrap();
    }
}

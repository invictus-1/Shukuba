//! The logo: a shop curtain with four tiles. Red is the program's own, the first icon in its file, and never changes. Beside it lie seven more in the colours of
//! the themes, for the sign on the Start button and for Noren's own windows. `make-icon.py` draws them, `build.rs` puts them into the program.
use crate::{apps::{shrink, Pic}, theme};
use std::{collections::HashMap, ptr::{null, null_mut}, sync::{Arc, Mutex}};
use windows_sys::Win32::{Graphics::Gdi::*, System::LibraryLoader::GetModuleHandleW, UI::WindowsAndMessaging::*};

/// Its number in the program's file. 1 is the red one. Pine and Kaidō share theirs.
pub fn of(theme: usize) -> u16 { theme.clamp(1, theme::ALL.len() - 1) as u16 + 1 }
pub fn id() -> u16 { of(theme::index()) }
const SIZES: [i32; 9] = [16, 20, 24, 32, 40, 48, 64, 128, 256];
/// Which stored one is taken for a size: the very same if there is one. The small ones are drawn by hand, the others are made smaller from one twice as large.
fn from(px: i32) -> i32 { if SIZES.contains(&px) { return px; } let least = if px < 24 { px } else { px * 2 }; SIZES.into_iter().find(|s| *s >= least).unwrap_or(256) }
/// In the theme's colours, `px` wide. Kept, so that it is made only once.
pub fn pic(px: i32) -> Option<Arc<Pic>> {
    static KEPT: Mutex<Option<HashMap<(u16, i32), Arc<Pic>>>> = Mutex::new(None); let px = px.clamp(8, 256); let key = (id(), px); let mut k = KEPT.lock().unwrap_or_else(|e| e.into_inner()); let k = k.get_or_insert_with(HashMap::new);
    if let Some(p) = k.get(&key) { return Some(p.clone()); } if k.len() > 40 { k.clear(); } let s = from(px); let p = read(key.0, s)?; let p = Arc::new(if s == px { p } else { shrink(&p, px) }); k.insert(key, p.clone()); Some(p)
}
fn read(id: u16, s: i32) -> Option<Pic> { unsafe {
    let icon = LoadImageW(GetModuleHandleW(null()), id as _, IMAGE_ICON, s, s, 0); if icon.is_null() { return None; } let d = CreateCompatibleDC(null_mut()); let mut i: BITMAPINFO = std::mem::zeroed(); i.bmiHeader = BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: s, biHeight: -s, biPlanes: 1, biBitCount: 32, ..std::mem::zeroed() };
    let mut px: *mut std::ffi::c_void = null_mut(); let b = CreateDIBSection(d, &i, DIB_RGB_COLORS, &mut px, null_mut(), 0); let mut r = None;
    if !b.is_null() && !px.is_null() { let old = SelectObject(d, b); let ok = DrawIconEx(d, 0, 0, icon, s, s, 0, null_mut(), DI_NORMAL); GdiFlush(); if ok != 0 { r = Some(Pic { w: s, h: s, px: std::slice::from_raw_parts(px as *const u32, (s * s) as usize).to_vec() }); } SelectObject(d, old); DeleteObject(b); }
    DeleteDC(d); DestroyIcon(icon); r
} }
/// Lays one see-through point over another, both multiplied in.
pub fn over(s: u32, o: u32) -> u32 { let t = 255 - (s >> 24); let m = |k: u32| ((s >> k & 255) + ((o >> k & 255) * t + 127) / 255).min(255) << k; m(0) | m(8) | m(16) | m(24) }
/// The setup's window carries it too, in the taskbar and beside its name.
pub fn on_window(h: windows_sys::Win32::Foundation::HWND, scale: f32) { unsafe { for (which, s) in [(ICON_BIG, 32.0), (ICON_SMALL, 16.0)] { let s = (s * scale).round() as i32; let new = LoadImageW(GetModuleHandleW(null()), id() as _, IMAGE_ICON, s, s, 0); if !new.is_null() { let old = SendMessageW(h, WM_SETICON, which as usize, new as isize); if old != 0 { DestroyIcon(old as _); } } } } }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_theme_has_its_own_and_red_is_the_programs() {
        assert_eq!((0..8).map(of).collect::<Vec<_>>(), [2, 2, 3, 4, 5, 6, 7, 8]); assert_eq!([16, 20, 24, 29, 32, 36, 38, 40, 21, 300].map(from), [16, 20, 24, 64, 32, 128, 128, 40, 24, 256]);
        let red = read(1, 32).expect("the icons are in this program"); let mut seen = vec![red.px.clone()]; for i in 1..8 { theme::wear(i); for px in [16, 20, 24, 29, 32, 40, 48, 56, 100] { let p = pic(px).unwrap(); assert_eq!((p.w, p.h, p.px.len()), (px, px, (px * px) as usize)); assert!(p.px[0] >> 24 < 90 && p.px[(px * px / 2 + px / 2) as usize] >> 24 == 255); assert!(p.px.iter().all(|c| { let a = c >> 24; (c & 255) <= a && (c >> 8 & 255) <= a && (c >> 16 & 255) <= a })); } let p = pic(32).unwrap().px.clone(); assert!(!seen.contains(&p)); seen.push(p); } theme::wear(0);
        assert_eq!(over(0xff102030, 0x26262626), 0xff102030); assert_eq!(over(0, 0x26262626), 0x26262626);
    }
}

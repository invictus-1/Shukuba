//! A window and nothing else: what the test starts by a click.
#![windows_subsystem = "windows"]
use windows::{core::*, Win32::{Foundation::*, System::LibraryLoader::*, UI::WindowsAndMessaging::*}};
unsafe extern "system" fn proc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT { unsafe { DefWindowProcW(h, m, w, l) } }
fn main() { unsafe { let c = WNDCLASSW { lpfnWndProc: Some(proc), hInstance: GetModuleHandleW(None).unwrap().into(), lpszClassName: w!("plainwin"), ..Default::default() }; RegisterClassW(&c); let _ = CreateWindowExW(Default::default(), w!("plainwin"), w!("plain"), WS_OVERLAPPEDWINDOW | WS_VISIBLE, 400, 60, 500, 300, None, None, None, None); let mut m = MSG::default(); while GetMessageW(&mut m, None, 0, 0).0 > 0 { DispatchMessageW(&m); } } }

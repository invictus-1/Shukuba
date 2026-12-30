//! What the list of names needs to know about drives and files. From Kaidō's `safe.rs` and `list.rs`: only the parts that look, nothing that changes a file.
use std::{ptr::{null, null_mut}, sync::atomic::{AtomicIsize, Ordering::*}};
use windows_sys::Win32::{Foundation::*, Storage::FileSystem::*};

pub use crate::wide;
pub const DIR: u32 = FILE_ATTRIBUTE_DIRECTORY;
/// Windows' own number for what went wrong.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Why(u32);
impl Why { pub fn last() -> Why { Why(unsafe { GetLastError() }) } pub fn code(self) -> u32 { self.0 } /** The drive itself is damaged there. */ pub fn torn(self) -> bool { matches!(self.0, 23 | 27 | 30 | 483 | 1005 | 1117 | 1392 | 1393) } #[allow(non_snake_case)] pub fn Torn(code: u32) -> Why { Why(code) } }
/// Only for tests: a folder with this at the end of its name can't be read, or only its first part.
#[cfg(test)]
pub fn broken(h: &Handle, first: bool) -> bool { let mut b = [0u16; 1024]; let n = unsafe { GetFinalPathNameByHandleW(h.get(), b.as_mut_ptr(), 1024, 0) } as usize; let p = String::from_utf16_lossy(&b[..n.min(1024)]); p.ends_with("(torn)") && first || p.ends_with("(half torn)") && !first }
#[cfg(not(test))]
pub fn broken(_: &Handle, _: bool) -> bool { false }
/// Something open.
pub struct Handle(AtomicIsize);
impl Handle { pub(crate) fn new(h: HANDLE) -> Handle { Handle(AtomicIsize::new(h as isize)) } pub(crate) fn get(&self) -> HANDLE { self.0.load(Acquire) as HANDLE } }
impl Drop for Handle { fn drop(&mut self) { let h = self.0.swap(0, AcqRel); if h != 0 { unsafe { CloseHandle(h as HANDLE); } } } }
/// A reparse point that stands for something elsewhere: a junction, a symbolic link, a mounted drive. Others, such as cloud files, are the thing itself.
pub fn is_link(attr: u32, tag: u32) -> bool { attr & FILE_ATTRIBUTE_REPARSE_POINT != 0 && tag & 0x2000_0000 != 0 }
/// Opens a folder by its path, wherever that leads. Only for looking around.
pub fn follow(path: &str) -> Result<Handle, Why> { unsafe {
    let h = CreateFileW(wide(&format!(r"\\?\{path}")).as_ptr(), FILE_LIST_DIRECTORY | FILE_TRAVERSE | FILE_READ_ATTRIBUTES | SYNCHRONIZE, FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE, null(), OPEN_EXISTING, FILE_FLAG_BACKUP_SEMANTICS, null_mut());
    if h == INVALID_HANDLE_VALUE { Err(Why::last()) } else { Ok(Handle::new(h)) }
} }
/// Whether this drive is NTFS and on this PC.
pub fn has_table(c: char) -> bool { unsafe { let p = wide(&format!("{c}:\\")); if !matches!(GetDriveTypeW(p.as_ptr()), 2 | 3) { return false; } let mut n = [0u16; 32]; GetVolumeInformationW(p.as_ptr(), null_mut(), 0, null_mut(), null_mut(), null_mut(), n.as_mut_ptr(), 32) != 0 && String::from_utf16_lossy(&n).trim_end_matches('\0') == "NTFS" } }
/// Drives that are in or on this PC.
pub fn letters() -> Vec<char> { let m = unsafe { GetLogicalDrives() }; (0..26).filter(|i| m >> i & 1 != 0).map(|i| (b'A' + i as u8) as char).filter(|c| has_table(*c)).collect() }
/// Work behind the scenes gives way to whatever the person does.
pub fn calm() { use windows_sys::Win32::System::Threading::*; unsafe { SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_LOWEST); } }

/// What sort of file it is. The order is part of the kept list: never change it here alone.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Sort { Folder, Picture, Film, Sound, Text, Code, Packed, Program, Making, Other }
/// From its ending, in small letters.
pub fn sort_of(e: &str) -> Sort { match e {
    "png" | "jpg" | "jpeg" | "gif" | "webp" | "bmp" | "tif" | "tiff" | "avif" | "heic" | "svg" | "ico" | "psd" | "kra" | "exr" | "tga" | "hdr" | "jfif" | "jxl" | "heif" | "dds" | "cr2" | "cr3" | "nef" | "arw" | "dng" | "raf" | "orf" | "rw2" => Sort::Picture,
    "mp4" | "mkv" | "webm" | "mov" | "avi" | "m4v" | "wmv" | "mpg" | "mpeg" | "m2ts" | "mts" | "3gp" | "3g2" | "flv" | "f4v" | "rmvb" | "divx" | "mxf" | "vob" | "ogv" | "m2v" | "asf" => Sort::Film, "mp3" | "flac" | "wav" | "ogg" | "opus" | "m4a" | "aac" | "wma" => Sort::Sound,
    "txt" | "md" | "log" | "pdf" | "doc" | "docx" | "odt" | "rtf" | "epub" | "xlsx" | "xls" | "csv" | "ods" | "pptx" | "odp" => Sort::Text,
    "rs" | "py" | "js" | "mjs" | "ts" | "tsx" | "jsx" | "cpp" | "c" | "h" | "hpp" | "cs" | "java" | "kt" | "html" | "css" | "sh" | "ps1" | "bat" | "cmd" | "lua" | "json" | "toml" | "yaml" | "yml" | "xml" | "ini" | "cfg" => Sort::Code,
    "zip" | "7z" | "rar" | "gz" | "tar" | "xz" | "zst" | "iso" | "jar" | "shoko" => Sort::Packed, "exe" | "msi" | "dll" | "sys" | "lnk" | "apk" => Sort::Program,
    "uasset" | "umap" | "blend" | "fbx" | "obj" | "glb" | "gltf" | "stl" => Sort::Making, _ => Sort::Other,
} }
/// The same from the whole name.
pub fn kind_of(name: &str) -> Sort { sort_of(&name.rsplit_once('.').filter(|x| !x.0.is_empty()).map_or(String::new(), |x| x.1.to_lowercase())) }

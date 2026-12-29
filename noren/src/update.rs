// SPDX-License-Identifier: GPL-3.0-only

//! "Check for updates", one file for Noren and Kaidō. It comes from Shimatsu and is kept the same in both; only `Who` differs.
//! It asks GitHub for the newest release of the page they share, on a click and, if the settings say so, once a day. It only tells: nothing is downloaded
//! without a click. Then it takes the setup with its signature, from that page only, and says it is ready only if the suite's key signed it, it is this
//! program's own setup and a newer one. It is opened by a click. No sentences here, only reasons: each program has its own words for them.
//! The parts that wait in the background never call it. Windows' own WinHTTP does the talking, with Windows' own certificates and proxy settings.
use std::path::PathBuf;
use windows_sys::Win32::Networking::WinHttp::*;

pub const REPO: &str = "invictus-1/Shukuba";
/// Which of the two programs asks: "Noren", "Noren-Setup-" and its version.
#[derive(Clone, Copy, Debug)]
pub struct Who { pub app: &'static str, pub setup: &'static str, pub version: &'static str }
impl Who { fn low(&self) -> String { self.setup.to_ascii_lowercase() } }
/// The suite's key, the one every app of the suite is signed with. Its other half never leaves the maintainer's PC.
const KEY: &str = "untrusted comment: minisign public key: 8DB87FD0887F5AEF\nRWTvWn+I0H+4jU0AK8kQllyIqMUQRXg/QL2jwxh4LCdH7JDIxERoRXyL\n";
/// Far more than either setup needs. A download that goes past it is stopped.
const MOST: usize = 64 << 20;

/// What GitHub says about the newest release.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Release {
    pub version: String,
    /// What's new, as its page says it.
    pub notes: String,
    pub page: String,
    /// The setup and its signature, if the release has them.
    pub setup: Option<(String, String)>,
    pub sig: Option<String>,
}
impl Release {
    pub fn newer(&self, who: &Who) -> bool { parse(&self.version) > parse(who.version) }
}

/// "v1.2.3-beta" as (1, 2, 3). Anything else counts as 0.
pub fn parse(v: &str) -> (u64, u64, u64) {
    let v = v.trim().trim_start_matches(['v', 'V']);
    let mut it = v.split(['-', '+']).next().unwrap_or("").split('.').map(|p| p.parse::<u64>().unwrap_or(0));
    (it.next().unwrap_or(0), it.next().unwrap_or(0), it.next().unwrap_or(0))
}

// ---- a little JSON, only as much as GitHub's answer needs ----

#[derive(Debug, PartialEq)]
pub(crate) enum J { Null, Bool, Num(f64), Str(String), List(Vec<J>), Map(Vec<(String, J)>) }
impl J {
    pub(crate) fn get(&self, k: &str) -> Option<&J> { if let J::Map(m) = self { m.iter().find(|(n, _)| n == k).map(|(_, v)| v) } else { None } }
    pub(crate) fn str(&self, k: &str) -> Option<&str> { if let Some(J::Str(s)) = self.get(k) { Some(s) } else { None } }
}
struct Reader<'a> { b: &'a [u8], i: usize, depth: usize }
impl Reader<'_> {
    fn ws(&mut self) { while self.b.get(self.i).is_some_and(|c| c.is_ascii_whitespace()) { self.i += 1; } }
    fn eat(&mut self, c: u8) -> Option<()> { self.ws(); (self.b.get(self.i) == Some(&c)).then(|| self.i += 1) }
    fn value(&mut self) -> Option<J> {
        self.ws();
        self.depth += 1;
        if self.depth > 64 { return None; }
        let v = match *self.b.get(self.i)? {
            b'{' => {
                self.i += 1;
                let mut m = vec![];
                if self.eat(b'}').is_none() {
                    loop {
                        self.ws();
                        let J::Str(k) = self.string()? else { return None };
                        self.eat(b':')?;
                        m.push((k, self.value()?));
                        if self.eat(b',').is_none() { self.eat(b'}')?; break; }
                    }
                }
                J::Map(m)
            }
            b'[' => {
                self.i += 1;
                let mut l = vec![];
                if self.eat(b']').is_none() { loop { l.push(self.value()?); if self.eat(b',').is_none() { self.eat(b']')?; break; } } }
                J::List(l)
            }
            b'"' => self.string()?,
            b't' if self.b[self.i..].starts_with(b"true") => { self.i += 4; J::Bool }
            b'f' if self.b[self.i..].starts_with(b"false") => { self.i += 5; J::Bool }
            b'n' if self.b[self.i..].starts_with(b"null") => { self.i += 4; J::Null }
            _ => {
                let s = self.i;
                while self.b.get(self.i).is_some_and(|c| b"+-.eE0123456789".contains(c)) { self.i += 1; }
                J::Num(std::str::from_utf8(&self.b[s..self.i]).ok()?.parse().ok()?)
            }
        };
        self.depth -= 1;
        Some(v)
    }
    fn string(&mut self) -> Option<J> {
        if self.b.get(self.i) != Some(&b'"') { return None; }
        self.i += 1;
        let mut out: Vec<u16> = vec![];
        let hex = |r: &mut Self| -> Option<u16> { let h = std::str::from_utf8(r.b.get(r.i..r.i + 4)?).ok()?; r.i += 4; u16::from_str_radix(h, 16).ok() };
        loop {
            let c = *self.b.get(self.i)?;
            self.i += 1;
            match c {
                b'"' => break,
                b'\\' => {
                    let e = *self.b.get(self.i)?;
                    self.i += 1;
                    match e { b'n' => out.push(10), b't' => out.push(9), b'r' => out.push(13), b'b' => out.push(8), b'f' => out.push(12), b'/' | b'\\' | b'"' => out.push(e as u16), b'u' => out.push(hex(self)?), _ => return None }
                }
                c if c < 0x20 => return None,
                _ => {
                    // A whole letter of UTF-8 at once.
                    let n = match c { 0..=0x7f => 1, 0xc0..=0xdf => 2, 0xe0..=0xef => 3, 0xf0..=0xf7 => 4, _ => return None };
                    let s = std::str::from_utf8(self.b.get(self.i - 1..self.i - 1 + n)?).ok()?;
                    out.extend(s.encode_utf16());
                    self.i += n - 1;
                }
            }
        }
        Some(J::Str(String::from_utf16_lossy(&out)))
    }
}
pub(crate) fn json(b: &[u8]) -> Option<J> { let mut r = Reader { b, i: 0, depth: 0 }; let v = r.value()?; r.ws(); (r.i == b.len()).then_some(v) }

/// GitHub's answer about the newest release.
pub fn release_of(who: &Who, b: &[u8]) -> Option<Release> {
    let j = json(b)?;
    let version = j.str("tag_name")?.trim_start_matches(['v', 'V']).to_string();
    let mut r = Release { version, notes: j.str("body").unwrap_or_default().replace("\r\n", "\n"), page: j.str("html_url").unwrap_or_default().to_string(), ..Release::default() };
    if let Some(J::List(assets)) = j.get("assets") {
        for a in assets {
            let (Some(name), Some(url)) = (a.str("name"), a.str("browser_download_url")) else { continue };
            if !download_ok(url) { continue; }
            let low = name.to_ascii_lowercase();
            if low.starts_with(&who.low()) && low.ends_with(".exe") { r.setup = Some((name.into(), url.into())); }
            if low.starts_with(&who.low()) && low.ends_with(".exe.sig") { r.sig = Some(url.into()); }
        }
    }
    // The page is shown and opened: only our own.
    if !r.page.starts_with(&format!("https://github.com/{REPO}/releases/")) { r.page = format!("https://github.com/{REPO}/releases/latest"); }
    Some(r)
}

// ---- where downloads may come from ----

/// https, a host and a path, nothing else: no other port, no name and password.
fn split(url: &str) -> Option<(&str, &str)> {
    let rest = url.strip_prefix("https://")?;
    let (host, path) = rest.split_at(rest.find('/')?);
    (!host.is_empty() && host.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'.' || c == b'-')).then_some((host, path))
}
/// Exactly https://github.com/<REPO>/releases/download/<tag>/<file>.
pub fn download_ok(url: &str) -> bool {
    let Some(("github.com", path)) = split(url) else { return false };
    let s: Vec<&str> = path[1..].split('/').collect();
    let (owner, repo) = REPO.split_once('/').unwrap();
    s.len() == 6 && s[0].eq_ignore_ascii_case(owner) && s[1].eq_ignore_ascii_case(repo) && s[2] == "releases" && s[3] == "download"
        && s[4..].iter().all(|p| !p.is_empty() && *p != "." && *p != ".." && !p.contains('%') && !p.contains('?') && !p.contains('#'))
}
/// GitHub sends downloads on to its file servers. Only those, over https.
fn hop_ok(url: &str) -> bool { split(url).is_some_and(|(h, _)| { let h = h.to_ascii_lowercase(); h == "github.com" || h == "api.github.com" || h.ends_with(".githubusercontent.com") }) }

// ---- the signature ----

fn base64(s: &str) -> Option<Vec<u8>> {
    let val = |c: u8| -> Option<u32> { Some(match c { b'A'..=b'Z' => c - b'A', b'a'..=b'z' => c - b'a' + 26, b'0'..=b'9' => c - b'0' + 52, b'+' => 62, b'/' => 63, _ => return None } as u32) };
    let s: Vec<u8> = s.bytes().filter(|c| !c.is_ascii_whitespace()).collect();
    let s = s.strip_suffix(b"==").or_else(|| s.strip_suffix(b"=")).unwrap_or(&s);
    let mut out = vec![];
    for chunk in s.chunks(4) {
        let mut n = 0u32;
        for (k, &c) in chunk.iter().enumerate() { n |= val(c)? << (18 - 6 * k); }
        let bytes = n.to_be_bytes();
        match chunk.len() { 4 => out.extend(&bytes[1..4]), 3 => out.extend(&bytes[1..3]), 2 => out.push(bytes[1]), _ => return None }
    }
    Some(out)
}
/// The name of the file the suite's key signed, if `sig` (as the release page has it) is its signature of `data`.
pub fn signed(data: &[u8], sig: &[u8]) -> Option<String> {
    let key = minisign_verify::PublicKey::decode(KEY).ok()?;
    let text = String::from_utf8(base64(std::str::from_utf8(sig).ok()?)?).ok()?;
    let s = minisign_verify::Signature::decode(&text).ok()?;
    key.verify(data, &s, false).ok()?;
    s.trusted_comment().split('\t').find_map(|p| p.strip_prefix("file:")).map(String::from)
}
/// This program's setup, newer than this one: an older one, or another file the key signed, is refused, too.
pub fn newer_setup(who: &Who, name: &str) -> bool {
    name.strip_prefix(who.setup).and_then(|v| v.strip_suffix(".exe")).is_some_and(|v| {
        v.split('.').count() == 3 && v.split('.').all(|p| !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit()) && p.parse::<u64>().is_ok())
            && parse(v) > parse(who.version)
    })
}

// ---- talking to GitHub ----

/// Why it didn't work. `Reach`: no way to GitHub. `Limit`: GitHub is asked too often just now. `Http`: GitHub's own error. `Answer`: something that can't be read.
/// `Sent`: the download led away from GitHub. `Big`: far larger than a setup. `NoSetup`: the release has none for this program, or no signature. `Unsigned`: not
/// signed by the suite's key. `NotNewer`: signed, but not this program's setup or no newer one. `Save`: the file couldn't be kept. `Open`: Windows didn't open it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Fail { Reach, Limit, Http(u32), Answer, Sent, Big, NoSetup, Unsigned, NotNewer, Save, Open }
struct H(*mut core::ffi::c_void);
impl Drop for H { fn drop(&mut self) { if !self.0.is_null() { unsafe { WinHttpCloseHandle(self.0); } } } }
fn wz(s: &str) -> Vec<u16> { s.encode_utf16().chain([0]).collect() }

/// One file from GitHub, following its hops only to GitHub.
fn get(who: &Who, url: &str, most: usize) -> Result<Vec<u8>, Fail> {
    let agent = wz(&format!("{}/{}", who.app, who.version));
    let s = H(unsafe { WinHttpOpen(agent.as_ptr(), WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, std::ptr::null(), std::ptr::null(), 0) });
    if s.0.is_null() { return Err(Fail::Reach); }
    unsafe { WinHttpSetTimeouts(s.0, 10_000, 10_000, 30_000, 30_000); }
    let mut next = url.to_string();
    for _ in 0..6 {
        if !hop_ok(&next) { return Err(Fail::Sent); }
        let (host, path) = split(&next).ok_or(Fail::Sent)?;
        let c = H(unsafe { WinHttpConnect(s.0, wz(host).as_ptr(), INTERNET_DEFAULT_HTTPS_PORT, 0) });
        if c.0.is_null() { return Err(Fail::Reach); }
        let (verb, p) = (wz("GET"), wz(path));
        let r = H(unsafe { WinHttpOpenRequest(c.0, verb.as_ptr(), p.as_ptr(), std::ptr::null(), std::ptr::null(), std::ptr::null(), WINHTTP_FLAG_SECURE) });
        if r.0.is_null() { return Err(Fail::Reach); }
        let off = WINHTTP_DISABLE_REDIRECTS;
        let headers = wz("Accept: application/vnd.github+json, application/octet-stream\r\nX-GitHub-Api-Version: 2022-11-28\r\n");
        let sent = unsafe {
            WinHttpSetOption(r.0, WINHTTP_OPTION_DISABLE_FEATURE, &off as *const u32 as _, 4) != 0
                && WinHttpSendRequest(r.0, headers.as_ptr(), u32::MAX, std::ptr::null(), 0, 0, 0) != 0
                && WinHttpReceiveResponse(r.0, std::ptr::null_mut()) != 0
        };
        if !sent { return Err(Fail::Reach); }
        let (mut code, mut n) = (0u32, 4u32);
        if unsafe { WinHttpQueryHeaders(r.0, WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER, std::ptr::null(), &mut code as *mut u32 as _, &mut n, std::ptr::null_mut()) } == 0 { return Err(Fail::Answer); }
        match code {
            200 => {}
            301 | 302 | 303 | 307 | 308 => {
                let mut b = vec![0u16; 4096];
                let mut n = (b.len() * 2) as u32;
                if unsafe { WinHttpQueryHeaders(r.0, WINHTTP_QUERY_LOCATION, std::ptr::null(), b.as_mut_ptr() as _, &mut n, std::ptr::null_mut()) } == 0 { return Err(Fail::Answer); }
                next = String::from_utf16_lossy(&b[..n as usize / 2]);
                continue;
            }
            403 | 429 => return Err(Fail::Limit),
            c => return Err(Fail::Http(c)),
        }
        let mut out = vec![];
        loop {
            let mut have = 0u32;
            if unsafe { WinHttpQueryDataAvailable(r.0, &mut have) } == 0 { return Err(Fail::Reach); }
            if have == 0 { return Ok(out); }
            if out.len() + have as usize > most { return Err(Fail::Big); }
            let at = out.len();
            out.resize(at + have as usize, 0);
            let mut got = 0u32;
            if unsafe { WinHttpReadData(r.0, out[at..].as_mut_ptr() as _, have, &mut got) } == 0 { return Err(Fail::Reach); }
            out.truncate(at + got as usize);
        }
    }
    Err(Fail::Sent)
}

/// Asks GitHub. `None`: there's no release at all.
pub fn latest(who: &Who) -> Result<Option<Release>, Fail> {
    match get(who, &format!("https://api.github.com/repos/{REPO}/releases/latest"), 1 << 20) {
        Ok(b) => release_of(who, &b).map(Some).ok_or(Fail::Answer),
        Err(Fail::Http(404)) => Ok(None),
        Err(e) => Err(e),
    }
}

/// Downloads the setup and its signature, and keeps the setup only if the suite's key signed it and it's newer. `tmp`: where the fresh folder for it is made.
pub fn fetch(who: &Who, r: &Release, tmp: &std::path::Path) -> Result<Receipt, Fail> {
    let (Some((name, url)), Some(sig)) = (&r.setup, &r.sig) else { return Err(Fail::NoSetup) };
    if !download_ok(url) || !download_ok(sig) { return Err(Fail::Sent); }
    let data = get(who, url, MOST)?; let s = get(who, sig, 4096)?; keep(who, &data, s, name, tmp)
}
fn keep(who: &Who, data: &[u8], sig: Vec<u8>, name: &str, tmp: &std::path::Path) -> Result<Receipt, Fail> {
    let file = signed(data, &sig).ok_or(Fail::Unsigned)?;
    if !newer_setup(who, &file) || !file.eq_ignore_ascii_case(name) { return Err(Fail::NotNewer); }
    let _parents = hold_dirs(tmp).map_err(|_| Fail::Save)?;
    let dir = (0..64).map(|n| tmp.join(format!("{}-update-{}-{n}", who.app.to_ascii_lowercase(), std::process::id()))).find(|p| std::fs::create_dir(p).is_ok()).ok_or(Fail::Save)?;
    let _held = hold_dirs(&dir).map_err(|_| Fail::Save)?;
    // Its own name, as signed, and nothing a page could choose.
    let to = dir.join(&file);
    use std::io::Write;
    let mut out = std::fs::File::create_new(&to).map_err(|_| Fail::Save)?;
    out.write_all(data).and_then(|_| out.sync_all()).map_err(|_| Fail::Save)?;
    drop(out);
    Ok(Receipt { who: *who, path: to, signature: sig })
}

/// Takes away the setups of earlier updates, a day after they were downloaded. Only a folder of the kind `fetch` makes, with
/// nothing in it but such a setup. One that still runs can't be removed and stays for the next time.
pub fn sweep(who: &Who, tmp: &std::path::Path, older: std::time::Duration) {
    let number = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
    let start = format!("{}-update-", who.app.to_ascii_lowercase());
    let ours = |n: &str| n.strip_prefix(start.as_str()).and_then(|s| s.split_once('-')).is_some_and(|(a, b)| number(a) && number(b));
    let setup = |n: &str| n.strip_prefix(who.setup).and_then(|s| s.strip_suffix(".exe")).is_some_and(|v| v.split('.').count() == 3 && v.split('.').all(number));
    for e in std::fs::read_dir(tmp).into_iter().flatten().flatten() {
        // A link isn't a folder here, wherever it leads.
        if !ours(&e.file_name().to_string_lossy()) || !e.file_type().is_ok_and(|t| t.is_dir()) { continue; }
        if !e.metadata().and_then(|m| m.modified()).is_ok_and(|t| t.elapsed().is_ok_and(|t| t > older)) { continue; }
        let Ok(inside) = std::fs::read_dir(e.path()) else { continue };
        let inside: Vec<_> = inside.collect();
        if inside.len() > 1 || !inside.iter().all(|f| f.as_ref().is_ok_and(|f| setup(&f.file_name().to_string_lossy()) && f.file_type().is_ok_and(|t| t.is_file()))) { continue; }
        for f in inside.into_iter().flatten() { let _ = std::fs::remove_file(f.path()); }
        // Only if it's empty now.
        let _ = std::fs::remove_dir(e.path());
    }
}
#[derive(Clone, Debug)]
pub struct Receipt { who: Who, path: PathBuf, signature: Vec<u8> }

fn hold_dirs(dir: &std::path::Path) -> std::io::Result<Vec<std::fs::File>> {
    use std::os::windows::fs::{MetadataExt, OpenOptionsExt};
    use windows_sys::Win32::Storage::FileSystem::*;
    if !dir.is_absolute() { return Err(std::io::ErrorKind::InvalidInput.into()); }
    let mut held = vec![];
    let mut path = PathBuf::new();
    for c in dir.components() {
        path.push(c);
        match c {
            std::path::Component::Prefix(_) | std::path::Component::RootDir => continue,
            std::path::Component::Normal(_) => {}
            _ => return Err(std::io::ErrorKind::InvalidInput.into()),
        }
        let f = std::fs::OpenOptions::new().access_mode(FILE_READ_ATTRIBUTES)
            .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT | FILE_FLAG_BACKUP_SEMANTICS)
            .share_mode(FILE_SHARE_READ | FILE_SHARE_WRITE).open(&path)?;
        let m = f.metadata()?;
        if !m.is_dir() || m.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
            return Err(std::io::ErrorKind::InvalidData.into());
        }
        held.push(f);
    }
    Ok(held)
}

impl Receipt {
    fn checked(&self) -> Option<(Vec<std::fs::File>, std::fs::File)> {
        use std::{io::Read, os::windows::fs::{MetadataExt, OpenOptionsExt}};
        use windows_sys::Win32::Storage::FileSystem::*;
        let parents = hold_dirs(self.path.parent()?).ok()?;
        let f = std::fs::OpenOptions::new().read(true).share_mode(FILE_SHARE_READ)
            .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT).open(&self.path).ok()?;
        let m = f.metadata().ok()?;
        if !m.is_file() || m.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0 || m.len() > MOST as u64 { return None; }
        let mut data = Vec::new();
        (&f).take(MOST as u64 + 1).read_to_end(&mut data).ok()?;
        let name = signed(&data, &self.signature)?;
        (newer_setup(&self.who, &name) && self.path.file_name()?.to_str()? == name).then_some((parents, f))
    }
    pub fn launch(&self) -> Result<(), Fail> {
        // The setup copies itself later, after a click. Until this program ends nobody can put another file in its place.
        static HELD: std::sync::Mutex<Option<(Vec<std::fs::File>, std::fs::File)>> = std::sync::Mutex::new(None);
        let held = self.checked().ok_or(Fail::Unsigned)?; *HELD.lock().unwrap_or_else(|e| e.into_inner()) = Some(held);
        std::process::Command::new(&self.path).spawn().map(|_| ()).map_err(|_| Fail::Open)
    }
}

/// Once a day at most, and only if Settings says so. `checked`: when it last asked, in seconds since 1970.
pub fn due(daily: bool, checked: u64, now: u64) -> bool { daily && (now < checked || now - checked >= 24 * 3600) }

#[cfg(test)]
#[path = "update_tests.rs"]
mod tests;

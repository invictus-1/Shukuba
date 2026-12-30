//! What is playing just now, whichever player it is: Windows knows it from the players themselves and tells everybody who asks. Nothing is written down, nothing is sent.
//! A thread of its own asks, once a second and only while it is wanted: a player that hangs holds up nobody.
use crate::signs;
use std::{sync::{atomic::{AtomicBool, Ordering::*}, mpsc, Mutex, OnceLock}, time::{Duration, Instant}};
use windows::Media::Control::*;

#[derive(Clone, PartialEq, Debug, Default)]
pub struct Song { pub title: String, pub artist: String, pub plays: bool }
impl Song { /** In one line. */ pub fn line(&self) -> String { if self.artist.is_empty() { self.title.clone() } else { format!("{}, {}", self.title, self.artist) } } }
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Do { Back, Turn, Next }
/// So long a song that stands still is shown: a page somebody left open somewhere isn't music.
const RESTS: Duration = Duration::from_secs(300);
static IS: Mutex<Option<Song>> = Mutex::new(None); static ON: AtomicBool = AtomicBool::new(false); static TO: OnceLock<mpsc::Sender<Option<Do>>> = OnceLock::new();

pub fn now() -> Option<Song> { IS.lock().unwrap_or_else(|e| e.into_inner()).clone() }
pub fn ask(d: Do) { if let Some(t) = TO.get() { let _ = t.send(Some(d)); } }
/// The switch. The thread only begins when somebody wants it.
pub fn want(on: bool) { if ON.swap(on, SeqCst) == on { return; } if !on && TO.get().is_none() { return; } let t = TO.get_or_init(|| { let (tx, rx) = mpsc::channel(); std::thread::spawn(move || listen(rx)); tx }); let _ = t.send(None); }

/// Control characters and endless names have no place in a taskbar.
fn tidy(s: &str) -> String { s.split_whitespace().collect::<Vec<_>>().join(" ").chars().filter(|c| !c.is_control()).take(120).collect() }
fn look(m: &GlobalSystemMediaTransportControlsSessionManager) -> Option<Song> {
    let s = m.GetCurrentSession().ok()?; let how = s.GetPlaybackInfo().ok()?.PlaybackStatus().ok()?; let plays = how == GlobalSystemMediaTransportControlsSessionPlaybackStatus::Playing;
    if !plays && how != GlobalSystemMediaTransportControlsSessionPlaybackStatus::Paused { return None; } let p = s.TryGetMediaPropertiesAsync().ok()?.join().ok()?; let title = tidy(&p.Title().ok()?.to_string_lossy()); (!title.is_empty()).then(|| Song { title, artist: tidy(&p.Artist().unwrap_or_default().to_string_lossy()), plays })
}
/// What is shown of it: one that stands still goes after a while. `since`: when it stopped.
fn shown(new: Option<Song>, since: &mut Option<Instant>, now: Instant) -> Option<Song> { match &new { Some(s) if !s.plays => { let t = *since.get_or_insert(now); if now.duration_since(t) >= RESTS { None } else { new } } _ => { *since = None; new } } }
fn listen(rx: mpsc::Receiver<Option<Do>>) {
    unsafe { let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED); } let mut m: Option<GlobalSystemMediaTransportControlsSessionManager> = None; let mut since = None;
    loop {
        let on = ON.load(SeqCst); if on && m.is_none() { m = GlobalSystemMediaTransportControlsSessionManager::RequestAsync().ok().and_then(|r| r.join().ok()); crate::log("music", &[m.is_some() as i64]); }
        let new = if on { shown(m.as_ref().and_then(look), &mut since, Instant::now()) } else { m = None; since = None; None };
        { let mut i = IS.lock().unwrap_or_else(|e| e.into_inner()); if *i != new { crate::log("song", &[new.is_some() as i64, new.as_ref().is_some_and(|s| s.plays) as i64]); *i = new; drop(i); signs::news(); } }
        // Without a manager it is tried again now and then. Switched off it sleeps until it is wanted.
        let d = if !on { match rx.recv() { Ok(d) => d, Err(_) => return } } else { match rx.recv_timeout(Duration::from_millis(if m.is_some() { 1000 } else { 20_000 })) { Ok(d) => d, Err(mpsc::RecvTimeoutError::Timeout) => None, Err(_) => return } };
        if let (Some(d), Some(s)) = (d, m.as_ref().and_then(|m| m.GetCurrentSession().ok())) { let r = match d { Do::Back => s.TrySkipPreviousAsync(), Do::Turn => s.TryTogglePlayPauseAsync(), Do::Next => s.TrySkipNextAsync() }; if let Ok(r) = r { let _ = r.join(); } std::thread::sleep(Duration::from_millis(120)); }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn one_that_stands_still_goes() {
        let s = |plays| Some(Song { title: "Harbour song".into(), artist: "Seven Lamps".into(), plays }); let t = Instant::now(); let mut since = None; let at = |m: u64| t + Duration::from_secs(m * 60);
        assert_eq!(shown(s(true), &mut since, t), s(true)); assert_eq!(shown(s(false), &mut since, at(1)), s(false)); assert_eq!(shown(s(false), &mut since, at(5)), s(false)); assert_eq!(shown(s(false), &mut since, at(7)), None);
        // It goes on: it is there again, and the next rest counts from its own beginning.
        assert_eq!(shown(s(true), &mut since, at(8)), s(true)); assert_eq!(shown(s(false), &mut since, at(9)), s(false)); assert_eq!(shown(None, &mut since, at(10)), None); assert!(since.is_none());
    }
    #[test]
    fn names_are_tidy() { assert_eq!(tidy("  Harbour \r\n song\t"), "Harbour song"); assert_eq!(tidy(&"a".repeat(5000)).len(), 120); assert_eq!(s("a", "").line(), "a"); assert_eq!(s("a", "b").line(), "a, b"); }
    fn s(t: &str, a: &str) -> Song { Song { title: t.into(), artist: a.into(), plays: true } }
}

//! Settings, Updates: is there a newer Kaidō? Asked on a click, and once a day while somebody uses the window, never by the copy that waits.
//! It only tells. `update.rs` does the asking and the checking and is the same file in Noren.
use super::{like::K, *};
use crate::{problem_list::Problem, problems::{note, Detail}};
use crate::{gfx::*, theme::*, update::{self, Fail, Receipt, Release, Who}};
use std::{sync::Mutex, time::Duration};

pub const WHO: Who = Who { app: "Kaido", setup: "Kaido-Setup-", version: env!("CARGO_PKG_VERSION") };
#[derive(Clone, Default)]
pub enum Up { #[default] Idle, Asking, /** Nothing newer. */ Fresh, Newer(Release), Loading(Release), Ready(Release, Receipt), Failed(Fail, Option<Release>) }
/// What a click does here.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Now { Check, Get, Setup, News, /** The licences of what is built in, as a text. */ Licences }
#[derive(Default)]
pub struct Updates { pub up: Up, /** The daily look: silent unless there is something. */ daily: bool, got: Arc<Mutex<Option<Up>>>, /** Looked at the clock last. */ seen: Option<Instant>, #[cfg(test)] pub made_up: Option<Up>, #[cfg(test)] pub asked: u32 }

fn why(f: Fail) -> String {
    match f {
        Fail::Reach => tr("GitHub couldn't be reached. Is the internet connected?").into(), Fail::Limit => tr("GitHub gets too many questions from this connection just now. Try again in an hour.").into(),
        Fail::Http(n) => fill!("GitHub answered with error {n}. Try again later.", n = n), Fail::Answer => tr("GitHub's answer couldn't be read. Try again later.").into(),
        Fail::Sent | Fail::Big | Fail::Unsigned | Fail::NotNewer => tr("What came isn't Kaidō's own setup, so it wasn't kept. Nothing was changed.").into(), Fail::NoSetup => tr("The new version has no setup for Kaidō yet. Try again later.").into(),
        Fail::Save => tr("The setup couldn't be saved. Is there room on C:?").into(), Fail::Open => tr("Windows didn't open the setup.").into(),
    }
}
const LICENCES: &str = concat!(include_str!("../LICENSE"), "\n\n", include_str!("../licenses/THIRD-PARTY.txt"));
fn asked_file() -> std::path::PathBuf { crate::bin::home().join("last look.txt") }
fn unix() -> u64 { std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs()) }

impl App {
    /// Called whenever somebody clicks or types. Once an hour it looks at the clock.
    pub(super) fn daily(&mut self) {
        if self.updates.seen.is_some_and(|t| t.elapsed().as_secs() < 3600) { return; } self.updates.seen = Some(Instant::now()); let last = std::fs::read_to_string(asked_file()).ok().and_then(|s| s.trim().parse().ok()).unwrap_or(0);
        if matches!(self.updates.up, Up::Idle | Up::Fresh | Up::Failed(..)) && update::due(like::get(K::Daily) == 0, last, unix()) { self.look_for(true); }
    }
    fn look_for(&mut self, daily: bool) { if matches!(self.updates.up, Up::Asking | Up::Loading(_)) { return; } like::write(&asked_file(), &unix().to_string()); self.updates.daily = daily; self.updates.up = Up::Asking; self.behind_window(|| match update::latest(&WHO) { Ok(Some(r)) if r.newer(&WHO) => Up::Newer(r), Ok(_) => Up::Fresh, Err(e) => Up::Failed(e, None) }); }
    /// Never on the internet in a test.
    #[cfg(test)] fn behind_window(&mut self, _: impl FnOnce() -> Up + Send + 'static) { self.updates.asked += 1; *self.updates.got.lock().unwrap() = self.updates.made_up.take(); (self.wake)(); }
    #[cfg(not(test))] fn behind_window(&mut self, f: impl FnOnce() -> Up + Send + 'static) { let (got, wake) = (self.updates.got.clone(), self.wake.clone()); std::thread::spawn(move || { let u = f(); *got.lock().unwrap() = Some(u); wake(); }); }
    pub(super) fn updated(&mut self) -> bool {
        let Some(u) = self.updates.got.lock().unwrap().take() else { return false }; let daily = std::mem::take(&mut self.updates.daily);
        // A daily look that didn't work says nothing: there may just be no internet.
        if let Up::Failed(f, r) = &u { if daily { self.updates.up = Up::Idle; return true; } let c = match f { Fail::Http(n) => Detail::System(*n as i32), _ => Detail::None }; note(if r.is_some() { Problem::UpdateGet } else { Problem::UpdateCheck }, c); }
        if let (true, Up::Newer(r)) = (daily, &u) { self.say(fill!("Kaidō {v} is there. You find it under Settings, Updates.", v = r.version), Tone::Good); } self.updates.up = u; true
    }
    pub fn newer(&self) -> bool { matches!(self.updates.up, Up::Newer(_) | Up::Loading(_) | Up::Ready(..)) }
    pub(super) fn update_act(&mut self, n: Now) {
        match (n, self.updates.up.clone()) {
            (Now::Check, _) => self.look_for(false),
            (Now::Licences, _) => { let f = crate::bin::home().join("Licences.txt"); like::write(&f, LICENCES); if let Some(f) = f.to_str() { #[cfg(not(test))] self.work.open(f.into()); let _ = f; } }
            (Now::Get, Up::Newer(r) | Up::Failed(_, Some(r))) => { self.updates.up = Up::Loading(r.clone()); self.behind_window(move || { let t = std::env::temp_dir(); update::sweep(&WHO, &t, Duration::from_secs(24 * 3600)); match update::fetch(&WHO, &r, &t) { Ok(p) => Up::Ready(r, p), Err(e) => Up::Failed(e, Some(r)) } }); }
            (Now::Setup, Up::Ready(r, p)) => if let Err(e) = p.launch() { note(Problem::UpdateGet, Detail::None); self.updates.up = Up::Failed(e, Some(r)); },
            (Now::News, Up::Newer(r) | Up::Loading(r) | Up::Ready(r, _) | Up::Failed(_, Some(r))) => self.work.web(r.page), _ => {}
        }
    }
    pub fn updates_at(&mut self, l: &mut R) {
        let sc = self.cv.scale; let px = move |v: f32| (v * sc).round() as i32; let t = l.top(px(23.0)); self.cv.text(STRONG, t, ink(), &format!("Kaidō {}", WHO.version)); let up = self.updates.up.clone();
        let says = match &up { Up::Idle => tr("Not looked yet.").into(), Up::Asking => tr("Looking…").into(), Up::Fresh => tr("This is the newest one.").into(), Up::Newer(r) => fill!("Kaidō {v} is there.", v = r.version), Up::Loading(r) => fill!("Kaidō {v} is being downloaded and checked…", v = r.version), Up::Ready(r, _) => fill!("Kaidō {v} is downloaded, and its signature is right. The setup closes Kaidō and opens it again.", v = r.version), Up::Failed(f, _) => why(*f) };
        self.lines(l, if matches!(up, Up::Failed(..)) { bad() } else if self.newer() { road() } else { muted() }, &says); l.top(px(10.0)); let mut v: Vec<(&str, Now, bool)> = vec![];
        match &up { Up::Idle | Up::Fresh | Up::Failed(_, None) => v.push((tr("Check for updates"), Now::Check, true)), Up::Asking | Up::Loading(_) => v.push((tr("Check for updates"), Now::Check, false)), Up::Newer(_) => v.push((tr("Download"), Now::Get, true)), Up::Failed(_, Some(_)) => v.push((tr("Try again"), Now::Get, true)), Up::Ready(..) => v.push((tr("Open the setup"), Now::Setup, true)) }
        if matches!(up, Up::Newer(_) | Up::Loading(_) | Up::Ready(..) | Up::Failed(_, Some(_))) { v.push((tr("What's new"), Now::News, true)); }
        let b = l.top(px(34.0)); let mut x = b.x; for (s, n, on) in v { let w = self.cv.width(BODY, s).max(self.cv.width(STRONG, s)) + px(28.0); self.button(R::new(x, b.y, w, b.h), s, Act::Update(n), self.newer() && matches!(n, Now::Get | Now::Setup), on); x += w + px(8.0); } l.top(px(16.0));
    }
    /// At the end of the page: what it is made of.
    pub fn licences_at(&mut self, l: &mut R) { let sc = self.cv.scale; let px = move |v: f32| (v * sc).round() as i32; let t = l.top(px(23.0)); self.cv.text(STRONG, t, ink(), tr("Free software")); self.lines(l, muted(), tr("Kaidō is under the GNU General Public License, version 3. What it is built with has licences of its own.")); l.top(px(8.0)); let s = tr("Licences"); let w = self.cv.width(BODY, s) + px(28.0); let b = l.top(px(34.0)); self.button(R::new(b.x, b.y, w, b.h), s, Act::Update(Now::Licences), false, true); l.top(px(10.0)); }
}

#[cfg(test)]
#[path = "updates_test.rs"]
mod tests;

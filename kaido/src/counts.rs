//! How many things lie in the folders that can be seen, for the column of the sizes. Counted behind the window, only what is on the screen,
//! and never while something is being renamed or deleted: a folder that is being read can't change its name.
use crate::{pics, work::Wake};
use std::{collections::HashMap, sync::{Arc, Condvar, Mutex}};

pub const MOST: u32 = 10_000;
#[derive(Default)] struct Shared { wants: Vec<(String, i64)>, done: Vec<(String, i64, Option<u32>)>, busy: bool, over: bool }
/// By its path: when it was changed last, and how many are in it. None inside: Windows doesn't let anybody look.
pub struct Counts { have: HashMap<String, (i64, Option<Option<u32>>)>, s: Arc<(Mutex<Shared>, Condvar)>, on: bool, wake: Wake }
impl Counts {
    pub fn new(wake: Wake) -> Counts { Counts { have: HashMap::new(), s: Arc::default(), on: false, wake } }
    /// What is known of it. A folder that was changed since is counted again, and the old number stays until then.
    pub fn get(&self, path: &str) -> Option<u32> { self.have.get(path).and_then(|h| h.1).flatten() }
    /// Only what is on the screen now, in its order. What was asked for before and is out of sight again falls away.
    pub fn wish(&mut self, v: Vec<(String, i64)>) {
        let v: Vec<(String, i64)> = v.into_iter().filter(|(p, t)| !p.starts_with(r"\\") && self.have.get(p).is_none_or(|h| h.0 != *t || h.1.is_none())).collect(); { let mut g = self.s.0.lock().unwrap(); if v.is_empty() && g.wants.is_empty() { return; } g.wants = v; g.wants.reverse(); if g.wants.is_empty() { return; } }
        if !self.on { self.on = true; let (s, w) = (self.s.clone(), self.wake.clone()); let _ = std::thread::Builder::new().name("counts".into()).spawn(move || hand(&s, &w)); } self.s.1.notify_all();
    }
    /// True if there is something new.
    pub fn take(&mut self) -> bool { let d = std::mem::take(&mut self.s.0.lock().unwrap().done); let any = !d.is_empty(); if self.have.len() > 20_000 { self.have.clear(); } for (p, t, n) in d { self.have.insert(p, (t, Some(n))); } any }
    /// Inside of a folder something can change without its own time changing.
    pub fn again(&mut self) { for h in self.have.values_mut() { h.0 = i64::MIN; } }
    pub fn busy(&self) -> bool { let s = self.s.0.lock().unwrap(); !s.wants.is_empty() || s.busy || !s.done.is_empty() }
}
impl Drop for Counts { fn drop(&mut self) { self.s.0.lock().unwrap().over = true; self.s.1.notify_all(); } }
fn hand(s: &(Mutex<Shared>, Condvar), wake: &Wake) {
    unsafe { use windows_sys::Win32::System::Threading::*; SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_BELOW_NORMAL); }
    loop {
        let (p, t) = { let mut g = s.0.lock().unwrap(); loop { if g.over { return; } if let Some(x) = g.wants.pop() { g.busy = true; break x; } g = s.1.wait(g).unwrap(); } };
        pics::begin(); let n = count(&p); pics::done(); let mut g = s.0.lock().unwrap(); g.busy = false; if let Some(n) = n { g.done.push((p, t, n)); } else { g.wants.push((p, t)); } let last = g.wants.is_empty() || g.done.len() > 15; drop(g); if last { wake(); }
    }
}
/// None: somebody needs the folder now. It is counted afterwards.
fn count(p: &str) -> Option<Option<u32>> { let Ok(d) = std::fs::read_dir(p) else { return Some(None) }; let mut n = 0; for _ in d { n += 1; if n >= MOST { break; } if n % 64 == 0 && pics::held() { return None; } } Some(Some(n)) }

#[cfg(test)]
#[test]
fn counts_what_can_be_seen() {
    let (_g, d) = crate::safe_test::ground("Counts"); for (f, n) in [("a", 3), ("b", 0)] { std::fs::create_dir(d.join(f)).unwrap(); for i in 0..n { std::fs::write(d.join(f).join(i.to_string()), "x").unwrap(); } } let p = |n: &str| d.join(n).to_str().unwrap().to_string();
    let mut c = Counts::new(Arc::new(|| {})); let calm = |c: &mut Counts| { let t = std::time::Instant::now(); while c.busy() { c.take(); assert!(t.elapsed().as_secs() < 5); std::thread::sleep(std::time::Duration::from_millis(1)); } }; c.wish(vec![(p("a"), 1), (p("b"), 1), (p("gone"), 1), (r"\\far\away".into(), 1)]); calm(&mut c); assert_eq!((c.get(&p("a")), c.get(&p("b")), c.get(&p("gone")), c.get(r"\\far\away")), (Some(3), Some(0), None, None));
    // Changed: counted again. Not changed: not looked at.
    std::fs::write(d.join("a/new"), "x").unwrap(); c.wish(vec![(p("a"), 1)]); calm(&mut c); assert_eq!(c.get(&p("a")), Some(3)); c.wish(vec![(p("a"), 2)]); assert_eq!(c.get(&p("a")), Some(3)); calm(&mut c); assert_eq!(c.get(&p("a")), Some(4));
}

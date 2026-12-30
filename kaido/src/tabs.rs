//! Several folders in one window. The one in front lives in `App` itself, the others wait here with everything that belongs to them.
use super::*;

#[derive(Default)]
pub struct Tab { pub path: String, /** The drive that its list was read from. */ card: Option<bin::Card>, before: Vec<String>, after: Vec<String>, rows: Vec<Row>, shown: Vec<u32>, by: Option<(By, bool)>, sel: HashSet<u32>, at: usize, anchor: usize, scroll: i32, ask: String, /** It was on its way there. */ next: Option<(String, Way)> }

const MOST: usize = 40;
fn same(a: &str, b: &str) -> bool { a.trim_end_matches('\\').to_lowercase() == b.trim_end_matches('\\').to_lowercase() }
impl App {
    /// Where a tab is. The one in front may be on its way.
    pub fn tab_path(&self, i: usize) -> &str { if i == self.tab { if self.path.is_empty() { self.going.as_ref().map_or("", |g| &g.0) } else { &self.path } } else { let t = &self.tabs[i]; t.next.as_ref().map_or(&t.path, |n| &n.0) } }
    fn put_away(&mut self) {
        use std::mem::take; self.named(false); self.menu = None; self.look = None; self.aimed = None; self.grip = None; self.late = None; self.ask_on = false; self.new_ticket(); self.waits = None; self.aim = None; self.wanted = None; self.pics.wish(vec![]);
        // What was found below a folder isn't kept, only the folder.
        if self.deep.take().is_some() { self.ask.clear(); self.bare(); } let next = self.going.take().filter(|g| g.1 != Way::Same);
        self.tabs[self.tab] = Tab { path: take(&mut self.path), card: self.card.take(), before: take(&mut self.before), after: take(&mut self.after), rows: take(&mut self.rows), shown: take(&mut self.shown), by: Some((self.by, self.down)), sel: take(&mut self.sel), at: self.at, anchor: self.anchor, scroll: self.scroll, ask: take(&mut self.ask), next };
    }
    fn take_out(&mut self, i: usize) {
        let t = std::mem::take(&mut self.tabs[i]); self.tab = i; self.path = t.path; self.card = t.card; self.before = t.before; self.after = t.after; self.rows = t.rows; self.shown = t.shown; if let Some((b, d)) = t.by { self.by = b; self.down = d; } self.sel = t.sel; self.at = t.at; self.anchor = t.anchor; self.scroll = t.scroll; self.ask = t.ask;
        self.dress_folder(); self.cols = 1; self.page = Page::Folder; self.title = true; self.hot = None; match t.next { Some((p, w)) => self.look(&p, w), None => self.again() }
    }
    /// What another program's window can be brought to: this folder, the other tabs, and where one was just before.
    pub fn open_folders(&self) -> Vec<String> { crate::savebar::once(std::iter::once(self.tab).chain((0..self.tabs.len()).filter(|i| *i != self.tab)).map(|i| self.tab_path(i).to_string()).chain(self.before.iter().rev().cloned())) }
    pub fn to_tab(&mut self, i: usize) { if i >= self.tabs.len() { return; } if i == self.tab { self.page = Page::Folder; return; } self.put_away(); self.take_out(i); }
    /// Opens a folder in a tab beside this one, in front or behind.
    pub fn new_tab(&mut self, p: &str, front: bool) {
        if self.tabs.len() >= MOST { return self.say(fill!("{n} tabs are open. Close one first.", n = MOST), Tone::Plain); } let i = if front { self.tab + 1 } else { self.tabs.len() }; self.tabs.insert(i, Tab { path: p.into(), by: Some((self.by, self.down)), ..Tab::default() });
        if front { self.to_tab(i); }
    }
    pub fn close_tab(&mut self, i: usize) {
        if self.tabs.len() < 2 && self.both() { return self.half_closed(); } if self.tabs.len() < 2 || i >= self.tabs.len() { return; } self.gone.push(self.tab_path(i).to_string()); if self.gone.len() > 20 { self.gone.remove(0); }
        if i == self.tab { self.put_away(); self.tabs.remove(i); self.take_out(i.min(self.tabs.len() - 1)); } else { self.tabs.remove(i); if i < self.tab { self.tab -= 1; } }
    }
    /// The folders that are open, the one in front marked, for the next start.
    pub fn open_now(&mut self) -> String { let mut s = self.marked('>', ' '); if self.pair.on { s += &self.over_there(|a| a.marked('}', '|')).unwrap_or_default(); } s }
    fn marked(&self, front: char, other: char) -> String { (0..self.tabs.len()).map(|i| format!("{}{}\n", if i == self.tab { front } else { other }, self.tab_path(i))).filter(|l| l.len() > 2).collect() }
    /// Opens the folders of last time. Only what is still there, and nothing that would have to be waited for. False: none of them is.
    pub fn as_before(&mut self, s: &str) -> bool {
        let of = |front: char, other: char| -> Vec<(bool, &str)> { s.lines().filter(|l| l.starts_with([front, other])).filter_map(|l| Some((l.starts_with(front), l.get(1..)?))).filter(|(_, p)| !p.starts_with(r"\\") && std::path::Path::new(p).is_dir()).take(MOST).collect() };
        if !self.open_these(&of('>', ' ')) { return false; } let v = of('}', '|'); if let Some(p) = v.first() { self.next_to(p.1); self.over_there(|a| a.open_these(&v)); } true
    }
    fn open_these(&mut self, v: &[(bool, &str)]) -> bool { let Some(first) = v.first() else { return false }; self.go(first.1); for p in &v[1..] { self.new_tab(p.1, false); } if let Some(i) = v.iter().position(|p| p.0) { self.to_tab(i); } true }
    pub fn tab_back(&mut self) { if let Some(p) = self.gone.pop() { self.new_tab(&p, true); } }
    /// A folder from outside: its own tab, unless it is open already. An empty window just goes there.
    pub fn visit(&mut self, p: &str) {
        // Open in the other half already, and not in this one.
        let open = |a: &App| (0..a.tabs.len()).any(|i| same(a.tab_path(i), p)); if self.pair.on && !open(self) && self.over_there(|a| open(a)) == Some(true) { self.turn(); } self.visit_here(p);
    }
    pub(super) fn visit_here(&mut self, p: &str) {
        // The one in front counts by where it is going, not by what it is leaving.
        let way = self.going.as_ref().filter(|g| g.1 != Way::Same).map(|g| g.0.clone()); if way.as_ref().is_some_and(|w| same(w, p)) { self.page = Page::Folder; return; }
        match (0..self.tabs.len()).find(|i| (*i != self.tab || way.is_none()) && same(self.tab_path(*i), p)) { Some(i) if i != self.tab => self.to_tab(i), Some(_) => { self.page = Page::Folder; self.again(); } None if self.path.is_empty() && way.is_none() || like::get(K::From) == 1 => self.go(p), None => self.new_tab(p, true) }
    }
    /// The middle button: opens something behind, closes a tab.
    pub fn middle(&mut self, x: i32, y: i32) {
        if self.question.is_some() || self.props.is_some() || self.look.is_some() { return; } self.touch(x, y);
        match self.under(x, y) { Some(Act::Tab(i) | Act::NoTab(i)) => self.close_tab(i), Some(Act::Go(p)) => self.new_tab(&p, false), Some(Act::Row(i)) if self.page == Page::Folder => if let Some(p) = self.shown.get(i).map(|r| &self.rows[*r as usize]).filter(|r| r.dir() && !r.odd).map(|r| join(&self.path, &r.name)) { self.new_tab(&p, false); }, _ => {} }
    }
}

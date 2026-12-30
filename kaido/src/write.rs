//! A line of text that somebody writes in: a new name, the path, the fields for many names. Marking with the mouse or with Shift, copying,
//! cutting and pasting work in all of them. Also when a click on a name means that it should be changed.
use super::*;
use crate::gfx::BODY;
use std::cell::Cell;

/// What is being written. Marked is what lies between `from` and `at`, where the next letter goes.
pub struct Naming { pub old: String, pub text: Vec<char>, pub at: usize, pub from: usize, /** How far a long text is moved to the left. It only moves when the place for the next letter would leave the field. */ pub roll: Cell<i32> }
impl Naming {
    /// Marked from the beginning up to `at`.
    pub fn marked(old: &str, text: &str, at: usize) -> Naming { Naming { old: old.into(), text: text.chars().collect(), at, from: 0, roll: Cell::new(0) } }
    pub fn plain(text: &str) -> Naming { let n = text.chars().count(); Naming { from: n, ..Naming::marked("", text, n) } }
    pub fn span(&self) -> (usize, usize) { (self.at.min(self.from), self.at.max(self.from)) }
    pub fn some(&self) -> bool { self.at != self.from }
    pub fn all(&mut self) { self.from = 0; self.at = self.text.len(); }
    pub fn go(&mut self, to: usize, mark: bool) { self.at = to.min(self.text.len()); if !mark { self.from = self.at; } }
    /// Takes out what is marked.
    fn cut(&mut self) { let (a, b) = self.span(); self.text.drain(a..b); self.go(a, false); }
    pub fn put(&mut self, c: char, most: usize) { self.cut(); if self.text.len() < most { self.text.insert(self.at, c); self.go(self.at + 1, false); } }
    /// The beginning of the word before a place, and the end of the one after it.
    fn before(&self, at: usize) -> usize { let w = |i: usize| self.text[i].is_alphanumeric(); let mut i = at; while i > 0 && !w(i - 1) { i -= 1; } while i > 0 && w(i - 1) { i -= 1; } i }
    fn after(&self, at: usize) -> usize { let w = |i: usize| self.text[i].is_alphanumeric(); let n = self.text.len(); let mut i = at; while i < n && !w(i) { i += 1; } while i < n && w(i) { i += 1; } i }
    /// Marks the word at this place, or what stands between two.
    pub fn word(&mut self, at: usize) { let n = self.text.len(); if n == 0 { return; } let at = at.min(n - 1); let w = |i: usize| self.text[i].is_alphanumeric(); let (mut a, mut b) = (at, at + 1); while a > 0 && w(a - 1) == w(at) { a -= 1; } while b < n && w(b) == w(at) { b += 1; } self.from = a; self.at = b; }
}
/// The keys of every line of text. Says what is to be copied: what is marked, or all of it.
pub fn edit(n: &mut Naming, k: Key, m: Mods) -> Option<String> {
    let (a, b) = n.span(); let some = a != b;
    match k {
        Key::Letter('A') if m.ctrl => n.all(),
        Key::Letter(c @ ('C' | 'X')) if m.ctrl && !m.shift && !m.alt => { let s: String = if some { n.text[a..b].iter().collect() } else { n.text.iter().collect() }; if s.is_empty() { return None; } if c == 'X' { if !some { n.all(); } n.cut(); } return Some(s); }
        Key::Left => { let to = if m.ctrl { n.before(n.at) } else if some && !m.shift { a } else { n.at.saturating_sub(1) }; n.go(to, m.shift); }
        Key::Right => { let to = if m.ctrl { n.after(n.at) } else if some && !m.shift { b } else { n.at + 1 }; n.go(to, m.shift); }
        Key::Home => n.go(0, m.shift), Key::End => n.go(usize::MAX, m.shift),
        Key::Back => { if !some { let to = if m.ctrl { n.before(n.at) } else { n.at.saturating_sub(1) }; n.go(to, true); } n.cut(); }
        Key::Delete => { if !some { let to = if m.ctrl { n.after(n.at) } else { n.at + 1 }; n.go(to, true); } n.cut(); }
        _ => {}
    } None
}

/// A click on a name that was chosen already changes it, but only once it is clear that it wasn't the first half of a double click.
#[derive(Default)]
pub struct Tapped { /** Pressed on it. */ down: Option<String>, /** Let go, and since when. */ since: Option<(Instant, String)>, /** The click that brought the window to the front is no more than that. */ pub woken: Option<Instant> }

impl App {
    /// The letter nearest to a place, `far` from where the text begins.
    fn letter_at(&mut self, s: &[char], far: i32) -> usize { let w = |a: &mut App, i: usize| a.cv.width(BODY, &s[..i].iter().collect::<String>()); let (mut a, mut b) = (0, s.len()); while a < b { let i = (a + b) / 2; if (w(self, i) + w(self, i + 1)) / 2 <= far { a = i + 1; } else { b = i; } } a }
    /// The text under the mouse, if somebody is writing in it, and where it begins.
    fn text_at(&self, x: i32, y: i32) -> bool {
        if self.question.is_some() || self.menu.is_some() || self.props.is_some() || self.look.is_some() || self.palette.is_some() { return false; }
        match self.under(x, y) { Some(Act::Nothing) => self.page == Page::Folder && self.naming.is_some() && self.name_box.is_some_and(|b| b.0.has(x, y)), Some(Act::Address) => self.address.is_some() && !self.hints.at_all.has(x, y), Some(Act::Box(i)) => self.page == Page::Names && self.many.as_ref().is_some_and(|m| m.on == i as usize), _ => false }
    }
    pub fn on_text(&self, x: i32, y: i32) -> bool { self.writing || !self.is_there(x, y) && self.text_at(x, y) }
    fn written(&mut self) -> Option<(&mut Naming, i32)> { if self.page == Page::Names { return self.many.as_mut().map(|m| { let x = m.starts[m.on]; (&mut m.fields[m.on], x) }); } if let Some(n) = &mut self.address { return Some((n, self.address_x)); } let x = self.name_box?.1; self.naming.as_mut().map(|n| (n, x)) }
    /// The mouse goes down in a text: the next letter goes there, Shift marks up to there, twice takes the word. True if it was that.
    pub(super) fn write_from(&mut self, x: i32, y: i32, shift: bool, twice: bool) -> bool {
        if !self.text_at(x, y) { return false; } let at = self.write_at(x); if let Some((n, _)) = self.written() { if twice { n.word(at); } else { n.go(at, shift); } } self.writing = !twice; self.ring = None; true
    }
    fn write_at(&mut self, x: i32) -> usize { let Some((s, from)) = self.written().map(|(n, x)| (n.text.clone(), x)) else { return 0 }; self.letter_at(&s, x - from) }
    pub(super) fn write_to(&mut self, x: i32) { let at = self.write_at(x); if let Some((n, _)) = self.written() { n.go(at, true); } }
    /// Text for Windows' clipboard. As in every other program nothing is said about it, unless it is a whole path.
    pub(super) fn take_text(&mut self, s: Option<String>, path: bool) { if s.is_some() { self.copy = s; self.a_path = path; self.a_text = !path; } }

    fn on_label(&self, i: usize, x: i32, y: i32) -> bool { self.labels.iter().any(|n| n.0 == i && n.1.has(x, y)) }
    /// Whether a double click here is meant for the name.
    pub(super) fn renames(&self, i: usize, x: i32, y: i32) -> bool { like::get(K::Name) == 1 && self.page == Page::Folder && !self.below() && self.on_label(i, x, y) }
    /// The mouse goes down. `plain`: once, without a key.
    pub(super) fn tap_from(&mut self, x: i32, y: i32, plain: bool) {
        self.tapped.since = None; self.tapped.down = None; let woken = self.tapped.woken.take().is_some_and(|t| t.elapsed().as_millis() < 300);
        if !plain || woken || like::get(K::Open) == 1 || self.page != Page::Folder || self.below() || self.sel.len() != 1 || !self.at_rest() || self.is_there(x, y) { return; }
        if let Some(Act::Row(i)) = self.under(x, y) { if let Some(id) = self.shown.get(i).filter(|r| self.sel.contains(r)) { if self.on_label(i, x, y) { self.tapped.down = Some(self.rows[*id as usize].name.clone()); } } }
    }
    fn at_rest(&self) -> bool { self.naming.is_none() && self.address.is_none() && self.question.is_none() && self.menu.is_none() && self.props.is_none() && self.look.is_none() && self.palette.is_none() }
    pub(super) fn tap_ends(&mut self) { if let Some(n) = self.tapped.down.take() { self.tapped.since = Some((Instant::now(), n)); } }
    /// Something else came: a key, the wheel, or it is being dragged.
    pub(super) fn no_tap(&mut self) { self.tapped.down = None; self.tapped.since = None; }
    /// Long enough alone. True if the name can be changed now.
    pub(super) fn tap_counts(&mut self) -> bool {
        let long = unsafe { windows_sys::Win32::UI::Input::KeyboardAndMouse::GetDoubleClickTime() } as u128; if self.tapped.since.as_ref().is_none_or(|s| s.0.elapsed().as_millis() <= long) { return false; }
        let n = self.tapped.since.take().unwrap().1; let same = self.page == Page::Folder && !self.below() && self.at_rest() && self.sel.len() == 1 && self.sel.iter().next().and_then(|i| self.rows.get(*i as usize)).is_some_and(|r| r.name == n); if same { self.name(); } same && self.naming.is_some()
    }
}

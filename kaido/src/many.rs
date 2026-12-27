//! New names for many things at once. Every new name is seen before anything happens, and what can't be is said beside it.
//! In the pattern, signs that Windows forbids in names stand for something: `*` for the old name, `?` for a digit, `<date>` for the day.
use super::*;
use crate::{draw::*, gfx::*, path, theme::*};

/// What one gets, and what speaks against it.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Not { Fine, /** It is called that already. */ Same, /** Two would be called that. */ Twice, /** Something else is. */ Taken, /** Windows can't have it. */ Bad }
#[derive(Clone)]
pub struct Old { pub name: String, pub dir: bool, pub time: i64, pub size: u64 }
#[derive(Clone, PartialEq, Debug)]
pub struct Rules { pub find: String, pub put: String, pub shape: String, pub from: u64, /** 0 as they are, 1 small, 2 large, 3 every word begins large. */ pub letters: u8 }
impl Default for Rules { fn default() -> Rules { Rules { find: String::new(), put: String::new(), shape: "*".into(), from: 1, letters: 0 } } }

fn low(c: char) -> char { c.to_lowercase().next().unwrap_or(c) }
/// Without looking at large and small letters.
fn swapped(s: &str, find: &str, put: &str) -> String {
    if find.is_empty() { return s.into(); } let (v, f): (Vec<char>, Vec<char>) = (s.chars().collect(), find.chars().map(low).collect()); let mut o = String::new(); let mut i = 0;
    while i < v.len() { if v.len() - i >= f.len() && v[i..i + f.len()].iter().zip(&f).all(|(a, b)| low(*a) == *b) { o += put; i += f.len(); } else { o.push(v[i]); i += 1; } } o
}
fn shaped(shape: &str, stem: &str, n: u64, date: &str) -> String {
    let mut o = String::new(); let mut rest = shape; while let Some(c) = rest.chars().next() {
        if c == '*' { o += stem; rest = &rest[1..]; } else if c == '?' { let k = rest.chars().take_while(|c| *c == '?').count(); o += &format!("{n:0k$}"); rest = &rest[k..]; } else if rest.get(..6).is_some_and(|d| d.eq_ignore_ascii_case("<date>")) { o += date; rest = &rest[6..]; } else { o.push(c); rest = &rest[c.len_utf8()..]; } } o
}
fn lettered(s: String, how: u8) -> String { match how { 1 => s.to_lowercase(), 2 => s.to_uppercase(), 3 => { let mut o = String::new(); let mut new = true; for c in s.chars() { if new && c.is_alphanumeric() { o.extend(c.to_uppercase()); } else { o.extend(c.to_lowercase()); } new = !(c.is_alphanumeric() || c == '\'' || c == '’'); } o } _ => s } }
/// Every new name. `there`: what else lies in the folder, in small letters. The ending of a file stays.
pub fn made(v: &[Old], r: &Rules, there: &HashSet<String>) -> Vec<(String, Not)> {
    let mut o: Vec<(String, Not)> = v.iter().enumerate().map(|(i, x)| {
        let (stem, end) = if x.dir { (&x.name[..], "") } else { x.name.char_indices().rfind(|c| c.1 == '.').filter(|c| c.0 > 0).map_or((&x.name[..], ""), |c| x.name.split_at(c.0)) };
        let n = format!("{}{end}", lettered(shaped(&r.shape, &swapped(stem, &r.find, &r.put), r.from + i as u64, &list::date(x.time)), r.letters).trim()); let not = if n == x.name { Not::Same } else if !good(&n) || n == end { Not::Bad } else { Not::Fine }; (n, not)
    }).collect();
    let mut seen: HashMap<String, usize> = HashMap::new(); let mut twice = vec![]; for (i, x) in o.iter().enumerate() { let l = x.0.to_lowercase(); if there.contains(&l) { twice.push((i, Not::Taken)); } else if let Some(j) = seen.insert(l, i) { twice.push((i, Not::Twice)); twice.push((j, Not::Twice)); } }
    for (i, n) in twice { if matches!(o[i].1, Not::Fine) { o[i].1 = n; } } o
}

/// The page: what is to be renamed, the four fields, and what comes out.
pub struct Many { dir: String, old: Vec<Old>, there: HashSet<String>, fields: [Naming; 4], on: usize, letters: u8, pub out: Vec<(String, Not)>, starts: [i32; 4], pub fine: usize, pub wrong: usize }
const BUTTONS: [Act; 9] = [Act::Token("*"), Act::Token("??"), Act::Token("<date>"), Act::Letters(0), Act::Letters(1), Act::Letters(2), Act::Letters(3), Act::NoMany, Act::DoMany];
fn typed(s: &str) -> Naming { let text: Vec<char> = s.chars().collect(); Naming { old: String::new(), at: text.len(), all: !text.is_empty(), text } }
impl Many {
    pub fn rules(&self) -> Rules { let s = |i: usize| self.fields[i].text.iter().collect::<String>(); Rules { find: s(0), put: s(1), shape: s(2), from: s(3).trim().parse().unwrap_or(1), letters: self.letters } }
    fn again(&mut self) { self.out = made(&self.old, &self.rules(), &self.there); self.fine = self.out.iter().filter(|o| o.1 == Not::Fine).count(); self.wrong = self.out.iter().filter(|o| !matches!(o.1, Not::Fine | Not::Same)).count(); }
    fn put(&mut self, s: &str) { let digits = self.on == 3; let n = &mut self.fields[self.on]; for c in s.chars().filter(|c| !c.is_control() && (!digits || c.is_ascii_digit())) { if n.all { n.text.drain(..n.at); n.at = 0; n.all = false; } if n.text.len() < if digits { 9 } else { 255 } { n.text.insert(n.at, c); n.at += 1; } } self.again(); }
}

impl App {
    /// Several are chosen: all of them get new names on a page of its own.
    pub(super) fn many_names(&mut self) {
        if self.below() { return self.say(tr(FIRST), Tone::Plain); } let (mut old, mut there) = (vec![], HashSet::new());
        // In the order of the list, so that the numbers run as one sees them.
        for i in &self.shown { if self.sel.contains(i) { let r = &self.rows[*i as usize]; if r.odd { return self.say(tr("Its name isn't proper text. This trial version can't change it."), Tone::Bad); } if let Err(w) = bin::may(&join(&self.path, &r.name)) { return self.say(fill!("“{a}”: {why}", a = r.name, why = why(w)), Tone::Bad); } old.push(Old { name: r.name.clone(), dir: r.dir(), time: r.time, size: r.size }); } }
        for (i, r) in self.rows.iter().enumerate() { if !self.sel.contains(&(i as u32)) || old.is_empty() { there.insert(r.low.clone()); } } if old.len() < 2 { return; }
        // Chosen, but not shown: it stays what it is, and its name is taken.
        if old.len() < self.sel.len() { let v: HashSet<&String> = old.iter().map(|o| &o.name).collect(); for i in &self.sel { let r = &self.rows[*i as usize]; if !v.contains(&r.name) { there.insert(r.low.clone()); } } }
        let mut m = Many { dir: self.path.clone(), old, there, fields: [typed(""), typed(""), typed("*"), typed("1")], on: 0, letters: 0, out: vec![], starts: [0; 4], fine: 0, wrong: 0 }; m.again(); m.fields[2].all = false; self.said = None; self.ask_on = false; self.bin_scroll = 0; self.ring = None; self.many = Some(m); self.page = Page::Names;
    }
    pub(super) fn many_act(&mut self, a: Act) {
        let mouse = self.mouse.0; let Some(m) = &mut self.many else { return };
        match a {
            Act::Box(i) => { let i = i as usize; if m.on == i { let s = m.fields[i].text.clone(); let far = mouse - m.starts[i]; let at = if far <= 0 { 0 } else { (0..s.len()).find(|k| self.cv.width(BODY, &s[..=*k].iter().collect::<String>()) > far + self.cv.px(3.0)).unwrap_or(s.len()) }; let n = &mut m.fields[i]; n.at = at; n.all = false; } else { m.on = i; let n = &mut m.fields[i]; n.at = n.text.len(); n.all = n.at > 0 && i != 2; } }
            Act::Token(s) => { m.on = 2; m.fields[2].all = false; m.put(s); } Act::Letters(k) => { m.letters = k; m.again(); }
            Act::NoMany => { self.many = None; self.page = Page::Folder; }
            Act::DoMany => {
                if m.wrong > 0 || m.fine == 0 { return; } let v: Vec<(Item, String)> = m.old.iter().zip(&m.out).filter(|x| x.1.1 == Not::Fine).map(|(o, n)| (Item { name: o.name.clone(), dir: o.dir, size: o.size }, n.0.clone())).collect(); let d = m.dir.clone();
                self.many = None; self.page = Page::Folder; self.work.give(Do::Shift { from: d.clone(), to: d, v, undo: false });
            } _ => {}
        }
    }
    pub(super) fn many_letter(&mut self, c: char) { self.ring = None; if let Some(m) = &mut self.many { m.put(c.encode_utf8(&mut [0; 4])); } }
    pub(super) fn many_paste(&mut self, s: &str) { if let Some(m) = &mut self.many { m.put(s.trim().lines().next().unwrap_or("")); } }
    pub(super) fn many_key(&mut self, k: Key, mo: Mods) {
        let ring = self.ring.clone(); let Some(m) = &mut self.many else { self.page = Page::Folder; return };
        match k {
            Key::Escape => return self.many_act(Act::NoMany), Key::Enter => { if self.ring_press() { return; } return self.many_act(Act::DoMany); }
            // Through the four fields, then through the buttons, then round.
            Key::Tab => { let n = 4 + BUTTONS.len(); let now = ring.and_then(|r| BUTTONS.iter().position(|b| *b == r)).map_or(m.on, |i| i + 4); let to = (now + if mo.shift { n - 1 } else { 1 }) % n; if to < 4 { self.ring = None; m.on = to; let f = &mut m.fields[to]; f.at = f.text.len(); f.all = f.at > 0 && to != 2; } else { self.ring = Some(BUTTONS[to - 4].clone()); } return; }
            Key::Up | Key::Down | Key::PageUp | Key::PageDown => return self.wheel(match k { Key::Up => 1, Key::Down => -1, Key::PageUp => 9, _ => -9 }), _ => self.ring = None }
        let Some(m) = &mut self.many else { return }; let n = &mut m.fields[m.on]; let was = std::mem::replace(&mut n.all, false); let end = n.text.len();
        match k { Key::Letter('A') if mo.ctrl => { n.at = end; n.all = end > 0; } Key::Letter('C') if mo.ctrl => { self.copy = Some(n.text.iter().collect()); self.a_path = true; n.all = was; }
            Key::Left => n.at = if was { 0 } else { n.at.saturating_sub(1) }, Key::Right => if !was { n.at = (n.at + 1).min(end) }, Key::Home => n.at = 0, Key::End => n.at = end,
            Key::Back => if was { n.text.drain(..n.at); n.at = 0; } else if n.at > 0 { n.at -= 1; n.text.remove(n.at); }, Key::Delete => if was { n.text.drain(..n.at); n.at = 0; } else if n.at < end { n.text.remove(n.at); }, _ => n.all = was }
        if let Some(m) = &mut self.many { m.again(); }
    }
    /// Which field the keys are for.
    pub fn many_on(&self) -> Option<Act> { self.many.as_ref().map(|m| Act::Box(m.on as u8)) }
    pub fn many_text(&self, i: u8) -> Option<String> { self.many.as_ref().map(|m| m.fields[i as usize & 3].text.iter().collect()) }
    pub fn many_write(&mut self, i: u8, s: &str) { if let Some(m) = &mut self.many { m.on = i as usize & 3; m.fields[m.on] = typed(""); m.put(s); } }
    pub const FIELDS: [&'static str; 4] = [key("Find in the names||renaming many"), key("Put this instead||renaming many"), key("New name||renaming many: the pattern"), key("Numbers from||renaming many: the first number")];

    pub fn names_in(&mut self, mut r: R) {
        let Some(mut m) = self.many.take() else { return }; let sc = self.cv.scale; let px = move |v: f32| (v * sc).round() as i32; let pad = px(18.0); r.lead(pad); r.w -= pad; r.top(px(14.0));
        // Two and two. In a wide window all four beside each other.
        let g = px(12.0); let few = px(120.0); let wide = r.w > px(840.0); let rows: &[&[usize]] = if wide { &[&[0, 1, 2, 3]] } else { &[&[0, 1], &[2, 3]] };
        for line in rows { let mut l = r.top(px(62.0)); let small = line.contains(&3); let n = line.len() as i32 - small as i32; let w = (l.w - g * (line.len() as i32 - 1) - if small { few } else { 0 }) / n;
            for i in *line { let mut b = l.lead(if *i == 3 { few } else { w }); l.lead(g); self.cv.text(CAPTION, b.top(px(20.0)), muted(), tr(App::FIELDS[*i])); b.h = px(34.0); let hot = self.hit(b, Act::Box(*i as u8));
                if m.on == *i && self.ring.is_none() { let n = Naming { old: String::new(), text: m.fields[*i].text.clone(), ..m.fields[*i] }; m.starts[*i] = self.field(&n, b); } else { self.cv.boxed(b, 5.0, bg(), if hot { rim() } else { line_() }, 1.0); let q = b.inset(px(6.0)); let s: String = m.fields[*i].text.iter().collect(); self.cv.text(BODY, R::new(q.x, b.y, q.w, b.h), ink(), &s); } } }
        let mut c = R::new(r.x, r.y + px(2.0), r.w, r.h); let y = c.y; let on = m.letters;
        // In a very small window the names themselves need the room.
        let small = r.h < px(260.0); if !small { self.chips(&mut c, vec![(tr("Old name||renaming many: a button that puts it into the pattern").into(), Act::Token("*"), false), (tr("Number||renaming many: a button that puts it into the pattern").into(), Act::Token("??"), false), (tr("Date||renaming many: a button that puts it into the pattern").into(), Act::Token("<date>"), false)]); }
        let v: Vec<(String, Act, bool)> = [key("Letters as they are"), key("small letters"), key("LARGE LETTERS"), key("Every Word Large")].iter().enumerate().map(|(i, s)| (tr(s).to_string(), Act::Letters(i as u8), on == i as u8)).collect(); let need = v.iter().map(|v| self.cv.width(BODY, &v.0) + px(32.0)).sum::<i32>();
        if small { c.y = y; } else if need + px(330.0) < r.w { c = R::new(r.right() - need + px(6.0), y, need, r.h); } else { c.top(px(8.0)); } if !small { self.chips(&mut c, v); } r.top(c.y - r.y + px(12.0));
        // Below: what happens, and the two buttons.
        let mut f = r.foot(px(56.0)); self.cv.fill(R::new(f.x, f.y, f.w, 1), line_()); f.w -= px(4.0); let bh = px(34.0); let by = f.y + (f.h - bh) / 2; let can = m.fine > 0 && m.wrong == 0;
        for (s, a, main, on) in [(if m.fine > 0 { count!("Rename {n} things", m.fine) } else { tr("Rename").into() }, Act::DoMany, true, can), (tr("Cancel").to_string(), Act::NoMany, false, true)] { let w = self.cv.width(BODY, &s) + px(28.0); self.button(R::new(f.right() - w, by, w, bh), &s, a, main, on); f.w -= w + px(8.0); }
        let (s, col) = if m.wrong > 0 { (count!("{n} names can't be like that. Nothing is renamed until they can.", m.wrong), bad()) } else if m.fine == 0 { (tr("Nothing changes yet.").to_string(), muted()) } else { (tr("The endings stay. Ctrl + Z takes it back.").to_string(), muted()) }; let h = self.cv.words_h(CAPTION, f.w, 17.0, &s); self.cv.words(CAPTION, R::new(f.x, f.y + ((f.h - h) / 2).max(0), f.w, f.h), col, 17.0, &s);
        // The names, old and new.
        self.cv.fill(R::new(r.x, r.y, r.w, 1), line_()); r.top(px(6.0)); r.w += pad - px(4.0); let row = px(28.0); let fit = r.h / row; let n = m.old.len(); let from = self.groove(r, fit, n as i32); let old = self.cv.clip(r); let half = (r.w - px(60.0)) / 2;
        for k in 0..=fit { let i = (from + k) as usize; if i >= n { break; } let (o, (new, not)) = (&m.old[i], &m.out[i]); let y = r.y + k * row; let sort = if o.dir { list::Sort::Folder } else { list::kind_of(&o.name.to_lowercase()) }; let s = px(16.0);
            self.emblem(&o.name.to_lowercase(), None, sort, R::new(r.x, y + (row - s) / 2, s, s), tone(sort), false); self.cv.text(BODY, R::new(r.x + px(26.0), y, half - px(26.0), row), muted(), &o.name); let a = px(12.0); self.cv.icon(path::RIGHT, r.x + half + px(6.0), y + (row - a) / 2, a, if *not == Not::Fine { road() } else { faint() });
            let q = R::new(r.x + half + px(30.0), y, half, row); let why = match not { Not::Fine | Not::Same => "", Not::Twice => tr("two would be called that"), Not::Taken => tr("something else is called that"), Not::Bad => tr("Windows doesn't allow it") };
            if why.is_empty() { self.cv.text(BODY, q, if *not == Not::Fine { ink() } else { faint() }, new); } else { let w = self.cv.width(CAPTION, why).min(q.w * 2 / 3); self.cv.text(BODY, R::new(q.x, q.y, q.w - w - px(10.0), q.h), bad(), if new.is_empty() { "…" } else { new }); self.cv.text_r(CAPTION, q, bad(), why); } }
        self.cv.unclip(old); self.many = Some(m);
    }
}
fn line_() -> u32 { crate::theme::line() }

#[cfg(test)]
#[test]
fn names_after_a_pattern() {
    let v: Vec<Old> = [("IMG_0012.JPG", false), ("img_0013.jpg", false), ("Holiday.IMG", true), (".hidden", false), ("no ending", false)].map(|(n, d)| Old { name: n.into(), dir: d, time: list::from_unix(1_798_365_600), size: 0 }).to_vec(); let none = HashSet::new();
    let go = |f: &str, p: &str, s: &str, from: u64, l: u8| made(&v, &Rules { find: f.into(), put: p.into(), shape: s.into(), from, letters: l }, &none).into_iter().map(|x| x.0).collect::<Vec<_>>();
    assert_eq!(go("", "", "*", 1, 0), v.iter().map(|o| o.name.clone()).collect::<Vec<_>>()); assert!(made(&v, &Rules::default(), &none).iter().all(|x| x.1 == Not::Same));
    assert_eq!(go("img", "Harbour", "*", 1, 0), ["Harbour_0012.JPG", "Harbour_0013.jpg", "Holiday.Harbour", ".hidden", "no ending"]); assert_eq!(go("", "", "Boat ???", 9, 0), ["Boat 009.JPG", "Boat 010.jpg", "Boat 011", "Boat 012", "Boat 013"]);
    assert_eq!(go("", "", "<Date> *", 1, 3)[0], "2026-12-27 Img_0012.JPG"); assert_eq!(go("", "", "*", 1, 2)[1], "IMG_0013.jpg"); assert_eq!(go("_", "", "*", 1, 1)[0], "img0012.JPG"); assert_eq!(lettered("the captain's OLD boat".into(), 3), "The Captain's Old Boat"); assert_eq!(swapped("ÄÖ äö", "äö", "x"), "x x");
    // What can't be: twice, taken, not allowed, nothing left.
    let is = |s: &str, t: &[&str]| made(&v, &Rules { shape: s.into(), ..Rules::default() }, &t.iter().map(|t| t.to_string()).collect()).into_iter().map(|x| x.1).collect::<Vec<_>>();
    assert_eq!(is("Boat", &[]), [Not::Twice, Not::Twice, Not::Twice, Not::Twice, Not::Twice]); assert_eq!(is("Boat ?", &["boat 2.jpg"])[..3], [Not::Fine, Not::Taken, Not::Fine]); assert_eq!(is("a:*", &[]), [Not::Bad; 5]); assert_eq!(is("", &[]), [Not::Bad; 5]);
}

//! The menu of the right button. The first card has what Kaidō and our own apps do, and is there at once. What other programs add comes from
//! the helper (`others`) a moment later: behind "Show more", the last line, or on a card of its own beside it, as somebody likes it. So nothing moves under the mouse.
use super::*;
use crate::{gfx::{BODY, CAPTION}, kin, like, others::{Ask, Entry, Pic, Said, WITH}, path, theme::*};
use std::time::Duration;

/// What only goes with one kind of file: a program with the rights of an administrator, a picture of a disc as a drive, a picture behind the desktop, the place a shortcut leads to.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Deed { Admin, Mount, Paper, Leads, /** In the Start menu or on the taskbar of Noren, or off it. */ Pin(crate::pins::Place, bool) }
fn deeds(end: &str, p: &str) -> Vec<Line> { let admin = || line(tr("Run as administrator"), Act::Deed(Deed::Admin), "", path::LOCK); match end {
    "exe" | "bat" | "cmd" => vec![admin()],
    // A shortcut to a program is one as well. Only what stands in it is read, the place it leads to isn't asked.
    "lnk" => { let mut v = vec![line(tr("Go where it leads||a shortcut"), Act::Deed(Deed::Leads), "", path::SHORTCUT)]; if crate::setup::leads_to(std::path::Path::new(p)).is_some_and(|t| t.rsplit_once('.').is_some_and(|e| ["exe", "bat", "cmd"].iter().any(|x| e.1.eq_ignore_ascii_case(x)))) { v.insert(0, admin()); } v }
    "jpg" | "jpeg" | "png" | "bmp" => vec![line(tr("Use as desktop background"), Act::Deed(Deed::Paper), "", path::DESK)], "iso" | "img" => vec![line(tr("Open as a drive||a picture of a disc"), Act::Deed(Deed::Mount), "", path::PIE)], _ => vec![] } }
/// Those of ours for this kind of file: who opens it stands right below "Open", Shoko in a part of its own. What it does with an archive stands there at once, the rest behind its name.
fn kins(v: Vec<kin::Kin>, ours: &mut Vec<String>, there: Option<String>) -> (Vec<Line>, Vec<Line>) {
    let (mut top, mut own) = (vec![], vec![]);
    for k in v.into_iter().filter(|k| !unwanted(k.name)) {
        let face = Face::Exe(k.exe.clone()); let one = |w: kin::Way| line(w.words.clone(), Act::Way(w), "", "").face(face.clone()); ours.push(k.words.clone()); ours.push(k.name.into());
        if k.name != "Shoko" { let l = one(k.ways[0].clone()); if k.name == "Saihai" || k.name == "Shimatsu" && !k.ways[0].args.starts_with("--watch") { own.push(l); } else { top.push(l); } continue; }
        let un = k.unpacks(); let into = there.as_deref().and_then(|t| kin::into(&k, t)); let (first, rest): (Vec<_>, Vec<_>) = k.ways.into_iter().partition(|w| w.args.starts_with("--extract")); own.extend(first.into_iter().chain(into.filter(|_| un)).map(one));
        if !rest.is_empty() { own.push(line(if un { tr("More with Shoko") } else { tr("Compress") }, Act::Nothing, "", "").more(More::Here(rest.into_iter().map(|w| line(w.words.clone(), Act::Way(w), "", "")).collect())).face(face.clone())); }
    } if let Some(l) = own.first_mut() { l.gap = true; } (top, own)
}
/// Programs are more often started than installed, so only what is called like it. The others still have the line among all programs.
fn like_a_setup(name: &str) -> bool { ["setup", "install", "update"].iter().any(|w| name.contains(w)) && !name.contains("uninst") }
/// The names of ours that nobody wants to see, so that Windows doesn't bring them back.
const NAMES: [&str; 3] = ["Zakki", "Shoko", "Saihai"];
/// What stands before the words.
#[derive(Clone)]
pub enum Face { None, Own(&'static str), Exe(String), Pic(Arc<Pic>) }
/// A menu behind a line.
#[derive(Clone)]
pub enum More { Here(Vec<Line>), /** One of another program, asked for when it is opened. */ Asked(u32) }
#[derive(Clone)]
pub struct Line { pub words: String, pub act: Act, pub key: &'static str, pub face: Face, pub more: Option<More>, /** A thin line above it. */ pub gap: bool, pub off: bool, pub on: bool, /** One of the row at the top: a picture with its word below. */ pub small: bool }
#[derive(Default)]
pub struct Card { pub lines: Vec<Line>, /** The card and the line it belongs to. */ pub from: Option<(usize, usize)>, /** The number it was asked for by, as long as nothing came. */ waits: Option<u32>, pub at: R, rows: Vec<R>, /** How far it is rolled, and could be. */ roll: i32, most: i32, /** The keyboard moved: its line has to be seen. */ show: Option<usize> }
/// `card`: where the keyboard is.
pub struct Menu { pub x: i32, pub y: i32, pub cards: Vec<Card>, pub card: usize, /** Those of other programs, and the names of our own that are there already. */ side: Option<usize>, ours: Vec<String>, hover: Option<((usize, usize), Instant)>, /** What was typed into it a moment ago. */ typed: Option<(String, Instant)> }

/// The line that leads to all other programs.
const ALL: u32 = u32::MAX;
/// As long as another program may take, before the menu goes without it.
const PATIENCE: Duration = Duration::from_secs(5);

pub(crate) fn line(words: impl Into<String>, act: Act, key: &'static str, icon: &'static str) -> Line { Line { words: words.into(), act, key, face: if icon.is_empty() { Face::None } else { Face::Own(icon) }, more: None, gap: false, off: false, on: false, small: false } }
impl Line { pub(super) fn gap(mut self) -> Line { self.gap = true; self } fn small(mut self) -> Line { self.small = true; self } pub(super) fn on(mut self, on: bool) -> Line { self.on = on; self } pub(super) fn more(mut self, m: More) -> Line { self.more = Some(m); self } fn face(mut self, f: Face) -> Line { self.face = f; self } }
/// Lines of another program. What Kaidō has itself is left out, by the name each has inside Windows and not by its words.
fn theirs(v: &[Entry], ours: &[String], top: bool) -> Vec<Line> {
    const OWN: [&str; 32] = ["open", "opennew", "opennewwindow", "opennewprocess", "opennewtab", "opencontaining", "explore", "cut", "copy", "paste", "delete", "rename", "properties", "link", "openas", "openaswith", "copyaspath", "copypath", "kaido", "undo", "redo", "refresh", "newfolder", "newmenu", "new", "view", "arrange", "groupby", "sortby", "select", "windows.modernshare", "windows.copyaspath"];
    let mut o: Vec<Line> = vec![]; let mut gap = false;
    for e in v {
        if e.line { gap = !o.is_empty(); continue; } let low = e.verb.to_lowercase(); if top && (OWN.contains(&low.as_str()) || ours.iter().any(|w| w.eq_ignore_ascii_case(&e.words) || w.eq_ignore_ascii_case(&e.verb))) { continue; }
        if top { like::saw(&e.words); if !like::wanted(&e.words) { continue; } }
        let mut l = line(e.words.clone(), Act::Other(e.id), "", ""); l.gap = std::mem::take(&mut gap); l.off = e.off; l.on = e.on; if let Some(p) = &e.pic { l.face = Face::Pic(p.clone()); } l.more = e.more.map(More::Asked); o.push(l);
    } o
}

impl Menu {
    pub(super) fn new(x: i32, y: i32, lines: Vec<Line>) -> Menu { Menu { x, y, cards: vec![Card { lines, ..Default::default() }], card: 0, side: None, ours: vec![], hover: None, typed: None } }
    /// What a click on that line does.
    pub fn act(&self, c: usize, i: usize) -> Option<Act> { let l = self.cards.get(c)?.lines.get(i)?; Some(if l.off { Act::Nothing } else if l.more.is_some() { Act::Fold(c, i) } else { l.act.clone() }) }
    /// What other programs add has come, for the card behind "Show more". It may be open already.
    fn more_came(&mut self, l: Vec<Line>) { let l = if l.is_empty() { vec![nothing()] } else { l }; if let Some(x) = self.cards[0].lines.iter_mut().find(|l| matches!(l.more, Some(More::Asked(ALL)))) { x.more = Some(More::Here(l.clone())); } if let Some(c) = self.cards.iter_mut().find(|c| c.waits == Some(ALL)) { c.waits = None; c.lines = l; } }
    /// The cards that opened from others stand at the end, each from the one before it.
    fn opened(&self, c: usize, i: usize) -> Option<usize> { self.cards.iter().position(|k| k.from == Some((c, i))) }
    /// Leaves open only what leads to this card, and what hangs on this line of it.
    fn keep(&mut self, c: usize, i: Option<usize>) -> bool { let mut way = vec![c]; while let Some((p, _)) = self.cards[*way.last().unwrap()].from { way.push(p); } let n = self.cards.len(); if let Some(k) = (0..n).find(|k| self.cards[*k].from.is_some_and(|f| !way.contains(k) && (f.0 != c || Some(f.1) != i) )) { let mut k = k; while k < self.cards.len() { if self.cards[k].from.is_some() { self.cards.truncate(k); } k += 1; } } if self.card >= self.cards.len() { self.card = c; } n != self.cards.len() }
    fn under(&self, x: i32, y: i32) -> Option<(usize, usize)> { let c = self.cards.iter().rposition(|k| k.at.has(x, y))?; let k = &self.cards[c]; if !k.at.has(x, y) { return None; } k.rows.iter().position(|r| r.has(x, y)).map(|i| (c, i)) }
    /// One of its cards lies on this.
    pub fn covers(&self, r: R) -> bool { self.cards.iter().any(|c| { let b = c.at.and(r); b.w > 0 && b.h > 0 }) }
    #[cfg(test)] pub fn items(&self) -> &[Line] { &self.cards[0].lines }
}

impl App {
    /// The one thing the menu is about.
    pub fn target(&self) -> Option<String> { if self.page == Page::Find { return self.picked().map(|p| p.0); } let v = self.chosen(); match v[..] { [r] if self.page == Page::Folder && !r.odd => Some(join(&self.path, &r.name)), _ => None } }
    /// The button went down: whoever has to be asked gets ready.
    pub fn menu_soon(&mut self) { if matches!(self.page, Page::Folder | Page::Find) { let _ = self.work.others.send(Ask::Warm); } kin::offered(&self.wake); }

    pub fn context(&mut self, x: i32, y: i32) { self.hover_off(); self.menu_at = None;
        if self.question.is_some() || self.props.is_some() || self.look.is_some() || self.palette.is_some() { return; }
        // On the menu it is like the other button. Beside it, it is about what lies there.
        if self.menu.is_some() { if !matches!(self.under(x, y), Some(Act::Shut) | None) { return self.press(x, y, Mods::default(), false); } self.menu = None; self.draw(self.cv.w, self.cv.h); } self.touch(x, y);
        if let Some(v) = self.side_menu(x, y) { self.named(false); self.menu = Some(Menu::new(x, y, v)); return; }
        let v = match (self.page, self.under(x, y)) {
            (_, Some(Act::Go(p))) => { self.named(false); let mut v = vec![line(tr("Open"), Act::Go(p.clone()), "", path::OPEN), line(tr("Open in a new tab"), Act::NewTab(p.clone()), "Middle button", path::TAB), line(tr("Open on the other side"), Act::Beside(p.clone()), "", path::TWO), line(tr("Search in it"), Act::Find(Some(p.clone())), "", path::SEARCH).gap(), line(tr("What takes up the space"), Act::Space(p.clone()), "", path::PIE), line(tr("Find duplicates"), Act::Twins(p.clone()), "", path::COPY)]; for (i, l) in self.side_lines(x, y, Some(&p)).into_iter().enumerate() { v.push(if i == 0 { l.gap() } else { l }); } self.menu = Some(Menu::new(x, y, v)); return self.ask_others(split(&p)); }
            (Page::Folder, Some(Act::Head(_) | Act::Rim(_))) => self.column_lines(),
            (_, Some(Act::Tab(i) | Act::NoTab(i))) => { let mut v = vec![line(tr("Close this tab"), Act::NoTab(i), if i == self.tab { "Ctrl + W" } else { "Middle button" }, path::CLOSE), line(tr("The same folder again"), Act::NewTab(self.tab_path(i).into()), "", path::TAB)]; if self.tabs.len() < 2 { v.remove(0); } v }
            (Page::Space, on) => { let b = match on { Some(Act::Spot(i)) => self.space.as_ref().and_then(|s| s.list.get(i).copied()), Some(Act::Map) => self.on_map(x, y).map(|i| self.space.as_ref().unwrap().map[i].bit), _ => None }; let Some(b) = b else { return }; self.pick(Some(b)); let mut v = vec![]; if let Bit::Dir(i) = b { v.push(line(tr("Look into it"), Act::Into(i), "Enter", path::PIE)); if let Some(p) = self.spot_path(b) { v.push(line(tr("Find duplicates"), Act::Twins(p), "", path::COPY)); } } v.push(line(tr("Go to its folder"), Act::Where, "", path::FOLDER)); if !matches!(b, Bit::Rest(_)) { v.push(line(tr("Properties"), Act::Props, "Alt + Enter", path::INFO)); } v }
            (Page::Twins, Some(Act::Twin(i))) => { let Some(p) = self.twin(i).map(|o| o.path.clone()) else { return }; if let Some(t) = &mut self.twins { t.at = i; } vec![line(tr("Open"), Act::Run(p), "", path::OPEN), line(tr("Go to its folder"), Act::Where, "Ctrl + Enter", path::FOLDER)] }
            (Page::Find, Some(Act::Row(i))) => { self.spotted(i); let Some((p, dir, _)) = self.picked() else { return }; return self.about_one(x, y, &p, dir); }
            (Page::Folder, on) => {
                self.named(false); self.ask_on = false;
                if let Some(Act::Row(i)) = on { if self.shown.get(i).is_some_and(|r| !self.sel.contains(r)) { self.choose(i, Mods::default()); } } else { self.sel.clear(); }
                if self.sel.is_empty() { return self.about_here(x, y); } if let [r] = self.chosen()[..] { if !r.odd { let (p, dir) = (join(&self.path, &r.name), r.dir()); return self.about_one(x, y, &p, dir); } } return self.about_many(x, y); }
            _ => return };
        self.menu = Some(Menu::new(x, y, v));
    }
    /// The row at the top. Kaidō touches nothing that is only listed from the folders below.
    fn hands(&self) -> Vec<Line> { if self.page != Page::Folder || self.below() { return vec![]; } let mut v = vec![line(tr("Cut||short, below a picture"), Act::Cut, "", path::CUT), line(tr("Copy"), Act::Copy, "", path::COPY)]; v.push(line(tr("Rename"), Act::Rename, "", path::PEN)); v.push(line(tr("Delete"), Act::Delete, "", path::TRASH)); v.into_iter().map(Line::small).collect() }
    /// The menu of one file or folder.
    fn about_one(&mut self, x: i32, y: i32, p: &str, dir: bool) {
        let mut v = self.hands(); let here = self.page == Page::Folder && !self.below(); let link = here && self.chosen().first().is_some_and(|r| r.link); let name = last(p).to_lowercase(); let end = name.rsplit_once('.').filter(|e| !e.0.is_empty() && !dir).map_or("", |e| e.1).to_string(); v.push(line(tr("Open"), Act::Open, "Enter", path::OPEN));
        let mut ours: Vec<String> = NAMES.map(String::from).to_vec(); let (top, own) = kins(kin::all(&end, if dir { list::Sort::Folder } else { list::sort_of(&end) }).into_iter().filter(|k| k.name != "Shimatsu" || end != "exe" || like_a_setup(&name)).collect(), &mut ours, self.over_to().map(String::from)); v.extend(top); if !dir { v.extend(deeds(&end, p)); } if crate::pins::fits(&end) { if let Some(r) = crate::pins::now(p) { v.extend(crate::pins::lines(r, &mut ours)); } }
        if dir { v.push(line(tr("Open in a new tab"), Act::NewTab(p.into()), "Middle button", path::TAB)); v.push(line(tr("Open on the other side"), Act::Beside(p.into()), "", path::TWO)); } else { v.push(line(tr("Open with"), Act::OpenWith, "", path::GRID).more(More::Asked(WITH))); }
        v.extend(own);
        if self.page == Page::Folder { v.push(line(tr("Quick look"), Act::Look, "Space", path::PICTURE).gap()); } if !here { let l = line(tr("Go to its folder"), Act::Where, if self.page == Page::Find { "Ctrl + Enter" } else { "" }, path::FOLDER); v.push(if self.page == Page::Find { l.gap() } else { l }); }
        if dir && !link { v.push(line(tr("What takes up the space"), Act::Space(p.into()), "", path::PIE)); v.push(line(tr("Find duplicates"), Act::Twins(p.into()), "", path::COPY)); } if dir { v.extend(self.side_lines(-1, -1, Some(p))); } if dir && self.page == Page::Folder { v.push(line(tr("Open a terminal here"), Act::Terminal, "", path::PROMPT)); if here && self.can_paste() { v.push(line(self.cut_words(), Act::Paste, "Ctrl + V", path::PASTE)); } }
        if here { v.extend(self.across_lines()); }
        v.push(line(tr("Copy the path"), Act::CopyPath, "Ctrl + Shift + C", path::LINK).gap()); if here { v.push(line(tr("Create a shortcut"), Act::Shortcut, "", path::SHORTCUT)); } v.push(line(tr("Properties"), Act::Props, "Alt + Enter", path::INFO));
        self.menu = Some(Menu { ours, ..Menu::new(x, y, v) }); self.ask_others(split(p));
    }
    /// With a folder beside this one, both ways there.
    fn across_lines(&self) -> Vec<Line> { if self.over_to().is_none() { return vec![]; } vec![line(tr("Copy to the other side"), Act::Across(true), "", path::COPY).gap(), line(tr("Move to the other side"), Act::Across(false), "", path::RIGHT)] }
    fn about_many(&mut self, x: i32, y: i32) {
        let mut v = self.hands(); let mut ours: Vec<String> = NAMES.map(String::from).to_vec(); let c = self.chosen(); if !c.iter().any(|r| r.odd) && c.len() <= 5000 { let e: Vec<Option<String>> = c.iter().map(|r| (!r.dir()).then(|| last(&r.name).to_lowercase().rsplit_once('.').filter(|e| !e.0.is_empty()).map_or(String::new(), |e| e.1.into()))).collect(); let (top, own) = kins(kin::several(&e), &mut ours, self.over_to().map(String::from)); v.extend(top); v.extend(own); }
        if !self.below() { v.extend(self.across_lines()); } v.push(line(tr("Copy the path"), Act::CopyPath, "Ctrl + Shift + C", path::LINK).gap()); v.push(line(tr("Properties"), Act::Props, "Alt + Enter", path::INFO)); if self.can_paste() { v.push(line(self.cut_words(), Act::Paste, "Ctrl + V", path::PASTE)); } self.menu = Some(Menu { ours, ..Menu::new(x, y, v) });
        // Windows only answers for things that lie in the same folder.
        let c = self.chosen(); if c.iter().any(|r| r.odd) || c.len() > 5000 { return; } let all: Vec<(String, String)> = c.iter().map(|r| split(&join(&self.path, &r.name))).map(|(f, mut n)| (f, n.pop().unwrap_or_default())).collect(); let f = all[0].0.clone(); if all.iter().all(|a| a.0 == f) { self.ask_others((f, all.into_iter().map(|a| a.1).collect())); }
    }
    /// By the four that everybody knows, and by the others that are shown.
    fn sort_lines(&self, way: &'static str) -> Vec<Line> { columns::ALL.iter().filter(|a| a.4 || self.columns.has(a.0) || self.by == a.0).map(|a| { let on = self.by == a.0; line(tr(a.2), Act::Head(a.0), "", if on { way } else { "" }).on(on) }).collect() }
    /// The menu of the folder itself, on its empty space.
    fn about_here(&mut self, x: i32, y: i32) {
        if self.below() || self.path.is_empty() { return; } let p = self.path.clone(); let mut v = vec![];
        v.push(line(tr("View||menu"), Act::Nothing, "", path::GRID).more(More::Here(self.view_menu())));
        let way = if self.down { path::DOWN } else { path::UP }; v.push(line(tr("Sort by"), Act::Nothing, "", path::SORT).more(More::Here(self.sort_lines(way)))); v.push(line(tr("Refresh"), Act::Refresh, "F5 / Ctrl + R", path::AGAIN));
        if self.can_paste() { v.push(line(self.cut_words(), Act::Paste, "Ctrl + V", path::PASTE).gap()); } if let Some(u) = self.undo_words() { let l = line(u, Act::Undo, "Ctrl + Z", path::UNDO); v.push(if self.can_paste() { l } else { l.gap() }); }
        v.push(line(tr("New folder"), Act::NewFolder, "Ctrl + Shift + N", path::FOLDER).gap()); let new: Vec<Line> = kin::offered(&self.wake).iter().map(|b| { let icon = match list::sort_of(&b.end) { list::Sort::Picture => path::PICTURE, list::Sort::Code => path::CODE, _ => path::NOTE }; line(b.words.clone(), Act::Blank(b.clone()), "", icon) }).collect(); if !new.is_empty() { v.push(line(tr("New file"), Act::Nothing, "", path::PLUS).more(More::Here(new))); }
        v.push(line(tr("Search from here"), Act::Find(Some(p.clone())), "", path::SEARCH).gap()); v.push(line(tr("What takes up the space here"), Act::Space(p.clone()), "", path::PIE)); v.push(line(tr("Find duplicates here"), Act::Twins(p.clone()), "", path::COPY)); v.push(line(tr("Open a terminal here"), Act::Terminal, "", path::PROMPT)); v.extend(self.side_lines(-1, -1, Some(&p))); v.push(line(tr("Copy the path"), Act::CopyPath, "Ctrl + Shift + C", path::LINK).gap()); v.push(line(tr("Show this folder in Explorer"), Act::Explorer, "", path::OPEN)); v.push(line(tr("Properties"), Act::Props, "Alt + Enter", path::INFO));
        self.menu = Some(Menu::new(x, y, v)); self.ask_others((p, vec![]));
    }

    // ---- what other programs add ----

    fn ask_others(&mut self, (folder, names): (String, Vec<String>)) {
        if let Some(m) = &mut self.menu { if m.ours.is_empty() { m.ours = NAMES.into_iter().filter(|n| unwanted(n)).map(String::from).collect(); } if like::get(K::Others) == 0 { m.cards[0].lines.push(line(tr("Show more"), Act::Nothing, "", path::MORE).more(More::Asked(ALL)).gap()); m.side = Some(0); } let l = line(tr("Windows' own menu"), Act::Whole, "", path::NINE); m.cards[0].lines.push(if m.side.is_some() { l } else { l.gap() }); }
        if self.others_since.is_some_and(|t| t.elapsed() > PATIENCE) { let _ = self.work.others.send(Ask::Drop); } self.asked_others = self.asked_others.wrapping_add(1); self.others_since = Some(Instant::now());
        #[cfg(not(test))] let all = unsafe { windows_sys::Win32::UI::Input::KeyboardAndMouse::GetKeyState(0x10) } < 0; #[cfg(test)] let all = false; let _ = self.work.others.send(Ask::Menu { ticket: self.asked_others, folder, names, all });
    }
    /// It took too long. The menu goes on without them.
    pub fn others_late(&mut self) -> bool { if self.others_since.is_some_and(|t| t.elapsed() > PATIENCE) { let _ = self.work.others.send(Ask::Drop); self.others(Said::Lost); true } else { false } }
    pub fn others(&mut self, s: Said) { match s {
        Said::Menu { ticket, of, v } => { if ticket != self.asked_others { return; } self.others_since = None; let Some(m) = &mut self.menu else { return };
            match of { None => { let l = theirs(&v, &m.ours, true); if m.side == Some(0) { m.more_came(l); } else if !l.is_empty() && like::get(K::Others) == 1 { self.beside(l); } } Some(k) => { if let Some(c) = m.cards.iter_mut().find(|c| c.waits == Some(k)) { c.waits = None; c.lines = theirs(&v, &[], false); if k == WITH { let n = c.lines.is_empty(); let l = line(tr("Another program …"), Act::OpenWith, "", path::SEARCH); c.lines.push(if n { l } else { l.gap() }); } else if c.lines.is_empty() { c.lines = vec![nothing()]; } } } } }
        // Whatever it did, the folder may look different.
        Said::Done(_, r) => { if crate::others::failed(r) { crate::problems::note(Problem::Others, crate::problems::Detail::System(r)); self.say(tr("The other program couldn't do that."), Tone::Bad); } self.again(); }
        Said::Lost => { self.others_since = None; if let Some(m) = &mut self.menu { if m.cards[0].lines.iter().any(|l| matches!(l.more, Some(More::Asked(ALL)))) { m.more_came(vec![]); } for c in &mut m.cards { if let Some(k) = c.waits.take() { c.lines = vec![if k == WITH { line(tr("Another program …"), Act::OpenWith, "", path::SEARCH) } else { nothing() }]; } } } } } }
    /// Their card stands beside the first one. In a window too narrow for both it opens from one more line at the end.
    fn beside(&mut self, l: Vec<Line>) {
        let w = self.card_wide(&l); let room = self.menu_room(); let px = self.cv.px(6.0); let Some(m) = &mut self.menu else { return }; let a = m.cards[0].at; if m.side.is_some() { return; }
        if a.w > 0 && a.right() + px + w > room.right() && a.x - px - w < room.x { let v = &mut m.cards[0].lines; /* Windows' own menu stays the last line. */ let i = v.len() - v.last().is_some_and(|l| matches!(l.act, Act::Whole)) as usize; v.insert(i, line(tr("Show more"), Act::Nothing, "", path::MORE).more(More::Here(l)).gap()); if let Some(l) = v.get_mut(i + 1) { l.gap = false; } m.side = Some(0); return; }
        // The first of those that opened from others come after it.
        for c in &mut m.cards { if let Some(f) = &mut c.from { if f.0 >= 1 { f.0 += 1; } } } if m.card >= 1 { m.card += 1; } m.cards.insert(1, Card { lines: l, ..Default::default() }); m.side = Some(1); if let Some(h) = &mut m.hover { if h.0.0 >= 1 { h.0.0 += 1; } }
    }
    pub(super) fn other(&mut self, id: u32, m: Mods) { let _ = self.work.others.send(Ask::Do { ticket: self.asked_others, id, shift: m.shift, ctrl: m.ctrl }); }
    /// Windows makes it, beside the file.
    pub(super) fn shortcut(&mut self) { let _ = self.work.others.send(Ask::DoNamed(self.asked_others, "link")); }

    // ---- opening, closing, the mouse and the keys ----

    /// Clicks that stay in the menu. A click on a line that opens another one opens or closes that.
    pub(super) fn menu_took(&mut self, a: &Act) -> bool { let Some(m) = &mut self.menu else { return false }; match a { Act::Nothing => true, Act::Fold(c, i) => { if m.opened(*c, *i).is_some() { m.keep(*c, None); } else { self.unfold(*c, *i); } true } _ => false } }
    fn unfold(&mut self, c: usize, i: usize) -> bool {
        let Some(m) = &mut self.menu else { return false }; m.keep(c, Some(i)); if m.opened(c, i).is_some() { return false; } let Some(l) = m.cards.get(c).and_then(|k| k.lines.get(i)).filter(|l| !l.off) else { return false }; let from = Some((c, i));
        match l.more.clone() { None => return false, Some(More::Here(lines)) => m.cards.push(Card { lines, from, ..Default::default() }), Some(More::Asked(k)) => { m.cards.push(Card { lines: vec![Line { off: true, ..line(tr("Looking …"), Act::Nothing, "", "") }], from, waits: Some(k), ..Default::default() }); /* That one was asked for when the menu opened. */ if k != ALL { let _ = self.work.others.send(Ask::More(self.asked_others, k)); self.others_since.get_or_insert(Instant::now()); } if cfg!(test) { return true; } } } true
    }
    /// The mouse rests on a line: its menu opens, and others close. None: there is no menu any more.
    pub fn menu_settles(&mut self) -> Option<bool> {
        let (x, y) = self.mouse; let m = self.menu.as_mut()?; let on = m.under(x, y); let Some(on) = on else { m.hover = None; return Some(false) }; if m.hover.map(|h| h.0) != Some(on) { m.hover = Some((on, Instant::now())); return Some(false); }
        // On the way to an open one the mouse crosses other lines. It gets a little more time for that.
        let open = m.cards.iter().any(|c| c.from.is_some_and(|f| f != on)) ; if m.hover.unwrap().1.elapsed() < Duration::from_millis(if open { 260 } else { 110 }) { return Some(false); } Some(self.unfold(on.0, on.1) | self.menu.as_mut().unwrap().keep(on.0, Some(on.1)))
    }
    /// The wheel on a menu that is longer than the window.
    pub(super) fn menu_rolls(&mut self, rows: i32) -> bool { let (x, y) = self.mouse; let step = self.cv.px(32.0); let Some(m) = &mut self.menu else { return false }; if let Some(c) = m.cards.iter_mut().rev().find(|c| c.at.has(x, y)) { c.roll = (c.roll - rows * step).clamp(0, c.most); } true }
    /// True if the key was for the menu.
    pub fn in_menu(&mut self, k: Key) -> bool {
        let Some(m) = &mut self.menu else { return false }; let c = m.card.min(m.cards.len() - 1); m.card = c; let v = &m.cards[c].lines; let n = v.len(); if n == 0 { return false; } let at = self.menu_at; let small = v.iter().filter(|l| l.small).count(); let next = |i: usize, by: usize| { let mut i = i; for _ in 0..n { i = (i + by) % n; if !v[i].off { return i; } } i };
        let to = match k {
            Key::Down => match at { None => 0, Some(i) if i < small && small < n => small, Some(i) => next(i, 1) }, Key::Up => match at { None => next(0, n - 1), Some(i) if i < small => n - 1, Some(i) if i == small && small > 0 => 0, Some(i) => next(i, n - 1) }, Key::Home => 0, Key::End => n - 1,
            Key::Right if at.is_some_and(|i| i + 1 < small) => at.unwrap() + 1, Key::Left if at.is_some_and(|i| i > 0 && i < small) => at.unwrap() - 1,
            // Into the menu behind a line, or over to those of other programs, and back.
            Key::Right => { if let Some(i) = at.filter(|i| v[*i].more.is_some()) { self.into_card(c, i); } else if c == 0 && m.side == Some(1) { m.keep(0, None); m.card = 1; self.menu_at = Some(0); } return true; }
            Key::Left | Key::Escape if m.cards[c].from.is_some() => { let (p, i) = m.cards[c].from.unwrap(); m.cards.truncate(c); m.card = p; self.menu_at = Some(i); return true; }
            Key::Left => { if m.side == Some(1) && c == 1 { m.card = 0; self.menu_at = Some(small.min(m.cards[0].lines.len() - 1)); } return true; }
            Key::Enter => { let Some(a) = at.and_then(|i| m.act(c, i)) else { return false }; if let Act::Fold(c, i) = a { self.into_card(c, i); } else { self.act(a, Mods::default()); } return true; } _ => return false };
        self.menu_at = Some(to); m.cards[c].show = Some(to); true
    }
    fn into_card(&mut self, c: usize, i: usize) { self.unfold(c, i); if let Some(m) = &mut self.menu { if let Some(k) = m.opened(c, i) { m.card = k; self.menu_at = Some(0); } } }
    /// A letter goes to the next line that begins with it.
    pub(super) fn menu_letter(&mut self, c: char) -> bool { let Some(m) = &mut self.menu else { return false }; let k = m.card.min(m.cards.len() - 1); let v = &m.cards[k].lines; let n = v.len(); let low: String = c.to_lowercase().collect();
        // Letters one after the other are one word: "prop". The same letter again goes to the next one.
        let old = m.typed.take().filter(|t| t.1.elapsed().as_millis() < 1200).map_or(String::new(), |t| t.0); let word = if old == low { low.clone() } else { format!("{old}{low}") }; let from = self.menu_at.map_or(0, |i| if word.chars().count() > 1 { i } else { i + 1 });
        let find = |w: &str| { let at = |i: usize, how: u8| { let l = v[i].words.to_lowercase(); !v[i].off && match how { 0 => l.starts_with(w), 1 => l.match_indices(w).any(|m| l[..m.0].ends_with(|c: char| !c.is_alphanumeric())), _ => w.chars().count() > 1 && l.contains(w) } }; (0..3).find_map(|how| (0..n).map(|i| (from + i) % n).find(|i| at(*i, how))) };
        // It fits nothing any more: maybe a new word began.
        let (i, word) = match find(&word) { Some(i) => (Some(i), word), None => (find(&low), low.clone()) }; m.typed = Some((word, Instant::now())); if let Some(i) = i { self.menu_at = Some(i); m.cards[k].show = Some(i); } true }

    // ---- how it looks ----

    /// As far as a menu may go: the screen, or the window where no screen is known.
    fn menu_room(&self) -> R { self.desk.unwrap_or_else(|| self.cv.full()) }
    fn card_wide(&mut self, v: &[Line]) -> i32 {
        let (most, side) = (self.cv.px(430.0), self.cv.px(6.0)); let row: i32 = v.iter().filter(|l| l.small).map(|l| self.cv.width(CAPTION, &l.words).max(self.cv.px(34.0)) + self.cv.px(16.0)).max().unwrap_or(0) * v.iter().filter(|l| l.small).count() as i32;
        let w = v.iter().filter(|l| !l.small).map(|l| self.cv.width(BODY, &l.words) + if l.key.is_empty() { 0 } else { self.cv.width(CAPTION, &words::keys(l.key)) + self.cv.px(26.0) } + if l.more.is_some() { self.cv.px(24.0) } else { 0 }).max().unwrap_or(0) + self.cv.px(64.0); w.max(row + side * 2).clamp(self.cv.px(150.0), most)
    }
    pub(crate) fn menu_in(&mut self) {
        let Some(mut m) = self.menu.take() else { return }; let full = self.cv.full(); let own = self.desk.is_some(); let room = self.menu_room(); self.hits.clear(); if let Some(t) = &mut self.cv.told { t.clear(); } self.hits.push((full, Act::Shut)); let px = |s: &App, v: f32| s.cv.px(v);
        let (e, side, row, sep, top) = (if own { 0 } else { px(self, 8.0) }, px(self, 6.0), px(self, 32.0), px(self, 9.0), px(self, 54.0));
        for c in 0..m.cards.len() {
            let lines = std::mem::take(&mut m.cards[c].lines); let w = self.card_wide(&lines).min(room.w - e * 2); let small = lines.iter().filter(|l| l.small).count() as i32; let all = side * 2 + if small > 0 { top } else { 0 } + lines.iter().enumerate().filter(|(_, l)| !l.small).map(|(i, l)| row + if l.gap && i > 0 { sep } else { 0 }).sum::<i32>(); let h = all.min(room.h - e * 2);
            let (x, y) = match m.cards[c].from {
                Some((p, i)) => { let (a, r) = (m.cards[p].at, m.cards[p].rows.get(i).copied().unwrap_or_default()); let right = a.right() - px(self, 4.0); (if right + w <= room.right() - e { right } else if a.x + px(self, 4.0) - w >= room.x + e { a.x + px(self, 4.0) - w } else { room.right() - w - e }, r.y - side) }
                /* Its corner lies on the mouse. It only moves up or aside as far as the screen ends. */ None if c == 0 => (m.x, m.y), None => { let a = m.cards[0].at; let right = a.right() + side; (if right + w <= room.right() { right } else { a.x - side - w }, a.y) } };
            let b = R::new(x.min(room.right() - w - e).max(room.x), y.min(room.bottom() - h - e).max(room.y), w, h); let place = b;
            // What lies under it can't be reached any more, by the mouse or by a screen reader.
            let hides = |r: &R| b.has(r.x + r.w / 2, r.y + r.h / 2); self.hits.retain(|h| h.0.w == full.w || !hides(&h.0)); if let Some(t) = &mut self.cv.told { t.retain(|t| !hides(&t.0)); }
            self.hits.push((b, Act::Nothing)); let (seen, said) = (self.hits.len(), self.cv.told.as_ref().map_or(0, |t| t.len()));
            // On a sheet of its own everything stands as from its corner, and is put where it belongs afterwards. Windows rounds it and gives it its shadow.
            let mut sheet = if own { if self.sheets.len() <= c { self.sheets.resize_with(c + 1, Default::default); } Some(std::mem::take(&mut self.sheets[c])) } else { None };
            let b = if let Some(s) = &mut sheet { self.cv.turn(s); self.cv.resize(w, h); self.cv.clip = self.cv.full(); let r = self.cv.full(); self.cv.fill(r, card()); r } else { self.cv.pane(b, 10.0, above(), edge(), through()); b };
            let k = &mut m.cards[c]; k.at = place; k.most = all - h; k.roll = k.roll.clamp(0, k.most); let in_it = R::new(b.x, b.y + side, w, h - side * 2);
            if let Some(i) = k.show.take() { let mut y = if small > 0 { top } else { 0 }; for (j, l) in lines.iter().enumerate().filter(|l| !l.1.small) { if l.gap && j > 0 { y += sep; } if j == i { k.roll = k.roll.min(y).max(y + row - in_it.h).clamp(0, k.most); } y += row; } if (i as i32) < small { k.roll = 0; } } let roll = k.roll;
            let old = self.cv.clip(in_it); let mut y = in_it.y - roll; let mut rows = vec![]; let inner = w - side * 2; let mut at = 0;
            for (i, l) in lines.iter().enumerate() {
                let act = if l.off { Act::Nothing } else if l.more.is_some() { Act::Fold(c, i) } else { l.act.clone() }; let open = m.cards.iter().any(|k| k.from == Some((c, i))); let keyed = m.card == c && self.menu_at == Some(i);
                if l.small { let one = inner / small; let r = R::new(b.x + side + at * one, y, one, top - px(self, 6.0)); at += 1; if at == small { y += top; } rows.push(r); if self.hit(r, act) || keyed { self.cv.round(r, 7.0, chosen()); } let s = px(self, 19.0); if let Face::Own(d) = l.face { self.cv.icon(d, r.x + (r.w - s) / 2, r.y + px(self, 6.0), s, if l.off { faint() } else { hue(d) }); } self.cv.text_c(CAPTION, R::new(r.x + px(self, 2.0), r.y + px(self, 27.0), r.w - px(self, 4.0), px(self, 18.0)), muted(), &l.words); continue; }
                if small > 0 && i as i32 == small { self.cv.fill(R::new(b.x + side, y - px(self, 4.0), inner, px(self, 1.0).max(1)), edge()); } else if l.gap && i > 0 { self.cv.fill(R::new(b.x + side, y + sep / 2, inner, px(self, 1.0).max(1)), edge()); y += sep; }
                let r = R::new(b.x + side, y, inner, row); y += row; rows.push(r); if r.bottom() < in_it.y || r.y > in_it.bottom() { continue; } if self.hit(r, act) && !l.off || keyed || open { self.cv.round(r, 6.0, chosen()); }
                let s = px(self, 17.0); let (ix, iy) = (r.x + px(self, 9.0), r.y + (row - s) / 2); let c = if l.off { muted() } else { ink() };
                match &l.face { Face::None => if l.on { self.cv.icon(path::CHECK, ix, iy, s, road()); }, Face::Own(d) => self.cv.icon(d, ix, iy, s, if l.on { road() } else if l.off { faint() } else { hue(d) }), Face::Pic(p) => self.cv.face(&tinged(p), R::new(ix, iy, s, s)), Face::Exe(e) => if let Some(p) = kin::face(e, 32, &self.wake) { self.cv.face(&tinged(&p), R::new(ix, iy, s, s)); } }
                let t = R::new(r.x + px(self, 36.0), r.y, r.right() - px(self, 12.0) - r.x - px(self, 36.0), r.h); let mut room = t.w; if l.more.is_some() { let s = px(self, 13.0); self.cv.icon(path::RIGHT, t.right() - s, r.y + (row - s) / 2, s, muted()); room -= px(self, 18.0); } else if !l.key.is_empty() { let k = words::keys(l.key); room -= self.cv.width(CAPTION, &k) + px(self, 10.0); } self.cv.text(BODY, R::new(t.x, t.y, room, t.h), c, &l.words); if l.more.is_none() && !l.key.is_empty() { self.cv.text_r(CAPTION, t, muted(), &words::keys(l.key)); }
            }
            self.cv.unclip(old); let s = px(self, 11.0); let k = &mut m.cards[c]; k.rows = rows; k.lines = lines; if k.roll > 0 { self.cv.icon(path::UP, b.x + (w - s) / 2, b.y - px(self, 1.0), s, road()); } if k.roll < k.most { self.cv.icon(path::DOWN, b.x + (w - s) / 2, b.bottom() - s + px(self, 1.0), s, road()); }
            if let Some(mut s) = sheet { if glass() { self.cv.for_windows(); } self.cv.turn(&mut s); self.sheets[c] = s; let to = |r: &mut R| { r.x += place.x; r.y += place.y; }; for h in &mut self.hits[seen..] { to(&mut h.0); } if let Some(t) = &mut self.cv.told { for t in &mut t[said..] { to(&mut t.0); } } for r in &mut m.cards[c].rows { to(r); } }
        }
        self.menu = Some(m);
    }
}
/// A program's picture, as colourful as somebody wants it. They are small and few.
fn tinged(p: &crate::others::Pic) -> std::borrow::Cow<'_, crate::others::Pic> { let n = crate::theme::vivid(); if n == 100 { std::borrow::Cow::Borrowed(p) } else { std::borrow::Cow::Owned(crate::others::Pic { w: p.w, h: p.h, px: crate::theme::stretch_all(&p.px, n) }) } }
/// The colour of a drawing in the menu: the same as wherever else it stands.
pub(super) fn hue(d: &str) -> u32 { match d {
    path::TRASH => sign_bad(), path::OPEN | path::FOLDER | path::TAB => sign(Hue::Folder), path::CUT | path::INFO | path::BOOKMARK | path::PIN => sign(Hue::Second), path::COPY | path::PASTE | path::SEARCH => sign(Hue::Program), path::PEN | path::PLUS | path::UPDATE => sign(Hue::Making), path::PICTURE => sign(Hue::Picture),
    path::LINK | path::CODE | path::PROMPT => sign(Hue::Code), path::PIE | path::SORT | path::LOCK => sign(Hue::Film), path::GRID | path::NINE | path::AGAIN | path::UNDO => sign(Hue::Third), path::SHORTCUT => sign(Hue::Packed), _ => muted() } }
fn unwanted(name: &str) -> bool { let k = match name { "Zakki" => K::Zakki, "Shoko" => K::Shoko, "Saihai" => K::Saihai, _ => K::Openers }; like::get(k) == 1 }
fn nothing() -> Line { Line { off: true, ..line(tr("Nothing here"), Act::Nothing, "", "") } }
/// The folder something lies in, and its name there. A drive lies in none.
fn split(p: &str) -> (String, Vec<String>) { if p.len() <= 3 { return (String::new(), vec![p.into()]); } match p.trim_end_matches('\\').rsplit_once('\\') { Some((a, b)) => (if a.ends_with(':') { format!("{a}\\") } else { a.into() }, vec![b.into()]), None => (String::new(), vec![p.into()]) } }

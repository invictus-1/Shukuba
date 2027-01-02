//! What the menu shows, and what happens on a click or a key. Knows nothing about Windows' messages, so tests can use it without a window.
use crate::{apps::{self, App, How, Pic, Pin}, disk::{self, Sort}, find::{self, Hit}, gfx::{blend, Canvas, Fam, Font, R}, installed::{Kind, List}, kin::Kin, launch::Power, pages::{self, PAGES}, path, problems, recent::Recent, sign::*, sums, theirs::{Entry, What}, theme as c, update::{Fail, Release}, words::{self, key, keys, tr, Lang}, count, fill};
use std::{collections::{HashMap, HashSet}, sync::Arc};

#[path = "home.rs"] mod home; #[path = "speak.rs"] mod speak;
pub use home::{Look, Naming, Plan};

pub const W: f32 = 960.0; pub const H: f32 = 670.0; /** How large an icon is in the pinned ones, and in lists. */ pub const ICON: f32 = 40.0; const SMALL: f32 = 28.0;
const fn f(px: f32, bold: bool) -> Font { Font { fam: Fam::Sans, px, bold, italic: false } }
const TEXT: Font = f(15.0, false); const TILE: Font = f(12.5, false); const HEAD: Font = f(13.5, true); const SMALLER: Font = f(13.0, false); const STRONG: Font = f(15.0, true); const BIG: Font = f(24.0, false);
const fn jp(px: f32) -> Font { Font { fam: Fam::Sign, px, bold: false, italic: false } }

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum View { Home, All, Find, Set }
#[derive(Clone, PartialEq, Debug)]
pub enum Act { Pin(usize), /** A row in the list of all, or in what was found. */ Row(usize), /** An app in the narrow list of all. */ App(usize), /** On our taskbar: what plays, the weather, and where. */ Music, Weather, Town, Go(View), Place(usize), Power(Power), Yes, No, Item(usize), Key, SignIn, End, Report, /** What it is built with, as a text. */ Licences, Button, Files, Look(Look), Theme(usize), /** How much shines through. */ Glass(u8), Speak(Option<Lang>), Moves, Daily, /** Our own taskbar. */ Bar, /** Its look. */ Bars(crate::bar::Style), /** How see-through its curtain is. */ Veil(u8), /** A colour of one's own, or the theme's. */ Accent(Option<u32>), /** Any colour at all, in Windows' own window for that. */ OwnAccent, /** The clock counts seconds. */ Seconds, /** How its date is written, and the list of all ways. */ Day(crate::date::Day), Days, /** Numbers have the weekday with them. */ Weekday, /** Looking, taking, opening: whatever is next. */ Update, /** What is new, on its page. */ Notes, Behind, RecentOn, /** A file opened last. */ Recent(usize), /** The files of a pinned one. */ Arrow(usize), /** The name of a group. */ Group(usize), Name(bool), /** The other ways to go. */ Power2, Nothing }
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Key { Up, Down, Left, Right, PageUp, PageDown, Home, End, Enter, Escape, Back, Tab, Menu, Digit(usize), Letter(char) }
#[derive(Clone, Copy, Default, Debug)]
pub struct Mods { pub ctrl: bool, pub shift: bool }
/// Where the look for an update stands.
#[derive(Clone, PartialEq, Debug)]
pub enum Fresh { Quiet, Asking, Newest, /** Nothing was ever released. */ Nothing, There(Release), Loading(String), Ready(String), Bad(Fail) }
/// What is to be done about an update. `Ask`: by a click, not once a day.
#[derive(Clone, PartialEq, Debug)]
pub enum Step { Ask, Fetch(Release), Launch }
/// What the window has to have done, never by the menu itself.
#[derive(Clone, PartialEq, Debug)]
pub enum Job { Start { key: String, how: How, admin: bool }, Show(How), Place(String), Power(Power), Pins(Vec<Pin>), Key(bool), Button(bool), SignIn(bool), Hide, End, Report, Licences, /** Files are looked for: the number of the question, and what was typed. */ Find(u32, String), Files(bool), Copy(String), /** Another look, other colours, another height. */ Look, Moves, Recent(bool), /** Another picture behind the menu, or none. */ Behind(Option<String>), /** Asks for any colour. */ Colour, /** A program of ours, with its words. */ Run(String, String), /** Windows' own menu and the like, at a place in the window. */ Theirs(What, String, String, i32, i32), /** What other programs offer for a path: asked for, and one of it chosen. */ Others(u32, String), Chosen(u32), Update(Step), Daily, Bar(bool), /** Pinned to our taskbar, or taken off it: its key, its name. */ OnBar(bool, String, String), /** Looks for a place by its name. */ Town(String) }
#[derive(Clone, Copy, PartialEq, Debug)]
enum Item { Open, Admin, Pin, Unpin, /** Onto our taskbar, and off it. */ BarPin, BarUnpin, Show, Path, Behind, /** One of the files opened last. */ Doc(usize), /** Into another group. */ To(usize), /** Into a new one. */ Group, Rename, Apart, Power(Power), /** One of our other apps, and one of the things it does. */ Kin(usize), Way(usize, usize), Remove, With, Props, More, Copy, Cut, Delete, Desk, /** A way to write the date. */ Day(crate::date::Day), /** What other programs offer, one line of it, and that it isn't there yet. */ Others, Their(usize), Waits }
/// What stands in one line of what was found.
#[derive(Clone, PartialEq, Debug)]
pub enum Row { Head(&'static str), /** The heading of the files, which says how far it is. */ Files, Sum, App(usize), /** So many apps more. */ More(usize), Page(usize), File(usize), Recent(usize), Group(usize), Place(usize) }
/// A program that a hand carries out of the menu. `about`: what a shortcut to it leads to. `pin`: one of the pinned ones, which inside the menu only changes its place. `out`: it was outside, so letting go is no click any more.
#[derive(Clone)]
pub struct Hold { pub key: String, pub name: String, pub about: String, pub pic: Option<Arc<Pic>>, from: (i32, i32), pub on: bool, pub pin: bool, out: bool }
struct Small { x: i32, y: i32, on: Row, items: Vec<Item>, /** Chosen with the arrows. */ pick: Option<usize> }
/// So many apps and settings before the files begin.
const APPS: usize = 6; const SETTINGS: usize = 4;
#[derive(Clone, Copy)]
enum Line { Head(char), App(usize) }

pub struct Menu {
    /** So long a second click counts as part of the first: nobody shuts down with a double click. */ pub calm: std::time::Duration, sure_at: Option<std::time::Instant>, /** When the lines of the little menu became others. */ came: Option<std::time::Instant>,
    pub cv: Canvas, pub view: View, pub apps: Vec<App>, at: HashMap<String, usize>, pub pins: Vec<Pin>, pub places: Vec<(&'static str, String, &'static str)>,
    pub ask: String, found: Vec<Row>, /** The apps that fit, all of them. */ fits: Vec<usize>, wide: bool, sum: Option<(String, String)>, files: Vec<Hit>, all: u64, how: find::How, /** The last question for files, and whether its answer is still to come. */ id: u32, waits: bool, pub files_on: bool, lines: Vec<Line>, pub sel: Option<usize>, scroll: i32, /** How far it can be scrolled. Set while drawing. */ most: i32, fit: usize, pub look: Look, /** How much shines through, 0 to `CLEAR`, and whether Windows lets it. */ pub glass: u8, pub clear: bool, plan: Plan, pub naming: Option<(Naming, String)>, pub recent: Vec<Recent>, later: Option<Vec<Recent>>, pub behind: Option<Arc<Pic>>, ground: Option<((i32, i32, usize, usize), Vec<u32>)>, pub recent_on: bool, pub moves: bool,
    spots: Vec<(R, Act)>, hot: Option<Act>, down: Option<Act>, drag: Option<(usize, i32, i32, bool)>, hold: Option<Hold>, mouse: (i32, i32), small: Option<Small>, /** What the little menu is about: its path, and our apps for it. */ about: String, pub fresh_: Fresh, /** Looks for an update once a day. */ pub daily: bool, /** Our own taskbar is wanted. */ /** In tests: whether our taskbar has the program. */ pub bar_has: Option<bool>, pub bar_on: bool, /** Windows' own stands at another edge: then ours can't be switched on. */ pub bar_aside: bool, pub style: crate::bar::Style, pub veil: u8, pub seconds: bool, pub day: crate::date::Day, pub weekday: bool, pub music: bool, pub weather: bool, /** The place whose weather it is, or nothing. */ pub town: String, /** The narrow list of all apps: how far it is rolled, how far it can be, and where it is. */ list_at: i32, list_most: i32, list: R, kins: Vec<Kin>, /** Its name, what our apps get, and the shortcut Shimatsu gets. */ called: String, target: String, link: Option<String>, /** What was in the little menu before, and what other programs offer. */ had: Vec<Item>, theirs: Vec<Entry>, asked: u32, pub installed: List, /** Our other apps on this PC. */ pub kin: crate::kin::All, sure: Option<Power>,
    /** What is being started just now. */ pub busy: Option<String>, busy_name: String, pub said: Option<(String, bool)>, pub jobs: Vec<Job>, pub key_on: bool, pub button_on: bool, pub sign_in: bool, tiny: HashMap<(usize, i32), Arc<Pic>>, /** Where the next letter comes, for typing Japanese. */ pub caret: (i32, i32),
    /** The button that Tab went to. */ pub ring: Option<Act>, /** The last thing somebody did was typing. */ typed: bool, /** The field one types into. */ field: R, /** It was clicked: the hint makes room for the line. */ field_on: bool, /** That line, what is under it, and whether it is there just now. */ type_at: Option<(R, Vec<u32>, bool)>, /** What was on the screen before, and how it turns into the new picture. */ was: Vec<u32>, soft: Option<crate::motion::Soft>, /** The page that was drawn last, how far down, and how much was typed. */ stood: (View, i32, usize), /** What stands in the settings, further down too: from where, how high. */ laid: Vec<(i32, i32, Act)>, laying: Option<i32>, /** One step of the wheel there, and how much is seen. */ steps: (i32, i32),
}

impl Menu {
    pub fn new(scale: f32) -> Menu { Menu { calm: std::time::Duration::ZERO, sure_at: None, came: None, fresh_: Fresh::Quiet, daily: true, bar_on: false, bar_has: None, bar_aside: false, style: crate::bar::Style::Cloths, veil: 0, seconds: false, day: crate::date::Day::Words, weekday: false, music: true, weather: false, town: String::new(), list_at: 0, list_most: 0, list: R::default(), about: String::new(), called: String::new(), target: String::new(), link: None, had: vec![], theirs: vec![], asked: 0, installed: List::default(), kins: vec![], kin: Default::default(), glass: 5, clear: true, cv: Canvas::new(scale), view: View::Home, apps: vec![], at: HashMap::new(), pins: vec![], places: vec![], ask: String::new(), found: vec![], fits: vec![], wide: false, sum: None, files: vec![], all: 0, how: find::How::Ready, id: 0, waits: false, files_on: true, lines: vec![], sel: None, scroll: 0, most: 0, fit: 1, look: Look::Curtain, plan: Plan::default(), naming: None, recent: vec![], later: None, behind: None, ground: None, recent_on: true, moves: true, spots: vec![], hot: None, down: None, drag: None, hold: None, mouse: (-1, -1), small: None, sure: None, busy: None, busy_name: String::new(), said: None, jobs: vec![], key_on: true, button_on: true, sign_in: false, tiny: HashMap::new(), caret: (0, 0), ring: None, typed: false, field: R::default(), field_on: false, type_at: None, was: vec![], soft: None, stood: (View::Home, 0, 0), laid: vec![], laying: None, steps: (1, 0) } }
    /// As it looks when it opens.
    pub fn fresh(&mut self) { self.view = View::Home; self.emptied(); self.sel = None; self.scroll = 0; self.list_at = 0; self.hot = None; self.down = None; self.drag = None; self.hold = None; self.small = None; self.sure = None; self.busy = None; self.said = None; self.naming = None; self.ring = None; self.typed = false; self.field_on = false; self.mouse = (-1, -1); if let Some(v) = self.later.take() { self.recent = v; } }
    /// The bin's name in the language of now, wherever it stands.
    pub fn bin_named(&mut self) { self.apps.iter_mut().for_each(apps::named); for p in &mut self.pins { if p.key == apps::BIN { p.name = apps::bin_name().into(); } } }
    /// In which line of what was found a program stands.
    #[cfg(test)]
    pub fn line_of(&self, key: &str) -> Option<usize> { self.found.iter().position(|r| matches!(r, Row::App(i) if self.apps[*i].key == key)) }
    pub fn set_apps(&mut self, v: Vec<App>) {
        let was = self.sel.and_then(|i| self.app_of(i)).map(|i| self.apps[i].key.clone());
        self.apps = v; self.bin_named(); self.at = self.apps.iter().enumerate().map(|(i, a)| (a.key.clone(), i)).collect(); self.tiny.clear(); self.small = None;
        self.lines.clear(); let mut last = '\0'; for (i, a) in self.apps.iter().enumerate() { if a.aside || a.loose { continue; } let c = head(&a.plain); if c != last { self.lines.push(Line::Head(c)); last = c; } self.lines.push(Line::App(i)); }
        self.look(); if self.view != View::Home { self.sel = was.and_then(|k| self.at.get(&k).copied()).and_then(|i| self.place_of(i)); if self.view == View::Find && self.sel.is_none() { self.sel = self.first(); } }
    }
    pub fn set_icon(&mut self, key: &str, p: Pic) { if let Some(&i) = self.at.get(key) { self.apps[i].pic = Some(Arc::new(p)); } }
    fn emptied(&mut self) { self.ask.clear(); self.found.clear(); self.fits.clear(); self.files.clear(); self.sum = None; self.wide = false; self.waits = false; self.all = 0; }
    fn look(&mut self) { let pins: HashSet<&str> = self.pins.iter().map(|p| p.key.as_str()).collect(); self.fits = apps::find(&self.apps, &pins, &self.ask); self.sum = sums::solve(&self.ask); self.arrange(); }
    /// Puts what was found one below the other. The files stand last: they come later, and nothing above them may move under the mouse.
    fn arrange(&mut self) {
        let mut v = vec![]; if self.ask.is_empty() { self.found = v; return; }
        if self.sum.is_some() { v.push(Row::Head(key("Sum"))); v.push(Row::Sum); }
        if !self.fits.is_empty() { v.push(Row::Head(key("Apps"))); let n = if self.wide || self.fits.len() <= APPS + 1 { self.fits.len() } else { APPS }; v.extend(self.fits[..n].iter().map(|a| Row::App(*a))); if n < self.fits.len() { v.push(Row::More(self.fits.len() - n)); } }
        let p = pages::find(&self.ask); if !p.is_empty() { v.push(Row::Head(key("Windows' settings"))); v.extend(p.into_iter().take(SETTINGS).map(Row::Page)); }
        if self.asks_files() { v.push(Row::Files); v.extend((0..self.files.len()).map(Row::File)); } else if v.is_empty() { v.push(Row::Head(key("Nothing is called that"))); }
        self.found = v;
    }
    /// One letter alone fits nearly everything. A sign of Chinese or Japanese says enough.
    fn asks_files(&self) -> bool { self.files_on && self.ask.trim().len() > 1 }
    fn heading(&self, i: usize) -> bool { match self.view { View::All => matches!(self.lines.get(i), Some(Line::Head(_))), View::Find => matches!(self.found.get(i), Some(Row::Head(_) | Row::Files)), _ => false } }
    /// The first that can be chosen.
    fn first(&self) -> Option<usize> { (0..self.found.len()).find(|i| !self.heading(*i)) }
    /// The one that Ctrl and a digit open.
    fn nth(&self, n: usize) -> Option<usize> { (0..self.found.len()).filter(|i| !self.heading(*i)).nth(n) }
    /// An answer about files. False if it is one to an older question.
    pub fn set_files(&mut self, r: find::Reply) -> bool {
        if r.id != self.id || self.view != View::Find || !self.asks_files() { return false; }
        let was = self.sel.and_then(|i| self.found.get(i).cloned()); let path = match &was { Some(Row::File(f)) => Some(self.files[*f].path()), _ => None };
        if matches!(self.down, Some(Act::Row(_))) { self.down = None; } self.files = r.hits; self.all = r.all; self.how = r.how; self.waits = false; let small = self.small.take(); self.arrange();
        // What was chosen stays chosen, wherever it stands now.
        self.sel = match (was, path) { (_, Some(p)) => self.files.iter().position(|h| h.path() == p).and_then(|f| self.found.iter().position(|x| *x == Row::File(f))), (Some(w), _) => self.found.iter().position(|x| *x == w), _ => None }.or_else(|| self.first());
        self.small = small.filter(|s| !matches!(s.on, Row::File(_))); true
    }
    /// The app behind a chosen place in the view.
    fn app_of(&self, i: usize) -> Option<usize> { match self.view { View::Home => self.pins.get(i).and_then(|p| self.at.get(&p.key).copied()), View::All => match self.lines.get(i) { Some(Line::App(a)) => Some(*a), _ => None }, View::Find => match self.found.get(i) { Some(Row::App(a)) => Some(*a), _ => None }, View::Set => None } }
    fn place_of(&self, app: usize) -> Option<usize> { match self.view { View::All => self.lines.iter().position(|l| matches!(l, Line::App(a) if *a == app)), View::Find => self.found.iter().position(|a| *a == Row::App(app)), _ => None } }

    // ---- doing ----

    fn open(&mut self, app: Option<usize>, admin: bool) {
        let Some(a) = app.map(|i| &self.apps[i]) else { self.said = Some((tr("That program isn't there any more. With the right mouse button you can unpin it.").into(), true)); return };
        let (k, n, h) = (a.key.clone(), a.name.clone(), a.how.clone()); let admin = admin && crate::launch::may_admin(&h); self.start(k, n, h, admin);
    }
    fn start(&mut self, key: String, name: String, how: How, admin: bool) {
        if self.busy.is_some() { return; } // a second click while it starts
        self.busy = Some(key.clone()); self.busy_name = name; self.said = None; self.small = None; self.jobs.push(Job::Start { key, how, admin });
    }
    /// Opens what stands in a line of what was found. Files go through Windows' shell: it knows who opens them, and warns of those from the internet.
    fn open_row(&mut self, i: usize, admin: bool) { match self.found.get(i).cloned() {
        Some(Row::App(a)) => self.open(Some(a), admin),
        Some(Row::File(f)) => { let h = &self.files[f]; let (p, n) = (h.path(), h.name.clone()); self.start(p.clone(), n, How::Shell(p), admin && !self.files[f].dir && program(&self.files[f].name)); }
        Some(Row::Page(p)) => { let p = &PAGES[p]; self.start(page_key(p), tr(p.name).into(), How::Shell(pages::target(p)), false); }
        Some(Row::More(_)) => { self.wide = true; self.arrange(); }
        Some(Row::Sum) => if let Some((_, v)) = &self.sum { self.jobs.push(Job::Copy(v.replace('−', "-"))); }
        _ => {}
    } }
    /// The answer to a start.
    pub fn started(&mut self, key: &str, r: Result<(), u32>) -> bool {
        if self.busy.as_deref() != Some(key) { return false; } self.busy = None;
        match r { Ok(()) => { self.jobs.push(Job::Hide); true } Err(c) => { let n = self.busy_name.clone(); self.said = Some((match c { 1155 => fill!("No program is set for opening {n}.", n = n), 2 | 3 => fill!("{n} isn't where it was.", n = n), 5 => fill!("Windows doesn't allow {n}.", n = n), c => fill!("{n} didn't start. Windows' answer: error {c}.", n = n, c = if c > 0xffff { format!("{c:#x}") } else { c.to_string() }) }, true)); true } }
    }
    /// Windows hasn't answered for a long time. The menu can be used again, whatever becomes of it.
    pub fn no_answer(&mut self) { if self.busy.take().is_some() { let n = self.busy_name.clone(); self.said = Some((fill!("Windows hasn't answered about {n} yet. It may still open.", n = n), true)); } }
    pub fn go(&mut self, v: View) { if v == View::Set { self.bar_on = crate::bar::wanted(); self.bar_aside = !cfg!(test) && crate::bar::aside(); crate::bar::heard(); } self.view = v; self.scroll = 0; self.sel = None; self.small = None; self.sure = None; self.naming = None; self.ring = None; self.field_on = false; if v != View::Find { self.typed = false; self.emptied(); } }
    pub fn act(&mut self, a: Act) { match a {
        Act::Pin(i) => { let app = self.pins.get(i).and_then(|p| self.at.get(&p.key).copied()); self.open(app, false); }
        Act::Row(i) if self.view == View::Find => { self.sel = Some(i); self.open_row(i, false); }
        Act::Row(i) => { self.sel = Some(i); let app = self.app_of(i); self.open(app, false); }
        Act::Go(v) => self.go(v),
        Act::App(i) => self.open((i < self.apps.len()).then_some(i), false),
        Act::Music => { self.music = !self.music; self.jobs.push(Job::Daily); }
        // Without a place there is nothing to ask for: first its name.
        Act::Weather if !self.weather && self.town.is_empty() => self.naming = Some((Naming::Town, String::new())),
        Act::Weather => { self.weather = !self.weather; self.jobs.push(Job::Daily); }
        Act::Town => self.naming = Some((Naming::Town, String::new())),
        Act::Place(i) => { if let Some(p) = self.places.get(i) { self.jobs.push(Job::Place(p.1.clone())); self.jobs.push(Job::Hide); } }
        Act::Power(p) if matches!(p, Power::Lock | Power::Sleep) => { self.jobs.push(Job::Hide); self.jobs.push(Job::Power(p)); }
        Act::Power(p) => { self.sure = Some(p); self.sure_at = Some(std::time::Instant::now()); self.said = None; }
        Act::Yes => if let Some(p) = self.sure.take() { self.jobs.push(Job::Hide); self.jobs.push(Job::Power(p)); }
        Act::No => self.sure = None,
        Act::Recent(i) => if let Some(x) = self.recent.get(i).cloned() { self.start(x.path.clone(), x.name, How::Shell(x.path), false); }
        Act::Arrow(i) => { let r = self.spot_of(&Act::Arrow(i)).unwrap_or_default(); self.of_pin(i, r.right() + self.cv.px(6.0), r.y, true); }
        Act::Group(i) => if let Some(g) = self.groups().get(i).filter(|g| !g.is_empty()).cloned() { self.naming = Some((Naming::Old(g.clone()), g)); }
        Act::Name(keep) => self.named(keep),
        Act::Power2 => { let r = self.spot_of(&Act::Power2).unwrap_or_default(); let ten = self.look == Look::Ten; let mut items: Vec<Item> = [Power::Restart, Power::SignOut, Power::Sleep, Power::Lock].map(Item::Power).into(); if ten { items.push(Item::Power(Power::ShutDown)); } self.small = Some(Small { x: if ten { r.right() } else { r.x }, y: r.y - self.cv.px(170.0), on: Row::Files, items, pick: None }); }
        Act::Look(l) => if l != self.look { self.look = l; self.scroll = 0; self.jobs.push(Job::Look); }
        Act::Theme(i) => { c::wear(i); self.jobs.push(Job::Look); }
        Act::Accent(x) => { c::choose(x); self.jobs.push(Job::Look); }
        Act::OwnAccent => self.jobs.push(Job::Colour),
        Act::Seconds => { self.seconds = !self.seconds; self.jobs.push(Job::Daily); } Act::Day(d) => if self.day != d { self.day = d; self.jobs.push(Job::Daily); }, Act::Days => { let (r, px) = (self.spot_of(&Act::Days).unwrap_or_default(), |m: &Menu, v| m.cv.px(v)); let all = crate::date::Day::ALL; /* With the keyboard it begins at the one that is chosen. */ let pick = (self.ring == Some(Act::Days)).then(|| all.iter().position(|d| *d == self.day)).flatten(); let high = px(self, 32.0 * all.len() as f32 + 12.0); /* Below the line, or above it: what is chosen stays in view. */ let y = if r.bottom() + high + px(self, 12.0) > self.cv.h && r.y - high > 0 { r.y - high } else { r.bottom() }; self.small = Some(Small { x: r.right() - px(self, 236.0), y, on: Row::Files, items: all.map(Item::Day).into(), pick }); } Act::Weekday => { self.weekday = !self.weekday; self.jobs.push(Job::Daily); }
        Act::Veil(n) => if n != self.veil { self.veil = n; self.jobs.push(Job::Daily); }
        Act::Glass(n) => if n != self.glass { self.glass = n; self.jobs.push(Job::Look); }
        Act::Speak(l) => { words::choose(l); self.bin_named(); self.look(); self.jobs.push(Job::Look); }
        Act::Behind => if self.behind.is_some() { self.jobs.push(Job::Behind(None)); }
        Act::Bars(x) => if x != self.style { self.style = x; self.jobs.push(Job::Daily); }
        Act::Bar if self.bar_aside && !self.bar_on => {}
        Act::Bar => { self.bar_on = !self.bar_on; self.jobs.push(Job::Bar(self.bar_on)); }
        Act::Daily => { self.daily = !self.daily; self.jobs.push(Job::Daily); }
        Act::Notes => if let Fresh::There(r) = &self.fresh_ { self.jobs.push(Job::Place(r.page.clone())); self.jobs.push(Job::Hide); }
        Act::Update => match self.fresh_.clone() {
            Fresh::Asking | Fresh::Loading(_) => {}
            Fresh::There(r) => { self.fresh_ = Fresh::Loading(r.version.clone()); self.jobs.push(Job::Update(Step::Fetch(r))); }
            Fresh::Ready(_) => { self.jobs.push(Job::Update(Step::Launch)); self.jobs.push(Job::Hide); }
            _ => { self.fresh_ = Fresh::Asking; self.jobs.push(Job::Update(Step::Ask)); } },
        Act::Moves => { self.moves = !self.moves; self.jobs.push(Job::Moves); }
        Act::RecentOn => { self.recent_on = !self.recent_on; if !self.recent_on { self.recent.clear(); self.later = None; } self.jobs.push(Job::Recent(self.recent_on)); }
        Act::Item(i) => if let Some(s) = self.small.take() { let it = s.items.get(i).copied(); match it {
            Some(Item::Doc(d)) => { self.act(Act::Recent(d)); return; } Some(Item::Power(p)) => { self.act(Act::Power(p)); return; } Some(Item::Day(d)) => { self.act(Act::Day(d)); return; }
            Some(Item::Kin(k)) => { let Some(n) = self.kins.get(k).map(|k| k.ways.len()) else { return }; if n == 1 { self.kindred(k, 0); } else { self.small = Some(Small { items: (0..n).map(|w| Item::Way(k, w)).collect(), pick: s.pick.map(|_| 0), ..s }); } return; } Some(Item::Way(k, w)) => { self.kindred(k, w); return; }
            Some(Item::Remove) => { match self.kin.remove.as_ref().zip(self.link.as_ref()).and_then(|(w, l)| Some((w.exe.clone(), crate::kin::words(w, l)?))) { Some((e, a)) => self.jobs.push(Job::Run(e, a)), None => self.jobs.push(Job::Place("ms-settings:appsfeatures".into())) } self.jobs.push(Job::Hide); return; }
            Some(x @ (Item::With | Item::Props | Item::More | Item::Delete)) => { self.jobs.push(Job::Theirs(match x { Item::With => What::With, Item::Props => What::Properties, Item::Delete => What::Delete, _ => What::Menu }, self.about.clone(), self.called.clone(), s.x, s.y)); self.jobs.push(Job::Hide); return; }
            Some(x @ (Item::Pin | Item::Unpin)) if matches!(s.on, Row::File(_) | Row::Recent(_)) => { let p = self.about.clone(); self.toggled(&p, x == Item::Pin); return; }
            Some(x @ (Item::BarPin | Item::BarUnpin)) if matches!(s.on, Row::File(_) | Row::Recent(_)) => { let a = self.as_program(&self.about); self.jobs.push(Job::OnBar(x == Item::BarPin, a.key, a.name)); return; }
            Some(x @ (Item::Copy | Item::Cut | Item::Desk)) => { self.jobs.push(Job::Theirs(match x { Item::Copy => What::Copy, Item::Cut => What::Cut, _ => What::Desktop }, self.about.clone(), self.called.clone(), s.x, s.y)); return; }
            Some(Item::Path) => { self.jobs.push(Job::Copy(self.about.clone())); return; }
            Some(Item::Others) => { self.had = s.items.clone(); self.theirs.clear(); self.asked += 1; self.jobs.push(Job::Others(self.asked, self.about.clone())); self.small = Some(Small { items: vec![Item::Waits, Item::More], pick: s.pick.map(|_| 1), ..s }); return; }
            Some(Item::Waits) => { self.small = Some(s); return; }
            Some(Item::Their(n)) => { let Some(e) = self.theirs.get(n) else { return }; if e.off { self.small = Some(s); return; } if e.id > 0 { self.jobs.push(Job::Chosen(e.id)); self.jobs.push(Job::Hide); return; } let items: Vec<Item> = (0..self.theirs.len()).filter(|i| self.theirs[*i].of == Some(n)).map(Item::Their).collect(); if !items.is_empty() { self.small = Some(Small { items, pick: s.pick.map(|_| 0), ..s }); } return; }
            Some(Item::Rename) => { if let Row::Group(g) = s.on { self.act(Act::Group(g)); } return; } Some(Item::Apart) => { if let Row::Group(g) = s.on { if let Some(g) = self.groups().get(g).cloned() { self.apart(&g); } } return; }
            Some(x @ (Item::To(_) | Item::Group)) => { if let Row::App(a) = s.on { let k = self.apps[a].key.clone(); if let Item::To(g) = x { if let Some(g) = self.groups().get(g).cloned() { self.into_group(&k, &g); } } else { self.naming = Some((Naming::New(k), String::new())); } } return; } _ => {} }
          match s.on {
            Row::Recent(r) => { let Some(x) = self.recent.get(r).cloned() else { return }; match it { Some(Item::Open) => self.act(Act::Recent(r)), Some(Item::Show) => { self.jobs.push(Job::Show(How::Shell(x.path))); self.jobs.push(Job::Hide); } Some(Item::Behind) => self.jobs.push(Job::Behind(Some(x.path))), _ => {} } }
            Row::Place(p) => match it { Some(Item::Open) => self.act(Act::Place(p)), _ => {} },
            Row::App(app) => match it {
                Some(Item::Open) => self.open(Some(app), false), Some(Item::Admin) => self.open(Some(app), true),
                Some(Item::Pin) => { let a = &self.apps[app]; self.pins.push(Pin { key: a.key.clone(), name: a.name.clone(), group: String::new() }); self.regroup(); self.jobs.push(Job::Pins(self.pins.clone())); self.said = Some((fill!("{n} is pinned.", n = self.apps[app].name), false)); }
                Some(x @ (Item::BarPin | Item::BarUnpin)) => { let a = &self.apps[app]; self.jobs.push(Job::OnBar(x == Item::BarPin, a.key.clone(), a.name.clone())); }
                Some(Item::Unpin) => { let k = self.apps.get(app).map(|a| a.key.clone()).unwrap_or_default(); self.pins.retain(|p| p.key != k); self.jobs.push(Job::Pins(self.pins.clone())); if self.look.lists() { self.jobs.push(Job::Look); } if self.view == View::Home { self.sel = None; } }
                Some(Item::Show) => { self.jobs.push(Job::Show(self.apps[app].how.clone())); self.jobs.push(Job::Hide); } _ => {} },
            on => match it { Some(Item::Open | Item::Admin) => if let Some(i) = self.found.iter().position(|x| *x == on) { self.open_row(i, it == Some(Item::Admin)) },
                Some(x) => if let Row::File(f) = on { let Some(p) = self.files.get(f).map(|f| f.path()) else { return }; if x == Item::Show { self.jobs.push(Job::Show(How::Shell(p))); self.jobs.push(Job::Hide); } else if x == Item::Behind { self.jobs.push(Job::Behind(Some(p))); } else { self.jobs.push(Job::Copy(p)); } } None => {} } } }
        Act::Key => { self.key_on = !self.key_on; self.jobs.push(Job::Key(self.key_on)); }
        Act::Button => { self.button_on = !self.button_on; self.jobs.push(Job::Button(self.button_on)); }
        Act::Files => { self.files_on = !self.files_on; self.jobs.push(Job::Files(self.files_on)); }
        Act::SignIn => { self.sign_in = !self.sign_in; self.jobs.push(Job::SignIn(self.sign_in)); }
        Act::End => self.jobs.push(Job::End), Act::Report => self.jobs.push(Job::Report), Act::Licences => { self.jobs.push(Job::Licences); self.jobs.push(Job::Hide); } Act::Nothing => {}
    } }
    pub fn letter(&mut self, c: u16) {
        let Some(c) = char::from_u32(c as u32).filter(|c| !c.is_control()) else { return }; self.word(&c.to_string());
    }
    /// Typed letters, one or more. Wherever one is, typing looks for an app.
    pub fn word(&mut self, s: &str) { if s == " " && self.small.is_none() && self.ring_press() { return; } self.ring = None; if let Some((_, n)) = &mut self.naming { if n.chars().count() < 28 { n.push_str(s); } return; } if self.busy.is_some() || self.ask.chars().count() > 60 || self.ask.is_empty() && s.trim().is_empty() { return; } self.small = None; self.sure = None; self.said = None; self.view = View::Find; self.ask.push_str(s); self.asked(); }
    fn asked(&mut self) { self.typed = true; /* It may be about a row that goes now. */ self.small = None; if self.ask.is_empty() { self.jobs.push(Job::Find(self.id, String::new())); self.go(View::Home); self.field_on = true; return; } 
        // Until the new answer is there, those of the old ones stay that still fit.
        self.id = self.id.wrapping_add(1); self.wide = false; let w: Vec<String> = self.ask.split_whitespace().map(apps::plain).collect(); if self.asks_files() { self.files.retain(|h| { let n = apps::plain(&h.name); w.iter().all(|w| n.contains(w.as_str())) }); self.waits = true; self.jobs.push(Job::Find(self.id, self.ask.trim().into())); } else { if self.waits || !self.files.is_empty() { self.jobs.push(Job::Find(self.id, String::new())); } self.files.clear(); self.waits = false; self.all = 0; }
        self.look(); self.scroll = 0; self.sel = self.first();
    }
    pub fn key(&mut self, k: Key, m: Mods) {
        if k == Key::Tab { self.round(m.shift); return; } if k == Key::Enter && self.small.is_none() && self.ring_press() { return; }
        if let Some((_, n)) = &mut self.naming { match k { Key::Escape => self.named(false), Key::Enter => self.named(true), Key::Back => { if m.ctrl { n.clear(); } else { n.pop(); } } _ => {} } return; }
        if let Some(s) = &mut self.small { let n = s.items.len(); match (k, s.pick) { (Key::Down, p) => { s.pick = Some(p.map_or(0, |p| (p + 1) % n)); return; } (Key::Up, p) => { s.pick = Some(p.map_or(n - 1, |p| (p + n - 1) % n)); return; } (Key::Enter, Some(p)) => { self.act(Act::Item(p)); return; } (Key::Left, _) => { self.small = None; return; } _ => {} } }
        if self.view == View::Home && self.look.lists() && k == Key::Right { if let Some(i) = self.sel { if self.spot_of(&Act::Arrow(i)).is_some() { self.act(Act::Arrow(i)); if let Some(s) = &mut self.small { s.pick = Some(0); } } return; } }
        if self.small.is_some() && matches!(k, Key::Escape) { self.small = None; return; }
        if self.sure.is_some() { match k { Key::Escape => self.sure = None, Key::Enter => self.sure = None, _ => {} } return; } // Enter alone never shuts down
        match k {
            Key::Escape => if self.view == View::Home { self.jobs.push(Job::Hide) } else { self.go(View::Home) },
            Key::Back => { if self.view == View::Find { if m.ctrl { self.ask.clear(); } else { self.ask.pop(); } self.asked(); } else if self.view != View::Home { self.go(View::Home); } }
            Key::Tab => {}
            Key::Enter => match self.sel { Some(i) if self.view == View::Find => self.open_row(i, m.ctrl && m.shift), Some(i) => { let a = self.app_of(i); self.open(a, m.ctrl && m.shift) } None => if self.view == View::Find { self.said = Some((if self.waits { tr("Still looking for files.") } else { tr("Nothing was found that could be opened.") }.into(), false)); } },
            Key::Digit(n) => if self.view == View::Find && n >= 1 { if let Some(i) = self.nth(n - 1) { self.act(Act::Row(i)); } },
            Key::Letter('P') => if let Some(a) = self.sel.and_then(|i| self.app_of(i)) { let k = self.apps[a].key.clone(); let there = self.pins.iter().any(|p| p.key == k); self.small = Some(Small { x: 0, y: 0, on: Row::App(a), items: vec![if there { Item::Unpin } else { Item::Pin }], pick: None }); self.act(Act::Item(0)); } else if let Some(p) = self.sel.and_then(|i| match self.found.get(i) { Some(Row::File(f)) if self.view == View::Find && !self.files[*f].dir => Some(self.files[*f].path()), _ => None }).filter(|p| apps::runs(p)) { let on = !self.has_file(&p); self.toggled(&p, on); } else if self.sel.is_some() && self.view == View::Find { self.said = Some((tr("Only programs can be pinned.").into(), false)); },
            Key::Letter(_) => {}
            Key::Menu => if let Some(a) = self.ring.clone() { if matches!(a, Act::Recent(_) | Act::Group(_) | Act::Place(_)) { if let Some(r) = self.spot_of(&a) { self.right(r.x + r.w / 3, r.y + r.h / 2); if let Some(s) = &mut self.small { s.pick = Some(0); } } } } else if let Some(i) = self.sel { let r = self.spots.iter().find(|s| s.1 == Act::Row(i) || s.1 == Act::Pin(i)).map(|s| s.0); if let Some(r) = r { self.right(r.x + r.w / 3, r.y + r.h / 2); if let Some(s) = &mut self.small { s.pick = Some(0); } } },
            _ => self.walk(k),
        }
    }
    fn walk(&mut self, k: Key) {
        self.ring = None; self.typed = false; self.field_on = false;
        if self.view == View::Home { if let Some(i) = self.next(k) { self.sel = Some(i); self.show_pin(i); } return; }
        if self.view == View::Set { self.scroll = (self.scroll + match k { Key::Up => -1, Key::Down => 1, _ => 0 }).clamp(0, self.most); return; }
        let n = match self.view { View::Home => self.pins.len(), View::All => self.lines.len(), View::Find => self.found.len(), View::Set => 0 } as i32; if n == 0 { return; }
        let (c, page) = (1, self.fit.max(1) as i32);
        let step = match k { Key::Up => -c, Key::Down => c, Key::Left => -1, Key::Right => 1, Key::PageUp => -page, Key::PageDown => page, Key::Home => -n, Key::End => n, _ => return };
        let mut i = match self.sel { None if step > 0 => 0, None => n - 1, Some(i) => (i as i32 + step).clamp(0, n - 1) };
        // Never on a heading. The first line always is one, and the last one may be, while files are still looked for.
        if matches!(self.view, View::All | View::Find) { let from = i; let d = if step > 0 { 1 } else { -1 }; while (0..n).contains(&i) && self.heading(i as usize) { i += d; } if !(0..n).contains(&i) { i = from; while (0..n).contains(&i) && self.heading(i as usize) { i -= d; } } if !(0..n).contains(&i) { return; } }
        self.sel = Some(i.clamp(0, n - 1) as usize); self.reveal();
    }
    fn reveal(&mut self) { let Some(i) = self.sel else { return }; let i = i as i32; let row = i; let head = (row > 0 && self.heading(row as usize - 1)) as i32; self.scroll = self.scroll.min(row - head).max(row - self.fit.max(1) as i32 + 1); }

    // ---- the mouse ----

    fn under(&self, x: i32, y: i32) -> Option<Act> { self.spots.iter().rev().find(|s| s.0.has(x, y)).map(|s| s.1.clone()) }
    /// True if something looks different now.
    pub fn moved(&mut self, x: i32, y: i32) -> bool {
        let all = self.cv.full(); let (here, was) = (all.has(x, y), all.has(self.mouse.0, self.mouse.1)); self.mouse = (x, y); let far = self.cv.px(8.0);
        if let Some(h) = &mut self.hold { let new = !h.on && (x - h.from.0).abs().max((y - h.from.1).abs()) > far; h.on |= new; h.out |= h.on && !here; if h.on && !h.pin { if new { self.hot = None; } return new; } }
        // Outside the menu there is nothing of it to draw.
        if let Some((_, sx, sy, on)) = &mut self.drag { if *on || (x - *sx).abs().max((y - *sy).abs()) > far { *on = true; return here || was; } }
        let h = self.under(x, y); let new = h != self.hot; self.hot = h;
        // The steps for transparency follow the mouse while it is held.
        if new { if let (Some(Act::Glass(_)), Some(a @ Act::Glass(_))) | (Some(Act::Veil(_)), Some(a @ Act::Veil(_))) = (&self.down, &self.hot) { let a = a.clone(); self.down = Some(a.clone()); self.act(a); } } new
    }
    pub fn press(&mut self, x: i32, y: i32) { self.ring = None; self.mouse = (x, y); self.hot = self.under(x, y); /* Other lines came just under the mouse: that click was meant for the old ones. */ if matches!(self.hot, Some(Act::Item(_))) && self.came.is_some_and(|t| t.elapsed() < self.calm) { self.down = None; return; } /* It was read. */ self.said = None; if self.small.is_some() && !matches!(self.hot, Some(Act::Item(_))) { self.small = None; self.down = None; return; } self.field_on = self.hot.is_none() && self.sure.is_none() && self.naming.is_none() && self.field.has(x, y); if self.field_on && self.view != View::Find { self.sel = None; } self.down = self.hot.clone(); if let Some(Act::Pin(i)) = self.down { self.drag = Some((i, x, y, false)); } self.hold = self.held(x, y); }
    /// The program under the mouse, to be carried out of the menu.
    fn held(&self, x: i32, y: i32) -> Option<Hold> {
        let (app, pin) = match self.down { Some(Act::Pin(i)) => (self.pins.get(i).and_then(|p| self.at.get(&p.key).copied())?, true), Some(Act::Row(i)) => (self.app_of(i)?, false), Some(Act::App(i)) => (i, false), _ => return None };
        let a = self.apps.get(app)?; Some(Hold { key: a.key.clone(), name: a.name.clone(), about: about(a), pic: a.pic.clone(), from: (x, y), on: false, pin, out: false })
    }
    /// What is carried just now.
    pub fn carried(&self) -> Option<&Hold> { self.hold.as_ref().filter(|h| h.on) }
    pub fn release(&mut self, x: i32, y: i32) {
        let (d, a) = (self.down.take(), self.under(x, y)); if self.hold.take().is_some_and(|h| h.on && h.out && !h.pin) { return; }
        if let Some((i, _, _, true)) = self.drag.take() { self.land(i, x, y); return; }
        if let Some(a) = a.filter(|a| Some(a) == d.as_ref()) { if a == Act::Yes && self.sure_at.is_some_and(|t| t.elapsed() < self.calm) { return; } self.act(a); }
    }
    pub fn lost(&mut self) { self.down = None; self.drag = None; self.hold = None; }
    pub fn right(&mut self, x: i32, y: i32) {
        self.small = None; self.said = None; let a = self.under(x, y); if self.sure.is_some() || self.naming.is_some() { return; }
        match a { Some(Act::Recent(i)) => { self.small = Some(Small { x, y, on: Row::Recent(i), items: { let Some(r) = self.recent.get(i).cloned() else { return }; self.of_file(&r.name, r.path, r.dir) }, pick: None }); return; } Some(Act::Place(i)) => { let Some(p) = self.places.get(i).map(|p| p.1.clone()) else { return }; let mut v = vec![Item::Open]; if p.contains(":\\") { v.extend([Item::Path, Item::Desk, Item::Props, Item::Others]); } else if p.starts_with("shell:") { v.extend([Item::Desk, Item::Others]); } self.called = tr(self.places[i].0).into(); self.about = p; self.kins.clear(); self.small = Some(Small { x, y, on: Row::Place(i), items: v, pick: None }); return; } Some(Act::Group(i)) => { self.small = Some(Small { x, y, on: Row::Group(i), items: vec![Item::Rename, Item::Apart], pick: None }); return; } Some(Act::App(app)) if app < self.apps.len() => { let v = self.app_lines(app); self.small = Some(Small { x, y, on: Row::App(app), items: v, pick: None }); return; } Some(Act::Pin(i) | Act::Arrow(i)) if self.app_of(i).is_some() => { self.of_pin(i, x, y, false); return; } _ => {} }
        let Some((i, pin)) = (match a { Some(Act::Pin(i)) => Some((i, true)), Some(Act::Row(i)) => Some((i, false)), _ => None }) else { return };
        if self.view == View::Find && self.heading(i) { return; } self.sel = Some(i);
        if self.view == View::Find && !matches!(self.found.get(i), Some(Row::App(_))) { let Some(on) = self.found.get(i).cloned() else { return }; let mut v = vec![]; match &on { Row::File(f) => { let h = self.files[*f].clone(); v = self.of_file(&h.name, h.path(), h.dir); } Row::Page(_) => v.push(Item::Open), _ => return } self.small = Some(Small { x, y, on, items: v, pick: None }); return; }
        let Some(app) = self.app_of(i) else { if pin { self.pins.remove(i); self.sel = None; self.jobs.push(Job::Pins(self.pins.clone())); } return };
        let v = self.app_lines(app); self.small = Some(Small { x, y, on: Row::App(app), items: v, pick: None });
    }
    /// The lines for a program that isn't one of the pinned ones there.
    fn app_lines(&mut self, app: usize) -> Vec<Item> { let mut last = self.of_app(app); let a = &self.apps[app]; let mut v = vec![Item::Open]; if crate::launch::may_admin(&a.how) { v.push(Item::Admin); } v.push(if self.pins.iter().any(|p| p.key == a.key) { Item::Unpin } else { Item::Pin }); v.extend(self.on_bar(app)); if matches!(&a.how, How::Direct { .. }) { v.push(Item::Show); } v.append(&mut last); v }
    /// Whether a file is pinned here, by itself or as the program of the Start menu that it is.
    pub fn has_file(&self, path: &str) -> bool { self.pins.iter().any(|p| self.pins_it(p, path)) }
    fn pins_it(&self, p: &Pin, path: &str) -> bool { p.key.eq_ignore_ascii_case(path) || self.at.get(&p.key).is_some_and(|i| apps::is_file(&self.apps[*i], path)) }
    /// What a file is pinned as: its entry in the Start menu if it has one, with that one's name, and otherwise the file itself.
    pub fn as_program(&self, path: &str) -> App { let it = |a: &&App| apps::is_file(a, path); self.apps.iter().filter(|a| !a.loose && !a.aside).find(it).or_else(|| self.apps.iter().find(it)).cloned().unwrap_or_else(|| apps::file(path)) }
    /// Pins a file, or takes it off.
    pub fn pin_file(&mut self, path: &str, on: bool) {
        if self.has_file(path) == on { return; }
        if on { let a = self.as_program(path); let (key, name) = (a.key.clone(), a.name.clone()); if !self.at.contains_key(&key) { self.at.insert(key.clone(), self.apps.len()); self.apps.push(a); } self.pins.push(Pin { key, name, group: String::new() }); self.regroup(); }
        else { let gone: Vec<String> = self.pins.iter().filter(|p| self.pins_it(p, path)).map(|p| p.key.clone()).collect(); self.pins.retain(|p| !gone.contains(&p.key)); if self.view == View::Home { self.sel = None; } }
        self.jobs.push(Job::Pins(self.pins.clone()));
    }
    /// The same by a hand in the menu: then it is said.
    fn toggled(&mut self, path: &str, on: bool) { let n = self.as_program(path).name; self.pin_file(path, on); if on { self.said = Some((fill!("{n} is pinned.", n = n), false)); } }
    /// The lines for pinning a file, if it is one that runs.
    fn pins_of(&self, path: &str) -> Vec<Item> { if !apps::runs(path) { return vec![]; } let a = self.as_program(path); let mut v = vec![if self.has_file(path) { Item::Unpin } else { Item::Pin }]; v.extend(self.on_bar_as(&a.key, &a.name)); v }
    /// The line for our taskbar. None where that isn't.
    fn on_bar(&self, app: usize) -> Option<Item> { let a = &self.apps[app]; self.on_bar_as(&a.key, &a.name) }
    fn on_bar_as(&self, key: &str, name: &str) -> Option<Item> { let has = if cfg!(test) { self.bar_has } else { crate::bar::has(key, name) }; has.map(|h| if h { Item::BarUnpin } else { Item::BarPin }) }
    /// The lines for a file or a folder, and what they are about.
    fn of_file(&mut self, name: &str, path: String, dir: bool) -> Vec<Item> {
        let mut v = vec![Item::Open]; let runs = !dir && program(name); if runs { v.push(Item::Admin); } if !dir && !runs { v.push(Item::With); } if !dir { v.extend(self.pins_of(&path)); } v.extend([Item::Show, Item::Path]); if !dir && crate::wall::is_one(name) { v.push(Item::Behind); }
        // A program that is installed is taken off properly. One that isn't may be deleted, or installed under Shimatsu's eyes.
        let app = self.apps.iter().find(|a| matches!(&a.how, How::Direct { exe, .. } if exe.eq_ignore_ascii_case(&path))).map(|a| a.key.clone()); let kind = if runs { self.installed.of(&path, name.rsplit_once('.').map_or(name, |x| x.0)) } else { Kind::Loose };
        self.kins = self.kin.of(name, dir); if kind != Kind::Loose { self.kins.retain(|k| k.name != "Shimatsu"); } v.extend((0..self.kins.len()).map(Item::Kin)); v.extend([Item::Copy, Item::Cut, Item::Desk]);
        self.link = app.filter(|k| is_link(k)); match kind { Kind::Installed => v.push(Item::Remove), Kind::Loose => v.push(Item::Delete), _ => {} } v.extend([Item::Props, Item::Others]); self.called = name.into(); self.target = path.clone(); self.about = path; v
    }
    /// The last lines for a program: our other apps, uninstalling, and Windows' own.
    fn of_app(&mut self, app: usize) -> Vec<Item> {
        let a = &self.apps[app]; let store = matches!(a.how, How::Store(_)); let disk = |s: &str| s.contains(":\\"); let exe = if let How::Direct { exe, .. } = &a.how { exe.clone() } else { String::new() };
        self.about = about(a); self.called = a.name.clone(); self.link = Some(a.key.clone()).filter(|k| is_link(k)); if a.key == apps::BIN { self.kins.clear(); self.target = exe; return vec![Item::Power(Power::Bin), Item::Desk, Item::Others]; }
        let kind = if store { Kind::Installed } else { self.installed.of(&exe, &a.name) }; let mut v = vec![]; self.kins = if exe.is_empty() { vec![] } else { self.kin.of(&exe, false).into_iter().filter(|k| k.name == "Saihai").collect() }; v.extend((0..self.kins.len()).map(Item::Kin)); self.target = exe;
        if !store { v.push(Item::Path); } v.push(Item::Desk);
        match kind { Kind::Installed | Kind::Unknown if !a.aside => v.push(Item::Remove), Kind::Loose if is_link(&self.about) || disk(&self.about) && !a.loose => v.push(Item::Delete), _ => {} } if !store && disk(&self.about) { v.push(Item::Props); } v.push(Item::Others); v
    }
    /// What other programs offer has come. Nothing that stands in our own menu already.
    pub fn set_theirs(&mut self, asked: u32, v: Vec<Entry>) -> bool {
        if asked != self.asked { return false; } let Some(s) = self.small.as_mut().filter(|s| s.items.contains(&Item::Waits)) else { return false };
        let has = |i: Item| self.had.contains(&i); let known = |e: &Entry| match e.verb.to_ascii_lowercase().as_str() { "open" | "opennew" | "explore" | "opencontaining" | "openfilelocation" | "refresh" => true, "properties" => has(Item::Props), "runas" => has(Item::Admin), "copyaspath" => has(Item::Path), "copy" => has(Item::Copy), "cut" => has(Item::Cut), "delete" => has(Item::Delete), "link" => has(Item::Desk), "openas" => has(Item::With), "empty" => has(Item::Power(Power::Bin)), "pintostartscreen" | "unpinfromstart" => true, _ => false };
        let near = |e: &Entry| self.kins.iter().any(|k| k.words == e.words || k.name == e.words) || e.verb.eq_ignore_ascii_case("shimatsu") || self.kin.remove.as_ref().is_some_and(|w| w.words == e.words); let mut items: Vec<Item> = v.iter().enumerate().filter(|(_, e)| e.of.is_none() && !known(e) && !near(e)).map(|(i, _)| Item::Their(i)).take(18).collect(); items.push(Item::More);
        s.pick = s.pick.map(|p| if s.items.get(p) == Some(&Item::More) { items.len() - 1 } else { 0 }); s.items = items; self.theirs = v; self.down = None; self.came = Some(std::time::Instant::now()); true
    }
    fn kindred(&mut self, k: usize, w: usize) { if let Some((e, a)) = self.kins.get(k).and_then(|k| k.ways.get(w)).and_then(|w| Some((w.exe.clone(), crate::kin::words(w, &self.target)?))) { self.jobs.push(Job::Run(e, a)); self.jobs.push(Job::Hide); } }
    pub fn wheel(&mut self, n: i32) { self.small = None; if self.view == View::Home && self.look == Look::Ten && self.list.has(self.mouse.0, self.mouse.1) { self.list_at = (self.list_at - 3 * n).clamp(0, self.list_most); return; } self.scroll = (self.scroll - n).clamp(0, self.most); }

    // ---- drawing ----

    /// The logo in the theme's colours.
    fn logo(&mut self, x: i32, y: i32, px: i32) { if let Some(p) = crate::logo::pic(px) { self.cv.picture(x, y, p.w, p.h, &p.px); } }
    /// Whether the empty field waits for the first letter, because somebody clicked it.
    fn here(&self) -> bool { self.field_on && self.ask.is_empty() && self.sel.is_none() && self.ring.is_none() && self.naming.is_none() }
    fn type_line(&mut self, r: R) { let (r, old) = self.cv.grab(r.and(self.cv.clip)); if r.w > 0 && r.h > 0 { self.cv.fill(r, c::acc()); self.type_at = Some((r, old, true)); } }
    /// Whether there is a line that may blink. Not while something lies over the menu.
    pub fn has_line(&self) -> bool { self.type_at.is_some() && self.small.is_none() && self.sure.is_none() && self.drag.is_none() }
    /// The line comes or goes. Nothing else is drawn for it.
    pub fn blink(&mut self) -> Option<R> { if !self.has_line() { return None; } let (r, old, on) = self.type_at.as_mut()?; *on = !*on; let r = *r; if *on { self.cv.fill(r, c::acc()); } else { let w = self.cv.w; let p = self.cv.pixels(); for y in 0..r.h { let (a, b) = (((r.y + y) * w + r.x) as usize, (y * r.w) as usize); p[a..a + r.w as usize].copy_from_slice(&old[b..b + r.w as usize]); } } Some(r) }

    pub fn keep_ground(&mut self) { let all = R::new(0, 0, self.cv.w, self.cv.h); self.cv.clip = all; self.back(all); self.keep(); }
    /// Keeps what is on the screen now, before something new is drawn. For a new page it is `keep_ground`, only what everything stands on: words of two pages over
    /// each other can't be read.
    pub fn keep(&mut self) { let mut v = std::mem::take(&mut self.was); v.clear(); v.extend_from_slice(self.cv.pixels()); self.was = v; }
    /// What was drawn since comes softly, from `t` on. False if nothing changed.
    pub fn soften(&mut self, rise: i32, t: f64) -> bool { self.soft = crate::motion::Soft::new(&mut self.cv, &self.was, rise); self.softer(t).is_some() }
    /// Its next picture, 1 is the last and exactly how the menu looks at rest. Says what was drawn.
    pub fn softer(&mut self, t: f64) -> Option<R> { let s = self.soft.take()?; let r = s.draw(&mut self.cv, t); if t < 1.0 { self.soft = Some(s); } Some(r) }
    /// While nobody looks nothing old is needed.
    pub fn forget_old(&mut self) { self.was = Vec::new(); self.soft = None; }
    /// How what somebody just did comes on the screen: at once (None), as a light, or as a new page. Letters, the wheel and dragging come at once: there every moment counts, and lists that lie over each other can't be read.
    pub fn comes(&self, what: &str) -> Option<bool> { let page = self.stood.0 != self.view; let same = self.stood == (self.view, self.scroll, self.ask.len()); let hand = matches!(what, "lit" | "click" | "right" | "hover" | "key"); if self.drag.as_ref().is_some_and(|d| d.3) || !(hand && (page || same)) { None } else { Some(page) } }

    pub fn draw(&mut self, w: i32, h: i32) {
        self.type_at = None; self.soft = None;
        self.cv.resize(w, h); self.cv.clip = R::new(0, 0, w, h); let all = R::new(0, 0, w, h); if let Some(t) = &mut self.cv.told { t.clear(); } self.back(all); self.spots.clear();
        match self.view { View::Home => self.home(all), _ => self.board(all) }
        if let Some((i, sx, sy, true)) = self.drag { if let Some(p) = self.pins.get(i) { let (x, y) = self.mouse; let _ = (sx, sy); if let Some(pic) = self.at.get(&p.key).and_then(|a| self.apps[*a].pic.clone()) { self.cv.picture(x - pic.w / 2, y - pic.h / 2, pic.w, pic.h, &pic.px); } } }
        // A newer Noren: a small light at every way to the settings.
        if self.view != View::Set && matches!(self.fresh_, Fresh::There(_) | Fresh::Ready(_)) { let d = self.cv.px(9.0); let v: Vec<R> = self.spots.iter().filter(|s| s.1 == Act::Go(View::Set)).map(|s| s.0).collect(); for r in v { self.cv.round(R::new(r.x + (r.w + self.cv.px(16.0)).min(r.w * 2 - d * 2) / 2, r.y + (r.h - self.cv.px(16.0)) / 2 - d / 3, d, d), d as f32 / 2.0 / self.cv.scale, c::acc()); } }
        self.ringed(); self.little(); // the frame is Windows' own (DWMWA_BORDER_COLOR): round it by ourselves cost most of the time
        // What lies under the mouse now is found out by its next move, which then lights it. Said here already, that move would change nothing.
        self.stood = (self.view, self.scroll, self.ask.len());
    }
    /// What everything stands on: the theme's colour, or one's own picture behind it while nobody types.
    fn back(&mut self, r: R) {
        let (w, h) = (self.cv.w, self.cv.h); let Some(p) = self.behind.clone().filter(|_| self.view == View::Home) else { self.cv.fill(r, c::ground()); return }; let key = (w, h, c::index(), Arc::as_ptr(&p) as usize);
        if self.ground.as_ref().is_none_or(|g| g.0 != key) { self.ground = Some((key, crate::wall::ground(&p, w, h))); } let r = r.and(self.cv.clip); let from = &self.ground.as_ref().unwrap().1; let to = self.cv.pixels(); for y in r.y..r.bottom() { let l = (y * w + r.x) as usize..(y * w + r.right()) as usize; to[l.clone()].copy_from_slice(&from[l]); }
    }
    fn spot(&mut self, r: R, a: Act) { if let Some(y) = self.laying { self.laid.push((r.y - y, r.h, a.clone())); } let v = r.and(self.cv.clip); /* Of one that only peeks in at the edge nobody can read what it is. */ if v.w > 0 && v.h > 0 && v.h >= r.h.min(self.cv.px(14.0)) { self.spots.push((v, a)); } }
    fn lit(&self, a: &Act) -> bool { self.hot.as_ref() == Some(a) && self.small.is_none() && !matches!(self.drag, Some((_, _, _, true))) }
    /// An app's icon, or its first letter until that is there.
    fn face(&mut self, app: Option<usize>, name: &str, r: R) {
        let pic = app.and_then(|a| self.apps[a].pic.clone());
        let pic = match pic { Some(p) if p.w != r.w => Some(self.tiny.entry((Arc::as_ptr(&p) as usize, r.w)).or_insert_with(|| Arc::new(apps::shrink(&p, r.w))).clone()), p => p };
        match pic { Some(p) => self.cv.picture(r.x, r.y, p.w, p.h, &p.px), None => { self.cv.round(r, 9.0, c::btn()); let c = name.chars().next().map(|c| c.to_uppercase().to_string()).unwrap_or_default(); self.cv.text_c(f(r.w as f32 / self.cv.scale * 0.45, true), r, c::soft(), &c); } }
    }
    fn curtain(&mut self, r: R, open: f32) { crate::cloth::curtain(&mut self.cv, r, crate::cloth::Hang { open, far: [10.4, 19.5, 26.0], slim: 0.0, letter: 33.0 }); }
    /// A name in one line, or in two if it is long.
    fn two(&mut self, r: R, c: u32, s: &str) {
        let half = R::new(r.x, r.y, r.w, r.h / 2); if self.cv.width(TILE, s) <= r.w { self.cv.text_c(TILE, half, c, s); return; }
        let cut = s.char_indices().filter(|(_, c)| *c == ' ' || *c == '-').map(|(i, _)| i + 1).filter(|i| self.cv.width(TILE, s[..*i].trim_end()) <= r.w).last();
        match cut { Some(i) => { self.cv.text_c(TILE, half, c, s[..i].trim_end()); self.short(R::new(r.x, r.y + r.h / 2, r.w, r.h / 2), c, &s[i..]); } None => self.short(half, c, s) }
    }
    fn short(&mut self, r: R, c: u32, s: &str) { if self.cv.width(TILE, s) <= r.w { self.cv.text_c(TILE, r, c, s) } else { self.cv.text(TILE, r, c, s); } }
    fn bar(&mut self, r: R, rows: i32, fit: i32) { let h = (r.h * fit / rows.max(1)).max(self.cv.px(24.0)); let y = r.y + (r.h - h) * self.scroll / self.most.max(1); self.cv.round(R::new(r.x, y, r.w, h), 2.0, c::edge()); }
    /// The command board: what it turns into while one types. All apps and the settings look the same way.
    fn board(&mut self, all: R) {
        let k = self.cv.scale; let px = |v: f32| (v * k).round() as i32; let mut r = all; let strip = r.lead(px(70.0)); self.cv.fill(strip, c::side()); self.cv.fill(R::new(strip.right() - px(1.0), strip.y, px(1.0), strip.h), c::edge());
        let z = px(40.0); self.logo(strip.x + (strip.w - z) / 2, strip.y + px(16.0), z);
        for (i, (s, v)) in [(STAR, View::Home), (GRID, View::All), (GEAR, View::Set)].into_iter().enumerate() { let b = R::new(strip.x + px(10.0), strip.y + px(70.0 + i as f32 * 58.0), px(50.0), px(50.0)); let a = Act::Go(v); let on = self.view == v; let lit = self.lit(&a); if on || lit { self.cv.round(b, 10.0, if on { c::tint() } else { c::btn() }); } self.cv.icon(s, b.x + px(13.0), b.y + px(13.0), px(24.0), if on { c::acc() } else { c::soft() }); self.spot(b, a); }
        let foot = r.foot(px(48.0)); let mut r = R::new(r.x + px(18.0), r.y, r.w - px(36.0), r.h);
        let mut top = r.top(px(80.0)); top.lead(px(14.0)); self.field = top; self.cv.icon(path::SEARCH, top.x, top.y + px(28.0), px(24.0), c::acc()); top.lead(px(40.0)); self.caret = (top.x, top.y + px(26.0));
        if self.here() { self.type_line(R::new(top.x, top.y + px(24.0), px(2.0), px(32.0))); } else if self.ask.is_empty() { self.cv.text(BIG, top, c::soft(), if self.view == View::Set { tr("Settings") } else { tr("All apps") }); } else { let ask = self.ask.clone(); let wide = self.cv.width(BIG, &ask); let old = self.cv.clip(top); let off = (wide - top.w + px(10.0)).max(0); self.cv.text(BIG, R::new(top.x - off, top.y, wide + 4, top.h), c::ink(), &ask); let sp = if ask.ends_with(' ') { px(6.0) } else { 0 }; let x = (top.x - off + wide + sp + px(3.0)).min(top.right() - px(3.0)); self.type_line(R::new(x, top.y + px(24.0), px(2.0), px(32.0))); self.cv.unclip(old); self.caret = (x, top.y + px(26.0)); }
        match self.view { View::Set => self.settings(r), _ => self.list(r) }
        self.cv.fill(R::new(foot.x, foot.y, foot.w, px(1.0)), c::edge()); let mut t = R::new(foot.x + px(32.0), foot.y, foot.w - px(64.0), foot.h);
        if let Some((s, bad)) = self.said.clone() { self.cv.text(TEXT, t, if bad { c::bad() } else { c::acc() }, &s); } else { let (o, p, a, b) = (("Enter", tr("open||beside the Enter key")), ("Ctrl P", tr("pin or unpin")), ("Ctrl Shift Enter", tr("as administrator")), ("Esc", tr("back||beside the Esc key"))); let mut hints = match self.view { View::Set => vec![b], _ => vec![o, p, a, b] };
            // Those that have no room go, the longest first.
            while hints.len() > 2 && hints.iter().map(|(a, b)| self.cv.width(HEAD, &keys(a)) + self.cv.width(SMALLER, b) + px(31.0)).sum::<i32>() - px(24.0) > t.w { hints.remove(hints.len() - 2); } for (a, b) in hints { let a = keys(a); let w = self.cv.text(HEAD, t, c::ink(), &a); t.lead(w + px(7.0)); let w = self.cv.text(SMALLER, t, c::soft(), b); t.lead(w + px(24.0)); } }
        if self.naming.is_some() || self.sure.is_some() { let b = R::new(all.x, all.bottom() - px(62.0), all.w, px(62.0)); self.spot(b, Act::Nothing); self.feet(b); }
    }
    fn list(&mut self, mut r: R) {
        let k = self.cv.scale; let px = |v: f32| (v * k).round() as i32; r.foot(px(8.0)); let find = self.view == View::Find; let rh = px(44.0);
        let n = if find { self.found.len() } else { self.lines.len() }; let fit = (r.h / rh).max(1); self.fit = fit as usize; self.most = (n as i32 - fit).max(0); self.scroll = self.scroll.clamp(0, self.most);
        if self.most > 0 { let b = R::new(r.right() + px(6.0), r.y, px(5.0), rh * fit); self.bar(b, n as i32, fit); }
        let from = self.scroll as usize; let mut nth = (0..from.min(n)).filter(|i| find && !self.heading(*i)).count();
        for i in from..n.min((self.scroll + fit) as usize) {
            let b = R::new(r.x, r.y + (i as i32 - self.scroll) * rh, r.w, rh); let t = R::new(b.x + px(16.0), b.y + px(8.0), b.w - px(32.0), b.h - px(8.0));
            let row = if find { self.found[i].clone() } else { match self.lines[i] { Line::App(a) => Row::App(a), Line::Head(c) => { self.cv.text(HEAD, t, c::acc(), &c.to_string()); continue; } } };
            match row { Row::Head(s) => { self.cv.text(HEAD, t, c::acc(), tr(s)); continue; } Row::Files => { let (a, z) = self.about_files(); let mut t = t; let w = self.cv.text(HEAD, t, c::acc(), a); t.lead(w + px(16.0)); let f = self.cv.sized(SMALLER, t.w, &z); self.cv.text_r(f, t, c::soft(), &z); continue; } _ => {} }
            nth += 1; let a = Act::Row(i); let busy = self.busy.is_some() && self.busy == self.key_of(&row); let sel = self.sel == Some(i);
            if sel || busy || self.down.as_ref() == Some(&a) { self.cv.round(b, 9.0, c::tint()); self.cv.round(R::new(b.x, b.y, px(3.0), b.h), 1.5, c::acc()); } else if self.lit(&a) { self.cv.round(b, 9.0, c::sheet()); }
            let s = px(SMALL); let p = R::new(b.x + px(16.0), b.y + (b.h - s) / 2, s, s); let mut t = R::new(b.x + px(60.0), b.y, b.w - px(76.0), b.h); self.spot(b, a);
            if find && nth <= 9 { let hint = t.tail(px(56.0)); self.cv.text_r(SMALLER, hint, c::soft(), &if sel { keys("Enter") } else { keys(&format!("Ctrl {nth}")) }); } else if find { t.tail(px(56.0)); }
            let slim = 200f32.min(t.w as f32 / k * 0.45);
            let sign = |m: &mut Menu, d: &'static str, c: u32| { let z = px(21.0); m.cv.icon(d, p.x + (p.w - z) / 2, p.y + (p.h - z) / 2, z, c); };
            let kind = |m: &mut Menu, t: &mut R, w: f32, s: &str| { let z = t.tail(px(w)); m.cv.fit(SMALLER, R::new(z.x + px(14.0), z.y, z.w - px(20.0), z.h), if busy { c::acc() } else { c::soft() }, if busy { tr("Starting…") } else { s }); };
            match row {
                Row::App(x) => { let (name, how) = (self.apps[x].name.clone(), match &self.apps[x].how { How::Store(_) => tr("Store app"), _ if self.apps[x].aside => tr("Belongs to a program"), How::Direct { .. } => tr("App"), _ => tr("Opened by Windows") }); self.face(Some(x), &name, p); kind(self, &mut t, slim, how); if find { self.marked(t, &name); } else { self.cv.text(TEXT, t, c::ink(), &name); } }
                Row::More(c) => { sign(self, path::DOWN, c::soft()); self.cv.text(TEXT, t, c::soft(), &count!("{n} more apps", c)); }
                Row::Page(x) => { sign(self, GEAR, c::soft()); kind(self, &mut t, slim, if PAGES[x].open.starts_with("ms-") { tr("Settings") } else { tr("Windows' older settings") }); self.marked(t, tr(PAGES[x].name)); }
                Row::Sum => { let (q, v) = self.sum.clone().unwrap_or_default(); sign(self, SUM, c::acc()); let c = t.tail(px(110.0)); self.cv.text_r(SMALLER, c, c::soft(), tr("copies it||beside the Enter key, in a sum")); let need = self.cv.width(STRONG, &v) + px(30.0); let w = self.cv.width(TEXT, &q).min(t.w - need); let l = t.lead(w + px(2.0)); self.cv.text(TEXT, l, c::soft(), &q); let e = t.lead(px(26.0)); self.cv.text_c(TEXT, e, c::soft(), "="); self.cv.text(STRONG, t, c::ink(), &v); }
                Row::File(x) => { let h = self.files[x].clone(); sign(self, picture_of(&h.name, h.dir), if h.dir { c::acc() } else { c::soft() }); let w = 330f32.min(t.w as f32 / k * 0.45); let way = self.shorter(&h.folder, px(w - 34.0)); kind(self, &mut t, w, &way); self.marked(t, &h.name); }
                _ => {}
            }
        }
    }
    fn key_of(&self, r: &Row) -> Option<String> { match r { Row::App(a) => Some(self.apps[*a].key.clone()), Row::File(f) => Some(self.files[*f].path()), Row::Page(p) => Some(page_key(&PAGES[*p])), _ => None } }
    /// The heading above the files, and what is known about the search.
    fn about_files(&self) -> (&'static str, String) {
        let n = self.files.len() as u64; let z = match self.how {
            find::How::Failed => tr("The search for files doesn't work just now.").into(), find::How::Reading(c) => fill!("Reading the drives, only this once: {n} names so far", n = words::number(c)), find::How::Opening => tr("Opening the list of files…").into(),
            _ if self.waits && n == 0 => tr("Looking…").into(), _ if self.waits => String::new(), _ if n == 0 => tr("Nothing found").into(), _ if self.all > n => fill!("{a} found, the first {n} are here", a = words::number(self.all), n = n), _ => fill!("{n} found", n = n) };
        (tr("Files and folders"), z)
    }
    /// A long way, with the middle left out: its beginning and its end say most.
    fn shorter(&mut self, s: &str, w: i32) -> String {
        if self.cv.width(SMALLER, s) <= w { return s.into(); } let p: Vec<&str> = s.split('\\').collect();
        for cut in 1..p.len().saturating_sub(1) { let t = format!("{}\\…\\{}", p[0], p[1 + cut..].join("\\")); if self.cv.width(SMALLER, &t) <= w { return t; } } s.into()
    }
    /// A name with what was typed in it in colour, if it stands there letter for letter.
    fn marked(&mut self, r: R, name: &str) {
        let ask = apps::plain(self.ask.trim()); if ask.is_empty() { self.cv.fit(TEXT, r, c::ink(), name); return; } let low: Vec<char> = name.chars().collect(); let n = ask.chars().count(); let at = (0..=low.len().saturating_sub(n)).filter(|i| *i == 0 || !low[i - 1].is_alphanumeric()).chain(0..=low.len().saturating_sub(n)).find(|i| low.len() >= i + n && apps::plain(&low[*i..i + n].iter().collect::<String>()) == ask);
        let Some(i) = at.filter(|_| self.cv.width(STRONG, name) <= r.w) else { self.cv.fit(TEXT, r, c::ink(), name); return };
        let (a, b, c): (String, String, String) = (low[..i].iter().collect(), low[i..i + n].iter().collect(), low[i + n..].iter().collect()); let mut x = r.x as f32; let line = TEXT.px * 1.4;
        for (t, font, col) in [(a, TEXT, c::ink()), (b, STRONG, c::acc()), (c, TEXT, c::ink())] { if t.is_empty() { continue; } let u: Vec<u16> = t.encode_utf16().collect(); let p = self.cv.place(&u, font, &[], None, line, 0.0); let y = r.y as f32 + ((r.h as f32 - p.h) / 2.0).round(); self.cv.draw(&p, x, y, |_| col); x += p.w; }
    }
    /// The little menu of the right mouse button.
    fn little(&mut self) {
        let Some(s) = &self.small else { return }; let k = self.cv.scale; let px = |v: f32| (v * k).round() as i32; let (items, x, y, pick) = (s.items.clone(), s.x, s.y, s.pick); let groups = self.groups();
        let two = items.iter().any(|i| matches!(i, Item::BarPin | Item::BarUnpin)); let v: Vec<(&'static str, String)> = items.iter().map(|it| match it { Item::Open => (path::RIGHT, tr("Open||a program or file").into()), Item::Admin => (path::LOCK, tr("Run as administrator").into()), Item::Pin => (path::PIN, if two { tr("Pin to Start") } else { tr("Pin") }.into()), Item::Unpin => (path::PIN, if two { tr("Unpin from Start") } else { tr("Unpin") }.into()), Item::BarPin => (path::PIN, tr("Pin to taskbar").into()), Item::BarUnpin => (path::PIN, tr("Unpin from taskbar").into()), Item::Show => (path::FOLDER, tr("Show its folder").into()), Item::Path => (path::PASTE, tr("Copy its path").into()), Item::Behind => (path::PALETTE, tr("Put it behind the menu").into()),
            Item::Doc(d) => self.recent.get(*d).map_or((path::NOTE, String::new()), |r| (picture_of(&r.name, r.dir), r.name.clone())), Item::To(g) => (GRID, match groups.get(*g) { Some(g) if !g.is_empty() => fill!("Into {g}||a group", g = g), _ => tr("Out of the group").into() }), Item::Group => (path::PLUS, tr("Into a new group…").into()), Item::Rename => (path::NOTE, tr("Another name…").into()), Item::Apart => (path::CLOSE, tr("Take the group apart").into()),
            Item::Kin(n) => self.kins.get(*n).map_or((GRID, String::new()), |x| (kin_sign(x.name), x.words.clone())), Item::Way(n, w) => self.kins.get(*n).map_or((GRID, String::new()), |x| (kin_sign(x.name), x.ways[*w].words.clone())),
            Item::Remove => (path::CLOSE, if self.kin.remove.is_some() && self.link.is_some() { tr("Uninstall with Shimatsu") } else { tr("Uninstall in Windows' settings") }.into()), Item::With => (GRID, tr("Open with…").into()), Item::Props => (path::INFO, tr("Properties").into()), Item::More => (path::MORE, tr("Windows' own menu…").into()), Item::Copy => (path::PASTE, tr("Copy||a file, to put it elsewhere").into()), Item::Cut => (path::NOTE, tr("Cut||a file, to put it elsewhere").into()), Item::Delete => (path::CLOSE, if is_link(&self.about) { tr("Delete the shortcut") } else { tr("Delete||a file, into the bin") }.into()), Item::Desk => (SCREEN, tr("Shortcut on the desktop").into()),
            Item::Others => (path::MORE, tr("More…||what other programs offer").into()), Item::Waits => (path::MORE, tr("Looking…||for what other programs offer").into()), Item::Their(n) => self.theirs.get(*n).map_or((GRID, String::new()), |e| (GRID, e.words.clone())),
            Item::Day(d) => (if *d == self.day { path::CHECK } else { "" }, { let s = d.write(&crate::date::sample(crate::date::today()), self.weekday); if *d == crate::date::Day::Windows { format!("{}: {s}", tr("Like Windows")) } else { s } }),
            Item::Power(p) => match p { Power::Restart => (AGAIN, tr("Restart").into()), Power::SignOut => (OUT, tr("Sign out").into()), Power::Sleep => (MOON, tr("Sleep").into()), Power::Lock => (path::LOCK, tr("Lock").into()), Power::ShutDown => (POWER, tr("Shut down").into()), Power::Bin => (path::CLOSE, tr("Empty…||the recycle bin").into()) } }).collect();
        let most = v.iter().map(|x| self.cv.width(TEXT, &x.1)).max().unwrap_or(0) + px(64.0); let (w, step) = (most.clamp(px(200.0), px(360.0)), px(if matches!(items.first(), Some(Item::Day(_))) { 32.0 } else { 40.0 }).min((self.cv.h - px(36.0)) / v.len().max(1) as i32)); let h = step * v.len() as i32 + px(12.0);
        let b = R::new(x.min(self.cv.w - w - px(12.0)).max(px(8.0)), y.min(self.cv.h - h - px(12.0)).max(px(8.0)), w, h); self.cv.shadow(b); self.cv.boxed(b, 11.0, c::btn(), c::edge(), 1.0); self.spot(b, Act::Nothing);
        // What lies below it isn't read out with its lines.
        if let Some(t) = &mut self.cv.told { t.clear(); }
        for (i, (s, t)) in v.into_iter().enumerate() { let r = R::new(b.x + px(6.0), b.y + px(6.0) + i as i32 * step, w - px(12.0), step); let a = Act::Item(i); if i > 0 && part(&items[i]) != part(&items[i - 1]) { self.cv.fill(R::new(r.x + px(10.0), r.y, r.w - px(20.0), 1), c::edge()); } if matches!(items[i], Item::Others) || matches!(items[i], Item::Their(n) if self.theirs.get(n).is_some_and(|e| e.id == 0)) || matches!(items[i], Item::Kin(n) if self.kins.get(n).is_some_and(|k| k.ways.len() > 1)) { let d = px(12.0); self.cv.icon(path::RIGHT, r.right() - d - px(8.0), r.y + (step - d) / 2, d, c::soft()); } if self.hot.as_ref() == Some(&a) || pick == Some(i) { self.cv.round(r, 8.0, c::tint()); } if !s.is_empty() { self.cv.icon(s, r.x + px(10.0), r.y + (step - px(18.0)) / 2, px(18.0), if s == path::CHECK { c::acc() } else { c::soft() }); } self.cv.fit(TEXT, R::new(r.x + px(40.0), r.y, r.w - px(46.0), r.h), c::ink(), &t); self.spot(r, a); }
    }
    /// For tests: where something is on the screen.
    #[cfg(test)]
    pub fn acts(&self) -> Vec<Act> { self.spots.iter().map(|s| s.1.clone()).filter(|a| !matches!(a, Act::Row(_) | Act::App(_) | Act::Pin(_) | Act::Arrow(_) | Act::Nothing | Act::Item(_))).collect() }
    #[cfg(test)]
    pub fn pin_line(&self) -> usize { self.small.as_ref().unwrap().items.iter().position(|i| *i == Item::Pin).unwrap() }
    #[cfg(test)]
    pub fn spots_at(&self, x: i32, y: i32) -> Option<Act> { self.under(x, y) }
    #[cfg(test)]
    pub fn row_named(&self, n: &str) -> usize { self.lines.iter().position(|l| matches!(l, Line::App(a) if self.apps[*a].name == n)).unwrap() }
    #[cfg(test)]
    pub fn rows(&self) -> &[Row] { &self.found }
    #[cfg(test)]
    pub fn scroll_to_end(&mut self) { self.scroll = self.most; }
    pub fn spot_of(&self, a: &Act) -> Option<R> { self.spots.iter().find(|s| s.1 == *a).map(|s| s.0) }
}
fn head(p: &str) -> char { match p.chars().next() { Some(c) if c.is_alphabetic() => c.to_uppercase().next().unwrap_or(c), _ => '#' } }
fn page_key(p: &pages::Page) -> String { format!("page {}", p.open) }
/// Whether running it as administrator makes sense.
fn program(name: &str) -> bool { let n = name.to_ascii_lowercase(); [".exe", ".msi", ".bat", ".cmd"].iter().any(|e| n.ends_with(e)) }
/// The path of a program, or its name in Windows' list of all apps.
fn about(a: &App) -> String { match &a.how { _ if a.key.contains(":\\") => a.key.clone(), How::Direct { exe, .. } => exe.clone(), How::Shell(s) => s.clone(), How::Store(i) => format!("shell:AppsFolder\\{i}") } }
fn is_link(p: &str) -> bool { p.to_ascii_lowercase().ends_with(".lnk") }
fn kin_sign(n: &str) -> &'static str { match n { "Zakki" => path::NOTE, "Shoko" => BOX, "Saihai" => path::LOCK, "kaido" => path::FOLDER, _ => GRID } }
/// Lines that belong together. Between two parts there is a thin line.
fn part(i: &Item) -> u8 { match i { Item::To(_) | Item::Group => 1, Item::Kin(_) => 2, Item::Their(_) => 7, Item::Path | Item::Copy | Item::Cut | Item::Desk => 6, Item::Remove | Item::Delete | Item::Power(Power::Bin) => 3, Item::Props | Item::Others | Item::More => 4, Item::Doc(_) => 5, /* In words, as Windows has it, in numbers. */ Item::Day(crate::date::Day::Windows) => 8, Item::Day(d) if d.numbers() => 9, _ => 0 } }
fn picture_of(name: &str, dir: bool) -> &'static str { if dir { return path::FOLDER; } match disk::kind_of(name) { Sort::Picture => PICTURE, Sort::Film => FILM, Sort::Sound => MUSIC, Sort::Code => path::CODE, Sort::Packed => BOX, Sort::Program => GRID, Sort::Making => STAR, _ => path::NOTE } }

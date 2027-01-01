//! The left side: places somebody picks, what they use often, the drives, and Kaidō's own buttons. Everything there can be dragged into any
//! order, folded away, taken off and brought back. How it stands is kept in `side.txt`, what is used often in `often.txt`, both only on this PC.
use super::*;
use crate::{gfx::{BODY, CAPTION}, path, theme::*};
use std::{collections::BTreeMap, sync::Mutex};

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Tool { Search, Bin, Space, Problems, Settings }
const TOOLS: [(Tool, &str); 5] = [(Tool::Search, "search"), (Tool::Bin, "bin"), (Tool::Space, "space"), (Tool::Problems, "problems"), (Tool::Settings, "settings")];
/// One thing that stands where somebody put it: a folder of Windows by its English name, any other folder, or a button of Kaidō.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub enum One { Known(String), Path(String), Tool(Tool) }
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Group { Places, Often, Drives, /** Kaidō's own buttons at the very bottom. They have no heading, only a small arrow, and nothing can stand below them. */ Buttons }
const GROUPS: [(Group, &str, bool); 4] = [(Group::Places, "places", true), (Group::Often, "often", true), (Group::Drives, "drives", false), (Group::Buttons, "buttons", false)];
/// What can be taken along there.
#[derive(Clone, PartialEq, Debug)]
pub enum What { One(One), Often(String), Drive(String), Group(Group) }
/// Before what it would stand. None: at the end.
#[derive(Clone, PartialEq, Debug)]
pub enum To { Top(Option<One>), Foot(Option<One>), Drives(Option<String>), Groups(Option<Group>), /** Among those that are pinned under what is used often. */ Often(Option<String>) }
/// One of them under the mouse button. Only letting go without having moved is a click.
pub struct Lift { what: What, act: Act, from: (i32, i32), pub on: bool, /** Where it would go, and how high the line for that stands. */ pub to: Option<(To, i32)> }
/// How often somebody was there. An older visit counts less: half of it is left after two weeks.
#[derive(Clone, PartialEq, Debug)]
struct Habit { path: String, file: bool, much: f64, last: u64 }
impl Habit { fn now(&self, t: u64) -> f64 { self.much * 0.5f64.powf(t.saturating_sub(self.last) as f64 / (14.0 * 86400.0)) } }

pub struct Side { groups: Vec<(Group, bool)>, top: Vec<One>, foot: Vec<One>, /** Taken off, and easy to bring back. */ away: Vec<One>, drives: Vec<String>, /** Never among what is used often. */ not: Vec<String>, /** Always there, before what is counted. True: a file. */ pins: Vec<(String, bool)>, habits: Vec<Habit>, often: Vec<(String, bool)>,
    // How it was drawn: what stands where, all of the upper part also where one has to roll to, that part, and how far it is rolled and could be.
    at: Vec<(R, What)>, all: Vec<(i32, i32, Act)>, upper: R, whole: R, roll: i32, most: i32, /** Where the buttons begin, and whether they were folded away. */ foot_y: i32, shut: bool, /** A folded group that opened because something was held over it. */ spring: Option<(Group, Instant, bool)>,
    /** The folder one is in, and since when. */ stay: Option<(String, Instant)>, /** What was opened last. */ ran: Option<String> }

const FIRST_LINE: &str = "Kaido side 1";
impl One {
    fn write(&self) -> String { match self { One::Known(n) => format!("known {n}"), One::Path(p) => format!("path {p}"), One::Tool(t) => format!("tool {}", TOOLS.iter().find(|x| x.0 == *t).unwrap().1) } }
    fn read(s: &str) -> Option<One> { let (k, v) = s.split_once(' ')?; if v.is_empty() { return None; } match k { "known" => Some(One::Known(v.into())), "path" => Some(One::Path(v.into())), "tool" => TOOLS.iter().find(|x| x.1 == v).map(|x| One::Tool(x.0)), _ => None } }
}
/// The English name without what is only for translators.
fn short(n: &str) -> &str { n.split("||").next().unwrap_or(n) }
fn same(a: &str, b: &str) -> bool { lowly(a) == lowly(b) }

impl Side {
    fn new() -> Side { Side { groups: GROUPS.map(|g| (g.0, g.2)).to_vec(), top: vec![], foot: vec![], away: vec![], drives: vec![], not: vec![], pins: vec![], habits: vec![], often: vec![], at: vec![], all: vec![], upper: R::default(), whole: R::default(), roll: 0, most: 0, foot_y: i32::MAX, shut: false, spring: None, stay: None, ran: None } }
    pub fn load() -> Side { let read = |f: &str| std::fs::read_to_string(bin::home().join(f)).unwrap_or_default(); let mut s = Side::parse(&read("side.txt")); s.habits = habits(&read("often.txt")); s }
    /// What a newer Kaidō wrote and nobody knows here is left out. Nothing stands there twice.
    fn parse(s: &str) -> Side {
        let mut d = Side::new(); let mut l = s.lines(); if l.next() != Some(FIRST_LINE) { return d; } let mut had: HashSet<One> = HashSet::new(); let mut groups: Vec<(Group, bool)> = vec![];
        for (k, v) in l.take(2000).filter_map(|l| l.split_once(' ')) { match k {
            "group" => if let Some((g, open)) = v.split_once(' ').and_then(|(n, o)| GROUPS.iter().find(|g| g.1 == n).map(|g| (g.0, o == "open"))) { if !groups.iter().any(|x| x.0 == g) { groups.push((g, open)); } },
            "top" | "foot" | "away" => if let Some(o) = One::read(v).filter(|o| had.insert(o.clone())) { match k { "top" => &mut d.top, "foot" => &mut d.foot, _ => &mut d.away }.push(o); },
            "drive" => d.drives.push(v.into()), "not" => d.not.push(v.into()), "pin" => if let Some((k @ ("d" | "f"), p)) = v.split_once(' ') { if !p.is_empty() && d.pins.len() < PINS && !d.pins.iter().any(|x| same(&x.0, p)) { d.pins.push((p.into(), k == "f")); } }, _ => {} } }
        for g in GROUPS { if !groups.iter().any(|x| x.0 == g.0) { groups.push((g.0, g.2)); } } d.groups = groups; d
    }
    fn text(&self) -> String {
        let mut s = format!("{FIRST_LINE}\n"); for (g, open) in &self.groups { s += &format!("group {} {}\n", GROUPS.iter().find(|x| x.0 == *g).unwrap().1, if *open { "open" } else { "folded" }); }
        for (k, v) in [("top", &self.top), ("foot", &self.foot), ("away", &self.away)] { for o in v { s += &format!("{k} {}\n", o.write()); } } for d in &self.drives { s += &format!("drive {d}\n"); } for n in &self.not { s += &format!("not {n}\n"); } for (p, f) in &self.pins { s += &format!("pin {} {p}\n", if *f { "f" } else { "d" }); } s
    }
    fn save(&self) { later("side.txt", self.text()); }
    fn has(&self, o: &One) -> bool { self.top.contains(o) || self.foot.contains(o) }
    /// What nobody has put anywhere yet gets its usual place. Settings can't be lost: everything comes back from there.
    fn settle(&mut self, places: &[(&'static str, String)]) {
        for (n, _) in places { let o = One::Known(short(n).into()); if !self.has(&o) && !self.away.contains(&o) { if matches!(short(n), "Music" | "Videos") { self.away.push(o); } else { self.top.push(o); } } }
        for (t, _) in TOOLS { let o = One::Tool(t); if t == Tool::Settings { self.away.retain(|x| *x != o); } if !self.has(&o) && !self.away.contains(&o) { self.foot.push(o); } }
    }
    /// The order and the groups as they came. Folders somebody picked stay, behind the others: finding them again is work.
    fn fresh(&self) -> Side { let mut s = Side::new(); let paths = |v: &[One]| -> Vec<One> { v.iter().filter(|o| matches!(o, One::Path(_))).cloned().collect() }; s.not = self.not.clone(); s.pins = self.pins.clone(); s.top = [paths(&self.top), paths(&self.foot)].concat(); s.away = paths(&self.away); s }
    fn open(&self, g: Group) -> bool { self.groups.iter().any(|x| x.0 == g && x.1) || self.spring.is_some_and(|s| s.0 == g && s.2) }
}

// ---- written beside everything else ----

static LATER: Mutex<BTreeMap<&'static str, String>> = Mutex::new(BTreeMap::new());
static PEN: Mutex<()> = Mutex::new(());
/// Nobody waits for the drive while clicking. The newest text wins, however many writers are on their way.
pub(super) fn later(f: &'static str, s: String) { LATER.lock().unwrap().insert(f, s); std::thread::spawn(written); }
/// Everything is on the drive after this.
pub fn written() { let _pen = PEN.lock().unwrap(); let v = std::mem::take(&mut *LATER.lock().unwrap()); for (f, s) in v { like::write(&bin::home().join(f), &s); } }

fn habits(s: &str) -> Vec<Habit> { s.lines().take(400).filter_map(|l| { let mut p = l.splitn(4, '\t'); let much = p.next()?.parse::<f64>().ok().filter(|m| m.is_finite() && *m > 0.0)?.min(1e6); let last = p.next()?.parse().ok()?; let file = match p.next()? { "f" => true, "d" => false, _ => return None }; let path = p.next().filter(|p| !p.is_empty())?.to_string(); Some(Habit { path, file, much, last }) }).collect() }
/// So many can be pinned at most.
const PINS: usize = 10;
/// Shorter is only passing through.
const STAYED: u128 = 2500;
/// Two visits within a while. One alone says nothing yet.
const ENOUGH: f64 = 1.5;

/// A line of the upper part, or of the buttons below.
enum Line { Head(Group), One(One, String, Act), Often(String, bool, String), Drive(usize), Word(&'static str) }

impl App {
    // ---- what is used often ----

    fn habit(&mut self, p: &str, file: bool) {
        if like::often() == 0 || p.trim_end_matches('\\').len() <= 2 { return; } let t = bin::now();
        match self.side.habits.iter_mut().find(|h| same(&h.path, p)) { Some(h) => { h.much = h.now(t) + 1.0; h.last = t; } None => self.side.habits.push(Habit { path: p.into(), file, much: 1.0, last: t }) }
        if self.side.habits.len() > 300 { self.side.habits.sort_by(|a, b| b.now(t).total_cmp(&a.now(t))); self.side.habits.truncate(250); } self.habits_kept();
    }
    fn habits_kept(&mut self) { later("often.txt", self.side.habits.iter().map(|h| format!("{:.4}\t{}\t{}\t{}\n", h.much, h.last, if h.file { "f" } else { "d" }, h.path)).collect()); self.often_now(); }
    /// The ones to show. Those that stay among them keep their places, so nothing jumps about.
    pub(super) fn kept_places(&self) -> Vec<String> { self.side.top.iter().chain(&self.side.foot).filter_map(|o| self.path_of(o)).collect() }
    pub(super) fn often_folders(&self) -> Vec<String> { let t = bin::now(); let mut v: Vec<&Habit> = self.side.habits.iter().filter(|h| !h.file).collect(); v.sort_by(|a, b| b.now(t).total_cmp(&a.now(t))); v.into_iter().take(60).map(|h| h.path.clone()).collect() }
    pub fn often_now(&mut self) {
        let (t, n) = (bin::now(), like::often().saturating_sub(self.side.pins.len())); let kept: HashSet<String> = self.side.top.iter().chain(&self.side.foot).filter_map(|o| self.path_of(o)).map(|p| lowly(&p)).collect(); let not: HashSet<String> = self.side.not.iter().map(|p| lowly(p)).collect();
        let mut v: Vec<&Habit> = self.side.habits.iter().filter(|h| h.now(t) >= ENOUGH && !kept.contains(&lowly(&h.path)) && !not.contains(&lowly(&h.path)) && !self.pinned(&h.path)).collect(); v.sort_by(|a, b| b.now(t).total_cmp(&a.now(t))); v.truncate(n);
        let mut o: Vec<(String, bool)> = self.side.often.iter().filter(|x| v.iter().any(|h| h.path == x.0)).cloned().collect(); for h in v { if !o.iter().any(|x| x.0 == h.path) { o.push((h.path.clone(), h.file)); } } self.side.often = self.side.pins.iter().cloned().chain(o).collect();
    }
    pub(super) fn pinned(&self, p: &str) -> bool { self.side.pins.iter().any(|x| same(&x.0, p)) }
    /// Room for one more pin. Says why if there is none.
    fn pin_fits(&mut self) -> bool { let n = like::often().max(4); if self.side.pins.len() < n { return true; } let s = if n < PINS { fill!("{n} are pinned already. The settings can make room for up to 10.", n = n) } else { fill!("{n} are pinned already. Unpin one first.", n = n) }; self.say(s, Tone::Plain); false }
    /// It stays under what is used often, whatever happens. Once more, and it goes back among the others.
    pub fn pin(&mut self, p: &str, file: bool) {
        if self.pinned(p) { self.side.pins.retain(|x| !same(&x.0, p)); } else { if !self.pin_fits() { return; } self.side.pins.push((p.into(), file)); self.side.not.retain(|n| !same(n, p)); if let Some(x) = self.side.groups.iter_mut().find(|x| x.0 == Group::Often) { x.1 = true; } self.say(fill!("“{a}” is pinned under “Used often” now.", a = last(p)), Tone::Good); } self.often_now(); self.side.save();
    }
    /// It isn't there any more.
    pub fn forget(&mut self, p: &str) { let n = self.side.habits.len(); self.side.habits.retain(|h| !same(&h.path, p)); if self.side.habits.len() != n { self.habits_kept(); } }
    pub fn forget_ran(&mut self) { if let Some(p) = self.side.ran.take() { self.forget(&p); } }
    pub fn forget_all(&mut self) { self.side.habits.clear(); self.side.not.clear(); self.side.save(); self.habits_kept(); }
    pub fn has_habits(&self) -> bool { !self.side.habits.is_empty() || !self.side.not.is_empty() }
    /// Whoever stays in a folder for a moment uses it. Whoever goes on at once was only passing through.
    pub fn stays(&mut self) { if self.page != Page::Folder || self.path.is_empty() || self.side.stay.as_ref().is_some_and(|s| s.0 == self.path) { return; } self.leaves(); self.side.stay = Some((self.path.clone(), Instant::now())); }
    pub fn leaves(&mut self) { if let Some((p, t)) = self.side.stay.take() { if t.elapsed().as_millis() >= STAYED { self.habit(&p, false); } } }
    #[cfg(test)] pub fn stayed_long(&mut self) { if let Some(s) = &mut self.side.stay { s.1 -= std::time::Duration::from_secs(5); } }
    /// A file, opened with its own program.
    pub fn run(&mut self, p: String) { self.side.ran = Some(p.clone()); self.habit(&p, true); self.work.open(p); }

    // ---- what stands there ----

    pub(super) fn path_of(&self, o: &One) -> Option<String> { match o { One::Known(n) => self.places.iter().find(|p| short(p.0) == n).map(|p| p.1.clone()), One::Path(p) => Some(p.clone()), One::Tool(_) => None } }
    /// The one a folder stands there as.
    pub(super) fn one_of(&self, p: &str) -> Option<One> { self.side.top.iter().chain(&self.side.foot).find(|o| self.path_of(o).is_some_and(|q| same(&q, p))).cloned() }
    fn words_of(&self, o: &One) -> Option<(String, Act)> { Some(match o {
        One::Known(n) => { let p = self.places.iter().find(|p| short(p.0) == n)?; (tr(p.0).into(), Act::Go(p.1.clone())) } One::Path(p) => (last(p).into(), Act::Go(p.clone())),
        One::Tool(Tool::Search) => (tr("Search").into(), Act::Find(None)), One::Tool(Tool::Space) => (tr("Space||what takes it up").into(), Act::Space(self.path.clone())), One::Tool(Tool::Problems) => (tr("Problems").into(), Act::Problems), One::Tool(Tool::Settings) => (tr("Settings").into(), Act::Settings),
        One::Tool(Tool::Bin) => { let n = self.batches.iter().filter(|b| b.state == State::Here).count(); (if n > 0 { fill!("Bin ({n})", n = n) } else { tr("Bin").into() }, Act::Bin) } }) }
    /// Where a drive stands in the list of drives, in the order somebody gave them. One that has its own place isn't there twice.
    fn drives_now(&self) -> Vec<usize> { let mut v: Vec<usize> = (0..self.drives.len()).filter(|i| self.one_of(&self.drives[*i].at).is_none()).collect(); v.sort_by_key(|i| self.side.drives.iter().position(|d| *d == self.drives[*i].at).unwrap_or(1000 + i)); v }
    /// Everything that can stand there, with whether it does. For the menu and the settings.
    pub fn stands(&self, tools: bool) -> Vec<(String, One, bool)> {
        if tools { return TOOLS.iter().filter(|t| t.0 != Tool::Settings).map(|t| One::Tool(t.0)).filter_map(|o| self.words_of(&o).map(|w| (match &o { One::Tool(Tool::Bin) => tr("Bin").into(), _ => w.0 }, o.clone(), self.side.has(&o)))).collect(); }
        let mut v: Vec<One> = self.places.iter().map(|p| One::Known(short(p.0).into())).collect(); v.extend(self.side.top.iter().chain(&self.side.foot).chain(&self.side.away).filter(|o| matches!(o, One::Path(_))).cloned()); v.into_iter().filter_map(|o| self.words_of(&o).map(|w| (w.0, o.clone(), self.side.has(&o)))).collect()
    }
    pub fn side_as_it_came(&self) -> bool { let mut f = self.side.fresh(); f.settle(&self.places); f.top.sort_by_key(|o| matches!(o, One::Path(_))); let g = &self.side; f.groups == g.groups && f.top == g.top && f.foot == g.foot && f.away.iter().collect::<HashSet<_>>() == g.away.iter().collect::<HashSet<_>>() && g.drives.is_empty() }
    pub fn side_reset(&mut self) { let habits = std::mem::take(&mut self.side.habits); let mut f = self.side.fresh(); f.settle(&self.places); f.top.sort_by_key(|o| matches!(o, One::Path(_))); f.habits = habits; self.side = f; self.often_now(); self.side.save(); }

    pub fn side_open(&self, g: Group) -> bool { self.side.open(g) }
    /// Folds a group, or opens it.
    pub fn fold(&mut self, g: Group) { self.side.spring = None; if let Some(x) = self.side.groups.iter_mut().find(|x| x.0 == g) { x.1 = !x.1; } self.side.save(); }
    /// This folder gets a place of its own. One of Windows' folders comes back as itself.
    pub fn keep_place(&mut self, p: &str) {
        if self.one_of(p).is_some() { return; } if self.side.top.len() + self.side.foot.len() > 80 { return; } let known = self.places.iter().find(|x| same(&x.1, p)).map(|x| One::Known(short(x.0).into())); let o = known.unwrap_or_else(|| One::Path(p.into())); self.side.away.retain(|x| *x != o); self.side.top.push(o);
        if let Some(x) = self.side.groups.iter_mut().find(|x| x.0 == Group::Places) { x.1 = true; } self.side.not.retain(|n| !same(n, p)); self.often_now(); self.side.save(); self.say(fill!("“{a}” has its place on the left now.", a = last(p)), Tone::Good);
    }
    /// Takes one off the left side, or brings it back.
    pub fn stand(&mut self, o: One) {
        if o == One::Tool(Tool::Settings) { return; }
        if self.side.has(&o) { self.side.top.retain(|x| *x != o); self.side.foot.retain(|x| *x != o); self.side.away.push(o); let n = self.side.away.iter().filter(|x| matches!(x, One::Path(_))).count(); /* The oldest of many go for good. */ if n > 24 { if let Some(i) = self.side.away.iter().position(|x| matches!(x, One::Path(_))) { self.side.away.remove(i); } } }
        else { self.side.away.retain(|x| *x != o); if let One::Tool(_) = o { let i = self.side.foot.iter().position(|x| *x == One::Tool(Tool::Settings)).unwrap_or(self.side.foot.len()); self.side.foot.insert(i, o); } else { self.side.top.push(o); } }
        self.often_now(); self.side.save();
    }
    /// Never among what is used often.
    pub fn aside(&mut self, p: &str) { self.side.pins.retain(|x| !same(&x.0, p)); self.side.not.push(p.into()); if self.side.not.len() > 300 { self.side.not.remove(0); } self.often_now(); self.side.save(); }

    // ---- the picture ----

    fn upper_lines(&self) -> Vec<Line> {
        let mut v = vec![]; for (g, _) in &self.side.groups { let open = self.side.open(*g); match g {
            Group::Places => { let w: Vec<_> = self.side.top.iter().filter_map(|o| self.words_of(o).map(|w| Line::One(o.clone(), w.0, w.1))).collect(); if w.is_empty() && !self.lifting() { continue; } v.push(Line::Head(*g)); if open { v.extend(w); } }
            Group::Often => { if like::often() == 0 { continue; } v.push(Line::Head(*g)); if open { if self.side.often.is_empty() { v.push(Line::Word(tr("Fills by itself as you work"))); }
                for (p, f) in &self.side.often { let n = last(p); let twice = self.side.often.iter().filter(|x| last(&x.0).eq_ignore_ascii_case(n)).count() > 1; v.push(Line::Often(p.clone(), *f, match parent(p) { Some(q) if twice => format!("{n} · {}", last(&q)), _ => n.into() })); } } }
            Group::Drives => { let d = self.drives_now(); if like::get(K::Drives) == 1 || d.is_empty() { continue; } v.push(Line::Head(*g)); if open { v.extend(d.into_iter().map(Line::Drive)); } } Group::Buttons => {} } } v
    }
    /// Folded, the buttons take a single row. They open while one of them is taken along, or something is brought to them.
    fn feet_shut(&self) -> bool { !self.side.open(Group::Buttons) && !self.lift.as_ref().is_some_and(|l| l.on && !matches!(l.what, What::Group(_)) && (self.mouse.1 >= self.side.foot_y || matches!(&l.what, What::One(o) if self.side.foot.contains(o)))) }
    /// The small arrow that folds the buttons away and brings them back. It stays in its place, so a second click takes the first one back.
    fn knob(&mut self, b: R) { let k = self.cv.px(15.0); let hot = self.hit(b, Act::Group(Group::Buttons)) && !self.lifting(); if hot { self.cv.round(b, 7.0, hover()); } self.cv.icon(if self.side.shut { path::UP } else { path::DOWN }, b.x + (b.w - k) / 2, b.y + (b.h - k) / 2, k, if hot { ink() } else { muted() }); }
    /// The buttons as icons side by side. The one under the mouse says its name above it.
    fn feet_in_a_row(&mut self, r: R, feet: Vec<Line>) {
        let sc = self.cv.scale; let px = move |v: f32| (v * sc).round() as i32; let k = px(17.0); let least = px(23.0); let mut v: Vec<(One, String, Act)> = feet.into_iter().filter_map(|l| if let Line::One(o, n, a) = l { Some((o, n, a)) } else { None }).collect();
        // With more than there is room for, the last ones wait behind the arrow. Never Settings.
        while v.len() > 1 && v.len() as i32 * least > r.w { let i = v.iter().rposition(|x| x.0 != One::Tool(Tool::Settings)).unwrap_or(0); v.remove(i); }
        let w = (r.w / (v.len() as i32).max(1)).min(px(39.0)); let mut tip = None;
        for (i, (o, n, a)) in v.into_iter().enumerate() {
            let b = R::new(r.x + w * i as i32, r.y, w, r.h); let hot = self.hit(b, a.clone()) && !self.lifting(); let on = self.is_on(&a); if on || hot { self.cv.round(b, 7.0, if on { chosen() } else { hover() }); } let (icon, m) = badge(&o); let (x, y) = (b.x + (b.w - k) / 2, b.y + (b.h - k) / 2);
            if icon.is_empty() { self.folder(x, y, k, sign(m)); } else { self.cv.icon(icon, x, y, k, sign(m)); } if o == One::Tool(Tool::Settings) && self.newer() { let d = px(7.0); self.cv.round(R::new(x + k - d / 2, y - d / 2, d, d), 4.0, road()); }
            if hot { tip = Some((b, n)); } else if let Some(t) = &mut self.cv.told { t.push((b, n)); } self.side.at.push((b, What::One(o)));
        }
        if let Some((b, n)) = tip { let w = (self.cv.width(BODY, &n) + px(20.0)).min(self.side.whole.w); let h = px(26.0); let t = R::new((b.x + (b.w - w) / 2).clamp(self.side.whole.x, self.side.whole.right() - w), b.y - h - px(4.0), w, h); self.cv.boxed(t, 7.0, raised(), rim(), 1.0); self.cv.text(BODY, R::new(t.x + px(10.0), t.y, t.w - px(14.0), t.h), ink(), &n); if let Some(l) = self.cv.told.as_mut().and_then(|t| t.last_mut()) { l.0 = b; } }
    }
    /// The page this one leads to is open.
    fn is_on(&self, a: &Act) -> bool { match a { Act::Go(p) => self.page == Page::Folder && self.path == *p, Act::Find(_) => self.page == Page::Find, Act::Bin => self.page == Page::Bin, Act::Space(_) => self.page == Page::Space, Act::Problems => self.page == Page::Problems, Act::Settings => self.page == Page::Settings, _ => false } }
    pub fn side_in(&mut self, r: R) {
        let sc = self.cv.scale; let px = move |v: f32| (v * sc).round() as i32; self.side.settle(&self.places); let mut feet: Vec<Line> = self.side.foot.iter().filter_map(|o| self.words_of(o).map(|w| Line::One(o.clone(), w.0, w.1))).collect(); let mut up = self.upper_lines();
        // In a low window the lines move closer together, and what has no room can be rolled to.
        let shut = feet.len() > 1 && self.feet_shut(); let turned = shut != self.side.shut; self.side.shut = shut; let row = shut && like::get(K::Feet) == 0; let knob = feet.len() > 1; let n = feet.len() as i32; let high = ((r.h - px(12.0)) / (n + 6)).clamp(px(24.0), px(34.0)); let tall = move |l: &Line| match l { Line::Head(_) => px(28.0), Line::Drive(_) => px(50.0), Line::Word(_) => px(26.0), _ => high.min(px(33.0)) }; let n = if shut { 1 } else { n };
        if shut && !row { let i = feet.iter().position(|l| matches!(l, Line::One(One::Tool(Tool::Settings), ..))).unwrap_or(feet.len() - 1); feet = vec![feet.swap_remove(i)]; }
        let mut foot = R::new(r.x, r.bottom(), r.w, 0); let mut upper = r; let below = high * n + px(8.0); let split = up.len(); if below <= r.h * 6 / 10 { foot = upper.foot(below); } else { up.extend(feet); self.side.foot_y = i32::MAX; return self.side_drawn(r, upper, foot, up, split, vec![], high, (knob, row, turned), tall); }
        self.side.foot_y = foot.y; self.side_drawn(r, upper, foot, up, split, feet, high, (knob, row, turned), tall)
    }
    #[allow(clippy::too_many_arguments)]
    fn side_drawn(&mut self, r: R, upper: R, foot: R, up: Vec<Line>, split: usize, feet: Vec<Line>, high: i32, (knob, row, turned): (bool, bool, bool), tall: impl Fn(&Line) -> i32) {
        let sc = self.cv.scale; let px = move |v: f32| (v * sc).round() as i32; let gap = px(7.0); let kw = px(30.0); let end = up.len(); self.side.at.clear(); self.side.all.clear();
        let space = |i: usize, l: &Line| if i > 0 && (matches!(l, Line::Head(_)) || i == split) { gap } else { 0 }; let all: i32 = up.iter().enumerate().map(|(i, l)| tall(l) + space(i, l)).sum::<i32>() + px(4.0); self.side.whole = r; self.side.upper = upper; self.side.most = (all - upper.h).max(0); self.side.roll = self.side.roll.clamp(0, self.side.most);
        let old = self.cv.clip(upper); let mut y = upper.y - self.side.roll; for (i, l) in up.into_iter().enumerate() { y += space(i, &l); let h = tall(&l); let b = R::new(r.x, y, r.w, h); if let Some(a) = self.act_of(&l) { self.side.all.push((y - upper.y + self.side.roll, h, a)); } let own = knob && split < end && i + 1 == end; if own { self.side.all.push((y - upper.y + self.side.roll, h, Act::Group(Group::Buttons))); } if b.bottom() > upper.y && y < upper.bottom() { if own { self.side_line(R::new(b.x, b.y, b.w - kw, b.h), l); self.knob(R::new(b.right() - kw, b.y, kw, b.h)); } else { self.side_line(b, l); } } y += h; }
        if self.side.most > 0 && r.has(self.mouse.0, self.mouse.1) { let t = (upper.h * upper.h / all).max(px(20.0)); let k = upper.y + (upper.h - t) * self.side.roll / self.side.most; self.cv.round(R::new(r.right() - px(4.0), k, px(3.0), t), 2.0, rim()); } self.cv.unclip(old);
        if self.side.most > 0 && foot.h > 0 { self.cv.fill(R::new(r.x + px(11.0), foot.y + px(1.0), r.w - px(22.0), 1), line()); } let old = self.cv.clip(r); let mut y = foot.y; if row { self.feet_in_a_row(R::new(r.x, y, r.w - kw, high), feet); self.knob(R::new(r.right() - kw, y, kw, high)); } else { let n = feet.len(); for (i, l) in feet.into_iter().enumerate() { let own = knob && i + 1 == n; self.side_line(R::new(r.x, y, if own { r.w - kw } else { r.w }, high), l); if own { self.knob(R::new(r.right() - kw, y, kw, high)); } y += high; } }
        // They opened just now: everything there stands somewhere else.
        if turned && self.lifting() { self.lift_to(); }
        // What is being taken along, and where it would stand.
        if let Some(l) = self.lift.as_ref().filter(|l| l.on) { if let Some((_, y)) = l.to { self.cv.round(R::new(r.x + px(6.0), y - px(1.0), r.w - px(12.0), px(2.5).max(2)), 1.0, road()); } let s = match &l.what { What::One(o) => self.words_of(o).map_or(String::new(), |w| w.0), What::Often(p) => last(p).into(), What::Drive(d) => d[..2].into(), What::Group(g) => group(*g).into() }; let b = R::new(r.x + px(30.0), (self.mouse.1 + px(8.0)).clamp(r.y, (r.bottom() - px(28.0)).max(r.y)), r.w - px(32.0), px(28.0)); self.cv.boxed(b, 7.0, raised(), road(), 1.0); self.cv.text(BODY, R::new(b.x + px(12.0), b.y, b.w - px(18.0), b.h), ink(), &s); }
        self.cv.unclip(old);
    }
    fn act_of(&self, l: &Line) -> Option<Act> { Some(match l { Line::Head(g) => Act::Group(*g), Line::One(_, _, a) => a.clone(), Line::Often(p, true, _) => Act::Run(p.clone()), Line::Often(p, false, _) => Act::Go(p.clone()), Line::Drive(i) => Act::Go(self.drives[*i].at.clone()), Line::Word(_) => return None }) }
    /// What a drive has left and how large it is, in as many words as there is room for. Second: all the words.
    fn left_of(&mut self, d: usize, w: i32) -> (String, String) {
        self.left.seen.push(self.drives[d].at.clone());
        let (free, all) = (list::size(self.drives[d].free), list::size(self.drives[d].all)); let few = fill!("{s} free", s = free); if self.drives[d].all == 0 { return (few.clone(), few); } let full = fill!("{a} free of {b}||a drive", a = free, b = all);
        for s in [full.clone(), format!("{free} / {all}")] { if self.cv.width(CAPTION, &s) <= w { return (s, full); } } (few, full)
    }
    /// A screen reader says all of it, however short it was drawn.
    fn in_full(&mut self, s: (String, String)) { if let Some(t) = self.cv.told.as_mut().and_then(|t| t.last_mut()).filter(|t| t.1 == s.0) { t.1 = s.1; } }
    fn side_line(&mut self, b: R, l: Line) {
        let sc = self.cv.scale; let px = move |v: f32| (v * sc).round() as i32; let Some(a) = self.act_of(&l) else { if let Line::Word(s) = l { self.cv.text(CAPTION, R::new(b.x + px(11.0), b.y, b.w - px(14.0), b.h), muted(), s); } return };
        let what = match &l { Line::Head(g) => What::Group(*g), Line::One(o, ..) => What::One(o.clone()), Line::Often(p, ..) => What::Often(p.clone()), _ => { let Act::Go(p) = &a else { return }; What::Drive(p.clone()) } };
        let gone = self.lift.as_ref().is_some_and(|l| l.on && l.what == what); let hot = self.hit(b, a.clone()) && !self.lifting(); self.side.at.push((b, what)); let words = if gone { faint() } else { ink() };
        if let Line::Head(g) = l {
            if hot { self.cv.round(b, 7.0, hover()); } let open = self.side.open(g); let k = px(13.0); let t = R::new(b.x + px(11.0), b.y, b.w - px(34.0), b.h); self.cv.text(CAPTION, t, if hot { ink() } else if gone { faint() } else { muted() }, group(g));
            self.cv.icon(if open { path::DOWN } else { path::RIGHT }, b.right() - px(11.0) - k, b.y + (b.h - k) / 2, k, if hot { ink() } else { faint() }); if !open { let n = match g { Group::Places => self.side.top.iter().filter(|o| self.words_of(o).is_some()).count(), Group::Often => self.side.often.len(), Group::Drives => self.drives_now().len(), Group::Buttons => 0 }; if n > 0 { self.cv.text_r(CAPTION, R::new(b.x, b.y, b.w - px(30.0), b.h), faint(), &n.to_string()); } } return;
        }
        let pinned = matches!(&l, Line::Often(p, ..) if self.pinned(p)); let on = self.is_on(&a);
        if on || hot { self.cv.round(b, 7.0, if on { chosen() } else { hover() }); } if pinned { let s = px(12.0); self.cv.icon(path::PIN, b.right() - px(9.0) - s, b.y + (b.h - s) / 2, s, if on || hot { road() } else { faint() }); } let room = b.w - if pinned { px(64.0) } else { px(44.0) }; let k = px(17.0); let mark = |m: Hue| if gone { faint() } else { sign(m) };
        if let Line::Drive(i) = l {
            let (at, free, all) = { let d = &self.drives[i]; (d.at.clone(), d.free, d.all.max(1)) }; self.cv.icon(super::super::draw::DRIVE, b.x + px(11.0), b.y + px(5.0), k, mark(Hue::Third)); let l = R::new(b.x + px(38.0), b.y + px(3.0), b.w - px(49.0), px(20.0)); self.cv.text(BODY, l, words, &at[..2]);
            let s = self.left_of(i, l.w); self.cv.text(CAPTION, R::new(l.x, b.y + px(29.0), l.w, px(18.0)), muted(), &s.0); self.in_full(s); let g = R::new(l.x, b.y + px(24.0), l.w, px(4.0)); self.cv.round(g, 2.0, line()); let used = ((all - free.min(all)) as f64 / all as f64 * g.w as f64) as i32; if used > 0 { self.cv.round(R::new(g.x, g.y, used.max(px(4.0)), g.h), 2.0, if free < all / 20 { bad() } else if free < all / 7 { more(Hue::Second) } else { more(Hue::Third) }); } return;
        }
        if let What::One(One::Path(p)) = &self.side.at.last().unwrap().1 { if let Some(i) = self.drives.iter().position(|d| same(&d.at, p)) { let w = b.w - px(57.0) - self.cv.width(BODY, &p[..2]); let s = self.left_of(i, w); self.cv.text_r(CAPTION, R::new(b.x + px(38.0), b.y, b.w - px(49.0), b.h), muted(), &s.0); self.in_full(s); } }
        // Windows' folders have a sign of their own, each in its colour. An empty one is a folder like any other.
        let (icon, m, name) = match l { Line::Often(p, true, n) => { let kind = list::kind_of(&p.to_lowercase()); let low = p.to_lowercase(); let own = crate::pics::signed(list::end(&low)).then(|| (p.clone(), 0, 0, (k, k))); self.emblem(&low, own, kind, R::new(b.x + px(11.0), b.y + (b.h - k) / 2, k, k), if gone { faint() } else { super::super::draw::tone(kind) }, gone); self.cv.text(BODY, R::new(b.x + px(38.0), b.y, room, b.h), words, &n); return; } Line::Often(_, _, n) => ("", Hue::Folder, n), Line::One(o, n, _) => { let (i, m) = badge(&o); (i, m, n) } _ => return };
        let i = icon; let (x, y) = (b.x + px(11.0), b.y + (b.h - k) / 2); if icon.is_empty() { self.folder(x, y, k, mark(m)); } else { self.cv.icon(icon, x, y, k, mark(m)); } self.cv.text(BODY, R::new(b.x + px(38.0), b.y, room, b.h), words, &name);
        // A newer Kaidō was found: a dot, until it is there.
        if i == path::SETTINGS && self.newer() { let d = px(8.0); self.cv.round(R::new(b.right() - px(18.0), b.y + (b.h - d) / 2, d, d), 4.0, road()); }
    }

    // ---- taking along ----

    pub fn lifting(&self) -> bool { self.lift.as_ref().is_some_and(|l| l.on) }
    fn side_on(&self, x: i32, y: i32) -> Option<What> { if self.side.at.iter().any(|a| a.0.has(x, y)) && self.side.whole.has(x, y) { let up = self.side.upper.has(x, y); self.side.at.iter().find(|a| a.0.has(x, y) && (up || a.0.y >= self.side.upper.bottom())).map(|a| a.1.clone()) } else { None } }
    /// The button went down there. True: it is for the left side.
    pub(super) fn lift_from(&mut self, x: i32, y: i32) -> bool { if self.question.is_some() || self.menu.is_some() { return false; } let (Some(what), Some(act)) = (self.side_on(x, y), self.under(x, y)) else { return false }; self.named(false); self.ask_on = false; self.lift = Some(Lift { what, act, from: (x, y), on: false, to: None }); true }
    /// It was let go: put where it was taken to, or it was only a click.
    pub(super) fn lift_ends(&mut self) -> bool { let Some(l) = self.lift.take() else { return false }; if l.on { if let Some((to, _)) = l.to { self.put(l.what, to); } } else if self.under(self.mouse.0, self.mouse.1).as_ref() == Some(&l.act) { self.act(l.act, Mods::default()); } true }
    /// The mouse moved with the button down. None: nothing was taken there.
    pub(super) fn lift_moves(&mut self, x: i32, y: i32) -> Option<bool> { let far = self.cv.px(5.0); let l = self.lift.as_mut()?; if (x, y) == (-1, -1) { return Some(false); } if !l.on && (x - l.from.0).abs().max((y - l.from.1).abs()) > far { l.on = true; self.hot = None; } let on = l.on; self.mouse = (x, y); if on { self.lift_to(); } Some(on) }
    fn lift_to(&mut self) {
        let (x, y) = self.mouse; let far = self.cv.px(70.0); let gap = self.cv.px(3.0); let w = self.side.whole; let Some(l) = &self.lift else { return }; let mut to = None;
        // Before the first one whose middle is below the mouse, otherwise behind the last.
        fn among<T: Clone>(v: &[(R, T)], y: i32) -> Option<(Option<T>, i32)> { match v.iter().find(|r| y < r.0.y + r.0.h / 2) { Some(r) => Some((Some(r.1.clone()), r.0.y)), None => v.last().map(|r| (None, r.0.bottom())) } }
        if x < w.right() + far { to = match &l.what {
            What::Group(_) => { let v: Vec<(R, Group)> = self.side.at.iter().filter_map(|a| if let What::Group(g) = a.1 { Some((a.0, g)) } else { None }).collect(); let foot = self.side.at.iter().filter(|a| matches!(&a.1, What::One(o) if self.side.foot.contains(o))).map(|a| a.0.y).min().unwrap_or(w.bottom());
                // A group reaches down to the next one.
                let v: Vec<(R, Group)> = v.iter().enumerate().map(|(i, a)| (R::new(a.0.x, a.0.y, a.0.w, v.get(i + 1).map_or_else(|| self.side.at.iter().filter(|b| b.0.y < foot).map(|b| b.0.bottom()).max().unwrap_or(a.0.bottom()), |n| n.0.y) - a.0.y), a.1)).collect(); among(&v, y).map(|(g, y)| (To::Groups(g), y)) }
            what => {
                let drives: Vec<(R, String)> = self.side.at.iter().filter_map(|a| if let What::Drive(d) = &a.1 { Some((a.0, d.clone())) } else { None }).collect(); let top: Vec<(R, One)> = self.side.at.iter().filter_map(|a| if let What::One(o) = &a.1 { self.side.top.contains(o).then(|| (a.0, o.clone())) } else { None }).collect(); let foot: Vec<(R, One)> = self.side.at.iter().filter_map(|a| if let What::One(o) = &a.1 { self.side.foot.contains(o).then(|| (a.0, o.clone())) } else { None }).collect();
                let near = |a: i32, b: i32| if y < a { a - y } else if y > b { y - b } else { 0 }; let span = |a: Option<&R>, b: Option<&R>| a.zip(b).map_or(i32::MAX, |(a, b)| near(a.y, b.bottom())); let head = self.side.at.iter().find(|a| a.1 == What::Group(Group::Places)).map(|a| a.0);
                let (d, t, f) = (span(drives.first().map(|a| &a.0), drives.last().map(|a| &a.0)), span(head.as_ref().or(top.first().map(|a| &a.0)), top.last().map(|a| &a.0).or(head.as_ref())), span(foot.first().map(|a| &a.0), foot.last().map(|a| &a.0)));
                let of: Vec<(R, String)> = self.side.at.iter().filter_map(|a| if let What::Often(p) = &a.1 { Some((a.0, p.clone())) } else { None }).collect(); let much = self.side.at.iter().find(|a| a.1 == What::Group(Group::Often)).map(|a| a.0); let o = if matches!(what, What::One(One::Tool(_))) { i32::MAX } else { span(much.as_ref(), of.last().map(|a| &a.0).or(much.as_ref())) };
                if o < t.min(f).min(d) { let pins: Vec<(R, String)> = of.into_iter().filter(|a| self.pinned(&a.1)).collect(); among(&pins, y).map(|(p, y)| (To::Often(p), y)).or_else(|| much.map(|h| (To::Often(None), h.bottom()))) } else if matches!(what, What::Drive(_)) && d <= t.min(f) { among(&drives, y).map(|(d, y)| (To::Drives(d), y)) } else if f < t { among(&foot, y).map(|(o, y)| (To::Foot(o), y)) } else { among(&top, y).map(|(o, y)| (To::Top(o), y)).or_else(|| head.map(|h| (To::Top(None), h.bottom()))) }
            } } }
        // The line stays in sight at the very end too.
        let (a, b) = (w.y + gap, w.bottom() - gap); if let Some(l) = &mut self.lift { l.to = to.map(|(t, y)| (t, y.clamp(a, b))); }
    }
    /// Held at the edge, the upper part rolls on.
    pub fn lift_rolls(&mut self) -> bool { if !self.lifting() { return false; } let (y, u, e) = (self.mouse.1, self.side.upper, self.cv.px(16.0)); let by = if y < u.y + e { -1 } else if y > u.bottom() - e && y < u.bottom() + e { 1 } else { 0 }; if by != 0 && self.side.most > 0 { let to = (self.side.roll + by * self.cv.px(7.0)).clamp(0, self.side.most); if to != self.side.roll { self.side.roll = to; let (w, h) = (self.cv.w, self.cv.h); self.draw(w, h); self.lift_to(); } } true }
    fn put(&mut self, what: What, to: To) {
        fn before<T: PartialEq>(v: &mut Vec<T>, x: T, b: Option<T>) { let i = b.and_then(|b| v.iter().position(|y| *y == b)).unwrap_or(v.len()); v.insert(i, x); }
        match (what, to) {
            (What::Group(g), To::Groups(b)) => { if b == Some(g) { return; } let Some(i) = self.side.groups.iter().position(|x| x.0 == g) else { return }; let x = self.side.groups.remove(i); let i = b.and_then(|b| self.side.groups.iter().position(|y| y.0 == b)).unwrap_or(self.side.groups.len()); self.side.groups.insert(i, x); /* The buttons are always the last. */ self.side.groups.sort_by_key(|x| x.0 == Group::Buttons); }
            (What::Drive(d), To::Drives(b)) => { if b.as_ref() == Some(&d) { return; } let mut v: Vec<String> = self.drives_now().into_iter().map(|i| self.drives[i].at.clone()).filter(|x| *x != d).collect(); before(&mut v, d, b); /* One that isn't plugged in just now keeps its turn. */ for x in std::mem::take(&mut self.side.drives) { if !v.contains(&x) { v.push(x); } } self.side.drives = v; }
            (What::Group(_), _) => {}
            // Under what is used often it is pinned where it was put. Out of the places it moves there.
            (w, To::Often(b)) => {
                let p = match &w { What::Often(p) | What::Drive(p) => p.clone(), What::One(o) => match self.path_of(o) { Some(p) => p, None => return }, _ => return }; if b.as_ref().is_some_and(|b| same(b, &p)) { return; } let file = self.side.often.iter().any(|x| same(&x.0, &p) && x.1);
                if !self.pinned(&p) && !self.pin_fits() { return; } self.side.pins.retain(|x| !same(&x.0, &p)); let i = b.and_then(|b| self.side.pins.iter().position(|x| same(&x.0, &b))).unwrap_or(self.side.pins.len()); self.side.pins.insert(i, (p.clone(), file)); self.side.not.retain(|n| !same(n, &p));
                if let What::One(o) = w { self.side.top.retain(|x| *x != o); self.side.foot.retain(|x| *x != o); if matches!(o, One::Known(_)) { self.side.away.push(o); } } if let Some(x) = self.side.groups.iter_mut().find(|x| x.0 == Group::Often) { x.1 = true; }
            }
            (w, to) => {
                let o = match w { What::One(o) => o, What::Often(p) | What::Drive(p) => { if self.side.often.iter().any(|x| x.0 == p && x.1) { return; } One::Path(p) } What::Group(_) => return }; if let One::Path(p) = &o { let p = p.clone(); self.side.pins.retain(|x| !same(&x.0, &p)); } let (top, b) = match to { To::Top(b) => (true, b), To::Foot(b) => (false, b), _ => return }; if b.as_ref() == Some(&o) { return; }
                self.side.top.retain(|x| *x != o); self.side.foot.retain(|x| *x != o); self.side.away.retain(|x| *x != o); let v = if top { &mut self.side.top } else { &mut self.side.foot }; before(v, o, b); if top { if let Some(x) = self.side.groups.iter_mut().find(|x| x.0 == Group::Places) { x.1 = true; } }
            }
        }
        self.often_now(); self.side.save();
    }
    /// Ctrl and an arrow move the one the keyboard is on.
    pub(super) fn nudge(&mut self, up: bool) -> bool {
        let Some(a) = self.ring.clone() else { return false }; let Some(what) = self.hits.iter().find(|h| h.1 == a).and_then(|h| self.side.at.iter().find(|s| s.0.has(h.0.x + 1, h.0.y + h.0.h / 2))).map(|s| s.1.clone()) else { return false };
        // Where it stands among those that can be seen, and before which one it goes.
        fn next<T: Clone + PartialEq>(v: &[T], x: &T, up: bool) -> Option<Option<T>> { let i = v.iter().position(|y| y == x)?; if up { (i > 0).then(|| Some(v[i - 1].clone())) } else { (i + 1 < v.len()).then(|| v.get(i + 2).cloned()) } }
        let seen = |v: &[One]| -> Vec<One> { v.iter().filter(|o| self.words_of(o).is_some()).cloned().collect() };
        let to = match &what { What::Group(g) => { let v: Vec<Group> = self.side.groups.iter().map(|x| x.0).filter(|g| *g != Group::Buttons).collect(); next(&v, g, up).map(To::Groups) } What::Drive(d) => { let v: Vec<String> = self.drives_now().into_iter().map(|i| self.drives[i].at.clone()).collect(); next(&v, d, up).map(To::Drives) } What::Often(p) => { let v: Vec<String> = self.side.pins.iter().map(|x| x.0.clone()).collect(); next(&v, p, up).map(To::Often) } What::One(o) => if self.side.top.contains(o) { next(&seen(&self.side.top), o, up).map(To::Top) } else { next(&seen(&self.side.foot), o, up).map(To::Foot) } };
        if let Some(to) = to { self.put(what, to); } true
    }
    /// The wheel over it, if there is more than fits.
    pub(super) fn side_wheel(&mut self, rows: i32) -> bool { let (x, y) = self.mouse; if self.menu.is_some() || self.look.is_some() || self.side.most <= 0 || !self.side.upper.has(x, y) { return false; } self.side.roll = (self.side.roll - rows * self.cv.px(22.0)).clamp(0, self.side.most); true }
    /// All buttons of the upper part, for the keyboard. It goes to those that are out of sight as well.
    pub(super) fn side_acts(&self) -> Vec<Act> { self.side.all.iter().map(|a| a.2.clone()).collect() }
    pub(super) fn side_shows(&mut self, a: &Act) { if let Some((y, h, _)) = self.side.all.iter().find(|x| x.2 == *a) { if *y < self.side.roll { self.side.roll = *y; } else if y + h > self.side.roll + self.side.upper.h { self.side.roll = y + h - self.side.upper.h; } self.side.roll = self.side.roll.clamp(0, self.side.most); } }

    // ---- files held over it ----

    /// A folded group opens when something is held over it for a moment.
    pub(super) fn spring(&mut self, on: Option<&Act>) { match on { Some(Act::Group(g)) if !self.side.open(*g) => match self.side.spring { Some((k, t, _)) if k == *g => if t.elapsed().as_millis() > 450 { self.side.spring = Some((*g, t, true)); }, _ => self.side.spring = Some((*g, Instant::now(), false)) }, _ => if self.side.spring.is_some_and(|s| !s.2) { self.side.spring = None; } } }
    pub(super) fn side_holds(&self, x: i32, y: i32) -> bool { self.side.most > 0 && self.side.whole.has(x, y) }
    pub(super) fn side_upper(&self) -> R { self.side.upper }
    /// True if it could go on.
    pub(super) fn side_roll(&mut self, by: i32) -> bool { let to = (self.side.roll + by).clamp(0, self.side.most); let new = to != self.side.roll; self.side.roll = to; new }
    pub fn unspring(&mut self) { self.side.spring = None; }

    // ---- its menu ----

    /// What the menu says about the left side, for what lies under the mouse. `p`: the folder it is about, wherever that stands.
    pub(super) fn side_lines(&self, x: i32, y: i32, p: Option<&str>) -> Vec<menu::Line> {
        let on = self.side_on(x, y); let mut v = vec![]; let mut one = p.and_then(|p| self.one_of(p)); if let Some(What::One(o)) = &on { one = Some(o.clone()); }
        match one { Some(One::Tool(Tool::Settings)) => {} Some(o) => v.push(menu::line(tr("Take it off the left side"), Act::Stand(o), "", path::CLOSE)), None => if let Some(p) = p { v.push(menu::line(tr("Keep it on the left side"), Act::Keep(p.into()), "", path::PIN)); } }
        let much = match &on { Some(What::Often(p)) => Some((p.as_str(), self.side.often.iter().any(|x| x.0 == *p && x.1))), _ => p.map(|p| (p, false)) }; if let Some((p, f)) = much.filter(|_| like::often() > 0) { v.push(menu::line(if self.pinned(p) { tr("Unpin from “Used often”") } else { tr("Pin under “Used often”") }, Act::Pin(p.into(), f), "", path::PIN)); }
        if let Some(What::Often(p)) = &on { v.push(menu::line(tr("Not among what is used often"), Act::Aside(p.clone()), "", path::CLOSE)); } v
    }
    /// Everything that can stand there, to be brought back with one click.
    fn side_list(&self) -> Vec<menu::Line> {
        let mut v: Vec<menu::Line> = self.stands(false).into_iter().map(|(s, o, on)| menu::line(s, Act::Stand(o), "", "").on(on)).collect(); for (i, (s, o, on)) in self.stands(true).into_iter().enumerate() { let l = menu::line(s, Act::Stand(o), "", "").on(on); v.push(if i == 0 { l.gap() } else { l }); }
        let (o, d) = (like::often() > 0, like::get(K::Drives) == 0); v.push(menu::line(group(Group::Often), Act::Like(K::Often, if o { 7 } else { 0 }), "", "").on(o).gap()); v.push(menu::line(group(Group::Drives), Act::Like(K::Drives, d as u8), "", "").on(d)); v.push(menu::line(tr("Settings"), Act::SideSettings, "", path::SETTINGS).gap()); v
    }
    /// The menu of the left side, where it isn't about a folder. None: the mouse is somewhere else.
    pub(super) fn side_menu(&self, x: i32, y: i32) -> Option<Vec<menu::Line>> {
        if !self.side.whole.has(x, y) || matches!(self.under(x, y), Some(Act::Go(_))) { return None; } let all = self.side_list();
        Some(match self.side_on(x, y) { Some(What::Often(p)) => { let mut v = vec![menu::line(tr("Open"), Act::Run(p.clone()), "", path::OPEN), menu::line(tr("Go to its folder"), Act::At(p), "", path::FOLDER)]; v.extend(self.side_lines(x, y, None)); v } Some(What::One(_)) => { let mut v = self.side_lines(x, y, None); let m = menu::line(tr("What stands here"), Act::Nothing, "", path::LIST).more(menu::More::Here(all)); v.push(m); v } _ => all })
    }
}
pub fn group(g: Group) -> &'static str { match g { Group::Places => tr("Places"), Group::Often => tr("Used often"), Group::Drives => tr("Drives"), Group::Buttons => tr("Buttons") } }
/// The sign of one, and its colour. None: a folder like any other.
fn badge(o: &One) -> (&'static str, Hue) { use super::super::draw::{BIN, DRIVE, HOME, MAP}; match o {
    One::Known(s) => match s.as_str() { "Home" => (HOME, Hue::Second), "Desktop" => (path::DESK, Hue::Third), "Downloads" => (path::UPDATE, Hue::Making), "Documents" => (path::NOTE, Hue::Code), "Pictures" => (path::PICTURE, Hue::Picture), "Music" => (path::SOUND, Hue::Sound), "Videos" => (path::FILM, Hue::Film), _ => ("", Hue::Folder) },
    One::Path(p) => if p.trim_end_matches('\\').len() == 2 { (DRIVE, Hue::Third) } else { ("", Hue::Folder) },
    One::Tool(t) => match t { Tool::Search => (path::SEARCH, Hue::Program), Tool::Bin => (BIN, Hue::Packed), Tool::Space => (MAP, Hue::Film), Tool::Problems => (path::INFO, Hue::Second), Tool::Settings => (path::SETTINGS, Hue::Text) } } }

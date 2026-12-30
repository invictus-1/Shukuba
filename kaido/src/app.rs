//! What the window shows, and what happens on a click or a key. Knows nothing about Windows' messages, so tests can use it without a window.
use crate::{like::{self, Part, K}, words::{self, key, tr}, look::Look, courier::{self, Clash, Left, Tell}, safe, helper, deep::Deep, hunt::{Got, Hunt}, names::{self, Kinds, Order}, bin::{self, Batch, Item, State}, gfx::{Canvas, R}, list::{self, By, Row}, pics::Pics, problem_list::Problem, problems, safe::{Tally, Why}, shift::good, space::{self, Bit, Block, Live, Tree}, work::*};
use std::{collections::{HashMap, HashSet, VecDeque}, sync::{atomic::{AtomicBool, Ordering::*}, Arc}, thread::JoinHandle, time::{Duration, Instant}};
use hikyaku::transfer::Conflict; pub use view::View;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Page { Folder, Find, Bin, Problems, Space, /** Files that are there more than once. */ Twins, Settings, /** New names for many. */ Names }
#[derive(Clone, PartialEq, Debug)]
pub enum Act { Go(String), /** Ends a deletion for good. */ Quench, /** A button of the half that isn't in front. */ Far(Box<Act>), /** One half or two, the other one to the front, a folder opened there, what is chosen copied or moved there, and the line between them. */ Sides, Turn, Beside(String), Across(bool), Split, /** The slider for the icons' colours, and a step less or more. */ Vivid, Tinge(bool), /** The edge of the left side (0) and of the panel (1), to make them wider. */ Edge(u8), /** The edge of a column, a column shown or not, and all of them as they came. */ Rim(By), Shown(By), ShownBack, /** Renaming many: a field, something for the pattern, the letters, do it or not. */ Box(u8), Token(&'static str), Letters(u8), DoMany, NoMany, /** The box for everything, a line of it, and what only stands there. */ Palette, Pick(usize), All, TabBack, SettingsAt(Part), GoTyped(String), Update(updates::Now), /** On the left: folds a group, takes one off or brings it back, a folder gets a place there, one not among what is used often, all of that forgotten, and the page about it. */ Group(side::Group), Stand(side::One), Keep(String), Aside(String), /** Pinned under what is used often, or not any more. True: a file. */ Pin(String, bool), ForgetOften, SideSettings, /** A file, with its own program, and to where it lies. */ Run(String), At(String), /** Tabs: to one, close one, a new one here or somewhere. */ Tab(usize), NoTab(usize), NewTab(String), Theme(usize), /** The road's colour of this theme: one of ours, or the window for any colour. */ Accent(Option<u32>), OwnAccent, /** The window's own buttons: small, large, closed. */ Win(u8), /** A page under Settings, one of its choices, and all of them as they came. */ Part(Part), Like(K, u8), AsItCame(Part), /** A line of another program, shown in the menu or not. */ Line(String), /** What is in the bin, or its history, and that emptied. */ Past(bool), Forget, /** The language, or like Windows. */ Speak(Option<words::Lang>), /** The key for "Save as", on or off. */ SaveKey, /** This folder for the window that waits, or none. */ Give, NoGive, /** Its path on the clipboard, another program for it, a terminal here. */ CopyPath, OpenWith, Terminal, Before, After, Up, Row(usize), Head(By), Ask, Clear, Bin, Entry(usize), PutBack, ForGood, EmptyAll, Undo, Delete, Pause, /** How the folder is shown. */ View(View), /** All of them, to choose from. */ Views, /** The quick look. */ Look, Rename, NewFolder, Copy, Cut, Paste, /** Copying: to a halt for a while, or for good. */ Hold, Halt, /** What was interrupted. */ GoOn, LetGo, /** The third button of a question. */ Cancel, Open, Explorer, /** Look in all folders below. */ Deep, /** The search on all drives, or only in one folder. */ Find(Option<String>), Kinds(Kinds), Only, Column(Order), /** To the folder something found lies in. */ Where, Props, /** Reads the drive's own table. */ Direct, /** What takes up the space in there. */ Space(String), /** A row there, and the map. */ Spot(usize), Map, Into(u32), Shut, Yes, No, Problems, Settings, /** Kaidō in Explorer's place, on or off. */ Place, /** Kaidō starts with Windows, on or off. */ Early, /** A line of the menu that opens another one: its card and its number. */ Fold(usize, usize), /** What one of our own apps does with this file. */ Way(crate::kin::Way), /** What only goes with this kind of file. */ Deed(menu::Deed), /** A new file of this kind. */ Blank(Arc<crate::kin::Blank>), /** Something of another program, by its number. */ Other(u32), /** The menu Windows itself has for it. */ Whole, /** What is there more than once in a folder, one of them chosen or not, small ones too, and all but one of each or none. */ Twins(String), Twin(usize), TwinSmall(bool), TwinsAll(bool), /** The space sorted by what grew most. */ Grew(bool), Shortcut, Refresh, /** The path as text, to be copied or typed. */ Address, CopyLog, ClearLog, SwitchLog, Bar, Nothing }
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Key { Up, Down, PageUp, PageDown, Home, End, Enter, Back, Escape, Delete, Tab, Left, Right, F2, F5, F6, F9, Letter(char) }
#[derive(Clone, Copy, Default, Debug)]
pub struct Mods { pub ctrl: bool, pub shift: bool, pub alt: bool }
#[derive(Clone, Copy, PartialEq)]
pub enum Tone { Plain, Good, Bad }

/// What a question is about.
pub enum About { /** Files with the same names are there. */ Clash(Clash), /** One folder got the name of another. */ Join(crate::meet::Meet), /** Copying isn't finished. */ Close, Delete { from: String, items: Vec<Item>, good: bool, /** The drive it is about. */ card: Option<bin::Card>, t: Arc<Tally>, done: Arc<AtomicBool>, hand: Option<JoinHandle<()>> }, Give(Vec<Batch>), /** Duplicates: how many, how large, and from where. */ Twins { n: usize, bytes: u64, top: String } }
pub struct Question { pub about: About, /** Which button Enter presses. */ pub yes: bool }
/// Ready to be copied or moved: from where, and what. `theirs`: another program put it on the clipboard.
pub struct Held { pub groups: Vec<(String, Vec<Item>)>, pub copy: bool, pub theirs: bool }
impl Held {
    fn items(&self) -> Vec<Item> { self.groups.iter().flat_map(|g| g.1.iter().cloned()).collect() }
    /// Without what is gone by now.
    fn left(&self, lost: &HashSet<String>) -> Held { let mut groups = self.groups.clone(); if !lost.is_empty() { for (d, v) in &mut groups { v.retain(|i| !lost.contains(&join(d, &i.name).to_lowercase())); } groups.retain(|g| !g.1.is_empty()); } Held { groups, ..*self } }
}

/// What is known about the chosen things. The numbers count up while it is open.
pub struct Props { pub title: String, pub rows: Vec<(&'static str, String)>, pub live: Option<Arc<Live>>, /** Single files among them: how many, bytes. */ pub add: (u64, u64), pub place: Option<String> }
/// The space view: one folder counted, and where one is in it.
pub struct Space { /** The drive, if it can be read directly. */ pub letter: Option<char>, pub top: String, pub live: Arc<Live>, pub tree: Option<Tree>, pub at: u32, pub list: Vec<Bit>, pub pick: Option<Bit>, /** Under the mouse on the map. */ pub over: Option<usize>, pub map: Vec<Block>, /** What the map was laid out for, and its picture. */ pub made: Option<(u32, R)>, pub image: Vec<u32>, /** An older count, and whether what grew most comes first. */ pub past: Option<crate::grown::Past>, pub grew: bool }
impl Space { /** What lies in a folder, in the order that is wanted. */ fn order(&self, d: u32) -> Vec<Bit> { let Some(t) = &self.tree else { return vec![] }; let mut v = t.within(d); if let (true, Some(p)) = (self.grew, &self.past) { v.sort_by_cached_key(|b| std::cmp::Reverse(p.more(t, *b))); } v } }
/// The search on all drives.
pub struct Find { pub hunt: Hunt, pub ask: names::Ask, pub got: Option<Got>, pub at: usize, pub picked: bool, /** The folder one came from. */ pub here: String, /** Since when nobody has looked at it. */ pub left: Option<Instant> }
/// What can be taken back, newest last.
enum Step { Bin(String), Shift { from: String, to: String, v: Vec<(Item, String)> }, /** Put together with what was there. */ Meet { what: Vec<Item>, moves: Vec<crate::meet::Move>, gone: Vec<String> }, Made(String, String), Blank(String, String, u64), Carry { batches: Vec<String>, to: String, tops: Vec<(Item, u64)> }, /** A move off a drive without a bin. */ Off, /** A copy that went in among other things. It is said that it can't be taken back, instead of taking back something older. */ Fixed, /** Duplicates from many folders. */ Twins(Vec<String>) }
/// Something on its way into the bin. It is gone from the list already.
pub struct Leaving { pub from: String, names: HashSet<String>, kept: usize, /** For good, and that takes its time: nothing waits for it. */ pub burn: bool }

#[path = "write.rs"] pub mod write; pub use write::Naming; #[path = "many.rs"] pub mod many; #[path = "panel.rs"] mod panel; #[path = "columns.rs"] pub mod columns; #[path = "held.rs"] mod held; #[path = "carry.rs"] pub mod carry; #[path = "double.rs"] pub mod double; #[path = "heed.rs"] mod heed; #[path = "updates.rs"] pub mod updates; #[path = "palette.rs"] pub mod palette; #[path = "tabs.rs"] mod tabs; #[path = "pair.rs"] pub mod pair;
#[path = "side.rs"] pub mod side; #[path = "view.rs"] pub mod view;
#[path = "wide.rs"] pub mod wide; #[path = "speak.rs"] mod speak;
#[path = "lasso.rs"] mod lasso;
#[path = "menu.rs"] pub mod menu;
pub use menu::Menu;
pub use lasso::Cells;

/// What is being dragged, looked at once and not at every movement of the mouse.
pub struct Pull { /** Nothing but folders, few enough for a place of their own. Only asked once somebody holds them over "Places": a drive that is far away may take its time. */ dirs: Option<bool>, key: (usize, String, String), low: HashSet<String>, /** The one folder all of it lies in. */ from: Option<String>, drive: Option<String>, what: String }
/// Where something being dragged would go: the place, what it is called there, and what lights up.
pub struct Aim { pub to: String, pub words: String, pub on: Option<Act>, pub effect: u32 }

pub struct App {
    /** The page under Settings, the bin's history, and what the title bar asked the window to do. */ pub part: Part, pub past: bool, pub win: Option<u8>, /** The window fills the screen. */ pub whole: bool, /** What stands on the page under Settings, also where one has to roll to: from its top, how high, and what. Then a step of rolling, and how much is seen. */ pub laid: (Vec<(i32, i32, Act)>, i32, i32), pub laying: Option<Vec<(R, Act)>>, /** The title bar, and its three buttons. */ pub bar: R, pub trio: [R; 3], /** One click opens: what the button went down on. */ tap: Option<usize>, 
    /** The last question about what other programs put into the menu, and since when it waits for an answer. */ pub asked_others: u32, others_since: Option<Instant>,
    /** A box drawn with the mouse, how the list was drawn, and where its names and pictures are. */ pub lasso: Option<lasso::Lasso>, pub cells: Cells, pub names: Vec<(usize, R)>, /** Only their words. */ pub labels: Vec<(usize, R)>, /** Where a new name is written, and where its first letter stands. */ pub name_box: Option<(R, i32)>, /** The mouse is marking something in a text. */ pub writing: bool, pub tapped: write::Tapped, /** What is copied is a piece of text. */ a_text: bool, /** The path while it is text, and where that begins. */ pub address: Option<Naming>, pub address_x: i32,
    /** How wide the left side and the panel are, and which of their edges is being moved. */ pub wide: wide::Wide, pub pulls: Option<u8>, /** The columns, how they stood in the last drawing, what the mouse does with one of their headings, and what each folder is sorted by. */ pub columns: columns::Columns, pub headed: Vec<(By, i32, i32)>, pub heading: Option<columns::Pull>, /** A tab that is taken along, and where in the window something is held just now. */ pub taken: Option<held::Taken>, pub over_at: Option<(i32, i32)>, orders: columns::Orders, /** Notices what other programs do in the open folders, and when a button was pressed last. */ pub heed: heed::Heed, pressed: Instant, /** When somebody pressed a key or a button of the mouse last. */ hand: Instant, /** The screen's room for menus, seen from the window's corner, and what they are drawn on. Without it they stay inside the window. */ pub desk: Option<R>, pub sheets: Vec<crate::gfx::Sheet>,
    pub cv: Canvas, pub work: Work, pub pics: Pics, /** Logos of programs, and what this drawing would like to have pictures of. */ pub logos: crate::logos::Logos, pub wished: Vec<crate::pics::Key>, /** How the folder is shown, the last way that wasn't the details, and how many stand side by side. */ pub view: View, pub other: View, zoomed: Instant, pub cols: usize, pub boxed: (i32, i32), views: view::Views, pub page: Page, pub path: String, before: Vec<String>, after: Vec<String>,
    pub rows: Vec<Row>, summed: ((usize, usize, u64, usize, u64), (u64, u64)), pub shown: Vec<u32>, pub by: By, pub down: bool, pub sel: HashSet<u32>, pub at: usize, anchor: usize, pub scroll: i32, pub ask: String, pub ask_on: bool,
    /** Beside the list: what is in the chosen file, and where that stands. */ pub panel: Option<Look>, pub panel_at: R, /** How many are in a folder, and what this drawing would like to know of that. */ pub counts: crate::counts::Counts, pub counting: Vec<(String, i64)>, pub many: Option<many::Many>, pub updates: updates::Updates, pub palette: Option<palette::Palette>, pub hints: palette::Hints, /** Two folders side by side. */ pub pair: pair::Pair, /** One number for every time a folder is read, in both halves. */ tickets: u64, ticket: u64, pub waits: Option<Instant>, going: Option<(String, Way)>, seen: HashMap<String, (i32, String)>, pub leaving: Vec<Leaving>, /** Since when the bin has had work. */ since: Option<Instant>,
    pub batches: Vec<Batch>, pub entry: usize, pub bin_scroll: i32, pub drives: Vec<Drive>, pub places: Vec<(&'static str, String)>,
    /** The left side, and what is being taken along there. */ pub side: side::Side, pub lift: Option<side::Lift>,
    /** Only a part of the open folder could be read. */ pub torn: bool, /** The drive that the open list was read from. */ pub card: Option<bin::Card>, pub question: Option<Question>, pub said: Option<(String, Tone, Instant)>, pub hits: Vec<(R, Act)>, pub hot: Option<Act>, pub mouse: (i32, i32), pub drag: Option<i32>,
    /** Rows that fit, how far it can be scrolled, and the bar's groove. Set while drawing. */ pub room: (i32, i32, R), pub now: i64, high: Option<u16>,
    /** For the window to do. */ pub copy: Option<String>, pub title: bool, /** Show the current one, as soon as it is known how many stand side by side. */ pub reveal: bool,
    /** Where the hint of `first` was said. */ tip: Option<(Page, String, bool)>, pub props: Option<Props>, pub space: Option<Space>, pub twins: Option<double::Twins>, /** Duplicates are on their way into the bin. */ twin_run: bool, pub deep: Option<Deep>, pub hunt: Option<Find>, pub wake: Wake, pub naming: Option<Naming>, pub menu: Option<Menu>, pub look: Option<Look>, /** The folders that are open. The one in front lives here in App, its place in the list is empty. */ pub tabs: Vec<tabs::Tab>, pub tab: usize, gone: Vec<String>, /** What is copied is a path, not the report. */ a_path: bool, /** Named together with the one that is aimed at, and what Windows named last. */ also: Vec<String>, told: Option<(Vec<String>, Instant)>, /** Other colours: the window's bar has to follow. */ /** Windows' own window for a colour is wanted. */ pub colour: bool, pub dressed: bool, /** The button the keyboard is on, and the line of the menu. */ pub ring: Option<Act>, pub menu_at: Option<usize>, /** The window of another program that waits for a folder, and whether Kaidō was hidden before. */ pub choosing: Option<(isize, bool)>, /** For the window: that one, the folder or none, and whether Kaidō hides again. */ pub give: Option<(isize, String, bool)>, /** For the window: the key for "Save as" is to be on, or off. */ pub save_key: Option<bool>, pub aimed: Option<Aim>, held: Option<Pull>, /** Where the mouse went down on something, for dragging it. */ pub grip: Option<(i32, i32)>, /** Several are chosen and one was pressed: only letting go chooses it alone. */ late: Option<usize>, /** To be dragged out of the window. */ /** The paths, and whether a link is among them. */ pub pull_out: Option<(Vec<String>, bool)>, /** It is Kaidō that drags. */ pub own: bool, /** Where the list is. */ pub list_at: R, rolled: Instant, pub cut: Option<Held>, /** What of it isn't there any more, in small letters; whether that is being looked up, and has to be once more. */ lost: HashSet<String>, seeking: bool, seek_more: bool, /** For the clipboard: these paths, to be copied or not. */ pub files: Option<(Vec<String>, bool)>, /** What is on it has moved. */ pub unclip: bool, pub lefts: Vec<Left>, clash: VecDeque<Question>, asked_at: Option<Instant>, /** Where the slider is, and whether somebody pulls it. */ pub vivid_at: R, pub tinging: bool, /** The window may go. */ pub closing: bool, /** The same as names, for drawing. */ pub cut_names: HashSet<String>, steps: Vec<Step>, /** Another program's folder, waiting until a question is answered. */ later: Option<String>, /** Whether Kaidō has Explorer's place. */ pub placed: bool, /** To be chosen when the folder has been read again, and to be named. */ wanted: Option<(String, bool)>, /** The folder on its way, and what is to be chosen there. */ aim: Option<(String, String)>,
}
#[derive(Clone, Copy, PartialEq)]
enum Way { New, Before, After, Same }

pub fn why(w: Why) -> String { match w {
    Why::NotThere => tr("It isn't there any more.").into(), Why::NoDrive => tr("Its drive isn't there any more.").into(), Why::Taken => tr("Something new is in its old place. It stays in the bin until that is moved away.").into(),
    Why::InUse => tr("Another program has it open. Close that and try again.").into(), Why::Denied => tr("Something in it is open in another program, or Windows doesn't allow it.").into(),
    Why::OtherDrive => tr("It is really on another drive.").into(), Why::Changed => tr("It isn't what it was a moment ago. Look again.").into(), Why::Since => tr("It has been changed since then.").into(), Why::Link => tr("This is a link to another place.").into(), Why::Elsewhere => tr("It is really somewhere else.").into(),
    Why::Lock(n) => fill!("Kaidō never does that here: {n}.", n = tr(n)), Why::Part => tr("Some of it is gone, the rest is still there.").into(), Why::Inside => tr("A folder can't go into itself.").into(), Why::Cloud => tr("Some of it lies only in the cloud, so it could get lost. Let Windows download it first: in Explorer, right-click it and choose “Always keep on this device”.").into(), Why::Other(358..=404) => tr("It lies only in a cloud, and that can't be reached just now.").into(), Why::Other(123) => tr("Windows doesn't allow this name.").into(), Why::Other(145) => tr("There is something in it by now.").into(), Why::NoBin => tr("Kaidō can't have a bin on this drive, so nothing was touched.").into(), Why::Stopped => tr("It was stopped.").into(), Why::Torn(c) => fill!("It is damaged on the drive, and Windows can't read it (error {c}).", c = c), Why::Other(c) => fill!("Windows refused (error {c}).", c = c),
} }
/// What couldn't get its new place, and why.
fn stuck(v: &[(String, Why)]) -> Option<String> { v.first().map(|(n, w)| { let w = match w { Why::Taken => tr("There is something with that name already, and nothing is ever replaced.").to_string(), w => why(*w) }; if v.len() > 1 { count!("“{a}” stayed as it was, and {n} more. {why}", v.len() - 1, a = n, why = w) } else { fill!("“{a}” stayed as it was. {why}", a = n, why = w) } }) }
/// What helps when something on the drive is damaged.
pub const MEND: &str = key("Nothing was deleted, and Windows can often repair it: in Explorer, right-click the drive, then Properties, Tools, Check.");
pub fn join(dir: &str, name: &str) -> String { format!(r"{}\{name}", dir.trim_end_matches('\\')) }
fn lowly(p: &str) -> String { format!("{}\\", p.trim_end_matches('\\').to_lowercase()) }
pub fn last(p: &str) -> &str { let t = p.trim_end_matches('\\'); t.rsplit('\\').next().unwrap_or(t) }
pub fn parent(p: &str) -> Option<String> { let t = p.trim_end_matches('\\'); /* What another PC shares is as far up as it goes, like a drive. */ if t.strip_prefix(r"\\").is_some_and(|r| r.matches('\\').count() < 2) { return None; } let (a, _) = t.rsplit_once('\\')?; Some(if a.len() == 2 { format!("{a}\\") } else { a.into() }) }
/// "gone", or "gone" and 4 more.
pub fn names(v: &[Item]) -> String { v.first().map_or(String::new(), |a| named(&a.name, v.len())) }
/// One of `n` things by its name, and how many there are besides.
fn named(name: &str, n: usize) -> String { if n < 2 { fill!("“{a}”||a name in quotation marks", a = name) } else { count!("“{a}” and {n} more", n - 1, a = name) } }

/// Windows would follow the link and empty the folder it leads to.
const ONLY_COPY: &str = key("There is a link to another place among it, so other programs can only copy it. On the same drive Kaidō can move it.");
const FIRST: &str = key("Go to its folder first: right-click it, then “Go to its folder”.");
/// The letter, if this is a whole drive that is built into the PC or plugged in and has a table to read.
pub fn drive(p: &str) -> Option<char> { let p = p.trim_end_matches('\\'); let c = p.chars().next()?.to_ascii_uppercase(); (p.len() == 2 && p.ends_with(':') && c.is_ascii_uppercase() && safe::has_table(c)).then_some(c) }
/// 296 GB, and to the last byte.
pub fn exact(n: u64) -> String { if n < 1024 { list::size(n) } else { count!("{s} ({n} bytes)", n, s = list::size(n)) } }

impl App {
    pub fn new(wake: Wake, scale: f32) -> App {
        use windows_sys::Win32::UI::Shell::*;
        let places = [(key("Desktop||a folder of Windows"), &FOLDERID_Desktop), (key("Downloads||a folder of Windows"), &FOLDERID_Downloads), (key("Documents||a folder of Windows"), &FOLDERID_Documents), (key("Pictures||a folder of Windows"), &FOLDERID_Pictures), (key("Home||a folder of Windows"), &FOLDERID_Profile), (key("Music||a folder of Windows"), &FOLDERID_Music), (key("Videos||a folder of Windows"), &FOLDERID_Videos)].into_iter().filter_map(|(n, id)| bin::known(id).map(|p| (n, p))).collect();
        let mut a = App { card: None, wide: wide::Wide::default(), pulls: None, columns: columns::Columns::load(), headed: vec![], heading: None, taken: None, over_at: None, orders: columns::Orders::load(), heed: heed::Heed::new(wake.clone()), pressed: Instant::now(), hand: Instant::now(), desk: None, sheets: vec![], torn: false, side: side::Side::load(), lift: None, part: Part::Look, past: false, win: None, whole: false, laid: (vec![], 1, 0), laying: None, bar: R::default(), trio: [R::default(); 3], tap: None, asked_others: 0, others_since: None, lasso: None, cells: Cells::default(), names: vec![], labels: vec![], name_box: None, writing: false, tapped: Default::default(), a_text: false, address: None, address_x: 0, cv: Canvas::new(scale), work: Work::start(wake.clone()), logos: crate::logos::Logos::new(wake.clone()), wished: vec![], pics: Pics::new(wake.clone()), view: View::Details, other: View::Large, zoomed: Instant::now(), cols: 1, boxed: (0, 0), views: view::Views::load(), page: Page::Folder, path: String::new(), before: vec![], after: vec![], rows: vec![], summed: Default::default(), shown: vec![], by: By::Name, down: false, sel: HashSet::new(), at: 0, anchor: 0, scroll: 0, ask: String::new(), ask_on: false, panel: None, panel_at: R::default(), counts: crate::counts::Counts::new(wake.clone()), counting: vec![], many: None, updates: Default::default(), palette: None, hints: palette::Hints::default(), pair: pair::Pair::default(), tickets: 0, ticket: 0, waits: None, going: None, seen: HashMap::new(), leaving: vec![], since: None, batches: vec![], entry: 0, bin_scroll: 0, drives: vec![], places, question: None, look: None, tabs: vec![tabs::Tab::default()], tab: 0, gone: vec![], a_path: false, also: vec![], told: None, colour: false, dressed: false, ring: None, menu_at: None, save_key: None, aimed: None, held: None, grip: None, late: None, pull_out: None, own: false, list_at: R::default(), rolled: Instant::now(), files: None, unclip: false, lefts: vec![], clash: VecDeque::new(), lost: HashSet::new(), seeking: false, seek_more: false, asked_at: None, vivid_at: R::default(), tinging: false, closing: false, said: None, tip: None, twins: None, twin_run: false, hits: vec![], hot: None, mouse: (-1, -1), drag: None, room: (1, 0, R::default()), now: list::from_unix(bin::now()), high: None, copy: None, title: false, reveal: false, props: None, space: None, deep: None, hunt: None, wake, naming: None, menu: None, cut: None, cut_names: HashSet::new(), steps: vec![], later: None, choosing: None, give: None, placed: crate::place::is_on(), wanted: None, aim: None };
        a.wide_read(); a.often_now(); a.work.drives(); a.work.give(Do::Tell); a
    }
    /// What to do first, here. It goes with the page or the folder it was said on.
    fn first(&mut self) { self.say(tr(FIRST), Tone::Plain); self.tip = Some(self.spot()); }
    fn spot(&self) -> (Page, String, bool) { (self.page, self.path.clone(), self.below()) }
    pub fn tip_goes(&mut self) { if self.tip.as_ref().is_some_and(|t| *t != self.spot()) { self.tip = None; if self.said.as_ref().is_some_and(|s| s.0 == tr(FIRST)) { self.said = None; } } }
    pub fn say(&mut self, s: impl Into<String>, t: Tone) { self.said = Some((s.into(), t, Instant::now())); }

    // ---- going places ----

    /// Another program opened this folder. A question that is open, or a name being typed, comes first.
    pub fn sent(&mut self, p: &str) { if p.is_empty() { return; } if self.question.is_some() || self.naming.is_some() { self.later = Some(p.into()); } else { self.menu = None; self.palette = None; self.props = None; self.ask_on = false; self.visit(p); } }

    /// Another program's "Save as" window waits for a folder.
    pub fn wanted_by(&mut self, top: isize, hidden: bool) { if self.question.is_some() { self.cancel(); } self.named(false); self.menu = None; self.props = None; self.look = None; self.ask_on = false; if self.page != Page::Folder { self.page = Page::Folder; } self.said = None; self.choosing = Some((top, hidden)); self.title = true; }
    /// The folder it would get: the one that is chosen in the list, otherwise the one that is open.
    pub fn choice(&self) -> String { let one = (self.sel.len() == 1).then(|| self.sel.iter().next().and_then(|i| self.rows.get(*i as usize))).flatten().filter(|r| r.dir() && !r.odd); one.map_or_else(|| self.path.clone(), |r| join(&self.path, &r.name)) }
    /// The window was closed and Kaidō stays ready. A question is answered with no, and big lists may leave the memory.
    /// The top of the window, where it can be taken along: no button and no tab is there, and no menu.
    pub fn on_bar(&self, x: i32, y: i32) -> bool { self.bar.has(x, y) && matches!(self.under(x, y), None | Some(Act::Shut)) }
    /// The folders that are open, kept for the next start, if somebody wants that. Otherwise nothing is noted.
    pub fn keep_open(&mut self) { let f = bin::home().join("open folders.txt"); if like::get(K::Start) == 1 { like::write(&f, &self.open_now()); } else if f.exists() { let _ = std::fs::remove_file(&f); } }
    pub fn last_time(&mut self) -> bool { like::get(K::Start) == 1 && std::fs::read_to_string(bin::home().join("open folders.txt")).is_ok_and(|s| self.as_before(&s)) }
    /// Out of sight for a minute: what is only for looking at leaves the memory.
    pub fn lighten(&mut self) { self.pics.forget(); self.cv.resize(1, 1); }
    pub fn rest(&mut self) { self.palette = None; self.leaves(); self.lift = None; if self.question.is_some() { self.cancel(); } self.named(false); self.menu = None; self.props = None; self.look = None; self.choosing = None; if self.page != Page::Folder { self.page = Page::Folder; } self.space = None; self.twins = None; }
    pub fn go(&mut self, to: &str) { self.page = Page::Folder; self.look(to, Way::New); }
    /// Windows wants these chosen, for "Show in folder" of another program.
    pub fn pointed(&mut self, v: &[String]) {
        if self.question.is_some() || self.naming.is_some() { return; } let Some(p) = v.first() else { return }; let Some(q) = parent(p) else { return }; let n = last(p).to_string();
        self.also = v.iter().filter(|p| parent(p).is_some_and(|r| r == q)).map(|p| last(p).to_string()).collect();
        self.menu = None; self.props = None; self.ask_on = false; self.page = Page::Folder;
        if self.going.is_none() && q.eq_ignore_ascii_case(&self.path) { /* The list stays where it is, if it is the folder's own. */ if self.deep.take().is_some() || !self.ask.is_empty() { self.ask.clear(); self.bare(); } self.sel.clear(); self.wanted = Some((n, false)); self.again(); } else { self.visit(&q); self.ask.clear(); self.wanted = Some((n.clone(), false)); self.aim = Some((q.trim_end_matches('\\').into(), n)); }
    }
    /// Windows names several one after the other. The first one says that the choice begins anew.
    pub fn told_these(&mut self, v: &[(String, bool)]) {
        let mut all = self.told.take().filter(|t| t.1.elapsed().as_secs() < 3).map_or(vec![], |t| t.0); for (p, anew) in v { if *anew || all.first().is_some_and(|a| parent(a) != parent(p)) { all.clear(); } if !all.contains(p) { all.push(p.clone()); } }
        self.pointed(&all); self.told = Some((all, Instant::now()));
    }
    /// To a folder, and there to one thing in it.
    fn go_for(&mut self, q: &str, n: String) { self.go(q); self.aim = Some((q.trim_end_matches('\\').into(), n)); }
    fn look(&mut self, to: &str, way: Way) { if way != Way::Same { self.aim = None; } self.new_ticket(); self.waits.get_or_insert(Instant::now()); self.going = Some((to.into(), way)); let (by, down) = if way == Way::Same { (self.by, self.down) } else { self.orders.of(to) }; self.work.look(self.ticket, to.into(), by, down); }
    fn new_ticket(&mut self) { self.tickets += 1; self.ticket = self.tickets; }
    /// Reads the folder again, and the one beside it. What is chosen and how far it's scrolled stays.
    pub fn again(&mut self) { self.again_here(); if self.pair.on { self.over_there(|a| a.again_here()); } }
    /// Nobody has the mouse on something, and no window of ours waits for an answer: rows may move.
    fn idle(&self) -> bool { self.page == Page::Folder && self.menu.is_none() && self.naming.is_none() && self.address.is_none() && self.question.is_none() && self.lasso.is_none() && self.drag.is_none() && self.grip.is_none() && self.lift.is_none() && self.held.is_none() && !self.own && self.tap.is_none() && self.late.is_none() && self.heading.is_none() && self.taken.is_none() && self.pulls.is_none() && !self.pair.pulled && self.pull_out.is_none() && self.going.is_none() && self.pressed.elapsed().as_millis() > 700 }
    fn again_here(&mut self) { if self.deep.is_none() && !self.path.is_empty() && self.going.as_ref().is_none_or(|g| g.1 == Way::Same) { let p = self.path.clone(); self.look(&p, Way::Same); } }
    fn arrive(&mut self, real: String, rows: Vec<Row>, way: Way) {
        let same = way == Way::Same && real == self.path; if same && self.deep.is_some() { return; } self.deep = None;
        let chosen: HashSet<String> = if same && !self.sel.is_empty() { self.sel.iter().map(|i| self.rows[*i as usize].name.clone()).collect() } else { HashSet::new() };
        let here = self.name_at(); let boxed = self.lasso_names().filter(|_| same); let at = |a: &App, i: Option<usize>| i.and_then(|i| a.shown.get(i)).map(|i| a.rows[*i as usize].name.clone()); let clicked = (at(self, self.tap), at(self, self.late));
        let from = std::mem::replace(&mut self.path, real.clone());
        if !same {
            if !from.is_empty() && from != real { self.seen.insert(from.clone(), (self.scroll, here.clone())); match way { Way::New => { self.before.push(from.clone()); self.after.clear(); } Way::Before => { self.before.pop(); self.after.push(from.clone()); } Way::After => { self.after.pop(); self.before.push(from.clone()); } Way::Same => {} } }
            self.ask.clear(); self.title = true; self.naming = None; self.address = None; self.wanted = None; self.dress_folder(); self.cols = 1; self.pics.wish(vec![]);
        }
        let stood = if same { self.scroll } else { 0 }; self.rows = rows;
        for l in self.leaving.iter().filter(|l| l.from == self.path) { let n = &l.names; self.rows.retain(|r| !n.contains(&r.name)); }
        self.sel = if chosen.is_empty() { HashSet::new() } else { self.rows.iter().enumerate().filter(|(_, r)| chosen.contains(&r.name)).map(|(i, _)| i as u32).collect() };
        self.shown = list::sift(&self.rows, &self.ask); self.lasso_again(boxed); if at(self, self.tap) != clicked.0 { self.tap = None; } if at(self, self.late) != clicked.1 { self.late = None; }
        if same { self.find(&here); } else {
            // Back in a folder: where one was. Up from a folder: on that folder.
            let (s, n) = self.seen.get(&self.path).cloned().unwrap_or((0, String::new()));
            let aim = self.aim.take().filter(|a| a.0.eq_ignore_ascii_case(self.path.trim_end_matches('\\'))); let s = if aim.is_some() { 0 } else { s };
            let n = if let Some((_, n)) = aim { n } else if parent(&from).as_deref() == Some(&self.path) { last(&from).to_string() } else { n };
            self.scroll = s; self.at = 0; self.find(&n);
            if !n.is_empty() && self.name_at() == n { self.sel.insert(self.shown[self.at]); self.show(); }
        }
        if let Some((n, name)) = self.wanted.take() {
            // Its new name may not fit what was looked for. It has to stay in view.
            if !self.ask.is_empty() && self.rows.iter().any(|r| r.name == n) && !self.shown.iter().any(|i| self.rows[*i as usize].name == n) { self.ask.clear(); self.ask_on = false; self.shown = list::sift(&self.rows, ""); }
            if let Some(i) = self.shown.iter().position(|i| self.rows[*i as usize].name == n) { self.at = i; self.sel = HashSet::from([self.shown[i]]); self.show(); if name { self.name(); } } }
        // More than one was meant, and this is where they are.
        let also = std::mem::take(&mut self.also); if also.first().is_some_and(|n| *n == self.name_at()) { /* Out of view until now: into the middle, not to the edge. */ if self.scroll != stood { self.reveal = true; } let also: HashSet<String> = also.into_iter().collect(); self.sel.extend(self.shown.iter().filter(|i| also.contains(&self.rows[**i as usize].name))); }
        if self.naming.as_ref().is_some_and(|n| !self.rows.iter().any(|r| r.name == n.old)) { self.naming = None; }
        self.anchor = self.at;
    }
    // ---- names and places ----

    /// Starts typing a new name for the one that is chosen.
    fn name(&mut self) {
        if self.page != Page::Folder || self.sel.is_empty() { return; } if self.sel.len() > 1 { return self.many_names(); } if self.below() { return self.first(); } let r = &self.rows[*self.sel.iter().next().unwrap() as usize]; if r.odd { return self.say(tr("Its name isn't proper text. This trial version can't change it."), Tone::Bad); }
        if let Err(w) = bin::may(&join(&self.path, &r.name)) { return self.say(fill!("It keeps its name. {why}", why = why(w)), Tone::Bad); }
        let text: Vec<char> = r.name.chars().collect(); let stem = if r.dir() { text.len() } else { text.iter().rposition(|c| *c == '.').filter(|i| *i > 0).unwrap_or(text.len()) };
        self.naming = Some(Naming::marked(&r.name, &r.name, stem)); self.ask_on = false;
    }
    /// The typed name counts now. `stay`: a name that can't be stays open to be corrected.
    fn named(&mut self, stay: bool) {
        self.address = None;
        let Some(n) = self.naming.take() else { return }; let new = n.text.iter().collect::<String>().trim().trim_end_matches('.').to_string(); if new == n.old || new.is_empty() { return; }
        if !good(&new) { self.say(tr("Windows doesn't allow this name. It can't hold any of < > : \" / \\ | ? * and a few words, such as CON, are taken."), Tone::Bad); if stay { self.naming = Some(n); } return; }
        let Some(r) = self.rows.iter().find(|r| r.name == n.old) else { return }; let i = Item { name: n.old, dir: r.dir(), size: r.size }; self.work.give(Do::Shift { from: self.path.clone(), to: self.path.clone(), v: vec![(i, new)], undo: false });
    }
    /// The path becomes text, all of it marked.
    fn to_address(&mut self) {
        if self.page != Page::Folder || self.path.is_empty() || self.question.is_some() { return; }
        if self.address.is_some() { return; }
        self.named(false); self.ask_on = false; self.address = Some(Naming::marked("", &self.path, self.path.chars().count()));
    }
    /// Where that text leads: a folder, a file in its folder, or a terminal as in Explorer.
    fn to_there(&mut self) {
        let Some(n) = self.address.take() else { return }; let t: String = n.text.iter().collect(); let t = t.trim().trim_matches('"').trim(); if t.is_empty() { return; }
        if matches!(t.to_lowercase().as_str(), "cmd" | "powershell" | "pwsh" | "wt") { return self.work.terminal(self.path.clone()); } let p = whole(t, &self.path);
        // Nobody knows how long another PC takes to answer. The list finds out beside everything else.
        if p.starts_with(r"\\") { return self.go(&p); } match std::fs::metadata(&p) { Ok(m) if m.is_dir() => if p.trim_end_matches('\\').eq_ignore_ascii_case(self.path.trim_end_matches('\\')) { self.again() } else { self.go(&p) }, Ok(_) => self.pointed(&[p]), Err(_) => { self.say(fill!("There is no “{a}”.", a = p), Tone::Bad); self.address = Some(n); } }
    }
    fn spell(&mut self, c: char) { let (n, most) = if self.address.is_some() { (&mut self.address, 4000) } else { (&mut self.naming, 255) }; if let Some(n) = n { n.put(c, most); } }
    pub fn can_paste(&self) -> bool { self.palette.is_none() && self.page == Page::Folder && self.question.is_none() && self.naming.is_none() && self.address.is_none() && self.deep.is_none() && !self.ask_on && self.cut.as_ref().is_some_and(|c| c.groups.iter().any(|(d, v)| (c.copy || *d != self.path) && (self.lost.is_empty() || v.iter().any(|i| !self.lost.contains(&join(d, &i.name).to_lowercase()))))) }
    /// Looks whether what was cut or copied is still there. If not, nobody is offered to paste it.
    fn seek(&mut self) { let Some(c) = &self.cut else { self.lost.clear(); return }; if self.seeking { self.seek_more = true; return; } self.seeking = true; self.work.missing(c.groups.iter().flat_map(|(d, v)| v.iter().map(move |i| join(d, &i.name))).collect()); }
    /// The right mouse button.
    pub fn cut_words(&self) -> String { self.cut.as_ref().map_or(String::new(), |c| { let v = c.left(&self.lost).items(); let say = |what: String| if c.copy { fill!("Copy {what} here", what = what) } else { fill!("Paste {what}", what = what) }; let s = say(names(&v)); if s.chars().count() > 38 { say(list::things(v.len() as u64)) } else { s } }) }
    fn cut_now(&mut self, copy: bool) {
        if self.below() { return self.first(); } let v = self.chosen(); if v.is_empty() { return; } if v.iter().any(|r| r.odd) { return self.say(tr("One of these has a name that isn't proper text. This trial version can't move or copy it."), Tone::Bad); }
        let link = v.iter().any(|r| r.link);
        let v: Vec<Item> = v.iter().map(|r| Item { name: r.name.clone(), dir: r.dir(), size: r.size }).collect(); if let (false, Some(Err(w))) = (copy, v.iter().map(|i| bin::may(&join(&self.path, &i.name))).find(|r| r.is_err())) { return self.say(fill!("It stays where it is. {why}", why = why(w)), Tone::Bad); }
        self.lost.clear(); self.files = Some((v.iter().map(|i| join(&self.path, &i.name)).collect(), copy || link)); if copy { self.cut_names.clear(); self.say(fill!("Copied {what}. Go where the copy should be and press {key}.", what = names(&v), key = words::keys("Ctrl + V")), Tone::Plain); self.cut = Some(Held { groups: vec![(self.path.clone(), v)], copy, theirs: false }); return; }
        self.say(words::sentences(&[&fill!("Ready to move {what}. Go where it should be and press {key}. Until then it stays here.", what = names(&v), key = words::keys("Ctrl + V")), if link { tr(ONLY_COPY) } else { "" }]), Tone::Plain); self.cut_names = v.iter().map(|i| i.name.clone()).collect(); self.cut = Some(Held { groups: vec![(self.path.clone(), v)], copy, theirs: false });
    }
    /// The very things that were cut here. A program that saves the clipboard again often loses the note that they are to be moved.
    pub fn still_cut(&self, v: &[String]) -> bool { self.cut.as_ref().is_some_and(|c| !c.copy && { let mut a: Vec<String> = c.groups.iter().flat_map(|(d, i)| i.iter().map(move |i| join(d, &i.name).to_lowercase())).collect(); let mut b: Vec<String> = v.iter().map(|p| p.to_lowercase()).collect(); a.sort(); b.sort(); a == b }) }
    /// Another program copied something: files, or anything else.
    pub fn clipboard(&mut self, v: Option<(Vec<String>, bool)>) { self.cut_names.clear(); self.cut = v.map(|(v, copy)| Held { groups: courier::groups(v.into_iter()), copy, theirs: true }).filter(|h| !h.groups.is_empty()); self.lost.clear(); self.seek(); }
    fn paste_files(&mut self) {
        if !self.can_paste() { return; } let to = self.path.clone();
        if self.cut.as_ref().is_some_and(|c| c.copy) { let groups = self.cut.as_ref().unwrap().left(&self.lost).groups; return self.bring(Held { groups, copy: true, theirs: false }, to); }
        let Some(h) = self.cut.take().map(|h| h.left(&self.lost)) else { return }; self.cut_names.clear(); self.unclip = true; self.bring(h, to);
    }
    /// Copies or moves things to a folder.
    fn bring(&mut self, mut h: Held, to: String) {
        if h.copy { return self.work.courier.give(courier::Order { groups: h.groups, to, gone: false }); } h.groups.retain(|g| g.0 != to);
        if h.theirs { if let Some(Err(w)) = h.groups.iter().flat_map(|g| g.1.iter().map(|i| bin::may(&join(&g.0, &i.name)))).find(|r| r.is_err()) { return self.say(fill!("Nothing was moved. {why}", why = why(w)), Tone::Bad); } for (d, v) in &mut h.groups { for i in v { if let Ok(m) = std::fs::symlink_metadata(join(d, &i.name)) { i.dir = m.is_dir(); i.size = if i.dir { 0 } else { m.len() }; } } } }
        // On the same drive it only gets a new place. To another one it is copied, checked, and then put into the bin.
        let c = |p: &str| p.get(..2).map(|s| s.to_uppercase()); let (near, far): (Vec<_>, Vec<_>) = h.groups.into_iter().partition(|g| c(&g.0) == c(&to));
        for (from, v) in near { self.work.give(Do::Shift { from, to: to.clone(), v: v.into_iter().map(|i| (i.clone(), i.name)).collect(), undo: false }); } if !far.is_empty() { self.work.courier.give(courier::Order { groups: far, to, gone: true }); }
    }
    /// Whether the window may close at once. While something is being copied, it asks first.
    pub fn may_close(&mut self) -> bool { if self.closing || !self.work.courier.busy() && !self.leaving.iter().any(|l| l.burn) { return true; } if self.question.is_none() { self.menu = None; self.named(false); self.question = Some(Question { about: About::Close, yes: false }); self.asked_at = Some(Instant::now()); } false }
    fn carried(&mut self, d: courier::Done) {
        let v: Vec<Item> = d.order.groups.iter().flat_map(|g| g.1.iter().cloned()).collect(); let (what, gone) = (names(&v), d.order.gone); let secs = d.took.as_secs_f64(); let long = if secs < 0.1 { tr("at once").to_string() } else if secs < 10.0 { fill!("in {t} seconds", t = words::tenth(secs)) } else if secs < 90.0 { fill!("in {t} seconds", t = format!("{secs:.0}")) } else { fill!("in {t} minutes", t = format!("{:.0}", secs / 60.0)) };
        let files = words::list(&[&list::files(d.files as u64), &list::size(d.bytes)]); let mut bad = true; let whole = (d.batches.len() > 0 || d.shed > 0) && d.stayed == 0; let to = last(&d.order.to).to_string();
        let first = if d.stopped { bad = false; if d.files == 0 { tr("Stopped. Nothing was copied.").into() } else { count!("Stopped. {n} files are finished and stay in “{to}”.", d.files, to = to) } }
            else if let Some(w) = &d.wrong { let w = words::ended(w); if d.files == 0 { w } else { fill!("{files} copied, then it ended. {why}", files = files, why = w) } }
            else if d.failed > 0 { let (n, w) = d.first.clone().unwrap_or_default(); count!("{n} files couldn't be copied. “{a}”: {why}", d.failed, a = n, why = words::ended(&w)) }
            else { bad = false; if whole && d.shed > 0 { fill!("Moved {what} to “{to}”: {files}, checked, {long}.", what = what, to = to, files = files, long = long) } else if whole { fill!("Moved {what} to “{to}”: {files}, checked, {long}. The originals are in Kaidō's bin; emptying it frees the space.", what = what, to = to, files = files, long = long) } else { fill!("Copied {what}: {files}, checked, {long}.", what = what, files = files, long = long) } };
        let mut s = vec![first]; if d.skipped > 0 { s.push(count!("{n} files were left out.", d.skipped)); }
        if gone && !whole { s.push(if d.newer > 0 { tr("Something on the stick is new or different from its copy, so it stayed there.") } else if d.left > 0 && d.left == d.stayed && d.failed + d.skipped == 0 { tr("The copy is whole, but not all of the originals could be taken away.") } else if d.batches.is_empty() && !d.went { tr("The originals are still where they were.") } else { tr("What didn't arrive whole is still where it was.") }.into()); if let Some(n) = &d.lacks { s.push(fill!("“{a}” has something attached to it that wouldn't come along.", a = n)); } }
        if d.went { s.push(tr("This can't be undone.").into()); }
        self.say(words::sentences(&s.iter().map(|s| s.as_str()).collect::<Vec<_>>()), if bad { Tone::Bad } else { Tone::Good });
        /* Whoever chose something else meanwhile keeps it: their next key is meant for that. */ if self.path == d.order.to && (self.sel.is_empty() || self.hand.elapsed() > d.took) { if let Some(i) = d.tops.first() { self.wanted = Some((i.0.name.clone(), false)); } }
        // Undoing it like a copy would leave nothing where it was.
        if d.went { let low = |p: &str| format!(r"{}\", p.trim_end_matches('\\').to_lowercase()); let to = low(&d.order.to);
            // An older copy into the same place could now be the only one there is.
            self.steps = std::mem::take(&mut self.steps).into_iter().flat_map(|s| match s { Step::Carry { batches, to: t, .. } if low(&t).starts_with(&to) || to.starts_with(&low(&t)) => batches.into_iter().map(Step::Bin).collect(), s => vec![s] }).collect();
            for b in d.batches { self.steps.push(Step::Bin(b)); } self.steps.push(Step::Off); }
        else if !d.tops.is_empty() && (!gone || d.batches.is_empty() || whole) { self.steps.push(Step::Carry { batches: d.batches, to: d.order.to, tops: d.tops }); } else if d.batches.is_empty() { if d.files > 0 { self.steps.push(Step::Fixed); } } else { for b in d.batches { self.steps.push(Step::Bin(b)); } }
        self.again();
    }
    /// What Ctrl + Z would do, in words.
    pub fn undo_words(&self) -> Option<String> { if self.leaving.iter().any(|l| !l.burn) || self.work.busy() { return None; } for s in self.steps.iter().rev() { match s { Step::Bin(id) => if let Some(b) = self.batches.iter().find(|b| b.id == *id && b.state == State::Here) { return Some(fill!("Put back {what}", what = names(&b.items))); }, Step::Shift { from, to, .. } => return Some(if from == to { tr("Undo renaming") } else { tr("Undo moving") }.into()), Step::Meet { .. } => return Some(tr("Undo moving").into()), Step::Fixed => return Some(tr("Undo copying").into()), /* No button that promises it. Ctrl + Z says why. */ Step::Off => return None, Step::Twins(v) => if self.batches.iter().any(|b| b.state == State::Here && v.contains(&b.id)) { return Some(tr("Put the duplicates back").into()); }, Step::Made(..) => return Some(tr("Undo new folder").into()), Step::Blank(..) => return Some(tr("Undo new file").into()), Step::Carry { batches, .. } => return Some(if batches.is_empty() { tr("Undo copying") } else { tr("Undo moving") }.into()) } } self.undoable().map(|b| fill!("Put back {what}", what = names(&b.items))) }
    pub(crate) fn undo(&mut self) {
        if self.leaving.iter().any(|l| !l.burn) || self.work.busy() { return; }
        while let Some(s) = self.steps.pop() { match s {
            Step::Bin(id) => if let Some(b) = self.batches.iter().find(|b| b.id == id && b.state == State::Here).cloned() { return self.work.give(Do::Back(b)); },
            Step::Shift { from, to, v } => return self.work.give(Do::Shift { from: to, to: from, v: v.into_iter().map(|(i, n)| (Item { name: n, ..i.clone() }, i.name)).collect(), undo: true }), Step::Meet { what, moves, gone } => return self.work.give(Do::Part(what, moves, gone)),
            Step::Twins(v) => { let b: Vec<Batch> = self.batches.iter().filter(|b| b.state == State::Here && v.contains(&b.id)).cloned().collect(); if !b.is_empty() { return self.work.give(Do::Backs(b)); } }
            Step::Off => return self.say(tr("This move can't be taken back by itself, because a drive like that has no bin. Cut and paste it to bring it back."), Tone::Plain),
            Step::Fixed => return self.say(tr("This copy can't be taken back by itself, because other things are in that folder too. Next would come what was done before it."), Tone::Plain),
            Step::Made(d, n) => return self.work.give(Do::Unmake(d, n)), Step::Blank(d, n, m) => return self.work.give(Do::Unblank(d, n, m)),
            Step::Carry { batches, to, tops } => { let n = batches.len(); let b: Vec<Batch> = batches.iter().filter_map(|i| self.batches.iter().find(|b| b.id == *i && b.state == State::Here).cloned()).collect(); if b.len() < n { return self.say(tr("The originals aren't in Kaidō's bin any more, so the moved things stay where they are now."), Tone::Plain); } return self.work.give(Do::Uncarry { batches: b, to, tops }); }
        } }
        if let Some(b) = self.undoable().cloned() { self.work.give(Do::Back(b)); }
    }
    fn shifted(&mut self, from: String, to: String, mut r: crate::shift::Shifted, undo: bool, mut far: Vec<Item>) {
        // The same letter, and yet another drive: a drive can be shown as a folder.
        if !undo { let n: HashSet<String> = r.failed.iter().filter(|f| f.1 == Why::OtherDrive).map(|f| f.0.clone()).collect(); if !n.is_empty() { r.failed.retain(|f| f.1 != Why::OtherDrive); far.retain(|i| n.contains(&i.name)); self.work.courier.give(courier::Order { groups: vec![(from.clone(), far)], to: to.clone(), gone: true }); if r.done.is_empty() && r.failed.is_empty() { return; } } }
        let renamed = from == to; let what = |v: &[(Item, String)]| names(&v.iter().map(|x| Item { name: x.1.clone(), ..x.0.clone() }).collect::<Vec<_>>());
        let good = if r.done.is_empty() { String::new() } else if undo { fill!("Taken back: {what} is as before.", what = what(&r.done)) } else if renamed && r.done.len() > 1 { count!("{n} things have new names.", r.done.len()) } else if renamed { fill!("“{old}” is called {new} now.", old = r.done[0].0.name, new = what(&r.done)) } else { fill!("Moved {what}.", what = what(&r.done)) };
        let bad = stuck(&r.failed);
        self.say(words::sentences(&[&good, bad.as_deref().unwrap_or("")]), if bad.is_some() { Tone::Bad } else { Tone::Good });
        if let Some(x) = r.done.first() { if self.path == to { self.wanted = Some((x.1.clone(), false)); if renamed && r.done.len() > 1 { self.also = r.done.iter().map(|x| x.1.clone()).collect(); } } if !undo { self.steps.push(Step::Shift { from, to, v: r.done }); } }
        self.again();
    }
    /// Folders became one with those of the same name, or that was taken back.
    fn met(&mut self, to: String, m: crate::meet::Met, undo: bool) {
        let some = !m.moves.is_empty() || !m.gone.is_empty(); let what = names(&m.what); let good = if undo && m.failed.is_empty() { fill!("Taken back: {what} is as before.", what = what) } else if undo || !some { String::new() } else if m.joined > 0 && m.what.len() > 1 { words::sentences(&[&fill!("Moved {what}.", what = what), tr("Folders with the same name were put together.")]) } else if m.joined > 0 { fill!("Put together: {what} and what was there already.", what = what) } else { fill!("Moved {what}.", what = what) };
        let left = if m.left > 0 { count!("{n} files were left out.", m.left) } else { String::new() }; let bad = stuck(&m.failed); self.say(words::sentences(&[&good, &left, bad.as_deref().unwrap_or("")]), if bad.is_some() { Tone::Bad } else { Tone::Good });
        if some && self.path == to { /* The one that was there may be written differently. */ self.wanted = m.what.first().map(|i| { let l = i.name.to_lowercase(); (self.rows.iter().find(|r| r.name.to_lowercase() == l).map_or(i.name.clone(), |r| r.name.clone()), false) }); } if some && !undo { self.steps.push(Step::Meet { what: m.what, moves: m.moves, gone: m.gone }); }
        self.again();
    }
    // ---- the search on all drives ----

    fn hunt(&mut self, only: Option<String>) {
        let words = if self.page == Page::Folder && !self.ask.trim().is_empty() { Some(self.ask.trim().to_string()) } else { None }; let here = only.clone().unwrap_or_else(|| self.path.clone());
        if self.hunt.is_none() { self.hunt = Some(Find { hunt: Hunt::start(self.wake.clone()), ask: names::Ask::default(), got: None, at: 0, picked: false, here: String::new(), left: None }); }
        let f = self.hunt.as_mut().unwrap(); if let Some(w) = words { f.ask.words = w; } if self.page != Page::Find || only.is_some() { f.here = here; f.ask.below = only; } self.page = Page::Find; self.ask_on = true; self.bin_scroll = 0; self.props = None; self.hunt_again();
    }
    /// Another question. What is shown stays until the answer is there.
    fn hunt_again(&mut self) { if self.said.as_ref().is_some_and(|s| s.1 != Tone::Bad) { self.said = None; } if let Some(f) = &mut self.hunt { f.at = 0; f.picked = false; self.bin_scroll = 0; f.hunt.ask(&f.ask); } }
    /// Takes the answer in. What is chosen stays chosen, if it is still the same list.
    fn hunted(&mut self) -> bool {
        let Some(f) = &mut self.hunt else { return false }; let Some(g) = f.hunt.news() else { return false }; if g.ask != f.ask { return false; }
        let was = f.got.as_ref().filter(|_| f.picked).and_then(|o| { let (d, i) = *o.v.get(f.at)?; Some((o.lists[d as usize].clone(), i)) }); if let Some((l, i)) = was { match g.v.iter().position(|x| x.1 == i && Arc::ptr_eq(&g.lists[x.0 as usize], &l)) { Some(p) => f.at = p, None => f.picked = false } } f.at = f.at.min(g.v.len().saturating_sub(1)); f.got = Some(g); true
    }
    fn spotted(&mut self, i: usize) { if let Some(f) = &mut self.hunt { if f.got.as_ref().is_some_and(|g| i < g.v.len()) { f.at = i; f.picked = true; let (n, i) = (self.room.0, i as i32); if i < self.bin_scroll { self.bin_scroll = i; } else if i >= self.bin_scroll + n { self.bin_scroll = i - n + 1; } } } }
    /// Something found: where it is, whether it is a folder one can go into, its size.
    pub fn found(&self, i: usize) -> Option<(String, bool, u64)> { let g = self.hunt.as_ref()?.got.as_ref()?; let (d, i) = *g.v.get(i)?; let n = g.lists[d as usize].read().unwrap(); Some((join(&n.folder(i), n.name(i)), n.is_dir(i) && !n.is_link(i), n.size(i))) }
    fn picked(&self) -> Option<(String, bool, u64)> { let f = self.hunt.as_ref()?; if self.page == Page::Find && f.picked { self.found(f.at) } else { None } }
    /// What is typed goes into this field.
    pub fn typed(&self) -> &str { if self.page == Page::Find { self.hunt.as_ref().map_or("", |f| &f.ask.words) } else { &self.ask } }
    fn hunt_key(&mut self, k: Key, m: Mods) {
        let Some(f) = &mut self.hunt else { return }; let n = f.got.as_ref().map_or(0, |g| g.v.len()); let (at, on, fit) = (f.at, f.picked, self.room.0.max(2) as usize - 1);
        match k {
            Key::Down => self.spotted(if on { (at + 1).min(n.saturating_sub(1)) } else { 0 }), Key::Up => self.spotted(at.saturating_sub(1)), Key::PageDown => self.spotted((at + fit).min(n.saturating_sub(1))), Key::PageUp => self.spotted(at.saturating_sub(fit)), Key::Home => self.spotted(0), Key::End => self.spotted(n.saturating_sub(1)),
            Key::Enter if m.ctrl => self.act(Act::Where, m), Key::Enter => if on { self.act(Act::Open, m); } else { self.spotted(0); }, Key::Delete => self.first(), Key::F5 => f.hunt.again(),
            Key::Back => { if m.ctrl { f.ask.words.clear(); } else { f.ask.words.pop(); } self.ask_on = true; self.hunt_again(); }
            Key::Escape => if !f.ask.words.is_empty() { f.ask.words.clear(); self.hunt_again(); } else { self.page = Page::Folder; self.ask_on = false; }, _ => {}
        }
    }

    // ---- what takes up the space ----

    fn space(&mut self, top: String) {
        if self.space.as_ref().is_some_and(|s| s.top == top) { self.page = Page::Space; return; } if let Some(s) = &self.space { s.live.stop.store(true, Release); }
        self.ask_on = false; self.bin_scroll = 0; self.page = Page::Space; let letter = drive(&top); self.space = Some(Space { letter, live: match letter { Some(c) if helper::ready() => space::count_direct(c, self.wake.clone()), _ => space::count(vec![top.clone()], true, self.wake.clone()) }, top, tree: None, at: 0, list: vec![], pick: None, over: None, map: vec![], made: None, image: vec![], past: None, grew: false });
    }
    /// Whether the drive could be read directly, but isn't.
    pub fn can_direct(&self) -> bool { self.space.as_ref().is_some_and(|s| !s.live.direct.load(Acquire) && s.live.refused.load(Acquire) == 0 && s.letter.is_some()) }
    fn direct(&mut self) { if !self.can_direct() { return; } let Some(s) = &mut self.space else { return }; let Some(c) = s.letter else { return }; s.live.stop.store(true, Release); let top = s.top.clone(); self.bin_scroll = 0; self.space = Some(Space { letter: Some(c), live: space::count_direct(c, self.wake.clone()), top, tree: None, at: 0, list: vec![], pick: None, over: None, map: vec![], made: None, image: vec![], past: None, grew: false }); }
    /// Reading directly didn't work: the ordinary way, and why.
    fn refused(&mut self) -> bool {
        let Some(s) = &mut self.space else { return false }; if !s.live.direct.load(Acquire) || !s.live.done.load(Acquire) { return false; } let why = s.live.refused.load(Acquire); if why == 0 { return false; }
        s.live = space::count(vec![s.top.clone()], true, self.wake.clone()); if why != 1 { s.live.refused.store(why, Release); problems::note(Problem::Space, problems::Detail::System(why as i32)); }
        self.say(if why == 1 { tr("Without permission Kaidō goes through the folders. That takes longer.") } else { tr("This drive can't be read directly, so Kaidō goes through the folders.") }, Tone::Plain); true
    }
    fn into(&mut self, d: u32) { if let Some(s) = &mut self.space { if let Some(t) = &s.tree { let from = s.at; let up = t.v[from as usize].up; s.at = d; s.list = s.order(d); s.pick = None; s.over = None; s.made = None; self.bin_scroll = 0; if up == d && from != d { s.pick = Some(Bit::Dir(from)); if let Some(i) = s.list.iter().position(|b| *b == Bit::Dir(from)) { self.bin_scroll = (i as i32 - 4).max(0); } } } } }
    /// Takes the finished count in. True once.
    fn counted(&mut self) -> bool { if self.refused() { return true; } let Some(s) = &mut self.space else { return false }; if s.tree.is_some() { return false; } let Some(t) = s.live.tree.lock().unwrap().take() else { return false }; s.past = s.live.past.lock().unwrap().take(); s.tree = Some(t); s.list = s.order(0); true }
    fn grew(&mut self, on: bool) { if let Some(s) = &mut self.space { s.grew = on; s.list = s.order(s.at); self.bin_scroll = 0; } }
    /// Where something on this page really is.
    pub fn spot_path(&self, b: Bit) -> Option<String> { let s = self.space.as_ref()?; let w = s.tree.as_ref()?.way(b); Some(if w.is_empty() { s.top.clone() } else { join(&s.top, &w) }) }
    fn on_map(&self, x: i32, y: i32) -> Option<usize> { let (x, y) = (x as f32, y as f32); self.space.as_ref()?.map.iter().rposition(|b| x >= b.x && y >= b.y && x < b.x + b.w && y < b.y + b.h) }
    /// The folder of the current one that this lies in.
    fn step_to(&self, b: Bit) -> Option<u32> { let s = self.space.as_ref()?; let t = s.tree.as_ref()?; let mut d = match b { Bit::Dir(i) => i, Bit::File(d, _) | Bit::Rest(d) => d }; while d != 0 && t.v[d as usize].up != s.at { d = t.v[d as usize].up; } (d != 0 && d != s.at).then_some(d) }
    fn pick(&mut self, b: Option<Bit>) { if let Some(s) = &mut self.space { s.pick = b; } }

    // ---- properties ----

    fn properties(&mut self) {
        let (from, items): (String, Vec<Item>) = match self.page {
            Page::Folder if !self.sel.is_empty() => (self.path.clone(), self.chosen().iter().map(|r| Item { name: r.name.clone(), dir: r.dir() && !r.link, size: r.size }).collect()),
            Page::Space => match self.space.as_ref().and_then(|s| s.pick).filter(|b| !matches!(b, Bit::Rest(_))).and_then(|b| Some((b, self.spot_path(b)?))) { Some((b, p)) => match parent(&p) { Some(q) => (q, vec![Item { name: last(&p).into(), dir: matches!(b, Bit::Dir(_)), size: safe::facts(&p).map_or(0, |f| f.size) }]), None => return self.about(p) }, None => return },
            Page::Find => match self.picked() { Some((p, dir, size)) => match parent(&p) { Some(q) => (q, vec![Item { name: last(&p).into(), dir, size }]), None => return }, None => return },
            Page::Folder if !self.path.is_empty() => return self.about(self.path.clone()), _ => return,
        };
        self.know(from, items);
    }
    /// The same for one folder or drive, by its path.
    fn about(&mut self, p: String) { match parent(&p) { Some(q) => self.know(q, vec![Item { name: last(&p).into(), dir: true, size: 0 }]), None => {
        let mut rows = vec![(tr("Kind||in Properties"), tr("Drive||what this is").to_string())]; if let Some(d) = self.drives.iter().find(|d| d.at.trim_end_matches('\\') == p.trim_end_matches('\\')) { rows.extend([(tr("Room for||in Properties"), exact(d.all)), (tr("Used||in Properties"), exact(d.all - d.free.min(d.all))), (tr("Free||in Properties"), exact(d.free))]); }
        self.menu = None; self.props = Some(Props { title: p[..2].to_string(), rows, live: Some(space::count(vec![p.clone()], false, self.wake.clone())), add: (0, 0), place: Some(p) }); } } }
    fn know(&mut self, from: String, items: Vec<Item>) {
        let one = (items.len() == 1).then(|| join(&from, &items[0].name)); let mut rows = vec![];
        if let Some(p) = &one { let low = items[0].name.to_lowercase(); rows.push((tr("Kind||in Properties"), if items[0].dir { tr("Folder||kind of file").into() } else { let mut e = list::word_of(&low); if let Some(x) = low.rsplit_once('.').filter(|x| !x.0.is_empty() && list::is_known(x.1)) { e += &format!(" (.{})", x.1); } e })); if let Some(i) = safe::facts(p) { if i.link { rows[0].1 = tr("Link: only itself, not what it leads to").into(); } rows.push((tr("Changed||in Properties"), list::day(i.changed, self.now))); rows.push((tr("Made||in Properties"), list::day(i.made, self.now))); let mut a = vec![]; if i.attr & 1 != 0 { a.push(tr("write-protected||a file")); } if i.attr & 2 != 0 { a.push(tr("hidden||a file")); } if i.attr & 0x800 != 0 { a.push(tr("compressed||a file")); } if i.attr & 0x4000 != 0 { a.push(tr("encrypted||a file")); } if i.attr & 0x40_1000 != 0 { a.push(tr("only in the cloud||a file")); } if !a.is_empty() { rows.push((tr("Also||in Properties"), words::list(&a))); } } }
        rows.insert(rows.len().min(1), (tr("In||in Properties"), from.clone())); let add = items.iter().filter(|i| !i.dir).fold((0, 0), |a, i| (a.0 + 1, a.1 + i.size)); let dirs: Vec<String> = items.iter().filter(|i| i.dir).map(|i| join(&from, &i.name)).collect();
        self.menu = None; self.props = Some(Props { title: names(&items), rows, live: (!dirs.is_empty()).then(|| space::count(dirs.clone(), false, self.wake.clone())), add, place: if items.len() == 1 { dirs.first().cloned() } else { None } });
    }
    fn close_props(&mut self) -> bool { if let Some(p) = self.props.take() { if let Some(l) = p.live { l.stop.store(true, Release); } true } else { false } }
    pub fn can_before(&self) -> bool { self.page != Page::Folder || !self.before.is_empty() }
    pub fn can_after(&self) -> bool { !self.after.is_empty() }
    pub fn name_here(&self) -> String { self.name_at() }
    fn name_at(&self) -> String { self.shown.get(self.at).map_or(String::new(), |i| self.rows[*i as usize].name.clone()) }
    fn find(&mut self, n: &str) { if let Some(i) = self.shown.iter().position(|i| self.rows[*i as usize].name == n) { self.at = i; } self.at = self.at.min(self.shown.len().saturating_sub(1)); }
    /// Scrolls so that the current row can be seen.
    fn show(&mut self) { let (n, _, _) = self.room; let at = (self.at / self.cols.max(1)) as i32; if at < self.scroll { self.scroll = at; } else if at >= self.scroll + n { self.scroll = at - n + 1; } }
    pub fn sort(&mut self, by: By) {
        self.down = if self.by == by { !self.down } else { matches!(by, By::Time | By::Size | By::Made | By::Seen) }; self.by = by; self.order(); if self.page == Page::Folder && !self.below() && !self.path.is_empty() { let (p, d) = (self.path.clone(), self.down); self.orders.set(&p, by, d); }
    }
    fn order(&mut self) { let by = self.by;
        let (here, chosen): (String, HashSet<String>) = (self.name_at(), self.sel.iter().map(|i| self.rows[*i as usize].name.clone()).collect());
        list::sort(&mut self.rows, by, self.down);
        self.sel = self.rows.iter().enumerate().filter(|(_, r)| chosen.contains(&r.name)).map(|(i, _)| i as u32).collect();
        self.shown = list::sift(&self.rows, &self.ask); self.find(&here); self.anchor = self.at; if !chosen.is_empty() { self.show(); }
    }
    fn asked(&mut self) {
        if self.ask.trim().is_empty() && self.deep.take().is_some() { self.bare(); self.again(); }
        if let Some(d) = &mut self.deep { self.rows = d.ask(&self.ask); list::sort(&mut self.rows, self.by, self.down); }
        self.shown = list::sift(&self.rows, &self.ask); self.scroll = 0; self.at = 0; self.anchor = 0; self.sel.clear();
    }
    /// Takes in what the search found since. What is chosen stays chosen.
    fn gather(&mut self) -> bool { let Some(d) = &mut self.deep else { return false }; let Some(new) = d.pull() else { return false }; if !new.is_empty() { let at0 = self.sel.is_empty() && self.scroll == 0; self.rows.extend(new); self.order(); if at0 { self.at = 0; self.anchor = 0; } } true }
    /// An empty list, with nothing left that points into the old one.
    fn bare(&mut self) { self.rows.clear(); self.shown.clear(); self.sel.clear(); self.scroll = 0; self.at = 0; self.anchor = 0; }
    fn below(&self) -> bool { self.deep.is_some() }

    // ---- deleting ----

    /// How many folders are chosen, and the size of the files. Asked for with every picture, so it is only added up when something else is chosen.
    pub fn chosen_sum(&mut self) -> (u64, u64) {
        let of = (self.rows.as_ptr() as usize, self.rows.len(), self.ticket, self.sel.len(), self.sel.iter().fold(0u64, |a, i| a.wrapping_add((*i as u64 + 1).wrapping_mul(0x9e37_79b9_7f4a_7c15).rotate_left(31).wrapping_mul(0xbf58_476d_1ce4_e5b9)))); if self.summed.0 != of { let add = |a: (u64, u64), r: &Row| if r.dir() { (a.0 + 1, a.1) } else { (a.0, a.1 + r.size) }; self.summed = (of, if self.sel.len() == self.rows.len() { self.rows.iter().fold((0, 0), add) } else { self.sel.iter().map(|i| &self.rows[*i as usize]).fold((0, 0), add) }); } self.summed.1
    }
    pub fn chosen(&self) -> Vec<&Row> { let mut v: Vec<u32> = self.sel.iter().copied().collect(); v.sort_unstable(); v.into_iter().map(|i| &self.rows[i as usize]).collect() }
    pub fn delete(&mut self, good: bool) {
        if self.page == Page::Bin { if good || self.batches.get(self.entry).is_some_and(|b| b.state == State::Here) { self.act(Act::ForGood, Mods::default()); } return; }
        if self.page == Page::Twins { return self.twins_ask(); }
        if self.page == Page::Folder && self.below() { return self.first(); }
        if self.page != Page::Folder || self.going.as_ref().is_some_and(|g| g.1 != Way::Same) { return; }
        let v = self.chosen();
        if v.is_empty() { return; }
        if v.iter().any(|r| r.odd) { return self.say(tr("One of these has a name that isn't proper text. This trial version can't touch it."), Tone::Bad); }
        let items: Vec<Item> = v.iter().map(|r| Item { name: r.name.clone(), dir: r.dir(), size: if r.dir() { 0 } else { r.size } }).collect();
        // Said before the question, not after it.
        if let Some(Err(w)) = items.iter().map(|i| bin::may(&join(&self.path, &i.name))).find(|r| r.is_err()) { return self.say(fill!("Nothing was deleted. {why}", why = why(w)), Tone::Bad); }
        let card = self.card; let good = good || card.is_some_and(|c| c.bare);
        if !good && (items.iter().all(|i| !i.dir) || like::get(K::Ask) == 1) { let p = self.path.clone(); return self.leave(p, items, false, None, None, None); }
        let (t, done, hand) = self.work.weigh(self.path.clone(), items.clone());
        self.question = Some(Question { about: About::Delete { from: self.path.clone(), items, good, card, t, done, hand: Some(hand) }, yes: !good });
    }
    fn leave(&mut self, from: String, items: Vec<Item>, good: bool, card: Option<bin::Card>, all: Option<(u64, u64)>, wait: Option<JoinHandle<()>>) {
        let names: HashSet<String> = items.iter().map(|i| i.name.clone()).collect();
        if self.path == from { self.rows.retain(|r| !names.contains(&r.name)); self.sel.clear(); self.shown = list::sift(&self.rows, &self.ask);
            // What was looked for is gone, so the search is over.
            if self.shown.is_empty() && !self.ask.is_empty() { self.ask_on = false; self.ask.clear(); self.shown = list::sift(&self.rows, ""); }
            self.at = self.at.min(self.shown.len().saturating_sub(1)); self.anchor = self.at; }
        self.leaving.push(Leaving { from: from.clone(), names, kept: items.len(), burn: good && card.is_some_and(|c| c.bare) });
        match card { Some(card) if good && card.bare => self.work.burn(crate::work::Burn { from, items, card, all, wait }), card => self.work.give(Do::Away { from, items, good, card, wait }) }
    }
    /// Something for the bin has been taking longer than a moment.
    pub fn slow(&self) -> bool { self.since.is_some_and(|t| t.elapsed().as_millis() > 300) }
    /// The last deletion that can still be put back.
    pub fn undoable(&self) -> Option<&Batch> { if self.leaving.iter().all(|l| l.burn) { self.batches.iter().find(|b| b.state == State::Here) } else { None } }
    fn answer(&mut self, yes: bool) {
        let Some(q) = self.question.take() else { return };
        match q.about {
            About::Delete { from, items, good, card, t, done, hand } => { let all = done.load(Acquire).then(|| (t.files.load(Acquire), t.bytes.load(Acquire))); t.stop.store(true, Release); if yes { self.leave(from, items, good, card, all, hand); } }
            About::Give(v) => if yes { self.work.give(Do::Give(v)); }
            About::Clash(c) => match c.tell { Tell::Engine(t) => { let _ = t.send(if yes { Conflict::Both } else { Conflict::Skip }); } Tell::Near(m) => self.work.give(Do::Meet(m, yes)) },
            About::Join(m) => if yes { self.work.give(Do::Meet(m, true)); }
            About::Close => self.closing = yes, About::Twins { .. } => if yes { self.twins_go(); }
        }
    }

    /// Neither of the two answers.
    fn cancel(&mut self) { match &self.question { Some(Question { about: About::Clash(Clash { tell: Tell::Engine(t), .. }), .. }) => { let _ = t.send(Conflict::Ask); self.question = None; if let Some(h) = self.work.courier.haul() { h.stop(); } } Some(Question { about: About::Clash(_), .. }) => self.question = None, _ => self.answer(false) } }

    // ---- news from behind ----

    /// Takes in what the threads found out. True if something has to be drawn.
    pub fn news(&mut self) -> bool {
        let mut any = self.pics.take() | self.logos.take() | self.counts.take() | self.gather() | self.over_there(|a| a.gather()).unwrap_or(false) | self.counted() | self.twinned() | self.hunted() | self.hints_came() | self.updated() | self.menu.is_some();
        while let Ok(n) = self.work.news.try_recv() { any = true; if matches!(&n, News::Listed(t, ..) if self.pair.far.as_ref().is_some_and(|o| o.waits_for(*t))) { self.over_there(|a| a.one_news(n)); } else { self.one_news(n); } }
        self.heeded(); any
    }
    fn one_news(&mut self, n: News) {
        if self.cut.is_some() && matches!(&n, News::Listed(..) | News::Did(..) | News::Twins(_) | News::Shifted { .. } | News::Met { .. }) { self.seek(); }
        {
            match n {
                News::Listed(t, r, card) => { if self.going.as_ref().is_some_and(|g| g.1 != Way::Same) { self.look = None; } if t != self.ticket { return; } let took = self.waits.take().map_or(Duration::ZERO, |t| t.elapsed()); let Some((to, way)) = self.going.take() else { return }; match r {
                    Ok((real, mut rows, torn)) => { self.card = card; /* Each folder is sorted as somebody left it. It may really be called something else than what was asked for. */ if way != Way::Same { (self.by, self.down) = self.orders.of(&real); if self.orders.of(&to) != (self.by, self.down) { list::sort(&mut rows, self.by, self.down); } } self.heed.read(&real, took); self.arrive(real, rows, way); self.torn = torn.is_some(); }
                    // The folder that is open has gone: show the next one above.
                    Err(Why::NotThere) if way == Way::Same => if let Some(p) = parent(&to) { self.look(&p, Way::New); },
                    Err(w) => { if w == Why::NotThere { self.forget(&to); } let s = match w { Why::NotThere => fill!("“{a}” isn't there any more.", a = last(&to)), Why::NoDrive => fill!("“{a}” isn't there any more: its drive is gone.", a = last(&to)), Why::Denied => fill!("Windows doesn't let you look into “{a}”.", a = last(&to)), Why::Torn(_) => words::sentences(&[&fill!("Windows can't read “{a}”: it is damaged on the drive.", a = last(&to)), tr(MEND)]), w => fill!("“{a}” couldn't be opened. {why}", a = last(&to), why = why(w)) };
                        // What became of the copying was said a moment ago, and it matters more.
                        let s = match &self.said { Some((old, Tone::Bad, t)) if way == Way::Same && t.elapsed().as_secs() < 5 && *old != s => words::sentences(&[old, &s]), _ => s }; self.say(s, Tone::Bad); if way == Way::Before { self.before.pop(); } else if way == Way::After { self.after.pop(); } }
                } }
                News::Twins(r) => { self.twins_did(r); self.again(); }
                News::Did(d, r, t) => { self.did(d, r, t); self.again(); }
                News::Bin(b) => { let id = self.batches.get(self.entry).map(|b| b.id.clone()); self.batches = b; self.entry = id.and_then(|id| self.batches.iter().position(|b| b.id == id)).unwrap_or(self.entry).min(self.batches.len().saturating_sub(1)); if self.page == Page::Bin { let v = self.binned(); if !v.contains(&self.entry) { self.entry = v.iter().copied().find(|i| *i >= self.entry).or(v.last().copied()).unwrap_or(0); } } }
                News::Drives(d) => self.drives = d,
                News::Freed { left } => if left == 0 { self.say(tr("The space is free."), Tone::Good) } else { self.say(count!("Almost all of it is gone. {n} files couldn't be deleted. Kaidō tries again the next time it starts.", left), Tone::Bad) },
                News::Shifted { from, to, r, undo, v } => self.shifted(from, to, r, undo, v),
                News::Seen(p, s) => if let Some(l) = self.look.as_mut().filter(|l| l.path == p && l.seen.is_none()) { l.seen = Some(s); } else if let Some(l) = self.panel.as_mut().filter(|l| l.path == p) { l.seen = Some(s); },
                News::Clash(c) => self.clash.push_back(Question { about: About::Clash(c), yes: true }), News::Lost(v) => { self.seeking = false; self.lost = v; if std::mem::take(&mut self.seek_more) { self.seek(); } }, News::Join(m) => self.clash.push_back(Question { about: About::Join(m), yes: true }), News::Met { to, m, undo } => self.met(to, m, undo), News::Carried(d) => self.carried(d), News::Lefts(v) => self.lefts = v,
                News::Uncarried(moved, r) => { match r { Ok(()) => self.say(if moved { tr("Everything is back where it was. The copies are in the bin.") } else { tr("The copies are in the bin.") }, Tone::Good), Err(Why::Since) => self.say(tr("The copies have been changed since then. Nothing was taken back, everything stays where it is now."), Tone::Bad), Err(w) => self.say(fill!("Not all of it could be taken back. {why}", why = why(w)), Tone::Bad) } self.again(); }
                News::Made(d, r) => match r { Ok(n) => { if self.path == d { self.ask.clear(); self.wanted = Some((n.clone(), true)); } self.steps.push(Step::Made(d, n)); self.again(); } Err(w) => self.say(fill!("There is no new folder. {why}", why = why(w)), Tone::Bad) },
                News::Blank(d, r) => match r { Ok((n, m)) => { if self.path == d { self.ask.clear(); self.wanted = Some((n.clone(), true)); } self.steps.push(Step::Blank(d, n, m)); self.again(); } Err(w) => self.say(fill!("There is no new file. {why}", why = why(w)), Tone::Bad) },
                News::Unblank(r) => { match r { Ok(()) => self.say(tr("The new file is in the bin."), Tone::Good), Err(w) => self.say(fill!("The new file stayed. {why}", why = why(w)), Tone::Bad) } self.again(); }
                News::Others(s) => self.others(s),
                News::Unmade(r) => { match r { Ok(()) => self.say(tr("The new folder is gone again."), Tone::Good), Err(w) => self.say(fill!("The new folder stayed. {why}", why = why(w)), Tone::Bad) } self.again(); }
                News::Saved(p, h) => { use crate::saveas::How; crate::savebar::went(&p, h); match h { How::Done => self.say(fill!("The other window is in “{a}” now.", a = last(&p)), Tone::Good), How::None => self.say(fill!("{key} is for “Save as” and “Open” windows. None was in front.", key = words::keys(crate::saveas::KEY)), Tone::Plain), How::Stayed => self.say(tr("The other window didn't take the folder. Nothing was saved."), Tone::Bad) } }
                News::Unopened => { self.forget_ran(); self.say(tr("Windows couldn't open this file."), Tone::Bad); }
            }
        }
    }
    fn did(&mut self, d: Did, r: bin::Report, t: std::time::Duration) {
        let n = |n: usize| list::things(n as u64);
        let long = if t.as_millis() < 10 { tr("at once").to_string() } else if t.as_secs() < 10 { fill!("in {t} seconds", t = words::hundredth(t.as_secs_f64())) } else { fill!("in {t} seconds", t = t.as_secs()) };
        let l = if matches!(d, Did::Away | Did::Good | Did::Burnt) { self.leaving.iter().position(|l| l.burn == (d == Did::Burnt)).map(|i| self.leaving.remove(i)) } else { None };
        if d == Did::Away && r.moved > 0 { self.steps.push(Step::Bin(r.id.clone())); }
        // Something of it stayed: that has to be read, so the window doesn't close by itself any more.
        if d == Did::Burnt && !r.failed.is_empty() && matches!(&self.question, Some(Question { about: About::Close, .. })) { self.question = None; }
        let bad = r.failed.iter().find(|f| f.1 == Why::Part).or(r.failed.first()).map(|(f, w)| if f.is_empty() { why(*w) } else { fill!("“{a}”: {why}", a = f, why = why(*w)) });
        let s = match (d, r.moved, bad) {
            (Did::Away, m, None) => { let what = match &l { Some(l) if l.kept == 1 => l.names.iter().next().map_or(n(m), |x| named(x, 1)), _ => n(m) }; fill!("{what} went into the bin {long}.", what = what, long = long) }
            (Did::Good, _, None) => tr("It is out of the way, and the space is being freed.").into(),
            // Asked for good: then never a word that sounds as if it could be had back, unless it can.
            (Did::Good, m, Some(b)) if m > 0 => match r.failed.iter().find(|f| f.0.is_empty()) { Some(f) => fill!("{a} in the bin, but the space isn't free yet. {why}", a = n(m), why = why(f.1)), None => fill!("{a} deleted for good, {k} stayed. {why}", a = n(m), k = r.failed.len(), why = b) },
            (Did::Burnt, m, None) => { let what = match &l { Some(l) if l.kept == 1 => l.names.iter().next().map_or(n(m), |x| named(x, 1)), _ => n(m) }; fill!("{what} deleted for good.", what = what) }
            (Did::Burnt, 0, Some(b)) if r.failed.iter().any(|f| f.1 == Why::Part) => b, (Did::Burnt, 0, Some(b)) => fill!("Nothing was deleted. {why}", why = b), (Did::Burnt, m, Some(b)) => fill!("{a} deleted for good, {k} stayed. {why}", a = n(m), k = r.failed.len(), why = b),
            (Did::Back, m, None) if r.made => fill!("{what} back where it was. Its folder had gone, and is there again too.", what = n(m)),
            (Did::Back, m, None) => if m == 1 { fill!("It is back where it was, {long}.", long = long) } else { count!("{n} things are back where each was, {long}.", m, long = long) },
            (Did::Give, ..) if r.failed.is_empty() => tr("The space is being freed.").into(),
            (Did::Away | Did::Good, 0, Some(b)) => fill!("Nothing was deleted. {why}", why = b), (Did::Back, 0, Some(b)) => fill!("Nothing was put back. {why}", why = b),
            (Did::Away | Did::Good, m, Some(b)) => fill!("{a} in the bin, {k} stayed. {why}", a = n(m), k = r.failed.len(), why = b), (Did::Back, m, Some(b)) => fill!("{a} back, {k} still in the bin. {why}", a = n(m), k = r.failed.len(), why = b), (_, _, Some(b)) => b, (Did::Give, _, None) => String::new(),
        };
        // Said to the end: whoever waits for it has to know that it doesn't come.
        let lost = r.lost.first().map(|a| if r.lost.len() == 1 { fill!("“{a}” isn't in the bin any more. A virus scanner may have taken it.", a = a) } else { fill!("Not in the bin any more: “{a}” and {n} more. A virus scanner may have taken them.", a = a, n = r.lost.len() - 1) });
        let s = match lost { None => s, Some(l) if r.moved == 0 && r.failed.is_empty() => l, Some(l) => format!("{s} {l}") };
        self.say(s, if r.failed.is_empty() && r.lost.is_empty() { Tone::Good } else { Tone::Bad });
    }

    // ---- hands ----

    pub fn act(&mut self, a: Act, m: Mods) {
        if let Act::Far(b) = a { self.turn(); return self.act(*b, m); }
        if self.menu_took(&a) { return; } self.menu = None; if !matches!(a, Act::Nothing | Act::Bar | Act::Address) { self.named(false); }
        match a {
            Act::Win(n) => self.win = Some(n), Act::Part(p) => { self.part = p; self.bin_scroll = 0; } Act::Like(k, v) => { like::set(k, v); self.liked(k); } Act::Line(s) => like::turn(&s),
            Act::Tinge(up) => { let n = like::get(K::Vivid); like::set(K::Vivid, if up { n + 1 } else { n.saturating_sub(1) }); self.liked(K::Vivid); }
            Act::AsItCame(p) => { like::reset(p); for w in like::ALL.iter().filter(|w| w.part == p) { self.liked(w.k); } if p == Part::Side { self.side_reset(); } }
            Act::Past(p) => if self.past != p { self.past = p; self.bin_scroll = 0; self.entry = self.binned().first().copied().unwrap_or(0); }, Act::Forget => self.work.give(Do::Forget),
            Act::Theme(_) | Act::Accent(_) => { match a { Act::Theme(i) => crate::theme::wear(i), Act::Accent(c) => crate::theme::choose(c), _ => {} } self.dressed = true; /* The map is a picture that was kept. */ if let Some(s) = &mut self.space { s.made = None; } } Act::OwnAccent => self.colour = true,
            Act::Give => if let Some((t, hidden)) = self.choosing.take() { self.give = Some((t, self.choice(), hidden)); }, Act::NoGive => if let Some((t, hidden)) = self.choosing.take() { self.give = Some((t, String::new(), hidden)); },
            Act::SaveKey => self.save_key = Some(!crate::saveas::is_on()),
            Act::Box(_) | Act::Token(_) | Act::Letters(_) | Act::DoMany | Act::NoMany => self.many_act(a),
            Act::Update(n) => self.update_act(n), Act::Palette => self.palette(), Act::Pick(i) => self.palette_does(i, m), Act::All => self.key(Key::Letter('A'), Mods { ctrl: true, ..m }), Act::TabBack => self.tab_back(), Act::SettingsAt(p) => { self.act(Act::Settings, m); self.act(Act::Part(p), m); }
            Act::GoTyped(p) => { self.page = Page::Folder; self.address = Some(Naming::plain(&p)); self.to_there(); }
            Act::Far(_) | Act::Split | Act::Vivid | Act::Edge(_) | Act::Rim(_) => {} Act::Shown(b) => self.column_turned(b), Act::ShownBack => self.columns_back(), Act::Sides => self.sides(), Act::Turn => self.turn(), Act::Beside(p) => self.next_to(&p), Act::Across(copy) => self.across(copy),
            Act::Tab(i) => self.to_tab(i), Act::NoTab(i) => self.close_tab(i), Act::NewTab(p) => self.new_tab(&p, true),
            Act::Go(p) => self.go(&p), Act::Group(g) => self.fold(g), Act::Stand(o) => self.stand(o), Act::Keep(p) => self.keep_place(&p), Act::Aside(p) => self.aside(&p), Act::Pin(p, f) => self.pin(&p, f), Act::ForgetOften => self.forget_all(), Act::Run(p) => self.run(p), Act::At(p) => self.pointed(&[p]), Act::SideSettings => { self.act(Act::Settings, m); self.act(Act::Part(Part::Side), m); }
            Act::Bin => { if self.page != Page::Bin { self.past = false; self.entry = self.binned().first().copied().unwrap_or(0); self.bin_scroll = 0; } self.page = Page::Bin; self.ask_on = false; } Act::Problems => { self.bin_scroll = 0; self.page = Page::Problems; self.ask_on = false; }
            Act::Before | Act::Up if self.page == Page::Space && self.space.as_ref().is_some_and(|s| s.at != 0) => { let s = self.space.as_ref().unwrap(); let u = s.tree.as_ref().map_or(0, |t| t.v[s.at as usize].up); self.into(u); }
            Act::Before => if self.page != Page::Folder { self.page = Page::Folder; } else if let Some(p) = self.before.last().cloned() { self.look(&p, Way::Before); },
            Act::After => if let Some(p) = self.after.last().cloned() { self.page = Page::Folder; self.look(&p, Way::After); },
            Act::Up => if self.page != Page::Folder { self.page = Page::Folder; } else if let Some(p) = parent(&self.path) { self.go(&p); },
            Act::Row(i) if self.page == Page::Find => self.spotted(i), Act::Row(i) => { self.ask_on = false; self.choose(i, m); } Act::Head(b) => self.sort(b), Act::Ask => self.ask_on = true, Act::Clear if self.page == Page::Find => { if let Some(f) = &mut self.hunt { f.ask.words.clear(); } self.ask_on = true; self.hunt_again(); } Act::Clear => { self.ask.clear(); self.asked(); }
            Act::Find(p) => self.hunt(p), Act::Kinds(k) => { if let Some(f) = &mut self.hunt { f.ask.kinds = if f.ask.kinds == k { Kinds::All } else { k }; } self.hunt_again(); } Act::Only => { if let Some(f) = &mut self.hunt { f.ask.below = if f.ask.below.is_none() { Some(f.here.clone()) } else { None }; } self.hunt_again(); }
            // First the order one expects, then the other way round, then what fits best again.
            Act::Column(o) => { if let Some(f) = &mut self.hunt { let down = matches!(o, Order::Time | Order::Size); if f.ask.order != o { f.ask.order = o; f.ask.down = down; } else if f.ask.down == down { f.ask.down = !down; } else { f.ask.order = Order::Best; f.ask.down = false; } } self.hunt_again(); }
            Act::Entry(i) => self.entry = i,
            Act::PutBack => if let Some(b) = self.batches.get(self.entry).filter(|b| b.state == State::Here).cloned() { self.work.give(Do::Back(b)); },
            Act::Undo => self.undo(),
            Act::ForGood => if let Some(b) = self.batches.get(self.entry).filter(|b| b.state == State::Here).cloned() { self.question = Some(Question { about: About::Give(vec![b]), yes: false }); },
            Act::EmptyAll => { let v: Vec<Batch> = self.batches.iter().filter(|b| b.state == State::Here).cloned().collect(); if !v.is_empty() { self.question = Some(Question { about: About::Give(v), yes: false }); } }
            Act::Delete => self.delete(m.shift), Act::Quench => self.work.quench(), Act::Pause => { let p = !self.work.paused.load(Acquire); self.work.pause(p); }
            Act::Yes => self.answer(true), Act::No => self.answer(false), Act::Cancel => self.cancel(),
            Act::Hold => if let Some(h) = self.work.courier.haul() { h.pause(!h.paused.load(Acquire)); }, Act::Halt => if let Some(h) = self.work.courier.haul() { h.stop(); },
            Act::GoOn => if !self.lefts.is_empty() { let l = self.lefts.remove(0); self.said = None; self.work.courier.go_on(l); }, Act::LetGo => if !self.lefts.is_empty() { let l = self.lefts.remove(0); self.work.courier.forget(l); },
            Act::Speak(l) => { words::choose(l); if self.placed { crate::place::said_anew(); } self.said = None; self.title = true; self.again(); }
            Act::Settings => { self.placed = crate::place::is_on(); self.bin_scroll = 0; self.page = Page::Settings; self.ask_on = false; }
            Act::Place => if crate::place::HERE || crate::place::is_on() { let on = !crate::place::is_on(); match crate::place::turn(on) {
                Ok(()) if on && !crate::place::works() => { let _ = crate::place::turn(false); problems::note(Problem::Update, problems::Detail::None); self.say(tr("Windows still sends folders to Explorer, so it was switched off again."), Tone::Bad); }
                Ok(()) => self.say(if on { tr("Folders now open in Kaidō.") } else { tr("Folders open in Explorer again.") }, Tone::Good),
                Err(crate::place::Not::Theirs(p)) => self.say(fill!("“{p}” already opens folders. Switch that off there first. Nothing was changed.", p = p), Tone::Bad), Err(crate::place::Not::Code(c)) => self.say(fill!("Windows didn't allow it (error {c}). Nothing was changed.", c = c), Tone::Bad) } self.placed = crate::place::is_on(); self.title = true; if !self.placed { crate::known::end(); } }
            Act::Early => { use crate::early::{self, Is}; let on = early::is() == Is::Off; match early::turn(on) {
                Ok(()) => match early::is() { Is::On => self.say(tr("Kaidō will be ready beside the clock after you sign in."), Tone::Good), Is::Held => self.say(tr("Windows itself has it switched off. Under Apps, Startup in Windows' settings you can allow it."), Tone::Bad), Is::Off => self.say(tr("Kaidō no longer starts with Windows."), Tone::Good) },
                Err(c) => self.say(fill!("Windows didn't allow it (error {c}). Nothing was changed.", c = c), Tone::Bad) } }
            Act::CopyLog => { self.copy = Some(problems::report()); self.a_path = false; }
            Act::CopyPath => { let v: Vec<String> = if self.page == Page::Find { self.picked().map(|p| p.0).into_iter().collect() } else if self.sel.is_empty() { vec![self.path.clone()] } else { self.chosen().iter().map(|r| join(&self.path, &r.name)).collect() }; if !v.is_empty() { self.copy = Some(v.join("\n")); self.a_path = true; } }
            Act::OpenWith => if let Some(p) = self.target() { self.work.open_with(p); }, Act::Terminal => { let p = self.chosen().first().filter(|r| r.dir() && !r.odd).map_or(self.path.clone(), |r| join(&self.path, &r.name)); self.work.terminal(p); }
            Act::ClearLog => { if problems::clear() { self.say(tr("The list is empty."), Tone::Plain); } else { self.say(tr("The list couldn't be emptied."), Tone::Bad); } }
            Act::SwitchLog => { let on = !problems::is_on(); if !problems::set_on(on) { self.say(tr("That couldn't be changed."), Tone::Bad); } }
            Act::View(v) => self.show_as(v), Act::Views => if self.menu.is_none() { let (x, y) = self.mouse; let v = self.view_menu(); self.menu = Some(Menu::new(x, y, v)); },
            Act::Look => if self.look.take().is_none() && self.page == Page::Folder && self.sel.len() == 1 { self.look = Some(Look { path: String::new(), key: None, seen: None, top: 0 }); },
            Act::Rename => self.name(), Act::Refresh => self.again(), Act::Way(w) => { let v: Vec<String> = self.target().map_or_else(|| if self.page == Page::Folder { self.chosen().iter().filter(|r| !r.odd).map(|r| join(&self.path, &r.name)).collect() } else { vec![] }, |p| vec![p]); if !v.is_empty() && !crate::kin::go(&w, &v) { self.say(tr("This program didn't start."), Tone::Bad); } }
            Act::Deed(d) => if let Some(p) = self.target() { match d { menu::Deed::Admin => self.work.as_admin(p), menu::Deed::Mount => self.work.mount(p), menu::Deed::Paper => self.work.paper(p), menu::Deed::Leads => match crate::setup::leads_to(std::path::Path::new(&p)).and_then(|q| Some((parent(&q)?, last(&q).to_string()))) { Some((q, n)) if q.len() > 1 => self.go_for(&q, n), _ => self.say(tr("This shortcut doesn't lead to a file."), Tone::Plain) } } }, Act::Blank(b) => if self.page == Page::Folder && !self.below() && !self.path.is_empty() { self.work.give(Do::Blank(self.path.clone(), b)); }, Act::Other(i) => self.other(i, m), Act::Whole => { let _ = self.work.others.send(crate::others::Ask::Whole(self.asked_others)); } Act::Fold(..) => {} Act::Address => self.to_address(), Act::Shortcut => self.shortcut(),
            Act::NewFolder => if self.below() { self.first(); } else if self.page == Page::Folder && !self.path.is_empty() { self.work.give(Do::Make(self.path.clone())); }, Act::Cut | Act::Copy => if self.page == Page::Folder { self.cut_now(a == Act::Copy); },
            Act::Paste => self.paste_files(),
            Act::Open if self.page == Page::Find => if let Some((p, dir, _)) = self.picked() { if dir { self.go(&p); } else { self.run(p); } }, Act::Open => if self.sel.len() == 1 { self.enter(self.at); }, Act::Explorer => if !crate::place::explorer(Some(&self.path)) { self.say(tr("Explorer didn't start."), Tone::Bad); },
            Act::Deep => if self.page == Page::Folder && !self.ask.trim().is_empty() && !self.path.is_empty() { self.ask_on = false; self.bare(); self.said = None; self.deep = Some(Deep::start(&self.path, &self.ask, self.wake.clone())); },
            Act::Props => self.properties(), Act::Direct => self.direct(), Act::Space(p) => self.space(p), Act::Grew(b) => self.grew(b), Act::Twins(p) => self.twins_in_folder(p), Act::Twin(i) => self.twin_turn(i), Act::TwinSmall(b) => if let Some((p, true)) = self.twins.as_ref().map(|t| (t.top.clone(), t.small != b)) { self.twins_look(p, b); }, Act::TwinsAll(b) => self.twins_all(b), Act::Into(d) => self.into(d), Act::Map => {}
            Act::Spot(i) => { let b = self.space.as_ref().and_then(|s| s.list.get(i).copied()); self.pick(b); }
            Act::Where if self.page == Page::Find => if let Some((p, ..)) = self.picked() { self.pointed(&[p]); },
            Act::Where if self.page == Page::Twins => if let Some(p) = self.twins.as_ref().and_then(|t| self.twin(t.at)).map(|o| o.path.clone()) { self.pointed(&[p]); },
            Act::Where if self.page == Page::Space => if let Some(b) = self.space.as_ref().and_then(|s| s.pick) { if let Some(p) = self.spot_path(b) { if matches!(b, Bit::Rest(_)) { self.go(&p); } else if let Some(q) = parent(&p) { self.page = Page::Folder; let n = last(&p).to_string(); if q == self.path { self.deep = None; self.ask.clear(); self.wanted = Some((n, false)); self.again(); } else { self.go_for(&q, n); } } } },
            Act::Where => if let (true, Some(r)) = (self.below(), self.shown.get(self.at).map(|i| &self.rows[*i as usize])) { let p = join(&self.path, &r.name); if let Some(q) = parent(&p) { let n = last(&p).to_string(); if q == self.path { self.ask.clear(); self.deep = None; self.bare(); self.wanted = Some((n, false)); self.again(); } else { self.go_for(&q, n); } } },
            Act::Bar | Act::Nothing | Act::Shut => {}
        }
    }
    /// A choice under Settings changed. What is on the screen follows at once.
    fn liked(&mut self, k: K) { match k { K::Glass => { crate::theme::tune(); self.dressed = true; } K::Size => self.dressed = true, K::Vivid => crate::theme::tinge(), K::Hidden | K::First => self.again(), K::View => self.dress_folder(), K::Often => self.often_now(), _ => {} } }
    /// The entries the bin's page shows, by their place among all: what is there, or what is over.
    pub fn binned(&self) -> Vec<usize> { (0..self.batches.len()).filter(|i| matches!(self.batches[*i].state, State::Here | State::Going) != self.past).collect() }
    pub fn copied(&mut self, ok: bool) { if std::mem::take(&mut self.a_text) { if !ok { problems::note(Problem::Clipboard, problems::Detail::None); self.say(tr("It couldn't be copied. Try again."), Tone::Bad); } return; } if self.a_path && ok { return self.say(tr("The path is copied."), Tone::Good); } if self.a_path { problems::note(Problem::Clipboard, problems::Detail::None); return self.say(tr("The path couldn't be copied. Try again."), Tone::Bad); } if ok { self.say(tr("The report is copied."), Tone::Good); } else { problems::note(Problem::Clipboard, problems::Detail::None); self.say(tr("The report couldn't be copied. Try again."), Tone::Bad); } }
    fn choose(&mut self, i: usize, m: Mods) {
        let Some(r) = self.shown.get(i).copied() else { return };
        if m.shift { if !m.ctrl { self.sel.clear(); } let (a, b) = (self.anchor.min(i), self.anchor.max(i)); self.sel.extend(&self.shown[a..=b.min(self.shown.len() - 1)]); }
        else if m.ctrl { if !self.sel.remove(&r) { self.sel.insert(r); } self.anchor = i; }
        else { self.sel.clear(); self.sel.insert(r); self.anchor = i; }
        self.at = i;
    }
    pub fn enter(&mut self, i: usize) { let Some(r) = self.shown.get(i).map(|i| &self.rows[*i as usize]) else { return }; let p = join(&self.path, &r.name); if r.odd { return self.say(tr("Its name isn't proper text. This trial version can't open it."), Tone::Bad); } if r.dir() { self.go(&p); } else { self.run(p); } }
    // ---- dragging ----

    /// The mouse was let go.
    pub fn release(&mut self) { if std::mem::take(&mut self.writing) { return; } self.tap_ends(); if std::mem::take(&mut self.tinging) { like::save(); return; } if std::mem::take(&mut self.pair.pulled) | self.pulls.take().is_some() { self.wide_kept(); } if self.lift_ends() || self.head_ends() || self.tab_ends() { return; } let tap = self.tap.take().filter(|i| self.lasso.is_none() && self.under(self.mouse.0, self.mouse.1) == Some(Act::Row(*i))); self.lasso = None; self.drag = None; self.grip = None; if let Some(i) = tap { self.late = None; return self.enter(i); } if let Some(i) = self.late.take() { self.act(Act::Row(i), Mods::default()); } }
    /// The dragging is over, wherever it ended.
    pub fn pulled(&mut self) { self.over_at = None; self.unspring(); self.own = false; self.aimed = None; self.held = None; if self.page == Page::Folder { self.again(); } }
    /// Something is held over this place. 1: it would be copied, 2: moved, 0: it can't go there.
    pub fn over(&mut self, x: i32, y: i32, v: &[String], keys: u32, may: u32) -> u32 {
        // Over the other half everything is about that one, for this moment.
        self.over_at = Some((x, y)); if !self.is_there(x, y) { let e = self.over_here(x, y, v, keys, may); /* At home that is no news. */ if e == 0 { self.aimed = None; } return e; } let e = self.over_there(|a| a.over_here(x, y, v, keys, may)).unwrap_or(0); if let Some(a) = &mut self.aimed { a.on = Some(Act::Far(Box::new(a.on.take().unwrap_or(Act::Nothing)))); } e
    }
    fn over_here(&mut self, x: i32, y: i32, v: &[String], keys: u32, may: u32) -> u32 {
        self.mouse = (x, y);
        if let (Some(a), Some(z)) = (v.first(), v.last()) { let key = (v.len(), a.clone(), z.clone()); if self.held.as_ref().is_none_or(|h| h.key != key) { let one = parent(a).map(|p| lowly(&p)); let from = one.filter(|o| v.iter().all(|p| parent(p).is_some_and(|q| lowly(&q) == *o)));
            self.held = Some(Pull { dirs: None, low: v.iter().map(|p| lowly(p)).collect(), from, drive: a.get(..2).map(|c| c.to_lowercase()), what: named(last(a), v.len()), key }); } }
        let on = self.under(x, y); self.spring(on.as_ref()); if matches!(on, Some(Act::Group(side::Group::Places | side::Group::Often))) && self.held.as_ref().is_some_and(|h| h.dirs.is_none()) { let d = v.len() <= 8 && v.iter().all(|p| if self.own { self.rows.iter().any(|r| r.dir() && join(&self.path, &r.name) == *p) } else { !p.starts_with(r"\\") && std::path::Path::new(p).is_dir() }); if let Some(h) = &mut self.held { h.dirs = Some(d); } } self.aimed = self.aim_at(x, y, keys, may); self.aimed.as_ref().map_or(0, |a| a.effect)
    }
    fn aim_at(&self, x: i32, y: i32, keys: u32, may: u32) -> Option<Aim> {
        let v = self.held.as_ref()?; if self.question.is_some() || self.naming.is_some() || self.props.is_some() || self.look.is_some() { return None; } let hit = self.under(x, y); let what = &v.what; let ctrl = keys & 8 != 0; let shift = keys & 4 != 0;
        if self.own && hit == Some(Act::Bin) { return Some(Aim { to: String::new(), words: fill!("Delete {what}", what = what), on: hit, effect: 2 }); }
        if hit == Some(Act::Group(side::Group::Places)) && v.dirs == Some(true) { return Some(Aim { to: String::new(), words: fill!("Keep {what} on the left side", what = what), on: hit, effect: if may & 4 != 0 { 4 } else if may & 1 != 0 { 1 } else { 2 } }); }
        if hit == Some(Act::Group(side::Group::Often)) && v.dirs == Some(true) { return Some(Aim { to: String::new(), words: fill!("Pin {what} under “Used often”", what = what), on: hit, effect: if may & 4 != 0 { 4 } else if may & 1 != 0 { 1 } else { 2 } }); }
        let (to, on) = match hit { Some(Act::Row(i)) if self.page == Page::Folder => { let r = &self.rows[*self.shown.get(i)? as usize]; if r.dir() && !r.odd { (join(&self.path, &r.name), Some(Act::Row(i))) } else { (self.path.clone(), None) } } Some(Act::Go(p)) => (p.clone(), Some(Act::Go(p))), Some(Act::Tab(i) | Act::NoTab(i)) => (self.tab_path(i).to_string(), Some(Act::Tab(i))), /* Of two sides the whole one is its folder, the room beside its tabs as well. */ _ if self.page == Page::Folder && (self.list_at.has(x, y) || self.both() && self.pair.frame.has(x, y)) => (self.path.clone(), None), _ => return None };
        if to.is_empty() || on.is_none() && self.below() { return None; } let t = lowly(&to);
        // Never into itself: the place and every folder above it.
        let mut up = Some(to.clone()); while let Some(p) = up { if v.low.contains(&lowly(&p)) { return self.no(tr("A folder can't go into itself.").into()); } up = parent(&p); }
        let copy = if ctrl { true } else if shift { false } else { v.drive != to.get(..2).map(|c| c.to_lowercase()) }; let copy = if copy { may & 1 != 0 } else { may & 2 == 0 }; if may & 3 == 0 { return None; }
        if !copy && v.from.as_ref() == Some(&t) { return self.no(fill!("{what} is in “{to}” already", what = what, to = last(&to))); } Some(Aim { words: if copy { fill!("Copy {what} to “{to}”", what = what, to = last(&to)) } else { fill!("Move {what} to “{to}”", what = what, to = last(&to)) }, to, on, effect: if copy { 1 } else { 2 } })
    }
    /// Why it can't go there, said while it is held.
    fn no(&self, words: String) -> Option<Aim> { self.both().then(|| Aim { to: String::new(), words, on: None, effect: 0 }) }
    pub fn dropped(&mut self, v: &[String], effect: u32) {
        let Some(a) = self.aimed.take().filter(|_| effect != 0) else { return }; if a.on == Some(Act::Group(side::Group::Places)) { for p in v { self.keep_place(p); } return; } if a.on == Some(Act::Group(side::Group::Often)) { for p in v { if !self.pinned(p) { self.pin(p, false); } } return; } if a.to.is_empty() {
            // What was dragged, and not what happens to be chosen by now.
            let low: HashSet<String> = v.iter().map(|p| lowly(p)).collect(); let pick: HashSet<u32> = (0..self.rows.len() as u32).filter(|i| low.contains(&lowly(&join(&self.path, &self.rows[*i as usize].name)))).collect();
            if self.page != Page::Folder || pick.len() != low.len() { return self.say(tr("What is shown here has changed in the meantime. Nothing was deleted."), Tone::Plain); } self.sel = pick; return self.delete(false);
        }
        self.bring(Held { groups: courier::groups(v.iter().cloned()), copy: a.effect == 1, theirs: true }, a.to);
    }
    fn under(&self, x: i32, y: i32) -> Option<Act> { self.hits.iter().rev().find(|h| h.0.has(x, y)).map(|h| h.1.clone()) }
    pub fn press(&mut self, x: i32, y: i32, m: Mods, twice: bool) { self.pressed = Instant::now(); self.hand = self.pressed; if let Some(Act::Win(n)) = self.under(x, y) { self.win = Some(n); return; } self.daily(); if self.palette.is_some() { self.mouse = (x, y); match self.under(x, y) { Some(Act::Nothing) => {} Some(Act::Pick(i)) => self.palette_does(i, m), _ => self.palette = None } return; } self.tap_from(x, y, !twice && !m.ctrl && !m.shift); self.touch(x, y); if self.write_from(x, y, m.shift, twice) { return; } self.ring = None; self.menu_at = None; self.tap = None; let once = like::get(K::Open) == 1 && self.page == Page::Folder; let twice = twice && !once;
        if once && !m.ctrl && !m.shift && self.question.is_none() && self.props.is_none() && self.look.is_none() && self.menu.is_none() && self.naming.is_none() { if let Some(Act::Row(i)) = self.under(x, y) { if self.solid(i, x, y) { self.tap = Some(i); } } }
        self.mouse = (x, y); if self.look.is_some() && self.question.is_none() { if self.under(x, y) != Some(Act::Nothing) { self.look = None; } return; } if self.props.is_some() { match self.under(x, y) { Some(Act::Nothing) => {} Some(a @ Act::Space(_)) => { self.close_props(); self.act(a, m); } _ => { self.close_props(); } } return; }
        if self.lift_from(x, y) { return; }
        match self.under(x, y) {
            Some(Act::Spot(i)) if twice => if let Some(Bit::Dir(d)) = self.space.as_ref().and_then(|s| s.list.get(i).copied()) { self.into(d); },
            Some(Act::Map) => { let b = self.on_map(x, y).map(|i| self.space.as_ref().unwrap().map[i].bit); if twice { if let Some(d) = b.and_then(|b| self.step_to(b)) { self.into(d); } } else { self.menu = None; self.pick(b); } }
            Some(Act::Vivid) => if twice { like::set(K::Vivid, like::wish(K::Vivid).first); self.liked(K::Vivid); } else { self.tinging = true; self.vivid_to(x); }, Some(Act::Bar) => { self.drag = Some(y); self.pull(x, y); } Some(Act::Split) => if twice { self.pair.share = 0.5; self.wide_kept(); } else { self.pair.pulled = true; }, Some(Act::Head(b)) => self.head_from(b, x), Some(Act::Rim(b)) => self.rim_from(b, x, twice), Some(Act::Edge(n)) => { self.menu = None; if twice { self.edge_back(n); } else { self.pulls = Some(n); } }
            Some(Act::Row(_)) if twice && self.page == Page::Find => self.act(Act::Open, m), Some(Act::Row(i)) if twice && !m.ctrl && !m.shift && self.renames(i, x, y) => { self.act(Act::Row(i), m); self.name(); } Some(Act::Row(i)) if twice && !m.ctrl && !m.shift => self.enter(i),
            Some(Act::Row(i)) if self.page == Page::Folder && !self.solid(i, x, y) && (m.ctrl || !self.shown.get(i).is_some_and(|r| self.sel.contains(r))) => { let b = self.sel.clone(); self.act(Act::Row(i), m); self.lasso_from(x, y, m, b); if !m.ctrl && !m.shift { self.lasso_at(i); } }
            Some(Act::Row(i)) if self.page == Page::Folder && !self.below() => { self.grip = Some((x, y)); self.shade_soon(); if self.sel.len() > 1 && !m.ctrl && !m.shift && self.shown.get(i).is_some_and(|r| self.sel.contains(r)) { self.late = Some(i); self.menu = None; self.named(false); self.ask_on = false; } else { self.act(Act::Row(i), m); } }
            Some(Act::Tab(i)) => { self.act(Act::Tab(i), m); self.tab_from(i, x, y); }
            Some(a) => self.act(a, m),
            None => { self.menu = None; self.named(false); self.ask_on = false; if self.question.is_none() && self.page == Page::Folder { let b = std::mem::take(&mut self.sel); if self.cells.r.has(x, y) { if m.ctrl || m.shift { self.sel = b.clone(); } self.lasso_from(x, y, m, b); } } }
        }
    }
    fn pull(&mut self, x: i32, y: i32) { let (n, most, g) = self.room; if most <= 0 || g.h <= 0 { return; } let (at, long) = if g.w > g.h { (x - g.x, g.w) } else { (y - g.y, g.h) }; let all = most + n; let thumb = (long * n / all).max(self.cv.px(28.0)); let s = (((at - thumb / 2) as f64 / (long - thumb).max(1) as f64).clamp(0.0, 1.0) * most as f64).round() as i32; *self.scrolled() = s; }
    fn scrolled(&mut self) -> &mut i32 { if self.page == Page::Folder { &mut self.scroll } else { &mut self.bin_scroll } }
    /// True if something looks different now.
    pub fn moved(&mut self, x: i32, y: i32) -> bool { if self.writing { if (x, y) != (-1, -1) { self.write_to(x); } return true; } if let Some(l) = self.lift_moves(x, y) { return l; } self.mouse = (x, y); if self.tinging { self.vivid_to(x); return true; } if self.pair.pulled { self.pull_line(x); return true; } if let Some(n) = self.pulls { self.pull_edge(n, x); return true; } if self.head_moves(x) || self.tab_moves(x, y) { return true; } if self.box_leaves(x, y) { return true; } if self.lasso.is_some() && (x, y) != (-1, -1) { return self.lasso_to(); }
        if let Some((a, b)) = self.grip { if (x - a).abs().max((y - b).abs()) > self.cv.px(5.0) { self.grip = None; self.late = None; self.tap = None; self.no_tap(); let v = self.chosen(); if !v.is_empty() && !v.iter().any(|r| r.odd) && self.naming.is_none() { self.pull_out = Some((v.iter().map(|r| join(&self.path, &r.name)).collect(), v.iter().any(|r| r.link))); self.own = true; } return true; } }
        if self.drag.is_some() { self.pull(x, y); return true; } let h = self.under(x, y); let mut new = h != self.hot; let o = if h == Some(Act::Map) { self.on_map(x, y) } else { None }; if let Some(s) = &mut self.space { if s.over != o { s.over = o; new = true; } } self.hot = h; new }
    pub fn wheel(&mut self, rows: i32) { self.no_tap(); if self.palette_wheel(rows) { return; } if self.is_there(self.mouse.0, self.mouse.1) { self.over_there(|a| a.wheel_here(rows)); } else { self.wheel_here(rows); } }
    fn wheel_here(&mut self, rows: i32) { if self.panel_wheel(rows) || self.side_wheel(rows) || self.menu_rolls(rows) { return; } if let Some(l) = &mut self.look { l.top = (l.top - rows).max(0); return; } let most = self.room.1.max(0); let rows = if self.page == Page::Folder && self.view.tall() { rows.signum() } else { rows }; let s = self.scrolled(); *s = (*s - rows).clamp(0, most); }
    pub fn letter(&mut self, u: u16) {
        self.no_tap();
        // A sign beyond the first 65,536 comes in two halves.
        if (0xd800..0xdc00).contains(&u) { self.high = Some(u); return; }
        let c = match self.high.take() { Some(h) if (0xdc00..0xe000).contains(&u) => char::decode_utf16([h, u]).next().and_then(|c| c.ok()), _ => char::from_u32(u as u32) };
        let Some(c) = c.filter(|c| !c.is_control()) else { return }; if self.palette.is_some() { return self.palette_letter(c); } if c == ' ' && self.question.is_none() && self.menu.is_none() && self.naming.is_none() && self.address.is_none() && !self.ask_on && self.ring_press() { return; } self.ring = None; if self.menu_letter(c) { return; }
        if self.page == Page::Names && self.question.is_none() { return self.many_letter(c); } if self.page == Page::Twins && self.question.is_none() { if c == ' ' { self.twins_key(Key::Letter(' '), Mods::default()); } return; }
        if self.naming.is_some() || self.address.is_some() { return self.spell(c); }
        if self.page == Page::Find && self.question.is_none() { if let Some(f) = &mut self.hunt { if f.ask.words.len() < 400 && !(c == ' ' && f.ask.words.is_empty()) { f.ask.words.push(c); self.ask_on = true; self.hunt_again(); } } return; }
        if c == ' ' && self.question.is_none() && self.props.is_none() && self.page == Page::Folder && (self.look.is_some() || !self.ask_on && self.sel.len() == 1) { return self.act(Act::Look, Mods::default()); }
        self.look = None;
        if self.question.is_some() || self.page != Page::Folder || (c == ' ' && self.ask.is_empty()) || self.ask.len() > 400 { return; }
        self.ask_on = true; self.ask.push(c); self.asked();
    }
    pub fn paste(&mut self, s: &str) { if self.palette.is_some() { return self.palette_paste(s); } if self.page == Page::Names { return self.many_paste(s); } if self.address.is_some() { for c in s.trim().lines().next().unwrap_or("").trim_matches('"').chars().filter(|c| !c.is_control()).take(4000) { self.spell(c); } } else if self.naming.is_some() { for c in s.trim().chars().filter(|c| !c.is_control()).take(255) { self.spell(c); } } else if self.page == Page::Find { if let Some(f) = &mut self.hunt { f.ask.words.extend(s.trim().chars().filter(|c| !c.is_control()).take(400)); self.hunt_again(); } } else if self.page == Page::Folder && self.question.is_none() { self.ask_on = true; self.ask.extend(s.trim().trim_matches('"').chars().filter(|c| !c.is_control()).take(400)); self.asked(); } }
    /// A path typed into the field is a place to go to.
    fn place_typed(&self) -> Option<String> { let a = self.ask.trim().replace('/', "\\"); let b = a.as_bytes(); if b.len() < 2 || !b[0].is_ascii_alphabetic() || b[1] != b':' { return None; } Some(if a.len() == 2 { format!("{a}\\") } else { a }) }
    pub fn key(&mut self, k: Key, m: Mods) {
        self.daily(); self.hand = Instant::now(); self.no_tap();
        if self.lift.is_some() { if k == Key::Escape { self.lift = None; } return; } if m.ctrl && matches!(k, Key::Up | Key::Down) && self.question.is_none() && self.menu.is_none() && self.nudge(k == Key::Up) { return; }
        if let Some(q) = &mut self.question { match k { Key::Escape => self.cancel(), /* It came by itself, maybe in the middle of a word. */ Key::Enter if self.asked_at.is_some_and(|t| t.elapsed().as_millis() < 500) => {} Key::Enter => { let y = q.yes; self.answer(y); } Key::Tab | Key::Left | Key::Right => q.yes = !q.yes, _ => {} } return; }
        if self.palette.is_some() { return self.palette_key(k, m); } if k == Key::Letter('P') && m.ctrl { return self.palette(); }
        if self.in_menu(k) { return; } if self.menu.take().is_some() && k == Key::Escape { return; }
        if self.page == Page::Names && !m.alt && !(m.ctrl && matches!(k, Key::Letter('F' | 'T' | 'W') | Key::Tab)) { return self.many_key(k, m); }
        if self.props.is_none() && self.look.is_none() && self.naming.is_none() && self.address.is_none() { match k { Key::Tab if !m.ctrl => return self.round(m.shift), Key::Enter if !m.ctrl && !m.alt && self.ring_press() => return, /* On the other pages Esc goes back at once. */ Key::Escape if self.ring.take().is_some() && self.page == Page::Folder => return, _ => self.ring = None } }
        // The arrows go on to the next one while the look stays open, and so does Delete.
        let k = if self.look.is_none() { k } else { match k { Key::Escape => { self.look = None; return; } Key::Left if !self.view.many() => Key::Up, Key::Right if !self.view.many() => Key::Down, Key::PageDown | Key::PageUp if self.look.as_ref().is_some_and(|l| matches!(l.seen, Some(crate::look::Seen::Text(..)))) => { self.wheel(if k == Key::PageUp { 20 } else { -20 }); return; } Key::Up | Key::Down | Key::Left | Key::Right | Key::Home | Key::End | Key::Delete => k, _ => { self.look = None; k } } };
        if self.close_props() && matches!(k, Key::Escape | Key::Enter) { return; }
        if k == Key::Escape && self.choosing.is_some() && !self.ask_on && self.naming.is_none() && self.address.is_none() && self.ask.is_empty() { return self.act(Act::NoGive, m); }
        if k == Key::Enter && m.alt { self.named(false); return self.act(Act::Props, m); }
        if self.page == Page::Twins && !m.alt && (!m.ctrl || k == Key::Enter) { return self.twins_key(k, m); }
        if self.page == Page::Space {
            let Some((n, now, at)) = self.space.as_ref().map(|s| (s.list.len(), s.pick.and_then(|p| s.list.iter().position(|b| *b == p)), s.at)) else { return }; let to = match k { Key::Down => now.map_or(0, |i| i + 1), Key::Up => now.map_or(0, |i| i.saturating_sub(1)), Key::Home => 0, Key::End => n.saturating_sub(1), Key::PageDown => now.unwrap_or(0) + 10, Key::PageUp => now.unwrap_or(0).saturating_sub(10),
                Key::Enter | Key::Right => { if let Some(Bit::Dir(i)) = self.space.as_ref().and_then(|s| s.pick) { self.into(i); } return; } Key::Back | Key::Left => return self.act(Act::Up, m), Key::Escape => { if at == 0 { self.page = Page::Folder; } else { self.act(Act::Up, m); } return; }
                Key::F5 => { if let Some(s) = self.space.take() { self.space(s.top); } return; } Key::Delete => return self.first(), _ => return };
            if n > 0 { let to = to.min(n - 1); self.act(Act::Spot(to), Mods::default()); let (r, _, _) = self.room; let e = to as i32; if e < self.bin_scroll { self.bin_scroll = e; } else if e >= self.bin_scroll + r { self.bin_scroll = e - r + 1; } } return;
        }
        let path = self.address.is_some(); if path && self.hints_key(k) { return; } if let Some(n) = if path { &mut self.address } else { &mut self.naming } {
            match k { Key::Escape if path => self.address = None, Key::Enter if path => self.to_there(), Key::Escape => self.naming = None, Key::Enter => self.named(true), k => { let whole = path && (!n.some() || n.span() == (0, n.text.len())); let s = write::edit(n, k, m); self.take_text(s, whole); } }
            return;
        }
        match k {
            Key::Letter('D') if m.ctrl && self.page == Page::Folder && !self.path.is_empty() => { let p = self.path.clone(); return match self.one_of(&p) { Some(o) => self.stand(o), None => self.keep_place(&p) }; }
            Key::Letter('L') if m.ctrl && self.page == Page::Folder => return self.to_address(), Key::Letter('D') if m.alt && self.page == Page::Folder => return self.to_address(),
            Key::F2 => return self.act(Act::Rename, m), Key::Letter('N') if m.ctrl && m.shift => return self.act(Act::NewFolder, m), Key::Letter('X') if m.ctrl => return self.act(Act::Cut, m), Key::Letter('C') if m.ctrl && m.shift && matches!(self.page, Page::Folder | Page::Find) => return self.act(Act::CopyPath, m), Key::Letter('C') if m.ctrl && !m.shift && self.page == Page::Folder => return self.act(Act::Copy, m),
            Key::Letter('T') if m.ctrl && m.shift => return self.tab_back(), Key::Letter('T') if m.ctrl => { let p = self.tab_path(self.tab).to_string(); return self.new_tab(&p, true); } Key::Letter('W') if m.ctrl => return self.close_tab(self.tab),
            Key::Tab if m.ctrl => { let n = self.tabs.len(); return self.to_tab((self.tab + if m.shift { n - 1 } else { 1 }) % n); }
            Key::Letter('P') if m.alt => { like::set(K::Panel, 1 - like::get(K::Panel).min(1)); return self.liked(K::Panel); }
            Key::F6 => return self.turn(), Key::F9 => return self.act(Act::Sides, m),
            Key::Letter('Z') if m.ctrl => return self.act(Act::Undo, m), Key::Letter('F') if m.ctrl && m.shift => return self.act(Act::Find(None), m), Key::Letter('F') if m.ctrl => { if self.page != Page::Find { self.page = Page::Folder; } return self.ask_on = true; }
            Key::Letter(c @ '1'..='8') if m.ctrl && m.shift => return self.act(Act::View(View::ALL[c as usize - '1' as usize]), m), Key::Letter(c @ ('1' | '2')) if m.ctrl => return self.act(Act::View(if c == '2' { View::Large } else { View::Details }), m), Key::Letter('1'..='8') => return,
            Key::Left if m.alt => return self.act(Act::Before, m), Key::Right if m.alt => return self.act(Act::After, m), Key::Up if m.alt => return self.act(Act::Up, m),
            Key::F5 if self.page == Page::Find => return self.hunt_key(k, m), Key::F5 if self.below() => return self.act(Act::Deep, m), Key::Enter if m.ctrl && self.page == Page::Folder => return self.act(Act::Deep, m),
            Key::F5 => { self.counts.again(); self.pics.retry(); self.logos.again(); self.again(); self.work.give(Do::Tell); return; } _ => {}
        }
        if self.page == Page::Find { return self.hunt_key(k, m); }
        if self.page != Page::Folder {
            let v = self.binned(); let e = v.iter().position(|i| *i == self.entry).unwrap_or(0); let to = |i: usize| v.get(i.min(v.len().saturating_sub(1))).copied().unwrap_or(0); match k { Key::Escape | Key::Back => self.page = Page::Folder, Key::Left | Key::Right if self.page == Page::Bin => self.act(Act::Past(k == Key::Right), m), Key::Up | Key::Down | Key::PageUp | Key::PageDown if self.page == Page::Settings => self.wheel(match k { Key::Up => 1, Key::Down => -1, Key::PageUp => 9, _ => -9 }), _ if self.page == Page::Settings => {} _ if self.page == Page::Problems => match k { Key::Up => self.wheel(1), Key::Down => self.wheel(-1), Key::PageUp => self.wheel(8), Key::PageDown => self.wheel(-8), _ => {} }, Key::Up => self.entry = to(e.saturating_sub(1)), Key::Down => self.entry = to(e + 1), Key::Home => self.entry = to(0), Key::End => self.entry = to(usize::MAX), Key::Delete => self.delete(m.shift), Key::Enter => self.act(Act::PutBack, m), _ => {} }
            if self.page == Page::Bin { let (r, _, _) = self.room; let e = self.binned().iter().position(|i| *i == self.entry).unwrap_or(0) as i32; if e < self.bin_scroll { self.bin_scroll = e; } else if e >= self.bin_scroll + r { self.bin_scroll = e - r + 1; } }
            return;
        }
        let n = self.shown.len(); let c = self.cols.max(1);
        let step = |s: &mut App, to: usize| if n > 0 { let to = to.min(n - 1); if m.ctrl && !m.shift { s.at = to; } else { s.choose(to, Mods { ctrl: false, ..m }); } s.show(); };
        // Where the next one is below, the arrows change places.
        let k = if self.view.down() { match k { Key::Down => Key::Right, Key::Right => Key::Down, Key::Up => Key::Left, Key::Left => Key::Up, k => k } } else { k };
        match k {
            Key::Letter('A') if m.ctrl => { self.sel = self.shown.iter().copied().collect(); }
            Key::Down => { let t = if self.sel.is_empty() && self.at == 0 { 0 } else if self.at + c < n { self.at + c } else if self.at / c < n.saturating_sub(1) / c { n - 1 } else { self.at }; step(self, t); } Key::Up => { let t = if self.at >= c { self.at - c } else { self.at }; step(self, t); }
            Key::Right if self.view.many() => { let t = self.at + 1; step(self, t); } Key::Left if self.view.many() => { let t = self.at.saturating_sub(1); step(self, t); }
            Key::PageDown => { let t = self.at + (self.room.0.max(2) as usize - 1) * c; step(self, t); } Key::PageUp => { let t = self.at.saturating_sub((self.room.0.max(2) as usize - 1) * c); step(self, t); }
            Key::Home => step(self, 0), Key::End => step(self, n.saturating_sub(1)),
            Key::Enter => if let Some(p) = self.place_typed().filter(|_| self.ask_on) { self.ask_on = false; self.go(&p); } else if self.ask_on && self.sel.is_empty() { self.ask_on = false; step(self, 0); } else if self.sel.len() == 1 { self.enter(self.at); },
            Key::Back => if self.ask_on && !self.ask.is_empty() { if m.ctrl { self.ask.clear(); } else { self.ask.pop(); } self.asked(); } else { self.ask_on = false; self.act(Act::Up, m); },
            Key::Escape => if !self.ask.is_empty() { self.ask_on = false; self.ask.clear(); self.asked(); } else if self.ask_on { self.ask_on = false; } else if self.sel.is_empty() && self.cut.is_some() { self.cut = None; self.unclip = true; self.cut_names.clear(); self.said = None; } else { self.sel.clear(); },
            Key::Delete => self.delete(m.shift), _ => {}
        }
    }
    /// Whether the picture changes by itself just now: something is being counted or freed, or a message is about to go.
    pub fn alive(&mut self) -> bool {
        if self.others_late() || self.tap_counts() { return true; }
        if self.choosing.is_some_and(|c| unsafe { windows_sys::Win32::UI::WindowsAndMessaging::IsWindow(c.0 as _) } == 0) { self.choosing = None; return true; }
        if self.question.is_none() && self.naming.is_none() { if let Some(p) = self.later.take() { self.sent(&p); return true; } }
        if self.question.is_none() && self.naming.is_none() { if let Some(q) = self.clash.pop_front() { self.menu = None; self.props = None; self.question = Some(q); self.asked_at = Some(Instant::now()); return true; } }
        if !self.work.courier.busy() && !self.leaving.iter().any(|l| l.burn) && matches!(&self.question, Some(Question { about: About::Close, .. })) { self.question = None; self.closing = true; return true; }
        if self.props.as_ref().is_some_and(|p| p.live.as_ref().is_some_and(|l| !l.done.load(Acquire))) || self.page == Page::Space && self.space.as_ref().is_some_and(|s| s.tree.is_none()) { self.counted(); return true; } if self.twins_busy() { self.twinned(); return true; }
        // Two minutes after the last look the lists leave the memory. They are kept on the drive.
        if self.page == Page::Find { if let Some(f) = &mut self.hunt { f.left = None; if f.hunt.busy() { return true; } } if self.hunted() { return true; } } else if let Some(f) = &mut self.hunt { f.hunt.seen(false); if f.left.get_or_insert(Instant::now()).elapsed().as_secs() > 120 { self.hunt = None; } }
        if self.gather() || self.deep.as_ref().is_some_and(|d| !d.done()) || self.over_there(|a| a.gather() || a.deep.as_ref().is_some_and(|d| !d.done()) || a.waits.is_some()) == Some(true) { return true; }
        if self.work.busy() { self.since.get_or_insert(Instant::now()); return true; } else if self.since.take().is_some() { return true; }
        if self.said.as_ref().is_some_and(|s| s.2.elapsed().as_secs() >= if s.1 == Tone::Bad { 20 } else { 10 }) { self.said = None; return true; }
        self.work.courier.busy() || self.work.freeing.lock().unwrap().is_some() || self.work.burning.lock().unwrap().is_some() || self.waits.is_some() || /* It only has to appear: afterwards it stands still. */ self.said.as_ref().is_some_and(|s| s.2.elapsed().as_millis() < 600) || matches!(&self.question, Some(Question { about: About::Delete { done, .. }, .. }) if !done.load(Acquire))
    }
}
/// What somebody typed or pasted, as a whole path: with "/", with %names% of Windows, or only the way from here.
pub fn whole(t: &str, here: &str) -> String {
    let mut o = String::new(); let mut rest = t.strip_prefix("file:///").unwrap_or(t);
    while let Some((a, b)) = rest.split_once('%') { o += a; match b.split_once('%').and_then(|(n, c)| std::env::var(n).ok().map(|v| (v, c))) { Some((v, c)) => { o += &v; rest = c; } None => { o.push('%'); rest = b; } } } o += rest;
    let p = o.replace('/', "\\"); let b = p.as_bytes(); let p = if b.len() == 2 && b[1] == b':' { format!("{p}\\") } else if p.starts_with(r"\\") || b.get(1) == Some(&b':') { p } else if let Some(q) = p.strip_prefix('\\') { format!("{}{q}", here.get(..3).unwrap_or("")) } else { join(here, &p) };
    std::path::absolute(&p).map_or(p, |q| q.to_string_lossy().into())
}

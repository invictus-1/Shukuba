//! How somebody likes it: everything under Settings that is a choice between a few ways. Each has a number, kept in `settings.txt` by its name.
//! Read from any thread, without waiting. What an old or a newer Kaidō wrote there and nobody knows here is left out, never guessed.
use crate::{bin, words::key};
use std::{collections::BTreeSet, sync::{atomic::{AtomicU8, Ordering::Relaxed}, Mutex}};

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum K { Glass, Tabs, Rows, Size, Motion, View, Hidden, Ends, First, Open, Dates, Start, From, Others, Zakki, Shoko, Saihai, Ask, Often, Drives, Logos, Panel, Counts, Daily, Openers, Vivid, Name, Feet, Hover }
/// The pages under Settings.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Part { Look, Side, Folders, Menu, Bin, Windows, Language, Updates }
impl Part {
    pub const ALL: [Part; 8] = [Part::Look, Part::Side, Part::Folders, Part::Menu, Part::Bin, Part::Windows, Part::Language, Part::Updates];
    pub fn words(self) -> &'static str { match self { Part::Look => key("Look||settings: how Kaidō looks"), Part::Side => key("Left side||settings"), Part::Folders => key("Folders||settings"), Part::Menu => key("Right-click menu"), Part::Bin => key("Deleting"), Part::Windows => key("With Windows||settings: how Kaidō works together with Windows"), Part::Language => key("Language"), Part::Updates => key("Updates") } }
}
pub struct Wish { pub k: K, name: &'static str, pub part: Part, pub title: &'static str, pub help: &'static str, pub ways: &'static [&'static str], pub first: u8 }

const SHOW: &str = key("Show"); const HIDE: &str = key("Hide||settings: don't show it");
pub static ALL: [Wish; 29] = [
    /* A slider: its steps have no names. */ Wish { k: K::Vivid, name: "vivid", part: Part::Look, title: key("Colour of the icons"), help: key("How colourful folders and the icons of files and programs are. Your photos and videos stay as they are."), ways: &[""; 19], first: 8 },
    Wish { k: K::Glass, name: "glass", part: Part::Look, title: key("Transparency"), help: key("What lies behind Kaidō shines through, softly blurred. Words stay readable in every theme."), ways: &[key("Off||settings"), key("Soft||settings: a little transparent"), key("Clear||settings: more transparent")], first: 1 },
    Wish { k: K::Tabs, name: "tabs", part: Part::Look, title: key("Tabs"), help: key("At the very top, or above the list, where they only show when several folders are open."), ways: &[key("At the top||settings: the tabs"), key("Above the list||settings: the tabs")], first: 0 },
    Wish { k: K::Panel, name: "panel", part: Part::Look, title: key("Preview beside the list"), help: key("What is in the chosen file, without opening it. Alt + P shows and hides it."), ways: &[HIDE, SHOW], first: 0 },
    Wish { k: K::Rows, name: "rows", part: Part::Look, title: key("Height of the rows"), help: key("How many files fit on the screen."), ways: &[key("Tight||settings: the rows"), key("Normal||settings: the rows"), key("Roomy||settings: the rows")], first: 1 },
    Wish { k: K::Logos, name: "logos", part: Part::Look, title: key("Icons of files"), help: key("Of the program that opens them. Or Kaidō's own, in the colours of the theme."), ways: &[key("The program's||settings: icons of files"), key("Kaidō's own||settings: icons of files")], first: 0 },
    Wish { k: K::Size, name: "size", part: Part::Look, title: key("Size of everything"), help: key("Words, pictures and buttons together."), ways: &["90 %", "100 %", "115 %", "130 %", "150 %"], first: 1 },
    Wish { k: K::Motion, name: "motion", part: Part::Look, title: key("Movement"), help: key("The small animation when Kaidō opens."), ways: &[key("Like Windows"), key("Off||settings")], first: 0 },
    Wish { k: K::Often, name: "often many", part: Part::Side, title: key("Used often"), help: key("How many stand there. What you pin comes first and always stays, the rest fills up with what you open again and again. Known only to this PC. Off, nothing is counted."), ways: &["4", "5", "6", "7", "8", "9", "10", key("Off||settings")], first: 0 },
    Wish { k: K::Drives, name: "drives", part: Part::Side, title: key("Drives"), help: key("A click on the heading folds them away or opens them."), ways: &[SHOW, HIDE], first: 0 },
    Wish { k: K::Feet, name: "feet", part: Part::Side, title: key("Buttons, folded away"), help: key("The small arrow at the very bottom folds Search, Bin and the others away, and brings them back."), ways: &[key("A row of icons||settings: what stays of the buttons"), key("Only Settings||settings: what stays of the buttons")], first: 0 },
    Wish { k: K::View, name: "view", part: Part::Folders, title: key("Folders show"), help: key("Unless you chose it for a folder yourself. Each one remembers that."), ways: &[key("Details||a view"), key("Large||a view: the size of pictures"), key("List||a view"), key("Small||a view: the size of pictures"), key("Medium||a view: the size of pictures"), key("Extra large||a view: the size of pictures"), key("Tiles||a view"), key("Content||a view: one below the other, with a picture")], first: 0 },
    Wish { k: K::Open, name: "open", part: Part::Folders, title: key("Open with||settings: one click or two"), help: key("One click opens the name or its picture. Ctrl or a box still choose."), ways: &[key("Two clicks||settings: how to open something"), key("One click||settings: how to open something")], first: 0 },
    Wish { k: K::Name, name: "name", part: Part::Folders, title: key("Double click on the words of a name"), help: key("A click on a chosen name, without another one right after it, lets you change it either way."), ways: &[key("Opens it||settings: a double click on a name"), key("Changes the name||settings: a double click on a name")], first: 0 },
    Wish { k: K::First, name: "first", part: Part::Folders, title: key("Order"), help: key("Folders before the files, or everything together."), ways: &[key("Folders first"), key("Mixed||settings: folders and files together")], first: 0 },
    Wish { k: K::Hidden, name: "hidden", part: Part::Folders, title: key("Hidden files"), help: key("They are paler than the others."), ways: &[SHOW, HIDE], first: 0 },
    Wish { k: K::Ends, name: "ends", part: Part::Folders, title: key("Endings of names"), help: key("Such as .txt or .exe. They tell what a file really is."), ways: &[SHOW, HIDE], first: 0 },
    Wish { k: K::Counts, name: "counts", part: Part::Folders, title: key("How much is in a folder"), help: key("Where files have their size. Only counted for the folders on the screen."), ways: &[SHOW, HIDE], first: 0 },
    Wish { k: K::Hover, name: "hover", part: Part::Folders, title: key("Details at the mouse"), help: key("A small box, once the mouse rests on a file or a folder for a moment."), ways: &[SHOW, HIDE], first: 0 },
    Wish { k: K::Dates, name: "dates", part: Part::Folders, title: key("Dates"), help: key("Short and in words, or always whole."), ways: &[key("Today, 17:36||settings: an example of a date"), "2026-12-26 17:36"], first: 0 },
    Wish { k: K::Start, name: "start", part: Part::Folders, title: key("Kaidō starts with"), help: key("The folders of last time come back in their tabs."), ways: &[key("Desktop||a folder of Windows"), key("Last time's folders")], first: 0 },
    Wish { k: K::From, name: "from", part: Part::Folders, title: key("Folders from other programs"), help: key("When Steam or a browser opens one, for example."), ways: &[key("In a new tab"), key("In the open tab")], first: 0 },
    Wish { k: K::Others, name: "others", part: Part::Menu, title: key("What other programs add"), help: key("Behind a line at the end of the menu, or right beside it."), ways: &[key("Show more"), key("Beside it||settings: the second card of the menu"), key("Never||settings")], first: 0 },
    Wish { k: K::Openers, name: "openers", part: Part::Menu, title: key("Our other apps||settings"), help: key("Each for its own kind of file: Dōga, Ongaku, Kanade, Gazou, Shorui, Honryuu."), ways: &[SHOW, HIDE], first: 0 },
    Wish { k: K::Zakki, name: "zakki", part: Part::Menu, title: "Zakki", help: key("For texts and code."), ways: &[SHOW, HIDE], first: 0 },
    Wish { k: K::Shoko, name: "shoko", part: Part::Menu, title: "Shoko", help: key("Packing and unpacking."), ways: &[SHOW, HIDE], first: 0 },
    Wish { k: K::Saihai, name: "saihai", part: Part::Menu, title: "Saihai", help: key("What keeps a file locked."), ways: &[SHOW, HIDE], first: 0 },
    Wish { k: K::Daily, name: "daily", part: Part::Updates, title: key("Look once a day"), help: key("While you use Kaidō, never in the background. It asks GitHub for the newest version and only tells you. Nothing is downloaded without a click."), ways: &[key("On||settings"), key("Off||settings")], first: 0 },
    Wish { k: K::Ask, name: "ask", part: Part::Bin, title: key("A folder goes into the bin"), help: key("It can be put back either way. Deleting for good always asks."), ways: &[key("After a question"), key("At once||settings: without a question")], first: 0 },
];
/// What each of them is now, by its place in `K`. 255: nobody chose, so it is as it came.
static NOW: [AtomicU8; 29] = [const { AtomicU8::new(255) }; 29];
pub fn wish(k: K) -> &'static Wish { ALL.iter().find(|w| w.k == k).unwrap() }
pub fn get(k: K) -> u8 { let v = NOW[k as usize].load(Relaxed); if v == 255 { wish(k).first } else { v } }
fn file() -> std::path::PathBuf { bin::home().join("settings.txt") }
fn hidden_file() -> std::path::PathBuf { bin::home().join("menu hidden.txt") }
/// Whole, or not at all.
pub fn write(to: &std::path::Path, s: &str) { let n = to.with_extension("new"); if std::fs::write(&n, s).is_ok() { let _ = std::fs::rename(&n, to); } }
pub fn load() {
    let s = std::fs::read_to_string(file()).unwrap_or_default();
    for w in &ALL { let v = s.lines().filter_map(|l| l.split_once(' ')).find(|l| l.0 == w.name).and_then(|l| l.1.trim().parse::<u8>().ok()).filter(|v| (*v as usize) < w.ways.len()); /* Up to 0.9.13 it was five, ten or off. */ let v = if v.is_none() && w.k == K::Often { s.lines().find_map(|l| match l { "often 1" => Some(6), "often 2" => Some(7), _ => None }) } else { v }; NOW[w.k as usize].store(v.unwrap_or(255), Relaxed); }
    *HIDDEN.lock().unwrap() = std::fs::read_to_string(hidden_file()).unwrap_or_default().lines().filter(|l| !l.is_empty()).take(300).map(String::from).collect();
}
pub fn set(k: K, v: u8) { if (v as usize) < wish(k).ways.len() { NOW[k as usize].store(v, Relaxed); save(); } }
/// Only to look at, while somebody pulls the slider. `save` keeps it.
pub fn try_on(k: K, v: u8) { if (v as usize) < wish(k).ways.len() { NOW[k as usize].store(v, Relaxed); } }
pub fn save() { write(&file(), &ALL.iter().filter_map(|w| { let v = NOW[w.k as usize].load(Relaxed); (v != 255).then(|| format!("{} {v}\n", w.name)) }).collect::<String>()); }
/// How many stand under "Used often". 0: it is off.
pub fn often() -> usize { match get(K::Often) { 7 => 0, n => n as usize + 4 } }
/// A page as it came. False: it was already.
pub fn reset(p: Part) { for w in ALL.iter().filter(|w| w.part == p) { NOW[w.k as usize].store(255, Relaxed); } save(); if p == Part::Menu { HIDDEN.lock().unwrap().clear(); write(&hidden_file(), ""); } }
pub fn as_it_came(p: Part) -> bool { ALL.iter().filter(|w| w.part == p).all(|w| get(w.k) == w.first) && (p != Part::Menu || HIDDEN.lock().unwrap().is_empty()) }
/// How large everything is, beside what Windows says.
pub fn scale() -> f32 { [0.9, 1.0, 1.15, 1.3, 1.5][get(K::Size) as usize] }

// ---- lines of other programs somebody doesn't want ----

static HIDDEN: Mutex<BTreeSet<String>> = Mutex::new(BTreeSet::new());
/// Those that were in a menu since Kaidō started, so that they can be chosen from.
static SEEN: Mutex<BTreeSet<String>> = Mutex::new(BTreeSet::new());
pub fn wanted(words: &str) -> bool { !HIDDEN.lock().unwrap().contains(words) }
/// A line with a file's own name in it is only right once.
pub fn saw(words: &str) { if words.contains(['"', '“', '\n']) || words.len() > 80 { return; } let mut s = SEEN.lock().unwrap(); if s.len() < 200 { s.insert(words.into()); } }
/// Every line there is to choose from, and whether it is shown.
pub fn lines() -> Vec<(String, bool)> { let h = HIDDEN.lock().unwrap(); SEEN.lock().unwrap().union(&h).map(|s| (s.clone(), !h.contains(s))).collect() }
pub fn turn(words: &str) { let mut h = HIDDEN.lock().unwrap(); if !h.remove(words) { h.insert(words.into()); } write(&hidden_file(), &h.iter().map(|s| format!("{s}\n")).collect::<String>()); }

#[cfg(test)]
#[test]
fn what_is_chosen_stays() {
    std::fs::create_dir_all(bin::home()).unwrap(); load(); for w in &ALL { assert!((w.first as usize) < w.ways.len()); assert_eq!(get(w.k), w.first); } assert!(Part::ALL.into_iter().all(as_it_came));
    for (i, w) in ALL.iter().enumerate() { assert_eq!(w.k as usize, ALL.iter().find(|x| x.k == w.k).map(|x| x.k as usize).unwrap()); assert!(ALL.iter().skip(i + 1).all(|x| x.name != w.name && x.k != w.k)); }
    set(K::Glass, 2); set(K::Rows, 0); set(K::Rows, 9); turn("Edit with Paint"); turn("Print"); turn("Print"); for w in &ALL { NOW[w.k as usize].store(255, Relaxed); } HIDDEN.lock().unwrap().clear(); load();
    assert_eq!((get(K::Glass), get(K::Rows), get(K::Tabs)), (2, 0, 0)); assert!(!wanted("Edit with Paint") && wanted("Print")); saw("Print"); saw("Unpack to “Ship”"); assert_eq!(lines(), vec![("Edit with Paint".into(), false), ("Print".into(), true)]);
    // Nonsense in the file, and what only a newer one knows.
    std::fs::write(file(), "glass 77\nrows x\nmoon 3\n\nsize 3\n").unwrap(); load(); assert_eq!((get(K::Glass), get(K::Rows), get(K::Size)), (1, 1, 3)); reset(Part::Look); assert!(as_it_came(Part::Look)); assert!(!as_it_came(Part::Menu)); reset(Part::Menu); assert!(wanted("Edit with Paint"));
}

//! Moving something to where its name is taken, on the same drive. Two folders of one name become one, folder by folder. Two files never do:
//! the new one gets a number or stays where it is. So nothing is ever replaced, and every step is remembered, so all of it can be taken back.
use crate::{bin::Item, courier::extras, safe::{child_dir, erase, exactly, list, new_dir, real, Res, Why, DIR}, shift::{at, hold, shift}};
use std::{collections::{HashMap, HashSet}, path::Path, time::Instant};

/// Moves in one folder: from where, to where, and what with its new name.
pub type Move = (String, String, Vec<(Item, String)>);
/// Things whose names are taken over there.
#[derive(Clone, Debug)]
pub struct Meet { pub from: String, pub to: String, pub v: Vec<(Item, String)> }
#[derive(Default, Debug)]
pub struct Met { /** What was asked for, by the names it has there. */ pub what: Vec<Item>, pub moves: Vec<Move>, /** Folders that were empty then and are gone, the inner ones first. */ pub gone: Vec<String>, /** How many folders became one with another. */ pub joined: usize, /** Files left where they were, because their name was taken. */ pub left: usize, pub failed: Vec<(String, Why)> }

/// Windows makes these by itself in many folders. Nobody should be asked about them.
fn house(n: &str) -> bool { n.eq_ignore_ascii_case("desktop.ini") || n.eq_ignore_ascii_case("thumbs.db") }
/// A real folder of this name, by its path as Windows writes it. No link, and not another one that only has this as its short name.
fn folder(dir: &str, n: &str) -> Option<String> { let p = real(&child_dir(&exactly(dir).ok()?, n).ok()?).ok()?; let own = crate::app::last(&p); (own.to_lowercase() == n.to_lowercase()).then(|| at(dir, own)) }
pub fn is_folder(dir: &str, n: &str) -> bool { folder(dir, n).is_some() }
/// What is in a folder. One name that isn't proper text, and it can't be done.
fn items(dir: &str) -> Res<Vec<Item>> { let mut v = vec![]; let mut odd = false; list(&exactly(dir)?, |e| match String::from_utf16(e.name) { Ok(name) => { let dir = e.attr & DIR != 0; v.push(Item { name, dir, size: if dir { 0 } else { e.size } }) } Err(_) => odd = true })?; if odd { Err(Why::Other(123)) } else { Ok(v) } }
fn same(v: Vec<Item>) -> Vec<(Item, String)> { v.into_iter().map(|i| (i.clone(), i.name)).collect() }

/// How many files would meet another one of the same name, and the first of them.
pub fn clashes(m: &Meet) -> (usize, String) {
    let (mut n, mut first) = (0, String::new()); let mut todo = vec![m.clone()];
    while let Some(m) = todo.pop() { for (i, new) in &m.v {
        if let (true, Some(from), Some(to)) = (i.dir, folder(&m.from, &i.name), folder(&m.to, new)) { let there: HashSet<String> = items(&to).unwrap_or_default().into_iter().map(|i| i.name.to_lowercase()).collect(); let v = items(&from).unwrap_or_default().into_iter().filter(|i| there.contains(&i.name.to_lowercase())).collect(); todo.push(Meet { from, to, v: same(v) }); }
        else if !house(new) { n += 1; if first.is_empty() { first = new.clone(); } }
    } }
    (n, first)
}
/// Puts them there. `both`: a file whose name is taken gets a number. Otherwise it stays.
pub fn meet(m: &Meet, both: bool) -> Met { let mut out = Met { what: m.v.iter().map(|(i, n)| Item { name: n.clone(), ..i.clone() }).collect(), ..Default::default() }; go(m, both, &mut out); out }
/// True if nothing stayed behind.
fn go(m: &Meet, both: bool, out: &mut Met) -> bool {
    let r = shift(&m.from, &m.to, &m.v); let mut whole = true; if !r.done.is_empty() { out.moves.push((m.from.clone(), m.to.clone(), r.done)); } let by: HashMap<&str, &(Item, String)> = m.v.iter().map(|x| (x.0.name.as_str(), x)).collect();
    for (n, w) in r.failed {
        let Some((i, new)) = by.get(n.as_str()).filter(|_| w == Why::Taken) else { out.failed.push((n, w)); whole = false; continue };
        if let (true, Some(from), Some(to)) = (i.dir, folder(&m.from, &i.name), folder(&m.to, new)) {
            out.joined += 1; match items(&from) { Ok(v) => if go(&Meet { from: from.clone(), to, v: same(v) }, both, out) { empty(m, &i.name, from, out); } else { whole = false; }, Err(w) => { out.failed.push((n, w)); whole = false; } }
        } else if both || house(new) { if let Err(w) = beside(m, i, new, out) { out.failed.push((n, w)); whole = false; } } else { out.left += 1; whole = false; }
    }
    whole
}
/// The folder everything went out of. Something may be attached to it, or have come into it just now: then it stays.
fn empty(m: &Meet, n: &str, path: String, out: &mut Met) { if extras(Path::new(&crate::safe::far(&path))).is_some_and(|x| x.is_empty()) && hold(Instant::now(), || erase(&child_dir(&exactly(&m.from)?, n)?)).is_ok() { out.gone.push(path); } }
/// With a number behind its name, before the ending.
fn beside(m: &Meet, i: &Item, new: &str, out: &mut Met) -> Res<()> {
    let (stem, end) = match new.rfind('.').filter(|k| *k > 0 && !i.dir) { Some(k) => new.split_at(k), None => (new, "") };
    for k in 2..10_000 { let r = shift(&m.from, &m.to, &[(i.clone(), format!("{stem} ({k}){end}"))]); match r.failed.first() { None => { out.moves.push((m.from.clone(), m.to.clone(), r.done)); return Ok(()); } Some((_, Why::Taken)) => {} Some((_, w)) => return Err(*w) } }
    Err(Why::Taken)
}
/// Takes all of it back, the last step first.
pub fn part(what: Vec<Item>, moves: &[Move], gone: &[String]) -> Met {
    let mut out = Met { what, ..Default::default() };
    for p in gone.iter().rev() { let Some((d, n)) = p.rsplit_once('\\') else { continue }; let d = if d.ends_with(':') { format!("{d}\\") } else { d.into() }; if let Err(w) = exactly(&d).and_then(|h| new_dir(&h, n)).map(drop) { if w != Why::Taken { out.failed.push((n.into(), w)); } } }
    for (from, to, v) in moves.iter().rev() { let v: Vec<(Item, String)> = v.iter().map(|(i, n)| (Item { name: n.clone(), ..i.clone() }, i.name.clone())).collect(); let mut r = shift(to, from, &v); out.failed.append(&mut r.failed); out.moves.push((to.clone(), from.clone(), r.done)); }
    out
}

//! The menu in words, for screen readers, and the way to every button without a mouse.
//! While somebody listens, each text that is drawn is noted with its place (`Canvas::told`). So a button says what stands on it, and what is only a
//! picture has its words here.
use super::*;
use crate::{access::{self, Node, Role, Tree}, recent};

const FIELD: &str = "field";
impl Menu {
    /// A number that stays with the thing: a program keeps its own when it is pinned elsewhere.
    fn number(&self, a: &Act) -> u64 { match a { Act::Pin(i) => access::id(("pin", self.pins.get(*i).map(|p| &p.key))), Act::Row(i) => access::id(("row", self.row(*i).and_then(|r| self.key_of(&r)), if self.row(*i).is_some_and(|r| self.key_of(&r).is_none()) { *i } else { 0 })), Act::App(i) => access::id(("app", self.apps.get(*i).map(|a| &a.key))), a => access::id(format!("{a:?}")) } }
    fn row(&self, i: usize) -> Option<Row> { match self.view { View::All => match self.lines.get(i) { Some(Line::App(a)) => Some(Row::App(*a)), _ => None }, View::Find => self.found.get(i).cloned(), _ => None } }
    fn kind(&self, a: &App) -> &'static str { match &a.how { How::Store(_) => tr("Store app"), _ if a.aside => tr("Belongs to a program"), How::Direct { .. } => tr("App"), _ => tr("Opened by Windows") } }
    /// What stands in a line, in words.
    fn row_words(&self, i: usize) -> String { match self.row(i) {
        Some(Row::App(a)) => format!("{}, {}", self.apps[a].name, self.kind(&self.apps[a])), Some(Row::File(f)) => format!("{}, {}", self.files[f].name, self.files[f].folder), Some(Row::Page(p)) => format!("{}, {}", tr(PAGES[p].name), if PAGES[p].open.starts_with("ms-") { tr("Settings") } else { tr("Windows' older settings") }),
        Some(Row::Sum) => self.sum.as_ref().map_or(String::new(), |(q, v)| format!("{q} = {v}, {}", tr("copies it||beside the Enter key, in a sum"))), Some(Row::More(n)) => count!("{n} more apps", n), Some(Row::Head(s)) => tr(s).into(), _ => String::new() } }
    /// Only a picture stands there, or its words need others beside them.
    pub(super) fn sign(&self, a: &Act) -> Option<String> { Some(match a {
        Act::Pin(i) => { let p = self.pins.get(*i)?; if self.busy.as_ref() == Some(&p.key) { format!("{}, {}", p.name, tr("Starting…")) } else { p.name.clone() } } Act::Row(i) => self.row_words(*i), Act::App(i) => self.apps.get(*i)?.name.clone(), Act::Place(i) if self.look == Look::Ten => tr(self.places.get(*i)?.0).into(),
        Act::Go(v) => match v { View::Home => tr("Pinned"), View::All => tr("All apps"), View::Set => return Some(format!("Noren, {}", tr("Settings"))), View::Find => tr("Search") }.into(), Act::Arrow(i) => fill!("Files opened last with {n}", n = self.pins.get(*i)?.name), Act::Group(g) => fill!("Group {g}", g = self.groups().get(*g)?), Act::Power2 => { let s = tr("Restart, sign out, sleep or lock"); if self.look == Look::Ten { format!("{}, {s}", tr("Shut down")) } else { s.into() } }
        Act::Look(l) => fill!("Look: {a}", a = tr(l.name())), Act::Bars(x) => fill!("Taskbar: {a}", a = x.name()), Act::Theme(i) => fill!("Colours: {a}", a = tr(c::ALL[*i].name)), Act::Accent(x) => fill!("Accent colour: {a}", a = x.map_or(tr("Theme's||the colour a theme has by itself").to_string(), c::called)), Act::Veil(n) => fill!("See-through curtain: {a} %", a = *n as i32 * 10), Act::Glass(0) => tr("Transparency: off").into(), Act::Glass(n) => fill!("Transparency: {a} %", a = *n as i32 * 10), Act::Speak(l) => fill!("Language: {a}", a = l.map_or(tr("Like Windows"), |l| l.name())), Act::Days => format!("{}: {}", tr("Date on the clock"), self.day.write(&crate::date::today(), self.weekday)),
        Act::Recent(i) => { let r = self.recent.get(*i)?; format!("{}, {}", r.name, recent::when(r.at, recent::now())) } _ => return None }) }
    /// What the keyboard is on. None: the field one types into.
    fn focused(&self) -> Option<Act> {
        if let Some(s) = &self.small { return s.pick.map(Act::Item); } let asks = self.naming.is_some() || self.sure.is_some(); if let Some(a) = self.ring.as_ref().filter(|a| !asks || matches!(a, Act::Yes | Act::No | Act::Name(_))) { return Some(a.clone()); } if self.naming.is_some() { return None; } if self.sure.is_some() { return Some(Act::No); }
        match self.view { View::Home => self.sel.map(Act::Pin), View::All => self.sel.map(Act::Row), View::Find if !self.typed => self.sel.map(Act::Row), _ => None }
    }
    pub fn describe(&self) -> Tree {
        let all = self.cv.full(); let mut t = Tree::new("Noren", all); let none = vec![]; let told = self.cv.told.as_ref().unwrap_or(&none); let focus = self.focused();
        let over = if self.small.is_some() { Role::Menu } else if self.sure.is_some() || self.naming.is_some() { Role::Dialog } else { Role::Window };
        let mut hits: Vec<&(R, Act)> = vec![]; for h in &self.spots { let mine = match over { Role::Menu => matches!(h.1, Act::Item(_)), Role::Dialog => matches!(h.1, Act::Yes | Act::No | Act::Name(_)), _ => h.1 != Act::Nothing }; if mine && !hits.iter().any(|x| x.1 == h.1) { hits.push(h); } }
        // What each text stands on: the last thing drawn there.
        let mut on: Vec<Vec<&str>> = vec![vec![]; hits.len()]; let mut free = vec![]; for (r, s) in told { match hits.iter().rposition(|h| h.0.has(r.x + 1, r.y + r.h / 2)) { Some(i) => on[i].push(s), None => free.push((r, s)) } }
        let up = match over { Role::Menu => t.add(0, Node::new(access::id("menu"), over, tr("Menu"), all)), Role::Dialog => t.add(0, Node::new(access::id("question"), over, self.question().unwrap_or(self.asked_name()), all)), _ => 0 };
        if over == Role::Window || self.naming.is_some() { let (name, r, v) = match &self.naming { Some((_, n)) => (self.asked_name(), self.field, n.clone()), None => (tr("Search"), self.field, self.ask.clone()) }; let mut n = Node::new(access::id(FIELD), Role::Edit, name, r); n.value = Some(v); let i = t.add(up, n); if focus.is_none() { t.focus = i; } } else if focus.is_none() { t.focus = up; }
        let rows = hits.iter().filter(|h| matches!(h.1, Act::Row(_) | Act::Pin(_))).fold(R::default(), |a, h| if a.w == 0 { h.0 } else { let (x, y) = (a.x.min(h.0.x), a.y.min(h.0.y)); R::new(x, y, a.right().max(h.0.right()) - x, a.bottom().max(h.0.bottom()) - y) });
        let list = (rows.w > 0).then(|| t.add(up, Node::new(access::id("list"), Role::List, match self.view { View::Home => tr("Pinned"), View::All => tr("All apps"), _ => tr("Search") }, rows)));
        let apps = hits.iter().any(|h| matches!(h.1, Act::App(_))).then(|| t.add(up, Node::new(access::id("apps"), Role::List, tr("All apps"), self.list)));
        for (h, words) in hits.iter().zip(&on) {
            let a = &h.1; let state = match a { Act::Key => Some(self.key_on), Act::Button => Some(self.button_on), Act::Files => Some(self.files_on), Act::RecentOn => Some(self.recent_on), Act::Moves => Some(self.moves), Act::Daily => Some(self.daily), Act::Seconds => Some(self.seconds), Act::Weekday => Some(self.weekday), Act::Music => Some(self.music), Act::Weather => Some(self.weather), Act::Bar => Some(self.bar_on), Act::Behind => Some(self.behind.is_some()), Act::SignIn => Some(self.sign_in), _ => None };
            let role = match a { Act::Item(i) if self.small.as_ref().is_some_and(|s| matches!(s.items.get(*i), Some(Item::Day(_)))) => Role::Choice, Act::Pin(_) | Act::Row(_) | Act::App(_) => Role::Row, Act::Item(_) => Role::Item, Act::Look(_) | Act::Bars(_) | Act::Theme(_) | Act::Glass(_) | Act::Veil(_) | Act::Accent(_) | Act::Speak(_) => Role::Choice, _ if state.is_some() => Role::Switch, _ => Role::Button };
            let name = self.sign(a).unwrap_or_else(|| if state.is_some() { words.first().copied().unwrap_or_default().into() } else { words.join(", ") }); if name.is_empty() { continue; }
            let mut n = Node::new(self.number(a), role, name, h.0); n.press = true; n.on = state; if state.is_some() { n.help = words[1..].join(" "); }
            match a { Act::Pin(i) => n.place = (*i as i32 + 1, self.pins.len() as i32, 0), Act::Row(i) => { let real = |k: &usize| !self.heading(*k); n.place = ((0..=*i).filter(real).count() as i32, (0..if self.view == View::All { self.lines.len() } else { self.found.len() }).filter(real).count() as i32, 0); }
                Act::Look(l) => n.chosen = Some(*l == self.look), Act::Bars(x) => n.chosen = Some(*x == self.style), Act::Theme(i) => n.chosen = Some(*i == c::index()), Act::Glass(x) => n.chosen = Some(*x == self.glass), Act::Veil(x) => n.chosen = Some(*x == self.veil), Act::Accent(x) => n.chosen = Some(*x == c::accent(c::index())), Act::Speak(l) => n.chosen = Some(*l == words::chosen()), Act::Item(i) => if let Some(Item::Day(d)) = self.small.as_ref().and_then(|s| s.items.get(*i)) { n.chosen = Some(*d == self.day); }, Act::Group(_) => n.help = tr("Enter gives it another name").into(), _ => {} }
            let i = t.add(if matches!(a, Act::App(_)) { apps.unwrap_or(up) } else if role == Role::Row { list.unwrap_or(up) } else { up }, n); if focus.as_ref() == Some(a) { t.focus = i; }
        }
        if over == Role::Window { for (r, s) in free { t.text(0, Role::Text, s.as_str(), *r); } }
        // After typing the first one is said, and the keyboard stays in the field.
        t.news = if over != Role::Window { String::new() } else if let Some((s, _)) = &self.said { s.clone() } else { match self.view { View::Find if self.typed => match self.sel { Some(i) => self.row_words(i), None if self.waits => String::new(), None => tr("Nothing is called that").into() }, View::All => tr("All apps").into(), View::Set => tr("Settings").into(), _ => String::new() } }; t
    }
    /// A screen reader wants something done: what a click would do. False if it isn't there any more.
    pub fn told_to(&mut self, what: usize, id: u64) -> bool {
        if what == access::WRITE { let s = access::text(); if id != access::id(FIELD) || self.busy.is_some() { return false; } if let Some((_, n)) = &mut self.naming { *n = s.chars().filter(|c| !c.is_control()).take(28).collect(); } else { self.ask.clear(); let s: String = s.chars().filter(|c| !c.is_control()).take(60).collect(); if s.trim().is_empty() { self.asked(); } else { self.word(&s); } } return true; }
        let Some(a) = self.spots.iter().rev().find(|s| s.1 != Act::Nothing && self.number(&s.1) == id).map(|s| s.1.clone()) else { return false };
        match what { access::PRESS | access::MORE => { let (view, had) = (self.view, self.sure.is_some() || self.naming.is_some()); self.act(a); if self.view != view || had || self.sure.is_some() || self.naming.is_some() { self.ring = None; } } access::FOCUS => match a { Act::Pin(i) | Act::Row(i) => { self.ring = None; self.typed = false; self.sel = Some(i); } Act::Item(i) => if let Some(s) = &mut self.small { s.pick = Some(i); }, a => if self.small.is_none() { self.ring = Some(a); } }, _ => return false } true
    }

    // ---- without a mouse ----

    /// Tab goes from button to button, as they were drawn. Lines and pinned ones have the arrows.
    pub(super) fn round(&mut self, back: bool) {
        self.small = None; let asks = self.sure.is_some() || self.naming.is_some(); let mut v: Vec<Act> = vec![]; for (_, a) in &self.spots { if !matches!(a, Act::Row(_) | Act::App(_) | Act::Pin(_) | Act::Arrow(_) | Act::Nothing | Act::Item(_)) && (!asks || matches!(a, Act::Yes | Act::No | Act::Name(_))) && !v.contains(a) { v.push(a.clone()); } }
        // All apps are the most wanted, also when that word has rolled away.
        if self.view == View::Home && !asks { v.retain(|a| *a != Act::Go(View::All)); v.insert(0, Act::Go(View::All)); }
        // All groups have a place there, also those further down. It rolls there.
        if self.view == View::Home && !asks && self.plan.heads.len() > 1 { v.retain(|a| !matches!(a, Act::Group(_))); let g = self.groups(); v.splice(1..1, (0..g.len()).filter(|i| !g[*i].is_empty()).map(Act::Group)); }
        // The same for the settings.
        if self.view == View::Set { v.retain(|a| !self.laid.iter().any(|l| l.2 == *a)); v.extend(self.laid.iter().map(|l| l.2.clone())); }
        // Beyond the last one it is the turn of the list or the field again.
        let n = v.len(); if n == 0 { return; } self.ring = match self.ring.as_ref().and_then(|r| v.iter().position(|a| a == r)) { None => Some(v[if back { n - 1 } else { 0 }].clone()), Some(i) if back => i.checked_sub(1).map(|i| v[i].clone()), Some(i) => v.get(i + 1).cloned() };
        if self.view == View::Home && self.ring == Some(Act::Go(View::All)) && self.spot_of(&Act::Go(View::All)).is_none() { self.scroll = 0; }
        if let (View::Home, Some(Act::Group(i))) = (self.view, &self.ring) { if let Some(h) = self.plan.heads.get(*i).copied() { let (see, step, off) = (self.plan.field.h, self.plan.step(), self.off()); if h.y < off { self.scroll = h.y / step; } else if h.bottom() > off + see { self.scroll = (h.bottom() - see + step - 1) / step; } } }
        if let Some((y, h, _)) = self.ring.as_ref().and_then(|r| self.laid.iter().find(|l| l.2 == *r)).filter(|_| self.view == View::Set) { let (step, see) = self.steps; let step = step.max(1); if y - step < self.scroll * step { self.scroll = ((y - step) / step).max(0); } else if y + h > self.scroll * step + see { self.scroll = (y + h - see + step - 1) / step; } }
    }
    /// Enter or the space bar on a button the keyboard is on.
    pub(super) fn ring_press(&mut self) -> bool {
        let Some(a) = self.ring.clone() else { return false }; if self.spot_of(&a).is_none() { self.ring = None; return false; } let (view, asks) = (self.view, self.sure.is_some() || self.naming.is_some()); self.act(a);
        if self.view != view || asks || self.sure.is_some() || self.naming.is_some() || self.small.is_some() { self.ring = None; } if let Some(s) = &mut self.small { s.pick.get_or_insert(0); } true
    }
    pub(super) fn ringed(&mut self) { if let Some(r) = self.ring.as_ref().filter(|_| self.small.is_none()).and_then(|a| self.spot_of(a)) { let d = self.cv.px(2.0); self.cv.ring(r.inset(d), 9.0, c::ink(), 1.8); } }
}

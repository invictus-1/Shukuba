//! The window in words, for screen readers, and the way to every button without a mouse.
//! While somebody listens, each text that is drawn is noted with its place (`Canvas::told`). So a row or a button says what
//! stands on it, and what is only a picture has its words here.
use super::*;
use crate::{access::{self, Node, Role, Tree}, gfx::R};

/// A number that stays with the thing: a file keeps its own when the list is sorted another way.
impl App {
    pub fn spoken_id(&self, a: &Act) -> u64 { match a { Act::Row(i) => access::id(("row", self.row_name(*i))), a => access::id(format!("{a:?}")) } }
    fn row_name(&self, i: usize) -> String { if self.page == Page::Find { self.found(i).map_or(String::new(), |f| f.0) } else { self.shown.get(i).map_or(String::new(), |r| join(&self.path, &self.rows[*r as usize].name)) } }
    /// Only a picture stands there, or its words need others beside them.
    fn sign(&self, a: &Act) -> Option<String> { Some(match a {
        Act::Palette => tr("Everything Kaidō can do").into(), Act::Group(side::Group::Buttons) => tr("Buttons").into(), Act::Box(i) => tr(App::FIELDS[*i as usize & 3]).into(), Act::Far(a) => return self.sign(a), Act::Sides => tr("Two folders side by side").into(), Act::Split => tr("The line between the two folders").into(), Act::Vivid => format!("{}: {}", tr(like::wish(K::Vivid).title), fill!("{n} %||share", n = crate::theme::vivid())), Act::Tinge(up) => if *up { tr("Icons more colourful") } else { tr("Icons less colourful") }.into(), Act::Edge(n) => if *n == 0 { tr("The edge of the left side") } else { tr("The edge of the preview") }.into(), Act::Rim(b) => fill!("The edge of the column {a}", a = columns::words(*b)), Act::Before => tr("Back").into(), Act::After => tr("Forward").into(), Act::Up => tr("Up one folder").into(), Act::View(v) => fill!("View: {a}", a = tr(v.words())), Act::Views => tr("All views").into(), Act::Speak(l) => fill!("Language: {a}", a = l.map_or(tr("Like Windows"), |l| l.name())), Act::Ask => if self.page == Page::Find { tr("Search on all drives") } else { tr("Find in this folder") }.into(), Act::Clear => tr("Empty the search").into(),
        Act::Fact(i) => { let v = self.props.as_ref()?.values.get(*i as usize)?; format!("{}: {}", v.0, v.1) }
        Act::Address => tr("The path as text").into(), Act::NoTab(i) => fill!("Close the tab {a}", a = last(self.tab_path(*i))), Act::NewTab(_) if self.menu.is_none() => tr("New tab").into(), Act::Theme(i) => fill!("Colours: {a}", a = tr(crate::theme::ALL[*i].name)), Act::Accent(c) => fill!("Accent colour: {a}", a = tr(c.and_then(|c| crate::theme::ACCENTS.iter().find(|a| a.1 == c)).map_or(crate::words::key("as the theme has it"), |a| a.0))), Act::OwnAccent => fill!("Accent colour: {a}", a = tr("Your own …||button: choose a colour")), Act::Win(n) => match n { 0 => tr("Make the window small"), 1 => if self.whole { tr("The window as it was") } else { tr("Fill the screen") }, _ => tr("Close the window") }.into(), Act::Like(k, v) => { let w = like::wish(*k); format!("{}: {}", tr(w.title), tr(w.ways[*v as usize])) } _ => return None }) }
    /// What the keyboard is on.
    fn focused(&self) -> Option<Act> {
        if let Some(q) = &self.question { return Some(if q.yes { Act::Yes } else { Act::No }); } if self.props.is_some() { return Some(Act::Shut); } if let Some(m) = &self.menu { return self.menu_at.and_then(|i| m.act(m.card, i)); }
        if self.palette.is_some() { return self.palette_on(); } if let Some(a) = self.hints_on() { return Some(a); } if self.address.is_some() { return Some(Act::Address); } if self.ring.is_some() { return self.ring.clone(); } if self.ask_on || self.page == Page::Find && self.typed().is_empty() { return Some(Act::Ask); }
        match self.page { Page::Names => self.many_on(), Page::Folder | Page::Find => Some(Act::Row(self.at)), Page::Bin => Some(Act::Entry(self.entry)), Page::Twins => self.twins.as_ref().map(|t| Act::Twin(t.at)), Page::Space => self.space.as_ref().and_then(|s| s.pick.and_then(|p| s.list.iter().position(|b| *b == p))).map(Act::Spot), _ => None }
    }
    pub fn describe(&self) -> Tree {
        let mut t = Tree::new(&format!("Kaidō, {}", last(&self.path)), self.cv.full()); let none = vec![]; let told = self.cv.told.as_ref().unwrap_or(&none);
        let over = if self.question.is_some() { Role::Dialog } else if self.props.is_some() || self.look.is_some() { Role::Dialog } else if self.menu.is_some() || self.palette.is_some() { Role::Menu } else { Role::Window };
        // What each text stands on: the last thing drawn there.
        let hits: Vec<&(R, Act)> = self.hits.iter().filter(|h| !matches!(h.1, Act::Nothing | Act::Bar | Act::Map) && !(over != Role::Window && matches!(h.1, Act::Win(_))) && !(h.1 == Act::Shut && h.0.w == self.cv.w)).collect();
        let mut on: Vec<Vec<&str>> = vec![vec![]; hits.len()]; let mut free = vec![]; for (r, s) in told { match hits.iter().rposition(|h| h.0.has(r.x + 1, r.y + r.h / 2)) { Some(i) => on[i].push(s), None => free.push((r, s)) } }
        let up = if over == Role::Window { 0 } else { let name = free.first().map_or(tr("Menu").to_string(), |f| f.1.clone()); let n = Node::new(access::id(("over", &name)), over, name, self.cv.full()); t.add(0, n) };
        let rows = hits.iter().filter(|h| matches!(h.1, Act::Row(_) | Act::Entry(_) | Act::Spot(_) | Act::Twin(_))).fold(R::default(), |a, h| if a.w == 0 { h.0 } else { R::new(a.x.min(h.0.x), a.y.min(h.0.y), a.w.max(h.0.w), h.0.bottom().max(a.bottom()) - a.y.min(h.0.y)) });
        let list = if rows.w > 0 { let mut n = Node::new(access::id("list"), Role::List, if self.page == Page::Folder { last(&self.path) } else { "" }, rows); if n.name.is_empty() { n.name = tr("List").into(); } Some(t.add(up, n)) } else { None };
        let tabs = hits.iter().any(|h| matches!(h.1, Act::Tab(_))).then(|| t.add(up, Node::new(access::id("tabs"), Role::Tabs, tr("Open folders"), R::default()))); let focus = self.focused().map(|a| self.spoken_id(&a));
        for (h, words) in hits.iter().zip(&on) {
            let (a, far) = match &h.1 { Act::Far(b) => (&**b, self.pair.far.as_ref()), a => (a, None) }; if far.is_some() && matches!(a, Act::Nothing | Act::Bar) { continue; } let role = match a { Act::Row(_) | Act::Entry(_) | Act::Spot(_) | Act::Twin(_) => Role::Row, Act::TwinSmall(_) | Act::Grew(_) => Role::Choice, Act::Tab(_) => Role::Tab, Act::Ask => Role::Edit, Act::Address if self.address.is_some() => Role::Edit, Act::Box(_) => Role::Edit, Act::Letters(_) => Role::Choice, Act::Head(_) | Act::Column(_) => Role::Column, Act::Theme(_) | Act::Accent(_) | Act::Speak(_) | Act::View(_) | Act::Like(..) | Act::Part(_) | Act::Past(_) | Act::Line(_) => Role::Choice, Act::Stand(_) if over == Role::Window => Role::Choice, _ if over == Role::Menu => Role::Item, _ => Role::Button };
            let name = self.sign(a).unwrap_or_else(|| words.join(", ")); let mut n = Node::new(self.spoken_id(&h.1), role, name, h.0); n.press = role != Role::Edit;
            if let Some(o) = far { match a { Act::Row(i) => { n.chosen = Some(o.chosen_at(*i)); n.help = fill!("On the other side, in “{a}”", a = last(&o.path)); } Act::Tab(_) => n.help = tr("On the other side").into(), _ => {} } if !n.name.is_empty() { t.add(up, n); } continue; }
            match a {
                Act::Row(i) => { let r = self.shown.get(*i).copied(); let folder = self.page == Page::Folder; n.chosen = Some(if folder { r.is_some_and(|r| self.sel.contains(&r)) } else { *i == self.at }); n.place = (*i as i32 + 1, if folder { self.shown.len() } else { 0 } as i32, 0); if folder && r.is_some_and(|r| self.cut_names.contains(&self.rows[r as usize].name)) { n.help = tr("Ready to be moved").into(); } }
                Act::Entry(i) => { n.chosen = Some(*i == self.entry); let v = self.binned(); n.place = (v.iter().position(|k| k == i).map_or(0, |k| k as i32 + 1), v.len() as i32, 0); } Act::Spot(_) => n.chosen = Some(Some(n.id) == focus), Act::Twin(i) => { n.chosen = Some(self.twin(*i).is_some_and(|o| o.on)); let p = self.twin_place(*i); n.place = (p.0, p.1, 0); } Act::TwinSmall(b) => n.chosen = Some(self.twins.as_ref().is_some_and(|t| t.small == *b)), Act::Grew(b) => n.chosen = Some(self.space.as_ref().is_some_and(|s| s.grew == *b)), Act::Tab(i) => { n.chosen = Some(*i == self.tab); n.place = (*i as i32 + 1, self.tabs.len() as i32, 0); }
                Act::Like(k, v) => n.chosen = Some(like::get(*k) == *v), Act::Part(p) => n.chosen = Some(*p == self.part), Act::Past(p) => n.chosen = Some(*p == self.past), Act::Line(s) => n.chosen = Some(like::wanted(s)), Act::Theme(i) => n.chosen = Some(*i == crate::theme::index()), Act::Accent(c) => n.chosen = Some(*c == crate::theme::accent(crate::theme::index())), Act::Speak(l) => n.chosen = Some(*l == words::chosen()), Act::View(g) => n.chosen = Some(*g == self.view), Act::Stand(o) if over == Role::Window => n.chosen = Some(self.stands(false).iter().chain(&self.stands(true)).any(|s| s.1 == *o && s.2)), Act::Group(g) => n.help = if self.side_open(*g) { tr("Open||a group on the left") } else { tr("Folded away") }.into(), Act::Fold(..) => n.help = tr("Opens another menu").into(), Act::Pick(i) => n.chosen = Some(self.palette_is(*i)), Act::Box(i) => n.value = self.many_text(*i), Act::Letters(l) => n.chosen = Some(self.many.as_ref().is_some_and(|m| m.rules().letters == *l)), Act::Ask => n.value = Some(self.typed().into()), Act::Address => n.value = self.address.as_ref().map(|a| a.text.iter().collect()), Act::SaveKey => n.name = fill!("Kaidō's folder in “Save as” windows: {a}", a = n.name), Act::Early => n.name = fill!("Start with Windows: {a}", a = n.name), Act::Place => n.name = fill!("Kaidō in Explorer's place: {a}", a = n.name),
                Act::Head(b) if *b == self.by => n.help = if self.down { tr("Sorted, the last first") } else { tr("Sorted") }.into(), Act::Go(p) if self.page == Page::Folder && *p == self.path => n.help = tr("You are here").into(), _ => {}
            }
            if n.name.is_empty() { continue; } let on_it = Some(n.id) == focus; let i = t.add(match role { Role::Row => list.unwrap_or(up), Role::Tab => tabs.unwrap_or(up), _ => up }, n); if on_it { t.focus = i; }
            if let (Act::Row(k), Some(q), Page::Folder, true) = (a, &self.naming, self.page, on_it) { if self.shown.get(*k).is_some_and(|r| self.rows[*r as usize].name == q.old) { let mut e = Node::new(access::id("naming"), Role::Edit, tr("New name"), h.0); e.value = Some(q.text.iter().collect()); t.focus = t.add(up, e); } }
        }
        for (r, s) in free { t.text(up, Role::Text, s.as_str(), *r); }
        t.news = if self.question.is_some() || self.props.is_some() { String::new() } else if let Some(a) = &self.aimed { a.words.clone() } else { self.said.as_ref().map_or_else(|| match self.page { Page::Folder => last(&self.path).to_string(), Page::Bin => tr("Bin").into(), Page::Find => tr("Search").into(), Page::Space => tr("Space").into(), Page::Twins => tr("Duplicates").into(), Page::Problems => tr("Problems").into(), Page::Settings => tr("Settings").into(), Page::Names => tr("New names").into() }, |s| s.0.clone()) };
        t
    }
    /// A screen reader wants something done. What a click would do.
    pub fn told_to(&mut self, what: usize, id: u64) {
        let Some(a) = self.hits.iter().rev().find(|h| self.spoken_id(&h.1) == id).map(|h| h.1.clone()) else { return };
        match what { access::WRITE if matches!(a, Act::Box(_)) => if let Act::Box(i) = a { let s = access::text(); self.many_write(i, &s); }, access::PRESS | access::MORE => self.push(a), access::WRITE if a == Act::Ask => { self.act(Act::Ask, Mods::default()); let s = access::text(); if self.page == Page::Find { if let Some(f) = &mut self.hunt { f.ask.words = s; } self.hunt_again(); } else { self.ask = s; self.asked(); } }
            access::FOCUS => match a { Act::Twin(i) => if let Some(t) = &mut self.twins { t.at = i; }, Act::Row(_) | Act::Entry(_) | Act::Spot(_) | Act::Ask => self.act(a, Mods::default()), a if self.question.is_none() && self.menu.is_none() => self.ring = Some(a), _ => {} }, _ => {} }
    }
    fn push(&mut self, a: Act) { match a { Act::Yes => self.answer(true), Act::No => self.answer(false), a => self.act(a, Mods::default()) } }

    // ---- without a mouse ----

    /// Tab goes from button to button, as they were drawn. Rows have the arrows.
    pub fn round(&mut self, back: bool) {
        let mut v: Vec<Act> = vec![]; for (_, a) in &self.hits { if !matches!(if let Act::Far(b) = a { &**b } else { a }, Act::Row(_) | Act::Entry(_) | Act::Spot(_) | Act::Twin(_) | Act::Nothing | Act::Shut | Act::Bar | Act::Map | Act::Ask | Act::Split | Act::Vivid | Act::Edge(_)) && !v.contains(a) { v.push(a.clone()); } }
        // Under Settings also what is further down. It rolls there.
        if self.page == Page::Settings && self.question.is_none() { let on = |a: &Act| self.laid.0.iter().any(|l| l.2 == *a); let at = v.iter().position(on).unwrap_or(v.len()); v.retain(|a| !on(a)); let at = at.min(v.len()); v.splice(at..at, self.laid.0.iter().map(|l| l.2.clone()).filter(|a| *a != Act::Vivid)); }
        // On the left as well.
        { let s = self.side_acts(); if self.question.is_none() && self.menu.is_none() { if let Some(at) = v.iter().position(|a| s.contains(a)) { v.retain(|a| !s.contains(a)); let at = at.min(v.len()); v.splice(at..at, s); } } }
        if v.is_empty() { return; }
        // Beyond the last one it is the list's turn again.
        self.ask_on = false; let n = v.len(); self.ring = match self.ring.as_ref().and_then(|r| v.iter().position(|a| a == r)) { None => Some(v[if back { n - 1 } else { 0 }].clone()), Some(i) if back => i.checked_sub(1).map(|i| v[i].clone()), Some(i) => v.get(i + 1).cloned() };
        if let Some(a) = self.ring.clone() { self.side_shows(&a); }
        if let Some((y, h, _)) = self.ring.as_ref().filter(|_| self.page == Page::Settings).and_then(|r| self.laid.0.iter().find(|l| l.2 == *r)) { let (step, see) = (self.laid.1.max(1), self.laid.2); let (a, b) = (y - step, y + h + step); if a < self.bin_scroll * step { self.bin_scroll = (a / step).max(0); } else if b > self.bin_scroll * step + see { self.bin_scroll = (b - see + step - 1) / step; } }
    }
    /// Enter or the space bar on a button the keyboard is on.
    pub fn ring_press(&mut self) -> bool { let Some(a) = self.ring.clone() else { return false }; if !self.hits.iter().any(|h| h.1 == a) { self.ring = None; return false; } let page = self.page; self.push(a.clone()); if self.page != page || self.question.is_some() || self.menu.is_some() || matches!(a, Act::Go(_) | Act::Tab(_)) { self.ring = None; } true }
    /// The menu key: the menu of what is chosen, or of the folder.
    pub fn menu_key(&mut self) {
        if self.question.is_some() || self.props.is_some() || self.look.is_some() { return; } let on = self.ring.clone().filter(|a| matches!(a, Act::Go(_) | Act::Tab(_))).or_else(|| match self.page { Page::Folder if !self.sel.is_empty() => Some(Act::Row(self.at)), Page::Find => Some(Act::Row(self.at)), _ => None });
        let r = on.and_then(|a| self.hits.iter().rev().find(|h| h.1 == a).map(|h| h.0)); let l = self.list_at; let (x, y) = r.map_or((l.x + l.w / 2, l.bottom() - self.cv.px(20.0)), |r| (r.x + r.w.min(self.cv.px(60.0)) / 2, r.y + r.h / 2)); self.context(x, y); self.menu_at = self.menu.as_ref().map(|m| m.cards[0].lines.iter().take_while(|l| l.small).count());
    }
}

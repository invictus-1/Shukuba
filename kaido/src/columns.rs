//! The columns of the details: which ones, in which order, how wide. A heading can be taken along to another place, its edge makes it wider
//! or narrower, and a click on it sorts. The name takes whatever the others leave. Kept in `columns.txt`, in points, for every folder alike.
//! Beside that: what somebody sorted a folder by, kept for that folder in `folder order.txt`.
use super::*;
use crate::{bin, draw::PIN_GAP, gfx::*, list::By, path, theme::*};

/// Every column there is: its name in the file, its heading, how wide it comes, whether it comes at all.
pub const ALL: [(By, &str, &str, f32, bool); 8] = [(By::Name, "name", key("Name||column"), 0.0, true), (By::Kind, "kind", key("Kind||column"), 130.0, true), (By::Time, "changed", key("Changed||column"), 190.0, true), (By::Size, "size", key("Size||column"), 92.0, true), (By::Made, "made", key("Made||column: when a file was made"), 190.0, false), (By::Seen, "opened", key("Last opened||column"), 190.0, false), (By::End, "ending", key("Ending||column: of a file's name, such as .txt"), 90.0, false), (By::Marks, "marks", key("Attributes||column: hidden, read-only and so on"), 150.0, false)];
fn one(b: By) -> &'static (By, &'static str, &'static str, f32, bool) { ALL.iter().find(|a| a.0 == b).unwrap() }
pub fn words(b: By) -> &'static str { tr(one(b).2) }
/// The narrowest a column gets, and the name.
const LEAST: f32 = 56.0; const NAME: f32 = 114.0;
/// In a narrow window these go first, the last one here before all others.
const GIVE: [By; 7] = [By::Size, By::Time, By::Kind, By::Made, By::End, By::Seen, By::Marks];

#[derive(Clone, PartialEq, Debug)]
pub struct Columns(pub Vec<(By, f32)>);
impl Default for Columns { fn default() -> Columns { Columns(ALL.iter().filter(|a| a.4).map(|a| (a.0, a.3)).collect()) } }
impl Columns {
    pub fn load() -> Columns { Columns::parse(&std::fs::read_to_string(bin::home().join("columns.txt")).unwrap_or_default()) }
    /// A line nobody understands is left out. Without a name there is no list.
    fn parse(s: &str) -> Columns {
        let mut v: Vec<(By, f32)> = vec![]; for (k, w) in s.lines().take(40).filter_map(|l| l.split_once(' ')) { let (Some(a), Ok(w)) = (ALL.iter().find(|a| a.1 == k), w.trim().parse::<f32>()) else { continue }; if w.is_finite() && !v.iter().any(|x| x.0 == a.0) { v.push((a.0, w.clamp(LEAST, 1200.0))); } }
        if v.is_empty() { return Columns::default(); } if !v.iter().any(|x| x.0 == By::Name) { v.insert(0, (By::Name, 0.0)); } Columns(v)
    }
    fn save(&self) { side::later("columns.txt", self.0.iter().map(|(b, w)| format!("{} {w:.0}\n", one(*b).1)).collect()); }
    pub fn has(&self, b: By) -> bool { self.0.iter().any(|x| x.0 == b) }
    /// Where each one stands in a list this wide: what, from where, how wide. A narrow one shows less, never squeezed.
    pub fn stand(&self, x: i32, room: i32, scale: f32) -> Vec<(By, i32, i32)> {
        let px = |v: f32| (v * scale).round() as i32; let tight = room < px(486.0); let mut v: Vec<(By, i32)> = self.0.iter().map(|(b, w)| (*b, px(if tight && matches!(b, By::Time | By::Made | By::Seen) { w.min(150.0) } else { *w }))).collect();
        let rest = |v: &[(By, i32)]| room - v.iter().filter(|a| a.0 != By::Name).map(|a| a.1).sum::<i32>(); for b in GIVE.iter().rev() { if rest(&v) >= px(NAME) { break; } v.retain(|a| a.0 != *b); }
        let name = rest(&v); let mut x = x; v.into_iter().map(|(b, w)| { let w = if b == By::Name { name } else { w }; let r = (b, x, w); x += w; r }).collect()
    }
}

/// What the mouse does with a heading.
pub enum Pull { /** Its right edge: which one, from where, and how all of them stood. */ Rim(By, i32, Vec<(By, i32, i32)>), /** The heading itself. Only letting go without having moved sorts. */ Take { by: By, from: i32, on: bool, /** Before which one it would stand, None: at the end. */ to: Option<By> } }

/// What somebody sorted a folder by. All others go by their names.
#[derive(Default)]
pub struct Orders(HashMap<String, (String, By, bool)>);
impl Orders {
    pub fn load() -> Orders { Orders(std::fs::read_to_string(bin::home().join("folder order.txt")).unwrap_or_default().lines().take(5000).filter_map(|l| { let mut p = l.splitn(3, ' '); let by = ALL.iter().find(|a| Some(a.1) == p.clone().next())?.0; p.next(); let down = match p.next()? { "down" => true, "up" => false, _ => return None }; let at = p.next().filter(|p| !p.is_empty())?; Some((lowly(at), (at.to_string(), by, down))) }).collect()) }
    pub fn of(&self, p: &str) -> (By, bool) { self.0.get(&lowly(p)).map_or((By::Name, false), |o| (o.1, o.2)) }
    pub fn set(&mut self, p: &str, by: By, down: bool) { if (by, down) == (By::Name, false) { self.0.remove(&lowly(p)); } else { self.0.insert(lowly(p), (p.into(), by, down)); } let mut v: Vec<String> = self.0.values().map(|(p, b, d)| format!("{} {} {p}\n", one(*b).1, if *d { "down" } else { "up" })).collect(); v.sort_unstable(); side::later("folder order.txt", v.concat()); }
}

impl App {
    /// The headings of the list, and where the columns below them stand.
    pub fn heads_in(&mut self, r: R, head: R) -> Vec<(By, i32, i32)> {
        let sc = self.cv.scale; let px = move |v: f32| (v * sc).round() as i32; let x0 = r.x + px(12.0); let v = self.columns.stand(x0, r.right() - px(22.0) - x0, sc); let mine = !self.pair.drawing; if mine { self.headed = v.clone(); }
        let taken = match &self.heading { Some(Pull::Take { by, on: true, to, .. }) if mine => Some((*by, *to)), _ => None }; let moves = self.view == View::Details && self.page == Page::Folder;
        for (i, (b, x, w)) in v.iter().copied().enumerate() {
            let s = words(b); let end = i + 1 == v.len(); let c = R::new(x, head.y, w - if end { 0 } else { px(10.0) }, head.h); let hot = self.hit(c, Act::Head(b)) && self.heading.is_none(); let on = self.by == b; let gone = taken.is_some_and(|t| t.0 == b); let col = if gone { faint() } else if hot || on { ink() } else { muted() };
            let k = px(12.0); let sign = if on { k + px(4.0) } else { 0 }; let n = self.cv.width(CAPTION, s).min((c.w - sign).max(0)); let tx = if b == By::Size { c.right() - n - if end { 0 } else { px(PIN_GAP) } } else { c.x }; self.cv.text(CAPTION, R::new(tx, c.y, n + 1, c.h), col, s);
            if on { let ix = if b == By::Size { tx - k - px(4.0) } else { tx + n + px(4.0) }; self.cv.icon(if self.down { path::DOWN } else { path::UP }, ix, c.y + (c.h - k) / 2, k, road()); }
            // The edge between two of them.
            if moves && !end { let e = R::new(x + w - px(10.0), head.y, px(10.0), head.h); let hot = self.hit(e, Act::Rim(b)) && self.heading.is_none() || mine && matches!(&self.heading, Some(Pull::Rim(a, ..)) if *a == b); let (k, h) = if hot { (px(3.0), px(22.0)) } else { (px(1.0).max(1), px(14.0)) }; self.cv.round(R::new(e.x + px(3.0) - k / 2, e.y + (e.h - h) / 2, k, h), 2.0, if hot { road() } else { line() }); }
        }
        // Where the one that is taken along would stand, and the one itself under the mouse.
        if let Some((by, to)) = taken { let x = to.and_then(|t| v.iter().find(|c| c.0 == t)).map_or(v.last().map_or(x0, |c| c.1 + c.2), |c| c.1 - px(7.0)); self.cv.round(R::new(x - px(1.0), head.y + px(4.0), px(3.0), head.h - px(8.0)), 2.0, road()); let s = words(by); let w = self.cv.width(CAPTION, s) + px(20.0); let b = R::new((self.mouse.0 - w / 2).clamp(r.x, (r.right() - w).max(r.x)), head.y + px(6.0), w, head.h - px(12.0)); self.cv.boxed(b, 7.0, raised(), road(), 1.0); self.cv.text_c(CAPTION, b, ink(), s); }
        v
    }
    pub(super) fn head_from(&mut self, b: By, x: i32) { self.menu = None; self.named(false); self.heading = Some(Pull::Take { by: b, from: x, on: false, to: None }); }
    pub(super) fn rim_from(&mut self, b: By, x: i32, twice: bool) { self.menu = None; self.named(false); if twice { self.rim_fits(b); } else { /* The other half may only now have come to the front, so how they stand is asked at the first move. */ self.heading = Some(Pull::Rim(b, x, vec![])); } }
    /// The mouse moved with the button down. False: no heading was taken.
    pub(super) fn head_moves(&mut self, x: i32) -> bool {
        let far = self.cv.px(6.0); let moves = self.view == View::Details; match &mut self.heading {
            None => return false,
            Some(Pull::Take { by, from, on, to }) => { if !*on && moves && (x - *from).abs() > far { *on = true; } if *on { let v = &self.headed; let i = v.iter().position(|c| x < c.1 + c.2 / 2).unwrap_or(v.len()); /* Beside itself it stays where it is. */ let at = v.iter().position(|c| c.0 == *by).unwrap_or(0); *to = if i == at || i == at + 1 { Some(*by) } else { v.get(i).map(|c| c.0) }; } }
            Some(Pull::Rim(by, from, was)) => { if was.is_empty() { *was = self.headed.clone(); } let (by, d, mut v) = (*by, x - *from, was.clone()); let was = was.clone(); let Some(i) = v.iter().position(|c| c.0 == by) else { return true }; let k = self.cv.scale; let least = |b: By| ((if b == By::Name { NAME } else { LEAST }) * k).round() as i32;
                // What one gets the next ones give, so that the edge stays under the mouse.
                let mut need = d.abs(); let given: Vec<usize> = if d > 0 { (i + 1..v.len()).collect() } else { (0..=i).rev().collect() }; for j in given { let g = (v[j].2 - least(v[j].0)).clamp(0, need); v[j].2 -= g; need -= g; } let got = d.abs() - need; if d > 0 { v[i].2 += got; } else if let Some(n) = v.get_mut(i + 1) { n.2 += got; }
                for (n, o) in v.iter().zip(&was) { if n.0 != By::Name { if let Some(c) = self.columns.0.iter_mut().find(|c| c.0 == n.0) { if n.2 != o.2 { c.1 = n.2 as f32 / k; } else if c.1.round() as i32 != (o.2 as f32 / k).round() as i32 && (c.1 * k).round() as i32 > o.2 { /* Shown narrower than it is, for want of room. */ } else { c.1 = o.2 as f32 / k; } } } } }
        } true
    }
    /// It was let go. True: it was a heading.
    pub(super) fn head_ends(&mut self) -> bool {
        match self.heading.take() { None => return false, Some(Pull::Rim(..)) => self.columns.save(),
            Some(Pull::Take { by, on: false, .. }) => if self.under(self.mouse.0, self.mouse.1) == Some(Act::Head(by)) { self.act(Act::Head(by), Mods::default()); },
            Some(Pull::Take { by, to, .. }) => { if to == Some(by) { return true; } let v = &mut self.columns.0; let Some(i) = v.iter().position(|c| c.0 == by) else { return true }; let c = v.remove(i); /* Behind the last one that can be seen. */ let last = self.headed.last().map(|h| h.0); let i = match to { Some(t) => v.iter().position(|c| c.0 == t), None => v.iter().position(|c| Some(c.0) == last).map(|i| i + 1) }.unwrap_or(v.len()); v.insert(i, c); self.columns.save(); } }
        true
    }
    /// As wide as what stands in it needs. The name takes the rest, so its own edge brings all widths back.
    fn rim_fits(&mut self, b: By) {
        if b == By::Name { for c in &mut self.columns.0 { c.1 = one(c.0).3; } return self.columns.save(); } let mut most = self.cv.width(CAPTION, words(b)) + self.cv.px(18.0); let n = self.shown.len(); let near = (self.scroll.max(0) as usize).saturating_sub(100);
        for i in near..n.min(near + 400) { let s = self.said_in(b, self.shown[i] as usize); most = most.max(self.cv.width(BODY, &s)); } if matches!(b, By::Time | By::Made | By::Seen) { most = most.max(self.cv.width(BODY, &list::longest())); } let w = most as f32 / self.cv.scale + 14.0; if let Some(c) = self.columns.0.iter_mut().find(|c| c.0 == b) { c.1 = w.clamp(LEAST, 420.0); } self.columns.save();
    }
    /// What stands in a column for one row, but for its name.
    pub fn said_in(&self, b: By, id: usize) -> String { let d = &self.rows[id]; match b { By::Name => d.called().into(), By::Kind => list::kind(d).1, By::Time => list::day(d.time, self.now), By::Made => list::day(d.made, self.now), By::Seen => list::day(d.seen, self.now), By::Size => if d.dir() { String::new() } else { list::size(d.size) }, By::End => if d.ext().is_empty() { String::new() } else { format!(".{}", d.ext()) }, By::Marks => list::marks(d.attr) } }
    /// Shows one more, or one less. The name always stays.
    pub(super) fn column_turned(&mut self, b: By) { if b == By::Name { return; } if self.columns.has(b) { self.columns.0.retain(|c| c.0 != b); } else { self.columns.0.push((b, one(b).3)); } self.columns.save(); }
    pub(super) fn columns_back(&mut self) { self.columns = Columns::default(); self.columns.save(); }
    /// All of them, to choose from.
    pub(super) fn column_lines(&self) -> Vec<menu::Line> { let mut v: Vec<menu::Line> = ALL.iter().filter(|a| a.0 != By::Name).map(|a| menu::line(tr(a.2), Act::Shown(a.0), "", "").on(self.columns.has(a.0))).collect(); if self.columns != Columns::default() { v.push(menu::line(tr("As it came"), Act::ShownBack, "", path::UNDO).gap()); } v }
}

#[cfg(test)]
#[test]
fn columns_stand_beside_each_other() {
    let c = Columns::default(); let v = c.stand(12, 1000, 1.0); assert_eq!(v, [(By::Name, 12, 588), (By::Kind, 600, 130), (By::Time, 730, 190), (By::Size, 920, 92)]);
    // Too narrow for all: the kind goes first, then the day, the name never.
    let has = |w: i32| c.stand(0, w, 1.0).iter().map(|c| c.0).collect::<Vec<_>>(); assert_eq!(has(486), [By::Name, By::Time, By::Size].map(|b| b)[..].iter().copied().collect::<Vec<_>>()); assert_eq!(has(530).len(), 4); assert_eq!(has(300), [By::Name, By::Size]); assert_eq!(has(100), [By::Name]);
    let p = |s: &str| Columns::parse(s).0; assert_eq!(p("size 80\nname 3\nrubbish\nkind x\nsize 90\nending 9999\nfuture 5"), [(By::Size, 80.0), (By::Name, LEAST), (By::End, 1200.0)]); assert_eq!(p("size 80")[0].0, By::Name); assert_eq!(p(""), Columns::default().0);
}

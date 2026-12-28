//! How wide the left side, the panel beside the list and the two halves are: each edge can be taken along with the mouse, and a click twice
//! puts it back. Kept in `widths.txt`, in points, so that it fits every screen and every size of everything.
use super::*;
use crate::{bin, gfx::*, theme::*};

/// As it came. The panel takes its share of the window until somebody makes it wider or smaller.
const SIDE: f32 = 196.0;
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Wide { pub side: f32, pub panel: Option<f32> }
impl Default for Wide { fn default() -> Wide { Wide { side: SIDE, panel: None } } }

impl App {
    /// What was kept. A line nobody understands is left out.
    pub(super) fn wide_read(&mut self) { for l in std::fs::read_to_string(bin::home().join("widths.txt")).unwrap_or_default().lines().take(20) { let Some((k, v)) = l.split_once(' ').and_then(|(k, v)| Some((k, v.trim().parse::<f32>().ok().filter(|v| v.is_finite() && (0.0..5000.0).contains(v))?))) else { continue }; match k { "side" => self.wide.side = v, "panel" => self.wide.panel = Some(v), "middle" => self.pair.share = (v / 100.0).clamp(0.15, 0.85), _ => {} } } }
    pub(super) fn wide_kept(&self) { let mut s = format!("side {:.0}\nmiddle {:.1}\n", self.wide.side, self.pair.share * 100.0); if let Some(p) = self.wide.panel { s.push_str(&format!("panel {p:.0}\n")); } side::later("widths.txt", s); }
    /// The left side leaves enough for whatever stands beside it. In a small window it gives way, and is as wide as before in a large one.
    pub fn side_wide(&self, w: i32) -> i32 {
        let k = self.cv.scale; let all = w as f32 / k - 36.0; let need = if self.pair.on && all - SIDE >= 580.0 { 580.0 } else if like::get(K::Panel) == 1 && all - SIDE >= 620.0 { 620.0 } else { 400.0 }; self.cv.px(self.wide.side.min(all - need).clamp(150.0, 440.0))
    }
    /// The panel, in a list this wide.
    pub(super) fn panel_of(&self, w: i32) -> i32 { let k = self.cv.scale; let all = w as f32 / k; self.cv.px(self.wide.panel.unwrap_or((all * 0.32).clamp(230.0, 460.0)).min(all - 350.0).max(200.0)) }
    /// Where one takes hold of it. The line shows as soon as the mouse is there.
    pub fn edge_in(&mut self, r: R, n: u8) { if self.hit(r, Act::Edge(n)) || self.pulls == Some(n) { let k = self.cv.px(3.0); let h = self.cv.px(56.0).min(r.h); self.cv.round(R::new(r.x + (r.w - k) / 2, r.y + (r.h - h) / 2, k, h), 3.0, road()); } }
    pub(super) fn pull_edge(&mut self, n: u8, x: i32) {
        // What fits now is what counts: otherwise the mouse would have to come back a long way before anything moves.
        let k = self.cv.scale; let w = self.cv.w; if n == 0 { let v = (x as f32 / k - 18.0).clamp(150.0, 440.0); self.wide.side = if (v - SIDE).abs() < 5.0 { SIDE } else { v }; self.wide.side = self.side_wide(w) as f32 / k; }
        else { let all = w - self.side_wide(w) - self.cv.px(36.0); self.wide.panel = Some((w as f32 - self.cv.px(12.0) as f32 - x as f32) / k - 5.0); self.wide.panel = Some(self.panel_of(all) as f32 / k); }
    }
    pub(super) fn edge_back(&mut self, n: u8) { if n == 0 { self.wide.side = SIDE; } else { self.wide.panel = None; } self.wide_kept(); }
    /// The mouse is on something that is moved from side to side, and its arrow says so.
    pub fn on_edge(&self, x: i32, y: i32) -> bool { self.pair.pulled || self.pulls.is_some() || matches!(self.heading, Some(columns::Pull::Rim(..))) || self.heading.is_none() && match self.under(x, y) { Some(Act::Far(a)) => matches!(*a, Act::Rim(_)), a => matches!(a, Some(Act::Split | Act::Edge(_) | Act::Rim(_))) } }
}

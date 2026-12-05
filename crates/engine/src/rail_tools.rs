//! Laying track by hand, part of the local player's hands (`interaction.rs`), built like the power poles
//! (`power_tools.rs`). With rails in hand the use button works on rail *nodes*; everything it builds is an ordinary
//! action (`PlaceBlock` with the heading as the facing, `Connect`, `Disconnect`), so the core, co-op and saves see
//! plain placements and tracks.
//!
//! - Aim at the ground and click: a node goes there, joined to the selected node (if any) by a curve, and is
//!   selected itself, so clicking along lays a railway. A first node faces where you look; a later one faces so the
//!   track bends in an arc from the one before (`Heading`). Holding Shift places at the full reach (`MAX_SPAN`)
//!   along the way you face instead.
//! - Click a node to select it (again to deselect). With one selected, clicking another node joins them; a
//!   crouch-click on a joined node cuts the track.
//! - `Factory::track_fit` decides what fits (span, grade, bend); the preview curve and the outline colours show it.
//!
//! The preview: ghost node and curve (`write_rail_preview`), outlines (`rail_boxes`) and label (`rail_label`).

use crate::action::Action;
use crate::block::{self, AIR, RAIL};
use crate::factory::{
    dir_of, fit_track, rail_faults, rail_node_stands, write_node, write_track, yaw_of, Curve, Fault, Fit, MAX_LINKS,
    MAX_SPAN,
};
use crate::math::{IVec3, Vec3};
use crate::power_tools::plan_pole;
use crate::rail_snap::{first_heading, snap_chord};
use crate::sound;
use crate::Game;

/// Ticks a just-placed node counts as standing before the core has it (a co-op client's round trip).
const PENDING_TICKS: u32 = 90;
const UP: IVec3 = IVec3::new(0, 1, 0);
const GHOST_GREEN: i32 = 0x4ade80;
const ANCHOR_BLUE: i32 = 0x7dd3fc;
const BLOCKED_RED: i32 = 0xff4a3d;
const CUT_AMBER: i32 = 0xfbbf24;
/// A cell the track needs filled to lie on the ground (a cell in its way is `BLOCKED_RED`).
const FILL_AMBER: i32 = 0xfbbf24;
/// How far down from the aim a node looks for ground to stand on, and the most fault cells outlined.
const SETTLE: i32 = 8;
/// How far over a snapped node's cell it looks for the ground (the ground may rise along the line).
const SNAP_RISE: i32 = 2;
const MAX_FAULT_BOXES: usize = 64;

/// The track hand's input state: never saved.
#[derive(Default)]
pub struct RailTools {
    /// The use button has been down since the last press was handled (the train hand shares it).
    pub(crate) down: bool,
    /// The node of the train the train hand has selected (`train_tools.rs`).
    pub(crate) train: Option<IVec3>,
    /// The node new nodes join.
    sel: Option<IVec3>,
    /// The last node this tool sent, its heading and the ticks since (it counts before the core has it).
    last: Option<(IVec3, u8, u32)>,
}

/// What a click would do now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Plan {
    /// Aiming at a node: select it, or join it to the selected one (`fit`), or cut the track between them.
    Node { pos: IVec3, fit: Option<Fit> },
    /// Aiming at open ground: a node would go at `pos` facing `yaw`, joined to the selected one (`fit`).
    Place { pos: IVec3, yaw: u8, fit: Option<Fit>, free: bool },
}

impl Game {
    fn holds_rail(&self) -> bool {
        let stack = self.inventory().selected_stack();
        !stack.is_empty() && stack.item.places() == Some(RAIL)
    }

    /// The selected node and its heading, while it stands (or has just been placed). A dock laid in line
    /// (`dock_tools.rs`) is selected the same way, so the next node continues from it.
    pub(crate) fn rail_anchor(&self) -> Option<(IVec3, u8)> {
        let sel = self.rails.sel?;
        let pending = self.rails.last.filter(|l| l.0 == sel && l.2 < PENDING_TICKS).map(|l| l.1);
        Some((sel, self.sim.factory.rail_yaw(sel).or(pending)?))
    }

    /// The heading of a node placed at `pos` after the one at `from` facing `from_yaw`: the mirror of that
    /// heading in the chord, which makes the track an arc (straight when the chord lies along the heading).
    fn follow_yaw(from: IVec3, from_yaw: u8, pos: IVec3) -> u8 {
        let (cx, cz) = (f64::from(pos.x - from.x), f64::from(pos.z - from.z));
        let run = cx.hypot(cz);
        if run < 1e-9 {
            return from_yaw;
        }
        let (cx, cz) = (cx / run, cz / run);
        let (dx, dz) = dir_of(from_yaw);
        let dot = dx * cx + dz * cz;
        yaw_of(2.0 * dot * cx - dx, 2.0 * dot * cz - dz)
    }

    fn rail_plan(&self) -> Option<Plan> {
        if !self.holds_rail() {
            return None;
        }
        let f = &self.sim.factory;
        let anchor = self.rail_anchor();
        if let Some(hit) = self.target.filter(|h| f.rail_yaw(h.block).is_some()) {
            let fit =
                anchor.and_then(|(a, _)| f.track_fit(a, hit.block)).filter(|_| anchor.map(|a| a.0) != Some(hit.block));
            return Some(Plan::Node { pos: hit.block, fit });
        }
        let world = &self.sim.world;
        let look = self.body().look_dir();
        // Crouching starts a new line instead of continuing the selected one.
        let anchor = anchor.filter(|_| !self.body().input.crouch);
        // `fixed`: a heading the node must take (the first node's, or the axis a snapped chord lies on).
        let (pos, fixed, rise) = match anchor {
            Some((a, ya)) => {
                let aim = self.aim_cell();
                let snap = self.body().input.sprint;
                let (pos, _) = plan_pole(|p| world.get_block(p), a, aim, look, MAX_SPAN, snap)?;
                match snap_chord(a, ya, pos) {
                    Some(s) => (s.pos, s.yaw, SNAP_RISE),
                    None => (pos, None, 0),
                }
            }
            None => {
                let hit = self.target.filter(|h| h.normal != IVec3::ZERO)?;
                (hit.block + hit.normal, Some(first_heading(yaw_of(look.x, look.z))), 0)
            }
        };
        let (pos, free) = self.settle_node(pos, rise);
        let yaw = fixed.or_else(|| anchor.map(|(a, ya)| Self::follow_yaw(a, ya, pos))).unwrap_or(0);
        let fit = anchor.map(|(a, ya)| f.lay_fit(a, pos, yaw).unwrap_or_else(|| fit_track(a, ya, pos, yaw)));
        Some(Plan::Place { pos, yaw, fit, free })
    }

    /// A node aimed at a wall or into the air drops to the ground under it: the first cell from `above` cells over
    /// `pos` down that is empty and stands on solid ground (else `pos`), and whether a node can stand there.
    pub(crate) fn settle_node(&self, pos: IVec3, above: i32) -> (IVec3, bool) {
        let world = &self.sim.world;
        let block_at = |p| world.get_block(p).unwrap_or(AIR);
        let pos = (-above..=SETTLE)
            .map(|d| pos - UP * d)
            .find(|&p| block_at(p) == AIR && rail_node_stands(block_at, p))
            .unwrap_or(pos);
        (
            pos,
            world.get_block(pos).is_some_and(|b| crate::factory::cell_free_for(block::RAIL, b))
                && rail_node_stands(block_at, pos),
        )
    }

    /// Selects the piece just sent to the core at `pos` (heading `yaw`): new track continues from it.
    pub(crate) fn select_rail_piece(&mut self, pos: IVec3, yaw: u8) {
        self.rails.last = Some((pos, yaw, 0));
        self.rails.sel = Some(pos);
    }

    /// Where the track a click would lay leaves the ground (`factory/rail/ground.rs`): the cells to fill or clear.
    fn rail_track_faults(&self, plan: Plan) -> Vec<(IVec3, Fault)> {
        let Some((a, ya)) = self.rail_anchor() else { return Vec::new() };
        let curve = match plan {
            Plan::Place { pos, yaw, fit: Some(Fit::Ok), .. } => Curve::new(a, ya, pos, yaw),
            Plan::Node { pos, fit: Some(Fit::Ok) } => match self.sim.factory.rail_yaw(pos) {
                Some(yb) => Curve::new(a, ya, pos, yb),
                None => return Vec::new(),
            },
            _ => return Vec::new(),
        };
        let world = &self.sim.world;
        rail_faults(&curve, |p| world.get_block(p).unwrap_or(AIR))
    }

    /// Runs the track hand for one tick. True while rails are in hand (the press is its own: a plain placement
    /// would put a node down with no heading and no track).
    pub(crate) fn update_rail_tools(&mut self) -> bool {
        if let Some(last) = self.rails.last.as_mut() {
            last.2 = last.2.saturating_add(1);
        }
        if !self.holds_rail() {
            self.rails.down = false;
            return false;
        }
        let edge = self.using && !self.rails.down;
        self.rails.down = self.using;
        if !edge {
            return true;
        }
        let crouch = self.body().input.crouch;
        let anchor = self.rail_anchor().map(|a| a.0);
        let plan = self.rail_plan();
        if plan.is_some_and(|p| !self.rail_track_faults(p).is_empty()) {
            return true; // the track would leave the ground: the outlines show where
        }
        match plan {
            Some(Plan::Node { pos, fit }) => match (anchor, fit) {
                (Some(a), Some(Fit::Ok)) => {
                    self.act(Action::Connect { pole: a, to: pos });
                    self.rails.sel = Some(pos);
                }
                (Some(a), Some(Fit::Joined)) if crouch => self.act(Action::Disconnect { pole: a, to: pos }),
                _ => self.rails.sel = Some(pos).filter(|&p| anchor != Some(p)),
            },
            Some(Plan::Place { pos, yaw, fit, free: true }) if matches!(fit, None | Some(Fit::Ok)) => {
                let slot = self.inventory().selected as u8;
                self.act(Action::PlaceBlock { pos, slot, facing: yaw, against: pos - UP });
                if let (Some(a), Some(Fit::Ok)) = (anchor, fit) {
                    self.act(Action::Connect { pole: a, to: pos });
                }
                self.select_rail_piece(pos, yaw);
            }
            _ => return true,
        }
        let at = self.target.map_or(self.body().eye(), |h| h.block.as_vec3());
        self.play(sound::PLACE, block::sound::METAL, at + Vec3::new(0.5, 0.5, 0.5), 0.4);
        true
    }

    /// Outline boxes (7 numbers each, as `power_boxes`): the selected node, the aimed node or the ghost's cell.
    pub(crate) fn rail_boxes(&self) -> Vec<i32> {
        let mut out = Vec::new();
        let mut boxed = |p: IVec3, colour: i32| out.extend([p.x, p.y, p.z, p.x, p.y, p.z, colour]);
        let Some(plan) = self.rail_plan() else { return out };
        if let Some((a, _)) = self.rail_anchor() {
            boxed(a, ANCHOR_BLUE);
        }
        let faults = self.rail_track_faults(plan);
        let ok = if faults.is_empty() { GHOST_GREEN } else { BLOCKED_RED };
        match plan {
            Plan::Node { pos, fit: Some(Fit::Ok) } => boxed(pos, ok),
            Plan::Node { pos, fit: Some(Fit::Joined) } => boxed(pos, CUT_AMBER),
            Plan::Node { pos, fit: Some(_) } => boxed(pos, BLOCKED_RED),
            Plan::Node { .. } => {}
            Plan::Place { pos, fit, free, .. } => {
                boxed(pos, if free && matches!(fit, None | Some(Fit::Ok)) { ok } else { BLOCKED_RED })
            }
        }
        for &(cell, fault) in faults.iter().take(MAX_FAULT_BOXES) {
            boxed(cell, if fault == Fault::Floating { FILL_AMBER } else { BLOCKED_RED });
        }
        out
    }

    /// The HUD lines while rails are in hand: title, status, and control chips.
    pub(crate) fn rail_label(&self) -> String {
        let Some(plan) = self.rail_plan() else { return String::new() };
        let anchor = self.rail_anchor();
        let faults = self.rail_track_faults(plan);
        if !faults.is_empty() {
            return format!("Rail node\n{}", ground_why(&faults));
        }
        let keys = crate::factory::hud_keys;
        match plan {
            Plan::Node { pos, fit } => match (fit, anchor) {
                (_, Some((a, _))) if a == pos => format!("Rail node (selected)\n{}", keys(&[("RMB", "Deselect")])),
                (Some(Fit::Ok), Some((a, ya))) => {
                    let yb = self.sim.factory.rail_yaw(pos).unwrap_or(0);
                    format!("Join rail node\n{}\n{}", describe_span(a, ya, pos, yb), keys(&[("RMB", "Lay track")]))
                }
                (Some(Fit::Joined), _) => {
                    format!("Joined rail node\n{}", keys(&[("RMB", "Select"), ("Ctrl+RMB", "Cut track")]))
                }
                (Some(why), _) => format!("Rail node\n{}\n{}", why_not(why), keys(&[("RMB", "Select instead")])),
                (None, _) => format!("Rail node\n{}", keys(&[("RMB", "Select to extend")])),
            },
            Plan::Place { pos, yaw, fit, free } => match (fit, anchor) {
                _ if !free => "Rail node\nAim at the top of a solid block".to_string(),
                (Some(Fit::Ok), Some((a, ya))) => {
                    let shift = if self.body().input.sprint {
                        ("Release Shift", "Free aim")
                    } else {
                        ("Hold Shift", "Full reach")
                    };
                    format!("Rail node\n{}\n{}", describe_span(a, ya, pos, yaw), keys(&[("RMB", "Place & lay"), shift]))
                }
                (Some(why), _) => format!("Rail node\n{}", why_not(why)),
                (None, _) => {
                    format!("Rail node\nTrack runs the way you face\n{}", keys(&[("RMB", "Place first node")]))
                }
            },
        }
    }

    /// Ghost node and curve, drawn with the machines.
    pub(crate) fn write_rail_preview(&mut self, eye: Vec3) {
        let Some(plan) = self.rail_plan() else { return };
        let anchor = self.rail_anchor();
        let curve = |a: (IVec3, u8), b: IVec3, yb: u8, fit: Option<Fit>| {
            let shows = matches!(fit, Some(Fit::Ok | Fit::TooSteep | Fit::TooSharp));
            shows.then(|| Curve::new(a.0, a.1, b, yb))
        };
        let lit = match plan {
            Plan::Place { pos, yaw, fit, free } if free => {
                let rel = pos.as_vec3() + Vec3::new(0.5, 0.5, 0.5) - eye;
                write_node(&mut self.instances, rel, yaw, fit.is_none());
                anchor.and_then(|a| curve(a, pos, yaw, fit))
            }
            Plan::Node { pos, fit: Some(Fit::Ok) } => {
                anchor.zip(self.sim.factory.rail_yaw(pos)).and_then(|(a, yb)| curve(a, pos, yb, Some(Fit::Ok)))
            }
            _ => None,
        };
        if let Some(c) = lit {
            write_track(&mut self.instances, &c, eye, 1.0e9);
        }
    }
}

/// "a 14-block track" with its grade: the length of the curve between two nodes.
fn describe_span(a: IVec3, ya: u8, b: IVec3, yb: u8) -> String {
    let curve = Curve::new(a, ya, b, yb);
    let (d, rise) = (b - a, (b.y - a.y).abs());
    let run = f64::from(d.x).hypot(f64::from(d.z));
    let slope =
        if rise == 0 { String::new() } else { format!(", {}% slope", (f64::from(rise) / run * 100.0).round() as i32) };
    format!("{} blocks of track{slope}", curve.length().round() as i32)
}

/// Why a track cannot be laid along the ground: how many cells to fill and to clear (outlined amber and red).
pub(crate) fn ground_why(faults: &[(IVec3, Fault)]) -> String {
    let fill = faults.iter().filter(|f| f.1 == Fault::Floating).count();
    let clear = faults.len() - fill;
    let cells = |n: usize| if n == 1 { "1 block".to_string() } else { format!("{n} blocks") };
    match (fill, clear) {
        (_, 0) => format!("Track must lie on the ground: fill {} (amber) or move the aim", cells(fill)),
        (0, _) => format!("The ground is in the way: clear {} (red) or move the aim", cells(clear)),
        _ => format!("Track must lie on the ground: fill {} (amber), clear {} (red)", cells(fill), cells(clear)),
    }
}

pub(crate) fn why_not(fit: Fit) -> String {
    match fit {
        Fit::Ok => String::new(),
        Fit::Joined => "Already joined".to_string(),
        Fit::TooFar => format!("Too far: nodes join up to {MAX_SPAN} blocks apart"),
        Fit::TooClose => "Too close to the selected node".to_string(),
        Fit::TooSteep => "Too steep: track climbs at most 1 in 3".to_string(),
        Fit::TooSharp => "Bend too sharp: the node's heading or a radius under 8 blocks".to_string(),
        Fit::Full => format!("A node holds at most {MAX_LINKS} tracks"),
        Fit::DockEnd => "A dock takes one track at each end".to_string(),
    }
}

#[cfg(test)]
mod tests;

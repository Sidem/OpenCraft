//! Placing fibre nodes the way power poles are placed (`power_tools.rs` calls in). Input and presentation only: a node
//! is an ordinary `PlaceBlock`, and nodes link by distance alone (`factory/fibre.rs`), so nothing is wired.
//!
//! With a node in hand and another node near, the next one goes where aimed when that is within `FIBRE_LINK` of the
//! node it chains from (the one pointed at, else the last placed, else the one nearest the aim); further off, at the
//! widest spacing towards the aim, on the ground (`plan_pole`). Shift snaps to the full reach along the view, and
//! holding the use button with Shift lays a line while walking. Ctrl, or no node near, leaves it to plain placement.
//!
//! The preview: a ghost node and its fibre line (`write_node_preview`), the outline (`node_boxes`) and the label
//! (`node_label`).

use super::{dist2, plan_pole, BLOCKED_RED, GHOST_GREEN, HOLD_REACH, PENDING_TICKS, POINT_AT2, UP};
use crate::action::Action;
use crate::block::{self, tex, FIBRE_NODE, SOLID};
use crate::factory::{self, pole_mount, FIBRE_LINK};
use crate::interaction::{PLACE_REPEAT_SECONDS, REACH};
use crate::math::{IVec3, Vec3};
use crate::Game;

/// Where the fibre line runs between nodes (as `fibre.rs` draws it).
const LINE_Y: f64 = 0.9;

/// The next node: where, the node it chains from, and how it stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NodeGhost {
    pub pos: IVec3,
    pub anchor: IVec3,
    /// It stands at the full reach (snapped or clamped), not somewhere nearer.
    pub full: bool,
    /// Its cell is free.
    pub free: bool,
    /// Something solid is under it or beside it.
    pub held_up: bool,
}

impl Game {
    fn holds_fibre_node(&self) -> bool {
        let stack = self.inventory().selected_stack();
        !stack.is_empty() && stack.item.places() == Some(FIBRE_NODE)
    }

    /// The node the next one chains from, near enough to the player to matter: the one pointed at, else the last
    /// placed, else the one nearest the aim.
    fn node_anchor(&self, aim: IVec3) -> Option<IVec3> {
        let eye = self.body().eye();
        let last = self.tools.last_node;
        let near =
            |p: &IVec3| (p.as_vec3() + Vec3::new(0.5, 0.5, 0.5) - eye).length() <= f64::from(FIBRE_LINK) + REACH + 1.0;
        let nodes = || self.sim.factory.fibre_nodes().chain(last.map(|l| l.0)).filter(near);
        let standing = |p: &IVec3| {
            self.sim.factory.fibre_nodes().any(|n| n == *p) || last.is_some_and(|l| l.0 == *p && l.1 < PENDING_TICKS)
        };
        let pointed = nodes().filter(|&p| dist2(p, aim) <= POINT_AT2).min_by_key(|&p| dist2(p, aim));
        pointed.or(last.map(|l| l.0).filter(standing).filter(near)).or_else(|| nodes().min_by_key(|&p| dist2(p, aim)))
    }

    /// Where the held node would go now: `None` when none is held, Ctrl is down, or no node is near to chain from.
    pub(crate) fn node_ghost(&self) -> Option<NodeGhost> {
        if !self.holds_fibre_node() || self.body().input.crouch {
            return None;
        }
        let aim = self.aim_cell();
        let anchor = self.node_anchor(aim)?;
        let world = &self.sim.world;
        let look = self.body().look_dir();
        let (pos, full) = plan_pole(|p| world.get_block(p), anchor, aim, look, FIBRE_LINK, self.body().input.sprint)?;
        let free = world.get_block(pos).is_some_and(block::replaceable);
        let held_up = pole_mount::is_held_up(|p: IVec3| world.get_block(p).is_some_and(|b| SOLID[b as usize]), pos);
        Some(NodeGhost { pos, anchor, full, free, held_up })
    }

    /// The use button with a node in hand: `None` leaves it to plain placement (no ghost); else whether it is owned.
    pub(super) fn use_fibre_node(&mut self, edge: bool, dt: f32) -> Option<bool> {
        let ghost = self.node_ghost()?;
        self.use_cooldown -= dt;
        if self.use_cooldown > 0.0 {
            return Some(true);
        }
        let centre = ghost.pos.as_vec3() + Vec3::new(0.5, 0.5, 0.5);
        let close = (centre - self.body().eye()).length() <= HOLD_REACH;
        let line = self.body().input.sprint && ghost.full && close;
        if ghost.free && ghost.held_up && (edge || line) {
            let slot = self.inventory().selected as u8;
            self.act(Action::PlaceBlock { pos: ghost.pos, slot, facing: 0, against: ghost.pos - UP });
            self.tools.last_node = Some((ghost.pos, 0));
            self.use_cooldown = PLACE_REPEAT_SECONDS;
        }
        Some(true)
    }

    /// The ghost node's outline (7 numbers: lowest and highest cell, colour), or nothing.
    pub(super) fn node_boxes(&self) -> Vec<i32> {
        let Some(g) = self.node_ghost() else { return Vec::new() };
        let colour = if g.free && g.held_up { GHOST_GREEN } else { BLOCKED_RED };
        vec![g.pos.x, g.pos.y, g.pos.z, g.pos.x, g.pos.y, g.pos.z, colour]
    }

    /// The HUD lines for the ghost node: title, status and control chips.
    pub(super) fn node_label(&self) -> Option<String> {
        let g = self.node_ghost()?;
        if !g.free {
            return Some("Fibre node\nBlocked".to_string());
        }
        if !g.held_up {
            return Some("Fibre node\nNeeds ground below or a wall beside it".to_string());
        }
        let far = f64::from(dist2(g.pos, g.anchor)).sqrt().round() as i32;
        let shift = if self.body().input.sprint { ("Release Shift", "Free aim") } else { ("Hold Shift", "Full reach") };
        let keys = factory::hud_keys(&[("RMB", "Place"), shift, ("Hold Ctrl", "Place where aimed")]);
        Some(format!("Fibre node\nLinks · {far} / {FIBRE_LINK} blocks\n{keys}"))
    }

    /// The ghost node and the fibre line it will link by, drawn with the machines.
    pub(super) fn write_node_preview(&mut self, eye: Vec3) {
        let Some(g) = self.node_ghost().filter(|g| g.free && g.held_up) else { return };
        let at = |p: IVec3, y: f64| p.as_vec3() + Vec3::new(0.5, y, 0.5) - eye;
        factory::preview_node(&mut self.instances, at(g.pos, 0.5));
        factory::preview_wire(&mut self.instances, at(g.anchor, LINE_Y), at(g.pos, LINE_Y), tex::FIBRE);
    }
}

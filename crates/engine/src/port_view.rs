//! How a multi-block machine's ports read (the local player's, presentation only): while one is held and aimed, a
//! see-through ghost of it stands where it would go (red when something is in the way) with its port marks
//! (`factory/port_marks.rs`: a belt stub, arrows and the item carried at every face that takes or gives items); while a
//! belt is held, built machines nearby show the same marks, and otherwise a floor pad at each open port. The HUD names
//! the sides as the player sees them
//! (`ports_line`). Every answer comes from the footprint's port rows, the data the simulation uses, so what is shown
//! cannot disagree with what works (`port_view/tests.rs` belts every marked face of every machine at every turn).
//! Nothing here touches the core.

use crate::block::{self, BlockId, BLOCK_COUNT};
use crate::factory::port_marks::{self, Flow};
use crate::factory::{self, footprint, Kind};
use crate::math::{IVec3, Vec3};
use crate::Game;

/// This frame's see-through box instances (`factory::INSTANCE_FLOATS` each): blue ones, red ones (a held machine's ghost
/// with something in its way, the cells in the way of a blueprint), and the port marks (solid, drawn after the ghost so
/// they show through it, though not through the world).
#[derive(Default)]
pub(crate) struct Ghosts {
    pub boxes: Vec<f32>,
    pub red: Vec<f32>,
    pub marks: Vec<f32>,
    /// The planted ghosts and the blueprint stamp as models, written into `boxes` (`ghost_models.rs`).
    pub models: crate::ghost_models::GhostModels,
}

/// Every machine block of more than one cell that turns (a long-distance pole does not).
pub(crate) fn footprint_blocks() -> Vec<BlockId> {
    (1..BLOCK_COUNT as BlockId).filter(|&b| b != block::LONG_POLE && footprint::of(b).is_some()).collect()
}

/// Which side a face looking out along `DIRS[s]` is to a player facing `DIRS[facing]`: 0 far, 1 right, 2 near, 3 left.
pub(crate) fn seen_side(s: u8, facing: u8) -> u8 {
    (s + 4 - facing % 4) % 4
}

impl Game {
    /// Draws the held machine's ghost and its port marks, or the marks of built machines while a belt is held.
    pub(crate) fn write_port_view(&mut self, eye: Vec3, time: f64) {
        let ghost = self.footprint_ghost();
        let outlet_ghost = if ghost.is_none() { self.outlet_ghost() } else { None };
        let shape_ghost = if ghost.is_none() && outlet_ghost.is_none() {
            self.shape_placement().map(|(b, pos, s, blk)| {
                (b, pos, s, blk, crate::shape::corner_of(s, pos, |q| self.sim.world.get_shape(q)))
            })
        } else {
            None
        };
        let has_other_ghost = ghost.is_some() || outlet_ghost.is_some() || shape_ghost.is_some();
        let mut lifter_boxes = Vec::new();
        let lifter_blocked = if !has_other_ghost { self.write_lifter_ghost(eye, &mut lifter_boxes) } else { None };
        let belt = self.holds_belt();
        let world = &self.sim.world;
        let free = |c: IVec3| world.get_block(c).is_some_and(block::replaceable);
        let lib = &self.library;
        let stamp = self.stamp_key().and_then(|key| Some((key, lib.list.get(key.0)?)));
        let in_the_way = stamp.map_or_else(Vec::new, |(key, bp)| self.stamp_blocks(&bp.ghosts_at(key.2, key.1)));
        let Ghosts { boxes, red, marks, models } = &mut self.ghosts;
        boxes.clear();
        red.clear();
        marks.clear();
        if belt {
            self.sim.factory.write_port_marks(eye, time, free, marks, boxes);
        }
        if let Some((block, anchor, dir, cells)) = ghost {
            let out = if cells.iter().any(|c| c.1) { &mut *red } else { &mut *boxes };
            port_marks::draw_ghost(block, anchor, dir, eye, time, free, marks, out);
        } else if let Some((pos, facing, arms, is_blocked)) = outlet_ghost {
            let rel = pos.as_vec3() + Vec3::new(0.5, 0.5, 0.5) - eye;
            factory::preview_outlet(if is_blocked { &mut *red } else { &mut *boxes }, rel, facing, arms, time);
        } else if let Some((block, pos, s, is_blocked, corner)) = shape_ghost {
            let out = if is_blocked { &mut *red } else { &mut *boxes };
            let f = block::def(block).faces;
            let tex = [f[2], f[0], f[3]];
            for b in crate::shape::boxes_for(pos, s, corner).slice() {
                let c = b.center() - eye;
                let sz = [(b.max.x - b.min.x) as f32, (b.max.y - b.min.y) as f32, (b.max.z - b.min.z) as f32];
                factory::push_box(out, c, 0.0, sz, 0.0, tex, false);
            }
        } else if let Some(is_blocked) = lifter_blocked {
            if is_blocked { &mut *red } else { &mut *boxes }.extend_from_slice(&lifter_boxes);
        }
        models.write(&self.sim.ghosts, stamp, eye, time, boxes);
        // A little proud of the cell, so the block in the way wears it.
        let f = block::def(block::CONCRETE).faces;
        for cell in in_the_way {
            let at = cell.as_vec3() + Vec3::new(0.5, 0.5, 0.5) - eye;
            factory::push_box(red, at, 0.0, [1.02, 1.02, 1.02], 0.0, [f[2], f[0], f[3]], false);
        }
    }

    /// Built machines' open ports at a glance: a floor pad at each (`Factory::write_port_pads`), into the world's boxes
    /// before they are lit; none while a belt is held (the full marks show then).
    pub(crate) fn write_port_pads(&mut self, eye: Vec3) {
        if self.holds_belt() {
            return;
        }
        let world = &self.sim.world;
        let free = |c: IVec3| world.get_block(c).is_some_and(block::replaceable);
        self.sim.factory.write_port_pads(eye, free, &mut self.instances);
    }

    /// The ports of `block` placed `turn` quarter turns from the way the player faces, as the player sees them: pairs
    /// of (side: 0 far, 1 right, 2 near, 3 left; flow: 0 in, 1 out, 2 byproduct), one per face.
    pub(crate) fn ports_as_seen(&self, block: BlockId, turn: u8) -> Vec<u8> {
        let facing = factory::dir_from_yaw(self.body().yaw);
        let dir = footprint::layout_dir(block, facing + turn);
        let mut out = Vec::new();
        for (_, s, flow) in port_marks::port_faces(block, IVec3::ZERO, dir) {
            out.extend([seen_side(s, facing), flow as u8]);
        }
        out
    }

    /// "in: left, far, right · out: near · byproduct: right" for the held machine at its current turn ("" with none).
    pub(crate) fn ports_line(&self, block: BlockId) -> String {
        const SIDES: [&str; 4] = ["far", "right", "near", "left"];
        let seen = self.ports_as_seen(block, self.place_turn);
        let mut parts = Vec::new();
        for (flow, word) in [(Flow::In, "in"), (Flow::Out, "out"), (Flow::Byproduct, "byproduct")] {
            // Each side once, in the order far, right, near, left.
            let sides: Vec<&str> = (0..4u8)
                .filter(|&s| seen.chunks_exact(2).any(|p| p[0] == s && p[1] == flow as u8))
                .map(|s| SIDES[s as usize])
                .collect();
            if !sides.is_empty() {
                parts.push(format!("{word}: {}", sides.join(", ")));
            }
        }
        parts.join(" · ")
    }

    fn holds_belt(&self) -> bool {
        let stack = self.inventory().selected_stack();
        !stack.is_empty() && stack.item.places().and_then(factory::machine).is_some_and(|m| m.kind == Kind::Belt)
    }
}

#[cfg(test)]
mod tests;

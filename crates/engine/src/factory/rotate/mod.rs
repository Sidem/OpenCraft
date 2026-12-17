//! Turning built buildings in place with R (`Action::Rotate`).
//!
//! Single-cell directional machines (belts, routers, sensors, outlets, quarries, 1×1 processors) turn on their cell.
//! Multi-block processors turn 90° clockwise around their footprint centre (square footprints keep the exact same
//! cells; rectangular footprints swap width and depth symmetrically so four turns return to the exact starting cells).
//! Turning is refused whenever any newly occupied cell is not replaceable or holds another machine.
//!
//! Invariants: `rotate_in_world` validates before mutating `Factory` or `World`, keeps `Factory.at`, `hooks` and
//! `manual_off` aligned with any shifted anchor, and returns all edited world cells so `Sim` can notify timers/water.
//! To forbid a new processor kind from rotating: exclude it in `processor_rotatable`.

use crate::block::{self, BlockId, MACHINE_PART};
use crate::math::IVec3;
use crate::world::World;

use super::footprint::Footprint;
use super::links::Slot;
use super::pipes::Part;
use super::process::Processor;
use super::quarry::QuarryStatus;
use super::Factory;

/// Planned 90° clockwise turn of a processor, used both by the hands (for overlap/body checks) and by the core.
pub struct RotatePlan {
    pub block: BlockId,
    pub old_anchor: IVec3,
    pub new_anchor: IVec3,
    pub new_dir: u8,
    pub old_cells: Vec<IVec3>,
    pub new_cells: Vec<IVec3>,
    /// Cells in `new_cells` that were not already occupied by this building.
    pub added_cells: Vec<IVec3>,
}

/// Result of a successful `Factory::rotate_in_world` call.
pub struct Rotated {
    pub old_anchor: IVec3,
    pub new_anchor: IVec3,
    /// `(pos, previous_block)` for every world voxel edited so `Sim` can call `block_changed`.
    pub changed: Vec<(IVec3, BlockId)>,
}

/// Whether `p` may be rotated in place with R (railway docks stay aligned with their track).
pub fn processor_rotatable(p: &Processor) -> bool {
    !p.spec.pick.docks()
}

/// New anchor cell when turning a footprint `fp` at `(anchor, dir)` 90° clockwise around its horizontal centre.
///
/// Square footprints keep the exact same occupied cells; rectangular footprints use an exact involution on the
/// bounding-box minimum so 4 clockwise turns always return to the original anchor and cells with zero drift.
pub fn rotated_anchor(fp: &Footprint, anchor: IVec3, dir: u8) -> IVec3 {
    if fp.is_single() {
        return anchor;
    }
    let [w, d, _] = fp.size;
    let dir = dir % 4;
    let (min_x, min_z, sx, sz) = match dir {
        0 => (anchor.x, anchor.z - (d - 1), w, d),
        1 => (anchor.x, anchor.z, d, w),
        2 => (anchor.x - (w - 1), anchor.z, w, d),
        _ => (anchor.x - (d - 1), anchor.z - (w - 1), d, w),
    };
    let shift = (sx - sz) / 2;
    let (nx, nz) = (min_x + shift, min_z - shift);
    let y = anchor.y;
    match (dir + 1) % 4 {
        0 => IVec3::new(nx, y, nz + d - 1),
        1 => IVec3::new(nx, y, nz),
        2 => IVec3::new(nx + w - 1, y, nz),
        _ => IVec3::new(nx + d - 1, y, nz + w - 1),
    }
}

impl Factory {
    /// Whether any machine occupies `pos` (anchor or multi-block part cell).
    pub fn has_machine_at(&self, pos: IVec3) -> bool {
        self.at.contains_key(&pos)
    }

    #[cfg(test)]
    pub fn facing_at(&self, pos: IVec3) -> Option<u8> {
        match *self.at.get(&pos)? {
            Slot::Process(i) => Some(self.processors[i as usize].dir),
            Slot::Quarry(i) => Some(self.quarries[i as usize].facing),
            Slot::Belt(i) => Some(self.belts[i as usize].dir),
            Slot::Router(i) => Some(self.routers[i as usize].dir),
            Slot::Sensor(i) => Some(self.sensors[i as usize].dir),
            _ => None,
        }
    }

    /// Whether the placed machine occupying `pos` can be turned with R.
    pub fn can_rotate_machine(&self, pos: IVec3) -> bool {
        match self.at.get(&pos) {
            Some(&Slot::Belt(i)) => !self.belts[i as usize].shape.is_pass(),
            Some(Slot::Router(_) | Slot::Sensor(_) | Slot::Quarry(_)) => true,
            Some(&Slot::Pipe(i)) => self.pipework[i as usize].part == Part::Outlet,
            Some(&Slot::Process(i)) => processor_rotatable(&self.processors[i as usize]),
            _ => false,
        }
    }

    /// Planned cells for turning the processor at `pos` 90° clockwise, or `None` if `pos` is not a rotatable processor.
    pub fn rotate_plan(&self, pos: IVec3) -> Option<RotatePlan> {
        let &Slot::Process(i) = self.at.get(&pos)? else { return None };
        let p = &self.processors[i as usize];
        if !processor_rotatable(p) {
            return None;
        }
        let fp = p.footprint();
        let old_anchor = p.pos;
        let new_dir = (p.dir + 1) % 4;
        let new_anchor = rotated_anchor(fp, old_anchor, p.dir);
        let old_cells = fp.cells(old_anchor, p.dir);
        let new_cells = fp.cells(new_anchor, new_dir);
        let added_cells = new_cells.iter().copied().filter(|c| !old_cells.contains(c)).collect();
        Some(RotatePlan { block: p.spec.block, old_anchor, new_anchor, new_dir, old_cells, new_cells, added_cells })
    }

    /// Turns the machine at `pos` 90° clockwise, updating world voxels for multi-block buildings if every newly
    /// occupied cell is free (replaceable and unoccupied by another machine). Returns `None` if nothing turns or if
    /// turning would overlap something else.
    pub fn rotate_in_world(&mut self, world: &mut World, pos: IVec3) -> Option<Rotated> {
        match *self.at.get(&pos)? {
            Slot::Belt(_) | Slot::Router(_) | Slot::Sensor(_) => {
                self.rotate(pos).then_some(Rotated { old_anchor: pos, new_anchor: pos, changed: Vec::new() })
            }
            Slot::Pipe(i) if self.pipework[i as usize].part == Part::Outlet => {
                self.rotate(pos).then_some(Rotated { old_anchor: pos, new_anchor: pos, changed: Vec::new() })
            }
            Slot::Quarry(i) => {
                let q = &mut self.quarries[i as usize];
                q.facing = (q.facing + 1) % 4;
                q.next = 0;
                q.found.clear();
                if matches!(q.status, QuarryStatus::Done | QuarryStatus::Flooded) {
                    q.status = QuarryStatus::Digging;
                }
                self.dirty = true;
                self.layout_gen = self.layout_gen.wrapping_add(1);
                Some(Rotated { old_anchor: q.pos, new_anchor: q.pos, changed: Vec::new() })
            }
            Slot::Process(i) => self.rotate_processor(world, i),
            _ => None,
        }
    }

    fn rotate_processor(&mut self, world: &mut World, idx: u32) -> Option<Rotated> {
        let p = &self.processors[idx as usize];
        let plan = self.rotate_plan(p.pos)?;
        // Refuse if any newly occupied cell is blocked by terrain, water (for dry machines), or another machine.
        for &c in &plan.added_cells {
            if !super::cell_free_for(plan.block, world.block_anywhere_or_generate(c)) || self.at.contains_key(&c) {
                return None;
            }
        }
        // Single-cell processor: turn in place without editing world blocks.
        if plan.old_cells.len() == 1 && plan.old_anchor == plan.new_anchor {
            let p = &mut self.processors[idx as usize];
            p.dir = plan.new_dir;
            p.on_rotated();
            self.dirty = true;
            self.layout_gen = self.layout_gen.wrapping_add(1);
            return Some(Rotated { old_anchor: plan.old_anchor, new_anchor: plan.new_anchor, changed: Vec::new() });
        }
        for &c in &plan.old_cells {
            self.at.remove(&c);
        }
        let p = &mut self.processors[idx as usize];
        p.pos = plan.new_anchor;
        p.dir = plan.new_dir;
        p.on_rotated();
        for &c in &plan.new_cells {
            self.at.insert(c, Slot::Process(idx));
        }
        let mut changed = Vec::new();
        let wettable = block::waterloggable(plan.block);
        let kept_wets: Vec<(IVec3, u8)> = if wettable {
            plan.new_cells
                .iter()
                .map(|&c| {
                    let old = world.block_anywhere_or_generate(c);
                    let wet = if plan.old_cells.contains(&c) { world.wet_anywhere(c) } else { block::wet_of(old) };
                    (c, wet)
                })
                .collect()
        } else {
            Vec::new()
        };
        for &c in &plan.old_cells {
            if !plan.new_cells.contains(&c) {
                let old = world.block_anywhere_or_generate(c);
                if old == MACHINE_PART || old == plan.block {
                    let old_wet = if wettable { world.wet_anywhere(c) } else { 0 };
                    world.set_block_anywhere(c, block::block_of_wet(old_wet));
                    changed.push((c, old));
                }
            }
        }
        for (k, &c) in plan.new_cells.iter().enumerate() {
            let want = if k == 0 { plan.block } else { MACHINE_PART };
            let old = world.block_anywhere_or_generate(c);
            if old != want {
                world.set_block_anywhere(c, want);
                changed.push((c, old));
            }
            if let Some(&(_, wet)) = kept_wets.get(k) {
                if wet != 0 {
                    world.set_wet_anywhere(c, wet);
                }
            }
        }
        if plan.old_anchor != plan.new_anchor {
            for h in &mut self.hooks {
                if h.to == plan.old_anchor {
                    h.to = plan.new_anchor;
                }
            }
            self.relocate_manual_off(plan.old_anchor, plan.new_anchor);
            self.dispatch.moved(plan.old_anchor, Some(plan.new_anchor));
        }
        self.dirty = true;
        self.layout_gen = self.layout_gen.wrapping_add(1);
        Some(Rotated { old_anchor: plan.old_anchor, new_anchor: plan.new_anchor, changed })
    }
}

#[cfg(test)]
mod tests;

//! How a machine was placed, read back: the facing and tier a blueprint copies (`blueprint/`), and whether
//! it is a working machine or any part of the factory, and how much working machinery is near a point. Read-only; `Factory::place` is the inverse.

use crate::math::{IVec3, Vec3};

use super::links::Slot;
use super::miner::MinerStatus;
use super::{belt_facing, Factory, Shape, LIFT_DROP};

impl Factory {
    /// The facing and tier the machine anchored at `pos` was placed with; `None` unless a machine's anchor
    /// cell (not another cell of a multi-block machine) is at `pos`. Tier is 0 for untiered machines; a belt's facing
    /// carries its bend (`belt_facing`).
    pub fn placed_as(&self, pos: IVec3) -> Option<(u8, u8)> {
        let slot = *self.at.get(&pos)?;
        let facing = match slot {
            Slot::Belt(i) => {
                let b = &self.belts[i as usize];
                let facing = if b.shape == Shape::Drop { (b.dir % 4) | LIFT_DROP } else { belt_facing(b.dir, b.bend) };
                return Some((facing, b.tier));
            }
            Slot::Process(i) => {
                let p = &self.processors[i as usize];
                if p.pos != pos {
                    return None;
                }
                p.dir
            }
            Slot::Router(i) => self.routers[i as usize].dir,
            Slot::Sensor(i) => self.sensors[i as usize].dir,
            Slot::Pipe(i) => self.pipework[i as usize].facing,
            Slot::Quarry(i) => self.quarries[i as usize].facing,
            Slot::Miner(_)
            | Slot::Storage(_)
            | Slot::Generator(_)
            | Slot::Pole(_)
            | Slot::Lab(_)
            | Slot::Rail(_)
            | Slot::Node(_) => 0,
        };
        Some((facing % 4, self.tiered_at(pos).map_or(0, |(_, tier)| tier)))
    }

    /// The heading of a belt at `pos` that hands items out straight ahead at its own level (flat, down ramp,
    /// underpass exit, power belt, or the bottom of a drop column), for belt-line planning (`belt_line/path.rs`).
    pub fn flat_out_dir(&self, pos: IVec3) -> Option<u8> {
        let &Slot::Belt(i) = self.at.get(&pos)? else { return None };
        let b = &self.belts[i as usize];
        let exits = b.shape.flat_out() && !(b.shape == Shape::Drop && b.lift_below);
        exits.then_some(b.dir)
    }

    /// The heading and shape (`Shape::Lift` or `Shape::Drop`) of a belt lift at `pos`, if one stands there.
    pub fn lift_at(&self, pos: IVec3) -> Option<(u8, Shape)> {
        let &Slot::Belt(i) = self.at.get(&pos)? else { return None };
        let b = &self.belts[i as usize];
        b.shape.is_lift().then_some((b.dir, b.shape))
    }

    /// Whether any part of the factory (a machine, belt, pipe, pole, rail or a cell of a multi-block machine) is at `pos`.
    pub fn occupies(&self, pos: IVec3) -> bool {
        self.at.contains_key(&pos) || self.footprint_at(pos).is_some()
    }

    /// Whether a working machine (a processor, miner, generator or lab, not logistics, storage or poles) is
    /// anchored at `pos`: what the blueprint prompt counts (`blueprint/repeat.rs`).
    pub fn works_at(&self, pos: IVec3) -> bool {
        match self.at.get(&pos) {
            Some(Slot::Process(i)) => self.processors[*i as usize].pos == pos,
            Some(Slot::Miner(_) | Slot::Generator(_) | Slot::Lab(_)) => true,
            _ => false,
        }
    }

    /// How loud the machines at work around `at` are (ambient sound, `surroundings`): each processor with a
    /// batch in progress, running miner or generator with output counts `1 - distance / radius`, summed.
    pub fn din_near(&self, at: Vec3, radius: f64) -> f64 {
        let near = |p: IVec3| {
            let d = (Vec3::new(f64::from(p.x) + 0.5, f64::from(p.y) + 0.5, f64::from(p.z) + 0.5) - at).length();
            (1.0 - d / radius).max(0.0)
        };
        let processors = self.processors.iter().filter(|p| p.batch.is_some()).map(|p| near(p.pos));
        let miners = self.miners.iter().filter(|m| m.status == MinerStatus::Running).map(|m| near(m.pos));
        let generators = self.generators.iter().filter(|g| g.output > 0).map(|g| near(g.pos));
        processors.chain(miners).chain(generators).sum()
    }
}

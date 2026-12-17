//! Building a ghost for real (core): by a player's hands (`Action::BuildGhost`), by a drone (`drones/`) or by placing
//! the block over it (`action/blocks.rs`). What stands there afterwards is set up as it was planned: recipe, filter,
//! wires, shape and paint (`factory/setup.rs`). Paint in a plan is free, as the plan's other choices are.
//!
//! Invariants: the caller pays for the item; a ghost clears only when its block stands. A planned wire is drawn once
//! both its ends stand (each end carries it) and never takes a machine off a pole it already hangs on.

use crate::block::{self, LONG_POLE, MINER, POLE};
use crate::colour;
use crate::factory::{self, tiers, Hookup, Setup, FACES, POLE_UNLINKED};
use crate::item::ItemId;
use crate::math::IVec3;
use crate::shape;
use crate::sim::{PlayerId, Sim};

use super::{Ghost, Ghosts};

impl Ghosts {
    /// The explicit pair this plan belongs to; never infer a link from proximity.
    pub(crate) fn pass_plan(&self, g: &Ghost) -> Option<factory::PassPlan> {
        let is_pass = |g: &Ghost| matches!(g.block, block::UNDERPASS_IN | block::UNDERPASS_OUT);
        if !is_pass(g) {
            return None;
        }
        let target = |g: &Ghost| {
            self.setups_of(g.pos).find_map(|s| match s {
                Setup::PassTo(to) => Some(g.pos + to),
                _ => None,
            })
        };
        let (entry, exit) = if let Some(to) = target(g) {
            (*g, *self.covering(to).filter(|e| e.pos == to && is_pass(e))?)
        } else {
            (*self.iter().filter(|e| is_pass(e)).find(|e| target(e) == Some(g.pos))?, *g)
        };
        if target(&exit).is_some() || entry.tier != exit.tier {
            return None;
        }
        Some(factory::PassPlan {
            entry: entry.pos,
            exit: exit.pos,
            slot: 0,
            facing: entry.facing,
            exit_facing: exit.facing,
        })
    }

    /// The items that build `g`, best first: its own, and unless plans are exact its whole family, the closest Mk first
    /// (the higher of two as close).
    pub fn items_for(&self, g: &Ghost) -> Vec<ItemId> {
        let family = tiers::family(g.block).filter(|_| !self.exact);
        let Some(family) = family else { return vec![g.item()] };
        let mut tiers: Vec<u8> = (0..family.items.len() as u8).collect();
        crate::math::sort_small_by_key(&mut tiers, |&t| (t.abs_diff(g.tier), u8::MAX - t));
        tiers.into_iter().map(|t| family.items[t as usize]).collect()
    }

    /// The facing and the cell to place `block` against on the ghost of it anchored at `pos`, if there is one.
    pub fn plan_for(&self, pos: IVec3, block: block::BlockId) -> Option<(u8, Option<IVec3>)> {
        let g = self.at(pos, block)?;
        let side = self.setups_of(pos).find_map(|s| match s {
            Setup::Against(f) => Some(pos + FACES[f as usize]),
            _ => None,
        });
        Some((g.facing, side))
    }
}

impl Sim {
    /// Builds the ghost covering `pos` as the player: its item comes from anywhere in their pack (not only the selected
    /// slot), it is put down as a drone would and the ghost clears. Nothing happens without the item, on a tear-down
    /// mark, or when the cells are not free.
    pub(crate) fn build_ghost(&mut self, player: PlayerId, pos: IVec3) {
        let Some(g) = self.ghosts.covering(pos).copied().filter(|g| g.block != block::AIR) else { return };
        let Some(core) = self.player(player) else { return };
        let Some(item) = self.ghosts.items_for(&g).into_iter().find(|&i| core.inventory.count(i) > 0) else { return };
        if !self.raise_ghost(player, &g, item) {
            return;
        }
        if let Some(Some(core)) = self.players.get_mut(player.0 as usize) {
            core.inventory.remove(item, 1);
        }
    }

    /// Puts `item` up on the ghost `g`, set up as planned, and clears the ghost. The caller pays; false when it can't
    /// stand there.
    pub(crate) fn raise_ghost(&mut self, player: PlayerId, g: &Ghost, item: ItemId) -> bool {
        if matches!(g.block, block::UNDERPASS_IN | block::UNDERPASS_OUT) {
            let Some(plan) = self.ghosts.pass_plan(g) else { return false };
            return self.put_pass(player, plan, item);
        }
        let (_, against) = self.ghosts.plan_for(g.pos, g.block).unwrap_or((g.facing, None));
        // A torch, ladder or pole waits for the planned wall it hangs on (a miner's side is only where it drills).
        if g.block != MINER && against.is_some_and(|c| self.ghosts.covering(c).is_some_and(|w| w.block != block::AIR)) {
            return false;
        }
        // A pole with planned wires hangs on those, not on whatever is nearest.
        let wired = self.ghosts.setups_of(g.pos).any(|s| matches!(s, Setup::Wire(_)));
        let alone = if wired && matches!(g.block, POLE | LONG_POLE) { POLE_UNLINKED } else { 0 };
        let below = g.pos - IVec3::new(0, 1, 0);
        self.world.share_meshes(true);
        let done = self.put_block(player, g.pos, item, g.facing | alone, against.unwrap_or(below));
        if done {
            self.ghost_built(g.pos, g.block);
        }
        self.world.share_meshes(false);
        done
    }

    /// `block` now stands on `pos`: its ghost clears and what stands there is set up as planned.
    pub(crate) fn ghost_built(&mut self, pos: IVec3, block: block::BlockId) {
        let setups: Vec<Setup> = self.ghosts.setups_of(pos).collect();
        if !self.ghosts.built(pos, block) {
            return;
        }
        for &s in &setups {
            match s {
                Setup::Shape(s) => {
                    let id = self.block(pos);
                    if shape::accepts_shape(id, s) {
                        self.world.set_shaped_anywhere(pos, id, s);
                    }
                }
                Setup::Paint(p) if colour::is_paintable(self.block(pos)) => {
                    self.world.set_paint_anywhere(pos, p);
                }
                Setup::Led { step, rgb } => self.set_led(pos, step, rgb),
                Setup::Wire(to) => self.wire_planned(pos, pos + to),
                _ => self.factory.set_up(pos, s),
            }
        }
        if setups.contains(&Setup::Feed) {
            self.factory.join_grid(pos);
        }
    }

    /// Wires the pieces anchored at `a` and `b`, when both stand and one is a pole with a free slot in reach.
    fn wire_planned(&mut self, a: IVec3, b: IVec3) {
        let (pole, to) = if self.factory.pole_slots(a).is_some() { (a, b) } else { (b, a) };
        if self.factory.hookup(pole, to) == Hookup::Connect {
            self.factory.connect(pole, to);
        }
    }

    /// Whether every cell `g` covers takes its block now.
    pub(crate) fn ghost_fits(&mut self, g: &Ghost) -> bool {
        if matches!(g.block, block::UNDERPASS_IN | block::UNDERPASS_OUT) {
            // Planting the first ghost cannot require its partner yet.
            return factory::cell_free_for(g.block, self.world.block_anywhere_or_generate(g.pos));
        }
        if factory::is_dock(g.block) {
            return self.factory.dock_fit(g.pos) == factory::DockFit::Ok;
        }
        g.cells().into_iter().all(|c| factory::cell_free_for(g.block, self.world.block_anywhere_or_generate(c)))
    }
}

#[cfg(test)]
mod tests;

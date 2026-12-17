//! Atomic underpass placement and deterministic refunds of old unpaired pieces.
use crate::block::{self, UNDERPASS_IN};
use crate::factory::{self, PassPlan};
use crate::item::ItemId;
use crate::sim::{PlayerId, Sim, SimEvent};

impl Sim {
    pub(super) fn place_pass(&mut self, player: PlayerId, plan: PassPlan) {
        let Some(stack) = self.player(player).and_then(|c| c.inventory.slots.get(plan.slot as usize)).copied() else {
            return;
        };
        if !stack.is_empty() && self.put_pass(player, plan, stack.item) {
            if let Some(Some(core)) = self.players.get_mut(player.0 as usize) {
                core.inventory.consume_slot(plan.slot as usize, 1);
            }
        }
    }

    /// Builds both ends or neither; the caller pays for a single pair.
    pub(crate) fn put_pass(&mut self, player: PlayerId, plan: PassPlan, item: ItemId) -> bool {
        let Some((UNDERPASS_IN, tier)) = factory::tiers::placed_by(item) else { return false };
        if !factory::pass_fits(&plan, tier) || !(0..crate::worldgen::WORLD_HEIGHT).contains(&plan.entry.y) {
            return false;
        }
        let cells = [plan.entry, plan.exit];
        let old = cells.map(|p| self.world.block_anywhere_or_generate(p));
        if !old.iter().all(|&b| factory::cell_free_for(UNDERPASS_IN, b))
            || cells.iter().any(|&p| self.factory.has_machine_at(p))
        {
            return false;
        }
        for (pos, old) in cells.into_iter().zip(old) {
            self.world.set_block_anywhere(pos, UNDERPASS_IN);
            let wet = block::wet_of(old);
            if wet != 0 {
                self.world.set_wet_anywhere(pos, wet);
            }
        }
        self.factory.add_pass(&plan, tier);
        for (pos, old) in cells.into_iter().zip(old) {
            self.events.push(SimEvent::BlockPlaced { player, pos, block: UNDERPASS_IN });
            self.block_changed(pos, old);
            self.ghost_built(pos, UNDERPASS_IN);
            self.ghost_built(pos, block::UNDERPASS_OUT);
        }
        true
    }

    pub(crate) fn return_refunds(&mut self) {
        for (pos, stack) in std::mem::take(&mut self.factory.refunds) {
            self.drop_stacks(pos, vec![stack]);
        }
    }
}

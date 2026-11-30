//! Core operations on lifters (`Sim` methods called by `action/apply.rs` and `Sim::step`): placing, boarding,
//! parking, picking up an empty lifter, lifting a full `Storage` box intact, setting it down intact, and safe
//! auto-parking when a co-op player leaves.

use crate::block::{self, AIR};
use crate::math::{IVec3, Vec3};
use crate::sim::{PlayerId, Sim, SimEvent};

use super::{can_drop_box, in_lift_range, is_flat_floor, spec, tier_of_item, Lifter, MAX_LIFTERS};

impl Sim {
    /// Advances hydraulic lift timers on all lifters by one tick.
    pub(crate) fn step_lifters(&mut self) {
        for l in &mut self.lifters.list {
            l.lift_timer = l.lift_timer.saturating_sub(1);
        }
    }

    /// Places a Pallet Jack or Electric Forklift from `slot` onto flat floor cell `pos`.
    pub(crate) fn place_lifter(&mut self, player: PlayerId, pos: IVec3, slot: u8, facing: u8) {
        if self.lifters.list.len() >= MAX_LIFTERS {
            return;
        }
        let Some(item) = self
            .player(player)
            .and_then(|c| c.inventory.slots.get(slot as usize))
            .filter(|s| !s.is_empty())
            .map(|s| s.item)
        else {
            return;
        };
        let Some(tier) = tier_of_item(item) else { return };
        if self.lifters.parked_at(pos).is_some()
            || self.factory.block_at(pos).is_some()
            || !is_flat_floor(&mut self.world, &self.factory, pos)
        {
            return;
        }
        let Some(Some(core)) = self.players.get_mut(player.0 as usize) else { return };
        if core.inventory.consume_slot(slot as usize, 1).is_none() {
            return;
        }
        self.lifters.next_id = self.lifters.next_id.wrapping_add(1);
        let id = self.lifters.next_id;
        self.lifters.list.push(Lifter {
            id,
            tier,
            pos,
            facing: facing % 4,
            cargo: None,
            operator: None,
            lift_timer: 0,
        });
        self.events.push(SimEvent::LifterMoved { player, pos, tier, lifted: false });
    }

    /// Picks up an empty, unoperated lifter `id` into `player`'s inventory (refuses if loaded or operated).
    pub(crate) fn take_lifter(&mut self, player: PlayerId, id: u32) {
        let Some(idx) = self.lifters.list.iter().position(|l| l.id == id) else { return };
        let l = &self.lifters.list[idx];
        if l.operator.is_some() || l.cargo.is_some() {
            return;
        }
        let item = l.spec().item;
        let pos = l.pos;
        let tier = l.tier;
        self.lifters.list.remove(idx);
        let Some(Some(core)) = self.players.get_mut(player.0 as usize) else { return };
        let left = core.inventory.add(item, 1);
        if left == 0 {
            self.events.push(SimEvent::Gained { player, item, count: 1 });
        } else {
            self.events.push(SimEvent::Thrown { player, item, count: left });
        }
        self.events.push(SimEvent::LifterMoved { player, pos, tier, lifted: false });
    }

    /// Boards an unoperated lifter `id` (does nothing if `player` already operates one or `id` is busy).
    pub(crate) fn board_lifter(&mut self, player: PlayerId, id: u32) {
        if self.lifters.operated_by(player).is_some() {
            return;
        }
        let Some(l) = self.lifters.by_id_mut(id) else { return };
        if l.operator.is_some() {
            return;
        }
        l.operator = Some(player);
        let (pos, tier) = (l.pos, l.tier);
        self.events.push(SimEvent::LifterMoved { player, pos, tier, lifted: false });
    }

    /// Steps off the player's currently operated lifter and parks it at `pos` (falling back to a nearby valid flat
    /// cell or its previous cell so a loaded box is never stranded).
    pub(crate) fn park_lifter(&mut self, player: PlayerId, pos: IVec3, facing: u8) {
        let Some(idx) = self.lifters.list.iter().position(|l| l.operator == Some(player)) else { return };
        let prev = self.lifters.list[idx].pos;
        let dest = self.pick_park_cell(pos, prev);
        let l = &mut self.lifters.list[idx];
        l.pos = dest;
        l.facing = facing % 4;
        l.operator = None;
        let tier = l.tier;
        self.events.push(SimEvent::LifterMoved { player, pos: dest, tier, lifted: false });
    }

    /// Safely parks any lifter `player` was operating when they leave a co-op world (`Action::Leave`).
    pub(crate) fn lifter_leave(&mut self, player: PlayerId, pos: Vec3) {
        let Some(idx) = self.lifters.list.iter().position(|l| l.operator == Some(player)) else { return };
        let want = pos.floor();
        let prev = self.lifters.list[idx].pos;
        let dest = self.pick_park_cell(want, prev);
        self.lifters.list[idx].pos = dest;
        self.lifters.list[idx].operator = None;
    }

    /// Lifts the full `Storage` box at `box_pos` intact onto `player`'s operated lifter (at floor cell `from`).
    pub(crate) fn lift_box(&mut self, player: PlayerId, box_pos: IVec3, from: IVec3) {
        let Some(idx) = self.lifters.list.iter().position(|l| l.operator == Some(player)) else { return };
        let tier = self.lifters.list[idx].tier;
        if self.lifters.list[idx].cargo.is_some() || !in_lift_range(tier, from, box_pos) {
            return;
        }
        if self.world.block_anywhere_or_generate(box_pos) != block::STORAGE {
            return;
        }
        let Some(storage) = self.factory.lift_storage(box_pos) else { return };
        let old_wet = if block::waterloggable(block::STORAGE) { self.world.wet_anywhere(box_pos) } else { 0 };
        self.world.set_block_anywhere(box_pos, block::block_of_wet(old_wet));
        self.block_changed(box_pos, block::STORAGE);
        let l = &mut self.lifters.list[idx];
        l.cargo = Some(storage);
        l.lift_timer = spec(tier).lift_ticks;
        self.events.push(SimEvent::LifterMoved { player, pos: box_pos, tier, lifted: true });
    }

    /// Sets down the carried `Storage` box intact onto `target` (preserving tier, stacks, Mk2+ locks and label).
    pub(crate) fn drop_box(&mut self, player: PlayerId, target: IVec3, from: IVec3) {
        let Some(idx) = self.lifters.list.iter().position(|l| l.operator == Some(player)) else { return };
        let tier = self.lifters.list[idx].tier;
        if self.lifters.list[idx].cargo.is_none()
            || self.lifters.list[idx].lift_timer > 0
            || !in_lift_range(tier, from, target)
            || !can_drop_box(&mut self.world, &self.factory, &self.lifters, target)
        {
            return;
        }
        let Some(storage) = self.lifters.list[idx].cargo.take() else { return };
        if !self.world.set_block_anywhere(target, block::STORAGE) {
            self.lifters.list[idx].cargo = Some(storage);
            return;
        }
        if !self.factory.drop_storage(target, storage) {
            self.world.set_block_anywhere(target, AIR);
            return;
        }
        self.block_changed(target, AIR);
        self.events.push(SimEvent::LifterMoved { player, pos: target, tier, lifted: false });
    }

    /// Picks a valid cell to park a lifter near `want`, falling back to `prev`.
    fn pick_park_cell(&mut self, want: IVec3, prev: IVec3) -> IVec3 {
        let ok =
            |world: &mut crate::world::World, factory: &crate::factory::Factory, lifters: &super::Lifters, p: IVec3| {
                lifters.parked_at(p).is_none() && factory.block_at(p).is_none() && is_flat_floor(world, factory, p)
            };
        if ok(&mut self.world, &self.factory, &self.lifters, want) {
            return want;
        }
        // Check immediate cardinal & vertical neighbours (e.g. stepping off a slab onto the adjacent flat tile).
        for (dx, dy, dz) in [(0, -1, 0), (0, 1, 0), (1, 0, 0), (-1, 0, 0), (0, 0, 1), (0, 0, -1)] {
            let p = want + IVec3::new(dx, dy, dz);
            if ok(&mut self.world, &self.factory, &self.lifters, p) {
                return p;
            }
        }
        prev
    }
}

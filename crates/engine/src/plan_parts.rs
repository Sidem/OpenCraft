//! The parts the player's plans take (the local player's hands, presentation only): the plan card's numbers
//! (`web/src/ui/plan-card.ts`) and Y, which gets them. The plans meant are the blueprint in hand, else the ghosts near
//! enough to see. Unless plans are exact, any Mk of a machine counts for it.
//!
//! Getting parts goes on by itself until there is nothing left to do: every [`PAUSE`] ticks the personal drone is sent
//! for what lies in boxes in reach (whole machines first, then what hands make them of, as much as the pack has room
//! for), and what the pack can make is queued by hand. It looks at what is there each time, so it keeps up while the
//! player builds. Acts by the same actions as the drone's panel and the build menu (`Action::Drone`, `Action::Craft`).

use crate::action::Action;
use crate::block::AIR;
use crate::crafting::parts::{parts_for, raw_for, Parts};
use crate::crafting::{max_times, MAX_ORDERS};
use crate::factory::tiers;
use crate::ghost_mode::DRAW_RANGE;
use crate::ghosts::{needs_of, Ghost};
use crate::helpers::drone::{Job, ANY_SLOT};
use crate::item::{self, ItemId, PERSONAL_DRONE};
use crate::item_guide::{ways, Way};
use crate::math::IVec3;
use crate::recipes::RECIPES;
use crate::research::Unlock;
use crate::Game;

/// Ticks between two looks at what can be fetched or crafted next.
const PAUSE: u32 = 12;
/// Pack slots a fetch leaves free.
const SPARE_SLOTS: usize = 2;
/// Numbers in a row of `part_rows`.
pub const PART_FIELDS: usize = 5;

/// Y in ghost mode: whether parts are being got, and the ticks until the next look.
#[derive(Default)]
pub(crate) struct Gather {
    pub on: bool,
    wait: u32,
}

/// How many of an item the plans take, the pack holds, the boxes in reach hold and are on their way.
struct Part {
    item: ItemId,
    need: u32,
    have: u32,
    boxes: u32,
    coming: u32,
}

impl Game {
    /// Whether the player is busy with plans, so that the card has something to say.
    pub(crate) fn planning_now(&self) -> bool {
        self.ghost_mode || self.builder.held || self.gather.on
    }

    /// The plans the card is about.
    fn plans_meant(&self) -> Vec<Ghost> {
        let lib = &self.library;
        if let Some(bp) = lib.held.and_then(|i| lib.list.get(i)).filter(|_| self.ghost_mode) {
            return bp.ghosts_at(IVec3::ZERO, 0);
        }
        let eye = self.body().eye();
        let near = |g: &&Ghost| g.block != AIR && (g.pos.as_vec3() - eye).length() < DRAW_RANGE;
        self.sim.ghosts.iter().filter(near).copied().collect()
    }

    /// The items that do for `item` in a plan, the closest Mk first.
    fn alike(&self, item: ItemId) -> Vec<ItemId> {
        match tiers::placed_by(item) {
            Some((block, tier)) => self.sim.ghosts.items_for(&Ghost { pos: IVec3::ZERO, block, facing: 0, tier }),
            None => vec![item],
        }
    }

    /// How many of what does for `item` the pack holds.
    pub(crate) fn carried_for(&self, item: ItemId) -> u32 {
        self.alike(item).iter().map(|&i| self.inventory().count(i)).sum()
    }

    /// What to make for `item` in a plan, best first: the researched ones that do, but none that would only upgrade a
    /// lower Mk the pack holds (it counts already).
    fn makeable(&self, item: ItemId) -> Vec<ItemId> {
        let tier = |i: ItemId| tiers::placed_by(i).map_or(0, |f| f.1);
        let mut alike = self.alike(item);
        let held = alike.iter().filter(|&&i| self.inventory().count(i) > 0).map(|&i| tier(i)).min();
        alike.retain(|&i| self.sim.factory.research.has(Unlock::Recipe(i)) && held.is_none_or(|h| tier(i) <= h));
        alike
    }

    fn has_drone(&self) -> bool {
        self.inventory().count(PERSONAL_DRONE) > 0
    }

    fn parts(&self) -> Vec<Part> {
        self.parts_of(&needs_of(&self.plans_meant(), self.sim.ghosts.exact))
    }

    fn parts_of(&self, needs: &[(ItemId, u32)]) -> Vec<Part> {
        let inv = self.inventory();
        let stock = if self.has_drone() { self.stock_in_reach() } else { Vec::new() };
        let player = self.sim.player(self.local);
        let part = |&(item, need): &(ItemId, u32)| {
            let alike = self.alike(item);
            let boxes = stock.iter().filter(|s| alike.contains(&s.item)).map(|s| s.boxes + s.machines).sum();
            let crafts = player.iter().flat_map(|p| &p.crafts.orders).filter(|o| alike.contains(&o.output()));
            let flying = player.iter().map(|p| alike.iter().map(|&i| p.helpers.drone.incoming(i)).sum::<u32>());
            let coming = crafts.map(|o| o.amount()).sum::<u32>() + flying.sum::<u32>();
            Part { item, need, have: alike.iter().map(|&i| inv.count(i)).sum(), boxes, coming }
        };
        needs.iter().map(part).collect()
    }

    /// The card's rows, [`PART_FIELDS`] numbers each: item, needed, carried, in boxes in reach of the personal drone, on
    /// their way. `raw`: instead what the pieces still missing take from the ground up.
    pub(crate) fn part_rows(&self, raw: bool) -> Vec<u32> {
        let mut parts = self.parts();
        if raw {
            let missing: Vec<_> = parts.iter().map(|p| (p.item, p.need.saturating_sub(p.have))).collect();
            parts = self.parts_of(&raw_for(&missing));
        }
        parts.iter().flat_map(|p| [u32::from(p.item.0), p.need, p.have, p.boxes, p.coming]).collect()
    }

    /// What is still missing of every part, and what getting it takes.
    fn missing(&self, parts: &[Part]) -> (Vec<(ItemId, u32)>, Parts) {
        let wants: Vec<_> = parts
            .iter()
            .map(|p| (*self.makeable(p.item).first().unwrap_or(&p.item), p.need.saturating_sub(p.have + p.coming)))
            .filter(|w| w.1 > 0)
            .collect();
        // What the pack holds of the item itself is already counted, so it must not count again.
        let inv = self.inventory();
        let more: Vec<_> = wants.iter().map(|&(i, n)| (i, n + inv.count(i))).collect();
        let stock = if self.has_drone() { self.stock_in_reach() } else { Vec::new() };
        let reach = |item| stock.iter().find(|s| s.item == item).map_or(0, |s| s.boxes + s.machines);
        let half = self.sim.settlements.gear_works();
        let parts = parts_for(inv, &self.sim.factory.research, half, &more, &reach);
        (wants, parts)
    }

    /// What nobody can fetch or craft now, four numbers each: item, how many, then how to get it: 1 and the machine that
    /// makes it, 2 and the tech (an index) to research first, or 0 (it is found in the world).
    pub(crate) fn short_rows(&self) -> Vec<u32> {
        let (_, parts) = self.missing(&self.parts());
        let research = &self.sim.factory.research;
        let how = |item: ItemId| {
            if let Some(t) = research.locked_by(Unlock::Recipe(item)) {
                return [2, u32::from(t)];
            }
            let machine = ways(self.sim.world.generator(), item).into_iter().find_map(|w| match w {
                Way::Found(_) => Some([0, 0]),
                Way::Hand(_) => None,
                Way::Machine { machine, .. } => Some([1, u32::from(machine.0)]),
            });
            machine.unwrap_or([0, 0])
        };
        parts.short.iter().flat_map(|&(i, n)| [[u32::from(i.0), n], how(i)]).flatten().collect()
    }

    /// Y in ghost mode: start getting the parts, or stop.
    pub(crate) fn toggle_gather(&mut self) {
        self.gather = Gather { on: !self.gather.on, wait: 0 };
    }

    /// Once a tick: the next thing to fetch or craft.
    pub(crate) fn update_gather(&mut self) {
        if !self.gather.on {
            return;
        }
        if self.gather.wait > 0 {
            self.gather.wait -= 1;
            return;
        }
        self.gather.wait = PAUSE;
        let parts = self.parts();
        let Some(player) = self.sim.player(self.local) else { return };
        let (flying, crafting) = (!player.helpers.drone.idle(), player.crafts.orders.len());
        let (wants, how) = self.missing(&parts);
        if !flying && self.has_drone() && self.fetch_parts(&wants, how.fetch) {
            return;
        }
        let crafted = crafting < MAX_ORDERS && wants.iter().any(|&(item, n)| self.craft_part(item, n, flying));
        // Nothing more to do: what is missing then is the card's to say.
        self.gather.on = crafted || flying || crafting > 0;
    }

    /// Sends the drone for what is in reach, as much as fits the pack. False when there is nothing to bring.
    fn fetch_parts(&mut self, wants: &[(ItemId, u32)], mut fetch: Vec<(ItemId, u32)>) -> bool {
        let stock = self.stock_in_reach();
        // Another Mk that does comes before making one.
        let other = wants.iter().flat_map(|&(item, n)| {
            let mut left = n;
            let near = self.alike(item).into_iter().map(|i| {
                let there = stock.iter().find(|s| s.item == i).map_or(0, |s| s.boxes + s.machines);
                let take = there.min(left);
                left -= take;
                (i, take)
            });
            near.filter(|f| f.1 > 0).collect::<Vec<_>>()
        });
        let whole: Vec<_> = other.collect();
        if !whole.is_empty() {
            fetch = whole;
        }
        let mut room =
            self.inventory().open().iter().filter(|s| s.is_empty()).count().saturating_sub(SPARE_SLOTS) as u32;
        let mut sent = false;
        for (item, n) in fetch {
            let stack = item::stack_size(item);
            let count = n.min(room * stack);
            if count == 0 {
                break;
            }
            room -= count.div_ceil(stack);
            self.order(Job::Fetch { item, count, slot: ANY_SLOT });
            sent = true;
        }
        sent
    }

    /// Queues the hand crafts of up to `n` of the first Mk of `item` the pack can make (only the best one while the drone
    /// may be `flying` with what it takes). False when it can make none.
    fn craft_part(&mut self, item: ItemId, n: u32, flying: bool) -> bool {
        let half = self.sim.settlements.gear_works();
        let choices = if flying { 1 } else { usize::MAX };
        for item in self.makeable(item).into_iter().take(choices) {
            let Some(r) = RECIPES.iter().position(|r| r.output == item) else { continue };
            let most = max_times(self.inventory(), &self.sim.factory.research, half, r as u16);
            let times = most.min(n.div_ceil(RECIPES[r].count));
            if times > 0 {
                self.act(Action::Craft { recipe: r as u16, times });
                return true;
            }
        }
        false
    }
}

#[cfg(test)]
mod tests;

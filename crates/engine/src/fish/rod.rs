//! Hand fishing with the rod (`FISH-HAND`, `docs/specs/fish.md`): `Action::CastRod` floats a bobber on a water cell
//! and fixes, there and then, when a fish bites: a random wait from [`BITE_MIN_TICKS`], stretched as the ground under
//! it is fished down, and never off a ground or past [`MAX_WAIT_TICKS`]. `Action::ReelRod` lands one whole fish if
//! it comes within [`BITE_TICKS`] of the bite (taking its kilograms from the stock); too early or too late, it gets
//! away. Either way the cast is over.
//!
//! Invariants: core state (`Fisheries::casts`, saved), edited only through actions; the bite depends on the seed,
//! the player, the tick and the stock, never on the local hands. The hands draw the bobber and its dip from
//! [`Fisheries::cast`]. To tune: the constants.

use crate::block::WATER;
use crate::daytime::DAY_TICKS;
use crate::item::{ItemId, FISHING_ROD, OILY_FISH, WHITE_FISH};
use crate::math::{hash2, IVec3};
use crate::sim::{PlayerId, Sim, SimEvent};

use super::{Fisheries, Ground, OILY};

/// Shortest wait for a bite on a full ground, and how much longer it may randomly be (ticks).
pub const BITE_MIN_TICKS: u64 = 4 * 60;
const BITE_SPREAD_TICKS: u64 = 6 * 60;
/// How long the bobber stays under: reeling in then lands the fish.
pub const BITE_TICKS: u64 = 72;
/// The longest wait for a bite; a ground fished so far down that it would take longer gives none.
const MAX_WAIT_TICKS: u64 = 90 * 60;
/// Kilograms a whole fish takes from its ground's stock: a cod, a big herring (rounded up to the stock's whole kg).
pub(crate) const WHITE_FISH_KG: u32 = 3;
pub(crate) const OILY_FISH_KG: u32 = 1;

/// What a rod catches: whole fish (towns order them once caught, `settlements/orders.rs`).
pub const CAUGHT: [ItemId; 2] = [WHITE_FISH, OILY_FISH];

/// A player's line in the water: where the bobber floats and the tick a fish bites (`None`: nothing will).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Cast {
    pub pos: IVec3,
    pub bite: Option<u64>,
}

/// The whole fish a ground gives, and the kilograms it takes from the stock.
pub(crate) fn catch_of(ground: &Ground) -> (ItemId, u32) {
    if ground.kind == OILY {
        (OILY_FISH, OILY_FISH_KG)
    } else {
        (WHITE_FISH, WHITE_FISH_KG)
    }
}

impl Fisheries {
    /// `player`'s cast, if their line is in the water.
    pub fn cast(&self, player: PlayerId) -> Option<Cast> {
        self.casts.get(&player.0).copied()
    }
}

impl Sim {
    /// `Action::CastRod`: a bobber from the rod in `slot` onto the water at `pos` (a recast moves it). Nothing when the
    /// slot holds no rod or `pos` is not water.
    pub(crate) fn cast_rod(&mut self, player: PlayerId, pos: IVec3, slot: u8) {
        let held = self.player(player).and_then(|c| c.inventory.slots.get(usize::from(slot))).copied();
        if !held.is_some_and(|s| !s.is_empty() && s.item == FISHING_ROD)
            || self.world.block_anywhere_or_generate(pos) != WATER
        {
            return;
        }
        let gen = self.world.generator();
        let bite = self.fish.ground_at(gen, pos.x, pos.z).and_then(|g| {
            let today = (self.tick / DAY_TICKS) as u32;
            let share = (self.fish.stock_kg(&g, today) * 1000 / g.k_kg.max(1)).max(1);
            let roll =
                hash2(gen.seed() ^ 0x0B0B_B1E5 ^ u32::from(player.0), self.tick as i32, (self.tick >> 32) as i32);
            let wait = (BITE_MIN_TICKS + u64::from(roll) % BITE_SPREAD_TICKS) * 1000 / share;
            (wait <= MAX_WAIT_TICKS).then_some(self.tick + wait)
        });
        self.fish.casts.insert(player.0, Cast { pos, bite });
    }

    /// `Action::ReelRod`: takes the line out of the water, with a fish on it if one is biting now.
    pub(crate) fn reel_rod(&mut self, player: PlayerId) {
        let Some(cast) = self.fish.casts.remove(&player.0) else { return };
        if !cast.bite.is_some_and(|b| (b..=b + BITE_TICKS).contains(&self.tick)) {
            return;
        }
        let gen = self.world.generator();
        let Some(ground) = self.fish.ground_at(gen, cast.pos.x, cast.pos.z) else { return };
        let (item, kg) = catch_of(&ground);
        self.fish.take_kg(&ground, (self.tick / DAY_TICKS) as u32, kg);
        self.settlements.made.insert(item);
        let Some(core) = self.players.get_mut(usize::from(player.0)).and_then(Option::as_mut) else { return };
        if core.inventory.add(item, 1) == 0 {
            self.codex.record(item);
            self.events.push(SimEvent::Gained { player, item, count: 1 });
        } else {
            self.events.push(SimEvent::Thrown { player, item, count: 1 });
        }
    }
}

#[cfg(test)]
mod tests;

//! The local hands' side of the Fishing Platform (`FISH-NET`, presentation only). Placing: it is aimed at the water's
//! surface instead of a block's face ([`Game::platform_anchor`], which `footprint_preview.rs` and `ghost_mode.rs` ask),
//! and [`Game::platform_fault`] says why it can't stand there. Standing: its readout is the card of the ground it
//! fishes ([`Game::platform_card`], the shape is `food/card.rs`), with what the platform is doing as its state.
//!
//! Invariants: reads loaded chunks only and never touches the core, which checks the place again
//! (`action/multiblock.rs`, the same `platform_fault` of the factory).

use crate::block::{self, BlockId, FISHING_PLATFORM};
use crate::daytime::DAY_TICKS;
use crate::factory::{hud_keys, platform_fault, PLATFORM_KW};
use crate::fish::card::ground_card;
use crate::fish::haul::day_catch;
use crate::math::IVec3;
use crate::Game;

const UP: IVec3 = IVec3::new(0, 1, 0);

impl Game {
    /// Where a platform in hand would stand: on the water looked at (`None`: another item, or no water in reach).
    pub(crate) fn platform_anchor(&self) -> Option<IVec3> {
        let stack = self.inventory().selected_stack();
        let held = !stack.is_empty() && stack.item.places() == Some(FISHING_PLATFORM);
        held.then(|| self.water_aimed(self.reach())).flatten().map(|water| water + UP)
    }

    /// Why `block` (a platform) can't stand on `cells`, its anchor first (`None`: it can, or it is something else).
    pub(crate) fn platform_fault(&self, block: BlockId, cells: impl Iterator<Item = IVec3>) -> Option<&'static str> {
        if block != FISHING_PLATFORM {
            return None;
        }
        let cells: Vec<IVec3> = cells.collect();
        let (anchor, world) = (cells[0], &self.sim.world);
        let under = cells.iter().filter(|c| c.y == anchor.y).map(|&c| world.get_block(c - UP));
        platform_fault(under, self.sim.fish.ground_at(world.generator(), anchor.x, anchor.z).is_some())
    }

    /// The placing card of a platform: the ground it would fish, or why it can't stand there. `None` for anything else,
    /// and when only a cell in the way stops it (`footprint_label` counts those).
    pub(crate) fn platform_label(&self, block: BlockId, cells: &[(IVec3, bool)]) -> Option<String> {
        if block != FISHING_PLATFORM {
            return None;
        }
        let name = block::def(block).name;
        if let Some(why) = self.platform_fault(block, cells.iter().map(|c| c.0)) {
            return Some(format!("{name}\n{why}\n{}", hud_keys(&[("R", "Turn")])));
        }
        if cells.iter().any(|c| c.1) {
            return None;
        }
        let at = cells[0].0;
        let ground = self.sim.fish.ground_at(self.sim.world.generator(), at.x, at.z)?;
        let stock = self.sim.fish.stock_kg(&ground, (self.sim.tick / DAY_TICKS) as u32);
        let mut card = ground_card(&ground, stock);
        card.yields = vec![day_catch(&ground, stock)];
        card.detail.clear();
        Some(format!("{name}\n{}\n{}", card.render(false), hud_keys(&[("RMB", "Build"), ("R", "Turn")])))
    }

    /// The card of the platform with a cell at `pos`: its ground's, its own state and what it lands in a day.
    pub(crate) fn platform_card(&self, pos: IVec3) -> Option<String> {
        let (at, state, tone) = self.sim.factory.platform_at(pos)?;
        let ground = self.sim.fish.ground_at(self.sim.world.generator(), at.x, at.z)?;
        let stock = self.sim.fish.stock_kg(&ground, (self.sim.tick / DAY_TICKS) as u32);
        let mut card = ground_card(&ground, stock);
        (card.state, card.tone) = (state.to_string(), tone);
        card.yields = vec![day_catch(&ground, stock)];
        card.detail.push(format!("{PLATFORM_KW} kW while fishing"));
        Some(card.render(self.body().input.crouch))
    }
}

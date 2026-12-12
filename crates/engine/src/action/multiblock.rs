//! Placing and breaking multi-block machines in the core (`factory/footprint/`). Placing needs every
//! cell free (air or water), a town depot a site that fits a town (`settlements/`, which it founds), an elevator
//! anchor a grown town near (`elevator/`, which it stands up), and a fishing platform the sea over a ground under it;
//! the anchor gets the machine's block and the other cells `MACHINE_PART`.
//! Breaking any cell breaks the machine: `dismantle` works on its anchor (drops, contents) and
//! `clear_parts` empties the other cells.

use crate::block::{self, BlockId, ELEVATOR_ANCHOR, FISHING_PLATFORM, MACHINE_PART, TOWN_DEPOT};
use crate::factory::footprint::{self, Footprint};
use crate::factory::{platform_fault, tiers};
use crate::item::ItemId;
use crate::math::IVec3;
use crate::sim::{PlayerId, Sim, SimEvent};

impl Sim {
    /// Places `placed`, a machine with footprint `fp` built from `item`, anchored at `pos` and facing
    /// `facing`, if every cell is free. Takes nothing from anyone (`put_block`); false when nothing was placed.
    pub(super) fn put_footprint(
        &mut self,
        player: PlayerId,
        pos: IVec3,
        item: ItemId,
        (placed, fp): (BlockId, &Footprint),
        facing: u8,
    ) -> bool {
        let cells = fp.cells(pos, footprint::layout_dir(placed, facing));
        let world = &mut self.world;
        if footprint::blocked(placed, &cells, |c| Some(world.block_anywhere_or_generate(c))).contains(&true) {
            return false;
        }
        if placed == FISHING_PLATFORM && !self.platform_stands(&cells) {
            return false;
        }
        // A depot founds a town, so it stands only where one fits.
        let town = (placed == TOWN_DEPOT).then(|| self.settlements.site(self.world.generator(), pos));
        if let Some(kind) = town {
            let Ok(kind) = kind else { return false };
            self.settlements.found(pos, kind, self.tick);
        }
        // The world's one elevator stands by a grown town.
        if placed == ELEVATOR_ANCHOR {
            let Ok(town) = self.elevator_site(pos) else { return false };
            self.place_elevator(pos, town);
        }
        let wettable = block::waterloggable(placed);
        for (i, &c) in cells.iter().enumerate() {
            let old = self.world.block_anywhere_or_generate(c);
            self.world.set_block_anywhere(c, if i == 0 { placed } else { MACHINE_PART });
            if wettable {
                let wet = block::wet_of(old);
                if wet != 0 {
                    self.world.set_wet_anywhere(c, wet);
                }
            }
            self.block_changed(c, old);
        }
        let tier = tiers::placed_by(item).map_or(0, |(_, t)| t);
        self.factory.place(&mut self.world, placed, pos, facing, pos, tier);
        self.events.push(SimEvent::BlockPlaced { player, pos, block: placed });
        true
    }

    /// Whether a fishing platform may stand on `cells`, its anchor first (`factory/process/fishing.rs`).
    fn platform_stands(&mut self, cells: &[IVec3]) -> bool {
        let (anchor, world) = (cells[0], &mut self.world);
        let foot = cells.iter().filter(|c| c.y == anchor.y);
        let under: Vec<_> = foot.map(|c| Some(world.block_anywhere_or_generate(*c - IVec3::new(0, 1, 0)))).collect();
        let ground = self.fish.ground_at(self.world.generator(), anchor.x, anchor.z);
        platform_fault(under, ground.is_some()).is_none()
    }

    /// Empties every cell but the anchor of the multi-block machine anchored at `anchor`, restoring any waterlog liquid.
    pub(super) fn clear_parts(&mut self, anchor: IVec3) {
        let Some((_, _, cells)) = self.factory.footprint_at(anchor) else { return };
        for c in cells.into_iter().skip(1) {
            if self.world.block_anywhere_or_generate(c) == MACHINE_PART {
                let old_wet = self.world.wet_anywhere(c);
                if self.world.set_block_anywhere(c, block::block_of_wet(old_wet)) {
                    self.block_changed(c, MACHINE_PART);
                }
            }
        }
    }
}

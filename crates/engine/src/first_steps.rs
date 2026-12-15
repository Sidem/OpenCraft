//! The first-steps guide around the tips and tracked quest: where the maps' goal mark stands (the starter patch the
//! opening or active/pinned quest sends the player to), which recipe the build menu makes glow, and the copper patch
//! while the Go electric tip shows. Presentation: lives on `Game`, reads the core, never saved.
//!
//! Invariants: the opening takes priority until `Step::Done`; after the opening, the active or pinned quest drives
//! `guide_goal` and `guide_craft_item` so HUD, map destination, and build menu always agree.

use crate::block::{BlockId, COAL_MINER, COAL_ORE, COPPER_ORE, IRON_ORE};
use crate::hints::GO_ELECTRIC;
use crate::item::ItemId;
use crate::math::IVec3;
use crate::opening::{miners_on, Step};
use crate::quests::{evaluate_quest, guide_craft_for_quest, quest_goal_for};
use crate::worldgen::compass;
use crate::Game;

impl Game {
    /// The destination the guide sends the player to now: its cell and marker block/ore.
    pub(crate) fn guide_goal(&self) -> Option<(IVec3, BlockId)> {
        let o = self.sim.opening;
        match self.opening_now() {
            Step::PlaceCoal => o.and_then(|o| o.coal).map(|p| (p, COAL_ORE)),
            Step::PlaceIron => o.and_then(|o| o.iron).map(|p| (p, IRON_ORE)),
            Step::Done => {
                if !self.is_creative() {
                    if let Some(qid) = self.active_quest_id() {
                        let ctx = self.quest_ctx();
                        if let Some(snap) = evaluate_quest(qid, &ctx) {
                            if !snap.done {
                                if let Some(goal) = quest_goal_for(qid, &ctx, &snap.pipelines) {
                                    return Some(goal);
                                }
                            }
                        }
                    }
                }
                self.copper_goal().map(|p| (p, COPPER_ORE))
            }
            _ => None,
        }
    }

    /// The item the build menu makes glow (its tab and tile): Burner Miner during opening, then the next craftable
    /// item for the active/pinned quest (Coal Generator, Power Pole, Miner Mk1, Lab, Scanner, Quarry, Torch).
    pub(crate) fn guide_craft_item(&self) -> Option<ItemId> {
        match self.opening_now() {
            Step::Craft | Step::CraftIron => {
                (self.inventory().count(COAL_MINER.into()) == 0).then_some(COAL_MINER.into())
            }
            Step::Done => {
                if !self.is_creative() {
                    if let Some(qid) = self.active_quest_id() {
                        let ctx = self.quest_ctx();
                        if let Some(item) = guide_craft_for_quest(qid, &ctx) {
                            return Some(item);
                        }
                    }
                }
                (self.copper_goal().is_some() && self.inventory().count(COAL_MINER.into()) == 0)
                    .then_some(COAL_MINER.into())
            }
            _ => None,
        }
    }

    /// The copper patch for the Go electric tip, while it is the next tip and no miner digs copper yet.
    pub(crate) fn copper_goal(&self) -> Option<IVec3> {
        let f = &self.sim.factory;
        let wanted = !self.is_creative()
            && self.opening_now() == Step::Done
            && self.hint_progress() as usize == GO_ELECTRIC
            && miners_on(f, COPPER_ORE).is_none()
            && f.electric_miners() == 0;
        if !wanted {
            return None;
        }
        self.starter_copper_patch()
    }

    /// Active quest id: explicit HUD pin/track if set, else the recommended main quest.
    pub(crate) fn active_quest_id(&self) -> Option<usize> {
        if let Some(id) = self.tracked_quest {
            return Some(id);
        }
        let rec = self.quest_recommended();
        (rec >= 0).then_some(rec as usize)
    }

    /// " It lies about 40 blocks north-east of you." for a cell to walk to.
    pub(crate) fn bearing(&self, cell: IVec3) -> String {
        let eye = self.body().eye();
        let (dx, dz) = (cell.x - eye.x.floor() as i32, cell.z - eye.z.floor() as i32);
        let far = ((dx * dx + dz * dz) as f64).sqrt() as i32;
        format!(" It lies about {far} blocks {} of you.", compass(dx, dz))
    }
}

#[cfg(test)]
mod tests;

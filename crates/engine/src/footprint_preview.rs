//! Placing a multi-block machine (the local player's, presentation only): while one is held and aimed
//! at a face, `footprint_ghost` is where it would stand, each cell marked free or in the way (the host
//! outlines the footprint amber and the cells in the way red: `api/hud.rs`), `footprint_label` names it
//! and says what stops it (a long-distance pole's also says what it would link to: `power_tools/long_pole.rs`; a town
//! depot's what town it would found: `town_preview.rs`),
//! and R turns it (`turn_placement`, shared with the quarry). Reads loaded chunks only; never touches the core
//! (placing is `Action::PlaceBlock`, checked again there).

use crate::block::{self, BlockId};
use crate::factory::footprint::{self, Footprint};
use crate::math::{IVec3, Vec3};
use crate::physics::Aabb;
use crate::Game;

/// Where a held machine would go: its block, anchor, facing, and every cell with whether it is in the way.
pub(crate) type Ghost = (BlockId, IVec3, u8, Vec<(IVec3, bool)>);

impl Game {
    /// The block and footprint of the multi-block or ported machine in the selected slot.
    pub(crate) fn held_footprint(&self) -> Option<(BlockId, &'static Footprint)> {
        let stack = self.inventory().selected_stack();
        let block = stack.item.places().filter(|_| !stack.is_empty())?;
        let fp = footprint::of(block).or_else(|| footprint::ported(block))?;
        Some((block, fp))
    }

    /// Where the held multi-block machine would stand if placed now (its anchor against the aimed face).
    /// A cell is in the way if it isn't air or water, or the player stands in it.
    pub(crate) fn footprint_ghost(&self) -> Option<Ghost> {
        let (block, fp) = self.held_footprint()?;
        // A fishing platform goes on the water looked at (`net_preview.rs`), anything else against a block's face.
        let anchor = self.platform_anchor().or_else(|| {
            let hit = self.target.filter(|h| h.normal != IVec3::ZERO)?;
            Some(hit.block + hit.normal)
        })?;
        let dir = footprint::layout_dir(block, self.placing_facing());
        let cells = fp.cells(anchor, dir);
        let body = self.body().aabb();
        let in_body =
            |c: IVec3| Aabb { min: c.as_vec3(), max: c.as_vec3() + Vec3::new(1.0, 1.0, 1.0) }.intersects(&body);
        let blocked = footprint::blocked(block, &cells, |c| self.sim.world.get_block(c));
        let fault = self.platform_fault(block, cells.iter().copied()).is_some();
        let marked = cells.iter().zip(blocked).map(|(&c, b)| (c, fault || b || in_body(c))).collect();
        Some((block, anchor, dir, marked))
    }

    /// Multi-block placement card: title, footprint/ports/town status, and control chips ("" when not placing one).
    pub(crate) fn footprint_label(&self) -> String {
        let Some((block, _, _, cells)) = self.footprint_ghost() else { return String::new() };
        let [w, d, h] = footprint::of(block).map_or([1; 3], |f| f.size);
        let n = cells.iter().filter(|c| c.1).count();
        let name = block::def(block).name;
        // A long-distance pole has no facing; what it would link to says more than its size.
        let link = self.long_pole_line(n);
        if !link.is_empty() {
            return format!("{name}\n{link}");
        }
        if let Some(text) = self.platform_label(block, &cells) {
            return text;
        }
        let all_water = n > 0
            && !block::waterloggable(block)
            && cells
                .iter()
                .filter(|c| c.1)
                .all(|&(c, _)| self.sim.world.get_block(c).is_some_and(|b| block::LIQUID[b as usize]));
        let blocked = match n {
            0 => String::new(),
            _ if all_water => " · cannot place underwater (red)".to_string(),
            1 => " · 1 cell in the way (red)".to_string(),
            _ => format!(" · {n} cells in the way (red)"),
        };
        let keys = match (n == 0, block == block::LONG_POLE) {
            (true, false) => crate::factory::hud_keys(&[("RMB", "Build"), ("R", "Turn")]),
            (true, true) => crate::factory::hud_keys(&[("RMB", "Build")]),
            (false, false) => crate::factory::hud_keys(&[("R", "Turn")]),
            (false, true) => String::new(),
        };
        // A depot says what town it founds, or why none fits (`town_preview.rs`).
        match self.depot_line() {
            Some((why, false)) => format!("{name}\n{why}"),
            Some((town, true)) => format!("{name}\n{town}{blocked}\n{keys}"),
            None => match self.ports_line(block) {
                ports if ports.is_empty() => format!("{name}\n{w}×{d}×{h}{blocked}\n{keys}"),
                // Where items go in and come out, as the player sees it (`port_view.rs`).
                ports => format!("{name}\n{ports}\n{w}×{d}×{h}{blocked}\n{keys}"),
            },
        }
    }
}

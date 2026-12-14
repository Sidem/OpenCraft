//! The quarry console (`web/src/ui/quarry.ts`, its bird's-eye view `ui/quarry-view.ts`): the box's size and depth, how
//! far it got, what it uncovered, the view (`quarry_view.rs`), and the choices, which queue `Action::SetQuarry` for
//! the local player.

use wasm_bindgen::prelude::*;

use crate::action::Action;
use crate::factory;
use crate::math::IVec3;
use crate::{Game, TICK_RATE};

#[wasm_bindgen]
impl Game {
    /// The quarry console's figures, or empty if there is no quarry there: `[width, depth (layers below it, or above
    /// for Hillside), 1 if paused, layer being dug, layers, blocks dug, blocks left (in loaded ground), deepest depth
    /// for current mode, box top y, box bottom y, speed in thousandths, blocks a minute at full power, kW, tier (0 =
    /// Mk1), items held, output slots used, output slots, mode (0 Shaft, 1 Terraced, 2 Ramp, 3 Hillside), max downward
    /// depth, max hillside height]`.
    pub fn quarry_panel(&self, x: i32, y: i32, z: i32) -> Vec<u32> {
        let Some(q) = self.sim.factory.quarry(IVec3::new(x, y, z)) else { return Vec::new() };
        let dig = q.dig_box();
        let (left, _) = factory::survey(&dig, q.next, &self.sim.world);
        let (layer, layers) = q.layer();
        let held = q.out.slots.iter().map(|s| s.count).sum::<u32>();
        let used = q.out.slots.iter().filter(|s| !s.is_empty()).count() as u32;
        let mut v = vec![u32::from(q.width), u32::from(q.depth), u32::from(q.paused), layer, layers, q.dug, left];
        v.extend([u32::from(factory::max_depth_for(y, q.mode)), dig.top.max(0) as u32, dig.bottom.max(0) as u32]);
        v.extend([q.speed, TICK_RATE * 60 / q.stats().dig_ticks, q.stats().power, u32::from(q.tier)]);
        v.extend([
            held,
            used,
            q.out.slots.len() as u32,
            u32::from(q.mode as u8),
            u32::from(factory::max_depth_for(y, factory::QuarryMode::Shaft)),
            u32::from(factory::max_depth_for(y, factory::QuarryMode::Hillside)),
        ]);
        v
    }

    /// The tone of the quarry's state for the console's pill: "ok", "warn", "err" or "off" (empty if none there).
    pub fn quarry_tone(&self, x: i32, y: i32, z: i32) -> String {
        self.sim.factory.quarry(IVec3::new(x, y, z)).map_or_else(String::new, |q| q.tone().to_string())
    }

    /// The deposits the quarry uncovered, `[ore block, tier, y]` each (`deposit_label` names them).
    pub fn quarry_found(&self, x: i32, y: i32, z: i32) -> Vec<i32> {
        let Some(q) = self.sim.factory.quarry(IVec3::new(x, y, z)) else { return Vec::new() };
        q.found.iter().flat_map(|(k, y)| [i32::from(k.ore), k.tier as i32, *y]).collect()
    }

    /// The ground round the quarry from above, for the console (`quarry_view.rs` has the layout); empty if none there.
    pub fn quarry_view(&self, x: i32, y: i32, z: i32) -> Vec<u8> {
        self.quarry_view_at(IVec3::new(x, y, z))
    }

    /// The quarry's box as `[x0, y0, z0, x1, y1, z1, 0]` (lowest and highest cells, amber: `placement_box`);
    /// empty if none there.
    pub fn quarry_box(&self, x: i32, y: i32, z: i32) -> Vec<i32> {
        self.sim.factory.quarry(IVec3::new(x, y, z)).map_or_else(Vec::new, |q| {
            let (lo, hi) = q.dig_box().bounds();
            vec![lo.x, lo.y, lo.z, hi.x, hi.y, hi.z, 0]
        })
    }

    /// The box widths a quarry takes: `[narrowest, widest]` (odd widths between).
    pub fn quarry_widths(&self) -> Vec<u32> {
        vec![u32::from(factory::MIN_WIDTH), u32::from(factory::MAX_WIDTH)]
    }

    /// Sets the quarry's box (odd `width`, `depth` in layers, excavation `mode`: 0 Shaft, 1 Terraced, 2 Haul ramp,
    /// 3 Hillside) and pause (next tick; a new box or mode starts over from its top).
    #[allow(clippy::too_many_arguments)]
    pub fn set_quarry(&mut self, x: i32, y: i32, z: i32, width: u8, depth: u8, paused: bool, mode: u8) {
        self.act(Action::SetQuarry { pos: IVec3::new(x, y, z), width, depth, paused, mode });
    }
}

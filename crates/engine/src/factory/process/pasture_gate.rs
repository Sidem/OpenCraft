//! Pasture Gate processor (`FARM-STOCK`, `block::PASTURE_GATE`): 1×1×1 unpowered timber gate-post anchoring a fenced
//! livestock grazing pen (`crates/engine/src/stock/`). Accepts starter livestock crates & feed in `input`, delivers
//! milk / eggs / wool / surplus crates out `out`, and delivers Farmyard Manure out `side`.

use crate::block::{tex, PASTURE_GATE};
use crate::item::{self, ItemId};
use crate::sim::SimEvent;
use crate::stock::{feed_value_tenths, species_of_crate, species_of_pair, Stock};
use crate::weather::Atmosphere;
use crate::world::World;

use super::super::footprint::SINGLE;
use super::model::{part, Look, Part};
use super::specs::{Energy, Pick, ProcessSpec, ProcessTier};
use super::{Processor, Status};

/// 1×1×1 mechanical Pasture Gate & feed trough (`block::PASTURE_GATE`, 0 kW).
pub(super) const PASTURE_GATE_SPEC: ProcessSpec = ProcessSpec {
    block: PASTURE_GATE,
    categories: &[],
    pick: Pick::Pasture,
    buffers: [2, 0, 2],
    side: 1,
    tiers: &[ProcessTier { energy: Energy::Recipe, speed: 1000, fuel: 0, power: 0 }],
    footprint: SINGLE,
    verb: "Grazing",
    products: "milk, eggs, wool, crates & manure",
    waiting: "Enclose grass with Wood Fence & add starter crate",
    map_colour: 0x84cc16,
    compute: 0,
    parts: &PASTURE_GATE_PARTS,
};

/// Bespoke 1×1×1 Pasture Gate 3D model (zero coplanar faces): concrete threshold, twin heavy log posts,
/// cross-braced timber gate frame, brass latch hardware, and front wooden feed trough, with grain in it while there is feed.
const PASTURE_GATE_PARTS: [Part; 14] = [
    part([0.0, -0.45, 0.0], [0.92, 0.10, 0.78], Look::Tex([tex::CONCRETE; 3])),
    part([-0.36, 0.02, -0.06], [0.14, 0.84, 0.14], Look::Tex([tex::LOG_TOP, tex::LOG_SIDE, tex::LOG_TOP])),
    part([0.36, 0.02, -0.06], [0.14, 0.84, 0.14], Look::Tex([tex::LOG_TOP, tex::LOG_SIDE, tex::LOG_TOP])),
    part([0.0, 0.40, -0.06], [0.88, 0.10, 0.12], Look::Tex([tex::PLANKS; 3])),
    part([0.0, 0.20, -0.06], [0.60, 0.09, 0.08], Look::Tex([tex::PLANKS; 3])),
    part([0.0, -0.19, -0.06], [0.60, 0.09, 0.08], Look::Tex([tex::PLANKS; 3])),
    // The fence's two rails meet the posts: at its heights, on its line.
    part([-0.46, 0.20, 0.0], [0.08, 0.12, 0.09], Look::Tex([tex::PLANKS; 3])),
    part([-0.46, -0.19, 0.0], [0.08, 0.12, 0.09], Look::Tex([tex::PLANKS; 3])),
    part([0.46, 0.20, 0.0], [0.08, 0.12, 0.09], Look::Tex([tex::PLANKS; 3])),
    part([0.46, -0.19, 0.0], [0.08, 0.12, 0.09], Look::Tex([tex::PLANKS; 3])),
    part([0.20, 0.20, 0.02], [0.10, 0.10, 0.05], Look::Tex([tex::MAT_BRASS; 3])),
    part([0.0, -0.32, 0.24], [0.58, 0.16, 0.26], Look::Tex([tex::PLANKS; 3])),
    part([0.0, -0.22, 0.24], [0.48, 0.05, 0.18], Look::Feed),
    part([-0.36, 0.34, 0.04], [0.08, 0.08, 0.04], Look::Lamp),
];

impl Processor {
    /// Steps a Pasture Gate: maintains its enclosed pen, ingests livestock crates & feed, steps autonomous NN agents,
    /// and pushes renewable products & manure into the output buffers.
    pub(crate) fn step_pasture_gate(
        &mut self,
        world: &mut World,
        stock: &mut Stock,
        atmosphere: &Atmosphere,
        tick: u64,
        events: &mut Vec<SimEvent>,
    ) {
        if self.spec.pick != Pick::Pasture {
            return;
        }
        let pen = stock.ensure_pen(world, self.pos, tick);

        // 1. Ingest any starter breeding pairs, surplus transport crates, or feed items waiting in the gate's input.
        for slot in 0..self.input.slots.len() {
            let stack = self.input.slots[slot];
            if stack.is_empty() {
                continue;
            }
            if let Some(sp) = species_of_pair(stack.item) {
                if pen.stock_from_pair(sp) {
                    self.input.remove(stack.item, 1);
                    events.push(SimEvent::Consumed { item: stack.item, count: 1 });
                }
            } else if let Some(sp) = species_of_crate(stack.item) {
                if pen.stock_from_crate(sp) {
                    self.input.remove(stack.item, 1);
                    events.push(SimEvent::Consumed { item: stack.item, count: 1 });
                }
            } else {
                let dm = feed_value_tenths(stack.item);
                if dm > 0 && pen.add_feed(dm) {
                    self.input.remove(stack.item, 1);
                    events.push(SimEvent::Consumed { item: stack.item, count: 1 });
                }
            }
        }

        // 2. Step the pen's autonomous neural-net livestock and collect daily yields.
        let can_pack = pen.species.is_some_and(|s| self.out.space_for(s.spec().crate_item) > 0);
        let out = pen.step(world, atmosphere, tick, can_pack);
        if out.crate_item != ItemId::NONE && out.crate_count > 0 {
            let added = out.crate_count - self.out.add(out.crate_item, out.crate_count);
            if added > 0 {
                events.push(SimEvent::Produced { item: out.crate_item, count: added });
            }
        }
        if out.main_item != ItemId::NONE && out.main_count > 0 {
            let added = out.main_count - self.out.add(out.main_item, out.main_count);
            pen.product_milli = pen.product_milli.saturating_add((out.main_count - added) * 1000);
            if added > 0 {
                events.push(SimEvent::Produced { item: out.main_item, count: added });
            }
        }
        if out.manure_count > 0 {
            let added = out.manure_count - self.side.add(item::MANURE, out.manure_count);
            pen.manure_milli = pen.manure_milli.saturating_add((out.manure_count - added) * 1000);
            if added > 0 {
                events.push(SimEvent::Produced { item: item::MANURE, count: added });
            }
        }

        // The gate has no batches: its progress says whether the trough has feed in it (`Look::Feed`).
        self.progress = u32::from(pen.trough_dm_tenths > 0);
        self.status = if !pen.enclosed || pen.animals.is_empty() { Status::NoInput } else { Status::Working };
    }

    /// Status line for HUD readout (`None` for other processors).
    pub(super) fn pasture_gate_text(&self) -> Option<String> {
        if self.spec.pick != Pick::Pasture {
            return None;
        }
        Some(match self.status {
            Status::Working => "Mixed output · filter produce, crates and manure on the belt".to_string(),
            _ => "Fence grass around this gate · trade stone and logs for a pair at a Harbour".to_string(),
        })
    }
}

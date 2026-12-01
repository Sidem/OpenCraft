//! Speedrunning milestone timestamps (deterministic core state, saved from `SAVE_VERSION` 102):
//! records the exact simulation tick (`Sim::tick`) when each progression milestone is first reached in this world.
//!
//! Invariants: timestamps are monotonic (once recorded as `Some(tick)`, never cleared or overwritten); `write_state`
//! writes only reached entries in ascending index order (1 byte when empty) so saves stay tiny and co-op peers share
//! the exact same state hash. Never depends on wall-clock time or loaded chunks.
//! To add a milestone: append a row to `MILESTONES` (never reorder or remove existing ids).

use crate::block::{
    BlockId, COAL_MINER, DIESEL_GENERATOR, ELEVATOR_ANCHOR, GAS_TURBINE, GENERATOR, IRON_ORE, LAUNCH_SITE, MINER,
    MINER_MK2, REACTOR, SOLAR_PANEL, TOWN_DEPOT, TURBINE, WATER_WHEEL,
};
use crate::bytes::{ByteReader, ByteWriter};
use crate::codex::data::ALL_ORES;
use crate::item::{
    ItemId, ALUMINIUM_INGOT, BLUE_PACK, CIRCUIT, CRUDE_BARREL, FUEL_CELL, GOLD_PACK, GREEN_PACK, IRON_INGOT, PLASTIC,
    PROCESSOR, RED_PACK, STEEL_INGOT, VIOLET_PACK,
};
use crate::sim::SimEvent;

/// Condition that first triggers a speedrun milestone.
pub enum Trigger {
    /// Any one of these items produced, crafted, gained or launched.
    AnyItem(&'static [ItemId]),
    /// This exact item produced, crafted, gained or launched.
    Item(ItemId),
    /// Any one of these blocks placed in the world.
    AnyBlock(&'static [BlockId]),
    /// First rocket launched into orbit.
    Launch,
    /// Space Elevator phase 1 completed (all sections built).
    ElevatorDone,
}

pub struct MilestoneDef {
    pub id: &'static str,
    pub name: &'static str,
    pub group: &'static str,
    pub icon: ItemId,
    pub trigger: Trigger,
}

const MINER_BLOCKS: &[BlockId] = &[MINER, COAL_MINER, MINER_MK2];
const POWER_BLOCKS: &[BlockId] =
    &[GENERATOR, SOLAR_PANEL, WATER_WHEEL, TURBINE, DIESEL_GENERATOR, GAS_TURBINE, REACTOR];

/// Progression milestones in natural play order. Append only: saves store the index.
pub const MILESTONES: &[MilestoneDef] = &[
    MilestoneDef {
        id: "first_ore",
        name: "First Ore",
        group: "early",
        icon: ItemId::block(IRON_ORE),
        trigger: Trigger::AnyItem(ALL_ORES),
    },
    MilestoneDef {
        id: "iron_ingot",
        name: "Iron Ingot",
        group: "early",
        icon: IRON_INGOT,
        trigger: Trigger::Item(IRON_INGOT),
    },
    MilestoneDef {
        id: "first_miner",
        name: "First Miner",
        group: "early",
        icon: ItemId::block(MINER),
        trigger: Trigger::AnyBlock(MINER_BLOCKS),
    },
    MilestoneDef {
        id: "first_power",
        name: "First Power",
        group: "early",
        icon: ItemId::block(GENERATOR),
        trigger: Trigger::AnyBlock(POWER_BLOCKS),
    },
    MilestoneDef {
        id: "white_science",
        name: "White Science",
        group: "science",
        icon: RED_PACK,
        trigger: Trigger::Item(RED_PACK),
    },
    MilestoneDef {
        id: "green_science",
        name: "Green Science",
        group: "science",
        icon: GREEN_PACK,
        trigger: Trigger::Item(GREEN_PACK),
    },
    MilestoneDef {
        id: "steel",
        name: "Steel Ingot",
        group: "industry",
        icon: STEEL_INGOT,
        trigger: Trigger::Item(STEEL_INGOT),
    },
    MilestoneDef {
        id: "blue_science",
        name: "Blue Science",
        group: "science",
        icon: BLUE_PACK,
        trigger: Trigger::Item(BLUE_PACK),
    },
    MilestoneDef { id: "circuit", name: "Circuit", group: "industry", icon: CIRCUIT, trigger: Trigger::Item(CIRCUIT) },
    MilestoneDef {
        id: "crude_oil",
        name: "Crude Oil",
        group: "industry",
        icon: CRUDE_BARREL,
        trigger: Trigger::Item(CRUDE_BARREL),
    },
    MilestoneDef { id: "plastic", name: "Plastic", group: "industry", icon: PLASTIC, trigger: Trigger::Item(PLASTIC) },
    MilestoneDef {
        id: "aluminium",
        name: "Aluminium",
        group: "industry",
        icon: ALUMINIUM_INGOT,
        trigger: Trigger::Item(ALUMINIUM_INGOT),
    },
    MilestoneDef {
        id: "purple_science",
        name: "Purple Science",
        group: "science",
        icon: VIOLET_PACK,
        trigger: Trigger::Item(VIOLET_PACK),
    },
    MilestoneDef {
        id: "first_town",
        name: "First Town",
        group: "world",
        icon: ItemId::block(TOWN_DEPOT),
        trigger: Trigger::AnyBlock(&[TOWN_DEPOT]),
    },
    MilestoneDef {
        id: "uranium_fuel",
        name: "Nuclear Fuel",
        group: "late",
        icon: FUEL_CELL,
        trigger: Trigger::Item(FUEL_CELL),
    },
    MilestoneDef {
        id: "processor",
        name: "Processor",
        group: "late",
        icon: PROCESSOR,
        trigger: Trigger::Item(PROCESSOR),
    },
    MilestoneDef {
        id: "gold_science",
        name: "Gold Science",
        group: "science",
        icon: GOLD_PACK,
        trigger: Trigger::Item(GOLD_PACK),
    },
    MilestoneDef {
        id: "first_rocket",
        name: "First Rocket",
        group: "science",
        icon: ItemId::block(LAUNCH_SITE),
        trigger: Trigger::Launch,
    },
    MilestoneDef {
        id: "space_elevator",
        name: "Space Elevator",
        group: "late",
        icon: ItemId::block(ELEVATOR_ANCHOR),
        trigger: Trigger::AnyBlock(&[ELEVATOR_ANCHOR]),
    },
    MilestoneDef {
        id: "elevator_complete",
        name: "Elevator Complete",
        group: "late",
        icon: ItemId::block(ELEVATOR_ANCHOR),
        trigger: Trigger::ElevatorDone,
    },
];

pub const COUNT: usize = MILESTONES.len();

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Milestones {
    times: [Option<u64>; COUNT],
}

impl Default for Milestones {
    fn default() -> Self {
        Self { times: [None; COUNT] }
    }
}

impl Milestones {
    /// Tick when milestone `index` was first reached, or `None` if not yet reached.
    #[inline]
    pub fn tick_of(&self, index: usize) -> Option<u64> {
        self.times.get(index).copied().flatten()
    }

    /// Number of milestones reached so far (monotonic version for UI redraw checks).
    pub fn reached_count(&self) -> u32 {
        self.times.iter().filter(|t| t.is_some()).count() as u32
    }

    /// Records `tick` for milestone `index` if not already reached.
    fn record(&mut self, index: usize, tick: u64) {
        if let Some(slot) = self.times.get_mut(index) {
            if slot.is_none() {
                *slot = Some(tick);
            }
        }
    }

    /// Folds this tick's core events and elevator completion into milestone timestamps.
    pub fn note(&mut self, tick: u64, events: &[SimEvent], elevator_done: bool) {
        for &ev in events {
            match ev {
                SimEvent::Produced { item, .. } | SimEvent::Gained { item, .. } | SimEvent::Crafted { item, .. } => {
                    self.note_item(tick, item)
                }
                SimEvent::Launched { item, .. } => {
                    self.note_item(tick, item);
                    for (i, m) in MILESTONES.iter().enumerate() {
                        if matches!(m.trigger, Trigger::Launch) {
                            self.record(i, tick);
                        }
                    }
                }
                SimEvent::BlockPlaced { block, .. } => {
                    for (i, m) in MILESTONES.iter().enumerate() {
                        if let Trigger::AnyBlock(blocks) = m.trigger {
                            if blocks.contains(&block) {
                                self.record(i, tick);
                            }
                        }
                    }
                }
                _ => {}
            }
        }
        if elevator_done {
            for (i, m) in MILESTONES.iter().enumerate() {
                if matches!(m.trigger, Trigger::ElevatorDone) {
                    self.record(i, tick);
                }
            }
        }
    }

    fn note_item(&mut self, tick: u64, item: ItemId) {
        for (i, m) in MILESTONES.iter().enumerate() {
            if self.times[i].is_some() {
                continue;
            }
            let hit = match m.trigger {
                Trigger::Item(want) => want == item,
                Trigger::AnyItem(list) => list.contains(&item),
                _ => false,
            };
            if hit {
                self.times[i] = Some(tick);
            }
        }
    }

    /// Compact canonical encoding: number of reached entries (`u8`), then `(index: u8, tick: u64)` in ascending order.
    pub fn write_state(&self, w: &mut ByteWriter) {
        let count = self.reached_count() as u8;
        w.u8(count);
        for (i, &slot) in self.times.iter().enumerate() {
            if let Some(tick) = slot {
                w.u8(i as u8);
                w.u64(tick);
            }
        }
    }

    pub fn read_state(r: &mut ByteReader) -> Option<Milestones> {
        let count = r.u8()? as usize;
        if count > COUNT {
            return None;
        }
        let mut m = Milestones::default();
        let mut prev: Option<usize> = None;
        for _ in 0..count {
            let idx = r.u8()? as usize;
            let tick = r.u64()?;
            if idx >= COUNT || prev.is_some_and(|p| idx <= p) {
                return None;
            }
            m.times[idx] = Some(tick);
            prev = Some(idx);
        }
        Some(m)
    }
}

#[cfg(test)]
mod tests;

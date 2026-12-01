//! JS API for speedrunning milestones (`milestones/`): read-only queries of recorded game-time ticks.

use wasm_bindgen::prelude::*;

use crate::milestones::MILESTONES;
use crate::{Game, TICK_RATE};

#[wasm_bindgen]
impl Game {
    /// Simulation tick rate (ticks per second), so the host converts milestone ticks to seconds without mirroring constants.
    pub fn tick_rate(&self) -> u32 {
        TICK_RATE
    }

    /// Total number of tracked progression milestones.
    pub fn milestone_count(&self) -> u32 {
        MILESTONES.len() as u32
    }

    /// Monotonic count of reached milestones in this world; changes only when a new milestone is recorded.
    pub fn milestone_version(&self) -> u32 {
        self.sim.milestones.reached_count()
    }

    /// Metadata for milestone `index` as `"id\nname\ngroup\nicon_id"`.
    pub fn milestone_meta(&self, index: u32) -> String {
        let Some(m) = MILESTONES.get(index as usize) else { return String::new() };
        format!("{}\n{}\n{}\n{}", m.id, m.name, m.group, m.icon.0)
    }

    /// Recorded simulation tick for every milestone (`-1.0` when not yet reached).
    pub fn milestone_ticks(&self) -> Vec<f64> {
        (0..MILESTONES.len()).map(|i| self.sim.milestones.tick_of(i).map_or(-1.0, |t| t as f64)).collect()
    }
}

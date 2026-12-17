//! Sod (core state): a turf face an edit uncovers starts bare, showing soil as the wall of a freshly dug hole does,
//! and grass grows back over a block's bare faces one at a time. Faces open when generated are grown; dirt that turns
//! to grass greens one open face and grows over the rest the same way. Which grown faces draw green is the mesher's
//! (lit ones: `mesher/face_layer.rs`); the bare faces live in the chunks (`world/sod.rs`). Dirt keeps bare faces too,
//! the ones an edit uncovered or every open face of dirt an edit put down: that marks disturbed soil, which grass
//! takes only after game days (`sim/timers.rs`); its bits go when it greens.
//!
//! Invariants: bare bits change only here, from block changes (`Sim::block_changed`) and `SodGrow` timers, so every
//! peer agrees; a covered face forgets it was bare; a turf cell with bare faces has a `SodGrow` timer, or gets one on
//! its next check (`check_grass`) if the timer list was full. To tune: `SOD_MIN`, `SOD_HALF_LIFE`.

use crate::block::{holds_sod, is_turf, BlockId, DIRT, SOLID};
use crate::math::IVec3;
use crate::sim::Sim;

use super::timers::{TimerKind, FACES};

/// Seconds a freshly uncovered turf face stays bare at least, at the year-round growth rate (half that in spring), so
/// the walls of a hole or a quarry stay soil for a while.
pub(super) const SOD_MIN: f64 = 1200.0;
/// Half-life in seconds of a bare face past that, or from when the one before it grew.
pub(super) const SOD_HALF_LIFE: f64 = 60.0;

impl Sim {
    /// The block at `pos` went from `old` to what is there now: turf faces it uncovers turn bare, the ones it covers
    /// forget they were.
    pub(super) fn sod_changed(&mut self, pos: IVec3, old: BlockId) {
        let here = self.block(pos);
        if here == DIRT && old != DIRT {
            // Dirt an edit put here is disturbed soil: its open faces start bare, and quick growth meant for
            // natural soil no longer applies (`check_grass` starts the slow one next).
            let open = self.open_faces(pos);
            self.world.set_bare_anywhere(pos, open);
            self.timers.cancel(pos, TimerKind::GrassGrow);
        }
        let now = SOLID[here as usize];
        if now == SOLID[old as usize] {
            return;
        }
        for (f, &off) in FACES.iter().enumerate() {
            let soil = pos + off;
            let b = self.block(soil);
            if !holds_sod(b) {
                continue;
            }
            let (bit, mask) = (1u8 << (f ^ 1), self.world.bare_anywhere(soil));
            let next = if now { mask & !bit } else { mask | bit };
            if b == DIRT && mask == 0 && next != 0 {
                self.timers.cancel(soil, TimerKind::GrassGrow); // newly disturbed: the slow timer replaces it
            }
            self.world.set_bare_anywhere(soil, next);
            if is_turf(b) && next & !mask != 0 {
                self.schedule_after(soil, TimerKind::SodGrow, SOD_MIN, SOD_HALF_LIFE);
            }
        }
    }

    /// Dirt at `pos` just turned to grass: it shows green on one open face, picked at random, and grows over the rest
    /// in turn, so grass creeps across a wall rather than flicking every face green at once.
    pub(super) fn sod_sprouted(&mut self, pos: IVec3) {
        let open = self.open_faces(pos);
        self.grow_one(pos, open);
    }

    /// A `SodGrow` timer fired at `pos`: grass grows over one of its bare faces, picked at random; the next waits.
    /// Only on turf: dirt's bare faces mark disturbed soil and go when it greens.
    pub(super) fn grow_sod(&mut self, pos: IVec3) {
        if !is_turf(self.block(pos)) {
            return;
        }
        let mask = self.world.bare_anywhere(pos);
        self.grow_one(pos, mask);
    }

    /// A bit per face of `pos` with no solid block on it.
    fn open_faces(&mut self, pos: IVec3) -> u8 {
        let mut open = 0;
        for (f, &off) in FACES.iter().enumerate() {
            if !SOLID[self.block(pos + off) as usize] {
                open |= 1 << f;
            }
        }
        open
    }

    /// Leaves `mask` less one random bit as the bare faces at `pos`, and a timer for the next if any remain.
    fn grow_one(&mut self, pos: IVec3, mask: u8) {
        if mask == 0 {
            return;
        }
        let nth = self.rng.next_u32() % mask.count_ones();
        let bit = (0..6).map(|f| 1u8 << f).filter(|&b| mask & b != 0).nth(nth as usize).unwrap_or(0);
        let rest = mask & !bit;
        self.world.grow_bare_anywhere(pos, rest);
        if rest != 0 {
            self.schedule(pos, TimerKind::SodGrow, SOD_HALF_LIFE);
        }
    }
}

#[cfg(test)]
mod tests;

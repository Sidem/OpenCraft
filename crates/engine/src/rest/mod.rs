//! Beds and co-op rest (REST, D-069): while every player lies down, in a placed bed (`block::BED`) or inside a finished
//! town house, the world runs faster, as fast as the slowest machine in the game stays smooth, from `MIN_SPEED` to
//! `MAX_SPEED` times. Nothing is skipped and no clock moves on its own: every tick still runs, so crops, pens, fish,
//! solar, seasons and the factory keep reading the tick and keep working through the night.
//!
//! Core state (`Sim::rest`), changed only by `Action::Rest`: who lies where, and the pace each player's own machine says
//! it holds (`hands.rs` measures it). `Sim::rest_speed` is the slowest pace once everyone lies down, else 1. A solo game
//! or the host runs that many ticks for each tick of real time (`frame.rs`); clients only follow the host's frames.
//!
//! Not saved and not in the state hash: rest never changes what a tick does, only how many ticks a frame runs, and a
//! world opens with everyone up (D-011). A join snapshot carries it (`net/snapshot.rs`), `Join` and `Leave` get that
//! player up, and every `CHECK_TICKS` a player whose bed is gone, or who is no longer in a town house, gets up.

use crate::block::BED;
use crate::bytes::{ByteReader, ByteWriter};
use crate::math::IVec3;
use crate::shape;
use crate::sim::{PlayerId, Sim, SimEvent};

/// The slowest and fastest the world runs while everyone rests (D-069; 120x took 49 ms a frame on the biggest save).
pub const MIN_SPEED: u8 = 4;
pub const MAX_SPEED: u8 = 8;
/// How often the core checks that every lying player still has a bed under them.
const CHECK_TICKS: u64 = 60;

/// Where a player lies (the bed's cell, or their feet's cell in a town house) and the pace their machine holds.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Lying {
    pub at: IVec3,
    pub pace: u8,
}

/// Who lies down, by `PlayerId`.
#[derive(Default, Clone, PartialEq, Debug)]
pub struct Rest {
    lying: Vec<Option<Lying>>,
}

impl Rest {
    pub fn of(&self, player: PlayerId) -> Option<Lying> {
        self.lying.get(player.0 as usize).copied().flatten()
    }

    /// Gets `player` up (they joined, left or stood up).
    pub(crate) fn forget(&mut self, player: PlayerId) {
        self.set(player, None);
    }

    fn set(&mut self, player: PlayerId, lying: Option<Lying>) {
        let i = player.0 as usize;
        if self.lying.len() <= i {
            self.lying.resize(i + 1, None);
        }
        self.lying[i] = lying;
    }

    /// Snapshot bytes: a count, then per player a flag and, when lying, the cell and the pace.
    pub(crate) fn write(&self, w: &mut ByteWriter) {
        w.count(self.lying.len());
        for l in &self.lying {
            w.u8(u8::from(l.is_some()));
            if let Some(l) = l {
                w.ivec3(l.at);
                w.u8(l.pace);
            }
        }
    }

    pub(crate) fn read(r: &mut ByteReader) -> Option<Rest> {
        let mut lying = Vec::new();
        for _ in 0..r.count()? {
            lying.push(match r.u8()? {
                0 => None,
                _ => Some(Lying { at: r.ivec3()?, pace: r.u8()? }),
            });
        }
        Some(Rest { lying })
    }
}

impl Sim {
    /// `Action::Rest`: `player` lies down at `at` with their machine's `pace` (lying again only updates it), or gets up
    /// with pace 0. Refused where there is no bed.
    pub(crate) fn rest(&mut self, player: PlayerId, at: IVec3, pace: u8) {
        if pace == 0 {
            self.rest.forget(player);
        } else if self.bed_at(at) {
            self.rest.set(player, Some(Lying { at, pace: pace.clamp(MIN_SPEED, MAX_SPEED) }));
        }
    }

    /// How many times as fast the world runs: the slowest pace once every player lies down, else 1.
    pub fn rest_speed(&self) -> u32 {
        let mut slowest = None;
        for (i, _) in self.players.iter().enumerate().filter(|p| p.1.is_some()) {
            let Some(Lying { pace, .. }) = self.rest.of(PlayerId(i as u8)) else { return 1 };
            slowest = Some(slowest.map_or(pace, |s: u8| s.min(pace)));
        }
        slowest.map_or(1, u32::from)
    }

    /// Whether a player may lie at `at`: a bed there, or a cell inside a finished town house's room at floor level.
    pub fn bed_at(&mut self, at: IVec3) -> bool {
        self.world.block_anywhere_or_generate(at) == BED || in_town_house(self, at)
    }

    /// Places a bed at `pos`: always a bottom half slab (`block/bed.rs`).
    pub(crate) fn put_bed(&mut self, player: PlayerId, pos: IVec3) -> bool {
        let old = self.world.block_anywhere_or_generate(pos);
        if !crate::block::replaceable(old) || !self.world.set_shaped_anywhere(pos, BED, shape::SLAB_B2) {
            return false;
        }
        self.events.push(SimEvent::BlockPlaced { player, pos, block: BED });
        self.block_changed(pos, old);
        true
    }

    /// Every `CHECK_TICKS`: whoever lies where there is no bed any more gets up.
    pub(crate) fn step_rest(&mut self) {
        if !self.tick.is_multiple_of(CHECK_TICKS) {
            return;
        }
        for i in 0..self.rest.lying.len() {
            let id = PlayerId(i as u8);
            if self.rest.of(id).is_some_and(|l| !self.bed_at(l.at)) {
                self.rest.forget(id);
            }
        }
    }
}

/// Whether `at` is a cell of a finished town building's ground floor, inside its walls (`Plot::room`), at floor level.
fn in_town_house(sim: &Sim, at: IVec3) -> bool {
    sim.settlements.towns.iter().any(|t| {
        t.plots.iter().take(t.cursor as usize).any(|p| {
            let (lo, hi) = p.room(t.pos);
            (lo.x..=hi.x).contains(&at.x) && (lo.z..=hi.z).contains(&at.z) && (p.base..=p.base + 1).contains(&at.y)
        })
    })
}

pub(crate) mod hands;
#[cfg(test)]
mod tests;

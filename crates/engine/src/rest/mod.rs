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

/// Who lies down, by `PlayerId`, plus each player's optional wake target (`HOME-REST`).
#[derive(Default, Clone, PartialEq, Debug)]
pub struct Rest {
    lying: Vec<Option<Lying>>,
    wake: Vec<WakeTarget>,
}

impl Rest {
    pub fn of(&self, player: PlayerId) -> Option<Lying> {
        self.lying.get(player.0 as usize).copied().flatten()
    }

    pub fn wake_of(&self, player: PlayerId) -> WakeTarget {
        self.wake.get(player.0 as usize).copied().unwrap_or(WakeTarget::None)
    }

    pub(crate) fn set_wake(&mut self, player: PlayerId, target: WakeTarget) {
        let i = player.0 as usize;
        if target == WakeTarget::None {
            if i < self.wake.len() {
                self.wake[i] = WakeTarget::None;
                while self.wake.last() == Some(&WakeTarget::None) {
                    self.wake.pop();
                }
            }
            return;
        }
        if self.wake.len() <= i {
            self.wake.resize(i + 1, WakeTarget::None);
        }
        self.wake[i] = target;
    }

    /// Gets `player` up (they joined, left or stood up).
    pub(crate) fn forget(&mut self, player: PlayerId) {
        self.set(player, None);
    }

    /// Wakes every lying player (safety stop before an uncovered hunger tick, or wake target reached).
    pub(crate) fn forget_all(&mut self) {
        self.lying.fill(None);
    }

    fn set(&mut self, player: PlayerId, lying: Option<Lying>) {
        let i = player.0 as usize;
        if self.lying.len() <= i {
            self.lying.resize(i + 1, None);
        }
        self.lying[i] = lying;
    }

    /// Snapshot bytes: a count, then per player a flag and, when lying, the cell, pace, and wake target.
    pub(crate) fn write(&self, w: &mut ByteWriter) {
        w.count(self.lying.len());
        for (i, l) in self.lying.iter().enumerate() {
            w.u8(u8::from(l.is_some()));
            if let Some(l) = l {
                w.ivec3(l.at);
                w.u8(l.pace);
                w.u8(self.wake.get(i).copied().unwrap_or(WakeTarget::None) as u8);
            }
        }
    }

    pub(crate) fn read(r: &mut ByteReader) -> Option<Rest> {
        let mut lying = Vec::new();
        let mut wake = Vec::new();
        for _ in 0..r.count()? {
            match r.u8()? {
                0 => {
                    lying.push(None);
                    wake.push(WakeTarget::None);
                }
                _ => {
                    lying.push(Some(Lying { at: r.ivec3()?, pace: r.u8()? }));
                    let w = if r.version >= 121 { WakeTarget::from_u8(r.u8()?)? } else { WakeTarget::None };
                    wake.push(w);
                }
            }
        }
        while wake.last() == Some(&WakeTarget::None) {
            wake.pop();
        }
        Some(Rest { lying, wake })
    }
}

impl Sim {
    /// `Action::Rest`: `player` lies down at `at` with their machine's `pace` (lying again only updates it), or gets up
    /// with pace 0. Refused during daylight or where there is no bed.
    pub(crate) fn rest(&mut self, player: PlayerId, at: IVec3, pace: u8) {
        if pace == 0 {
            self.rest.forget(player);
        } else if crate::daytime::is_dark(self.tick) && self.bed_at(at) {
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

    /// Places a 2×1×1 bed anchored at `pos` (foot) extending along `DIRS[facing % 4]` (head), if both cells are free.
    pub(crate) fn put_bed(&mut self, player: PlayerId, pos: IVec3, facing: u8) -> bool {
        let dir = facing % 4;
        let head = pos + crate::factory::DIRS[dir as usize];
        let old_foot = self.world.block_anywhere_or_generate(pos);
        let old_head = self.world.block_anywhere_or_generate(head);
        if !crate::block::replaceable(old_foot) || !crate::block::replaceable(old_head) {
            return false;
        }
        if !self.world.set_shaped_anywhere(pos, BED, shape::bed_foot(dir)) {
            return false;
        }
        if !self.world.set_shaped_anywhere(head, BED, shape::bed_head(dir)) {
            self.world.set_block_anywhere(pos, old_foot);
            return false;
        }
        self.events.push(SimEvent::BlockPlaced { player, pos, block: BED });
        self.block_changed(pos, old_foot);
        self.block_changed(head, old_head);
        true
    }

    /// Clears the twin cell of a 2×1×1 bed when either half is broken (`action/blocks.rs`), without a second drop.
    pub(crate) fn remove_bed_twin(&mut self, pos: IVec3, old_shape: u8) {
        let Some((dir, is_head)) = shape::bed_part(old_shape) else { return };
        let step = crate::factory::DIRS[dir as usize];
        let twin = if is_head { pos - step } else { pos + step };
        if self.world.block_anywhere_or_generate(twin) == BED && self.world.set_block_anywhere(twin, crate::block::AIR)
        {
            self.block_changed(twin, BED);
        }
    }

    /// Returns `(foot_cell, head_cell, dir)` for a placed bed cell `at` (or `(at, at, 0)` for legacy 1×1 beds).
    pub(crate) fn bed_cells_and_dir(&self, at: IVec3) -> Option<(IVec3, IVec3, u8)> {
        let b = self.world.get_block(at).or_else(|| self.world.block_anywhere(at))?;
        if b != BED {
            return None;
        }
        let s = self.world.shape_anywhere(at);
        if let Some((dir, is_head)) = shape::bed_part(s) {
            let step = crate::factory::DIRS[dir as usize];
            let (foot, head) = if is_head { (at - step, at) } else { (at, at + step) };
            Some((foot, head, dir))
        } else {
            Some((at, at, 0))
        }
    }

    /// World-space `(mattress_center, lying_yaw)` for a placed bed cell `at`.
    /// `lying_yaw` faces from head toward foot so the supine avatar rests head-on-pillow and feet-at-footboard.
    pub(crate) fn bed_lie_pose(&self, at: IVec3) -> Option<(crate::math::Vec3, f64)> {
        let (foot, head, dir) = self.bed_cells_and_dir(at)?;
        let mid = (foot.as_vec3() + head.as_vec3()) * 0.5 + crate::math::Vec3::new(0.5, 0.50, 0.5);
        let yaw = f64::from((dir + 2) & 3) * std::f64::consts::FRAC_PI_2;
        Some((mid, yaw))
    }

    /// World-space 1st-person eye position resting on the pillow of a placed bed at `at`.
    pub(crate) fn bed_pillow_eye(&self, at: IVec3) -> Option<crate::math::Vec3> {
        let (_, head, dir) = self.bed_cells_and_dir(at)?;
        let step = crate::factory::DIRS[(dir & 3) as usize].as_vec3();
        // Centered on the pillow (`0.13` forward of the head cell center toward the footboard, `0.72` above floor).
        Some(head.as_vec3() + crate::math::Vec3::new(0.5, 0.72, 0.5) - step * 0.13)
    }

    /// Every tick while resting: wakes everyone when daylight returns, stops fast rest before any resting player hits
    /// an uncovered hunger tick (`HUNGER`) or reaches their wake target (`HOME-REST`). Every `CHECK_TICKS`: verifies
    /// beds and homes.
    pub(crate) fn step_rest(&mut self) {
        if self.rest.lying.iter().any(Option::is_some) && !crate::daytime::is_dark(self.tick) {
            self.rest.forget_all();
            return;
        }
        if self.rest_speed() > 1 {
            let draining = self.hunger_draining();
            let mut stop = false;
            for (i, core) in self.players.iter().enumerate() {
                let Some(core) = core else { continue };
                let id = PlayerId(i as u8);
                if self.rest.of(id).is_none() {
                    continue;
                }
                if draining && core.hunger.would_go_uncovered_next_tick() {
                    stop = true;
                    break;
                }
                let wake = self.rest.wake_of(id);
                if wake != WakeTarget::None && shelter::wake_target_reached(self, wake, self.tick + 1) {
                    stop = true;
                    break;
                }
            }
            if stop {
                self.rest.forget_all();
                return;
            }
        }
        if !self.tick.is_multiple_of(CHECK_TICKS) {
            return;
        }
        for i in 0..self.rest.lying.len() {
            let id = PlayerId(i as u8);
            if self.rest.of(id).is_some_and(|l| !self.bed_at(l.at)) {
                self.rest.forget(id);
            }
        }
        shelter::validate_homes(self);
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

pub(crate) mod bed_view;
pub(crate) mod hands;
pub mod shelter;
pub use shelter::{
    adjacent_meal_boxes, check_shelter, nearest_food_hint, preview_box_refill, refill_reserve_from_box, validate_homes,
    wake_preview, WakeTarget,
};
#[cfg(test)]
mod tests;

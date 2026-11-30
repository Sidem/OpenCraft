//! Box lifters (Pallet Jack & Electric Forklift): hands-on, placed warehouse machines that lift and move full
//! `Storage` boxes intact (preserving tier, exact stack positions, Mk2+ slot locks and lid labels).
//!
//! - Tier 0 (`PALLET_JACK`, mid-late Green): slow manual hydraulic lifter, strictly flat same-Y floor, floor-level
//!   pick/place only.
//! - Tier 1 (`FORKLIFT`, Blue): fast maintenance-free narrow-aisle forklift, climbs half-slab and 45° loading ramps
//!   (`step_height = 0.55`), and lifts/stacks boxes up to `max_lift_dy = 3` blocks high.
//! - Both roll on any flat solid ground and get a speed boost on paved factory floors (`is_paved`).
//! - Both can be parked anywhere on flat ground — even while holding a full box — and refuse pickup while loaded.
//!
//! Core state (`Lifters`, saved from `SAVE_VERSION` 100): every placed lifter, its parked cell, facing, tier,
//! optional carried `Storage`, current `operator` (`PlayerId`), and hydraulic lift animation `lift_timer`.
//! Invariants: at most one operator per lifter and at most one lifter per operator; a loaded lifter's `Storage` is
//! never in `Factory::storages` at the same time; disconnecting in co-op safely parks the lifter with cargo intact.
//! To add a tier: append a row to [`TIERS`] and its item id.

pub mod model;
mod ops;

#[cfg(test)]
mod tests;

use crate::block::{self, BlockId, SOLID};
use crate::bytes::{ByteReader, ByteWriter};
use crate::factory::{Factory, Storage};
use crate::item::{ItemId, FORKLIFT, PALLET_JACK};
use crate::math::{IVec3, Vec3};
use crate::sim::PlayerId;
use crate::world::World;
use crate::TICK_RATE;

/// Horizontal reach (blocks) from the lifter's cell to a storage box or drop target.
pub const LIFT_REACH: i32 = 3;
/// Maximum lifters kept in one world.
pub const MAX_LIFTERS: usize = 256;

/// Tuning row for one lifter tier.
#[derive(Clone, Copy, Debug)]
pub struct LifterSpec {
    pub name: &'static str,
    pub item: ItemId,
    /// Rolling speed on natural flat ground (blocks/s).
    pub speed: f64,
    /// Rolling speed on paved factory floors (blocks/s).
    pub paved_speed: f64,
    /// Ticks of hydraulic lift animation after forking a box.
    pub lift_ticks: u16,
    /// Highest vertical reach above floor level (`box.y - feet.y`, in blocks).
    pub max_lift_dy: i32,
    /// Maximum vertical riser the wheels roll up smoothly (0.0 = strictly flat; 0.55 = half-slabs & 45° ramps).
    pub step_height: f64,
}

impl LifterSpec {
    pub fn roll_speed(&self, paved: bool) -> f64 {
        if paved {
            self.paved_speed
        } else {
            self.speed
        }
    }
}

/// Lifter tiers: 0 = Manual Pallet Jack, 1 = Electric Forklift.
pub const TIERS: [LifterSpec; 2] = [
    LifterSpec {
        name: "Pallet Jack",
        item: PALLET_JACK,
        speed: 1.5,
        paved_speed: 2.0,
        lift_ticks: ((TICK_RATE * 7) / 10) as u16, // ~0.7 s manual pump-up
        max_lift_dy: 0,
        step_height: 0.0,
    },
    LifterSpec {
        name: "Electric Forklift",
        item: FORKLIFT,
        speed: 5.0,
        paved_speed: 6.25,
        lift_ticks: (TICK_RATE / 5) as u16, // ~0.2 s electric hydraulics
        max_lift_dy: 3,
        step_height: crate::player::STEP_HEIGHT,
    },
];

/// Returns the tier index (`0` = Pallet Jack, `1` = Electric Forklift) for a lifter item, if any.
pub fn tier_of_item(item: ItemId) -> Option<u8> {
    TIERS.iter().position(|t| t.item == item).map(|i| i as u8)
}

/// Returns the spec row for `tier`.
pub fn spec(tier: u8) -> &'static LifterSpec {
    TIERS.get(tier as usize).unwrap_or(&TIERS[0])
}

/// Whether `id` is a paved factory floor surface that grants the rolling speed bonus.
pub fn is_paved(id: BlockId) -> bool {
    matches!(
        id,
        block::CONCRETE
            | block::STONE_BRICKS
            | block::CLAY_BRICKS
            | block::TERRACOTTA
            | block::PORCELAIN
            | block::TURQUOISE_TILES
            | block::AMBER_TILES
            | block::PLANKS
            | block::WOOD_FLOOR
            | block::METAL_PANEL
            | block::CATWALK
            | block::BASALT_TILES
            | block::GRANITE_BRICKS
            | block::SANDSTONE_BRICKS
            | block::SLAG_BRICKS
            | block::CHIMNEY_BRICKS
            | block::PLASTER
            | block::RED_CONCRETE
            | block::GREEN_CONCRETE
            | block::BLACK_CONCRETE
            | block::WHITE_CONCRETE
            | block::YELLOW_CONCRETE
    ) || matches!(block::wood_block(id), Some((_, 0 | 1)))
}

/// Whether `pos` is a valid flat floor cell (core check using `*_anywhere`): air/replaceable at `pos` (not liquid),
/// with a solid, unshaped, non-machine full block directly beneath it.
pub fn is_flat_floor(world: &mut World, factory: &Factory, pos: IVec3) -> bool {
    let here = world.block_anywhere_or_generate(pos);
    let below = pos - IVec3::new(0, 1, 0);
    let under = world.block_anywhere_or_generate(below);
    let shape = world.shape_anywhere(below);
    flat_floor_check(here, under, shape, factory.block_at(below).is_none())
}

/// Read-only flat-floor check over loaded chunks (for presentation previews/hands; never mutates `World`).
pub fn is_flat_floor_loaded(world: &World, factory: &Factory, pos: IVec3) -> bool {
    let Some(here) = world.get_block(pos) else { return false };
    let below = pos - IVec3::new(0, 1, 0);
    let Some(under) = world.get_block(below) else { return false };
    flat_floor_check(here, under, world.get_shape(below), factory.block_at(below).is_none())
}

fn flat_floor_check(here: BlockId, under: BlockId, under_shape: u8, no_machine_under: bool) -> bool {
    block::replaceable(here)
        && !block::LIQUID[here as usize]
        && SOLID[under as usize]
        && !block::LIQUID[under as usize]
        && under_shape == crate::shape::FULL
        && no_machine_under
}

/// Whether a lifted storage box can be set down at `target` (core check): empty/replaceable at `target`, no machine or
/// parked lifter occupying `target`, and supported beneath by a solid unshaped block or another Storage box (stacking).
pub fn can_drop_box(world: &mut World, factory: &Factory, lifters: &Lifters, target: IVec3) -> bool {
    let here = world.block_anywhere_or_generate(target);
    let below = target - IVec3::new(0, 1, 0);
    let under = world.block_anywhere_or_generate(below);
    let shape = world.shape_anywhere(below);
    drop_box_check(here, under, shape, factory, lifters, target, below)
}

/// Read-only drop-box check over loaded chunks (for presentation previews/hands; never mutates `World`).
pub fn can_drop_box_loaded(world: &World, factory: &Factory, lifters: &Lifters, target: IVec3) -> bool {
    let Some(here) = world.get_block(target) else { return false };
    let below = target - IVec3::new(0, 1, 0);
    let Some(under) = world.get_block(below) else { return false };
    drop_box_check(here, under, world.get_shape(below), factory, lifters, target, below)
}

fn drop_box_check(
    here: BlockId,
    under: BlockId,
    under_shape: u8,
    factory: &Factory,
    lifters: &Lifters,
    target: IVec3,
    below: IVec3,
) -> bool {
    if !block::replaceable(here) || block::LIQUID[here as usize] {
        return false;
    }
    if factory.block_at(target).is_some() || lifters.parked_at(target).is_some() {
        return false;
    }
    if under == block::STORAGE {
        return true;
    }
    SOLID[under as usize]
        && !block::LIQUID[under as usize]
        && under_shape == crate::shape::FULL
        && factory.block_at(below).is_none()
}

/// Whether `target` is within horizontal reach and vertical lift range of a tier-`tier` lifter at `from`.
pub fn in_lift_range(tier: u8, from: IVec3, target: IVec3) -> bool {
    let s = spec(tier);
    let dx = (target.x - from.x).abs();
    let dz = (target.z - from.z).abs();
    let dy = target.y - from.y;
    dx <= LIFT_REACH && dz <= LIFT_REACH && dy >= 0 && dy <= s.max_lift_dy
}

/// One placed Pallet Jack or Electric Forklift in the world.
pub struct Lifter {
    pub id: u32,
    pub tier: u8,
    /// Parked cell (while operated, the cell it was last parked/boarded at).
    pub pos: IVec3,
    /// Quarter-turn facing (`0..4`, `factory::DIRS`).
    pub facing: u8,
    /// Full storage box currently riding on the forks, if any.
    pub cargo: Option<Storage>,
    /// Player currently operating this lifter, if any.
    pub operator: Option<PlayerId>,
    /// Ticks remaining on the hydraulic lift animation (0 = ready).
    pub lift_timer: u16,
}

impl Lifter {
    pub fn spec(&self) -> &'static LifterSpec {
        spec(self.tier)
    }

    /// 0.0 when lift just started, 1.0 when fully raised onto the forks.
    pub fn lift_progress(&self) -> f64 {
        let total = self.spec().lift_ticks.max(1);
        1.0 - (self.lift_timer.min(total) as f64 / total as f64)
    }

    pub fn write_state(&self, w: &mut ByteWriter) {
        w.u32(self.id);
        w.u8(self.tier);
        w.ivec3(self.pos);
        w.u8(self.facing);
        w.bool(self.cargo.is_some());
        if let Some(box_data) = &self.cargo {
            box_data.write_bytes(w);
        }
        w.bool(self.operator.is_some());
        if let Some(op) = self.operator {
            w.u8(op.0);
        }
        w.u16(self.lift_timer);
    }

    pub fn read_state(r: &mut ByteReader) -> Option<Lifter> {
        let id = r.u32()?;
        let tier = r.u8()?;
        if tier as usize >= TIERS.len() {
            return None;
        }
        let pos = r.ivec3()?;
        let facing = r.u8()? % 4;
        let cargo = if r.bool()? { Some(Storage::read_bytes(r)?) } else { None };
        let operator = if r.bool()? { Some(PlayerId(r.u8()?)) } else { None };
        let lift_timer = r.u16()?;
        Some(Lifter { id, tier, pos, facing, cargo, operator, lift_timer })
    }
}

/// All placed lifters in the world (core state, saved from `SAVE_VERSION` 100).
#[derive(Default)]
pub struct Lifters {
    pub list: Vec<Lifter>,
    pub next_id: u32,
}

impl Lifters {
    pub fn by_id(&self, id: u32) -> Option<&Lifter> {
        self.list.iter().find(|l| l.id == id)
    }

    pub fn by_id_mut(&mut self, id: u32) -> Option<&mut Lifter> {
        self.list.iter_mut().find(|l| l.id == id)
    }

    /// Parked (unoperated) lifter standing at cell `pos`, if any.
    pub fn parked_at(&self, pos: IVec3) -> Option<&Lifter> {
        self.list.iter().find(|l| l.operator.is_none() && l.pos == pos)
    }

    /// Lifter currently operated by `player`, if any.
    pub fn operated_by(&self, player: PlayerId) -> Option<&Lifter> {
        self.list.iter().find(|l| l.operator == Some(player))
    }

    /// Nearest parked lifter hit by the ray `(origin, dir)` within `reach`, returning `(distance, id)`.
    pub fn ray_hit(&self, origin: Vec3, dir: Vec3, reach: f64) -> Option<(f64, u32)> {
        let mut best: Option<(f64, u32)> = None;
        for l in &self.list {
            if l.operator.is_some() {
                continue;
            }
            let h = if l.tier == 0 { 1.1 } else { 1.7 };
            let bmin = Vec3::new(l.pos.x as f64 + 0.05, l.pos.y as f64, l.pos.z as f64 + 0.05);
            let bmax = Vec3::new(l.pos.x as f64 + 0.95, l.pos.y as f64 + h, l.pos.z as f64 + 0.95);
            if let Some(d) = ray_aabb(origin, dir, bmin, bmax).filter(|&d| d <= reach) {
                if best.is_none_or(|(bd, _)| d < bd) {
                    best = Some((d, l.id));
                }
            }
        }
        best
    }

    pub fn write_state(&self, w: &mut ByteWriter) {
        w.u32(self.next_id);
        w.count(self.list.len());
        for l in &self.list {
            l.write_state(w);
        }
    }

    pub fn read_state(r: &mut ByteReader) -> Option<Lifters> {
        let next_id = r.u32()?;
        let n = r.count()?;
        if n > MAX_LIFTERS {
            return None;
        }
        let mut list = Vec::with_capacity(n);
        for _ in 0..n {
            list.push(Lifter::read_state(r)?);
        }
        Some(Lifters { list, next_id })
    }
}

/// Slab intersection of ray `(origin, dir)` against AABB `[bmin, bmax]`.
fn ray_aabb(origin: Vec3, dir: Vec3, bmin: Vec3, bmax: Vec3) -> Option<f64> {
    let mut tmin = 0.0_f64;
    let mut tmax = f64::MAX;
    for (o, d, lo, hi) in
        [(origin.x, dir.x, bmin.x, bmax.x), (origin.y, dir.y, bmin.y, bmax.y), (origin.z, dir.z, bmin.z, bmax.z)]
    {
        if d.abs() < 1e-9 {
            if o < lo || o > hi {
                return None;
            }
        } else {
            let inv = 1.0 / d;
            let (mut t1, mut t2) = ((lo - o) * inv, (hi - o) * inv);
            if t1 > t2 {
                std::mem::swap(&mut t1, &mut t2);
            }
            tmin = tmin.max(t1);
            tmax = tmax.min(t2);
            if tmin > tmax {
                return None;
            }
        }
    }
    Some(tmin)
}

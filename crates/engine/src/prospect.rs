//! Prospecting: the scanner lists the ore deposits around the local player, and the core drill gives
//! exact figures for the deposits under one column.
//!
//! Invariants: both are queries, never actions. They read the core and survey untracked deposits into
//! throwaway copies (`DepositState::survey`), so the state hash never moves and co-op peers hear of
//! nothing. Scans leave out deposits that are worked out. Readings are flat `i32` records for the host
//! (`api/prospect.rs`, then `web/src/ui/prospect.ts`), and `seq` changes whenever a new one arrives.
//! Every deposit read goes to the minimap's marks (`minimap/marks.rs`, presentation too).
//!
//! Driven by `G` (`left_hand.rs`, the device in the left hand or else the right): a scanner pings on each press, always
//! a new reading (the host's sweep sound), and again every `SCAN_COOLDOWN` while `G` stays held, a new reading then
//! only when the deposits found change; it never pings by itself (playtest 2026-11-29). A core drill samples the ground
//! while `G` is held. An ore in the right hand limits the list to that ore for either scanner (`api/prospect.rs`). To add a figure:
//! append it to its record, bump `*_FIELDS`, and read it in `ui/prospect.ts`.
//!
//! An advanced scanner (the Mk2: `SCANNERS`' flag) adds to the readout: the rotate key (R, `api/input.rs`)
//! cycles an ore filter over `FILTER_ORES` (the list shows only that ore; `api/prospect.rs` filters the
//! records), each deposit shows its reserve and how long a full-speed mine takes to work it out, and the
//! panel keeps a pointer to the nearest match on the screen after the scanner is put away. With a filter on and
//! nothing of that ore in range, the panel asks for a bearing to the nearest ground that holds it (`ore_bearing_of`, `api/prospect.rs`).

use crate::block::{
    self, BlockId, BAUXITE_ORE, CLAY, COAL_ORE, COPPER_ORE, GAS_SHALE, IRON_ORE, KAOLIN, LIMESTONE, OIL_SAND,
    QUARTZ_ORE, URANIUM_ORE,
};
use crate::deposits::{Deposit, DepositKey, DepositState};
use crate::item::{ItemId, SCANNER, SCANNER_MK2};
use crate::math::{sort_small_by_key, IVec3, Vec3};
use crate::sound;
use crate::tools::{self, ToolKind};
use crate::worldgen::{Bearing, WORLD_HEIGHT};
use crate::Game;

/// Each scanner, how far it finds deposits (whose centre must lie within this many blocks horizontally) and
/// whether it has the advanced readout. To add a scanner: an item, a `ToolKind::Scanner` row in `tools.rs`
/// and a row here.
pub const SCANNERS: [(ItemId, i32, bool); 2] = [(SCANNER, 48, false), (SCANNER_MK2, 96, true)];
/// The ores an advanced scanner's filter steps through (after "all"). To add an ore: a line here.
pub const FILTER_ORES: [BlockId; 11] = [
    COAL_ORE,
    IRON_ORE,
    COPPER_ORE,
    LIMESTONE,
    QUARTZ_ORE,
    BAUXITE_ORE,
    OIL_SAND,
    URANIUM_ORE,
    GAS_SHALE,
    CLAY,
    KAOLIN,
];
/// Seconds between a scanner's pings while `G` stays held.
const SCAN_COOLDOWN: f32 = 2.0;
/// Seconds of holding use on a block for a core sample.
const DRILL_SECONDS: f32 = 3.0;
/// A core sample covers deposits reaching within this many blocks of the drilled column.
const DRILL_REACH: i32 = 2;
const DRILL_SOUND_INTERVAL: f32 = 0.3;
/// Size bands, as the share of its tier's largest shape that a deposit still holds.
const BAND_MEDIUM: f32 = 0.35;
const BAND_LARGE: f32 = 0.65;
/// The largest radii product per tier (lode, vein, outcrop), from the shape ranges in `worldgen/ore.rs`.
const LARGEST: [f32; 3] = [460.0, 54.6, 12.2];

/// Scan record: ore, tier, dx, dz (from the player's feet), depth below the feet, size band (0 small,
/// 1 medium, 2 large), ore units left (about, rounded to whole units; exact once the deposit is worked),
/// minutes a full-speed mine (the tier's draw cap) takes to work it out.
pub const SCAN_FIELDS: usize = 8;
/// Core-sample record: ore, tier, blocks left, blocks at first, units left, top y, bottom y.
pub const DRILL_FIELDS: usize = 7;
pub const READING_SCAN: u8 = 1;
pub const READING_DRILL: u8 = 2;

/// The local player's latest reading and the devices' timers (presentation only).
#[derive(Default)]
pub struct Prospect {
    /// `READING_SCAN` or `READING_DRILL` (0 before the first reading).
    pub kind: u8,
    /// Scans list lodes first, then veins, then outcrops, nearest first; core samples go in ownership order.
    pub records: Vec<i32>,
    /// Where the reading was taken: the player's feet (scan) or the drilled block.
    pub origin: IVec3,
    /// The range of the scanner that took the latest scan.
    pub range: i32,
    /// Bumped with every new reading.
    pub seq: u32,
    /// The ore an advanced scanner's list is limited to (`None`: every ore).
    pub filter: Option<BlockId>,
    /// The deposits the latest scan found: a ping that finds the same ones keeps the reading.
    found: Vec<DepositKey>,
    cooldown: f32,
    /// The block being drilled and the seconds spent on it.
    drill: Option<(IVec3, f32)>,
    drill_sound: f32,
}

impl Prospect {
    /// 0..1 while a core sample is being drilled.
    pub fn drill_progress(&self) -> Option<f32> {
        self.drill.map(|(_, t)| t / DRILL_SECONDS)
    }
}

/// How far `item`, if it is a scanner, finds deposits.
pub fn scan_range_of(item: ItemId) -> Option<i32> {
    SCANNERS.iter().find(|s| s.0 == item).map(|s| s.1)
}

/// Whether `item` is a scanner with the advanced readout.
pub fn is_advanced(item: ItemId) -> bool {
    SCANNERS.iter().any(|s| s.0 == item && s.2)
}

/// A deposit the scanner found.
pub struct Found {
    pub deposit: Deposit,
    /// 0 small, 1 medium, 2 large.
    pub band: u8,
    /// Ore units left (an estimate from the shape unless the deposit is tracked).
    pub units: u32,
}

/// Exact figures for one deposit under a drilled column.
pub struct Sample {
    pub deposit: Deposit,
    pub remaining_blocks: u32,
    pub initial_blocks: u32,
    pub remaining_units: u32,
    pub top: i32,
    pub bottom: i32,
}

impl Game {
    /// Runs the prospecting device `G` works for one tick of `dt` seconds.
    pub(crate) fn update_prospecting(&mut self, dt: f32) {
        self.prospect.cooldown = (self.prospect.cooldown - dt).max(0.0);
        let held = self.device_item();
        let (using, pressed) = (self.left.using, self.left.pressed);
        let device = tools::device(held);
        if device != Some(ToolKind::CoreDrill) {
            self.prospect.drill = None;
        }
        match device {
            Some(ToolKind::Scanner) if pressed || (using && self.prospect.cooldown == 0.0) => self.ping(held, pressed),
            Some(ToolKind::CoreDrill) => self.update_drill(dt),
            _ => {}
        }
    }

    /// One scan from the player's feet with the scanner `held`; a new reading when `fresh` (a press of `G`) or when it
    /// finds other deposits.
    fn ping(&mut self, held: ItemId, fresh: bool) {
        self.prospect.cooldown = SCAN_COOLDOWN;
        let at = self.body().pos.floor();
        let range = scan_range_of(held).unwrap_or(SCANNERS[0].1);
        let found = self.scan(at, range);
        let keys: Vec<DepositKey> = found.iter().map(|f| f.deposit.key).collect();
        let p = &self.prospect;
        if !fresh && p.kind == READING_SCAN && p.range == range && p.found == keys {
            return;
        }
        self.prospect.range = range;
        self.prospect.found = keys;
        let r = &mut self.prospect.records;
        r.clear();
        for Found { deposit: d, band, units } in found {
            self.minimap.known.remember(&d);
            let (dx, dz, depth) = (d.center.x - at.x, d.center.z - at.z, at.y - d.center.y);
            let minutes = (units as f64 / (d.tier().draw_cap() * 60.0)).round() as i32;
            r.extend_from_slice(&[d.ore() as i32, d.tier() as i32, dx, dz, depth, band as i32]);
            r.extend_from_slice(&[units as i32, minutes]);
        }
        self.new_reading(READING_SCAN, at);
    }
    /// Every deposit, not worked out, whose centre lies within `range` blocks horizontally of `at`:
    /// lodes first, then veins, then outcrops, each nearest first.
    pub(crate) fn scan(&mut self, at: IVec3, range: i32) -> Vec<Found> {
        let lo = IVec3::new(at.x - range, 0, at.z - range);
        let hi = IVec3::new(at.x + range, WORLD_HEIGHT - 1, at.z + range);
        let mut found = Vec::new();
        for d in self.sim.world.generator_mut().deposits_touching(lo, hi) {
            if flat_dist2(d.center, at) > range * range {
                continue;
            }
            let (left, units) = match self.sim.factory.deposits.get(&d.key) {
                Some(st) if st.exhausted() => continue,
                Some(st) => (st.remaining_blocks as f32 / st.initial_blocks.max(1) as f32, st.remaining_units() as u32),
                None => (1.0, estimated_units(&d)),
            };
            found.push(Found { band: band(&d, left), deposit: d, units });
        }
        sort_small_by_key(&mut found, |f| (f.deposit.tier(), flat_dist2(f.deposit.center, at)));
        found
    }

    /// Exact figures for every deposit whose shape reaches within [`DRILL_REACH`] blocks of the column
    /// from `top` down to bedrock, in ownership order.
    pub(crate) fn core_sample(&mut self, top: IVec3) -> Vec<Sample> {
        let lo = IVec3::new(top.x - DRILL_REACH, 0, top.z - DRILL_REACH);
        let hi = IVec3::new(top.x + DRILL_REACH, top.y, top.z + DRILL_REACH);
        let world = &mut self.sim.world;
        let mut out = Vec::new();
        for d in world.generator_mut().deposits_touching(lo, hi) {
            if !reaches(&d, lo, hi) {
                continue;
            }
            let surveyed;
            let st = match self.sim.factory.deposits.get(&d.key) {
                Some(st) => st,
                None => {
                    surveyed = DepositState::survey(world, d);
                    &surveyed
                }
            };
            if st.initial_blocks == 0 {
                continue; // a shape generation never filled (overlapped or in unreplaceable ground)
            }
            let (bottom, top) = st.y_span();
            out.push(Sample {
                deposit: d,
                remaining_blocks: st.remaining_blocks,
                initial_blocks: st.initial_blocks,
                remaining_units: st.remaining_units() as u32,
                top,
                bottom,
            });
        }
        out
    }

    /// Holding `G` on a block with the core drill in the left hand: after [`DRILL_SECONDS`] on the same block, takes a
    /// core sample and releases the key.
    fn update_drill(&mut self, dt: f32) {
        let Some(hit) = self.target.filter(|_| self.left.using) else {
            self.prospect.drill = None;
            return;
        };
        let t = match self.prospect.drill {
            Some((b, t)) if b == hit.block => t + dt,
            _ => 0.0,
        };
        self.prospect.drill_sound -= dt;
        if self.prospect.drill_sound <= 0.0 {
            self.prospect.drill_sound = DRILL_SOUND_INTERVAL;
            let center = hit.block.as_vec3() + Vec3::new(0.5, 0.5, 0.5);
            self.play(sound::DIG, block::def(hit.id).sound, center, 0.7);
        }
        if t < DRILL_SECONDS {
            self.prospect.drill = Some((hit.block, t));
            return;
        }
        self.prospect.drill = None;
        self.left.using = false;
        let samples = self.core_sample(hit.block);
        let r = &mut self.prospect.records;
        r.clear();
        for s in samples {
            let d = &s.deposit;
            self.minimap.known.remember(d);
            let figures = [s.remaining_blocks as i32, s.initial_blocks as i32, s.remaining_units as i32];
            r.extend_from_slice(&[d.ore() as i32, d.tier() as i32]);
            r.extend_from_slice(&figures);
            r.extend_from_slice(&[s.top, s.bottom]);
        }
        self.new_reading(READING_DRILL, hit.block);
    }

    fn new_reading(&mut self, kind: u8, origin: IVec3) {
        let p = &mut self.prospect;
        p.kind = kind;
        p.origin = origin;
        p.seq = p.seq.wrapping_add(1);
    }
}

/// Size band of a deposit still holding `left` of its blocks: 0 small, 1 medium, 2 large.
fn band(d: &Deposit, left: f32) -> u8 {
    let share = d.radii[0] * d.radii[1] * d.radii[2] * left / LARGEST[d.tier() as usize];
    (share >= BAND_MEDIUM) as u8 + (share >= BAND_LARGE) as u8
}

/// The ore units an untouched deposit holds, estimated from its shape without generating it: the volume of
/// its ellipsoid (the ragged edge adds about 2%, the average block count measured over a few thousand
/// deposits) times its tier's grade.
fn estimated_units(d: &Deposit) -> u32 {
    let volume = 4.19 * 1.02 * d.radii[0] * d.radii[1] * d.radii[2];
    (volume * d.tier().grade() as f32) as u32
}

impl Game {
    /// Steps an advanced scanner's ore filter on to the next ore, or back to all. Returns whether `G` works one.
    pub(crate) fn cycle_scan_filter(&mut self) -> bool {
        if !is_advanced(self.device_item()) {
            return false;
        }
        let next = match self.prospect.filter {
            None => FILTER_ORES.first().copied(),
            Some(ore) => FILTER_ORES.iter().position(|&o| o == ore).and_then(|i| FILTER_ORES.get(i + 1)).copied(),
        };
        self.prospect.filter = next;
        true
    }
}

impl Game {
    /// The nearest ground that can hold `ore`, from where the latest scan was taken (a query on the generator's
    /// biome fields: `worldgen/bearing.rs`). An advanced scanner shows it when its filtered list comes up empty.
    pub(crate) fn ore_bearing_of(&self, ore: BlockId) -> Option<Bearing> {
        let at = self.prospect.origin;
        self.sim.world.generator().bearing_to(ore, at.x, at.z)
    }
}

/// Whether `d`'s shape takes in any block of the box `lo..=hi`.
fn reaches(d: &Deposit, lo: IVec3, hi: IVec3) -> bool {
    let (a, b) = d.bounds();
    let lo = IVec3::new(lo.x.max(a.x), lo.y.max(a.y), lo.z.max(a.z));
    let hi = IVec3::new(hi.x.min(b.x), hi.y.min(b.y), hi.z.min(b.z));
    (lo.y..=hi.y).any(|y| (lo.z..=hi.z).any(|z| (lo.x..=hi.x).any(|x| d.contains(IVec3::new(x, y, z)))))
}

fn flat_dist2(p: IVec3, at: IVec3) -> i32 {
    let (dx, dz) = (p.x - at.x, p.z - at.z);
    dx * dx + dz * dz
}

#[cfg(test)]
mod tests;

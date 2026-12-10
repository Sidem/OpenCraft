//! Compact per-field core record (`FARM-FIELD`): tracks bounds, active crop, thermal schedule, soil moisture
//! (ATMOS rain − evapotranspiration + adjacent water channels/flooded paddies), and cached deterministic sky exposure
//! (shade from overhead roofs, cliffs or tree canopies).
//!
//! Invariants: fields are never per-block timers and never edit blocks while growing (0 remeshes). Spatial caches
//! (`cells`, `water_edges`, `sky_exposure`) refresh only on creation or relevant `Sim::block_changed` events using
//! `World::block_anywhere_or_generate`.

use crate::block::FARMLAND;
use crate::daytime::DAY_TICKS;
use crate::item::ItemId;
use crate::math::IVec3;
use crate::weather::{Atmosphere, Climate};
use crate::world::World;

use super::crops::CropId;
use super::env::{
    column_sky_exposure, has_water_seepage, is_water_block, next_day_moisture, SKY_SCAN_HEIGHT, WATER_SEEP_RADIUS,
};
use super::soil::{fertiliser_of_item, items_to_ha_inputs, Limiting, Soil, SoilInputs, REAL_PARAMS};
use super::thermal::{harvest_yield, schedule_crop};

/// Maximum horizontal span of a player-tilled hand plot (8 × 8 cells).
pub const MAX_HAND_SPAN: i32 = 8;
/// Initial soil moisture of newly tilled farmland (thousandths of field capacity).
pub const INITIAL_MOISTURE: u16 = 700;

/// Ownership kind of a field record.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u8)]
pub enum FieldKind {
    Hand = 0,
    Machine = 1,
}

impl FieldKind {
    pub const fn from_u8(v: u8) -> Option<FieldKind> {
        match v {
            0 => Some(FieldKind::Hand),
            1 => Some(FieldKind::Machine),
            _ => None,
        }
    }
}

/// Lifecycle state of the crop on a field.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u8)]
pub enum FieldStatus {
    Fallow = 0,
    Waiting = 1,
    Growing = 2,
    Ripe = 3,
    Frosted = 4,
}

impl FieldStatus {
    pub const fn from_u8(v: u8) -> Option<FieldStatus> {
        match v {
            0 => Some(FieldStatus::Fallow),
            1 => Some(FieldStatus::Waiting),
            2 => Some(FieldStatus::Growing),
            3 => Some(FieldStatus::Ripe),
            4 => Some(FieldStatus::Frosted),
            _ => None,
        }
    }
}

/// One compact agricultural field record.
#[derive(Clone, Debug, PartialEq)]
pub struct Field {
    pub id: u32,
    /// Minimum `(x, y, z)` cell corner of the flat field bounding rectangle.
    pub min: IVec3,
    /// Horizontal extents along `+X` and `+Z` (`1..=64`).
    pub width: u8,
    pub depth: u8,
    pub kind: FieldKind,
    /// Cached count of planted `FARMLAND` blocks inside the rectangle.
    pub cells: u16,
    /// Per-cell occupancy bitmask (`bit = dz * 8 + dx`) for `Hand` plots (≤8×8); `u64::MAX` for `Machine` fields.
    pub planted_mask: u64,
    pub crop: Option<CropId>,
    pub status: FieldStatus,
    pub sown_tick: u64,
    pub active_start_tick: u64,
    pub ripe_tick: u64,
    pub frost_tick: u64,
    /// Current soil moisture (`0..=1000`, thousandths of field capacity).
    pub moisture: u16,
    /// Cached irrigation contact weight (`0..=2*cells`; 1 per adjacent water channel, 2 per flooded paddy cell).
    pub water_edges: u16,
    /// Cached overhead sky/glass exposure (`0..=1000`; solid roofs/cliffs = 0, tree leaves = 400, open/glass = 1000).
    pub sky_exposure: u16,
    /// Accumulated daily moisture yield factor while growing.
    pub moisture_sum: u32,
    pub moisture_days: u16,
    /// Last game day on which daily weather/moisture ran.
    pub last_day: u64,
    /// 7-pool Broadbalk soil nutrient state (`FARM-SOIL`, kg/ha).
    pub soil: Soil,
    /// Pending fertiliser applied before the next harvest (kg/ha and fresh tonnes FYM/ha).
    pub pending_n: f32,
    pub pending_fresh_n: f32,
    pub pending_p: f32,
    pub pending_k: f32,
    pub pending_fym_t: f32,
    /// Last Liebig-limiting factor recorded at harvest (`FARM-SOIL`).
    pub last_limit: Limiting,
    /// Cached stepped soil factor (`0..=1000`, `0` = not yet stepped) while hand-harvesting cells of one ripe crop.
    pub harvest_soil_factor: u16,
}

impl Field {
    pub fn new(id: u32, min: IVec3, width: u8, depth: u8, kind: FieldKind, tick: u64) -> Field {
        Field {
            id,
            min,
            width,
            depth,
            kind,
            cells: 0,
            planted_mask: if kind == FieldKind::Machine { u64::MAX } else { 0 },
            crop: None,
            status: FieldStatus::Fallow,
            sown_tick: 0,
            active_start_tick: 0,
            ripe_tick: 0,
            frost_tick: 0,
            moisture: INITIAL_MOISTURE,
            water_edges: 0,
            sky_exposure: 1000,
            moisture_sum: 0,
            moisture_days: 0,
            last_day: tick / DAY_TICKS,
            soil: Soil::virgin_grassland(),
            pending_n: 0.0,
            pending_fresh_n: 0.0,
            pending_p: 0.0,
            pending_k: 0.0,
            pending_fym_t: 0.0,
            last_limit: Limiting::Climate,
            harvest_soil_factor: 0,
        }
    }

    /// Pending fertiliser inputs queued on this field for the next harvest step.
    pub fn pending_inputs(&self) -> SoilInputs {
        SoilInputs {
            n: f64::from(self.pending_n),
            fresh_n: f64::from(self.pending_fresh_n),
            p: f64::from(self.pending_p),
            k: f64::from(self.pending_k),
            fym_t: f64::from(self.pending_fym_t),
            straw_off: true,
        }
    }

    /// Spreads `count` items of a fertiliser onto this field, adding their kg/ha nutrient load to pending inputs.
    pub fn apply_fertiliser(&mut self, item: ItemId, count: u32) -> bool {
        let Some(spec) = fertiliser_of_item(item) else { return false };
        if count == 0 {
            return false;
        }
        let add = items_to_ha_inputs(spec, count, self.cells.max(1));
        self.pending_n = (self.pending_n + add.n as f32).min(2000.0);
        self.pending_fresh_n = (self.pending_fresh_n + add.fresh_n as f32).min(4000.0);
        self.pending_p = (self.pending_p + add.p as f32).min(2000.0);
        self.pending_k = (self.pending_k + add.k as f32).min(4000.0);
        true
    }

    /// Live `(N%, P%, K%, limiting)` soil adequacy bars (`0..=100` each) for HUD and `LOGIC-CTRL` sensors.
    pub fn soil_bars(&self) -> (u8, u8, u8, Limiting) {
        self.soil.preview_bars(self.crop, self.pending_inputs(), &REAL_PARAMS)
    }

    /// Steps the 7-pool Broadbalk soil once for `crop`, consuming pending inputs and returning yield factor (`0..=1000`).
    pub fn step_harvest_soil(&mut self, crop: CropId) -> u32 {
        let inp = self.pending_inputs();
        self.pending_n = 0.0;
        self.pending_fresh_n = 0.0;
        self.pending_p = 0.0;
        self.pending_k = 0.0;
        self.pending_fym_t = 0.0;
        let yr = self.soil.step_crop(crop.spec(), inp, &REAL_PARAMS);
        self.last_limit = yr.limit;
        let ymax_t = (f64::from(crop.spec().ymax_kg_ha) / 1000.0).max(0.001);
        ((yr.yield_t / ymax_t) * 1000.0).round().clamp(50.0, 1000.0) as u32
    }

    #[inline]
    pub fn max_x(&self) -> i32 {
        self.min.x + i32::from(self.width) - 1
    }

    #[inline]
    pub fn max_z(&self) -> i32 {
        self.min.z + i32::from(self.depth) - 1
    }

    /// True if `pos` lies inside this field's flat farmland rectangle.
    #[inline]
    pub fn contains_cell(&self, pos: IVec3) -> bool {
        pos.y == self.min.y
            && pos.x >= self.min.x
            && pos.x <= self.max_x()
            && pos.z >= self.min.z
            && pos.z <= self.max_z()
    }

    /// True if a block edit at `pos` could affect this field's cells, water channels, or overhead shade.
    #[inline]
    pub fn affected_by(&self, pos: IVec3) -> bool {
        if pos.y == self.min.y {
            return pos.x >= self.min.x - WATER_SEEP_RADIUS
                && pos.x <= self.max_x() + WATER_SEEP_RADIUS
                && pos.z >= self.min.z - WATER_SEEP_RADIUS
                && pos.z <= self.max_z() + WATER_SEEP_RADIUS;
        }
        if pos.y == self.min.y + 1 {
            return pos.x >= self.min.x - 1
                && pos.x <= self.max_x() + 1
                && pos.z >= self.min.z - 1
                && pos.z <= self.max_z() + 1;
        }
        pos.y > self.min.y
            && pos.y <= self.min.y + SKY_SCAN_HEIGHT
            && pos.x >= self.min.x
            && pos.x <= self.max_x()
            && pos.z >= self.min.z
            && pos.z <= self.max_z()
    }

    /// Center column of the field, used for climate and weather lookups.
    pub fn center(&self) -> IVec3 {
        IVec3::new(self.min.x + i32::from(self.width) / 2, self.min.y, self.min.z + i32::from(self.depth) / 2)
    }

    /// Normalized growth progress (`0.0..=1.0`) at `tick`, for rendering and HUD readouts.
    pub fn growth_progress(&self, tick: u64) -> f32 {
        match self.status {
            FieldStatus::Fallow | FieldStatus::Waiting => 0.0,
            FieldStatus::Ripe => 1.0,
            FieldStatus::Growing | FieldStatus::Frosted => {
                if self.ripe_tick > self.active_start_tick && tick >= self.active_start_tick {
                    let span = (self.ripe_tick - self.active_start_tick) as f64;
                    let done = (tick.saturating_sub(self.active_start_tick)) as f64;
                    (done / span).clamp(0.0, 1.0) as f32
                } else {
                    0.0
                }
            }
        }
    }

    /// Bit corresponding to `pos` in `planted_mask` (`Hand` plots ≤8×8), or `None` if outside bounds.
    #[inline]
    pub fn cell_bit(&self, pos: IVec3) -> Option<u64> {
        if !self.contains_cell(pos) {
            return None;
        }
        if self.kind == FieldKind::Machine {
            return Some(1);
        }
        let dx = (pos.x - self.min.x) as u32;
        let dz = (pos.z - self.min.z) as u32;
        (dx < 8 && dz < 8).then(|| 1u64 << (dz * 8 + dx))
    }

    /// True if `pos` is an actively planted cell of this field.
    #[inline]
    pub fn has_cell(&self, pos: IVec3) -> bool {
        self.cell_bit(pos).is_some_and(|bit| self.kind == FieldKind::Machine || (self.planted_mask & bit) != 0)
    }

    /// Expands this `Hand` field's bounding rectangle to include `pos` and sets `pos`'s planted bit.
    pub fn insert_hand_cell(&mut self, pos: IVec3) {
        let new_min_x = self.min.x.min(pos.x);
        let new_min_z = self.min.z.min(pos.z);
        let new_max_x = self.max_x().max(pos.x);
        let new_max_z = self.max_z().max(pos.z);
        let shift_x = (self.min.x - new_min_x) as u32;
        let shift_z = (self.min.z - new_min_z) as u32;
        if shift_x > 0 || shift_z > 0 {
            let mut next = 0u64;
            for dz in 0..u32::from(self.depth) {
                for dx in 0..u32::from(self.width) {
                    if (self.planted_mask & (1u64 << (dz * 8 + dx))) != 0 {
                        next |= 1u64 << ((dz + shift_z) * 8 + (dx + shift_x));
                    }
                }
            }
            self.planted_mask = next;
        }
        self.min = IVec3::new(new_min_x, self.min.y, new_min_z);
        self.width = (new_max_x - new_min_x + 1) as u8;
        self.depth = (new_max_z - new_min_z + 1) as u8;
        if let Some(bit) = self.cell_bit(pos) {
            self.planted_mask |= bit;
        }
    }

    /// Recomputes cached `cells`, `water_edges`, and `sky_exposure` deterministically from `world`.
    pub fn refresh_caches(&mut self, world: &mut World) {
        let (mut cells, mut water_edges, mut sky_sum) = (0u16, 0u16, 0u32);
        for dz in 0..i32::from(self.depth) {
            for dx in 0..i32::from(self.width) {
                let p = IVec3::new(self.min.x + dx, self.min.y, self.min.z + dz);
                let bit = if self.kind == FieldKind::Hand { 1u64 << ((dz as u32) * 8 + (dx as u32)) } else { 0 };
                if self.kind == FieldKind::Hand && (self.planted_mask & bit) == 0 {
                    continue;
                }
                if world.block_anywhere_or_generate(p) != FARMLAND {
                    if self.kind == FieldKind::Hand {
                        self.planted_mask &= !bit;
                    }
                    continue;
                }
                cells = cells.saturating_add(1);
                let above = world.block_anywhere_or_generate(IVec3::new(p.x, p.y + 1, p.z));
                if is_water_block(above) {
                    water_edges = water_edges.saturating_add(2);
                } else if has_water_seepage(world, p) {
                    water_edges = water_edges.saturating_add(1);
                }
                sky_sum += column_sky_exposure(world, p);
            }
        }
        self.cells = cells;
        self.water_edges = water_edges;
        self.sky_exposure = if cells > 0 { (sky_sum / u32::from(cells)) as u16 } else { 0 };
    }

    /// Sows `crop` on this field at `tick`, immediately scheduling thermal emergence, ripening, or frost.
    pub fn sow(&mut self, world: &World, crop: CropId, tick: u64) {
        let c = self.center();
        let climate = Climate::at(world.generator(), c.x, c.z);
        let sched = schedule_crop(climate, c.y, tick, crop, self.sky_exposure);
        self.crop = Some(crop);
        self.sown_tick = tick;
        self.active_start_tick = sched.active_start_tick;
        self.ripe_tick = sched.ripe_tick;
        self.frost_tick = sched.frost_tick;
        self.moisture_sum = 0;
        self.moisture_days = 0;
        self.last_day = tick / DAY_TICKS;
        self.status = if sched.active_start_tick == 0 || tick < sched.active_start_tick {
            FieldStatus::Waiting
        } else {
            FieldStatus::Growing
        };
    }

    /// Recomputes thermal schedule after overhead sky exposure changes while a crop is waiting or growing.
    pub fn reschedule_for_light(&mut self, world: &World, tick: u64) {
        let Some(crop) = self.crop else { return };
        if !matches!(self.status, FieldStatus::Waiting | FieldStatus::Growing) {
            return;
        }
        let c = self.center();
        let climate = Climate::at(world.generator(), c.x, c.z);
        let base_tick = if self.status == FieldStatus::Waiting { self.sown_tick } else { self.active_start_tick };
        let sched = schedule_crop(climate, c.y, base_tick, crop, self.sky_exposure);
        self.active_start_tick = sched.active_start_tick;
        self.ripe_tick = sched.ripe_tick;
        self.frost_tick = sched.frost_tick;
        if sched.active_start_tick == 0 || tick < sched.active_start_tick {
            self.status = FieldStatus::Waiting;
        } else if self.frost_tick > 0 && tick >= self.frost_tick {
            self.status = FieldStatus::Frosted;
        } else if self.ripe_tick > 0 && tick >= self.ripe_tick {
            self.status = FieldStatus::Ripe;
        } else {
            self.status = FieldStatus::Growing;
        }
    }

    /// Advances status transitions (Waiting → Growing → Ripe/Frosted) at `tick`. O(1), zero block edits.
    pub fn step_status(&mut self, tick: u64) {
        match self.status {
            FieldStatus::Waiting => {
                if self.active_start_tick > 0 && tick >= self.active_start_tick {
                    self.status = FieldStatus::Growing;
                    if self.frost_tick > 0 && tick >= self.frost_tick {
                        self.status = FieldStatus::Frosted;
                    } else if self.ripe_tick > 0 && tick >= self.ripe_tick {
                        self.status = FieldStatus::Ripe;
                    }
                }
            }
            FieldStatus::Growing => {
                if self.frost_tick > 0 && tick >= self.frost_tick {
                    self.status = FieldStatus::Frosted;
                } else if self.ripe_tick > 0 && tick >= self.ripe_tick {
                    self.status = FieldStatus::Ripe;
                }
            }
            FieldStatus::Fallow | FieldStatus::Ripe | FieldStatus::Frosted => {}
        }
    }

    /// Daily weather and soil moisture update (ATMOS rain − evapotranspiration + water channel seepage).
    pub fn step_day(&mut self, world: &World, atmosphere: &Atmosphere, tick: u64) {
        let day = tick / DAY_TICKS;
        if day <= self.last_day {
            return;
        }
        self.last_day = day;
        self.moisture =
            next_day_moisture(world, atmosphere, self.center(), tick, self.moisture, self.cells, self.water_edges);
        if self.status == FieldStatus::Growing {
            if let Some(crop) = self.crop {
                self.moisture_sum += crop.spec().moisture_factor(self.moisture);
                self.moisture_days = self.moisture_days.saturating_add(1);
            }
        }
    }

    /// Active piped sprinkler irrigation (`FARM-HARVEST`): raises soil moisture toward optimal capacity without
    /// waterlogging dryland crops (850 max for dryland, 980 for paddy rice).
    pub fn irrigate(&mut self, gain: u16) -> bool {
        let cap = if self.crop.is_some_and(|c| c.spec().paddy) { 980 } else { 850 };
        if self.moisture >= cap {
            return false;
        }
        self.moisture = self.moisture.saturating_add(gain).min(cap);
        true
    }

    /// Computes full-field 100%-recovery machine harvest yield for a ripe (or frosted) field without mutating soil.
    pub fn machine_yield(&self) -> Option<(CropId, u32, u32)> {
        let crop = self.crop?;
        if self.cells == 0 {
            return None;
        }
        match self.status {
            FieldStatus::Ripe => {
                let mf = if self.moisture_days > 0 {
                    self.moisture_sum / u32::from(self.moisture_days)
                } else {
                    crop.spec().moisture_factor(self.moisture)
                };
                let sf = self.soil.preview_yield_factor(crop, self.pending_inputs(), &REAL_PARAMS).max(50);
                let (main, straw) = harvest_yield(crop, self.cells, mf, sf, 100);
                Some((crop, main, straw))
            }
            FieldStatus::Frosted => Some((crop, 0, 0)),
            _ => None,
        }
    }

    /// Resets a harvested or cleared machine field back to fallow (stepping soil pools if `step_soil` is true).
    pub fn clear_to_fallow(&mut self) {
        if self.status == FieldStatus::Ripe {
            if let Some(crop) = self.crop {
                self.step_harvest_soil(crop);
            }
        }
        self.crop = None;
        self.status = FieldStatus::Fallow;
        self.sown_tick = 0;
        self.active_start_tick = 0;
        self.ripe_tick = 0;
        self.frost_tick = 0;
        self.moisture_sum = 0;
        self.moisture_days = 0;
        self.harvest_soil_factor = 0;
    }

    /// Harvests one planted cell at `pos` on a ripe (or frosted) field, returning `(crop, main_items, straw_items)`.
    pub fn harvest_cell(&mut self, pos: IVec3, recovery_pct: u64) -> Option<(CropId, u32, u32)> {
        let crop = self.crop?;
        let bit = self.cell_bit(pos)?;
        if self.kind == FieldKind::Hand && (self.planted_mask & bit) == 0 {
            return None;
        }
        let out = match self.status {
            FieldStatus::Ripe => {
                let mf = if self.moisture_days > 0 {
                    self.moisture_sum / u32::from(self.moisture_days)
                } else {
                    crop.spec().moisture_factor(self.moisture)
                };
                let sf = if self.harvest_soil_factor > 0 {
                    u32::from(self.harvest_soil_factor)
                } else {
                    let s = self.step_harvest_soil(crop);
                    self.harvest_soil_factor = s as u16;
                    s
                };
                let (main, straw) = harvest_yield(crop, 1, mf, sf, recovery_pct);
                Some((crop, main, straw))
            }
            FieldStatus::Frosted => Some((crop, 0, 0)),
            _ => None,
        }?;
        if self.kind == FieldKind::Hand {
            self.planted_mask &= !bit;
            self.cells = self.planted_mask.count_ones() as u16;
        }
        Some(out)
    }
}

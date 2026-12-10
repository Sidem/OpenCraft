//! Agricultural fields and crop growth (`FARM-FIELD`, core state on `Sim`): flat farmland plots tracked as compact
//! records instead of per-block timers. Growing crops perform zero block edits and zero chunk remeshes.
//!
//! Invariants: fields live in `Sim::farms`, sorted by ascending `id`, updated deterministically in `Sim::step`
//! (status transitions + staggered daily ATMOS moisture check) and on `Sim::block_changed`. Hand plots automatically
//! group connected flat `FARMLAND` cells up to `MAX_HAND_SPAN × MAX_HAND_SPAN` (8×8).
//! To extend: add machines (`FARM-HARVEST`), 7-pool soil nutrients (`FARM-SOIL`), or greenhouse modifiers (`FARM-GLASS`).

use crate::block::{self, BlockId, DIRT, FARMLAND};
use crate::daytime::DAY_TICKS;
use crate::item::{self, ItemId};
use crate::math::IVec3;
use crate::weather::Atmosphere;
use crate::world::World;

pub mod crops;
mod env;
pub mod field;
pub mod greenhouse;
mod harvest;
mod save;
pub mod soil;
pub mod thermal;

#[cfg(test)]
mod tests;

pub use crops::{crop_of_item, CropId, HAND_RECOVERY_PCT};
use field::MAX_HAND_SPAN;
pub use field::{Field, FieldKind, FieldStatus};
pub use soil::{is_fertiliser, Limiting, Soil};

/// World-wide collection of agricultural field records (`Sim::farms`).
#[derive(Default, Clone, Debug)]
pub struct Farms {
    pub fields: Vec<Field>,
    pub(super) next_id: u32,
}

impl Farms {
    /// Finds the field owning `pos`, preferring an actively planted field over a fallow soil record.
    pub fn field_at(&self, pos: IVec3) -> Option<&Field> {
        self.fields
            .iter()
            .find(|f| f.crop.is_some() && f.has_cell(pos))
            .or_else(|| self.fields.iter().find(|f| f.has_cell(pos)))
    }

    /// Finds an actively planted field owning `pos`, if any.
    fn planted_field_at(&self, pos: IVec3) -> Option<&Field> {
        self.fields.iter().find(|f| f.crop.is_some() && f.has_cell(pos))
    }

    /// Whether `b` is flat natural soil/turf that can be tilled into `FARMLAND`.
    pub fn tillable_ground(b: BlockId) -> bool {
        b == DIRT || block::is_turf(b)
    }

    /// Tills `pos` into `FARMLAND` if it is tillable ground with replaceable space above it.
    /// Fallow farmland needs no core field record until sown or fertilised (0 bytes saved).
    pub fn till(&mut self, world: &mut World, pos: IVec3) -> Option<BlockId> {
        let old = world.block_anywhere_or_generate(pos);
        if !Self::tillable_ground(old) {
            return None;
        }
        let above = world.block_anywhere_or_generate(IVec3::new(pos.x, pos.y + 1, pos.z));
        if !block::replaceable(above) {
            return None;
        }
        world.set_block_anywhere(pos, FARMLAND);
        Some(old)
    }

    /// Seed items needed to sow one farmland cell at `pos` (`None` if not fallow `FARMLAND`).
    pub fn sow_seed_cost(&self, world: &mut World, pos: IVec3, crop: CropId) -> Option<u32> {
        if world.block_anywhere_or_generate(pos) != FARMLAND || self.planted_field_at(pos).is_some() {
            return None;
        }
        Some(crop.spec().seed_items(1))
    }

    /// Sows `crop` onto the single farmland cell `pos` at `tick`, preserving any existing fallow soil pools on `pos`
    /// and merging into an adjacent same-crop hand patch sown recently (≤8×8).
    pub fn commit_sow(&mut self, world: &mut World, pos: IVec3, crop: CropId, tick: u64) -> bool {
        if world.block_anywhere_or_generate(pos) != FARMLAND || self.planted_field_at(pos).is_some() {
            return false;
        }
        // Carry over existing depleted/fertilised soil pools from any fallow hand plot covering `pos`.
        let mut carried: Option<(Soil, f32, f32, f32, f32, f32, u16)> = None;
        if let Some(fi) =
            self.fields.iter().position(|f| f.kind == FieldKind::Hand && f.crop.is_none() && f.has_cell(pos))
        {
            let f = &mut self.fields[fi];
            carried =
                Some((f.soil, f.pending_n, f.pending_fresh_n, f.pending_p, f.pending_k, f.pending_fym_t, f.moisture));
            if let Some(bit) = f.cell_bit(pos) {
                f.planted_mask &= !bit;
                f.cells = f.planted_mask.count_ones() as u16;
            }
            if f.planted_mask == 0 {
                self.fields.remove(fi);
            }
        }
        if let Some(idx) = self.find_mergeable_hand_patch(pos, crop, tick) {
            let f = &mut self.fields[idx];
            let old_env = (f.sky_exposure, f.enclosed, f.glass_permille);
            f.insert_hand_cell(pos);
            f.refresh_caches(world);
            if (f.sky_exposure, f.enclosed, f.glass_permille) != old_env {
                f.reschedule_for_env(world, tick);
            }
            return true;
        }
        let id = self.alloc_id();
        let mut f = Field::new(id, pos, 1, 1, FieldKind::Hand, tick);
        if let Some((soil, pn, pfn, pp, pk, pfym, moist)) = carried {
            f.soil = soil;
            f.pending_n = pn;
            f.pending_fresh_n = pfn;
            f.pending_p = pp;
            f.pending_k = pk;
            f.pending_fym_t = pfym;
            f.moisture = moist;
        }
        f.planted_mask = 1;
        f.refresh_caches(world);
        f.sow(world, crop, tick);
        self.fields.push(f);
        true
    }

    /// Applies `count` items of a fertiliser (`WOOD_ASH`, `STRAW`, `SOYMEAL`) to the farmland field at `pos`,
    /// creating a fallow hand soil record if `pos` is freshly tilled `FARMLAND`.
    pub fn fertilize(&mut self, world: &mut World, pos: IVec3, item: ItemId, count: u32, tick: u64) -> bool {
        if !is_fertiliser(item) || count == 0 || world.block_anywhere_or_generate(pos) != FARMLAND {
            return false;
        }
        if let Some(idx) = self
            .fields
            .iter()
            .position(|f| f.crop.is_some() && f.has_cell(pos))
            .or_else(|| self.fields.iter().position(|f| f.has_cell(pos)))
        {
            return self.fields[idx].apply_fertiliser(item, count);
        }
        let id = self.alloc_id();
        let mut f = Field::new(id, pos, 1, 1, FieldKind::Hand, tick);
        f.planted_mask = 1;
        f.refresh_caches(world);
        let ok = f.apply_fertiliser(item, count);
        self.fields.push(f);
        ok
    }

    /// Hand-harvests one ripe (or clears one frosted) cell at `pos`, returning `(main_item, main_count, straw_count)`.
    /// Also harvests untouched v16 wild volunteer crops beside ruins (`FARM-WILD`), recording a compact fallow field
    /// so each wild cell can only be harvested once without replanting.
    /// Retains depleted soil pools as a fallow field record once the last cell is harvested so N/P/K persists across crops.
    pub fn harvest(
        &mut self,
        world: &mut World,
        pos: IVec3,
        recovery_pct: u64,
        tick: u64,
    ) -> Option<(ItemId, u32, u32)> {
        if let Some(idx) = self.fields.iter().position(|f| f.crop.is_some() && f.has_cell(pos)) {
            let (crop, main, straw) = self.fields[idx].harvest_cell(pos, recovery_pct)?;
            if self.fields[idx].kind == FieldKind::Hand && self.fields[idx].planted_mask == 0 {
                let f = &mut self.fields[idx];
                // Restore all remaining FARMLAND cells in the patch as a fallow soil record so Broadbalk N/P/K persists!
                let mut mask = 0u64;
                for dz in 0..i32::from(f.depth.min(8)) {
                    for dx in 0..i32::from(f.width.min(8)) {
                        let p = IVec3::new(f.min.x + dx, f.min.y, f.min.z + dz);
                        if world.block_anywhere_or_generate(p) == FARMLAND {
                            mask |= 1u64 << ((dz as u32) * 8 + (dx as u32));
                        }
                    }
                }
                if mask == 0 {
                    self.fields.remove(idx);
                } else {
                    f.crop = None;
                    f.status = FieldStatus::Fallow;
                    f.sown_tick = 0;
                    f.active_start_tick = 0;
                    f.ripe_tick = 0;
                    f.frost_tick = 0;
                    f.moisture_sum = 0;
                    f.moisture_days = 0;
                    f.harvest_soil_factor = 0;
                    f.planted_mask = mask;
                    f.refresh_caches(world);
                }
            } else {
                self.fields[idx].refresh_caches(world);
            }
            return Some((crop.spec().item, main, straw));
        }
        // Untouched wild volunteer crop cell beside a v16 ruin (`FARM-WILD`).
        if self.field_at(pos).is_some() || world.block_anywhere_or_generate(pos) != FARMLAND {
            return None;
        }
        let crop = world.generator().wild_crop_at(pos)?;
        self.claim_fallow_cell(world, pos, tick);
        let spec = crop.spec();
        let seed = (spec.seed_items(1) * 2).max(4);
        let straw = if spec.straw_tenths > 0 { 2 } else { 0 };
        Some((spec.item, seed, straw))
    }

    /// Records `pos` inside a compact fallow `FieldKind::Hand` record (merging with adjacent fallow hand plots ≤8×8)
    /// so harvested wild cells are marked claimed without spawning one record per cell.
    fn claim_fallow_cell(&mut self, world: &mut World, pos: IVec3, tick: u64) {
        const DIRS: [(i32, i32); 4] = [(1, 0), (-1, 0), (0, 1), (0, -1)];
        for f in &mut self.fields {
            if f.kind != FieldKind::Hand || f.crop.is_some() || f.min.y != pos.y {
                continue;
            }
            let touches = DIRS.iter().any(|&(dx, dz)| f.has_cell(IVec3::new(pos.x + dx, pos.y, pos.z + dz)));
            if !touches {
                continue;
            }
            let min_x = f.min.x.min(pos.x);
            let max_x = f.max_x().max(pos.x);
            let min_z = f.min.z.min(pos.z);
            let max_z = f.max_z().max(pos.z);
            if max_x - min_x < MAX_HAND_SPAN && max_z - min_z < MAX_HAND_SPAN {
                f.insert_hand_cell(pos);
                f.refresh_caches(world);
                return;
            }
        }
        let id = self.alloc_id();
        let mut f = Field::new(id, pos, 1, 1, FieldKind::Hand, tick);
        f.planted_mask = 1;
        f.refresh_caches(world);
        self.fields.push(f);
    }

    /// Finds the `FieldKind::Machine` record owned by a Farm Depot whose patch starts at `min`.
    pub fn find_machine_field_mut(&mut self, min: IVec3) -> Option<&mut Field> {
        self.fields.iter_mut().find(|f| f.kind == FieldKind::Machine && f.min == min)
    }

    /// Finds or creates the `FieldKind::Machine` record at `(min, width, depth)` and refreshes its spatial caches.
    pub fn ensure_machine_field(
        &mut self,
        world: &mut World,
        min: IVec3,
        width: u8,
        depth: u8,
        tick: u64,
    ) -> &mut Field {
        if let Some(idx) = self.fields.iter().position(|f| f.kind == FieldKind::Machine && f.min == min) {
            self.fields[idx].width = width;
            self.fields[idx].depth = depth;
            self.fields[idx].refresh_caches(world);
            return &mut self.fields[idx];
        }
        let id = self.alloc_id();
        let mut f = Field::new(id, min, width, depth, FieldKind::Machine, tick);
        f.refresh_caches(world);
        self.fields.push(f);
        self.fields.last_mut().expect("just pushed")
    }

    /// Removes the `FieldKind::Machine` record anchored at `min` when its Farm Depot is dismantled or rotated.
    pub fn remove_machine_field(&mut self, min: IVec3) {
        self.fields.retain(|f| !(f.kind == FieldKind::Machine && f.min == min));
    }

    /// Active piped sprinkler irrigation: raises soil moisture on every field intersecting the horizontal square
    /// `[origin.x - radius..=origin.x + radius, origin.z - radius..=origin.z + radius]` at or slightly below `origin.y`.
    /// Returns how many fields actually gained moisture.
    pub fn irrigate_radius(&mut self, origin: IVec3, radius: i32, gain: u16) -> u32 {
        let mut watered = 0u32;
        for f in &mut self.fields {
            if f.min.y > origin.y || f.min.y < origin.y - 2 {
                continue;
            }
            let hit_x = f.max_x() >= origin.x - radius && f.min.x <= origin.x + radius;
            let hit_z = f.max_z() >= origin.z - radius && f.min.z <= origin.z + radius;
            if hit_x && hit_z && f.irrigate(gain) {
                watered += 1;
            }
        }
        watered
    }

    /// Active full-spectrum Grow Light (`LOGIC-CTRL` & `FARM-GLASS`): lifts shaded or indoor fields within `radius`
    /// horizontally (up to `max_drop` blocks below `origin`) to full effective light (`1000`) while powered;
    /// automatically expires if the Grow Light loses power.
    pub fn apply_grow_light(&mut self, world: &World, origin: IVec3, radius: i32, max_drop: i32, tick: u64) -> u32 {
        let mut lit = 0u32;
        for f in &mut self.fields {
            if f.min.y > origin.y || f.min.y < origin.y - max_drop {
                continue;
            }
            let hit_x = f.max_x() >= origin.x - radius && f.min.x <= origin.x + radius;
            let hit_z = f.max_z() >= origin.z - radius && f.min.z <= origin.z + radius;
            if hit_x && hit_z {
                f.light_tick = tick;
                if !f.grow_lit {
                    f.grow_lit = true;
                    f.reschedule_for_env(world, tick);
                }
                lit += 1;
            }
        }
        lit
    }

    /// Active electric Greenhouse Heater (`FARM-GLASS`): warms fields within `radius` horizontally (`±max_vert`
    /// vertically) by `+18.0 °C` inside a sealed enclosure (`+2.0 °C` outdoors); automatically expires when unpowered.
    pub fn apply_heater(&mut self, world: &World, origin: IVec3, radius: i32, max_vert: i32, tick: u64) -> u32 {
        let mut warmed = 0u32;
        for f in &mut self.fields {
            if (f.min.y - origin.y).abs() > max_vert {
                continue;
            }
            let hit_x = f.max_x() >= origin.x - radius && f.min.x <= origin.x + radius;
            let hit_z = f.max_z() >= origin.z - radius && f.min.z <= origin.z + radius;
            if hit_x && hit_z {
                let boost = if f.enclosed {
                    greenhouse::ACTIVE_HEATER_ENCLOSED_TENTHS
                } else {
                    greenhouse::ACTIVE_HEATER_OPEN_TENTHS
                };
                f.heat_tick = tick;
                if f.heat_tenths != boost {
                    f.heat_tenths = boost;
                    f.reschedule_for_env(world, tick);
                }
                warmed += 1;
            }
        }
        warmed
    }

    /// Advances all fields by one simulation tick: O(N) fast check for status transitions, active heater/grow-light
    /// power leases, plus staggered daily weather. Zero per-tick flood-fill.
    pub fn step(&mut self, world: &World, atmosphere: &Atmosphere, tick: u64) {
        let phase = tick % DAY_TICKS;
        for f in &mut self.fields {
            let mut env_changed = false;
            if f.heat_tenths > 0 && tick > f.heat_tick.saturating_add(1) {
                f.heat_tenths = 0;
                env_changed = true;
            }
            if f.grow_lit && tick > f.light_tick.saturating_add(1) {
                f.grow_lit = false;
                env_changed = true;
            }
            if env_changed {
                f.reschedule_for_env(world, tick);
            }
            f.step_status(tick);
            if u64::from(f.id) % DAY_TICKS == phase {
                f.step_day(world, atmosphere, tick);
            }
        }
    }

    /// Reacts to any core block change at `pos`: updates affected fields' cell count, water channels, shade, and
    /// event-driven greenhouse enclosure. Removes empty hand plots with zero planted cells remaining.
    pub fn block_changed(&mut self, world: &mut World, pos: IVec3, tick: u64) {
        let mut i = 0;
        while i < self.fields.len() {
            if self.fields[i].affected_by(pos) {
                let old_env = (self.fields[i].sky_exposure, self.fields[i].enclosed, self.fields[i].glass_permille);
                self.fields[i].refresh_caches(world);
                if self.fields[i].cells == 0 && self.fields[i].kind == FieldKind::Hand {
                    self.fields.remove(i);
                    continue;
                }
                let new_env = (self.fields[i].sky_exposure, self.fields[i].enclosed, self.fields[i].glass_permille);
                if new_env != old_env {
                    self.fields[i].reschedule_for_env(world, tick);
                }
            }
            i += 1;
        }
    }

    /// Compact HUD description for a targeted `FARMLAND` block at `pos`, including untouched v16 wild ruin plots.
    pub fn describe_at_in(&self, world: &World, pos: IVec3, tick: u64) -> String {
        if self.field_at(pos).is_none() {
            if let Some(crop) = world.generator().wild_crop_at(pos) {
                return format!("Wild {} · Ripe (RMB harvest for seed)", crop.spec().name);
            }
        }
        self.describe_at(pos, tick)
    }

    /// Compact HUD description for a targeted `FARMLAND` block at `pos` (show, don't write).
    pub fn describe_at(&self, pos: IVec3, tick: u64) -> String {
        let Some(f) = self.field_at(pos) else {
            return "Fallow (RMB with seed to sow)".to_string();
        };
        let moist_pct = u32::from(f.moisture) / 10;
        let light_pct = u32::from(f.effective_light()) / 10;
        let gh_chip = if f.enclosed {
            let boost_c = f.temp_boost_tenths() / 10;
            if f.glass_permille > 0 {
                format!(" · Greenhouse +{boost_c}°C")
            } else {
                format!(" · Indoor +{boost_c}°C")
            }
        } else if f.heat_tenths > 0 {
            format!(" · Heated +{}°C", f.heat_tenths / 10)
        } else {
            String::new()
        };
        let light_chip = if f.grow_lit { " · LED" } else { "" };
        let status = match f.crop {
            Some(c) => {
                let spec = c.spec();
                let name = spec.name;
                let tag = if spec.fixes_n {
                    " · Legume"
                } else if spec.paddy {
                    " · Paddy"
                } else {
                    ""
                };
                match f.status {
                    FieldStatus::Waiting if f.active_start_tick == 0 => {
                        format!("{name}{tag} · Too cold / shaded")
                    }
                    FieldStatus::Waiting => format!("{name}{tag} · Waiting for spring"),
                    FieldStatus::Growing => {
                        let pct = (f.growth_progress(tick) * 100.0) as u32;
                        let warn = if f.frost_tick > 0 { " · Frost risk" } else { "" };
                        format!("{name}{tag} · {pct}%{warn}")
                    }
                    FieldStatus::Ripe => format!("{name}{tag} · Ripe (RMB harvest)"),
                    FieldStatus::Frosted => format!("{name}{tag} · Frosted (RMB clear)"),
                    FieldStatus::Fallow => "Fallow".to_string(),
                }
            }
            None => "Fallow (RMB with seed to sow)".to_string(),
        };
        let unit = if f.cells == 1 { "cell" } else { "cells" };
        let (n_pct, p_pct, k_pct, limit) = f.soil_bars();
        let bar_tone = |pct: u8, is_lim: bool| -> &'static str {
            if is_lim && pct < 95 {
                "err"
            } else if pct >= 70 {
                "ok"
            } else if pct >= 35 {
                "warn"
            } else {
                "err"
            }
        };
        let tn = bar_tone(n_pct, limit == Limiting::Nitrogen);
        let tp = bar_tone(p_pct, limit == Limiting::Phosphorus);
        let tk = bar_tone(k_pct, limit == Limiting::Potassium);
        format!(
            "{status}\nMoisture {moist_pct}% · Light {light_pct}%{light_chip}{gh_chip} · {} {unit}\n@bar|N|{n_pct}|100|{n_pct}%|{tn}\n@bar|P|{p_pct}|100|{p_pct}%|{tp}\n@bar|K|{k_pct}|100|{k_pct}%|{tk}",
            f.cells
        )
    }

    fn alloc_id(&mut self) -> u32 {
        let id = self.next_id;
        self.next_id = self.next_id.wrapping_add(1);
        id
    }

    /// Finds an adjacent `Hand` patch of the same `crop` sown within the same quarter-day whose bounding box stays
    /// within `MAX_HAND_SPAN × MAX_HAND_SPAN` and whose cells don't collide with any other field's planted cells.
    fn find_mergeable_hand_patch(&self, pos: IVec3, crop: CropId, tick: u64) -> Option<usize> {
        const MERGE_WINDOW: u64 = DAY_TICKS / 4;
        const DIRS: [(i32, i32); 4] = [(1, 0), (-1, 0), (0, 1), (0, -1)];
        for (i, f) in self.fields.iter().enumerate() {
            if f.kind != FieldKind::Hand
                || f.min.y != pos.y
                || f.crop != Some(crop)
                || !matches!(f.status, FieldStatus::Waiting | FieldStatus::Growing)
                || tick.saturating_sub(f.sown_tick) > MERGE_WINDOW
            {
                continue;
            }
            let touches = DIRS.iter().any(|&(dx, dz)| f.has_cell(IVec3::new(pos.x + dx, pos.y, pos.z + dz)));
            if !touches {
                continue;
            }
            let min_x = f.min.x.min(pos.x);
            let max_x = f.max_x().max(pos.x);
            let min_z = f.min.z.min(pos.z);
            let max_z = f.max_z().max(pos.z);
            if max_x - min_x + 1 > MAX_HAND_SPAN || max_z - min_z + 1 > MAX_HAND_SPAN {
                continue;
            }
            return Some(i);
        }
        None
    }
}

/// Straw item id helper re-exported for harvest drops.
pub const STRAW_ITEM: ItemId = item::STRAW;

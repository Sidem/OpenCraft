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
mod save;
pub mod thermal;

#[cfg(test)]
mod tests;

pub use crops::{crop_of_item, CropId, HAND_RECOVERY_PCT};
use field::MAX_HAND_SPAN;
pub use field::{Field, FieldKind, FieldStatus};

/// World-wide collection of agricultural field records (`Sim::farms`).
#[derive(Default, Clone, Debug)]
pub struct Farms {
    pub fields: Vec<Field>,
    pub(super) next_id: u32,
}

impl Farms {
    /// Finds the planted field owning `pos`, if any.
    pub fn field_at(&self, pos: IVec3) -> Option<&Field> {
        self.fields.iter().find(|f| f.has_cell(pos))
    }

    /// Whether `b` is flat natural soil/turf that can be tilled into `FARMLAND`.
    pub fn tillable_ground(b: BlockId) -> bool {
        b == DIRT || block::is_turf(b)
    }

    /// Tills `pos` into `FARMLAND` if it is tillable ground with replaceable space above it.
    /// Fallow farmland needs no core field record (0 bytes saved until sown).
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
        if world.block_anywhere_or_generate(pos) != FARMLAND || self.field_at(pos).is_some() {
            return None;
        }
        Some(crop.spec().seed_items(1))
    }

    /// Sows `crop` onto the single farmland cell `pos` at `tick`, merging into an adjacent same-crop hand patch
    /// sown recently (≤8×8) so sweeping RMB stays compact while each click plants only one cell.
    pub fn commit_sow(&mut self, world: &mut World, pos: IVec3, crop: CropId, tick: u64) -> bool {
        if world.block_anywhere_or_generate(pos) != FARMLAND || self.field_at(pos).is_some() {
            return false;
        }
        if let Some(idx) = self.find_mergeable_hand_patch(pos, crop, tick) {
            let f = &mut self.fields[idx];
            let old_sky = f.sky_exposure;
            f.insert_hand_cell(pos);
            f.refresh_caches(world);
            if f.sky_exposure != old_sky {
                f.reschedule_for_light(world, tick);
            }
            return true;
        }
        let id = self.alloc_id();
        let mut f = Field::new(id, pos, 1, 1, FieldKind::Hand, tick);
        f.planted_mask = 1;
        f.refresh_caches(world);
        f.sow(world, crop, tick);
        self.fields.push(f);
        true
    }

    /// Hand-harvests one ripe (or clears one frosted) cell at `pos`, returning `(main_item, main_count, straw_count)`.
    pub fn harvest(&mut self, world: &mut World, pos: IVec3, recovery_pct: u64) -> Option<(ItemId, u32, u32)> {
        let idx = self.fields.iter().position(|f| f.has_cell(pos))?;
        let (crop, main, straw) = self.fields[idx].harvest_cell(pos, recovery_pct)?;
        if self.fields[idx].kind == FieldKind::Hand && self.fields[idx].planted_mask == 0 {
            self.fields.remove(idx);
        } else {
            self.fields[idx].refresh_caches(world);
        }
        Some((crop.spec().item, main, straw))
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

    /// Active full-spectrum Grow Light (`LOGIC-CTRL`): lifts shaded or indoor fields within `radius` horizontally
    /// (up to `max_drop` blocks below `origin`) to full effective light (`1000`), rescheduling growth if light rose.
    pub fn apply_grow_light(&mut self, world: &World, origin: IVec3, radius: i32, max_drop: i32, tick: u64) -> u32 {
        let mut lit = 0u32;
        for f in &mut self.fields {
            if f.min.y > origin.y || f.min.y < origin.y - max_drop {
                continue;
            }
            let hit_x = f.max_x() >= origin.x - radius && f.min.x <= origin.x + radius;
            let hit_z = f.max_z() >= origin.z - radius && f.min.z <= origin.z + radius;
            if hit_x && hit_z {
                if f.sky_exposure < 1000 {
                    f.sky_exposure = 1000;
                    f.reschedule_for_light(world, tick);
                }
                lit += 1;
            }
        }
        lit
    }

    /// Advances all fields by one simulation tick: O(N) fast check for status transitions plus staggered daily weather.
    pub fn step(&mut self, world: &World, atmosphere: &Atmosphere, tick: u64) {
        let phase = tick % DAY_TICKS;
        for f in &mut self.fields {
            f.step_status(tick);
            if u64::from(f.id) % DAY_TICKS == phase {
                f.step_day(world, atmosphere, tick);
            }
        }
    }

    /// Reacts to any core block change at `pos`: updates affected fields' cell count, water channels, and shade.
    /// Removes empty hand plots with zero planted cells remaining.
    pub fn block_changed(&mut self, world: &mut World, pos: IVec3, tick: u64) {
        let mut i = 0;
        while i < self.fields.len() {
            if self.fields[i].affected_by(pos) {
                let old_sky = self.fields[i].sky_exposure;
                self.fields[i].refresh_caches(world);
                if self.fields[i].cells == 0 && self.fields[i].kind == FieldKind::Hand {
                    self.fields.remove(i);
                    continue;
                }
                if self.fields[i].sky_exposure != old_sky {
                    self.fields[i].reschedule_for_light(world, tick);
                }
            }
            i += 1;
        }
    }

    /// Compact HUD description for a targeted `FARMLAND` block at `pos` (show, don't write).
    pub fn describe_at(&self, pos: IVec3, tick: u64) -> String {
        let Some(f) = self.field_at(pos) else {
            return "Fallow (RMB with seed to sow)".to_string();
        };
        let moist_pct = u32::from(f.moisture) / 10;
        let light_pct = u32::from(f.sky_exposure) / 10;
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
        format!("{status}\nMoisture {moist_pct}% · Light {light_pct}% · {} {unit}", f.cells)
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

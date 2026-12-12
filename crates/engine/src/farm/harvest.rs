//! Harvest yield computation, soil nutrient stepping, fertiliser application, and sprinkler irrigation on [`Field`].

use crate::item::ItemId;
use crate::math::IVec3;

use super::crops::CropId;
use super::field::{Field, FieldKind, FieldStatus};
use super::soil::{fertiliser_of_item, items_to_ha_inputs, Limiting, SoilInputs, REAL_PARAMS};
use super::thermal::harvest_yield;

impl Field {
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

    /// Active piped sprinkler irrigation (`FARM-HARVEST`): raises soil moisture toward optimal capacity without
    /// waterlogging crops (850 max).
    pub fn irrigate(&mut self, gain: u16) -> bool {
        let cap = 850;
        if self.moisture >= cap {
            return false;
        }
        self.moisture = self.moisture.saturating_add(gain).min(cap);
        true
    }

    /// Computes full-field 100%-recovery machine harvest yield for a ripe (or frosted) field without mutating soil.
    pub fn machine_yield(&self) -> Option<(CropId, u32, u32)> {
        match self.status {
            FieldStatus::Ripe => self.expected_yield(),
            FieldStatus::Frosted => self.crop.map(|crop| (crop, 0, 0)),
            _ => None,
        }
    }

    /// The full-field harvest the crop is heading for, on the moisture and soil so far (the field card's yield; for a
    /// ripe field, what a machine reaps). None for a bare or frosted field.
    pub fn expected_yield(&self) -> Option<(CropId, u32, u32)> {
        let crop = self.crop.filter(|_| self.cells > 0 && self.status != FieldStatus::Frosted)?;
        let mf = if self.moisture_days > 0 {
            self.moisture_sum / u32::from(self.moisture_days)
        } else {
            crop.spec().moisture_factor(self.moisture)
        };
        let sf = self.soil.preview_yield_factor(crop, self.pending_inputs(), &REAL_PARAMS).max(50);
        let (main, straw) = harvest_yield(crop, self.cells, mf, sf, 100);
        Some((crop, main, straw))
    }

    /// Resets a harvested or cleared machine field back to fallow (stepping soil pools if ripe).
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

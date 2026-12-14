//! Binary save/load for [`Farms`] (`SAVE_VERSION >= 106`), shared by world saves and co-op `state_hash`.
//!
//! Invariants: fields serialize in ascending `id` order so bytes are canonical across peers. Older saves (`< 106`)
//! load with an empty [`Farms`] collection.

use crate::bytes::{ByteReader, ByteWriter};

use super::crops::CropId;
use super::field::{Field, FieldKind, FieldStatus};
use super::soil::{Limiting, Soil};
use super::{Farms, StarterBed};

impl Farms {
    pub fn write_state(&self, w: &mut ByteWriter) {
        w.u32(self.next_id);
        w.count(self.fields.len());
        for f in &self.fields {
            w.u32(f.id);
            w.ivec3(f.min);
            w.u8(f.width);
            w.u8(f.depth);
            w.u8(f.kind as u8);
            w.u16(f.cells);
            w.u64(f.planted_mask);
            w.u8(f.crop.map_or(u8::MAX, |c| c as u8));
            w.u8(f.status as u8);
            w.u64(f.sown_tick);
            w.u64(f.active_start_tick);
            w.u64(f.ripe_tick);
            w.u64(f.frost_tick);
            w.u16(f.moisture);
            w.u16(f.water_edges);
            w.u16(f.sky_exposure);
            w.u32(f.moisture_sum);
            w.u16(f.moisture_days);
            w.u64(f.last_day);
            w.f64(f.soil.humus_n);
            w.f64(f.soil.fresh_n);
            w.f64(f.soil.mineral_n);
            w.f64(f.soil.p);
            w.f64(f.soil.k);
            w.f64(f.soil.reserve_p);
            w.f64(f.soil.reserve_k);
            w.f32(f.pending_n);
            w.f32(f.pending_fresh_n);
            w.f32(f.pending_p);
            w.f32(f.pending_k);
            w.f32(f.pending_fym_t);
            w.u8(f.last_limit as u8);
            w.u16(f.harvest_soil_factor);
            w.bool(f.enclosed);
            w.u16(f.glass_permille);
            w.u16(f.heat_tenths as u16);
            w.bool(f.grow_lit);
            w.u64(f.heat_tick);
            w.u64(f.light_tick);
            w.bool(f.starter_warm);
        }
        w.bool(self.starter_bed.is_some());
        if let Some(b) = self.starter_bed {
            w.ivec3(b.min);
            w.u8(b.width);
            w.u8(b.depth);
            w.u64(b.active_sown_tick);
            w.bool(b.spent);
        }
    }

    pub fn read_state(r: &mut ByteReader) -> Option<Farms> {
        let next_id = r.u32()?;
        let count = r.count()?;
        if count > 65_536 {
            return None;
        }
        let mut fields = Vec::with_capacity(count);
        for _ in 0..count {
            let id = r.u32()?;
            let min = r.ivec3()?;
            let width = r.u8()?;
            let depth = r.u8()?;
            let kind = FieldKind::from_u8(r.u8()?)?;
            let cells = r.u16()?;
            let planted_mask = if r.version >= 107 {
                r.u64()?
            } else if kind == FieldKind::Machine {
                u64::MAX
            } else {
                // Save 106 stored full rectangles without a per-cell bitmask: fill all width*depth bits.
                let mut m = 0u64;
                for dz in 0..u32::from(depth.min(8)) {
                    for dx in 0..u32::from(width.min(8)) {
                        m |= 1u64 << (dz * 8 + dx);
                    }
                }
                m
            };
            let crop_byte = r.u8()?;
            let crop = if crop_byte == u8::MAX { None } else { Some(CropId::from_u8(crop_byte)?) };
            let status = FieldStatus::from_u8(r.u8()?)?;
            let sown_tick = r.u64()?;
            let active_start_tick = r.u64()?;
            let ripe_tick = r.u64()?;
            let frost_tick = r.u64()?;
            let moisture = r.u16()?;
            let water_edges = r.u16()?;
            let sky_exposure = r.u16()?;
            let moisture_sum = r.u32()?;
            let moisture_days = r.u16()?;
            let last_day = r.u64()?;
            let (
                soil,
                pending_n,
                pending_fresh_n,
                pending_p,
                pending_k,
                pending_fym_t,
                last_limit,
                harvest_soil_factor,
            ) = if r.version >= 109 {
                let soil = Soil {
                    humus_n: r.f64()?,
                    fresh_n: r.f64()?,
                    mineral_n: r.f64()?,
                    p: r.f64()?,
                    k: r.f64()?,
                    reserve_p: r.f64()?,
                    reserve_k: r.f64()?,
                };
                let pending_n = r.f32()?;
                let pending_fresh_n = r.f32()?;
                let pending_p = r.f32()?;
                let pending_k = r.f32()?;
                let pending_fym_t = r.f32()?;
                let last_limit = Limiting::from_u8(r.u8()?)?;
                let harvest_soil_factor = r.u16()?;
                (soil, pending_n, pending_fresh_n, pending_p, pending_k, pending_fym_t, last_limit, harvest_soil_factor)
            } else {
                (Soil::virgin_grassland(), 0.0, 0.0, 0.0, 0.0, 0.0, Limiting::Climate, 0)
            };
            let (enclosed, glass_permille, heat_tenths, grow_lit, heat_tick, light_tick) = if r.version >= 110 {
                (r.bool()?, r.u16()?, r.u16()? as i16, r.bool()?, r.u64()?, r.u64()?)
            } else {
                (false, 0, 0, false, 0, 0)
            };
            let starter_warm = r.version >= 120 && r.bool()?;
            if width == 0 || depth == 0 || width > 64 || depth > 64 {
                return None;
            }
            fields.push(Field {
                id,
                min,
                width,
                depth,
                kind,
                cells,
                planted_mask,
                crop,
                status,
                sown_tick,
                active_start_tick,
                ripe_tick,
                frost_tick,
                moisture,
                water_edges,
                sky_exposure,
                moisture_sum,
                moisture_days,
                last_day,
                soil,
                pending_n,
                pending_fresh_n,
                pending_p,
                pending_k,
                pending_fym_t,
                last_limit,
                harvest_soil_factor,
                enclosed,
                glass_permille,
                heat_tenths,
                grow_lit,
                heat_tick,
                light_tick,
                starter_warm,
            });
        }
        let starter_bed = if r.version >= 120 && r.bool()? {
            Some(StarterBed {
                min: r.ivec3()?,
                width: r.u8()?,
                depth: r.u8()?,
                active_sown_tick: r.u64()?,
                spent: r.bool()?,
            })
        } else {
            None
        };
        Some(Farms { fields, next_id, starter_bed })
    }
}

//! Binary save/load for [`Farms`] (`SAVE_VERSION >= 106`), shared by world saves and co-op `state_hash`.
//!
//! Invariants: fields serialize in ascending `id` order so bytes are canonical across peers. Older saves (`< 106`)
//! load with an empty [`Farms`] collection.

use crate::bytes::{ByteReader, ByteWriter};

use super::crops::CropId;
use super::field::{Field, FieldKind, FieldStatus};
use super::Farms;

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
            });
        }
        Some(Farms { fields, next_id })
    }
}

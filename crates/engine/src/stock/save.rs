//! Binary save/load for [`Stock`] (`SAVE_VERSION >= 111`), shared by world saves and co-op `state_hash`.
//!
//! Invariants: pens serialize in ascending `id` order, animals in deterministic vector order. Older saves (`< 111`)
//! load with an empty [`Stock`] collection. From 112 a pen saves its grass per block (`Pen::cover`) and an animal no
//! longer saves a gait angle; a 111 pen spreads its one cover value over every walkable block, and its blocks that
//! grow no grass drop out the next time the pen looks at its fences.

use crate::bytes::{ByteReader, ByteWriter};

use super::agent::{Animal, AnimalAction};
use super::genetics::Genome;
use super::pen::Pen;
use super::species::Species;
use super::Stock;

impl Stock {
    pub fn write_state(&self, w: &mut ByteWriter) {
        w.u32(self.next_pen_id);
        w.count(self.pens.len());
        for p in &self.pens {
            w.u32(p.id);
            w.ivec3(p.gate);
            w.u8(p.species.map_or(u8::MAX, |s| s as u8));
            w.bool(p.enclosed);
            w.i32(p.min_x);
            w.i32(p.min_z);
            w.u8(p.width);
            w.u8(p.depth);
            for word in p.mask {
                w.u64(word);
            }
            w.u16(p.total_cells);
            w.u16(p.grass_cells);
            w.count(p.cover.len());
            for c in &p.cover {
                w.u16(*c);
            }
            w.u16(p.dung_fertility);
            w.u32(p.trough_dm_tenths);
            w.u32(p.product_milli);
            w.u32(p.manure_milli);
            w.u64(p.last_day);
            w.u8(p.target_head);
            w.u64(p.rng);
            w.u32(p.next_animal_id);
            w.count(p.animals.len());
            for a in &p.animals {
                w.u32(a.id);
                w.u8(a.species as u8);
                w.bool(a.male);
                w.i32(a.x_mm);
                w.i32(a.y_mm);
                w.i32(a.z_mm);
                w.i32(a.yaw_mrad);
                w.u64(a.age_ticks);
                w.u16(a.hunger);
                w.u16(a.tiredness);
                w.u16(a.gut);
                w.u16(a.excretion);
                w.u32(a.gestation_ticks);
                w.u32(a.repro_cooldown);
                for b in a.sire_genome.loci {
                    w.u8(b);
                }
                w.u32(a.mother_id);
                w.u8(a.action as u8);
                w.u16(a.steer as u16);
                w.u16(a.move_speed as u16);
                for b in a.genome.loci {
                    w.u8(b);
                }
            }
        }
    }

    pub fn read_state(r: &mut ByteReader) -> Option<Stock> {
        let next_pen_id = r.u32()?;
        let count = r.count()?;
        if count > 4096 {
            return None;
        }
        let mut pens = Vec::with_capacity(count);
        for _ in 0..count {
            let id = r.u32()?;
            let gate = r.ivec3()?;
            let sp_byte = r.u8()?;
            let species = if sp_byte == u8::MAX { None } else { Some(Species::from_u8(sp_byte)?) };
            let enclosed = r.bool()?;
            let min_x = r.i32()?;
            let min_z = r.i32()?;
            let width = r.u8()?;
            let depth = r.u8()?;
            let mut mask = [0u64; 16];
            for word in &mut mask {
                *word = r.u64()?;
            }
            let total_cells = r.u16()?;
            let grass_cells = r.u16()?;
            let (cover_kg_ha, cover) = if r.version >= 112 {
                let n = r.count()?;
                if n > usize::from(width) * usize::from(depth) {
                    return None;
                }
                let mut cover = Vec::with_capacity(n);
                for _ in 0..n {
                    cover.push(r.u16()?);
                }
                (0, Some(cover))
            } else {
                (r.u16()?, None)
            };
            let dung_fertility = r.u16()?;
            let trough_dm_tenths = r.u32()?;
            let product_milli = r.u32()?;
            let manure_milli = r.u32()?;
            let last_day = r.u64()?;
            let target_head = r.u8()?;
            let rng = r.u64()?;
            let next_animal_id = r.u32()?;
            let n_animals = r.count()?;
            if n_animals > 256 {
                return None;
            }
            let mut animals = Vec::with_capacity(n_animals);
            for _ in 0..n_animals {
                let aid = r.u32()?;
                let sp = Species::from_u8(r.u8()?)?;
                let male = r.bool()?;
                let x_mm = r.i32()?;
                let y_mm = r.i32()?;
                let z_mm = r.i32()?;
                let yaw_mrad = r.i32()?;
                let age_ticks = r.u64()?;
                let hunger = r.u16()?;
                let tiredness = r.u16()?;
                let gut = r.u16()?;
                let excretion = r.u16()?;
                let gestation_ticks = r.u32()?;
                let repro_cooldown = r.u32()?;
                let mut sire = [0u8; 8];
                for b in &mut sire {
                    *b = r.u8()?;
                }
                let mother_id = r.u32()?;
                let action = AnimalAction::from_u8(r.u8()?)?;
                let steer = r.u16()? as i16;
                let move_speed = r.u16()? as i16;
                if r.version < 112 {
                    r.u16()?; // the gait angle older saves kept
                }
                let mut loci = [0u8; 8];
                for b in &mut loci {
                    *b = r.u8()?;
                }
                animals.push(Animal {
                    id: aid,
                    species: sp,
                    male,
                    x_mm,
                    y_mm,
                    z_mm,
                    yaw_mrad,
                    age_ticks,
                    hunger,
                    tiredness,
                    gut,
                    excretion,
                    gestation_ticks,
                    repro_cooldown,
                    sire_genome: Genome { loci: sire },
                    mother_id,
                    action,
                    steer,
                    move_speed,
                    genome: Genome { loci },
                });
            }
            let mut pen = Pen {
                id,
                gate,
                species,
                enclosed,
                min_x,
                min_z,
                width,
                depth,
                mask,
                total_cells,
                grass_cells,
                cover_kg_ha,
                cover: Vec::new(),
                dung_fertility,
                trough_dm_tenths,
                product_milli,
                manure_milli,
                last_day,
                target_head,
                rng,
                next_animal_id,
                animals,
                gap: None,
            };
            match cover {
                Some(cover) => {
                    pen.cover = cover;
                    pen.refresh_cover_mean();
                }
                None => pen.spread_cover(cover_kg_ha),
            }
            pens.push(pen);
        }
        Some(Stock { pens, next_pen_id })
    }
}

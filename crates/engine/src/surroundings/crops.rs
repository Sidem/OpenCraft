//! Nearby planted farmland cells around the camera for GPU-instanced 3D crops (`web/src/render/crops.ts`).
//! Presentation only: reads loaded chunks' light and `Sim::farms` field records; never generates chunks or touches
//! core state, producing zero chunk remeshes as crops grow.
//!
//! Output layout (`Vec<u32>`):
//! - words `0..3`: origin `(ox, oy, oz)` as `i32` bit patterns (`eye.floor() - 64`).
//! - words `3..`: up to [`MAX_CELLS`] packed crop cells, two `u32` each (`RG32UI` 64×64 texture in `crops.ts`):
//!   - word 0: bits `0..7` `x - ox` (`0..=127`), bits `7..14` `y - oy`, bits `14..21` `z - oz`,
//!     bits `21..29` light byte at `(x, y + 1, z)` (`sky | block << 4`), bits `29..32` `crop_id` (`0..=7`).
//!   - word 1: bits `0..8` growth (`0..=255`), bits `8..11` status (`FieldStatus`),
//!     bits `11..19` mature height in cm, bits `19..27` soil moisture (`0..=250`).

use crate::block::FARMLAND;
use crate::farm::{Farms, FieldStatus};
use crate::math::{IVec3, Vec3};
use crate::world::World;
use crate::worldgen::WORLD_HEIGHT;

/// Horizontal and vertical reach around the camera, in blocks (fits within `0..=127` around `eye - 64`).
pub const RADIUS: i32 = 48;
pub const VERT: i32 = 28;
/// Maximum crop cells returned (fits in a 64 × 64 `RG32UI` texture on the GPU).
pub const MAX_CELLS: usize = 4096;

/// Collects nearby planted farmland cells around `eye` for the instanced crop pass.
pub fn crop_cells(world: &mut World, farms: &Farms, tick: u64, eye: Vec3) -> Vec<u32> {
    let center = eye.floor();
    let (ox, oy, oz) = (center.x - 64, center.y - 64, center.z - 64);
    let mut out = vec![ox as u32, oy as u32, oz as u32];
    let has_wild = world.generator().layers().cover >= 16;
    if farms.fields.is_empty() && !has_wild {
        return out;
    }
    let (min_x, max_x) = (center.x - RADIUS, center.x + RADIUS);
    let (min_y, max_y) = ((center.y - VERT).max(0), (center.y + VERT).min(WORLD_HEIGHT - 2));
    let (min_z, max_z) = (center.z - RADIUS, center.z + RADIUS);
    if min_y > max_y {
        return out;
    }

    let r2 = RADIUS * RADIUS;
    let mut count = 0usize;
    for f in &farms.fields {
        let Some(crop) = f.crop else { continue };
        if f.status == FieldStatus::Fallow {
            continue;
        }
        let fy = f.min.y;
        if fy < min_y || fy > max_y || f.max_x() < min_x || f.min.x > max_x || f.max_z() < min_z || f.min.z > max_z {
            continue;
        }
        let growth = match f.status {
            FieldStatus::Waiting => 12u32,
            FieldStatus::Ripe => 255,
            FieldStatus::Growing | FieldStatus::Frosted => {
                (f.growth_progress(tick) * 255.0).round().clamp(16.0, 255.0) as u32
            }
            FieldStatus::Fallow => 0,
        };
        let height_cm = u32::from(crop.spec().height_cm).min(255);
        let moist = (u32::from(f.moisture) / 4).min(250);
        let word1 = (growth & 255) | ((f.status as u32 & 7) << 8) | ((height_cm & 255) << 11) | ((moist & 255) << 19);

        let x0 = f.min.x.max(min_x);
        let x1 = f.max_x().min(max_x);
        let z0 = f.min.z.max(min_z);
        let z1 = f.max_z().min(max_z);
        for wz in z0..=z1 {
            let dz = wz - center.z;
            for wx in x0..=x1 {
                if count >= MAX_CELLS {
                    return out;
                }
                let dx = wx - center.x;
                if dx * dx + dz * dz > r2 {
                    continue;
                }
                let p = IVec3::new(wx, fy, wz);
                let above = IVec3::new(wx, fy + 1, wz);
                if !f.has_cell(p)
                    || world.get_block(p) != Some(FARMLAND)
                    || !world.get_block(above).is_none_or(crate::block::replaceable)
                {
                    continue;
                }
                let light = world.light_at(IVec3::new(wx, fy + 1, wz)) as u32;
                let lx = (wx - ox) as u32 & 127;
                let ly = (fy - oy) as u32 & 127;
                let lz = (wz - oz) as u32 & 127;
                let word0 = lx | (ly << 7) | (lz << 14) | ((light & 255) << 21) | ((crop as u32 & 7) << 29);
                out.push(word0);
                out.push(word1);
                count += 1;
            }
        }
    }
    if has_wild {
        let wilds = world.generator().wild_fields_around(center.x, center.z);
        for w in wilds {
            let fy = w.min.y;
            if fy < min_y || fy > max_y || w.max_x() < min_x || w.min.x > max_x || w.max_z() < min_z || w.min.z > max_z
            {
                continue;
            }
            let height_cm = u32::from(w.crop.spec().height_cm).min(255);
            let word1 = 255u32 | ((FieldStatus::Ripe as u32 & 7) << 8) | ((height_cm & 255) << 11) | (160u32 << 19);
            let x0 = w.min.x.max(min_x);
            let x1 = w.max_x().min(max_x);
            let z0 = w.min.z.max(min_z);
            let z1 = w.max_z().min(max_z);
            for wz in z0..=z1 {
                let dz = wz - center.z;
                for wx in x0..=x1 {
                    if count >= MAX_CELLS {
                        return out;
                    }
                    let dx = wx - center.x;
                    if dx * dx + dz * dz > r2 {
                        continue;
                    }
                    let p = IVec3::new(wx, fy, wz);
                    if farms.field_at(p).is_some() || world.get_block(p) != Some(FARMLAND) {
                        continue;
                    }
                    let light = world.light_at(IVec3::new(wx, fy + 1, wz)) as u32;
                    let lx = (wx - ox) as u32 & 127;
                    let ly = (fy - oy) as u32 & 127;
                    let lz = (wz - oz) as u32 & 127;
                    let word0 = lx | (ly << 7) | (lz << 14) | ((light & 255) << 21) | ((w.crop as u32 & 7) << 29);
                    out.push(word0);
                    out.push(word1);
                    count += 1;
                }
            }
        }
    }
    out
}

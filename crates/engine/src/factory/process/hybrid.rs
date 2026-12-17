//! State-driven rigid Sculta machine families, indexed by the existing zero-based Mk.

use crate::block::{tex, ASSEMBLER, RESEARCH_CENTER, SMELTER};
use crate::factory::push_mesh;
use crate::math::{anim_sin, Vec3};

use super::hybrid_meshes as meshes;
use super::model::{local_sc, DIR_SC};
use super::{Processor, Status};

/// Rigid mesh metadata: normalized geometry in the host, authored bounds in machine-local blocks.
#[derive(Clone, Copy)]
pub(super) struct Mesh {
    pub id: u32,
    pub centre: [f64; 3],
    pub size: [f32; 3],
}

fn tier(p: &Processor) -> usize {
    usize::from(p.tier).min(4)
}

/// The old parts remain the icon/held-item fallback.
pub(super) fn draw_static(p: &Processor, out: &mut Vec<f32>, centre: Vec3, yaw: f32) -> bool {
    if crate::item_models::building_placed_icon() {
        return false;
    }
    let mesh = match p.spec.block {
        SMELTER => meshes::SMELTER[tier(p)],
        ASSEMBLER => meshes::ASSEMBLER[tier(p)],
        RESEARCH_CENTER => meshes::CENTER[tier(p)],
        _ => return false,
    };
    let (s, c) = DIR_SC[p.dir as usize & 3];
    push_mesh(out, local_sc(centre, s, c, mesh.centre), yaw, 0.0, mesh.size, mesh.id, tex::MAT_METAL);
    true
}

/// Animate authored pivots from live factory status; never add animation state to saves.
pub(super) fn draw_dynamic(p: &Processor, out: &mut Vec<f32>, centre: Vec3, yaw: f32, time: f64) {
    if crate::item_models::building_placed_icon() {
        return;
    }
    let t = tier(p);
    let working = p.status == Status::Working;
    let clock = if working { time } else { 0.0 };
    let (s, c) = DIR_SC[p.dir as usize & 3];
    match p.spec.block {
        SMELTER => {
            // Mechanically driven draft governor becomes an inductive flux indicator.
            let m = meshes::SMELTER_DIAL[t];
            let angle = (clock * (1.3 + t as f64 * 0.6)) as f32;
            let at = local_sc(centre, s, c, [0.23, 0.45 + m.centre[1], 0.29]);
            push_mesh(out, at, yaw + angle, 0.0, m.size, m.id, tex::MAT_METAL);
        }
        ASSEMBLER => {
            // Traverses the front rail; the actual robot arms and product cycle stay unchanged.
            let m = meshes::ASSEMBLER_SCAN[t];
            let x = if working { (0.32 + t as f64 * 0.055) * anim_sin(clock * (1.5 + t as f64 * 0.35)) } else { 0.0 };
            let at = local_sc(centre, s, c, [x + m.centre[0], 0.80 + m.centre[1], 0.84 + m.centre[2]]);
            push_mesh(out, at, yaw, 0.0, m.size, m.id, tex::MAT_METAL);
        }
        RESEARCH_CENTER => {
            let m = meshes::SHUTTER[t];
            let [x, y, z] = m.centre;
            for (i, (rs, rc)) in DIR_SC.into_iter().enumerate() {
                let pitch = if working {
                    0.39 + 0.019 * t as f32
                        + 0.035 * anim_sin(clock * (1.8 + t as f64 * 0.25) + i as f64 * 0.35 * t as f64) as f32
                } else {
                    -0.5
                };
                let (sp, cp) = f64::from(pitch).sin_cos();
                let local = local_sc(Vec3::new(0.0, 0.28, 0.0), rs, rc, [x, cp * y - sp * z, 0.57 + sp * y + cp * z]);
                let at = local_sc(centre, s, c, [local.x, local.y, local.z]);
                push_mesh(out, at, yaw + i as f32 * std::f32::consts::FRAC_PI_2, pitch, m.size, m.id, tex::MAT_METAL);
            }
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests;

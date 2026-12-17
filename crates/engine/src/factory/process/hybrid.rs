//! Sculta meshes on processors: any processor whose block has a Sculta body (`sculta.rs` registry) draws it in
//! place of its textured casing parts, at its tier. Animated parts are moved here per machine from live status
//! until SCULTA-ANIM makes them recipe data; never add animation state to saves.

use crate::block::{tex, ASSEMBLER, RESEARCH_CENTER, SMELTER};
use crate::factory::push_mesh;
use crate::math::{anim_sin, Vec3};

use super::model::{lamp, local_sc, DIR_SC};
use super::sculta::{mesh, Part};
use super::{Processor, Status};

/// Draw the Sculta body if the block has one; the caller then skips its textured casing parts.
/// Icons and held items keep the old parts until SCULTA-ICONS.
pub(super) fn draw_static(p: &Processor, out: &mut Vec<f32>, centre: Vec3, yaw: f32) -> bool {
    if crate::item_models::building_placed_icon() {
        return false;
    }
    let Some(body) = mesh(p.spec.block, Part::Body, p.tier) else { return false };
    let (s, c) = DIR_SC[p.dir as usize & 3];
    push_mesh(out, local_sc(centre, s, c, body.centre), yaw, 0.0, body.size, body.id, tex::MAT_METAL, tint(p, false));
    true
}

/// A mesh's tint (`push_mesh`): its tier, and for a part drawn every frame the status lamp's state from live status.
/// A static body is cached until its chunk changes, so its status lamps stay off.
fn tint(p: &Processor, live: bool) -> u16 {
    let lamp = match lamp(p.status) {
        _ if !live => 0,
        tex::LAMP_GREEN => 1,
        tex::LAMP_YELLOW => 2,
        tex::LAMP_RED => 3,
        _ => 0,
    };
    u16::from(p.tier).min(7) | lamp << 3
}

/// Animate authored pivots from live factory status.
pub(super) fn draw_dynamic(p: &Processor, out: &mut Vec<f32>, centre: Vec3, yaw: f32, time: f64) {
    if crate::item_models::building_placed_icon() {
        return;
    }
    let t = usize::from(p.tier).min(4);
    let working = p.status == Status::Working;
    let clock = if working { time } else { 0.0 };
    let (s, c) = DIR_SC[p.dir as usize & 3];
    let part = |part| mesh(p.spec.block, part, p.tier);
    let lit = tint(p, true);
    match p.spec.block {
        SMELTER => {
            // Mechanically driven draft governor becomes an inductive flux indicator.
            let Some(m) = part(Part::Dial) else { return };
            let angle = (clock * (1.3 + t as f64 * 0.6)) as f32;
            let at = local_sc(centre, s, c, [0.23, 0.45 + m.centre[1], 0.29]);
            push_mesh(out, at, yaw + angle, 0.0, m.size, m.id, tex::MAT_METAL, lit);
        }
        ASSEMBLER => {
            // Traverses the front rail; the actual robot arms and product cycle stay unchanged.
            let Some(m) = part(Part::Scan) else { return };
            let x = if working { (0.32 + t as f64 * 0.055) * anim_sin(clock * (1.5 + t as f64 * 0.35)) } else { 0.0 };
            let at = local_sc(centre, s, c, [x + m.centre[0], 0.80 + m.centre[1], 0.84 + m.centre[2]]);
            push_mesh(out, at, yaw, 0.0, m.size, m.id, tex::MAT_METAL, lit);
        }
        RESEARCH_CENTER => {
            let Some(m) = part(Part::Shutter) else { return };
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
                let turn = yaw + i as f32 * std::f32::consts::FRAC_PI_2;
                push_mesh(out, at, turn, pitch, m.size, m.id, tex::MAT_METAL, lit);
            }
        }
        _ => {}
    }
}

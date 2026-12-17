//! Sculta meshes on processors: any processor whose block has a Sculta body (`sculta` registry) draws it in place
//! of its textured casing parts, at its tier, and moves its animated parts by their recipe motions from live status.
//! Its smoke comes from the body's anchors instead of the old parts. No code per machine: a motion or anchor kind is
//! added in `sculta/mod.rs` and driven here. Presentation only; never add animation state to saves.

use crate::block::tex;
use crate::factory::push_mesh;
use crate::factory::smoke::{self, SmokeTrack};
use crate::math::{anim_sin, Vec3};

use super::model::{lamp, local, local_sc, DIR_SC};
use super::sculta::{anchors, body, parts, AnchorKind, Kind};
use super::{Processor, Status};

/// Smoke source keys of anchors sit above any processor part index (`smoke::source_key`).
const ANCHOR_KEY: u8 = 0x80;

/// Draw the Sculta body if the block has one; the caller then skips its textured casing parts.
/// Icons and held items keep the old parts until SCULTA-ICONS.
pub(super) fn draw_static(p: &Processor, out: &mut Vec<f32>, centre: Vec3, yaw: f32) -> bool {
    if crate::item_models::building_placed_icon() {
        return false;
    }
    let Some(body) = body(p.spec.block, p.tier) else { return false };
    let (s, c) = DIR_SC[p.dir as usize & 3];
    push_mesh(out, local_sc(centre, s, c, body.centre), yaw, 0.0, body.size, body.id, tex::MAT_METAL, tint(p, false));
    true
}

/// The top of the Sculta body drawn for `p` (machine-local height from the footprint centre), when one is drawn.
/// The product display stands on it (`model.rs`), so a taller Mk's body never pokes into the display.
pub(super) fn body_top(p: &Processor) -> Option<f64> {
    if crate::item_models::building_placed_icon() {
        return None;
    }
    body(p.spec.block, p.tier).map(|b| b.centre[1] + f64::from(b.size[1]) / 2.0)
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

/// Move each animated part by its motion (`sculta::Motion`); the clock stands still unless the machine works.
pub(super) fn draw_dynamic(p: &Processor, out: &mut Vec<f32>, centre: Vec3, yaw: f32, time: f64) {
    if crate::item_models::building_placed_icon() {
        return;
    }
    let working = p.status == Status::Working;
    let clock = if working { time } else { 0.0 };
    let (s, c) = DIR_SC[p.dir as usize & 3];
    let lit = tint(p, true);
    for part in parts(p.spec.block, p.tier) {
        let (m, mo) = (part.mesh, part.motion);
        let [x, y, z] = m.centre;
        for copy in 0..mo.copies {
            let wave = anim_sin(clock * mo.rate + f64::from(copy) * mo.stagger);
            // The part's turn about the vertical, its pitch, and its mesh centre from the pivot after both.
            let (turn, pitch, off) = match mo.kind {
                Kind::Spin => {
                    let angle = clock * mo.rate;
                    let (sa, ca) = angle.sin_cos();
                    (angle as f32, 0.0, [ca * x - sa * z, y, sa * x + ca * z])
                }
                Kind::Slide => {
                    let d = if working { mo.amp * wave } else { mo.rest };
                    (0.0, 0.0, [x + mo.axis[0] * d, y + mo.axis[1] * d, z + mo.axis[2] * d])
                }
                Kind::Hinge => {
                    let pitch = if working { mo.base + mo.amp * wave } else { mo.rest } as f32;
                    let (sp, cp) = f64::from(pitch).sin_cos();
                    (0.0, pitch, [x, cp * y - sp * z, sp * y + cp * z])
                }
            };
            let quarter = usize::from(copy) * 4 / usize::from(mo.copies);
            let (rs, rc) = DIR_SC[quarter & 3];
            let around = local_sc(Vec3::new(0.0, 0.0, 0.0), rs, rc, [0, 1, 2].map(|a| mo.pivot[a] + off[a]));
            let at = local_sc(centre, s, c, [around.x, around.y, around.z]);
            let yaw = yaw + quarter as f32 * std::f32::consts::FRAC_PI_2 + turn;
            push_mesh(out, at, yaw, pitch, m.size, m.id, tex::MAT_METAL, lit);
        }
    }
}

/// Smoke from the Sculta body's anchors while `on` (working and in range). Returns whether the block has a Sculta
/// body, whose old smoke parts the caller then skips.
pub(super) fn record_smoke(p: &Processor, track: &mut SmokeTrack, centre: Vec3, yaw: f32, on: bool) -> bool {
    if body(p.spec.block, p.tier).is_none() {
        return false;
    }
    for (k, a) in anchors(p.spec.block, p.tier).iter().enumerate().filter(|_| on) {
        match a.kind {
            AnchorKind::Smoke => track.record(
                smoke::source_key(smoke::TAG_PROCESSOR, p.pos, ANCHOR_KEY | k as u8),
                local(centre, yaw, a.at),
                a.size,
                smoke::seed(p.pos),
                1.0,
                smoke::KIND_CHIMNEY,
            ),
        }
    }
    true
}

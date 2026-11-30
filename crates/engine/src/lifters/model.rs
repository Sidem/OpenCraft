//! Procedural 3D models for placed and operated lifters (`PALLET_JACK` and `FORKLIFT`), plus their first-person
//! operator rig (tiller / mast + forks + carried `Storage` box). All parts use the shared box/round instance writer
//! (`factory/render.rs`) and real cylinders (`push_round`, never crossed boxes).

use crate::block::tex;
use crate::factory::{push_box, push_round, Axis, Storage, INSTANCE_FLOATS};
use crate::math::Vec3;

use super::Lifter;

const METAL: u16 = tex::MAT_METAL;
const GUNMETAL: u16 = tex::MAT_GUNMETAL;
const RUBBER: u16 = tex::MAT_RUBBER;
const ORANGE: u16 = tex::MAT_EMBER;
const YELLOW: u16 = tex::GRADER_YELLOW;
const STEEL: u16 = tex::STEEL;

/// Rotates local `(lx, ly, lz)` around Y by `yaw` (local `-Z` is forward, `+X` is right, matching player yaw).
#[inline]
fn rot(yaw: f64, lx: f64, ly: f64, lz: f64) -> Vec3 {
    let (sy, cy) = yaw.sin_cos();
    Vec3::new(lx * cy - lz * sy, ly, lx * sy + lz * cy)
}

#[inline]
fn part(out: &mut Vec<f32>, base: Vec3, yaw: f64, loc: [f64; 3], size: [f32; 3], layer: u16) {
    let p = base + rot(yaw, loc[0], loc[1], loc[2]);
    push_box(out, p, yaw as f32, size, 0.0, [layer; 3], false);
}

#[inline]
fn wheel(out: &mut Vec<f32>, base: Vec3, yaw: f64, loc: [f64; 3], diam: f32, width: f32, layer: u16) {
    let p = base + rot(yaw, loc[0], loc[1], loc[2]);
    push_round(out, p, yaw as f32, Axis::X, [width, diam, diam], 1.0, [layer; 3], false);
}

#[inline]
fn cyl(out: &mut Vec<f32>, base: Vec3, yaw: f64, loc: [f64; 3], diam: f32, height: f32, layer: u16) {
    let p = base + rot(yaw, loc[0], loc[1], loc[2]);
    push_round(out, p, yaw as f32, Axis::Up, [diam, height, diam], 1.0, [layer; 3], false);
}

/// Draws `cargo` rigidly mounted on the forks at `box_center`, rotated by `yaw` so the entire box (body, handles,
/// clasps, Mk studs and lid label) turns with the lifter instead of staying world-aligned.
fn write_cargo(out: &mut Vec<f32>, cargo: &Storage, box_center: Vec3, yaw: f64) {
    let start = out.len();
    cargo.write_model(out, Vec3::ZERO);
    let (sy, cy) = yaw.sin_cos();
    let yaw_f = yaw as f32;
    for rec in out[start..].chunks_exact_mut(INSTANCE_FLOATS) {
        let (lx, ly, lz) = (rec[0] as f64, rec[1] as f64, rec[2] as f64);
        let p = box_center + Vec3::new(lx * cy - lz * sy, ly, lx * sy + lz * cy);
        rec[0] = p.x as f32;
        rec[1] = p.y as f32;
        rec[2] = p.z as f32;
        rec[3] += yaw_f;
    }
}

/// Draws a world-space lifter (parked or driven by another player) with its bottom-centre at `rel` (camera-relative),
/// facing `yaw` (`0` = `-Z` north), and optional carried `Storage` box resting on its forks.
pub fn write_lifter(out: &mut Vec<f32>, lifter: &Lifter, rel: Vec3, yaw: f64) {
    let lift_y = if lifter.cargo.is_some() {
        let base_lift = if lifter.tier == 0 { 0.14 } else { 0.24 };
        base_lift * lifter.lift_progress()
    } else {
        0.0
    };
    if lifter.tier == 0 {
        draw_pallet_jack(out, rel, yaw, lift_y);
        if let Some(cargo) = &lifter.cargo {
            let box_center = rel + rot(yaw, 0.0, 0.50 + lift_y + 0.06, -0.32);
            write_cargo(out, cargo, box_center, yaw);
        }
    } else {
        draw_forklift(out, rel, yaw, lift_y);
        if let Some(cargo) = &lifter.cargo {
            let box_center = rel + rot(yaw, 0.0, 0.50 + lift_y + 0.06, -0.78);
            write_cargo(out, cargo, box_center, yaw);
        }
    }
}

/// Draws the translucent ghost preview of a lifter at `rel` facing `yaw` (used when placing a lifter from hand).
pub fn write_preview(out: &mut Vec<f32>, tier: u8, rel: Vec3, yaw: f64) {
    if tier == 0 {
        draw_pallet_jack(out, rel, yaw, 0.0);
    } else {
        draw_forklift(out, rel, yaw, 0.0);
    }
}

/// Draws the local player's first-person operator rig: tiller handle / forklift mast + forks + carried box sitting
/// cleanly low in front of the player so sightlines over the box stay open.
pub fn write_first_person(out: &mut Vec<f32>, lifter: &Lifter, feet_rel: Vec3, yaw: f64, aim_lift: f64) {
    let cargo_lift = if lifter.cargo.is_some() {
        let base_lift = if lifter.tier == 0 { 0.10 } else { 0.16 + aim_lift * 0.25 };
        base_lift * lifter.lift_progress()
    } else {
        0.0
    };
    if lifter.tier == 0 {
        // Walk-behind Pallet Jack: pump head & tiller right ahead of feet, forks reaching forward.
        let origin = feet_rel + rot(yaw, 0.0, 0.0, -0.58);
        draw_pallet_jack(out, origin, yaw, cargo_lift);
        if let Some(cargo) = &lifter.cargo {
            let box_center = origin + rot(yaw, 0.0, 0.50 + cargo_lift + 0.06, -0.32);
            write_cargo(out, cargo, box_center, yaw);
        }
    } else {
        // Stand-on Narrow-Aisle Forklift: player stands in the cab looking through the dual mast rails.
        let origin = feet_rel + rot(yaw, 0.0, 0.0, -0.18);
        draw_forklift_cab(out, origin, yaw, cargo_lift);
        if let Some(cargo) = &lifter.cargo {
            let box_center = origin + rot(yaw, 0.0, 0.50 + cargo_lift + 0.06, -0.96);
            write_cargo(out, cargo, box_center, yaw);
        }
    }
}

fn draw_pallet_jack(out: &mut Vec<f32>, base: Vec3, yaw: f64, lift_y: f64) {
    // Front load rollers under fork tips.
    wheel(out, base, yaw, [-0.24, 0.05, -0.62], 0.10, 0.09, RUBBER);
    wheel(out, base, yaw, [0.24, 0.05, -0.62], 0.10, 0.09, RUBBER);
    // Twin forged forks (rise slightly with lift_y).
    part(out, base, yaw, [-0.24, 0.09 + lift_y, -0.28], [0.13, 0.065, 0.84], ORANGE);
    part(out, base, yaw, [0.24, 0.09 + lift_y, -0.28], [0.13, 0.065, 0.84], ORANGE);
    // Rear steer wheels + crossbar apron.
    wheel(out, base, yaw, [-0.14, 0.09, 0.24], 0.18, 0.07, RUBBER);
    wheel(out, base, yaw, [0.14, 0.09, 0.24], 0.18, 0.07, RUBBER);
    part(out, base, yaw, [0.0, 0.16 + lift_y * 0.5, 0.18], [0.64, 0.16, 0.16], ORANGE);
    // Hydraulic pump cylinder.
    cyl(out, base, yaw, [0.0, 0.34, 0.24], 0.16, 0.32, GUNMETAL);
    // Upright tiller handle & ergonomic T-grip.
    part(out, base, yaw, [0.0, 0.72, 0.30], [0.055, 0.68, 0.055], METAL);
    part(out, base, yaw, [-0.11, 1.00, 0.30], [0.04, 0.12, 0.04], GUNMETAL);
    part(out, base, yaw, [0.11, 1.00, 0.30], [0.04, 0.12, 0.04], GUNMETAL);
    part(out, base, yaw, [0.0, 1.06, 0.30], [0.30, 0.05, 0.06], RUBBER);
}

fn draw_forklift(out: &mut Vec<f32>, base: Vec3, yaw: f64, lift_y: f64) {
    // Four solid rubber tires.
    wheel(out, base, yaw, [-0.36, 0.14, -0.26], 0.28, 0.11, RUBBER);
    wheel(out, base, yaw, [0.36, 0.14, -0.26], 0.28, 0.11, RUBBER);
    wheel(out, base, yaw, [-0.34, 0.12, 0.34], 0.24, 0.10, RUBBER);
    wheel(out, base, yaw, [0.34, 0.12, 0.34], 0.24, 0.10, RUBBER);
    // Twin steel forks + fork carriage (moves vertically by lift_y).
    part(out, base, yaw, [-0.24, 0.09 + lift_y, -0.78], [0.11, 0.055, 0.80], GUNMETAL);
    part(out, base, yaw, [0.24, 0.09 + lift_y, -0.78], [0.11, 0.055, 0.80], GUNMETAL);
    part(out, base, yaw, [0.0, 0.26 + lift_y, -0.40], [0.68, 0.36, 0.08], GUNMETAL);
    // Dual vertical mast rails + central hydraulic ram.
    part(out, base, yaw, [-0.28, 0.82, -0.34], [0.08, 1.48, 0.08], STEEL);
    part(out, base, yaw, [0.28, 0.82, -0.34], [0.08, 1.48, 0.08], STEEL);
    part(out, base, yaw, [0.0, 1.50, -0.34], [0.64, 0.08, 0.08], STEEL);
    cyl(out, base, yaw, [0.0, 0.68, -0.32], 0.09, 1.12, METAL);
    // Compact safety-yellow counterweight chassis & rear bumper.
    part(out, base, yaw, [0.0, 0.34, 0.10], [0.76, 0.44, 0.78], YELLOW);
    part(out, base, yaw, [0.0, 0.28, 0.48], [0.70, 0.26, 0.12], GUNMETAL);
    // Operator platform, steering column & ROPS overhead cage.
    part(out, base, yaw, [0.0, 0.62, 0.12], [0.28, 0.14, 0.34], RUBBER);
    part(out, base, yaw, [-0.34, 1.06, 0.40], [0.06, 1.06, 0.06], GUNMETAL);
    part(out, base, yaw, [0.34, 1.06, 0.40], [0.06, 1.06, 0.06], GUNMETAL);
    part(out, base, yaw, [0.0, 1.58, 0.04], [0.76, 0.07, 0.82], YELLOW);
    // Amber warning beacon on roof.
    cyl(out, base, yaw, [0.0, 1.66, 0.26], 0.13, 0.10, ORANGE);
}

/// First-person view from the stand-on cab: omits the overhead roof directly around the eye so it never clips the
/// camera, showing the steering dashboard, wide-spaced mast rails, carriage and forks clearly ahead.
fn draw_forklift_cab(out: &mut Vec<f32>, base: Vec3, yaw: f64, lift_y: f64) {
    // Low dashboard cowling + steering tiller & hydraulic levers.
    part(out, base, yaw, [0.0, 0.56, -0.34], [0.74, 0.38, 0.26], YELLOW);
    part(out, base, yaw, [-0.14, 0.88, -0.32], [0.06, 0.32, 0.06], GUNMETAL);
    cyl(out, base, yaw, [-0.14, 1.04, -0.30], 0.22, 0.04, RUBBER);
    part(out, base, yaw, [0.22, 0.86, -0.34], [0.04, 0.24, 0.04], ORANGE);
    // Wide-spaced mast rails ahead so the centre sightline is unobstructed.
    part(out, base, yaw, [-0.36, 0.90, -0.52], [0.07, 1.60, 0.07], STEEL);
    part(out, base, yaw, [0.36, 0.90, -0.52], [0.07, 1.60, 0.07], STEEL);
    part(out, base, yaw, [0.0, 1.72, -0.52], [0.80, 0.07, 0.07], STEEL);
    // Fork carriage & twin steel forks reaching ahead.
    part(out, base, yaw, [0.0, 0.26 + lift_y, -0.56], [0.76, 0.34, 0.07], GUNMETAL);
    part(out, base, yaw, [-0.24, 0.09 + lift_y, -0.96], [0.11, 0.055, 0.84], GUNMETAL);
    part(out, base, yaw, [0.24, 0.09 + lift_y, -0.96], [0.11, 0.055, 0.84], GUNMETAL);
}

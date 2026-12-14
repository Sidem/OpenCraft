//! Automatic geometric grasp synthesis from any item's 3D `ModelPart` boxes/cylinders (`grip.rs`).
//! Zero per-item hardcoding: inspects part slenderness, clearance, and bounding-box aspect ratio to classify every
//! held non-tool item into one of three universal human grasps (`Shaft`, `EdgePinch`, or `SideCradle`) and computes
//! the exact surface contact offset (from the item's center) and finger aperture so the hand never clips or hides.

use super::grip::{apply, mul, rx_m, rz_m, yaw_m, ModelPart, M3};
use super::skeleton::{GRIP_ITEM, GRIP_PINCH, GRIP_TOOL};
use crate::math::Vec3;
use std::f64::consts::FRAC_PI_2;

/// Universal geometric grasp family selected purely from the item model's 3D shape.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum GraspKind {
    /// Slender accessible shaft/mast (power pole, pipe, bottle, lever, rod): closed cylindrical wrap around shaft.
    Shaft,
    /// Wide flat slab/tray/plate (conveyor belt, rail, panel, gear, circuit): thumb on top rim, fingers underneath.
    EdgePinch,
    /// Chunky 3D cube/machine/crate/food: palm flush against outer-right lower side, fingers wrapping under bottom edge.
    SideCradle,
}

/// Complete synthesized grasp for one held item in item-local space (metres, relative to the item's visual center).
#[derive(Clone, Copy, Debug)]
pub(super) struct Grasp {
    pub kind: GraspKind,
    /// Where the hand's contact/wrist target sits relative to the item's center, in item-local metres (before item rotation).
    pub contact: Vec3,
    /// Hand orientation relative to the item's frame (`grip.rs` hand basis: +Y dorsal, -Y palm, -Z fingers, -X*side thumb).
    pub hand_local: M3,
    /// Shader grip mode (`GRIP_TOOL`, `GRIP_PINCH`, or `GRIP_ITEM`).
    pub mode: f32,
    /// Dynamic finger curl / pinch aperture (0..1) matched to shaft diameter or slab thickness.
    pub curl: f32,
}

/// Convenience entry point: extracts `held`'s model parts, computes its held scale `HELD_SIZE * size_mult / largest`
/// in avatar hand-metres, and synthesizes its grasp for `side` (`+1.0` right, `-1.0` left).
pub(super) fn analyze_item(held: crate::item::ItemId, size_mult: f64, side: f64) -> Option<Grasp> {
    let parts = super::grip::model(held);
    if parts.is_empty() {
        return None;
    }
    let (lo, hi) = bounds(&parts);
    let largest = (hi.x - lo.x).max(hi.y - lo.y).max(hi.z - lo.z).max(1e-6);
    let k = super::grip::HELD_SIZE * size_mult / largest;
    Some(analyze(&parts, k, side))
}

/// Analyzes `parts` (model-space boxes/cylinders scaled by `k` to held metres) for `side` (`+1.0` right, `-1.0` left)
/// and returns the best collision-free human grasp without any item-ID hardcoding.
pub(super) fn analyze(parts: &[ModelPart], k: f64, side: f64) -> Grasp {
    let (lo, hi) = bounds(parts);
    let mid = (lo + hi) * 0.5;
    let ext = (hi - lo) * k; // scaled world metres [W, H, D]

    // 1. Check for a slender, unobstructed graspable shaft (e.g. power pole mast, pipe, bottle, rod, antenna).
    if let Some((shaft_pt, shaft_axis, diam)) = find_shaft(parts, k, mid, ext, side) {
        let contact = (shaft_pt - mid) * k;
        // Align hand's thumb-to-pinky axis (-X_grip * side) with the shaft axis, palm facing inward toward the shaft!
        // For a vertical shaft (+Y), right hand uses rz(-FRAC_PI_2) * rx(-0.38), matching tool_hold's torch/pick grip.
        let hand_local = if shaft_axis.y.abs() > 0.6 {
            mul(rz_m(-side * FRAC_PI_2), rx_m(-0.38))
        } else if shaft_axis.x.abs() > 0.6 {
            // Horizontal crosswise bar (left-right): palm faces up-forward, fingers wrap up around the front.
            mul(yaw_m(-side * 0.22), mul(rx_m(0.18), rz_m(-side * 2.42)))
        } else {
            // Horizontal fore-aft rod/pipe: grip from outer side with wrist extending back-outward and fingers wrapping under.
            mul(yaw_m(-side * 0.35), mul(rx_m(0.12), rz_m(-side * 1.50)))
        };
        // Scale finger wrap aperture to shaft diameter: thin rods curl tighter, thicker masts wrap comfortably outside.
        let curl = (1.12 - diam * 4.8).clamp(0.55, 1.0) as f32;
        return Grasp { kind: GraspKind::Shaft, contact, hand_local, mode: GRIP_TOOL, curl };
    }

    // 2. Check for a wide, flat slab/tray/plate (conveyor belt, rail, panel, gear, circuit): pinch the near-outer rim!
    let horiz = ext.x.max(ext.z);
    if ext.y <= 0.125 && ext.y < 0.48 * horiz {
        // Contact right inside the outer rim (`+X` for right hand, `-X` for left) so the thumb clearly reaches INWARD
        // across the top rail (`+Y`) while all 4 fingers tuck cleanly underneath (`-Y`) and the wrist stays outside!
        let contact = Vec3::new(side * (ext.x * 0.5 - 0.018), -ext.y * 0.14, ext.z * 0.14);
        // `yaw_m(-side * 0.48)` aims fingers inward under the tray & wrist cleanly outward-back toward the elbow;
        // `rz_m(-side * 1.82)` angles the thumb over the top rail while keeping the 4 fingers safely below the bottom!
        let hand_local = mul(yaw_m(-side * 0.48), mul(rx_m(0.12), rz_m(-side * 1.82)));
        // Aperture tracks exact slab thickness (0.015 m thin plate -> 0.12; 0.095 m thick belt -> 0.90).
        let curl = ((ext.y - 0.012) / 0.095).clamp(0.12, 0.95) as f32;
        return Grasp { kind: GraspKind::EdgePinch, contact, hand_local, mode: GRIP_PINCH, curl };
    }

    // 3. Chunky 3D cube / machine / chest / crate / food: grip flush on the outer-lower side wall & corner!
    let small = horiz.max(ext.y) < 0.17;
    if small {
        // Small fruit/ore/ingot: cradle cleanly in an open inward-up cupped palm.
        let contact = Vec3::new(side * (ext.x * 0.25), -ext.y * 0.45, ext.z * 0.10);
        let hand_local = mul(yaw_m(-side * 0.32), mul(rx_m(0.14), rz_m(-side * 2.25)));
        return Grasp { kind: GraspKind::SideCradle, contact, hand_local, mode: GRIP_ITEM, curl: 0.72 };
    }
    // Full block/machine/chest: palm presses flush against the outer-right lower side wall, fingers curl cleanly
    // under the bottom-front edge, thumb braces visibly on the near-right face — never buried inside or behind!
    let contact = Vec3::new(side * (ext.x * 0.5 + 0.004), -ext.y * 0.26, ext.z * 0.22);
    let hand_local = mul(yaw_m(-side * 0.30), mul(rx_m(0.10), rz_m(-side * 1.72)));
    Grasp { kind: GraspKind::SideCradle, contact, hand_local, mode: GRIP_ITEM, curl: 0.55 }
}

/// Scans `parts` for the best slender, unobstructed graspable shaft; returns `(model_point, unit_axis, scaled_diameter)`.
fn find_shaft(parts: &[ModelPart], k: f64, mid: Vec3, ext: Vec3, side: f64) -> Option<(Vec3, Vec3, f64)> {
    let mut best: Option<(f64, Vec3, Vec3, f64)> = None;
    let is_flat_tray = ext.y < 0.45 * ext.x.max(ext.z) && ext.y <= 0.12;

    for (idx, p) in parts.iter().enumerate() {
        let s = p.size.map(|v| f64::from(v) * k);
        // Identify longest axis and cross-section thickness.
        let mut long_i = 0;
        if s[1] > s[long_i] {
            long_i = 1;
        }
        if s[2] > s[long_i] {
            long_i = 2;
        }
        let len = s[long_i];
        let diam = (0..3).filter(|&a| a != long_i).map(|a| s[a]).fold(0.0_f64, f64::max);
        // Must fit comfortably in a human fist and be distinctly elongated.
        if diam > 0.095 || len < 0.115 || len / diam.max(1e-4) < 1.85 {
            continue;
        }
        let mut axis = Vec3::new(p.basis[0][long_i], p.basis[1][long_i], p.basis[2][long_i]);
        let al = axis.length().max(1e-6);
        axis = axis * (1.0 / al);
        if axis.y < 0.0 {
            axis = axis * -1.0;
        }
        // On flat horizontal trays (like a conveyor belt's side frame rail), don't grab a perimeter bar as a shaft.
        if is_flat_tray && axis.y.abs() < 0.65 {
            continue;
        }

        // Sample 5 points along the central 65% of the shaft and pick the one with best hand clearance from other parts.
        let pc = Vec3::new(p.center[0], p.center[1], p.center[2]);
        let half_model = f64::from(p.size[long_i]) * 0.5;
        let hand_r = diam * 0.5 + 0.042;
        for t in [-0.28, -0.14, 0.0, 0.14, 0.28] {
            let sample = pc + axis * (t * half_model * 2.0);
            let sample_m = sample * k;
            // Check radial clearance against all other parts so we don't grab where a crossbar or base plate collides.
            let mut min_clear = 1.0_f64;
            for (j, o) in parts.iter().enumerate() {
                if j == idx {
                    continue;
                }
                let oc = Vec3::new(o.center[0], o.center[1], o.center[2]) * k;
                let oh = o.size.map(|v| f64::from(v) * k * 0.5);
                // Transform sample into `o`'s local box frame (transpose of orthonormal `o.basis`).
                let d = sample_m - oc;
                let lx = (d.x * o.basis[0][0] + d.y * o.basis[1][0] + d.z * o.basis[2][0]).abs() - oh[0];
                let ly = (d.x * o.basis[0][1] + d.y * o.basis[1][1] + d.z * o.basis[2][1]).abs() - oh[1];
                let lz = (d.x * o.basis[0][2] + d.y * o.basis[1][2] + d.z * o.basis[2][2]).abs() - oh[2];
                let dist = lx.max(0.0).hypot(ly.max(0.0)).hypot(lz.max(0.0)) + lx.max(ly).max(lz).min(0.0);
                min_clear = min_clear.min(dist);
            }
            if min_clear < 0.014 {
                continue; // Too cramped for fingers to wrap cleanly here!
            }
            // Score: prefer vertical shafts, generous clearance, central position (or same-side near post on symmetric cages).
            let dx_m = (sample.x - mid.x) * k;
            let dz_m = (sample.z - mid.z) * k;
            let horiz_off = dx_m.hypot(dz_m);
            let upright_bonus = if axis.y.abs() > 0.7 { 0.45 } else { 0.0 };
            let clear_score = (min_clear / hand_r).min(1.5) * 0.35;
            let center_score = (0.14 - horiz_off).max(0.0) * 1.8;
            // On multi-post frames (e.g. belt lift / cage), prefer the post on the hand's own near side so the arm never crosses over!
            let side_score = dx_m * side * 0.75 + dz_m * 0.35;
            let comfort_diam = 1.0 - ((diam - 0.045).abs() / 0.06).min(1.0);
            // Slightly prefer lower-middle of an upright shaft (feels balanced in hand).
            let balance = if axis.y.abs() > 0.7 { (0.12 - (t + 0.08).abs()).max(0.0) } else { 0.0 };
            let score =
                upright_bonus + clear_score + center_score + side_score + len * 0.9 + comfort_diam * 0.25 + balance;
            if best.map_or(true, |b| score > b.0) {
                best = Some((score, sample, axis, diam));
            }
        }
    }
    best.map(|(_, pt, ax, d)| (pt, ax, d))
}

/// Model-space axis-aligned bounding box `(lo, hi)` of `parts`.
pub(super) fn bounds(parts: &[ModelPart]) -> (Vec3, Vec3) {
    let (mut lo, mut hi) = ([f64::MAX; 3], [f64::MIN; 3]);
    for p in parts {
        let half = p.size.map(|s| f64::from(s) * 0.5);
        for a in 0..3 {
            let reach: f64 = (0..3).map(|j| p.basis[a][j].abs() * half[j]).sum();
            lo[a] = lo[a].min(p.center[a] - reach);
            hi[a] = hi[a].max(p.center[a] + reach);
        }
    }
    if parts.is_empty() {
        return (Vec3::ZERO, Vec3::ZERO);
    }
    (Vec3::new(lo[0], lo[1], lo[2]), Vec3::new(hi[0], hi[1], hi[2]))
}

/// Computes the wrist world/rig-local offset from the grasp contact point for a given `Grasp` and `scale`,
/// so the palm/fingers land flush on the item's contact surface without clipping inside.
pub(super) fn wrist_from_contact(grasp: &Grasp, hand_basis: M3, scale: f64) -> Vec3 {
    // Contact point inside the hand's own grip frame (`+Y` dorsal, `-Y` palm, `-Z` fingers):
    let hand_contact = match grasp.kind {
        // Shaft sits squarely inside the closed finger cylinder (`GRIP_POCKET`).
        GraspKind::Shaft => Vec3::new(0.0, -0.032, -0.068),
        // Flat edge sits right in the thumb-index pinch web (`-0.016` palm, `-0.072` finger base).
        GraspKind::EdgePinch => Vec3::new(0.0, -0.016, -0.072),
        // Block side rests flush against the palm face (`-0.022` palm, `-0.056` center of palm).
        GraspKind::SideCradle => Vec3::new(0.0, -0.022, -0.056),
    };
    apply(hand_basis, hand_contact * (-scale))
}

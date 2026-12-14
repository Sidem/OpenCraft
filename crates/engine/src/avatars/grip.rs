//! How an item sits in a hand (`model.rs` draws it, on an avatar and in first person): every item at one size, its
//! largest side [`HELD_SIZE`] (a block's cube is that size; a tool with a handle `Hold::size` times that), held by its
//! middle; a tool is held at its grip (`tool_hold.rs`), its working end leading its stroke. Each part's turn (its own yaw, lean or round axis) is
//! composed with the wrist's exactly and split back into the yaw, roll and pitch the box shader applies
//! (`render/box-glsl.ts`: yaw · roll · pitch), so a held item keeps its shape at any wrist angle: in first person it stays
//! still on screen while the camera looks up and down.
//! Invariant: positions are in the rig's frame before its yaw (x right, y up, -z ahead), sizes in blocks.

use super::tool_hold::{self, Pose, Stroke};
use crate::factory::{Axis, Form};
use crate::item::{self, ItemId};
use crate::item_models;
use crate::math::Vec3;
use std::f64::consts::{FRAC_PI_2, PI};

/// The largest side of a held item on an avatar, in blocks (first person scales it with the view hand). A block's
/// cube was 0.21; every item is now that size and 30% more.
pub const HELD_SIZE: f64 = 0.273;
/// Where a tool's grip sits from the hand's attachment point (`model.rs` passes `hand::GRIP_POCKET`, so zero offset).
const TOOL_AT: [f64; 3] = [0.0, 0.0, 0.0];
/// Where the middle of anything else sits from the hand's centre: about as far ahead as the old block cube's middle,
/// and high enough that a thin item (a drone) shows over the first-person hand while a block's top stays below the
/// crosshair. It turns about there.
pub(super) const HOLD_AT: [f64; 3] = [0.0, 0.088, -0.1];
pub(super) const HOLD_OFFSET: Vec3 = Vec3::new(HOLD_AT[0], HOLD_AT[1], HOLD_AT[2]);
/// First person draws held items this much larger than the hand's scale (as games draw view models), so a block shows
/// about 30% wider on screen than its old cube (measured: 192 px before, 206 px at 1.0 on an 800 px view) while every
/// item stays inside the body (`avatars/tests.rs`).
pub(super) const VIEW_GROW: f64 = 1.15;

/// One box of a held item, ready for the rig.
pub(super) struct HeldPart {
    pub center: Vec3,
    pub size: [f32; 3],
    /// Added to the rig's yaw.
    pub yaw: f64,
    pub pitch: f64,
    pub roll: f64,
    pub tex: [u16; 3],
    /// A round body, with its far end's width share.
    pub taper: Option<f32>,
}

/// How a tool sits before its stroke: `(turn about handle, lean forward about x, roll about -z)`.
/// From the model's axes: a pick's or axe's edge along +x, a shovel's blade face towards +z, a bladerang's arms towards +x.
pub(super) fn rest(stroke: Stroke, view: bool) -> (M3, f64, f64) {
    match (stroke, view) {
        // Pickaxe: edge straight ahead in the arm's vertical swing plane on an avatar; angled toward crosshair in POV.
        (Stroke::Pick, false) => (yaw_m(-FRAC_PI_2), 0.0, 0.0),
        (Stroke::Pick, true) => (yaw_m(-2.15), -0.48, -0.06),
        // Axe: upright at rest on an avatar; angled diagonally in POV so the cutting blade leads a side-chop.
        (Stroke::Axe, false) => (yaw_m(-FRAC_PI_2), 0.0, 0.0),
        (Stroke::Axe, true) => (yaw_m(-1.95), -0.40, -0.26),
        // Shovel: blade up and ahead in POV so the face is visible and ready to stab down & scoop.
        (Stroke::Dig, false) => (IDENTITY, 0.0, 0.0),
        (Stroke::Dig, true) => (yaw_m(-0.4), PI - 0.55, 0.0),
        // Bladerang: held flat, arms inward toward the crosshair for a horizontal throw.
        (Stroke::Sweep, false) => (yaw_m(-FRAC_PI_2), 0.0, 0.0),
        (Stroke::Sweep, true) => (yaw_m(PI), -0.3, 0.0),
        // Flamethrower: model points along +x; turn -π/2 so the chrome torch bell aims straight ahead (-z) toward the crosshair.
        (Stroke::Aim, false) => (yaw_m(-FRAC_PI_2), 0.0, 0.0),
        (Stroke::Aim, true) => (yaw_m(-FRAC_PI_2 - 0.11), 0.03, 0.0),
        // Fishing rod: along the handle's line with the reel ahead, so an avatar's forearm sets its slope; in POV up
        // and ahead, tipped a little towards the crosshair.
        (Stroke::Rod, false) => (IDENTITY, 0.0, 0.0),
        (Stroke::Rod, true) => (IDENTITY, -0.60, 0.10),
        // Handheld torch: upright on an avatar, tilted slightly forward-outward in POV so the flame dances in view.
        (Stroke::Punch, false) => (IDENTITY, 0.0, 0.0),
        (Stroke::Punch, true) => (yaw_m(0.18), -0.24, -0.05),
    }
}

/// `held` in the hand at `hand`, the wrist turned by `pitch` about x, at `scale` times its size on an avatar. Anything
/// but a tool turns by `tip` about x through its middle (plus any strike `pose`); a tool is held at its grip and posed
/// by `pose` (`tool_hold.rs`). First person (`view`) holds tools so their working end shows.
#[allow(clippy::too_many_arguments)]
pub(super) fn held_parts(
    held: ItemId,
    hand: Vec3,
    pitch: f64,
    tip: f64,
    scale: f64,
    view: bool,
    pose: &Pose,
) -> Vec<HeldPart> {
    let mut parts = model(held);
    if parts.is_empty() {
        return Vec::new();
    }
    // The model's bounds, each part's box turned as it is drawn.
    let (mut lo, mut hi) = ([f64::MAX; 3], [f64::MIN; 3]);
    for p in &parts {
        let half = p.size.map(|s| f64::from(s) * 0.5);
        for a in 0..3 {
            let reach: f64 = (0..3).map(|j| p.basis[a][j].abs() * half[j]).sum();
            lo[a] = lo[a].min(p.center[a] - reach);
            hi[a] = hi[a].max(p.center[a] + reach);
        }
    }
    let largest = (0..3).map(|a| hi[a] - lo[a]).fold(1e-6, f64::max);
    let tool = tool_hold::hold(held);
    let size = tool.as_ref().map_or(1.0, |t| t.size[usize::from(view)]) * if view { VIEW_GROW } else { 1.0 };
    let k = HELD_SIZE * size * scale / largest;
    let v = |a: [f64; 3]| Vec3::new(a[0], a[1], a[2]);
    if let Some(t) = tool.as_ref().filter(|t| t.stroke == Stroke::Rod) {
        flex_rod(&mut parts, t.grip[1], pose);
    }
    // The item's own turn about its pivot, in the hand's frame. A tool swings along its edge (about its model z), then
    // rolls, leans and sweeps with the wrist.
    let (pivot, anchor, own) = match tool {
        Some(t) => {
            let (turn, lean, base_roll) = rest(t.stroke, view);
            let own = mul(
                yaw_m(pose.sweep),
                mul(rx_m(lean + pose.lean), mul(rz_m(base_roll + pose.roll), mul(turn, rz_m(-pose.swing)))),
            );
            (v(t.grip), v(TOOL_AT) * scale, own)
        }
        None => {
            let mid = Vec3::new((lo[0] + hi[0]) * 0.5, (lo[1] + hi[1]) * 0.5, (lo[2] + hi[2]) * 0.5);
            let own = mul(yaw_m(pose.sweep * 0.6), mul(rz_m(pose.roll * 0.5), rx_m(tip + pose.lean * 0.7)));
            (mid, v(HOLD_AT) * scale, own)
        }
    };
    let tilt = rx_m(pitch);
    let whole = mul(tilt, own);
    parts
        .into_iter()
        .map(|p| {
            let local = (Vec3::new(p.center[0], p.center[1], p.center[2]) - pivot) * k;
            let (yaw, roll, pitch) = euler(mul(whole, p.basis));
            HeldPart {
                center: hand + apply(tilt, anchor + apply(own, local)),
                size: p.size.map(|s| (f64::from(s) * k) as f32),
                yaw,
                pitch,
                roll,
                tex: p.tex,
                taper: p.taper,
            }
        })
        .collect()
}

/// Turns a rod's reel (its first parts, `item_models::ROD_REEL`) by `pose.crank` and bows its blank above the grip at
/// height `grip` forward (-z), softer towards the tip, until the tip points `pose.bend` further down.
fn flex_rod(parts: &mut [ModelPart], grip: f64, pose: &Pose) {
    let (reel, count) = item_models::ROD_REEL;
    let turn = rx_m(pose.crank);
    for p in &mut parts[..count] {
        let at = apply(turn, Vec3::new(p.center[0], p.center[1] - reel[0], p.center[2] - reel[1]));
        p.center = [at.x, at.y + reel[0], at.z + reel[1]];
        p.basis = mul(turn, p.basis);
    }
    let long = 0.5 - grip;
    for p in parts.iter_mut().skip(count) {
        let up = p.center[1] - grip;
        if up <= 0.0 {
            continue;
        }
        let bow = rx_m(-pose.bend * (up / long) * (up / long));
        let off = apply(bow, Vec3::new(p.center[0], 0.0, p.center[2]));
        let ahead = pose.bend * up * up * up / (3.0 * long * long);
        p.center = [off.x, grip + up + off.y, off.z - ahead];
        p.basis = mul(bow, p.basis);
    }
}

/// `item`'s model placed on a body (worn gear, `worn.rs`): its origin at `at`, turned by `turn`, `k` blocks a model unit.
pub(super) fn placed_parts(item: ItemId, at: Vec3, turn: M3, k: f64) -> Vec<HeldPart> {
    model(item)
        .into_iter()
        .map(|p| {
            let (yaw, roll, pitch) = euler(mul(turn, p.basis));
            let local = Vec3::new(p.center[0], p.center[1], p.center[2]) * k;
            let size = p.size.map(|s| (f64::from(s) * k) as f32);
            HeldPart { center: at + apply(turn, local), size, yaw, pitch, roll, tex: p.tex, taper: p.taper }
        })
        .collect()
}

/// A part of a held item in model space: its box's size as drawn and the turn from that box to the model.
pub(super) struct ModelPart {
    pub center: [f64; 3],
    pub size: [f32; 3],
    pub basis: M3,
    pub tex: [u16; 3],
    pub taper: Option<f32>,
}

/// The parts of `held`'s model, or a block's cube (none for nothing or an unknown item).
pub(super) fn model(held: ItemId) -> Vec<ModelPart> {
    let parts = item_models::held_parts(held);
    if parts.is_empty() {
        return item::def(held)
            .filter(|_| held != ItemId::NONE)
            .map(|def| ModelPart { center: [0.0; 3], size: [1.0; 3], basis: IDENTITY, tex: def.tex, taper: None })
            .into_iter()
            .collect();
    }
    parts
        .iter()
        .map(|p| {
            let [x, y, z] = p.size;
            let own = yaw_m(f64::from(p.yaw));
            // As `make_round` lays a round body and `push_shape` leans a box.
            let (size, basis, taper) = match p.form {
                Form::Box => (p.size, own, None),
                Form::Lean(lean) => (p.size, mul(own, rx_m(f64::from(lean))), None),
                Form::Round(Axis::Up, t) => (p.size, own, Some(t)),
                Form::Round(Axis::Z, t) => ([x, z, y], mul(own, rx_m(FRAC_PI_2)), Some(t)),
                Form::Round(Axis::X, t) => ([z, x, y], mul(own, mul(yaw_m(-FRAC_PI_2), rx_m(FRAC_PI_2))), Some(t)),
            };
            ModelPart { center: p.center.map(f64::from), size, basis, tex: p.tex, taper }
        })
        .collect()
}

/// A rotation, rows of a 3×3 matrix.
pub(super) type M3 = [[f64; 3]; 3];

pub(super) const IDENTITY: M3 = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];

/// The shader's yaw: x towards (cos, 0, sin), -z towards (sin, 0, -cos).
pub(super) fn yaw_m(a: f64) -> M3 {
    let (s, c) = a.sin_cos();
    [[c, 0.0, -s], [0.0, 1.0, 0.0], [s, 0.0, c]]
}

/// The shader's pitch: y towards (0, cos, sin).
pub(super) fn rx_m(a: f64) -> M3 {
    let (s, c) = a.sin_cos();
    [[1.0, 0.0, 0.0], [0.0, c, -s], [0.0, s, c]]
}

/// The shader's roll: x towards (cos, sin, 0).
pub(super) fn rz_m(a: f64) -> M3 {
    let (s, c) = a.sin_cos();
    [[c, -s, 0.0], [s, c, 0.0], [0.0, 0.0, 1.0]]
}

pub(super) fn mul(a: M3, b: M3) -> M3 {
    let mut m = [[0.0; 3]; 3];
    for (i, row) in m.iter_mut().enumerate() {
        for (j, v) in row.iter_mut().enumerate() {
            *v = (0..3).map(|k| a[i][k] * b[k][j]).sum();
        }
    }
    m
}

pub(super) fn apply(m: M3, v: Vec3) -> Vec3 {
    let r = |i: usize| m[i][0] * v.x + m[i][1] * v.y + m[i][2] * v.z;
    Vec3::new(r(0), r(1), r(2))
}

/// `m` as the shader's yaw, roll and pitch (`m` = yaw · roll · pitch).
pub(super) fn euler(m: M3) -> (f64, f64, f64) {
    let roll = m[1][0].clamp(-1.0, 1.0).asin();
    if roll.cos() < 1e-6 {
        // Rolled a quarter turn: pitch and yaw turn about one axis; all of it goes to yaw.
        return ((-m[0][2]).atan2(m[2][2]), roll, 0.0);
    }
    (m[2][0].atan2(m[0][0]), roll, (-m[1][2]).atan2(m[1][1]))
}

/// For tests: the shader's turn of a record with this yaw, roll and pitch.
#[cfg(test)]
fn compose(yaw: f64, roll: f64, pitch: f64) -> M3 {
    mul(yaw_m(yaw), mul(rz_m(roll), rx_m(pitch)))
}

#[cfg(test)]
mod tests;

//! Shared Kestrel forearm and articulated mechanical hand, used by both the 3rd-person avatar (`model::push_avatar`)
//! and the 1st-person POV arms (`view_hand.rs`) so the two match in silhouette, materials and colour accents.
//!
//! Hand-local axes (for `side = +1.0` right hand, mirrored by `side` for left):
//! `-z` points forward along the fingers, `+y` is the dorsal back of the hand, `-x * side` is the thumb/index edge
//! (which aligns with an upright tool handle's `+y` axis via `rz_m(-FRAC_PI_2)`). Every part is oriented through
//! `grip::M3` so the whole hand turns rigidly with the wrist and stays locked around a tool handle at any stroke angle.

use super::grip::{apply, euler, mul, rx_m, yaw_m, M3};
use crate::block::tex;
use crate::math::Vec3;

/// Center of the cylinder enclosed by the curled palm, fingers and thumb when gripping a tool handle (hand-local,
/// in avatar-scale blocks). Tool grips attach here so shafts pass right through the fist.
pub(super) const GRIP_POCKET: Vec3 = Vec3::new(0.0, -0.035, -0.067);

/// Finger and thumb curl state for the articulated hand.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum HandGrip {
    /// Curl from a loose rest to a closed fist as the work gesture blends in.
    Bare(f64),
    /// Fingers wrapped cleanly around a tool handle with the thumb braced over it.
    Tool,
    /// Gently cupped hand supporting a held block or non-tool item.
    Item,
}

/// One oriented box of a forearm or hand, in rig-local space (before rig yaw).
pub(super) struct HandPart {
    pub center: Vec3,
    pub size: [f32; 3],
    pub yaw: f64,
    pub pitch: f64,
    pub roll: f64,
    pub taper: f32,
    pub layer: u16,
}

/// Builds the Kestrel forearm from `elbow` to `wrist`: petrol-teal under-sleeve, tapered ivory ceramic gauntlet,
/// amber outer armor rib, teal wrist collar, wrist joint ball and gold telemetry pip.
pub(super) fn forearm_parts(elbow: Vec3, wrist: Vec3, dorsal_hint: Vec3, scale: f64) -> Vec<HandPart> {
    let delta = wrist - elbow;
    let len = delta.length().max(1e-5);
    let y_axis = delta * (1.0 / len); // +Y runs from elbow toward wrist.
    let proj = dorsal_hint - y_axis * dot(dorsal_hint, y_axis);
    let x_axis = if proj.length() > 1e-4 {
        proj * (1.0 / proj.length())
    } else {
        let fallback = if y_axis.x.abs() < 0.9 { Vec3::new(1.0, 0.0, 0.0) } else { Vec3::new(0.0, 0.0, 1.0) };
        let f = fallback - y_axis * dot(fallback, y_axis);
        f * (1.0 / f.length())
    };
    let z_axis = cross(x_axis, y_axis);
    let basis = cols(x_axis, y_axis, z_axis);
    let (yaw, roll, pitch) = euler(basis);
    let mut out = Vec::with_capacity(6);
    let s = scale;
    let mut add = |local: Vec3, size: [f64; 3], taper: f32, layer: u16| {
        out.push(HandPart {
            center: elbow + apply(basis, local),
            size: size.map(|v| v as f32),
            yaw,
            pitch,
            roll,
            taper,
            layer,
        });
    };
    // Petrol-teal inner sleeve connecting from upper arm into the wrist.
    add(Vec3::new(0.0, len * 0.48, 0.0), [0.098 * s, len * 0.94, 0.102 * s], 0.88, tex::AVATAR_SUIT);
    // Sculpted ivory ceramic gauntlet covering the forearm (matches torso & shin armor).
    add(Vec3::new(0.008 * s, len * 0.50, 0.0), [0.122 * s, len * 0.64, 0.128 * s], 0.83, tex::AVATAR_SKIN);
    // Amber outer gauntlet guard ridge along the dorsal face.
    add(Vec3::new(0.063 * s, len * 0.54, 0.0), [0.022 * s, len * 0.40, 0.046 * s], 0.88, tex::AVATAR_HELMET);
    // Teal wrist collar seated near the end of the gauntlet.
    add(Vec3::new(0.0, len * 0.88, 0.0), [0.119 * s, (0.042 * s).min(len * 0.20), 0.122 * s], 0.92, tex::AVATAR_SUIT);
    // Rounded graphite wrist joint bridging seamlessly into the heel of the palm at any wrist angle.
    add(Vec3::new(0.0, len * 0.98, 0.0), [0.084 * s, (0.062 * s).min(len * 0.25), 0.088 * s], 0.95, tex::AVATAR_JOINT);
    // Small glowing gold telemetry indicator on the outer wrist cuff.
    add(
        Vec3::new(0.060 * s, len * 0.88, 0.0),
        [0.016 * s, (0.022 * s).min(len * 0.14), 0.054 * s],
        1.0,
        tex::AVATAR_TRIM,
    );
    out
}

/// Builds the modelled Kestrel mechanical hand anchored at `wrist` with orientation `basis` (columns are hand local
/// `+X`, `+Y` dorsal, `+Z` toward wrist; fingers extend along `-Z`), scaled by `scale`, for `side` (`+1.0` right,
/// `-1.0` left) in pose `grip`.
pub(super) fn hand_parts(wrist: Vec3, basis: M3, scale: f64, side: f64, grip: HandGrip) -> Vec<HandPart> {
    let mut out = Vec::with_capacity(20);
    let s = scale;
    let push_local = |out: &mut Vec<HandPart>, pos: Vec3, local_m: M3, size: [f64; 3], taper: f32, layer: u16| {
        let (yaw, roll, pitch) = euler(mul(basis, local_m));
        out.push(HandPart {
            center: wrist + apply(basis, pos * s),
            size: size.map(|v| (v * s) as f32),
            yaw,
            pitch,
            roll,
            taper,
            layer,
        });
    };
    let id = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
    // A soft palm under a narrower shell. The inset and the two raised guards leave the hinge line visible.
    let mut plate =
        |x: f64, y, z, size, taper, layer| push_local(&mut out, Vec3::new(side * x, y, z), id, size, taper, layer);
    plate(0.0, -0.002, -0.041, [0.111, 0.043, 0.094], 0.92, tex::AVATAR_JOINT);
    plate(0.0, 0.019, -0.042, [0.109, 0.026, 0.077], 0.86, tex::AVATAR_SKIN);
    plate(0.0, 0.032, -0.038, [0.064, 0.007, 0.043], 0.91, tex::AVATAR_SUIT);
    plate(0.0, 0.036, -0.038, [0.034, 0.005, 0.009], 1.0, tex::AVATAR_TRIM);
    for x in [-0.027, 0.027] {
        plate(x, 0.017, -0.081, [0.050, 0.025, 0.023], 0.85, tex::AVATAR_HELMET);
    }

    // Negative yaw sends the right thumb outwards (-x). It opposes the index across the shaft when gripping.
    let (spread, fold, opposition, proximal, middle, tip) = match grip {
        HandGrip::Bare(q) => {
            (0.68 - 0.58 * q, 0.30 + 0.97 * q, 0.22 + 0.70 * q, 0.15 + 1.29 * q, 0.28 + 1.14 * q, 0.18 + 0.78 * q)
        }
        HandGrip::Item => (0.70, 0.32, 0.39, 0.33, 0.46, 0.26),
        HandGrip::Tool => (0.16, 1.21, 0.75, 1.26, 0.69, 0.77),
    };
    let root = Vec3::new(-side * 0.048, -0.004, -0.026);
    let thumb = mul(yaw_m(-side * spread), rx_m(-fold));
    let end = root + apply(thumb, Vec3::new(0.0, 0.0, -0.042));
    push_local(&mut out, (root + end) * 0.5, thumb, [0.035, 0.033, 0.049], 0.91, tex::AVATAR_SUIT);
    let pad = mul(yaw_m(side * opposition), rx_m(-0.25));
    push_local(
        &mut out,
        end + apply(pad, Vec3::new(0.0, 0.0, -0.020)),
        pad,
        [0.030, 0.029, 0.047],
        0.88,
        tex::AVATAR_SKIN,
    );

    // Independent knuckle, middle and fingertip joints. Small overlaps cover the hinges through the full curl.
    for (x, length, extra) in [(-0.041, 1.0, 0.0), (-0.014, 1.08, 0.045), (0.013, 1.0, 0.095), (0.039, 0.82, 0.17)] {
        // The short outer finger reaches over the near face of a handle before its pad folds in.
        let (length, extra) =
            if grip == HandGrip::Tool { (0.65 + 0.35 * length, extra * 0.55) } else { (length, extra) };
        let mut joint = Vec3::new(side * x, 0.004, -0.086);
        let splay = if matches!(grip, HandGrip::Bare(_)) { (1.45 - proximal) * x * 1.35 } else { 0.0 };
        for (len, curl, width, layer) in [
            (0.038, proximal, 0.025, tex::AVATAR_SKIN),
            (0.025, proximal + middle, 0.023, tex::AVATAR_JOINT),
            (0.020, proximal + middle + tip, 0.022, tex::AVATAR_SUIT),
        ] {
            let m = mul(yaw_m(side * splay), rx_m(-curl - extra));
            let next = joint + apply(m, Vec3::new(0.0, 0.0, -len * length));
            push_local(&mut out, (joint + next) * 0.5, m, [width, width, len * length + 0.006], 0.92, layer);
            joint = next;
        }
    }
    out
}

/// Builds an orthonormal right-handed rotation matrix from column vectors `(x, y, z)`.
pub(super) fn cols(x: Vec3, y: Vec3, z: Vec3) -> M3 {
    [[x.x, y.x, z.x], [x.y, y.y, z.y], [x.z, y.z, z.z]]
}

fn dot(a: Vec3, b: Vec3) -> f64 {
    a.x * b.x + a.y * b.y + a.z * b.z
}

fn cross(a: Vec3, b: Vec3) -> Vec3 {
    Vec3::new(a.y * b.z - a.z * b.y, a.z * b.x - a.x * b.z, a.x * b.y - a.y * b.x)
}

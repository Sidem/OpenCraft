//! The quarry's model (presentation only): an industrial hydraulic control station at the rim, full-depth steel corner
//! stanchions and shoring collars framing the excavation pit down to `dig.bottom`, elevated crane runway rails, a
//! twin-girder travelling bridge with wheeled end-trucks, and a rotary hydraulic drill trolley whose spinning cylindrical
//! drill string and tapered rock-crushing bit reach down to the block being dug.

use std::f32::consts::FRAC_PI_2;

use crate::block::tex;
use crate::math::{anim_angle, anim_sin, Vec3};

use super::super::render::{push_box, push_cone, push_round, Axis};
use super::super::{tier_mark, DIRS};
use super::{Quarry, QuarryMode, QuarryStatus};

/// How high the gantry runway sits above the quarry's top dig layer.
const GANTRY: f64 = 3.0;
/// Share of each block's dig time the head spends travelling to it.
const TRAVEL: f64 = 0.3;
/// Vertical spacing (blocks) between intermediate perimeter shoring collars inside deep pits.
const RING_STEP: i32 = 6;

pub(super) fn draw(q: &Quarry, out: &mut Vec<f32>, rel: Vec3, time: f64) {
    let centre = q.pos.as_vec3() + Vec3::new(0.5, 0.5, 0.5);
    let at = |p: Vec3| rel + (p - centre);
    let yaw = f32::from(q.facing) * FRAC_PI_2;
    let loc = |lx: f64, ly: f64, lz: f64| {
        let (s, c) = (f64::from(yaw).sin(), f64::from(yaw).cos());
        rel + Vec3::new(c * lx - s * lz, ly, s * lx + c * lz)
    };

    let housing = [tex::QUARRY_TOP, tex::QUARRY_SIDE, tex::FRAME];
    let truss = [tex::QUARRY_TRUSS; 3];
    let frame = [tex::FRAME; 3];
    let steel = [tex::STEEL; 3];
    let brass = [tex::MAT_BRASS; 3];

    // Hydraulic control and power unit at the quarry rim (oriented with `q.facing`, pit at local -z).
    push_box(out, loc(0.0, -0.42, 0.0), yaw, [0.96, 0.16, 0.96], 0.0, frame, false);
    if q.tier > 0 {
        push_box(out, loc(0.0, -0.34, 0.0), yaw, [0.94, 0.09, 0.94], 0.0, [tex::stripe(q.tier); 3], false);
    }
    push_box(out, loc(0.0, -0.06, -0.04), yaw, [0.84, 0.54, 0.72], 0.0, housing, false);
    tier_mark::ring(out, loc(0.0, -0.22, -0.04), yaw, [0.43, 0.37], q.tier);
    // Rear cylindrical hydraulic fluid reservoir & pressure manifold.
    push_round(
        out,
        loc(0.0, -0.08, 0.38),
        yaw,
        Axis::X,
        [0.76, 0.30, 0.30],
        1.0,
        [tex::MAT_GUNMETAL, tex::STEEL, tex::MAT_GUNMETAL],
        false,
    );
    push_round(out, loc(0.0, 0.10, 0.38), yaw, Axis::Up, [0.14, 0.12, 0.14], 1.0, brass, false);
    // Top operator telemetry console hood + high-visibility status beacon mast.
    push_box(out, loc(-0.08, 0.30, -0.08), yaw, [0.56, 0.20, 0.50], 0.0, housing, false);
    push_round(out, loc(0.30, 0.36, -0.22), yaw, Axis::Up, [0.08, 0.32, 0.08], 1.0, steel, false);
    push_round(out, loc(0.30, 0.56, -0.22), yaw, Axis::Up, [0.16, 0.14, 0.16], 1.0, [lamp(q.status); 3], false);

    // Pit framing & shoring structure: full-depth vertical stanchions for `Shaft`, rim footings for `Terraced`/`Ramp`,
    // and base-to-crest stanchions for `Hillside` cuts.
    let dig = q.dig_box();
    let (lo, hi) = dig.bounds();
    let (x0, x1, z0, z1) = (lo.x as f64, hi.x as f64 + 1.0, lo.z as f64, hi.z as f64 + 1.0);
    let (pit_bottom, beam) = (dig.bottom as f64, dig.top as f64 + GANTRY);
    let col_base = match q.mode {
        QuarryMode::Shaft | QuarryMode::Hillside => pit_bottom,
        QuarryMode::Terraced | QuarryMode::Ramp => dig.top as f64,
    };
    let col_top = beam + 0.30;
    let col_h = (col_top - col_base).max(0.5) as f32;
    let col_mid = (col_base + col_top) * 0.5;
    for (x, z) in [(x0, z0), (x1, z0), (x0, z1), (x1, z1)] {
        push_box(out, at(Vec3::new(x, col_mid, z)), 0.0, [0.24, col_h, 0.24], 0.0, truss, true);
        push_box(out, at(Vec3::new(x, col_base + 0.12, z)), 0.0, [0.42, 0.24, 0.42], 0.0, frame, false);
        push_box(out, at(Vec3::new(x, beam + 0.18, z)), 0.0, [0.36, 0.26, 0.36], 0.0, housing, false);
    }

    let along_z = DIRS[q.facing as usize].z != 0;
    let (mx, mz) = ((x0 + x1) / 2.0, (z0 + z1) / 2.0);
    let (lx, lz) = ((x1 - x0) as f32, (z1 - z0) as f32);

    // Horizontal perimeter shoring rings: full-depth collars for `Shaft`, rim collar for `Terraced`/`Ramp`, and
    // base+crest collars for `Hillside`.
    let mut ring_ys = Vec::new();
    match q.mode {
        QuarryMode::Shaft => {
            ring_ys.push(pit_bottom + 0.14);
            let mut y = dig.bottom + RING_STEP;
            while y < dig.top {
                ring_ys.push(y as f64 + 0.14);
                y += RING_STEP;
            }
            if dig.top > dig.bottom {
                ring_ys.push(dig.top as f64 + 0.14);
            }
        }
        QuarryMode::Terraced | QuarryMode::Ramp => {
            ring_ys.push(dig.top as f64 + 0.14);
        }
        QuarryMode::Hillside => {
            ring_ys.push(pit_bottom + 0.14);
            if dig.top > dig.bottom {
                ring_ys.push(dig.top as f64 + 0.14);
            }
        }
    }
    for ry in ring_ys {
        for z in [z0, z1] {
            push_box(out, at(Vec3::new(mx, ry, z)), 0.0, [lx, 0.16, 0.16], 0.0, truss, true);
        }
        for x in [x0, x1] {
            push_box(out, at(Vec3::new(x, ry, mz)), 0.0, [0.16, 0.16, lz], 0.0, truss, true);
        }
    }

    // Elevated crane runway girders with steel rail caps, plus transverse end tie-beams.
    for s in [0.0, 1.0] {
        let (rc, rsize, cap_size, ec, esize) = if along_z {
            (
                Vec3::new(x0 + (x1 - x0) * s, beam, mz),
                [0.24, 0.28, lz],
                [0.10, 0.08, lz],
                Vec3::new(mx, beam - 0.08, z0 + (z1 - z0) * s),
                [lx, 0.20, 0.20],
            )
        } else {
            (
                Vec3::new(mx, beam, z0 + (z1 - z0) * s),
                [lx, 0.28, 0.24],
                [lx, 0.08, 0.10],
                Vec3::new(x0 + (x1 - x0) * s, beam - 0.08, mz),
                [0.20, 0.20, lz],
            )
        };
        push_box(out, at(rc), 0.0, rsize, 0.0, truss, true);
        push_box(out, at(rc + Vec3::new(0.0, 0.18, 0.0)), 0.0, cap_size, 0.0, [tex::MAT_METAL; 3], true);
        push_box(out, at(ec), 0.0, esize, 0.0, truss, true);
    }

    // Twin-girder travelling overhead bridge and wheeled end-truck bogies.
    let t = (q.progress as f64 / (q.full_work() as f64 * TRAVEL)).min(1.0);
    let (a, b) = (q.from.as_vec3(), q.head.as_vec3());
    let h = a + (b - a) * t + Vec3::new(0.5, 0.0, 0.5);
    let bridge_y = beam + 0.34;
    for off in [-0.26, 0.26] {
        let (c, size) = if along_z {
            (Vec3::new(mx, bridge_y, h.z + off), [lx + 0.2, 0.24, 0.16])
        } else {
            (Vec3::new(h.x + off, bridge_y, mz), [0.16, 0.24, lz + 0.2])
        };
        push_box(out, at(c), 0.0, size, 0.0, truss, true);
    }
    for s in [0.0, 1.0] {
        let (bc, bsize, wheel_axis) = if along_z {
            (Vec3::new(x0 + (x1 - x0) * s, beam + 0.30, h.z), [0.34, 0.24, 0.86], Axis::X)
        } else {
            (Vec3::new(h.x, beam + 0.30, z0 + (z1 - z0) * s), [0.86, 0.24, 0.34], Axis::Z)
        };
        push_box(out, at(bc), 0.0, bsize, 0.0, housing, false);
        for w in [-0.26, 0.26] {
            let wc = if along_z { bc + Vec3::new(0.0, -0.10, w) } else { bc + Vec3::new(w, -0.10, 0.0) };
            push_round(out, at(wc), 0.0, wheel_axis, [0.22, 0.18, 0.22], 1.0, [tex::MAT_GUNMETAL; 3], false);
        }
    }

    // Rotary hydraulic drill trolley, drive motor, feed rams, spinning drill string & rock-crushing bit.
    push_box(out, at(Vec3::new(h.x, bridge_y + 0.12, h.z)), 0.0, [0.76, 0.30, 0.76], 0.0, housing, false);
    push_round(
        out,
        at(Vec3::new(h.x, bridge_y + 0.46, h.z)),
        0.0,
        Axis::Up,
        [0.46, 0.40, 0.46],
        1.0,
        [tex::QUARRY_TOP, tex::MOTOR, tex::FRAME],
        false,
    );
    push_round(out, at(Vec3::new(h.x, bridge_y + 0.69, h.z)), 0.0, Axis::Up, [0.36, 0.08, 0.36], 0.85, brass, false);
    for side in [-0.28, 0.28] {
        let (rx, rz) = if along_z { (h.x + side, h.z) } else { (h.x, h.z + side) };
        push_round(
            out,
            at(Vec3::new(rx, bridge_y + 0.34, rz)),
            0.0,
            Axis::Up,
            [0.11, 0.56, 0.11],
            1.0,
            [tex::MAT_METAL, tex::MAT_BRASS, tex::MAT_METAL],
            false,
        );
    }
    push_round(out, at(Vec3::new(h.x, bridge_y - 0.12, h.z)), 0.0, Axis::Up, [0.30, 0.20, 0.30], 0.85, brass, false);

    let working = q.status == QuarryStatus::Digging && q.progress > 0;
    let dip = if working { 0.06 * anim_sin(time * 14.0) } else { 0.0 };
    let head_top = h.y + 1.32 + dip;
    let chuck = bridge_y - 0.20;
    let len = (chuck - head_top).max(0.1);
    let spin = if working { anim_angle(time * 9.0) } else { 0.0 };
    // Cylindrical threaded/fluted drill stem reaching down into the pit.
    push_round(
        out,
        at(Vec3::new(h.x, head_top + len / 2.0, h.z)),
        spin,
        Axis::Up,
        [0.15, len as f32, 0.15],
        1.0,
        [tex::STEEL, tex::SCREW, tex::STEEL],
        true,
    );
    // Heavy drill stabilizer collar, rotary cutting crown, and tapered pilot rock-breaker cone.
    let bit = [tex::DRILL; 3];
    push_round(
        out,
        at(Vec3::new(h.x, h.y + 1.24 + dip, h.z)),
        spin,
        Axis::Up,
        [0.32, 0.20, 0.32],
        1.0,
        [tex::MAT_BRASS, tex::QUARRY_SIDE, tex::MAT_BRASS],
        false,
    );
    push_round(out, at(Vec3::new(h.x, h.y + 1.04 + dip, h.z)), spin, Axis::Up, [0.50, 0.22, 0.50], 0.92, bit, true);
    push_cone(out, at(Vec3::new(h.x, h.y + 0.82 + dip, h.z)), spin, 0.0, 0.24, 0.44, 0.06, bit);
}

/// The status lamp: green digging, yellow output full, red no power, blue flooded.
fn lamp(status: QuarryStatus) -> u16 {
    match status {
        QuarryStatus::Digging => tex::LAMP_GREEN,
        QuarryStatus::OutputFull => tex::LAMP_YELLOW,
        QuarryStatus::NoPower => tex::LAMP_RED,
        QuarryStatus::Flooded => tex::LAMP_BLUE,
        QuarryStatus::Paused | QuarryStatus::Done => tex::FRAME,
    }
}

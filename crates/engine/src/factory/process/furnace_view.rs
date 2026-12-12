//! Accurate dynamic animations for the Smelter (`Look::Smelter`), Electric Arc Furnace (`Look::ArcFurnace`), Blast
//! Furnace (`Look::BlastFurnace`), and Research Center (`Look::ResearchCenter`), presentation only.
//!
//! - Smelter: roaring flickering hearth fire with dancing flames behind the grate, spinning forced-draft brass blower,
//!   glowing molten metal pouring from the tap spout into a front cast-iron ingot mold, freshly cast cooling ingot,
//!   rising embers, and glowing induction coils on electric tiers (Mk3–Mk5).
//! - Arc Furnace: three independently regulating graphite electrodes with copper bus arms and clamps, glowing tip
//!   collars, high-voltage crackling cyan-violet plasma arcs & sparks inside the roof delta, and pulsing molten glow
//!   at the slag door and tap spout.
//! - Blast Furnace: reciprocating ore/coke skip car climbing and tipping on the inclined skip bridge, cycling top
//!   charging bell with throat flash, four glowing hot-blast tuyere peep-ports, and a flowing molten pig-iron stream
//!   with rising sparks at the cast-house tap runner.

use crate::block::tex;
use crate::item;
use crate::math::{anim_angle, anim_cos, anim_sin, Vec3};

use super::super::render::{mark_beacon_tinted, push_box, push_round, push_shape, Axis, Form};
use super::model::{batch_seconds, batch_share, local_sc, DIR_SC};
use super::{Energy, Processor, Status};

/// Three-phase electrode positions (x, z) relative to the arc furnace's centre, and independent hunting rates.
const ELECTRODES: [([f64; 2], f64, f64); 3] =
    [([-0.19, 0.11], 2.1, 0.0), ([0.19, 0.11], 2.7, 2.094), ([0.0, -0.22], 1.7, 4.189)];

/// Packs 0..1 RGB floats into `0xRRGGBB` for `mark_beacon_tinted`.
fn rgb(r: f32, g: f32, b: f32) -> u32 {
    let ch = |v: f32| (v.clamp(0.0, 1.0) * 255.0) as u32;
    (ch(r) << 16) | (ch(g) << 8) | ch(b)
}

/// Draws the Electric Arc Furnace's moving 3-phase electrodes, crackling plasma arcs, and pulsing molten steel glow.
pub(super) fn draw_arc(p: &Processor, out: &mut Vec<f32>, centre: Vec3, yaw: f32, time: f64) {
    let working = p.status == Status::Working;
    let (sy, cy) = DIR_SC[p.dir as usize & 3];
    let loc = |x: f64, y: f64, z: f64| local_sc(centre, sy, cy, [x, y, z]);
    let copper = [tex::COPPER_INGOT; 3];
    let clamp = [tex::MAT_METAL; 3];
    let graphite = [tex::MAT_GUNMETAL; 3];

    // Three independently regulating electrodes, bus arms, and clamps.
    for (idx, &([ex, ez], rate, phase)) in ELECTRODES.iter().enumerate() {
        let dip = if working {
            0.06 + 0.055 * anim_sin(time * rate + phase) + 0.018 * anim_cos(time * (rate * 2.9) + phase * 1.7)
        } else {
            0.0
        };
        let arm_y = 1.17 - dip;
        let mast_z = -0.72;
        let arm_len = (ez - mast_z) as f32;
        push_box(out, loc(ex, arm_y, (ez + mast_z) * 0.5), yaw, [0.09, 0.08, arm_len], 0.0, copper, false);
        push_box(out, loc(ex, arm_y, ez), yaw, [0.18, 0.14, 0.18], 0.0, clamp, false);
        push_round(out, loc(ex, 0.87 - dip, ez), yaw, Axis::Up, [0.14, 0.90, 0.14], 1.0, graphite, false);

        if working {
            // Red-orange glowing graphite collar right where the electrode enters the refractory delta.
            let pulse = 0.78 + 0.22 * anim_sin(time * 9.0 + idx as f64 * 2.1) as f32;
            push_round(out, loc(ex, 0.62, ez), yaw, Axis::Up, [0.18, 0.07, 0.18], 1.0, [tex::LAMP_YELLOW; 3], false);
            mark_beacon_tinted(out, rgb(1.0, 0.45 * pulse, 0.12));
        }
    }

    if !working {
        push_round(out, loc(0.0, 0.60, 0.0), yaw, Axis::Up, [0.62, 0.04, 0.62], 1.0, [tex::SOOT; 3], false);
        push_box(out, loc(0.0, -0.10, 0.72), yaw, [0.34, 0.22, 0.10], 0.0, [tex::SOOT; 3], false);
        push_box(out, loc(0.0, -0.30, 0.86), yaw, [0.16, 0.06, 0.20], 0.0, [tex::SOOT; 3], false);
        return;
    }

    // Pulsing molten bath core under the delta roof.
    let flicker = 0.72 + 0.28 * (anim_sin(time * 23.0) * anim_cos(time * 37.0)) as f32;
    push_round(out, loc(0.0, 0.60, 0.0), yaw, Axis::Up, [0.62, 0.045, 0.62], 1.0, [tex::LAMP_YELLOW; 3], false);
    mark_beacon_tinted(out, rgb(1.0, (0.72 + 0.22 * flicker).min(1.0), 0.32 + 0.30 * flicker));

    // Crackling 3-phase high-voltage plasma arcs jumping between adjacent electrodes across the delta.
    for k in 0..3usize {
        let a = ELECTRODES[k].0;
        let b = ELECTRODES[(k + 1) % 3].0;
        let burst = (anim_sin(time * 19.0 + k as f64 * 1.9) + anim_cos(time * 43.0 + k as f64 * 3.1)) * 0.5;
        if burst > -0.15 {
            let jitter = 0.035 * anim_sin(time * 51.0 + k as f64 * 4.3);
            let mx = (a[0] + b[0]) * 0.5 + jitter;
            let mz = (a[1] + b[1]) * 0.5 - jitter * 0.7;
            let ang = ((b[0] - a[0]).atan2(b[1] - a[1])) as f32;
            let len = ((b[0] - a[0]).hypot(b[1] - a[1])) as f32 * 0.85;
            let thick = 0.035 + 0.03 * burst.max(0.0) as f32;
            push_box(
                out,
                loc(mx, 0.64 + 0.02 * burst.abs(), mz),
                yaw + ang,
                [thick, thick, len],
                0.0,
                [tex::BEAM; 3],
                false,
            );
            let tint = if k % 2 == 0 { rgb(0.76, 0.92, 1.0) } else { rgb(0.84, 0.74, 1.0) };
            mark_beacon_tinted(out, tint);
        }
        // Rising incandescent arc sparks popping from the delta throat.
        let sp = (time * (2.6 + 0.4 * k as f64) + k as f64 * 0.37).fract();
        let sx = a[0] * (1.0 - 0.3 * sp) + 0.14 * sp * (k as f64 - 1.0);
        let sz = a[1] * (1.0 - 0.3 * sp) + 0.10 * sp * ((k as f64 * 2.3).sin());
        let sy = 0.64 + 0.46 * sp - 0.18 * sp * sp;
        let sz_box = (0.048 * (1.0 - 0.65 * sp)) as f32;
        push_box(out, loc(sx, sy, sz), yaw, [sz_box; 3], 0.0, [tex::LAMP_YELLOW; 3], false);
        mark_beacon_tinted(out, rgb(1.0, 0.88 - 0.45 * sp as f32, 0.45 - 0.35 * sp as f32));
    }

    // Pulsing molten steel slag door & tapping runner at the front.
    let heat = 0.82 + 0.18 * anim_sin(time * 5.2) as f32;
    push_box(out, loc(0.0, -0.10, 0.72), yaw, [0.34, 0.22, 0.10], 0.0, [tex::LAMP_YELLOW; 3], false);
    mark_beacon_tinted(out, rgb(1.0, 0.58 * heat, 0.14));
    push_box(out, loc(0.0, -0.30, 0.86), yaw, [0.16, 0.06, 0.20], 0.0, [tex::LAMP_YELLOW; 3], false);
    mark_beacon_tinted(out, rgb(1.0, 0.44 * heat, 0.08));
}

/// Draws the Blast Furnace's reciprocating skip car, cycling charging bell, glowing tuyeres, and flowing molten tap.
pub(super) fn draw_blast(p: &Processor, out: &mut Vec<f32>, centre: Vec3, yaw: f32, time: f64) {
    let working = p.status == Status::Working;
    let (sy, cy) = DIR_SC[p.dir as usize & 3];
    let loc = |x: f64, y: f64, z: f64| local_sc(centre, sy, cy, [x, y, z]);

    // 7-second charging cycle: 0..0.46 climb, 0.46..0.58 tip & bell drop, 0.58..0.92 descend, 0.92..1.0 reload.
    let cycle = if working { (time / 7.0).fract() } else { 0.0 };
    let (climb, loaded, bell_open) = if !working {
        (0.0, false, 0.0)
    } else if cycle < 0.46 {
        let u = cycle / 0.46;
        (u * u * (3.0 - 2.0 * u), true, 0.0)
    } else if cycle < 0.58 {
        let u = (cycle - 0.46) / 0.12;
        (1.0, u < 0.45, (u * std::f64::consts::PI).sin())
    } else if cycle < 0.92 {
        let u = (cycle - 0.58) / 0.34;
        (1.0 - u * u * (3.0 - 2.0 * u), false, 0.0)
    } else {
        (0.0, true, 0.0)
    };

    // Skip car riding along the inclined skip bridge (`leaned([-0.55, 0.15, 0.565], ..., pitch = -0.32)`).
    let pitch: f32 = -0.32;
    let s = -0.78 + 1.56 * climb;
    let (sp, cp) = (f64::from(pitch).sin(), f64::from(pitch).cos());
    // In `box-glsl`, pitch tilts local +y toward (0, cos, sin) and local +z toward (0, -sin, cos).
    let car_y = 0.15 + cp * s + (-sp) * 0.10;
    let car_z = 0.565 + sp * s + cp * 0.10;
    push_shape(
        out,
        Form::Lean(pitch),
        loc(-0.55, car_y, car_z),
        yaw,
        [0.24, 0.24, 0.18],
        [tex::STEEL, tex::FRAME, tex::FRAME],
        false,
    );
    if loaded {
        let ore_y = 0.15 + cp * (s + 0.04) + (-sp) * 0.17;
        let ore_z = 0.565 + sp * (s + 0.04) + cp * 0.17;
        push_shape(
            out,
            Form::Lean(pitch),
            loc(-0.55, ore_y, ore_z),
            yaw,
            [0.18, 0.16, 0.10],
            [tex::IRON_ORE; 3],
            false,
        );
    }

    // Cycling top double-bell charging cone & brief throat flash as the bell lowers.
    let bell_y = 1.24 - 0.11 * bell_open;
    push_round(
        out,
        loc(0.0, bell_y, 0.0),
        yaw,
        Axis::Up,
        [0.38, 0.14, 0.38],
        0.35,
        [tex::MAT_GUNMETAL, tex::STEEL, tex::FRAME],
        false,
    );
    if bell_open > 0.15 {
        push_round(out, loc(0.0, 1.15, 0.0), yaw, Axis::Up, [0.42, 0.04, 0.42], 1.0, [tex::LAMP_YELLOW; 3], false);
        mark_beacon_tinted(out, rgb(1.0, 0.52 * bell_open as f32, 0.10));
    }

    // Four hot-blast tuyere peep-ports entering the hearth from the bustle main.
    for (k, &(tx, tz)) in [(-0.55, -0.55), (0.55, -0.55), (-0.55, 0.55), (0.55, 0.55)].iter().enumerate() {
        let layer = if working { tex::LAMP_YELLOW } else { tex::SOOT };
        push_box(out, loc(tx, -0.58, tz), yaw, [0.10, 0.09, 0.10], 0.0, [layer; 3], false);
        if working {
            let p = 0.85 + 0.15 * anim_sin(time * 6.5 + k as f64 * 1.5) as f32;
            mark_beacon_tinted(out, rgb(1.0, 0.58 * p, 0.14));
        }
    }

    // Cast-house tap hole and sloping molten pig-iron runner.
    if !working {
        push_box(out, loc(0.0, -0.62, 0.75), yaw, [0.30, 0.16, 0.08], 0.0, [tex::SOOT; 3], false);
        push_box(out, loc(0.0, -0.77, 0.88), yaw, [0.14, 0.06, 0.24], 0.0, [tex::SOOT; 3], false);
        return;
    }
    let heat = 0.84 + 0.16 * anim_sin(time * 4.8) as f32;
    push_box(out, loc(0.0, -0.62, 0.75), yaw, [0.30, 0.16, 0.08], 0.0, [tex::LAMP_YELLOW; 3], false);
    mark_beacon_tinted(out, rgb(1.0, 0.74 * heat, 0.24));
    push_box(out, loc(0.0, -0.77, 0.88), yaw, [0.14, 0.06, 0.26], 0.0, [tex::LAMP_YELLOW; 3], false);
    mark_beacon_tinted(out, rgb(1.0, 0.44 * heat, 0.08));

    // Flowing molten-iron stream pulses sliding out of the tap hole down the cast-house runner + rising sparks.
    for k in 0..3usize {
        let u = (time * 1.9 + k as f64 / 3.0).fract();
        let pz = 0.76 + 0.24 * u;
        let py = -0.64 - 0.13 * (u * 1.4).min(1.0);
        push_box(out, loc(0.0, py, pz), yaw, [0.09, 0.055, 0.08], 0.0, [tex::LAMP_YELLOW; 3], false);
        mark_beacon_tinted(out, rgb(1.0, (0.86 - 0.35 * u as f32).max(0.3), 0.26 - 0.18 * u as f32));

        let sp = (time * (2.3 + 0.3 * k as f64) + k as f64 * 0.41).fract();
        let sx = (k as f64 - 1.0) * 0.09 * (0.4 + sp);
        let sy = -0.58 + 0.34 * sp - 0.10 * sp * sp;
        let sz = 0.79 + 0.12 * sp;
        let sbox = (0.04 * (1.0 - 0.6 * sp)) as f32;
        push_box(out, loc(sx, sy, sz), yaw, [sbox; 3], 0.0, [tex::LAMP_YELLOW; 3], false);
        mark_beacon_tinted(out, rgb(1.0, 0.72 - 0.4 * sp as f32, 0.16));
    }
}

/// Draws the Research Center's animated holographic core prism and counter-rotating gyroscopic analyzer rings inside
/// the circular glass observatory rotunda.
pub(super) fn draw_center(p: &Processor, out: &mut Vec<f32>, centre: Vec3, yaw: f32, time: f64) {
    let working = p.status == Status::Working;
    let (sy, cy) = DIR_SC[p.dir as usize & 3];
    let loc = |x: f64, y: f64, z: f64| local_sc(centre, sy, cy, [x, y, z]);
    let bob = if working { 0.05 * anim_sin(time * 2.4) } else { 0.0 };
    let spin_a = if working { (time * 1.4) as f32 } else { 0.0 };
    let spin_b = if working { (-time * 2.1) as f32 } else { 0.0 };

    // Pedestal optical emitter base + hovering holographic prism core.
    push_round(out, loc(0.0, 0.08, 0.0), yaw, Axis::Up, [0.54, 0.08, 0.54], 0.85, [tex::MAT_BRASS; 3], false);
    let core_tex = if working { [tex::LAMP_BLUE; 3] } else { [tex::CENTER_TOP; 3] };
    push_box(out, loc(0.0, 0.34 + bob, 0.0), yaw + spin_a, [0.30, 0.30, 0.30], 0.0, core_tex, false);
    if working {
        let pulse = 0.82 + 0.18 * anim_sin(time * 4.5) as f32;
        mark_beacon_tinted(out, rgb(0.28 * pulse, 0.92 * pulse, 1.0));
    }

    // Two counter-rotating tilted brass & cyan analyzer arms orbiting the core inside the glass drum.
    push_shape(
        out,
        Form::Lean(0.52),
        loc(0.0, 0.34, 0.0),
        yaw + spin_a,
        [0.76, 0.06, 0.10],
        [tex::MAT_BRASS; 3],
        false,
    );
    push_shape(out, Form::Lean(-0.52), loc(0.0, 0.34, 0.0), yaw + spin_b, [0.10, 0.06, 0.64], [tex::STEEL; 3], false);
    if working {
        // Pulsing cyan telemetry beacon at the rooftop spire tip.
        let blink = 0.55 + 0.45 * anim_sin(time * 3.8) as f32;
        push_round(out, loc(-0.74, 1.01, -0.74), yaw, Axis::Up, [0.10, 0.08, 0.10], 1.0, [tex::LAMP_BLUE; 3], false);
        mark_beacon_tinted(out, rgb(0.32 * blink, 0.94 * blink, 1.0));
    }
}

/// Minimum visual smelting/pouring cycle so high-tier smelters still read clearly.
const SMELT_MIN_CYCLE: f64 = 2.4;

/// Draws the Smelter's live hearth fire, dancing flames, spinning air-blower wheel, molten metal pour into the front
/// ingot mold, freshly cast ingot, rising sparks, and (on electric Mk3–Mk5 tiers) copper induction coils.
pub(super) fn draw_smelter(p: &Processor, out: &mut Vec<f32>, centre: Vec3, yaw: f32, time: f64) {
    let working = p.status == Status::Working;
    let output_full = p.status == Status::OutputFull;
    let electric = p.energy() == Energy::Electric;
    let (sy, cy) = DIR_SC[p.dir as usize & 3];
    let loc = |x: f64, y: f64, z: f64| local_sc(centre, sy, cy, [x, y, z]);

    // Spinning brass forced-draft air blower wheel on the right flank (rotates about X via pitch).
    let spin = if working { anim_angle(time * 12.0) } else { 0.0 };
    push_round(out, loc(0.455, -0.06, -0.10), yaw, Axis::X, [0.03, 0.17, 0.17], 1.0, [tex::MAT_BRASS; 3], false);
    for k in 0..2 {
        let a = spin + k as f32 * std::f32::consts::FRAC_PI_2;
        push_shape(
            out,
            Form::Lean(a),
            loc(0.476 + f64::from(k) * 0.006, -0.06, -0.10),
            yaw,
            [0.012, 0.15, 0.032],
            [tex::STEEL; 3],
            false,
        );
    }

    // Electric tiers (Mk3–Mk5): glowing copper induction bus coils on the left flank and rear wall.
    if electric {
        let pulse = if working { 0.78 + 0.22 * anim_sin(time * 8.5) as f32 } else { 0.0 };
        for ky in [-0.15, 0.05] {
            // Left-flank induction coil bar + glowing filament (centered between left buckstays).
            push_box(out, loc(-0.415, ky, -0.10), yaw, [0.05, 0.055, 0.38], 0.0, [tex::COPPER_INGOT; 3], false);
            // Rear-wall induction coil bar + glowing filament (centered between rear buckstays).
            push_box(out, loc(0.0, ky, -0.465), yaw, [0.42, 0.055, 0.05], 0.0, [tex::COPPER_INGOT; 3], false);
            if working {
                push_box(out, loc(-0.440, ky, -0.10), yaw, [0.016, 0.024, 0.32], 0.0, [tex::LAMP_YELLOW; 3], false);
                mark_beacon_tinted(out, rgb(1.0, 0.56 * pulse, 0.18 + 0.25 * pulse));
                push_box(out, loc(0.0, ky, -0.490), yaw, [0.34, 0.024, 0.016], 0.0, [tex::LAMP_YELLOW; 3], false);
                mark_beacon_tinted(out, rgb(1.0, 0.56 * pulse, 0.18 + 0.25 * pulse));
            }
        }
    }

    // Product texture for the freshly cast ingot in the front mold (falls back to iron ingot).
    let product_tex = p
        .batch_recipe()
        .or_else(|| p.out.slots.iter().find(|s| !s.is_empty()).map(|_| ()).and(None))
        .and_then(|r| item::def(r.main().0))
        .or_else(|| p.out.slots.iter().find(|s| !s.is_empty()).and_then(|s| item::def(s.item)))
        .map_or([tex::IRON_INGOT; 3], |d| d.tex);

    if !working {
        // Cold dark firebox when idle; smoldering ember + waiting finished ingot when output is full.
        let hearth = if output_full { [tex::LAMP_YELLOW; 3] } else { [tex::SOOT; 3] };
        push_box(out, loc(0.0, -0.07, 0.28), yaw, [0.34, 0.30, 0.04], 0.0, hearth, false);
        if output_full {
            mark_beacon_tinted(out, rgb(0.85, 0.28, 0.05));
            push_box(out, loc(0.0, -0.232, 0.41), yaw, [0.18, 0.046, 0.052], 0.0, product_tex, false);
        }
        return;
    }

    // Active roaring firebox: pulsing incandescent core + three animated flame tongues behind the grate bars.
    let flicker = 0.80 + 0.20 * (anim_sin(time * 19.0) * anim_cos(time * 31.0)) as f32;
    push_box(out, loc(0.0, -0.07, 0.28), yaw, [0.34, 0.30, 0.04], 0.0, [tex::LAMP_YELLOW; 3], false);
    mark_beacon_tinted(out, rgb(1.0, 0.58 * flicker, 0.14 * flicker));
    for k in 0..3 {
        let phase = time * (13.0 + f64::from(k) * 3.7) + f64::from(k) * 2.1;
        let h = 0.14 + 0.07 * anim_sin(phase).abs() as f32;
        let fx = (f64::from(k) - 1.0) * 0.095 + 0.015 * anim_cos(phase * 0.7);
        push_box(
            out,
            loc(fx, -0.21 + f64::from(h) * 0.5, 0.310),
            yaw,
            [0.06, h, 0.026],
            0.0,
            [tex::PLUME_FLAME; 3],
            false,
        );
    }

    // Batch-synced molten metal pour into the front cast-iron ingot mold and cooling cast ingot.
    let t = match batch_seconds(p) {
        Some(s) if s < SMELT_MIN_CYCLE => (time / SMELT_MIN_CYCLE).fract(),
        _ => batch_share(p, time).unwrap_or_else(|| (time / SMELT_MIN_CYCLE).fract()),
    };
    if (0.32..=0.80).contains(&t) {
        let pour_w = (0.044 + 0.012 * anim_sin(time * 24.0) as f32).max(0.03);
        push_round(
            out,
            loc(0.0, -0.165, 0.395),
            yaw,
            Axis::Up,
            [pour_w, 0.15, pour_w],
            0.85,
            [tex::LAMP_YELLOW; 3],
            false,
        );
        mark_beacon_tinted(out, rgb(1.0, 0.78 * flicker, 0.24));
        // Tap spout lip glowing bright orange while pouring.
        push_box(out, loc(0.0, -0.09, 0.386), yaw, [0.075, 0.04, 0.052], 0.0, [tex::LAMP_YELLOW; 3], false);
        mark_beacon_tinted(out, rgb(1.0, 0.65 * flicker, 0.16));
    }
    if t >= 0.42 {
        let fill = ((t - 0.42) / 0.30).clamp(0.0, 1.0) as f32;
        let cool = ((t - 0.72) / 0.25).clamp(0.0, 1.0) as f32;
        let h = 0.018 + 0.030 * fill;
        let y = -0.255 + f64::from(h) * 0.5;
        if cool < 0.55 {
            push_box(out, loc(0.0, y, 0.41), yaw, [0.18, h, 0.052], 0.0, [tex::LAMP_YELLOW; 3], false);
            mark_beacon_tinted(out, rgb(1.0, 0.72 - 0.45 * cool, 0.22 - 0.18 * cool));
        } else {
            push_box(out, loc(0.0, y, 0.41), yaw, [0.18, h, 0.052], 0.0, product_tex, false);
        }
    }

    // Rising incandescent sparks popping out of the furnace arch and casting trough.
    for k in 0..3 {
        let sp = (time * (2.2 + 0.35 * f64::from(k)) + f64::from(k) * 0.37).fract();
        let sx = (f64::from(k) - 1.0) * 0.11 + 0.04 * (sp * 6.0).sin();
        let sy = -0.18 + 0.38 * sp - 0.12 * sp * sp;
        let sz = 0.38 + 0.08 * sp;
        let sz_box = (0.036 * (1.0 - 0.6 * sp)) as f32;
        push_box(out, loc(sx, sy, sz), yaw, [sz_box; 3], 0.0, [tex::LAMP_YELLOW; 3], false);
        mark_beacon_tinted(out, rgb(1.0, 0.78 - 0.45 * sp as f32, 0.22));
    }
}

//! The miner's 3D model and drilling animation (presentation only): an industrial rotary borehole drill rig standing on
//! the ore block it mines. Built from real round cylinders and a tapered conical rock bit (`push_round` / `ROUND`) inside
//! an open four-post derrick cage so the spinning auger, reciprocating hydraulic feed carriage, and rising extracted ore
//! chunks read clearly from every angle.
//!
//! Seen with the drill pointing down (`v` runs from the top/back of the cell at -0.5 to the ore face at +0.5):
//! - Four corner outrigger feet and a circular borehole casing ring gripping the ore around an open dark shaft mouth.
//! - Twin hydraulic feed cylinders driving a reciprocating chuck yoke and spinning helical carbide auger + conical bit.
//! - While running, the drill plunges in a rhythmic bite stroke, its fluted steel scrolls downward into the rock, actual
//!   ore-textured chunks spiral upward out of the borehole, rock chips kick up around the collar, the overhead cooling
//!   rotor spins, and a 360° cylindrical status beacon glows on the roof.
//! - When output is full, extracted ore chunks back up visibly at the upper collar; a coal miner (`miner_burner.rs`)
//!   adds a glowing firebox window and a cylindrical smokestack chimney.

use std::f32::consts::{FRAC_PI_2, PI, TAU};

use crate::block::tex;
use crate::math::{anim_sin, Vec3};

use super::render::{push_box, INSTANCE_FLOATS, ROUND};
use super::tier_mark;

/// Emitter scale for a coal miner's chimney (`factory/smoke.rs`).
pub(super) const SMOKE_SCALE: f32 = 0.4;

/// Camera-relative chimney mouth position for a coal miner with drill face `drill` at cell centre `rel`.
pub(super) fn chimney_mouth(drill: u8, rel: Vec3) -> Vec3 {
    let axis = drill as usize / 2;
    let sign = if drill.is_multiple_of(2) { 1.0 } else { -1.0 };
    let (ua, wa) = match axis {
        0 => (1, 2),
        1 => (0, 2),
        _ => (0, 1),
    };
    let mut d = [0.0; 3];
    d[ua] = -0.26;
    d[axis] = sign * -0.95;
    d[wa] = -0.26;
    rel + Vec3::new(d[0], d[1], d[2])
}

/// What the model shows besides its place.
pub(super) struct Look {
    /// Face index (`FACES`) from the miner into the ore.
    pub drill: u8,
    /// The tier's side texture and its number (the band's colour).
    pub side: u16,
    pub tier: u8,
    /// The status beacon's texture.
    pub lamp: u16,
    /// The mined ore's `[top, side, bottom]` textures, for rising ore chunks and kicked-up drilling chips.
    pub ore_tex: [u16; 3],
    pub running: bool,
    pub output_full: bool,
    /// A coal miner (`miner_burner.rs`) gets a glowing firebox and cylindrical chimney instead of the tier's band.
    pub is_coal: bool,
}

/// Parts placed in the drill's frame: `u` and `w` across it, `v` along it towards the ore (+0.5).
struct Frame<'a> {
    out: &'a mut Vec<f32>,
    at: Vec3,
    /// 0, 1 or 2: the world axis the drill points along.
    axis: usize,
    /// +1 when the drill points to the positive side of that axis.
    sign: f64,
    /// A sideways shiver of the parts placed next.
    shake: f64,
}

impl Frame<'_> {
    /// The world axes `u` and `w` run along.
    fn across(&self) -> (usize, usize) {
        match self.axis {
            0 => (1, 2),
            1 => (0, 2),
            _ => (0, 1),
        }
    }

    /// The world position of the frame's point `c` (`u`, `v`, `w`), without the shiver.
    fn point(&self, c: [f32; 3]) -> Vec3 {
        let (ua, wa) = self.across();
        let mut d = [0.0; 3];
        d[ua] = c[0] as f64;
        d[self.axis] = self.sign * c[1] as f64;
        d[wa] = c[2] as f64;
        self.at + Vec3::new(d[0], d[1], d[2])
    }

    /// One box at `c` (`u`, `v`, `w`) of `size` (the same order). `turn` spins it about the drill axis.
    fn put(&mut self, c: [f32; 3], size: [f32; 3], turn: Option<f32>, layers: [u16; 3], world_uv: bool) {
        let (ua, wa) = self.across();
        let mut s = [0.0; 3];
        s[ua] = size[0];
        s[self.axis] = size[1];
        s[wa] = size[2];
        let at = self.point([c[0] + self.shake as f32, c[1], c[2]]);
        push_box(self.out, at, 0.0, s, 0.0, layers, world_uv);
        if let Some(angle) = turn {
            // A turn about x is the instance's pitch, about y its yaw, about z its roll.
            let i = self.out.len() - INSTANCE_FLOATS;
            self.out[i + [12, 3, 13][self.axis]] = angle;
        }
    }

    /// One round cylinder or tapered cone frustum aligned along `+v` (into the ore): width `d` at `v - len/2`,
    /// `d * taper` at `v + len/2`, with optional `scroll` sliding its side texture toward `+v`.
    #[allow(clippy::too_many_arguments)]
    fn round(&mut self, c: [f32; 3], len: f32, d: f32, taper: f32, scroll: f32, layers: [u16; 3], world_uv: bool) {
        let at = self.point([c[0] + self.shake as f32, c[1], c[2]]);
        push_box(self.out, at, 0.0, [d, len, d], scroll, layers, world_uv);
        let i = self.out.len() - INSTANCE_FLOATS;
        // Align unit cylinder's own +Y (its tapered end) with the drill direction (`axis`, `sign`).
        let (pitch, roll) = match (self.axis, self.sign > 0.0) {
            (1, true) => (0.0, 0.0),
            (1, false) => (PI, 0.0),
            (2, true) => (FRAC_PI_2, 0.0),
            (2, false) => (-FRAC_PI_2, 0.0),
            (0, true) => (0.0, -FRAC_PI_2),
            _ => (0.0, FRAC_PI_2),
        };
        self.out[i + 11] = (self.out[i + 11] as u32 | ROUND) as f32;
        self.out[i + 12] = pitch;
        self.out[i + 13] = roll;
        self.out[i + 14] = taper;
    }
}

pub(super) fn write(out: &mut Vec<f32>, rel: Vec3, look: &Look, time: f64) {
    // Rhythmic drill bite cycle: brisk plunge into the ore, brief vibrating cut at full depth, then retract to clear.
    let (spin, fan, scroll, stroke, shiver) = if look.running {
        let cyc = (time * 1.45).fract();
        let plunge = if cyc < 0.35 {
            (cyc / 0.35).powi(2)
        } else if cyc < 0.65 {
            1.0
        } else {
            1.0 - (cyc - 0.65) / 0.35
        };
        let vib =
            if (0.30..=0.70).contains(&cyc) { 0.008 * anim_sin(time * 67.0) } else { 0.002 * anim_sin(time * 41.0) };
        ((time * 11.0) as f32, (time * 24.0) as f32, (time * 2.8).fract() as f32, (plunge * 0.12) as f32, vib)
    } else {
        (0.0, 0.0, 0.0, 0.0, 0.0)
    };

    let sign = if look.drill.is_multiple_of(2) { 1.0 } else { -1.0 };
    let mut f = Frame { out, at: rel, axis: look.drill as usize / 2, sign, shake: 0.0 };
    let frame = [tex::FRAME; 3];
    let gunmetal = [tex::MAT_GUNMETAL; 3];
    let steel = [tex::STEEL; 3];
    let brass = [tex::MAT_BRASS; 3];
    let drill = [tex::DRILL; 3];

    // 1. Anchored base: four corner outrigger footings and perimeter tie beams framing an open borehole collar.
    for (u, w) in [(-0.38, -0.38), (0.38, -0.38), (-0.38, 0.38), (0.38, 0.38)] {
        f.put([u, 0.46, w], [0.22, 0.08, 0.22], None, frame, false);
        f.put([u, 0.14, w], [0.10, 0.56, 0.10], None, frame, false);
    }
    for s in [-0.39, 0.39] {
        f.put([0.0, 0.465, s], [0.54, 0.06, 0.12], None, gunmetal, false);
        f.put([s, 0.465, 0.0], [0.12, 0.06, 0.54], None, gunmetal, false);
    }
    // Circular borehole casing ring with a dark drilled shaft throat recessed inside so the bit visibly enters rock.
    f.round([0.0, 0.465, 0.0], 0.07, 0.48, 1.0, 0.0, gunmetal, false);
    f.round([0.0, 0.461, 0.0], 0.07, 0.35, 1.0, 0.0, [tex::SOOT; 3], false);

    // 2. Twin hydraulic feed cylinders on opposite flanks driving the reciprocating drill carriage.
    for u in [-0.34, 0.34] {
        f.round([u, 0.02, 0.0], 0.30, 0.11, 1.0, 0.0, gunmetal, false);
        f.round([u, -0.12, 0.0], 0.04, 0.13, 1.0, 0.0, brass, false);
        f.round([u, 0.12 + stroke * 0.5, 0.0], 0.22 + stroke, 0.055, 1.0, 0.0, steel, false);
    }

    // 3. Reciprocating crosshead yoke, heavy brass rotary chuck and spinning drive lugs.
    f.shake = shiver * 0.6;
    f.put([0.0, 0.06 + stroke, 0.0], [0.72, 0.07, 0.14], None, gunmetal, false);
    f.round([0.0, 0.07 + stroke, 0.0], 0.11, 0.24, 1.0, 0.0, brass, false);
    f.put([0.0, 0.10 + stroke, 0.0], [0.28, 0.035, 0.05], Some(spin), steel, false);

    // 4. Cylindrical helical drill shaft, tapered conical rock-cutting head, carbide teeth and auger flights.
    f.round([0.0, 0.18 + stroke * 0.7, 0.0], 0.56, 0.13, 1.0, scroll, drill, true);
    let bit_v = 0.34 + stroke * 0.85;
    f.round([0.0, bit_v, 0.0], 0.22, 0.34, 0.22, scroll, drill, true);
    for k in 0..3 {
        let a = spin + k as f32 * (TAU / 3.0);
        f.put([a.cos() * 0.11, bit_v - 0.02, a.sin() * 0.11], [0.09, 0.11, 0.035], Some(a), brass, false);
    }
    for k in 0..5 {
        let width = 0.24 + 0.025 * k as f32;
        f.put(
            [0.0, 0.09 + 0.046 * k as f32 + stroke * 0.8, 0.0],
            [width, 0.032, 0.045],
            Some(spin + 0.85 * k as f32),
            drill,
            true,
        );
    }

    // 5. Visible extracted ore: tumbling ore chunks spiralling up the auger and rock chips kicked up at the borehole.
    f.shake = 0.0;
    if look.running {
        for k in 0..3 {
            let p = ((time * 1.35 + f64::from(k) / 3.0).fract()) as f32;
            let ang = 0.35 + spin * 0.6 + k as f32 * (TAU / 3.0) + p * 5.0;
            let rad = 0.17 + 0.04 * (1.0 - p);
            let v = 0.41 - p * 0.43;
            let sz = 0.085 + 0.025 * (p * PI).sin();
            f.put(
                [ang.cos() * rad, v, ang.sin() * rad],
                [sz, sz * 0.85, sz * 0.9],
                Some(ang * 1.5),
                look.ore_tex,
                false,
            );
        }
        let burst = (time * 2.6).floor() as f32;
        for k in 0..4 {
            let p = ((time * 2.6 + f64::from(k) * 0.25).fract()) as f32;
            let ang = 0.78 + k as f32 * FRAC_PI_2 + burst * 1.1;
            let rad = 0.19 + p * 0.20;
            let hop = 0.08 * (p * PI).sin();
            let sz = 0.052 * (1.0 - p * 0.55);
            f.put(
                [ang.cos() * rad, 0.435 - hop, ang.sin() * rad],
                [sz, sz, sz],
                Some(ang + p * 4.0),
                look.ore_tex,
                false,
            );
        }
    } else if look.output_full {
        // Backed-up ore chunks sitting visibly at the upper collar explain why the miner paused.
        for (k, &(u, w, s)) in [(-0.14, 0.14, 0.10), (0.15, 0.11, 0.09), (0.04, -0.16, 0.095)].iter().enumerate() {
            f.put([u, -0.05, w], [s, s * 0.85, s], Some(0.6 * k as f32), look.ore_tex, false);
        }
    }

    // 6. Upper motor housing, tier collar, cooling rotor, 360° status beacon and (for coal) firebox + round chimney.
    f.shake = shiver;
    let collar = if look.is_coal {
        [tex::FRAME, tex::SOOT, tex::FRAME]
    } else {
        [tex::FRAME, tex::stripe(look.tier), tex::FRAME]
    };
    f.put([0.0, -0.165, 0.0], [0.84, 0.05, 0.84], None, collar, false);
    f.put([0.0, -0.325, 0.0], [0.76, 0.27, 0.76], None, [tex::MINER_TOP, look.side, tex::FRAME], false);

    if !look.is_coal {
        // Near-camera Mk studs on the motor housing faces turned towards the viewer.
        if tier_mark::near(rel) {
            let (paint, s, d, half) = ([tex::paint(look.tier); 3], tier_mark::STUD, tier_mark::DEPTH, 0.38 + 0.015);
            for side in [-half, half] {
                let (u_face, w_face) = (f.point([side, -0.325, 0.0]), f.point([0.0, -0.325, side]));
                let toward = |face: Vec3| {
                    let n = face - f.point([0.0, -0.325, 0.0]);
                    n.x * face.x + n.y * face.y + n.z * face.z < 0.0
                };
                let (u_seen, w_seen) = (toward(u_face), toward(w_face));
                for o in tier_mark::offsets(look.tier) {
                    if u_seen {
                        f.put([side, -0.325, o], [d, s, s], None, paint, false);
                    }
                    if w_seen {
                        f.put([o, -0.325, side], [s, s, d], None, paint, false);
                    }
                }
            }
        }
    } else {
        // Coal miner firebox windows (glowing flame while burning, dark soot when idle) and cylindrical smokestack.
        let fire = if look.running { [tex::PLUME_FLAME; 3] } else { [tex::SOOT; 3] };
        for s in [-0.392, 0.392] {
            f.put([0.0, -0.31, s], [0.28, 0.11, 0.024], None, fire, false);
        }
        f.round([-0.26, -0.68, -0.26], 0.44, 0.16, 1.0, 0.0, [tex::SOOT; 3], false);
        f.round([-0.26, -0.92, -0.26], 0.05, 0.22, 0.85, 0.0, gunmetal, false);
    }

    // Overhead circular cooling rotor shroud, spinning 4-blade fan and brass center hub.
    f.round([0.0, -0.472, 0.0], 0.024, 0.46, 1.0, 0.0, gunmetal, false);
    f.put([0.0, -0.494, 0.0], [0.38, 0.016, 0.055], Some(fan), steel, false);
    f.put([0.0, -0.503, 0.0], [0.38, 0.016, 0.055], Some(fan + FRAC_PI_2), steel, false);
    f.round([0.0, -0.492, 0.0], 0.056, 0.11, 0.8, 0.0, brass, false);

    // High-visibility cylindrical status beacon readable from all four sides.
    f.round([0.29, -0.475, 0.29], 0.03, 0.13, 1.0, 0.0, frame, false);
    f.round([0.29, -0.515, 0.29], 0.05, 0.10, 0.85, 0.0, [look.lamp; 3], false);
}

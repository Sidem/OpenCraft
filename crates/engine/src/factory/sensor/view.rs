//! The sensor block's model: a steel cabinet that shows at a glance what it does and what it says. Its top is the sign of
//! its mode (`textures/logic.rs`), the lamp at its front nose its output, a lever stands on one that is a switch, and a
//! mast carries the colour of the radio channel it sends on. Signal wires come in at the back nose and leave at the
//! front one (`signal_in`, `signal_out`), so a circuit reads in the direction it runs.

use std::f32::consts::FRAC_PI_2;

use crate::block::tex;
use crate::math::Vec3;

use super::super::render::{push_box, push_shape, Form};
use super::super::DIRS;
use super::{channel_layer, LogicOp, Sensor};

/// How far the noses stand out from the middle, and the height wires hang on them, in blocks from the cell's centre.
const NOSE: f64 = 0.46;
const NOSE_Y: f64 = -0.16;
/// How far a switch's lever leans either way.
const LEVER_LEAN: f32 = 0.55;

impl Sensor {
    /// Where its output wires start and its input wires end, from the cell's centre.
    pub(in crate::factory) fn signal_out(&self) -> Vec3 {
        DIRS[self.dir as usize].as_vec3() * NOSE + Vec3::new(0.0, NOSE_Y, 0.0)
    }

    pub(in crate::factory) fn signal_in(&self) -> Vec3 {
        DIRS[self.dir as usize].as_vec3() * -NOSE + Vec3::new(0.0, NOSE_Y, 0.0)
    }

    /// Its boxes, its front towards `DIRS[dir]` (local -z).
    pub(super) fn draw(&self, out: &mut Vec<f32>, rel: Vec3) {
        let yaw = self.dir as f32 * FRAC_PI_2;
        let (s, c) = yaw.sin_cos();
        let at = |x: f32, y: f32, z: f32| rel + Vec3::new((c * x - s * z) as f64, y as f64, (s * x + c * z) as f64);
        let mut part = |p: Vec3, size: [f32; 3], t: [u16; 3], lit: bool| push_box(out, p, yaw, size, 0.0, t, lit);
        let lamp = if self.on { tex::LAMP_YELLOW } else { tex::MAT_RUBBER };
        part(at(0.0, -0.44, 0.0), [0.80, 0.12, 0.80], [tex::MAT_GUNMETAL; 3], false);
        part(at(0.0, -0.22, 0.02), [0.70, 0.34, 0.64], [tex::STEEL, tex::STEEL, tex::FRAME], false);
        part(
            at(0.0, -0.03, 0.06),
            [0.56, 0.04, 0.50],
            [tex::LOGIC_FIRST + self.op as u16, tex::LOGIC_FIRST + self.op as u16, tex::FRAME],
            false,
        );
        // The output nose with its lamp in front, the input nose at the back.
        part(at(0.0, -0.22, -0.38), [0.26, 0.22, 0.18], [tex::MAT_BRASS; 3], false);
        part(at(0.0, -0.08, -0.36), [0.18, 0.10, 0.14], [lamp; 3], false);
        part(at(0.0, -0.22, 0.40), [0.22, 0.18, 0.14], [tex::MAT_GUNMETAL; 3], false);
        if self.op == LogicOp::Or {
            part(
                at(0.0, 0.06, 0.31),
                [0.47, 0.15, 0.1],
                [if self.on { tex::LAMP_GREEN } else { tex::MAT_RUBBER }; 3],
                self.on,
            );
        }
        if self.op == LogicOp::Switch {
            let lean = if self.on { -LEVER_LEAN } else { LEVER_LEAN };
            let tilt = Vec3::new(0.0, 0.0, f64::from(lean.sin()) * 0.15);
            let turned = Vec3::new(-f64::from(s) * tilt.z, 0.0, f64::from(c) * tilt.z);
            let foot = at(0.0, 0.10, 0.06) + turned;
            push_shape(out, Form::Lean(lean), foot, yaw, [0.07, 0.30, 0.07], [tex::STEEL; 3], false);
            let knob = at(0.0, 0.25, 0.06) + turned * 1.9;
            push_shape(out, Form::Lean(lean), knob, yaw, [0.12, 0.12, 0.12], [tex::MAT_EMBER; 3], false);
        }
        if self.out_ch > 0 {
            push_box(out, at(0.28, 0.06, 0.26), yaw, [0.05, 0.28, 0.05], 0.0, [tex::MAT_BRASS; 3], false);
            let colour = [channel_layer(self.out_ch); 3];
            push_box(out, at(0.28, 0.24, 0.26), yaw, [0.13, 0.12, 0.13], 0.0, colour, self.on);
        }
    }
}

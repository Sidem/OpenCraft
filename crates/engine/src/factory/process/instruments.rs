//! Powered fittings. Only the moving assembly is dynamic. Each marker locates a pivot in machine space.
//! Idle fittings keep their hardware and lose the live effects.

use super::super::render::{push_box, push_round, push_shape, Axis, Form};
use super::model::local;
use super::{Processor, Status};
use crate::block::tex;
use crate::math::{anim_angle, anim_sin, Vec3};

#[derive(Clone, Copy)]
pub enum Drive {
    Cups,
    Fan(f32),
    Jaw,
    Charge,
    Core,
    Flare,
    Agitator,
    Spindle,
    Runner,
    Flow,
}

impl Drive {
    pub(super) fn draw(self, p: &Processor, out: &mut Vec<f32>, at: Vec3, yaw: f32, time: f64) {
        let on = p.status == Status::Working;
        let t = if on { time } else { 0.0 };
        let steel = [tex::MAT_METAL; 3];
        let brass = [tex::MAT_BRASS; 3];
        let up = |h| at + Vec3::new(0.0, h, 0.0);
        match self {
            Self::Cups => {
                for i in 0..3 {
                    let a = yaw + anim_angle(t * 3.1) + i as f32 * std::f32::consts::TAU / 3.0;
                    push_box(out, local(at, a, [0.18, 0.0, 0.0]), a, [0.36, 0.035, 0.035], 0.0, steel, false);
                    push_round(
                        out,
                        local(at, a, [0.35, 0.0, 0.0]),
                        a,
                        Axis::Z,
                        [0.15, 0.15, 0.125],
                        0.45,
                        [tex::MAT_BRASS, tex::MAT_EMBER, tex::SOOT],
                        false,
                    );
                }
            }
            Self::Fan(d) => {
                let theta = yaw + anim_angle(t * 6.0);
                for i in 0..3 {
                    push_box(
                        out,
                        at,
                        theta + i as f32 * std::f32::consts::FRAC_PI_3,
                        [d, 0.024, d * 0.12],
                        0.0,
                        steel,
                        false,
                    );
                }
                push_round(out, up(0.018), yaw, Axis::Up, [d * 0.22, 0.06, d * 0.22], 0.8, brass, false);
            }
            Self::Jaw => {
                // Cam travel closes the throat towards the fixed jaw. End caps show the eccentric drive.
                let bite = anim_sin(t * 6.0).powi(2);
                push_shape(
                    out,
                    Form::Lean(0.12 + 0.18 * bite as f32),
                    local(at, yaw, [0.0, -0.032 * bite, 0.07 * bite]),
                    yaw,
                    [0.36, 0.2, 0.05],
                    [tex::MAT_GUNMETAL; 3],
                    false,
                );
                for x in [-0.403, 0.403] {
                    let hub = local(at, yaw, [x, -0.08, -0.24]);
                    push_shape(out, Form::Lean(anim_angle(t * 12.0)), hub, yaw, [0.022, 0.40, 0.045], brass, false);
                    push_round(out, hub, yaw, Axis::X, [0.05, 0.105, 0.105], 1.0, steel, false);
                }
            }
            Self::Charge => {
                let percent = p.accumulator_pct();
                for i in 0..5 {
                    let layer = if percent > i * 20 { tex::LAMP_BLUE } else { tex::MAT_GUNMETAL };
                    push_box(out, up(f64::from(i) * 0.18), yaw, [0.45, 0.115, 0.035], 0.0, [layer; 3], false);
                }
            }
            Self::Core => {
                let a = yaw + anim_angle(t * 0.85);
                let layer = if on { tex::LAMP_BLUE } else { tex::AI_TOP };
                push_shape(
                    out,
                    Form::Lean(std::f32::consts::FRAC_PI_4),
                    up(0.03 * anim_sin(t * 2.8)),
                    a,
                    [0.36; 3],
                    [layer; 3],
                    false,
                );
                if !on {
                    return;
                }
                for i in 0..3 {
                    let b = a + i as f32 * std::f32::consts::TAU / 3.0;
                    push_box(out, local(at, b, [0.44, 0.0, 0.0]), b, [0.09; 3], 0.0, brass, false);
                }
            }
            Self::Flare if on => {
                let h = 0.25 + 0.06 * anim_sin(time * 11.0) + 0.04 * anim_sin(time * 19.0);
                push_round(out, up(h * 0.5), yaw, Axis::Up, [0.16, h as f32, 0.16], 0.08, [tex::PLUME_FLAME; 3], false);
                push_round(out, up(0.032), yaw, Axis::Up, [0.17, 0.065, 0.17], 0.78, [tex::LAMP_YELLOW; 3], false);
            }
            Self::Flare => {}
            Self::Agitator => push_box(out, at, yaw + anim_angle(t * 3.7), [0.44, 0.055, 0.08], 0.0, brass, false),
            Self::Spindle => push_round(
                out,
                at,
                yaw + anim_angle(t * 5.2),
                Axis::Up,
                [0.55, 0.105, 0.55],
                1.0,
                [tex::WHEEL, tex::MAT_BRASS, tex::FRAME],
                false,
            ),
            Self::Runner => push_round(
                out,
                at,
                yaw + anim_angle(t * 1.6),
                Axis::Up,
                [1.40, 0.34, 1.40],
                1.0,
                [tex::MILL_STONE; 3],
                false,
            ),
            Self::Flow => {
                for i in 0..4 {
                    let colour = if on && (t * 5.0) as usize % 4 == i { tex::LAMP_BLUE } else { tex::MAT_AETHER };
                    push_box(
                        out,
                        local(at, yaw, [(i as f64 - 1.5) * 0.29, 0.0, 0.0]),
                        yaw,
                        [0.19, 0.06, 0.065],
                        0.0,
                        [colour; 3],
                        false,
                    );
                }
            }
        }
    }
}

//! Biomechanical locomotion state and damped secondary-motion springs for the surveyor rig.
//! Advances distance-paced gait phase, walk-to-sprint transitions, banking on turns, landing impact compression,
//! natural irregular blinking, and dynamic scarf/hair spring physics. Only reads body state.

use super::rod::RodMotion;
use crate::player::Player;
use std::f64::consts::{PI, TAU};

/// One full mining/chopping stroke, in seconds (matches `sim::SWING_SECONDS` for tree felling).
pub(super) const WORK_CYCLE: f64 = 0.50;

#[derive(Default)]
pub(super) struct Motion {
    /// Local crosshair surface relative to the camera; remote players use their reported look.
    pub focus: Option<crate::math::Vec3>,
    /// Normalized gait cycle in `[0, TAU)`: 0..60% stance, 60..100% swing when walking (shifts toward 42/58 sprinting).
    pub phase: f64,
    /// Horizontal locomotion intensity (0 idle, ~1 walk, ~1.4 sprint).
    pub stride: f64,
    /// Smooth 0..1 blend from walking gait into athletic forward-leaning sprint.
    pub sprint: f64,
    pub crouch: f64,
    pub air: f64,
    pub swim: f64,
    /// Signed forward velocity (-1 backward .. +1 forward sprint).
    pub lean: f64,
    /// Signed lateral velocity (-1 left .. +1 right).
    pub strafe: f64,
    /// Smoothed yaw turn rate (rad/s) for natural banking into corners and trailing cloth/hair.
    pub turn_rate: f64,
    /// Vertical velocity (m/s) smoothed for jump anticipation, airborne tuck, and falling hair/scarf lift.
    pub vel_y: f64,
    /// Landing compression spring (0 at rest, positive on touchdown -> elastic knee/hip absorb).
    pub land_dip: f64,
    pub land_vel: f64,
    /// Secondary-motion damped springs for the flowing scarf tail `(pitch, sway)` and back hair `(pitch, sway)`.
    pub scarf_pitch: f64,
    pub scarf_pitch_v: f64,
    pub scarf_sway: f64,
    pub scarf_sway_v: f64,
    pub hair_pitch: f64,
    pub hair_pitch_v: f64,
    pub mining: f64,
    pub using: f64,
    pub work_phase: f64,
    pub use_phase: f64,
    /// Continuous idle/breathing clock (radians).
    pub breath: f64,
    /// Running elapsed seconds for natural irregular blinking and subtle idle weight shift.
    pub idle_time: f64,
    /// Smooth 0..1 eyelid closure (brief double-tap/single natural blinks).
    pub blink: f64,
    /// Smooth 0..1 supine lying blend while resting in a bed (`rest/`).
    pub lying: f64,
    /// The jetpack's flame (0 off, 1 full) and the phase its length flickers by.
    pub thrust: f64,
    pub flicker: f64,
    /// The fishing rod's cast, wait and reel.
    pub rod: RodMotion,
    pub prev_on_ground: bool,
    pub prev_yaw: f64,
    pub prev_vel_y: f64,
    pub has_prev: bool,
}

impl Motion {
    pub fn advance(&mut self, body: &Player, dt: f64) {
        let k = 1.0 - (-12.0 * dt).exp();
        let speed = (body.vel.x * body.vel.x + body.vel.z * body.vel.z).sqrt();
        let (sy, cy) = body.yaw.sin_cos();
        let forward = body.vel.x * sy - body.vel.z * cy;
        let lateral = body.vel.x * cy + body.vel.z * sy;

        // Track landing impact and yaw turn rate.
        if self.has_prev && dt > 1e-5 {
            if body.on_ground && !self.prev_on_ground && self.prev_vel_y < -2.2 {
                let impact = ((-self.prev_vel_y - 2.0) / 10.0).clamp(0.12, 1.0);
                self.land_vel += impact * 7.5;
            }
            let dyaw = ((body.yaw - self.prev_yaw + PI).rem_euclid(TAU) - PI) / dt;
            let turn_k = 1.0 - (-10.0 * dt).exp();
            self.turn_rate += (dyaw.clamp(-6.0, 6.0) - self.turn_rate) * turn_k;
        }
        self.prev_on_ground = body.on_ground;
        self.prev_yaw = body.yaw;
        self.prev_vel_y = body.vel.y;
        self.has_prev = true;

        // Elastic landing spring-damper (critical-ish damping so knees absorb and rebound cleanly).
        let land_acc = -95.0 * self.land_dip - 16.0 * self.land_vel;
        self.land_vel += land_acc * dt;
        self.land_dip = (self.land_dip + self.land_vel * dt).clamp(-0.04, 0.35);

        self.stride += ((speed / 4.3).min(1.45) - self.stride) * k;
        let sprint_target = ((speed - 4.7) / 1.8).clamp(0.0, 1.0) * f64::from(u8::from(!body.crouched()));
        self.sprint += (sprint_target - self.sprint) * (1.0 - (-8.0 * dt).exp());

        // True human full-cycle stride distance (left + right step): matches foot stance travel so boots never skate!
        let stride_len = 1.48 + self.sprint * 0.72 - self.crouch * 0.36;
        let step_dir = if forward < -0.35 { -1.0 } else { 1.0 };
        self.phase = (self.phase + step_dir * speed.min(8.5) * dt * TAU / stride_len).rem_euclid(TAU);

        self.crouch += (f64::from(body.crouched()) - self.crouch) * k;
        self.air += (f64::from(!body.on_ground && !body.in_water) - self.air) * k;
        self.swim += (f64::from(body.in_water) - self.swim) * k;
        self.lean += ((forward / 6.6).clamp(-1.0, 1.0) - self.lean) * k;
        self.strafe += ((lateral / 6.6).clamp(-1.0, 1.0) - self.strafe) * k;
        self.vel_y += (body.vel.y.clamp(-14.0, 10.0) - self.vel_y) * (1.0 - (-10.0 * dt).exp());

        // Secondary motion springs: scarf & hair trail behind forward speed, lift when falling, sway on turns.
        let target_scarf_p = (speed * 0.14 + (-self.vel_y).max(0.0) * 0.08 + self.air * 0.22).clamp(0.0, 1.25);
        let scarf_flutter = (self.idle_time * (5.5 + speed * 1.4)).sin() * (0.04 + speed * 0.025);
        spring_step(&mut self.scarf_pitch, &mut self.scarf_pitch_v, target_scarf_p + scarf_flutter, 52.0, 8.5, dt);
        let target_scarf_s = (-self.turn_rate * 0.14 - self.strafe * 0.35).clamp(-0.65, 0.65);
        spring_step(&mut self.scarf_sway, &mut self.scarf_sway_v, target_scarf_s, 44.0, 7.5, dt);
        let target_hair_p = (speed * 0.06 + (-self.vel_y).max(0.0) * 0.045 + self.land_dip * 0.6).clamp(0.0, 0.65);
        spring_step(&mut self.hair_pitch, &mut self.hair_pitch_v, target_hair_p, 75.0, 11.0, dt);

        let mine = body.gesture & 1 != 0;
        let using = body.gesture & 2 != 0 && !mine;
        let mine_k = 1.0 - (-(if mine { 18.0 } else { 10.0 }) * dt).exp();
        self.mining += (f64::from(mine) - self.mining) * mine_k;
        self.using += (f64::from(using) - self.using) * (1.0 - (-(if using { 24.0 } else { 7.0 }) * dt).exp());
        if mine || self.mining > 0.01 {
            self.work_phase = (self.work_phase + dt * TAU / WORK_CYCLE).rem_euclid(TAU);
        } else {
            self.work_phase = 0.0;
        }
        self.breath = (self.breath + dt * TAU * 0.32).rem_euclid(TAU);
        self.idle_time += dt;
        // Natural ~3.8 s blink cycle with smooth 130 ms close-and-open envelope.
        let bcycle = self.idle_time.rem_euclid(3.85);
        self.blink = if bcycle < 0.14 { (bcycle / 0.14 * PI).sin() } else { 0.0 };
        self.thrust += (f64::from(body.thrust) - self.thrust) * k;
        self.flicker = (self.flicker + dt * TAU * 9.0).rem_euclid(TAU);
        if using || self.using > 0.01 {
            self.use_phase = (self.use_phase + dt * TAU / 0.22).rem_euclid(TAU);
        } else {
            self.use_phase = 0.0;
        }
    }

    /// Smoothly blends the supine resting pose (`rest/`) toward `is_lying`.
    pub fn set_lying(&mut self, is_lying: bool, dt: f64) {
        let target = f64::from(u8::from(is_lying));
        let k = 1.0 - (-10.0 * dt.clamp(0.0, 0.1)).exp();
        self.lying += (target - self.lying) * k;
        if self.lying < 1e-4 && !is_lying {
            self.lying = 0.0;
        }
    }
}

fn spring_step(pos: &mut f64, vel: &mut f64, target: f64, stiffness: f64, damping: f64, dt: f64) {
    let acc = stiffness * (target - *pos) - damping * *vel;
    *vel += acc * dt;
    *pos += *vel * dt;
}

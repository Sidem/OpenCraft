//! Camera easing and the optional third-person view (presentation only, never core state).
//! `CrouchGlide`: the eye glides between standing and crouching height instead of snapping, because a
//! sudden vertical jump of the whole view is a common trigger of motion sickness. Both ease along the world's up
//! (`up.rs`).
//! `ThirdPerson`: a comfort option (the host sets the distance, 0 is first person). The camera sits
//! behind the right shoulder, leaving the avatar left of the crosshair. Interaction traces this
//! camera ray, then checks reach and visibility from the hands (interaction/aim.rs).
//! The local player's avatar is drawn from `feet` (avatars.rs). To ease another view change, add it here
//! and apply it in `Game::update`.

use crate::math::{IVec3, Vec3};
use crate::player::CROUCH_DIP;
use crate::up::up_at;

/// How fast the eye settles, per second: about 95% of the way in a fifth of a second.
const GLIDE_RATE: f64 = 15.0;
/// How fast the eye glides across a stair or slab step (per second): smooth without feeling laggy.
const STEP_GLIDE_RATE: f64 = 18.0;
/// Longest distance behind the eye the host may ask for.
pub const MAX_DISTANCE: f64 = 10.0;
/// Gap kept between the camera and a block behind it, so the near plane never cuts into it.
const CLEARANCE: f64 = 0.3;
/// Spacing of the samples looked at along the line behind the eye.
const PROBE_STEP: f64 = 0.1;
/// How fast the camera backs away from the eye (per second) and how fast it closes in on a wall.
const ZOOM_OUT_RATE: f64 = 3.0;
const ZOOM_IN_RATE: f64 = 25.0;
/// Shoulder offset grows with distance, then caps so a distant camera keeps aiming near the body.
const SHOULDER_RATIO: f64 = 0.24;
const MAX_SHOULDER: f64 = 1.15;

#[derive(Default)]
pub struct CrouchGlide {
    /// How far the eye is lowered right now, 0 standing to `CROUCH_DIP` crouched.
    dip: f64,
}

impl CrouchGlide {
    /// `eye` as the body reports it (already lowered the whole `CROUCH_DIP` when crouched) with the
    /// lowering eased over `dt` seconds.
    pub fn apply(&mut self, eye: Vec3, crouched: bool, dt: f64) -> Vec3 {
        let target = if crouched { CROUCH_DIP } else { 0.0 };
        self.dip += (target - self.dip) * (1.0 - (-GLIDE_RATE * dt.max(0.0)).exp());
        let up = up_at(eye);
        eye + up * target + up * -self.dip
    }
}

/// Eases sudden vertical step-up and step-down shifts on stairs, slabs and slopes so climbing feels
/// continuous rather than snapping vertically (comfort / motion sickness).
#[derive(Default)]
pub struct StepGlide {
    offset: f64,
}

impl StepGlide {
    /// Records an instantaneous physics step of `dy` blocks; camera lags by `-dy` and eases to 0.
    pub fn add(&mut self, dy: f64) {
        self.offset = (self.offset - dy).clamp(-1.0, 1.0);
    }

    pub fn reset(&mut self) {
        self.offset = 0.0;
    }

    pub fn apply(&mut self, eye: Vec3, dt: f64) -> Vec3 {
        if self.offset.abs() < 1e-4 {
            self.offset = 0.0;
            return eye;
        }
        self.offset *= (-STEP_GLIDE_RATE * dt.max(0.0)).exp();
        eye + up_at(eye) * self.offset
    }
}

/// Smoothly lowers the first-person eye onto the pillow when lying down in bed and lifts it back on wake.
#[derive(Default)]
pub struct RestGlide {
    blend: f64,
    last_target: Vec3,
}

impl RestGlide {
    pub fn apply(&mut self, eye: Vec3, target: Option<Vec3>, dt: f64) -> Vec3 {
        if let Some(t) = target {
            self.last_target = t;
        }
        let goal = if target.is_some() { 1.0 } else { 0.0 };
        self.blend += (goal - self.blend) * (1.0 - (-10.0 * dt.max(0.0)).exp());
        if self.blend < 1e-4 {
            self.blend = 0.0;
            return eye;
        }
        eye + (self.last_target - eye) * self.blend
    }
}

#[derive(Default)]
pub struct ThirdPerson {
    /// The distance the player wants behind the eye; 0 is first person.
    pub distance: f64,
    /// The distance in use now: eased, and shortened by blocks in the way.
    current: f64,
    /// Where the local player's feet are drawn this frame, when the camera is out of the head.
    pub feet: Option<Vec3>,
    /// Held inspection camera. Separate from shoulder distance and the player's interaction ray.
    pub portrait: Option<Portrait>,
    pub showing_portrait: bool,
}

impl ThirdPerson {
    pub fn active(&self) -> bool {
        self.current > 0.01
    }

    pub fn aim_eye(&self, eye: Vec3, look: Vec3) -> Vec3 {
        eye + offset(look, self.current)
    }

    /// The camera position for a body with its `eye` and `feet` this frame, looking along `look`.
    /// `solid` says whether a cell stops the camera.
    pub fn camera(&mut self, eye: Vec3, feet: Vec3, look: Vec3, dt: f64, solid: impl Fn(IVec3) -> bool) -> Vec3 {
        let wanted = self.distance.clamp(0.0, MAX_DISTANCE);
        let free = clearance(wanted, |t| eye + offset(look, t), &solid);
        let rate = if free < self.current { ZOOM_IN_RATE } else { ZOOM_OUT_RATE };
        self.current += (free - self.current) * (1.0 - (-rate * dt.max(0.0)).exp());
        // Obstructions are a hard bound: easing must never leave the camera inside newly met terrain.
        if wanted > 0.0 {
            self.current = self.current.min(free);
        }
        self.feet = (self.current > 0.01).then_some(feet);
        self.aim_eye(eye, look)
    }
}

/// Sweep the near plane along either camera path. Obstructions always take priority over framing.
fn clearance(wanted: f64, point: impl Fn(f64) -> Vec3, solid: &impl Fn(IVec3) -> bool) -> f64 {
    let mut t = PROBE_STEP;
    while t <= wanted + CLEARANCE {
        let at = point(t);
        if [
            Vec3::ZERO,
            Vec3::new(0.15, 0., 0.),
            Vec3::new(-0.15, 0., 0.),
            Vec3::new(0., 0.15, 0.),
            Vec3::new(0., -0.15, 0.),
            Vec3::new(0., 0., 0.15),
            Vec3::new(0., 0., -0.15),
        ]
        .iter()
        .any(|d| solid((at + *d).floor()))
        {
            return (t - CLEARANCE).clamp(0., wanted);
        }
        t += PROBE_STEP;
    }
    wanted
}

/// A front view on press. The mouse turns the camera alone, leaving body yaw and pitch untouched.
pub struct Portrait {
    yaw: f64,
    pitch: f64,
    distance: f64,
    fresh: bool,
}

impl Portrait {
    pub fn new(yaw: f64) -> Self {
        Self { yaw: yaw + std::f64::consts::PI, pitch: -0.12, distance: 2.65, fresh: true }
    }

    pub fn adjust(&mut self, dx: f64, dy: f64, scroll: f64) {
        self.yaw += dx;
        self.pitch = (self.pitch - dy).clamp(-1.1, 0.65);
        self.distance = (self.distance * (scroll * 0.14).exp()).clamp(1.05, 5.);
    }

    pub fn camera(&mut self, feet: Vec3, eye: Vec3, solid: impl Fn(IVec3) -> bool) -> Option<(Vec3, f64, f64)> {
        use std::f64::consts::FRAC_PI_4;
        // Bring the face closer to the centre as the player zooms in.
        let close = ((2.65 - self.distance) / 1.6).clamp(0., 1.);
        let center = feet + (eye - feet) * (0.57 + 0.32 * close);
        let (sp, cp) = self.pitch.sin_cos();
        let candidate = |yaw: f64| {
            let dir = Vec3::new(yaw.sin() * cp, sp, -yaw.cos() * cp);
            let d = clearance(self.distance, |t| center - dir * t, &solid);
            (d, center - dir * d, yaw)
        };
        let mut best = candidate(self.yaw);
        // When facing a wall, try a three-quarter view before going behind the shoulder.
        if self.fresh || best.0 < 0.96 {
            for turn in [1., -1., 2., -2., 3., -3., 4.] {
                if best.0 >= self.distance * 0.92 {
                    break;
                }
                let other = candidate(self.yaw + turn * FRAC_PI_4);
                if other.0 > best.0 {
                    best = other;
                }
            }
        }
        self.fresh = false;
        if best.0 < 0.96 {
            return None;
        }
        self.yaw = best.2;
        Some((best.1, best.2, self.pitch))
    }
}

fn offset(look: Vec3, distance: f64) -> Vec3 {
    let horizontal = (look.x * look.x + look.z * look.z).sqrt().max(0.001);
    let right = Vec3::new(-look.z / horizontal, 0.0, look.x / horizontal);
    look * -distance + right * (distance * SHOULDER_RATIO).min(MAX_SHOULDER)
}

#[cfg(test)]
mod tests;

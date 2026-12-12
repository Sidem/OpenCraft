//! How a fishing rod moves in the hand and where its line runs (`FISH-HAND`), for the local player and every other one:
//! drawn back and whipped forward on a cast, held low while the line is out, twitching on a bite, pulled up and bent
//! under the load while the reel turns. [`RodMotion`] follows the player's cast in the core (`fish/rod.rs`); the hand
//! adds its [`Pose`] (`view_hand.rs`, `model.rs`) and `rod_hands.rs` draws the line it describes.
//! Presentation only: whether a fish bites or lands is the core's. To tune: the constants and the keys in `target`.

use super::grip;
use super::model::Rig;
use super::tool_hold::{keyframes, Pose};
use crate::fish::rod::{Cast, BITE_TICKS};
use crate::item::ItemId;
use crate::math::Vec3;
use std::f64::consts::{FRAC_PI_2, TAU};

/// A cast and a reel, from the click to the rod at rest again (seconds).
const CAST_SECONDS: f64 = 0.85;
const REEL_SECONDS: f64 = 0.75;
/// When the float leaves the tip and when it meets the water, after a cast's click.
const FLIGHT: (f64, f64) = (0.34, 0.80);
/// The same in ticks: the splash (`rod_hands.rs`).
pub(crate) const SPLASH_TICKS: u64 = (FLIGHT.1 * 60.0) as u64;
/// When the float leaves the water and when it hangs from the tip again, after a reel's click.
const PULL: (f64, f64) = (0.10, 0.62);
/// How far the rod is lowered while its line is out, and bent by the line's own pull (radians).
const WAIT_LEAN: f64 = -0.36;
const WAIT_BEND: f64 = 0.10;
/// How hard an empty line and a fish bend it (radians at the tip).
const EMPTY_BEND: f64 = 0.45;
const FISH_BEND: f64 = 1.15;
/// Turns of the reel while the line comes in.
const CRANKS: f64 = 4.0;
/// How fast the drawn pose follows its keys (per second): soft enough to hide a cast broken off by a reel.
const FOLLOW: f64 = 34.0;

#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
enum Act {
    #[default]
    Idle,
    Cast,
    Wait,
    Reel,
}

/// Where the float is.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Line {
    /// Hanging from the tip.
    Hanging,
    /// `out` of the way (0 at the tip, 1 on the water) to the cast's cell, `arc` of the way's length above the straight
    /// line at most; with a fish on it when `fish`.
    Out { cast: Cast, out: f64, arc: f64, fish: bool },
}

#[derive(Default)]
pub(super) struct RodMotion {
    act: Act,
    /// Seconds since the act began.
    t: f64,
    /// The cast last seen, kept through its reel.
    cast: Option<Cast>,
    out: bool,
    fish: bool,
    biting: bool,
    lean: f64,
    bend: f64,
    crank: f64,
}

fn eased(t: f64, (from, to): (f64, f64)) -> f64 {
    let u = ((t - from) / (to - from)).clamp(0.0, 1.0);
    u * u * (3.0 - 2.0 * u)
}

impl RodMotion {
    /// Follows the player's `cast` (`None`: the line is in) at core tick `tick`. `held`: a rod is in the hand.
    pub fn advance(&mut self, held: bool, cast: Option<Cast>, tick: u64, dt: f64) {
        if !held {
            *self = Self { cast, out: cast.is_some(), ..Self::default() };
            return;
        }
        self.t += dt;
        if cast.is_some() && (!self.out || cast != self.cast) {
            (self.act, self.t, self.cast, self.out, self.fish) = (Act::Cast, 0.0, cast, true, false);
        } else if cast.is_none() && self.out {
            // Reeled in the tick just past: with a fish if one was biting then.
            let bite = self.cast.and_then(|c| c.bite);
            self.fish = bite.is_some_and(|b| (b..=b + BITE_TICKS).contains(&tick.saturating_sub(1)));
            (self.act, self.t, self.out) = (Act::Reel, 0.0, false);
        }
        self.act = match self.act {
            Act::Cast if self.t >= CAST_SECONDS => Act::Wait,
            Act::Reel if self.t >= REEL_SECONDS => Act::Idle,
            act => act,
        };
        self.biting = self.out && self.biting_at(tick);
        let (lean, bend) = self.target();
        let k = 1.0 - (-FOLLOW * dt).exp();
        self.lean += (lean - self.lean) * k;
        self.bend += (bend - self.bend) * k;
        if self.act == Act::Reel {
            self.crank = TAU * CRANKS * eased(self.t, PULL);
        }
    }

    fn biting_at(&self, tick: u64) -> bool {
        self.cast.and_then(|c| c.bite).is_some_and(|b| (b..=b + BITE_TICKS).contains(&tick))
    }

    /// The lean (positive: raised) and the bend (positive: the tip pulled forward and down) to move towards.
    fn target(&self) -> (f64, f64) {
        match self.act {
            Act::Idle => (0.0, 0.02),
            Act::Cast => {
                let t = self.t / CAST_SECONDS;
                (
                    // Back over the shoulder, whipped forward past the aim, then down to wait.
                    keyframes(t, &[(0.0, 0.0), (0.28, 0.92), (0.44, -0.66), (0.62, -0.56), (1.0, WAIT_LEAN)]),
                    // The tip trails the whip, then springs past it.
                    keyframes(
                        t,
                        &[(0.0, 0.02), (0.28, 0.10), (0.38, -0.85), (0.52, 0.42), (0.70, -0.06), (1.0, WAIT_BEND)],
                    ),
                )
            }
            // A fish tugs the tip down in quick jerks; otherwise it rides the swell.
            Act::Wait if self.biting => {
                let tug = (self.t * 21.0).sin().max(0.0);
                (WAIT_LEAN - 0.05 * tug, WAIT_BEND + 0.28 + 0.42 * tug)
            }
            Act::Wait => (WAIT_LEAN + 0.015 * (self.t * 1.7).sin(), WAIT_BEND + 0.03 * (self.t * 2.3).sin()),
            Act::Reel => {
                let t = self.t / REEL_SECONDS;
                let load = if self.fish { FISH_BEND } else { EMPTY_BEND };
                (
                    keyframes(t, &[(0.0, WAIT_LEAN), (0.45, 0.42), (0.75, 0.34), (1.0, 0.0)]),
                    keyframes(t, &[(0.0, WAIT_BEND), (0.22, load), (0.60, load * 0.7), (0.86, -0.08), (1.0, 0.02)]),
                )
            }
        }
    }

    /// What the rod adds to its hold.
    pub fn pose(&self) -> Pose {
        Pose { lean: self.lean, bend: self.bend, crank: self.crank, ..Pose::default() }
    }

    /// How much the other hand is on the reel (0 to 1).
    pub fn off_hand(&self) -> f64 {
        match self.act {
            Act::Reel => eased(self.t, (0.0, 0.12)) * (1.0 - eased(self.t, (0.6, REEL_SECONDS))),
            _ => 0.0,
        }
    }

    pub fn line(&self) -> Line {
        let Some(cast) = self.cast else { return Line::Hanging };
        match self.act {
            Act::Cast if self.t > FLIGHT.0 => {
                // Even pace through the air: only the arc slows it.
                let out = ((self.t - FLIGHT.0) / (FLIGHT.1 - FLIGHT.0)).min(1.0);
                Line::Out { cast, out, arc: 0.16, fish: false }
            }
            Act::Wait => Line::Out { cast, out: 1.0, arc: 0.0, fish: false },
            Act::Reel if self.t < PULL.1 => {
                Line::Out { cast, out: 1.0 - eased(self.t, PULL), arc: 0.07, fish: self.fish }
            }
            _ => Line::Hanging,
        }
    }
}

/// A caught fish on the line: `item`'s model `size` blocks long, its mouth (the model's -x end) up at `at`
/// (camera-relative), turned by `yaw`.
pub(crate) fn push_catch(out: &mut Vec<f32>, item: ItemId, at: Vec3, yaw: f64, size: f64) {
    let mut rig = Rig { out, at, yaw, head_yaw: yaw, muzzle: None, torch_flames: Vec::new() };
    let hung = Vec3::new(0.0, -size * 0.5, 0.0);
    rig.model_parts(&grip::placed_parts(item, hung, grip::rz_m(-FRAC_PI_2), size));
}

#[cfg(test)]
mod tests;

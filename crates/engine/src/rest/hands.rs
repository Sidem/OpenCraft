//! The local player's side of rest (presentation and hands; acts only by queuing `Action::Rest`):
//! - The use button on a bed, or with an empty hand inside a town house, lies the player down; using it again, moving
//!   or jumping gets them up. While lying, the body is held still on the bed.
//! - This machine's pace: how many times as fast it can run the world and stay smooth, from what core ticks really cost
//!   here (`note_tick_cost`, timed round the ticks of each frame in `frame.rs`). `pace` = `REST_FRAME_MS` / ms per tick,
//!   clamped to `MIN_SPEED..=MAX_SPEED`. Lying down sends it, and it is sent again when it changes (at most once a
//!   `PACE_SECONDS`), so the core's `rest_speed` is always the slowest machine's.
//! - `rest_state` for the HUD cue (`web/src/ui/rest-cue.ts`).
//!
//! The clock is the browser's `performance.now()` (Node's in scripts; `Instant` in native tests). It only ever feeds the
//! pace inside an action, so every peer still applies the same thing.

use wasm_bindgen::prelude::*;

use super::{in_town_house, Lying, MAX_SPEED, MIN_SPEED};
use crate::action::Action;
use crate::block::{self, BED};
use crate::math::{IVec3, Vec3};
use crate::Game;

/// Milliseconds of core ticks this machine may spend per 1/60 s of real time while resting (the engine's share of a
/// 60 Hz frame is ideally under 8 ms, `scripts/bench-flight.mjs`; drawing and the HUD need the rest).
const REST_FRAME_MS: f64 = 6.0;
/// How quickly the tick cost follows new frames (an exponential average).
const COST_EASE: f64 = 0.05;
/// Seconds between pace updates while lying.
const PACE_SECONDS: f64 = 1.0;
/// Ticks to wait for the core to take a lie-down before the body is let go (refused: no bed there).
const ANSWER_TICKS: u64 = 30;

/// What the local hands keep about resting (never saved).
#[derive(Default)]
pub(crate) struct RestHands {
    /// Where the body lies (the cell sent and where the body is held), and the tick it was sent.
    pub(super) lying: Option<(IVec3, Vec3, u64)>,
    /// Average milliseconds one core tick costs on this machine (0 until measured).
    pub(super) cost: f64,
    /// Seconds until the pace may be sent again.
    wait: f64,
}

impl RestHands {
    pub(crate) fn lying_cell(&self) -> Option<IVec3> {
        self.lying.map(|l| l.0)
    }
}

#[wasm_bindgen]
impl Game {
    /// The rest cue: [local player lying (0/1), players lying, players, world speed, could lie here (0/1), this machine's
    /// pace].
    pub fn rest_state(&self) -> Vec<u32> {
        let ids = (0..self.sim.players.len()).filter(|&i| self.sim.players[i].is_some());
        let (lying, players) = ids.fold((0, 0), |(l, n), i| {
            (l + u32::from(self.sim.rest.of(crate::sim::PlayerId(i as u8)).is_some()), n + 1)
        });
        let here = self.sim.rest.of(self.local).is_some() || self.rest_hands.lying.is_some();
        let can = u32::from(self.rest_spot().is_some());
        vec![u32::from(here), lying, players, self.world_speed(), can, u32::from(self.pace())]
    }
}

impl Game {
    /// The use button: lies down on the aimed bed or in the town house, or gets up. Whether the click was used up.
    pub(crate) fn use_bed(&mut self) -> bool {
        if !self.using || self.body().input.crouch {
            return false;
        }
        if self.rest_hands.lying.is_some() {
            self.spend_use();
            self.get_up();
            return true;
        }
        let Some((at, spot)) = self.rest_spot() else { return false };
        self.spend_use();
        self.rest_hands.lying = Some((at, spot, self.sim.tick));
        if let Some((_, yaw)) = self.sim.bed_lie_pose(at) {
            let body = self.body_mut();
            body.yaw = yaw;
            body.pitch = 0.28;
        }
        self.act(Action::Rest(Lying { at, pace: self.pace() }));
        true
    }

    /// Target 1st-person eye position while the local player is lying down (pillow of a bed, or low on a town floor).
    pub(crate) fn local_lying_eye(&self, feet: Vec3) -> Option<Vec3> {
        let at = self.sim.rest.of(self.local).map(|l| l.at).or_else(|| self.rest_hands.lying.map(|l| l.0))?;
        Some(self.sim.bed_pillow_eye(at).unwrap_or(feet + Vec3::new(0.0, 0.36, 0.0)))
    }

    /// Where the use button would lie down (only while it is dark): the aimed bed, or an empty hand in a town house.
    fn rest_spot(&self) -> Option<(IVec3, Vec3)> {
        if !crate::daytime::is_dark(self.sim.tick) {
            return None;
        }
        if let Some(hit) = self.target.filter(|h| h.id == BED) {
            let (mid, _) =
                self.sim.bed_lie_pose(hit.block).unwrap_or((hit.block.as_vec3() + Vec3::new(0.5, 0.5, 0.5), 0.0));
            return Some((hit.block, mid));
        }
        // Not on a sign, lamp or machine a town house might hold: those have their own use.
        let plain = |id| crate::factory::machine(id).is_none() && id != block::SIGN && !block::is_led(id);
        let feet = self.body().pos;
        let empty = self.inventory().selected_stack().is_empty() && self.target.is_none_or(|h| plain(h.id));
        (empty && in_town_house(&self.sim, feet.floor())).then_some((feet.floor(), feet))
    }

    /// Every tick before the bodies move: moving or jumping gets the player up; else the body stays on the bed. The
    /// hands let go when the core refused the lie-down or got the player up (the bed was broken).
    pub(crate) fn hold_rest(&mut self) {
        let Some((_, spot, sent)) = self.rest_hands.lying else { return };
        let answered = self.sim.tick > sent + ANSWER_TICKS + crate::net::INPUT_DELAY;
        let input = self.body().input;
        if input.forward != 0.0 || input.strafe != 0.0 || input.jump {
            self.get_up();
        } else if answered && self.sim.rest.of(self.local).is_none() {
            self.rest_hands.lying = None;
        } else {
            let body = self.body_mut();
            (body.pos, body.vel) = (spot, Vec3::ZERO);
        }
    }

    fn get_up(&mut self) {
        if let Some((at, ..)) = self.rest_hands.lying.take() {
            self.act(Action::Rest(Lying { at, pace: 0 }));
        }
    }

    /// Once a frame: `ms` spent running `ticks` core ticks. While lying, sends this machine's pace when it changed.
    pub(crate) fn note_tick_cost(&mut self, ms: f64, ticks: u64, dt: f64) {
        let h = &mut self.rest_hands;
        if ticks > 0 {
            let per_tick = ms / ticks as f64;
            h.cost = if h.cost == 0.0 { per_tick } else { h.cost + (per_tick - h.cost) * COST_EASE };
        }
        h.wait = (h.wait - dt).max(0.0);
        let Some((at, ..)) = h.lying else { return };
        let (pace, sent) = (self.pace(), self.sim.rest.of(self.local).map(|l| l.pace));
        if self.rest_hands.wait == 0.0 && sent.is_some_and(|s| s != pace) {
            self.rest_hands.wait = PACE_SECONDS;
            self.act(Action::Rest(Lying { at, pace }));
        }
    }

    /// How many times as fast this machine can run the world and stay smooth.
    pub(crate) fn pace(&self) -> u8 {
        let fits = if self.rest_hands.cost > 0.0 { REST_FRAME_MS / self.rest_hands.cost } else { f64::MAX };
        fits.clamp(f64::from(MIN_SPEED), f64::from(MAX_SPEED)) as u8
    }
}

/// Milliseconds on a clock that only goes forward.
#[cfg(target_arch = "wasm32")]
pub(crate) fn now_ms() -> f64 {
    #[wasm_bindgen]
    extern "C" {
        #[wasm_bindgen(js_namespace = performance, js_name = now)]
        fn performance_now() -> f64;
    }
    performance_now()
}

#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn now_ms() -> f64 {
    static START: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
    START.get_or_init(std::time::Instant::now).elapsed().as_secs_f64() * 1000.0
}

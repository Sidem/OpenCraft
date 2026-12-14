//! Timed hand tilling (`interaction.rs`): holding RMB on flat tillable dirt or turf fills progress over
//! `TILL_SECONDS` (playing soil-work sound ticks and driving the crosshair progress bar) before queuing `Action::Till`.
//!
//! Invariants: local hand state only (never core state); Creative mode tills immediately; releasing RMB, looking away,
//! or aiming at covered ground resets progress. To tune: change `TILL_SECONDS`.

use crate::action::Action;
use crate::block;
use crate::math::{IVec3, Vec3};
use crate::mode::Mode;
use crate::sound;
use crate::Game;

use super::{DIG_SOUND_INTERVAL, PLACE_REPEAT_SECONDS};

/// Seconds of holding RMB to turn flat dirt or turf into `FARMLAND` by hand (bare-hand fed bonus speeds it up).
pub(crate) const TILL_SECONDS: f32 = 0.65;

/// Local hold-to-till progress state owned by `Game`.
#[derive(Default)]
pub(crate) struct TillHold {
    pub(crate) block: Option<IVec3>,
    pub(crate) progress: f32,
    sound_timer: f32,
}

impl TillHold {
    pub(crate) fn clear(&mut self) {
        self.block = None;
        self.progress = 0.0;
        self.sound_timer = 0.0;
    }

    pub(crate) fn progress(&self) -> Option<f32> {
        self.block.map(|_| self.progress)
    }
}

impl Game {
    /// Advances hold-to-till on `pos`; queues `Action::Till` once full (immediately in Creative).
    pub(crate) fn step_tilling(&mut self, pos: IVec3, dt: f32) {
        let above = pos + IVec3::new(0, 1, 0);
        if !self.sim.world.get_block(above).is_some_and(block::replaceable) {
            self.till_hold.clear();
            return;
        }
        if self.sim.mode == Mode::Creative {
            self.till_hold.clear();
            self.act(Action::Till { pos });
            self.use_cooldown = PLACE_REPEAT_SECONDS;
            return;
        }
        if self.till_hold.block != Some(pos) {
            self.till_hold.block = Some(pos);
            self.till_hold.progress = 0.0;
            self.till_hold.sound_timer = 0.0;
        }
        self.till_hold.sound_timer -= dt;
        if self.till_hold.sound_timer <= 0.0 {
            self.till_hold.sound_timer = DIG_SOUND_INTERVAL;
            let center = pos.as_vec3() + Vec3::new(0.5, 0.5, 0.5);
            self.play(sound::DIG, block::sound::DIRT, center, 0.9);
        }
        let speed = 1.0 + self.sim.fed_hand_bonus(self.local) as f32 / 1000.0;
        self.till_hold.progress += dt * speed / TILL_SECONDS;
        if self.till_hold.progress < 1.0 {
            return;
        }
        self.till_hold.clear();
        self.act(Action::Till { pos });
        self.use_cooldown = PLACE_REPEAT_SECONDS;
    }
}

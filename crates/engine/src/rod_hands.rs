//! The local hands' side of the fishing rod (`FISH-HAND`): with a rod in the selected slot, the use button casts the
//! bobber onto the water looked at, up to [`CAST_REACH`] blocks away (`Action::CastRod`), or reels the line in when it
//! is out (`Action::ReelRod`); putting the rod away reels it in too. Draws the line and the bobber, which bobs and,
//! when a fish bites, dips under with a splash (the bite is the core's: `fish/rod.rs`).
//!
//! Invariants: presentation only, one action a click; whether a fish is on is decided in the core. To change the
//! look: the constants.

use crate::action::Action;
use crate::block::{self, tex, AIR, WATER};
use crate::daytime::DAY_TICKS;
use crate::factory::{hud_keys, push_box, push_strand};
use crate::fish::card::ground_card;
use crate::fish::rod::BITE_TICKS;
use crate::item::FISHING_ROD;
use crate::math::{anim_sin, IVec3, Vec3};
use crate::sound;
use crate::Game;

/// How far along the view a cast reaches, in blocks, and the step it looks for water in.
const CAST_REACH: f64 = 18.0;
const AIM_STEP: f64 = 0.2;
/// How far the bobber bobs, and sinks when a fish bites (blocks).
const BOB: f64 = 0.04;
const DIP: f64 = 0.22;
/// The bobber: a red cap over a white body (blocks; larger than life, so it reads at a cast's length).
const FLOAT: [f32; 3] = [0.32, 0.18, 0.32];
/// The line: how thick, in how many pieces, and how far it sags in the middle (a share of its length).
const LINE: f32 = 0.008;
const LINE_PIECES: usize = 12;
const SAG: f64 = 0.06;
/// Where the held rod's tip is drawn, from the eye: ahead, right and down (blocks).
const TIP: [f64; 3] = [1.2, 1.05, 0.52];

/// The local hands' memory of the rod: the bite already splashed, and the tick a reel was last sent.
#[derive(Default)]
pub struct Rod {
    splashed: u64,
    reeled: u64,
}

impl Game {
    fn rod_held(&self) -> bool {
        self.inventory().selected_stack().item == FISHING_ROD
    }

    /// Runs the use button for a held rod for one tick. True when it owns the click.
    pub(crate) fn update_rod(&mut self) -> bool {
        if !self.using || !self.rod_held() {
            return false;
        }
        self.using = false;
        if self.sim.fish.cast(self.local).is_some() {
            self.act(Action::ReelRod);
        } else if let Some(pos) = self.water_aimed(CAST_REACH) {
            let slot = self.inventory().selected as u8;
            self.act(Action::CastRod { pos, slot });
            self.play(sound::SPLASH, 0, pos.as_vec3() + Vec3::new(0.5, 1.0, 0.5), 0.25);
        }
        true
    }

    /// The water cell first met along the view within `reach`, if no solid block comes first.
    pub(crate) fn water_aimed(&self, reach: f64) -> Option<IVec3> {
        let (eye, dir) = (self.body().eye(), self.body().look_dir());
        let mut s = 0.0;
        while s < reach {
            let cell = (eye + dir * s).floor();
            match self.sim.world.get_block(cell) {
                Some(WATER) => return Some(cell),
                Some(b) if b != AIR && block::SOLID[b as usize] => return None,
                _ => {}
            }
            s += AIM_STEP;
        }
        None
    }

    /// Each tick: the splash of a bite, and reeling in once the rod is put away.
    pub(crate) fn step_rod(&mut self) {
        let Some(cast) = self.sim.fish.cast(self.local) else { return };
        let tick = self.sim.tick;
        if !self.rod_held() && tick > self.rod.reeled + 30 {
            self.rod.reeled = tick;
            self.act(Action::ReelRod);
        }
        if let Some(bite) = cast.bite.filter(|&b| tick >= b && self.rod.splashed != b) {
            self.rod.splashed = bite;
            self.play(sound::SPLASH, 0, cast.pos.as_vec3() + Vec3::new(0.5, 1.0, 0.5), 0.5);
        }
    }

    /// The line from the rod's tip to the bobber, and the bobber (camera-relative instances).
    pub(crate) fn write_rod(&mut self, eye: Vec3) {
        let Some(cast) = self.sim.fish.cast(self.local).filter(|_| self.rod_held()) else { return };
        let tick = self.sim.tick;
        let biting = cast.bite.is_some_and(|b| (b..=b + BITE_TICKS).contains(&tick));
        let bob = anim_sin(tick as f64 * 0.08) * BOB - if biting { DIP } else { 0.0 };
        let float = cast.pos.as_vec3() + Vec3::new(0.5, 1.0 + bob, 0.5);
        let body = self.body();
        let (sy, cy) = body.yaw.sin_cos();
        let right = Vec3::new(cy, 0.0, sy);
        let tip = body.eye() + body.look_dir() * TIP[0] + right * TIP[1] - Vec3::new(0.0, TIP[2], 0.0);
        line(&mut self.instances, tip - eye, float + Vec3::new(0.0, 0.1, 0.0) - eye);
        let cap = [FLOAT[0] * 0.7, FLOAT[1], FLOAT[2] * 0.7];
        push_box(&mut self.instances, float - eye, 0.0, FLOAT, 0.0, [tex::PIGMENT_WHITE; 3], false);
        let top = float + Vec3::new(0.0, f64::from(FLOAT[1]), 0.0) - eye;
        push_box(&mut self.instances, top, 0.0, cap, 0.0, [tex::LAMP_RED; 3], false);
    }

    /// The HUD label with a rod in hand; `None` otherwise. Over a fishing ground the world knows of (its tech is done),
    /// the ground's card (`fish/card.rs`): the one under the float, or else the one looked at.
    pub(crate) fn rod_label(&self) -> Option<String> {
        self.rod_held().then(|| {
            let cast = self.sim.fish.cast(self.local);
            let keys = hud_keys(&[("RMB", if cast.is_some() { "Reel in" } else { "Cast" })]);
            let gen = self.sim.world.generator();
            let water = cast.map(|c| c.pos).or_else(|| self.water_aimed(CAST_REACH));
            let ground = water.filter(|_| self.fish_mapped()).and_then(|w| self.sim.fish.ground_at(gen, w.x, w.z));
            match ground {
                Some(g) => {
                    let stock = self.sim.fish.stock_kg(&g, (self.sim.tick / DAY_TICKS) as u32);
                    let card = ground_card(&g, stock).render(self.body().input.crouch);
                    format!("Fishing ground\n{card}\n{keys}")
                }
                None => format!("Fishing Rod\nFish bite where sea birds circle · reel in when the float dips\n{keys}"),
            }
        })
    }
}

/// A fine line from `a` to `b` (camera-relative), sagging a little: thin boxes pitched along each piece.
fn line(out: &mut Vec<f32>, a: Vec3, b: Vec3) {
    let sag = (b - a).length() * SAG;
    let point = |t: f64| a + (b - a) * t - Vec3::new(0.0, sag * 4.0 * t * (1.0 - t), 0.0);
    for i in 0..LINE_PIECES {
        let (from, to) = (point(i as f64 / LINE_PIECES as f64), point((i + 1) as f64 / LINE_PIECES as f64));
        push_strand(out, from, to, LINE, tex::PIGMENT_WHITE);
    }
}

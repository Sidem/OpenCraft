//! The local hands' side of the fishing rod (`FISH-HAND`): with a rod in the selected slot, the use button casts the
//! bobber onto the water looked at, up to [`CAST_REACH`] blocks away (`Action::CastRod`), or reels the line in when it
//! is out (`Action::ReelRod`); putting the rod away reels it in too. Draws every player's line and bobber: hanging from
//! the rod's tip, flying out, bobbing, dipping under with a splash when a fish bites (the bite is the core's:
//! `fish/rod.rs`), and coming in, with the fish on it if one was landed. The rod's own motion is `avatars/rod.rs`.
//!
//! Invariants: presentation only, one action a click; whether a fish is on is decided in the core. To change the
//! look: the constants.

use crate::action::Action;
use crate::avatars::rod::{push_catch, Line, SPLASH_TICKS};
use crate::block::{self, tex, AIR, WATER};
use crate::daytime::DAY_TICKS;
use crate::factory::{hud_keys, push_box, push_round, push_strand, Axis};
use crate::fish::card::ground_card;
use crate::fish::rod::{catch_of, BITE_TICKS};
use crate::item::FISHING_ROD;
use crate::math::{anim_sin, IVec3, Vec3};
use crate::sim::PlayerId;
use crate::sound;
use crate::Game;

/// How far along the view a cast reaches, in blocks, and the step it looks for water in.
const CAST_REACH: f64 = 18.0;
const AIM_STEP: f64 = 0.2;
/// How far the bobber bobs, and sinks when a fish bites (blocks).
const BOB: f64 = 0.04;
const DIP: f64 = 0.22;
/// The bobber: its red upper half and white lower half, each this wide and high (blocks; larger than life, so it reads at a cast's length).
const FLOAT: [f32; 3] = [0.30, 0.16, 0.30];
/// The line: how thick at a block's distance and at most, in how many pieces, and how far it sags in the middle (a
/// share of its length).
const LINE: f64 = 0.0016;
const LINE_MOST: f64 = 0.03;
const LINE_PIECES: usize = 14;
const SAG: f64 = 0.03;
/// How far below the tip the float hangs while the line is in, and its size then, on an avatar and in first person.
const HUNG: [f64; 2] = [0.42, 0.3];
const HUNG_NEAR: [f64; 2] = [0.075, 0.05];
/// How long a fish on the line is drawn (blocks).
const CATCH: f64 = 0.75;

/// The local hands' memory of the rod: the splash a cast is to make (its tick and place), the bite already splashed,
/// and the tick a reel was last sent.
#[derive(Default)]
pub struct Rod {
    landing: Option<(u64, Vec3)>,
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
        self.spend_use();
        if self.sim.fish.cast(self.local).is_some() {
            self.act(Action::ReelRod);
        } else if let Some(pos) = self.water_aimed(CAST_REACH) {
            let slot = self.inventory().selected as u8;
            self.act(Action::CastRod { pos, slot });
            self.rod.landing = Some((self.sim.tick + SPLASH_TICKS, pos.as_vec3() + Vec3::new(0.5, 1.0, 0.5)));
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

    /// Each tick: the splashes of a float landing and of a bite, and reeling in once the rod is put away.
    pub(crate) fn step_rod(&mut self) {
        let Some(cast) = self.sim.fish.cast(self.local) else { return };
        let tick = self.sim.tick;
        if let Some((_, at)) = self.rod.landing.filter(|l| tick >= l.0) {
            self.rod.landing = None;
            self.play(sound::SPLASH, 0, at, 0.25);
        }
        if !self.rod_held() && tick > self.rod.reeled + 30 {
            self.rod.reeled = tick;
            self.act(Action::ReelRod);
        }
        if let Some(bite) = cast.bite.filter(|&b| tick >= b && self.rod.splashed != b) {
            self.rod.splashed = bite;
            self.play(sound::SPLASH, 0, cast.pos.as_vec3() + Vec3::new(0.5, 1.0, 0.5), 0.5);
        }
    }

    /// Every player's line, from the tip of their rod as it is drawn this frame (`avatars/rod.rs`) to the float, and
    /// the float or the fish on it (camera-relative instances).
    pub(crate) fn write_rods(&mut self, eye: Vec3) {
        let tick = self.sim.tick;
        for i in 0..self.avatars.muzzles.len() {
            let (slot, tip, ..) = self.avatars.muzzles[i];
            let player = PlayerId(slot);
            let held = self.sim.player(player).map(|p| p.inventory.selected_stack().item);
            let Some(line) = self.avatars.rod_line(player, self.local).filter(|_| held == Some(FISHING_ROD)) else {
                continue;
            };
            let near = player == self.local && self.third_person.feet.is_none();
            let hung = if near { HUNG_NEAR } else { HUNG };
            let sway = anim_sin(tick as f64 * 0.045) * hung[0] * 0.12;
            let mut float = tip + Vec3::new(sway, -hung[0], sway * 0.6);
            let mut size = hung[1];
            if let Line::Out { cast, out, arc, fish } = line {
                let biting = out >= 1.0 && cast.bite.is_some_and(|b| (b..=b + BITE_TICKS).contains(&tick));
                let bob = anim_sin(tick as f64 * 0.08) * BOB - if biting { DIP } else { 0.0 };
                let way = cast.pos.as_vec3() + Vec3::new(0.5, 1.0 + bob, 0.5) - float;
                let rise = way.length() * arc * 4.0 * out * (1.0 - out);
                float = float + way * out + Vec3::new(0.0, rise, 0.0);
                size += (1.0 - size) * out;
                if fish {
                    let gen = self.sim.world.generator();
                    if let Some(ground) = self.sim.fish.ground_at(gen, cast.pos.x, cast.pos.z) {
                        let long = CATCH * (size / HUNG[1]).min(1.0);
                        let turn = self.body().yaw + anim_sin(tick as f64 * 0.5) * 0.7;
                        push_catch(&mut self.instances, catch_of(&ground).0, float - eye, turn, long);
                    }
                }
                let slack = SAG * out * if biting || fish { 0.2 } else { 1.0 };
                line_to(&mut self.instances, tip - eye, float - eye, slack);
            } else {
                line_to(&mut self.instances, tip - eye, float - eye, 0.0);
            }
            let body = FLOAT.map(|s| s * size as f32);
            let low = float - eye - Vec3::new(0.0, f64::from(body[1]), 0.0) * (1.0 - size.min(1.0));
            let above = |h: f32| low + Vec3::new(0.0, f64::from(body[1] * h), 0.0);
            let foot = [body[0] * 0.6, body[1], body[2] * 0.6];
            let pin = [body[0] * 0.16, body[1] * 0.7, body[2] * 0.16];
            let (white, red) = ([tex::PIGMENT_WHITE; 3], [tex::PIGMENT_RED; 3]);
            push_round(&mut self.instances, low, 0.0, Axis::Up, foot, 1.0 / 0.6, white, false);
            push_round(&mut self.instances, above(1.0), 0.0, Axis::Up, body, 0.5, red, false);
            push_box(&mut self.instances, above(1.8), 0.0, pin, 0.0, white, false);
        }
    }

    /// The HUD label with a rod in hand; `None` otherwise. Over a fishing ground the world knows of (its tech is done),
    /// the ground's card (`fish/card.rs`): the one under the float, or else the one looked at.
    pub(crate) fn rod_label(&self) -> Option<String> {
        self.rod_held().then(|| {
            let cast = self.sim.fish.cast(self.local);
            let keys = hud_keys(&[("RMB", if cast.is_some() { "Reel in" } else { "Cast" })]);
            if let Some(c) = cast {
                let elapsed = self.sim.tick.saturating_sub(c.bite.unwrap_or(self.sim.tick));
                match c.bite {
                    None => return format!("No bites here · try nearer the circling birds\n{keys}"),
                    Some(b) if self.sim.tick >= b && elapsed <= crate::fish::rod::BITE_TICKS => {
                        return format!("Bite! Reel in now\n{keys}")
                    }
                    Some(b) if self.sim.tick > b => return format!("It escaped · reel in and cast again\n{keys}"),
                    _ => {}
                }
            }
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

/// A fine line from `a` to `b` (camera-relative), sagging by a share of its length: thin boxes pitched along each piece,
/// as thin as reads at their distance, so it is one fine line from the tip before the eye to the far float.
fn line_to(out: &mut Vec<f32>, a: Vec3, b: Vec3, sag: f64) {
    let sag = (b - a).length() * sag;
    // Closer pieces near the tip, where the eye is.
    let point = |i: usize| {
        let t = (i as f64 / LINE_PIECES as f64).powi(2);
        a + (b - a) * t - Vec3::new(0.0, sag * 4.0 * t * (1.0 - t), 0.0)
    };
    for i in 0..LINE_PIECES {
        let (from, to) = (point(i), point(i + 1));
        let thick = ((from + to).length() * 0.5 * LINE).min(LINE_MOST) as f32;
        push_strand(out, from, to, thick, tex::PIGMENT_WHITE);
    }
}

#[cfg(test)]
mod tests;
